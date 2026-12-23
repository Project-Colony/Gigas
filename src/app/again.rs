//! The analysis stays true: folders that are read again, and a look at what is on
//! screen when the user comes back to the window.

use super::bin::Undo;
use super::explorer::{Explorer, Stage};
use super::{App, Message, Screen, Side};
use crate::engine::again;
use crate::engine::analysis::Report;
use crate::engine::changed::{self, News};
use crate::engine::scan::{Progress, ScanError};
use crate::engine::tree::NodeId;
use crate::i18n::{t, t_with};
use crate::preferences::LeftOut;
use crate::wording;
use iced::Task;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What is still to be read again in an analysis. It stays with the analysis until
/// it is done: a question or another view only puts it off.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToRead {
    folders: BTreeSet<PathBuf>,
    /// Those that the user asked for: what became of their size is told.
    told: BTreeSet<PathBuf>,
    /// Folders that were left out and count again once they are read, with what
    /// stays left out in each of them.
    counted: BTreeMap<PathBuf, Vec<LeftOut>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told {
    /// What became of the size.
    Difference,
    /// Something else was said already.
    Nothing,
}

impl ToRead {
    pub fn add(&mut self, folders: impl IntoIterator<Item = PathBuf>, told: Told) {
        for folder in folders {
            if told == Told::Difference {
                self.told.insert(folder.clone());
            }
            self.folders.insert(folder);
        }
    }

    /// `folder` counts again, without `inner`.
    pub fn count(&mut self, folder: &Path, inner: Vec<LeftOut>) {
        self.counted.insert(folder.to_path_buf(), inner);
    }

    pub fn is_empty(&self) -> bool {
        self.folders.is_empty()
    }

    /// Without `folder` and what is in it, which will not be read.
    pub fn forget(&mut self, folder: &Path) {
        self.folders.retain(|path| !path.starts_with(folder));
        self.told.retain(|path| !path.starts_with(folder));
        self.counted.retain(|path, _| !path.starts_with(folder));
    }

    /// Without what `done` had.
    pub fn without(mut self, done: &Self) -> Self {
        self.folders.retain(|path| !done.folders.contains(path));
        self.told.retain(|path| !done.told.contains(path));
        self.counted
            .retain(|path, _| !done.counted.contains_key(path));
        self
    }

    /// Changes the list of the folders to leave out as it will be once all is read.
    pub fn apply(&self, left_out: &mut Vec<LeftOut>) {
        for (path, inner) in &self.counted {
            left_out.retain(|other| other.path != *path);
            for one in inner {
                if !left_out.contains(one) {
                    left_out.push(one.clone());
                }
            }
        }
    }
}

/// Folders that are being read again, under the analysis on screen: all that is in
/// its [`ToRead`].
#[derive(Debug)]
pub struct Again {
    number: u64,
    pub progress: Progress,
    cancelled: Arc<AtomicBool>,
}

impl Drop for Again {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

impl App {
    /// The folders that are read again, in the analysis on screen.
    pub fn read_now(&self, explorer: &Explorer) -> HashSet<NodeId> {
        let folders = &explorer.to_read.folders;
        let folders = folders.iter().filter(|_| self.again.is_some());
        folders
            .filter_map(|folder| explorer.tree().find(folder))
            .collect()
    }

    /// Whether `node` or what is around it is read again now.
    pub fn is_read_now(&self, explorer: &Explorer, node: NodeId) -> bool {
        let read_now = self.read_now(explorer);
        let mut around = std::iter::once(node).chain(explorer.tree().ancestors(node));
        around.any(|node| read_now.contains(&node))
    }

    /// Reads folders of the analysis again, with those that are still to be read. The
    /// view stays as it is, and nothing goes to the history.
    pub(super) fn read_again(&mut self, folders: Vec<PathBuf>, told: Told) -> Task<Message> {
        let Screen::Ready(explorer) = &mut self.screen else {
            return Task::none();
        };
        if folders.is_empty() {
            return Task::none();
        }
        // It lacks a part that nobody can name.
        if explorer.is_partial() {
            return self.act(Message::AnalyseAgain);
        }
        explorer.to_read.add(folders, told);
        // The one that runs begins again with all of them.
        self.again = None;
        self.go_on_reading()
    }

