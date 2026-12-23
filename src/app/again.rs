//! The analysis stays true: folders that are read again, and a look at what is on
//! screen when the user comes back to the window.

use super::explorer::Explorer;
use super::{App, Message, Screen, Side};
use crate::engine::again;
use crate::engine::analysis::Report;
use crate::engine::changed::{self, News};
use crate::engine::scan::{Progress, ScanError};
use crate::engine::tree::NodeId;
use crate::i18n::{t, t_with};
use crate::wording;
use iced::Task;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Folders that are being read again, under the analysis on screen.
#[derive(Debug)]
pub struct Again {
    number: u64,
    folders: Vec<PathBuf>,
    /// What to say at the end.
    told: Told,
    pub progress: Progress,
    cancelled: Arc<AtomicBool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// What became of the size.
    Difference,
    /// Something else was said already.
    Nothing,
}

impl Drop for Again {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

impl App {
    /// The folders that are read again, in the analysis on screen.
    pub fn read_now(&self, explorer: &Explorer) -> HashSet<NodeId> {
        let folders = self.again.iter().flat_map(|again| &again.folders);
        folders
            .filter_map(|folder| explorer.tree().find(folder))
            .collect()
    }

    /// Reads folders of the analysis again. The view stays as it is, and nothing goes
    /// to the history.
    pub(super) fn read_again(&mut self, folders: Vec<PathBuf>, told: Told) -> Task<Message> {
        if self.is_asking() || folders.is_empty() {
            return Task::none();
        }
        let Some(guard) = self.guard() else {
            return Task::none();
        };
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        // It lacks a part that nobody can name.
        if explorer.is_partial() {
            return self.act(Message::AnalyseAgain);
        }
        self.number += 1;
        let number = self.number;
        let cancelled = Arc::new(AtomicBool::new(false));
        let events = again::start(
            explorer.shared_report(),
            folders.clone(),
            self.prefs.left_out_paths().collect(),
            guard,
            Arc::clone(&cancelled),
        );
        // The one before is dropped, which stops it.
        self.again = Some(Again {
            number,
            folders,
            told,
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
        if explorer.travel().is_some() {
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

    pub(super) fn again(&mut self, number: u64, event: again::Event) -> Task<Message> {
        let Some(again) = self.again.as_mut().filter(|again| again.number == number) else {
            return Task::none();
        };
        match event {
            again::Event::Progress(progress) => again.progress = progress,
            again::Event::Finished(report) => return self.was_read_again(report),
            again::Event::Failed(error) => {
                self.again = None;
                if error == ScanError::Cancelled {
                    return self.tell(t("again_cancelled").to_string());
                }
                self.fail(error.message());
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
            self.again = None;
            self.fail(t("scan_died").to_string());
        }
    }

    fn was_read_again(&mut self, report: Arc<Report>) -> Task<Message> {
        let (Some(again), Some(guard)) = (self.again.take(), self.guard()) else {
            return Task::none();
        };
        let Screen::Ready(before) = &mut self.screen else {
            return Task::none();
        };
        let mut now = Explorer::new(report, guard.protection, &self.prefs);
        now.resume(before);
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
        let told = (again.told == Told::Difference).then(|| {
            let old: u64 = again.folders.iter().map(|path| size(before, path)).sum();
            let new: u64 = again.folders.iter().map(|path| size(&now, path)).sum();
            let name = match again.folders.as_slice() {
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
        if matches!(self.side, Side::Caches(_)) {
            let below = now.caches_below();
            now.list_caches(below);
        }
        **before = now;
        // They are about parts that have other numbers now.
        self.menu = None;
        self.carried = None;
        self.look_number += 1;
        let gone = self.follow_waiting();
        let found = self.search_again();
        let told = match told {
            Some(told) if self.notice.as_ref().is_none_or(|notice| !notice.is_error) => {
                self.tell(told)
            }
            _ => Task::none(),
        };
        Task::batch([gone, found, told])
    }

    pub(super) fn stop_again(&mut self) {
        if let Some(again) = &self.again {
            again.cancelled.store(true, Ordering::Relaxed);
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
        let root = explorer.report().request.root.clone();
        Task::run(changed::look(root, explorer.on_screen()), move |news| {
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
        if explorer.travel().is_none() && explorer.learn(news) {
            self.menu = None;
            self.carried = None;
            return self.follow_waiting();
        }
        Task::none()
    }
}