    /// Reads what is still to be read, as soon as nothing is in the way: a question is
    /// about the analysis as it is.
    pub(super) fn go_on_reading(&mut self) -> Task<Message> {
        if self.again.is_some() || self.is_asking() {
            return Task::none();
        }
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        let to_read = &explorer.to_read;
        let Some(guard) = self.guard().filter(|_| !to_read.is_empty()) else {
            return Task::none();
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let mut left_out = self.prefs.left_out.clone();
        to_read.apply(&mut left_out);
        let events = again::start(
            explorer.shared_report(),
            to_read.folders.iter().cloned().collect(),
            left_out.into_iter().map(|one| one.path).collect(),
            guard,
            Arc::clone(&cancelled),
        );
        self.number += 1;
        let number = self.number;
        self.again = Some(Again {
            number,
            progress: Progress::default(),
            cancelled,
        });
        Task::run(events, move |event| Message::Again(number, event))
            .chain(Task::done(Message::AgainEnded(number)))
    }

    /// The chosen folder, or the one on screen.
    pub(super) fn read_part_again(&mut self) -> Task<Message> {
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        if self.is_asking() || explorer.travel().is_some() {
            return Task::none();
        }
        let path = explorer.tree().path(explorer.part_to_read());
        self.read_again(vec![path], Told::Difference)
    }

    /// Everything that is not what the analysis saw.
    pub(super) fn read_changed_again(&mut self) -> Task<Message> {
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        let folders = explorer.outdated();
        self.read_again(folders, Told::Difference)
    }

    /// What the question refused because it changed. It still waits, and can be asked
    /// about again once it is read.
    pub(super) fn read_refused_again(&mut self) -> Task<Message> {
        let Side::Basket(basket) = &self.side else {
            return Task::none();
        };
        let mut folders = basket.outdated();
        // Another analysis knows the others.
        if let Some(explorer) = self.analysis_at_hand() {
            let root = &explorer.report().request.root;
            folders.retain(|folder| folder.starts_with(root));
        }
        self.close_side();
        self.read_again(folders, Told::Difference)
    }

    /// Reads the folders around what came or went, in every analysis that has them.
    pub(super) fn read_around<'a>(
        &mut self,
        places: impl IntoIterator<Item = &'a Path>,
    ) -> Task<Message> {
        let around: BTreeSet<_> = places.into_iter().filter_map(Path::parent).collect();
        let mut begins_again = false;
        for explorer in self.analyses_mut() {
            let root = explorer.report().request.root.clone();
            let around = around.iter().filter(|folder| folder.starts_with(&root));
            let around: Vec<_> = around.map(|folder| folder.to_path_buf()).collect();
            if !explorer.is_partial() && !around.is_empty() {
                explorer.to_read.add(around, Told::Nothing);
                begins_again = true;
            }
        }
        if begins_again {
            self.again = None;
        }
        self.go_on_reading()
    }

    pub(super) fn again(&mut self, number: u64, event: again::Event) -> Task<Message> {
        let Some(again) = self.again.as_mut().filter(|again| again.number == number) else {
            return Task::none();
        };
        match event {
            again::Event::Progress(progress) => again.progress = progress,
            again::Event::Finished(report) => return self.was_read_again(report),
            again::Event::Failed(error) => {
                self.forget_to_read();
                if error != ScanError::Cancelled {
                    self.fail(error.message());
                }
            }
        }
        Task::none()
    }

    /// The thread died without an answer.
    pub(super) fn again_ended(&mut self, number: u64) {
        if self
            .again
            .as_ref()
            .is_some_and(|again| again.number == number)
        {
            self.forget_to_read();
            self.fail(t("scan_died").to_string());
        }
    }

    fn was_read_again(&mut self, report: Arc<Report>) -> Task<Message> {
        self.again = None;
        let (Some(guard), Screen::Ready(before)) = (self.guard(), &mut self.screen) else {
            return Task::none();
        };
        let work = std::mem::take(&mut before.to_read);
        self.count_from_now_on(&work);
        let Screen::Ready(before) = &mut self.screen else {
            return Task::none();
        };
        let mut now = Explorer::new(report, guard.protection, &self.prefs);
        now.resume(before);
        now.take_copies_of(before);
        if before.is_chosen_day() {
            now.compare_with(before.baseline().map(|since| since.column));
        }
        if let Some(travel) = before.travel() {
            now.travel_to(travel.column);
        }
        let size = |explorer: &Explorer, path: &Path| {
            let tree = explorer.tree();
            tree.find(path).map_or(0, |node| tree.node(node).size)
        };
        let told = (!work.told.is_empty()).then(|| {
            let folders: Vec<_> = work.told.iter().collect();
            let old: u64 = folders.iter().map(|path| size(before, path)).sum();
            let new: u64 = folders.iter().map(|path| size(&now, path)).sum();
            let name = match folders.as_slice() {
                [only] => wording::visible(only.file_name().unwrap_or(only.as_os_str())),
                several => wording::count("folders", several.len() as u64),
            };
            let key = match new.cmp(&old) {
                std::cmp::Ordering::Less => "again_less",
                std::cmp::Ordering::Equal => "again_same",
                std::cmp::Ordering::Greater => "again_more",
            };
            let size = wording::size(new.abs_diff(old));
            t_with(key, &[("name", &name), ("size", &size)])
        });
        **before = now;
        let followed = self.follow_new_tree();
        let told = match told {
            Some(told) if self.notice.as_ref().is_none_or(|notice| !notice.is_error) => {
                self.tell(told)
            }
            _ => Task::none(),
        };
        Task::batch([followed, told])
    }

    /// Another tree took the place of the one on screen: everything has other numbers.
    pub(super) fn follow_new_tree(&mut self) -> Task<Message> {
        self.menu = None;
        self.carried = None;
        self.look_number += 1;
        if let Some(finder) = &mut self.finder {
            finder.found = None;
        }
        self.keep_ticks_in_sight();
        Task::batch([self.follow_waiting(), self.search_again()])
    }

    /// Nobody sends to the bin what is out of sight: only what the list on screen still
    /// has stays ticked.
    fn keep_ticks_in_sight(&mut self) {
        let is_list = self.shows_a_list();
        let is_finding = self.finder.as_ref().is_some_and(|one| !one.is_empty());
        let Screen::Ready(explorer) = &mut self.screen else {
            return;
        };
        if matches!(self.side, Side::Caches(_)) {
            explorer.keep_ticked_caches();
        } else if !is_list {
            explorer.untick_all();
        } else if is_finding && explorer.stage != Stage::LargeFiles {
            // The search that begins will tell.
            explorer.keep_ticked(|_| true);
        } else {
            let lines: HashSet<_> = explorer.lines().iter().copied().collect();
            explorer.keep_ticked(|node| lines.contains(&node));
        }
    }

    /// Takes the folders that were read off the list of those to leave out.
    pub(super) fn count_from_now_on(&mut self, read: &ToRead) {
        if !read.counted.is_empty() {
            let read = read.clone();
            self.edit(move |prefs| read.apply(&mut prefs.left_out));
        }
    }

    /// Counts a folder again once it is read. `inner` stays left out in it.
    pub(super) fn count_once_read(&mut self, path: &Path, inner: Vec<LeftOut>) -> Task<Message> {
        if let Screen::Ready(explorer) = &mut self.screen {
            explorer.to_read.count(path, inner);
        }
        self.read_again(vec![path.to_path_buf()], Told::Nothing)
    }

    pub(super) fn stop_again(&mut self) -> Task<Message> {
        if self.again.is_none() {
            return Task::none();
        }
        self.forget_to_read();
        self.tell(t("again_cancelled").to_string())
    }

    /// Nothing is read after all. What was left out still is, and Ctrl+Z can count it
    /// again as before.
    fn forget_to_read(&mut self) {
        self.again = None;
        let Screen::Ready(explorer) = &mut self.screen else {
            return;
        };
        let work = std::mem::take(&mut explorer.to_read);
        for (path, inner) in work.counted {
            let is_it = |undo: &Undo| matches!(undo, Undo::LeaveOut(other, _) if *other == path);
            if !self.undo.iter().any(is_it) {
                self.undo.push(Undo::LeaveOut(path, inner));
            }
        }
    }

    /// The user comes back: other programs may have worked meanwhile.
    pub(super) fn look_at_the_disk(&mut self) -> Task<Message> {
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        // The past stays as it was, and the user stays in it.
        let is_past = explorer.travel().is_some();
        if self.again.is_some() || self.is_asking() || explorer.is_partial() || is_past {
            return Task::none();
        }
        self.look_number += 1;
        let number = self.look_number;
        let tops = explorer.report().tops.clone();
        Task::run(changed::look(tops, explorer.on_screen()), move |news| {
            Message::Looked(number, news)
        })
    }

    pub(super) fn looked(&mut self, number: u64, news: &News) -> Task<Message> {
        if number != self.look_number || self.is_asking() || self.again.is_some() {
            return Task::none();
        }
        let Screen::Ready(explorer) = &mut self.screen else {
            return Task::none();
        };
        if explorer.travel().is_some() {
            return Task::none();
        }
        let was_there = explorer.away().is_empty();
        let is_news = explorer.learn(news);
        // Nobody knows what they hold now.
        let tree = explorer.tree();
        let back = news.back.iter().map(|node| tree.path(*node)).collect();
        let followed = if is_news {
            self.menu = None;
            self.carried = None;
            self.prune_found();
            Task::batch([self.follow_waiting(), self.search_again()])
        } else {
            Task::none()
        };
        let told = match news.away.first() {
            Some(place) if was_there => {
                let place = wording::short(place);
                self.tell(t_with("disk_is_away", &[("path", &place)]))
            }
            _ => Task::none(),
        };
        Task::batch([followed, told, self.read_again(back, Told::Nothing)])
    }
}
