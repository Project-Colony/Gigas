//! Files with the same content: where to look, the search, and what becomes of each
//! group. It belongs to an analysis, and goes on while the user looks at something
//! else.

use super::explorer::{Explorer, Stage};
use super::{App, Message, SIDE, Screen, Side};
use crate::engine::bin::{Original, Refusal};
use crate::engine::copies::search::{self, Found, Progress, Step, Wanted};
use crate::engine::copies::share::{self, Job, Shared, Trouble};
use crate::engine::copies::{Group, Twin};
use crate::engine::tree::{NodeId, Tree};
use crate::i18n::{t, t_with};
use crate::screens;
use crate::ui::rows;
use crate::wording;
use iced::Task;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the user does with identical files.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// Shows where to look, how far the search is, or what it gave.
    Open,
    /// The same with this folder alone, chosen already.
    LookIn(PathBuf),
    /// The copies of one file: the analysed folder is searched for files of its length,
    /// then its group is pointed at.
    CopiesOf(PathBuf, u64),
    /// Adds a folder to look into, or takes it out.
    Folder(PathBuf),
    /// The least length of a file.
    Minimum(u64),
    Search,
    StopSearch,
    /// Back to the folders, for another search.
    ChooseAgain,
    /// Back to what the last search gave.
    BackToResults,
    /// Goes to a group in the list, and into it the second time.
    Point(u32),
    OpenGroup(u32),
    CloseGroup,
    TickGroup(u32),
    TickAllGroups,
    /// This file stays, and not the one that was proposed.
    Keep(PathBuf),
    /// A file that goes to the bin.
    Tick(PathBuf),
    /// All those of the group that can go, or none.
    TickOthers,
    Share,
    StopSharing,
    SetAside,
    /// The copies in too much of every ticked group, next to the bin: the kept file of
    /// each stays.
    SetTickedAside,
}

#[derive(Debug)]
pub struct Copies {
    pub folders: Vec<PathBuf>,
    pub minimum: u64,
    /// The folders are on screen, though there may be results.
    is_choosing: bool,
    /// The file whose group is pointed at once the search ends.
    wanted: Option<PathBuf>,
    search: Option<Searching>,
    results: Option<Results>,
}

impl Copies {
    pub const MINIMA: [u64; 4] = [1 << 20, 10 << 20, 100 << 20, 1 << 30];
}

impl Default for Copies {
    fn default() -> Self {
        Self {
            folders: Vec::new(),
            minimum: Self::MINIMA[0],
            is_choosing: true,
            wanted: None,
            search: None,
            results: None,
        }
    }
}

/// A search that runs.
#[derive(Debug)]
pub struct Searching {
    number: u64,
    pub progress: Progress,
    stopped: Arc<AtomicBool>,
}

impl Drop for Searching {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
    }
}

/// What the last search gave, as it is now.
#[derive(Debug, Default)]
pub struct Results {
    pub found: Found,
    /// The groups that are ticked, to share their space.
    pub ticked: HashSet<u32>,
    /// The group whose files are listed.
    open: Option<u32>,
    /// The files of it that go to the bin.
    pub leaving: HashSet<PathBuf>,
    /// Why files did not share their space.
    pub troubles: HashMap<PathBuf, Trouble>,
    pub sharing: Option<Sharing>,
    /// The space that sharing gave back, at most.
    pub returned: u64,
    /// The files, and the folders around them.
    around: HashSet<NodeId>,
    /// The same for the open group.
    around_open: HashSet<NodeId>,
    pub weight: Weight,
}

/// The sums over all the groups. Kept, because there can be thousands of them, and the
/// window needs these for each frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Weight {
    /// The space that the files take for nothing.
    pub doubled: u64,
    /// What sharing would give back, for all of them and for those that are ticked.
    pub to_share: u64,
    pub ticked: u64,
}

/// Files that are being made to use the same blocks.
#[derive(Debug)]
pub struct Sharing {
    number: u64,
    /// In bytes that were compared.
    pub done: u64,
    pub total: u64,
    returned: u64,
    troubles: usize,
    stopped: Arc<AtomicBool>,
}

impl Drop for Sharing {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
    }
}

/// What is on screen.
pub enum Page<'a> {
    Folders,
    Searching(&'a Searching),
    Groups(&'a Results),
    Group(&'a Results, &'a Group),
}

impl Results {
    pub fn group(&self, number: u32) -> Option<&Group> {
        let mut groups = self.found.groups.iter();
        groups.find(|group| group.number == number)
    }

    fn group_mut(&mut self, number: u32) -> Option<&mut Group> {
        let mut groups = self.found.groups.iter_mut();
        groups.find(|group| group.number == number)
    }

    /// Adds the groups up again. To call after each change.
    fn weigh(&mut self) {
        self.weight = Weight::default();
        for group in &self.found.groups {
            let gain = group.gain_of_sharing();
            self.weight.doubled += group.doubled();
            self.weight.to_share += gain;
            if self.ticked.contains(&group.number) {
                self.weight.ticked += gain;
            }
        }
    }

    /// Whether `node` is one of the files on screen, or holds one.
    pub fn is_about(&self, node: NodeId) -> bool {
        match self.open {
            Some(_) => self.around_open.contains(&node),
            None => self.around.contains(&node),
        }
    }

    /// Opens the group with this number.
    fn enter(&mut self, tree: &Tree, number: u32) {
        self.open = Some(number);
        self.leaving.clear();
        self.look_around_open(tree);
    }

    fn look_around_open(&mut self, tree: &Tree) {
        let group = self.open.and_then(|open| self.group(open));
        let twins = group.into_iter().flat_map(|group| &group.twins);
        self.around_open = around(tree, twins);
    }

    /// Forgets the files that `is_gone` accepts, and the groups that are none any more.
    fn forget(&mut self, tree: &Tree, is_gone: impl Fn(&Twin) -> bool) {
        self.found.groups.retain_mut(|group| group.forget(&is_gone));
        let there: HashSet<_> = self.found.groups.iter().map(|group| group.number).collect();
        self.ticked.retain(|number| there.contains(number));
        self.open = self.open.filter(|number| there.contains(number));
        let twins = self.found.groups.iter().flat_map(|group| &group.twins);
        let paths: HashSet<_> = twins.clone().map(|twin| &twin.path).collect();
        self.leaving.retain(|path| paths.contains(path));
        self.troubles.retain(|path, _| paths.contains(path));
        self.around = around(tree, twins);
        self.look_around_open(tree);
        self.weigh();
    }

    /// Finds the files in a new tree. Those that it does not have are gone, and those that
    /// have another length or date are not what was compared any more.
    fn follow(&mut self, tree: &Tree) {
        let groups = &mut self.found.groups;
        let twins = groups.iter_mut().flat_map(|group| &mut group.twins);
        let mut twins: Vec<_> = twins.collect();
        let nodes = tree.find_each(twins.iter().map(|twin| twin.path.as_path()));
        for (twin, node) in twins.iter_mut().zip(nodes) {
            let sealed = node.map(|node| (node, tree.node(node).seal));
            let sealed = sealed.filter(|(_, seal)| twin.is_sealed(*seal));
            twin.node = sealed.map(|(node, _)| node);
            twin.seal = sealed.map_or(twin.seal, |(_, seal)| seal);
        }
        self.forget(tree, |twin| twin.node.is_none());
    }
}

/// The files, and the folders around them.
fn around<'a>(tree: &Tree, twins: impl Iterator<Item = &'a Twin>) -> HashSet<NodeId> {
    let mut around = HashSet::new();
    for node in twins.filter_map(|twin| twin.node) {
        for one in std::iter::once(node).chain(tree.ancestors(node)) {
            if !around.insert(one) {
                break;
            }
        }
    }
    around
}

impl Copies {
    pub fn page(&self) -> Page<'_> {
        if let Some(search) = &self.search {
            return Page::Searching(search);
        }
        match &self.results {
            Some(results) if !self.is_choosing => {
                match results.open.and_then(|open| results.group(open)) {
                    Some(group) => Page::Group(results, group),
                    None => Page::Groups(results),
                }
            }
            _ => Page::Folders,
        }
    }

    /// What the last search gave, whatever is on screen.
    pub fn results(&self) -> Option<&Results> {
        self.results.as_ref()
    }

    pub fn search(&self) -> Option<&Searching> {
        self.search.as_ref()
    }

    /// Whether a folder will be looked into, on its own or with the one around it.
    pub fn looks_in(&self, folder: &Path) -> bool {
        self.folders.iter().any(|chosen| folder.starts_with(chosen))
    }

    /// Adds a folder, which takes in those that it holds, or takes it out.
    fn choose(&mut self, folder: PathBuf) {
        if let Some(index) = self.folders.iter().position(|chosen| *chosen == folder) {
            self.folders.remove(index);
        } else if !self.looks_in(&folder) {
            self.folders.retain(|chosen| !chosen.starts_with(&folder));
            self.folders.push(folder);
        }
    }

    /// Forgets what left the tree.
    pub fn forget(&mut self, tree: &Tree, gone: &HashSet<NodeId>) {
        if let Some(results) = &mut self.results {
            results.forget(tree, |twin| {
                twin.node.is_none_or(|node| gone.contains(&node))
            });
        }
    }

    /// Goes on with another tree of the same place.
    pub fn follow(&mut self, tree: &Tree) {
        self.folders.retain(|folder| tree.find(folder).is_some());
        if let Some(results) = &mut self.results {
            results.follow(tree);
        }
    }

    #[cfg(test)]
    pub fn with(found: Found, tree: &Tree) -> Self {
        let mut copies = Self {
            is_choosing: false,
            results: Some(Results {
                found,
                ..Results::default()
            }),
            ..Self::default()
        };
        copies.follow(tree);
        copies
    }

    #[cfg(test)]
    pub fn searching(progress: Progress) -> Self {
        Self {
            search: Some(Searching {
                number: 0,
                progress,
                stopped: Arc::default(),
            }),
            ..Self::default()
        }
    }
}

/// A folder that can be looked into.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub path: PathBuf,
    pub node: NodeId,
}

impl App {
    /// The copies of the analysis on screen.
    fn copies_mut(&mut self) -> Option<&mut Copies> {
        match &mut self.screen {
            Screen::Ready(explorer) => Some(&mut explorer.copies),
            _ => None,
        }
    }

    fn results_mut(&mut self) -> Option<&mut Results> {
        self.copies_mut()?.results.as_mut()
    }

    /// The folders to choose from: the one on screen, those of the user and those that
    /// were chosen, then what the circle shows, each time the largest first. Never a whole disk or the whole home
    /// folder, where programs have thousands of files that are the same.
    pub fn places_to_search(&self, explorer: &Explorer) -> Vec<Place> {
        let tree = explorer.tree();
        let is_a_folder = |node: &NodeId| tree.node(*node).is_folder();
        let personal = self.places.iter().flat_map(|places| &places.personal);
        let chosen = explorer.copies.folders.iter();
        let known = personal
            .chain(chosen)
            .filter_map(|path| tree.find(path))
            .filter(is_a_folder);
        let on_screen = tree.children(explorer.folder()).iter().copied();
        let on_screen = explorer.chosen().into_iter().chain(on_screen);
        let mut seen = HashSet::new();
        std::iter::once(explorer.folder())
            .chain(explorer.by_size(known))
            .chain(explorer.by_size(on_screen))
            .filter(is_a_folder)
            .filter(|node| seen.insert(*node))
            .map(|node| (node, tree.path(node)))
            .filter(|(_, path)| !self.is_too_much(path))
            .map(|(node, path)| Place { node, path })
            .collect()
    }

    /// Whether a folder is a whole disk, the home folder, or holds it.
    fn is_too_much(&self, folder: &Path) -> bool {
        let mut disks = self.disks.iter().flatten();
        let places = self.places.as_ref();
        places.is_some_and(|places| places.home.starts_with(folder))
            || folder.parent().is_none()
            || disks.any(|disk| disk.root == folder || disk.parts.iter().any(|one| one == folder))
    }

    /// Whether the search for copies is offered for a part, in its menu.
    pub fn can_look_for_copies(&self, explorer: &Explorer, node: NodeId, path: &Path) -> bool {
        explorer.tree().node(node).is_folder()
            && !explorer.is_partial()
            && !self.is_too_much(path)
            && explorer.closed_to_search(node).is_none()
    }

    pub(super) fn ask_copies(&mut self, ask: Ask) -> Task<Message> {
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        if self.is_asking() {
            return Task::none();
        }
        if explorer.is_partial() {
            return self.tell(t("refusal_partial").to_string());
        }
        match ask {
            Ask::Open => self.show_copies(),
            Ask::LookIn(folder) => {
                self.show_copies();
                if let Some(copies) = self.copies_mut().filter(|copies| copies.search.is_none()) {
                    copies.is_choosing = true;
                    copies.folders = vec![folder.clone()];
                }
                return self.point_at_place(&folder);
            }
            Ask::CopiesOf(file, length) => {
                let root = explorer.report().request.root.clone();
                self.show_copies();
                if let Some(copies) = self.copies_mut().filter(|copies| copies.search.is_none()) {
                    copies.folders = vec![root];
                    copies.minimum = length.max(1);
                    copies.wanted = Some(file);
                }
                return self.ask_copies(Ask::Search);
            }
            Ask::Folder(folder) => {
                if let Some(copies) = self.copies_mut() {
                    copies.choose(folder.clone());
                }
                return self.point_at_place(&folder);
            }
            Ask::Minimum(minimum) => {
                if let Some(copies) = self.copies_mut() {
                    copies.minimum = minimum;
                }
            }
            Ask::Search => return self.search_copies(),
            Ask::StopSearch => {
                if let Some(search) = self.copies_mut().and_then(|copies| copies.search.as_ref()) {
                    search.stopped.store(true, Ordering::Relaxed);
                }
            }
            Ask::ChooseAgain | Ask::BackToResults => {
                if let Some(copies) = self.copies_mut() {
                    copies.is_choosing = ask == Ask::ChooseAgain;
                }
                self.go_to_line(0);
            }
            Ask::Point(number) => return self.point_at_group(number),
            Ask::OpenGroup(number) => return self.open_group(number),
            Ask::CloseGroup => return self.close_group(),
            Ask::TickGroup(number) => {
                if let Some(results) = self.results_mut()
                    && !results.ticked.remove(&number)
                    && results
                        .group(number)
                        .is_some_and(|group| group.gain_of_sharing() > 0)
                {
                    results.ticked.insert(number);
                }
                if let Some(results) = self.results_mut() {
                    results.weigh();
                }
                return self.point_at_line_of(number);
            }
            Ask::TickAllGroups => {
                if let Some(results) = self.results_mut() {
                    let groups = results.found.groups.iter();
                    let can = groups.filter(|group| group.gain_of_sharing() > 0);
                    let all: HashSet<_> = can.map(|group| group.number).collect();
                    results.ticked = if results.ticked == all {
                        HashSet::new()
                    } else {
                        all
                    };
                    results.weigh();
                }
            }
            Ask::Keep(path) => {
                if let Some(results) = self.results_mut() {
                    results.leaving.remove(&path);
                    let open = results.open;
                    if let Some(group) = open.and_then(|open| results.group_mut(open)) {
                        group.keep(&path);
                    }
                    results.weigh();
                }
            }
            Ask::Tick(path) => self.tick_copy(path),
            Ask::TickOthers => self.tick_others(),
            Ask::Share => return self.share_copies(),
            Ask::StopSharing => {
                if let Some(sharing) = self.results_mut().and_then(|one| one.sharing.as_ref()) {
                    sharing.stopped.store(true, Ordering::Relaxed);
                }
            }
            Ask::SetAside => return self.set_copies_aside(),
            Ask::SetTickedAside => return self.set_ticked_copies_aside(),
        }
        Task::none()
    }

    fn show_copies(&mut self) {
        // The field in the centre would cover what is written there.
        self.finder = None;
        self.open_side(Side::Copies(0));
    }

    fn go_to_line(&mut self, line: usize) {
        if matches!(self.side, Side::Copies(_)) {
            self.side = Side::Copies(line);
            self.side_offset = 0.0;
        }
    }

    /// How many lines the list on screen has.
    pub fn copy_lines(&self, explorer: &Explorer) -> usize {
        match explorer.copies.page() {
            Page::Folders => self.places_to_search(explorer).len(),
            Page::Searching(_) => 0,
            Page::Groups(results) => results.found.groups.len(),
            Page::Group(_, group) => group.twins.len(),
        }
    }

    /// Puts the arrows on a line, and scrolls to it.
    fn point_at(&mut self, line: Option<usize>) -> Task<Message> {
        let (Some(line), Side::Copies(own)) = (line, &mut self.side) else {
            return Task::none();
        };
        *own = line;
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        rows::reveal(SIDE, screens::copies::heights(self, explorer).place(line))
    }

    fn point_at_place(&mut self, folder: &Path) -> Task<Message> {
        let line = match &self.screen {
            Screen::Ready(explorer) if matches!(explorer.copies.page(), Page::Folders) => {
                let places = self.places_to_search(explorer);
                places.iter().position(|place| place.path == folder)
            }
            _ => None,
        };
        self.point_at(line)
    }

    fn line_of(&self, number: u32) -> Option<usize> {
        let Screen::Ready(explorer) = &self.screen else {
            return None;
        };
        match explorer.copies.page() {
            Page::Groups(results) => {
                let mut groups = results.found.groups.iter();
                groups.position(|group| group.number == number)
            }
            _ => None,
        }
    }

    fn point_at_line_of(&mut self, number: u32) -> Task<Message> {
        let line = self.line_of(number);
        self.point_at(line)
    }

    fn point_at_group(&mut self, number: u32) -> Task<Message> {
        let line = self.line_of(number);
        if line.is_some_and(|line| matches!(self.side, Side::Copies(own) if own == line)) {
            return self.open_group(number);
        }
        self.point_at(line)
    }

    /// A part of the circle was pressed: the list goes to what is about it.
    pub(super) fn follow_part_in_copies(&mut self, node: NodeId) -> Task<Message> {
        let (Side::Copies(at), Screen::Ready(explorer)) = (&self.side, &self.screen) else {
            return Task::none();
        };
        let line = match explorer.copies.page() {
            Page::Folders => {
                let places = self.places_to_search(explorer);
                places.iter().position(|place| place.node == node)
            }
            Page::Groups(results) => {
                let tree = explorer.tree();
                let is_in = |twin: &Twin| {
                    let mut around = twin
                        .node
                        .into_iter()
                        .chain(twin.node.into_iter().flat_map(|file| tree.ancestors(file)));
                    around.any(|one| one == node)
                };
                let groups = &results.found.groups;
                // The next one after the line, and around.
                let mut lines = (at + 1..groups.len()).chain(0..(at + 1).min(groups.len()));
                lines.find(|line| groups[*line].twins.iter().any(is_in))
            }
            Page::Searching(_) | Page::Group(..) => None,
        };
        self.point_at(line)
    }

    /// Lists the files of a group, on the line of the one that stays: Enter there changes
    /// nothing. The circle goes to a folder that holds them all.
    fn open_group(&mut self, number: u32) -> Task<Message> {
        let Screen::Ready(explorer) = &mut self.screen else {
            return Task::none();
        };
        let report = explorer.shared_report();
        let Some(results) = &mut explorer.copies.results else {
            return Task::none();
        };
        let Some(group) = results.group(number) else {
            return Task::none();
        };
        let nodes: Vec<_> = group.twins.iter().filter_map(|twin| twin.node).collect();
        let kept = group.kept;
        results.enter(&report.scan.tree, number);
        drop(report);
        if explorer.stage == Stage::Circle {
            explorer.show_all_of(&nodes);
        }
        self.go_to_line(0);
        self.point_at(Some(kept))
    }

    /// Back to the list, on the line of the group. False when none is open.
    pub(super) fn has_open_group(&self) -> bool {
        matches!(&self.screen, Screen::Ready(explorer)
            if matches!(explorer.copies.page(), Page::Group(..)))
    }

    pub(super) fn close_group(&mut self) -> Task<Message> {
        let Some(results) = self.results_mut() else {
            return Task::none();
        };
        results.leaving.clear();
        let Some(number) = results.open.take() else {
            return Task::none();
        };
        self.point_at_line_of(number)
    }

    fn search_copies(&mut self) -> Task<Message> {
        let Some(guard) = self.guard() else {
            return Task::none();
        };
        let Screen::Ready(explorer) = &mut self.screen else {
            return Task::none();
        };
        let report = explorer.shared_report();
        let copies = &mut explorer.copies;
        let is_sharing = copies
            .results
            .as_ref()
            .is_some_and(|one| one.sharing.is_some());
        if copies.folders.is_empty() || copies.search.is_some() || is_sharing {
            return Task::none();
        }
        self.number += 1;
        let number = self.number;
        let stopped = Arc::new(AtomicBool::new(false));
        let wanted = Wanted {
            folders: copies.folders.clone(),
            minimum: copies.minimum,
        };
        copies.search = Some(Searching {
            number,
            progress: Progress {
                step: Step::Lengths,
                done: 0,
                total: 0,
            },
            stopped: Arc::clone(&stopped),
        });
        copies.is_choosing = false;
        self.go_to_line(0);
        Task::run(
            search::start(report, guard, wanted, stopped),
            move |event| Message::CopiesSearched(number, Some(event)),
        )
        .chain(Task::done(Message::CopiesSearched(number, None)))
    }

    /// Takes in what the search `number` says. `None` once its thread ended.
    pub(super) fn copies_searched(
        &mut self,
        number: u64,
        event: Option<search::Event>,
    ) -> Task<Message> {
        let is_it = |explorer: &Explorer| {
            let search = explorer.copies.search.as_ref();
            search.is_some_and(|search| search.number == number)
        };
        // The user may look at something else meanwhile.
        let is_seen = matches!(self.side, Side::Copies(_))
            && matches!(&self.screen, Screen::Ready(explorer) if is_it(explorer));
        let Some(explorer) = self.analyses_mut().find(|one| is_it(one)) else {
            return Task::none();
        };
        match event {
            Some(search::Event::Progress(progress)) => {
                if let Some(search) = &mut explorer.copies.search {
                    search.progress = progress;
                }
                Task::none()
            }
            Some(search::Event::Found(found)) => {
                explorer.take_found(found);
                if let Some(file) = explorer.copies.wanted.take() {
                    let results = explorer.copies.results.iter();
                    let mut groups = results.flat_map(|results| &results.found.groups);
                    let group =
                        groups.find(|group| group.twins.iter().any(|twin| twin.path == file));
                    let number = group.map(|group| group.number);
                    if is_seen {
                        return match number {
                            Some(number) => self.point_at_group(number),
                            None => self.tell(t("copies_of_none").to_string()),
                        };
                    }
                }
                let results = explorer.copies.results.iter();
                let groups = results.flat_map(|results| &results.found.groups);
                let count = groups.clone().count();
                if !is_seen {
                    return self.tell(wording::count("copies_ready", count as u64));
                }
                let twins = groups.flat_map(|group| &group.twins);
                let nodes: Vec<_> = twins.filter_map(|twin| twin.node).collect();
                if explorer.stage == Stage::Circle {
                    explorer.show_all_of(&nodes);
                }
                self.go_to_line(0);
                Task::none()
            }
            None => {
                // It was stopped before anything was sure.
                explorer.copies.search = None;
                explorer.copies.is_choosing = explorer.copies.results.is_none();
                self.tell(t("copies_stopped").to_string())
            }
        }
    }

    /// The files of a group that can still go to the bin.
    pub fn free_to_go<'a>(&self, group: &'a Group) -> impl Iterator<Item = &'a Twin> {
        let twins = group.others().filter(|twin| twin.stays.is_none());
        twins.filter(|twin| self.waiting.holding(&twin.path).is_none())
    }

    fn free_paths(&self) -> HashSet<PathBuf> {
        let page = match &self.screen {
            Screen::Ready(explorer) => explorer.copies.page(),
            _ => return HashSet::new(),
        };
        match page {
            Page::Group(_, group) => self.free_to_go(group).map(|twin| twin.path.clone()),
            _ => return HashSet::new(),
        }
        .collect()
    }

    fn tick_copy(&mut self, path: PathBuf) {
        let can = self.free_paths().contains(&path);
        if let Some(results) = self.results_mut()
            && can
            && !results.leaving.remove(&path)
        {
            results.leaving.insert(path);
        }
    }

    fn tick_others(&mut self) {
        let all = self.free_paths();
        if let Some(results) = self.results_mut() {
            results.leaving = if results.leaving == all {
                HashSet::new()
            } else {
                all
            };
        }
    }

    /// Shares the space of the group on screen, or of those that are ticked.
    fn share_copies(&mut self) -> Task<Message> {
        self.number += 1;
        let number = self.number;
        let Some(results) = self.results_mut().filter(|one| one.sharing.is_none()) else {
            return Task::none();
        };
        let groups = results.found.groups.iter();
        let chosen = groups.filter(|group| match results.open {
            Some(open) => group.number == open,
            None => results.ticked.contains(&group.number),
        });
        let jobs: Vec<_> = chosen.filter_map(Job::new).collect();
        if jobs.is_empty() {
            return Task::none();
        }
        results.troubles.clear();
        let stopped = Arc::new(AtomicBool::new(false));
        results.sharing = Some(Sharing {
            number,
            done: 0,
            total: 0,
            returned: 0,
            troubles: 0,
            stopped: Arc::clone(&stopped),
        });
        Task::run(share::start(jobs, stopped), move |event| {
            Message::CopiesShared(number, Some(event))
        })
        .chain(Task::done(Message::CopiesShared(number, None)))
    }

    /// Takes in what the sharing `number` says. `None` once its thread ended.
    pub(super) fn copies_shared(
        &mut self,
        number: u64,
        event: Option<share::Event>,
    ) -> Task<Message> {
        let is_seen = matches!(self.side, Side::Copies(_));
        let is_it = |results: &&mut Results| {
            let sharing = results.sharing.as_ref();
            sharing.is_some_and(|sharing| sharing.number == number)
        };
        let mut all = self
            .analyses_mut()
            .filter_map(|one| one.copies.results.as_mut());
        let Some(results) = all.find(is_it) else {
            return Task::none();
        };
        drop(all);
        match event {
            Some(share::Event::Progress { done, total }) => {
                if let Some(sharing) = &mut results.sharing {
                    (sharing.done, sharing.total) = (done, total);
                }
                Task::none()
            }
            Some(share::Event::Group(shared)) => {
                results.take_shared(shared);
                Task::none()
            }
            None => {
                let Some(sharing) = results.sharing.take() else {
                    return Task::none();
                };
                // The list says it when it went well.
                if is_seen && sharing.returned > 0 && sharing.troubles == 0 {
                    return Task::none();
                }
                let size = wording::size(sharing.returned);
                let told = match (sharing.returned, sharing.troubles) {
                    (0, 0) => t("share_stopped").to_string(),
                    (0, _) => t("share_nothing").to_string(),
                    _ => t_with("share_done", &[("size", &size)]),
                };
                self.tell(told)
            }
        }
    }

    /// Puts the ticked files of the group on screen next to the bin. The kept one stays,
    /// so they are never all of them.
    fn set_copies_aside(&mut self) -> Task<Message> {
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        let Page::Group(results, group) = explorer.copies.page() else {
            return Task::none();
        };
        let kept = group.kept();
        if let Some(holder) = self.waiting.holding(&kept.path) {
            let path = wording::short(holder);
            return self.tell(t_with("copies_kept_waits", &[("path", &path)]));
        }
        let original = Original {
            path: kept.path.clone(),
            stamp: kept.stamp.clone(),
        };
        let leaving = group.others();
        let leaving =
            leaving.filter(|twin| results.leaving.contains(&twin.path) && twin.stays.is_none());
        let items: Vec<_> = leaving
            .filter_map(|twin| {
                let node = twin.node?;
                let candidate = explorer.candidate(node);
                Some((node, candidate.in_place_of(original.clone())))
            })
            .collect();
        if items.is_empty() {
            return Task::none();
        }
        let refused = self.set_candidates_aside(items);
        if let Some(refused) = refused {
            return self.tell(refused);
        }
        match self.next_to_sort() {
            Some(next) => self.open_group(next),
            None => self.close_group(),
        }
    }

    /// The same for every ticked group of the list: its files that can go, beside the one
    /// to keep.
    fn set_ticked_copies_aside(&mut self) -> Task<Message> {
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        let Page::Groups(results) = explorer.copies.page() else {
            return Task::none();
        };
        let mut items = Vec::new();
        let mut kept_waits = None;
        for group in &results.found.groups {
            if !results.ticked.contains(&group.number) {
                continue;
            }
            let kept = group.kept();
            if let Some(holder) = self.waiting.holding(&kept.path) {
                kept_waits = Some(wording::short(holder));
                continue;
            }
            let original = Original {
                path: kept.path.clone(),
                stamp: kept.stamp.clone(),
            };
            items.extend(self.free_to_go(group).filter_map(|twin| {
                let node = twin.node?;
                let candidate = explorer.candidate(node);
                Some((node, candidate.in_place_of(original.clone())))
            }));
        }
        let refused = if items.is_empty() {
            None
        } else {
            self.set_candidates_aside(items)
        };
        let told = refused
            .or_else(|| kept_waits.map(|path| t_with("copies_kept_waits", &[("path", &path)])));
        told.map_or(Task::none(), |text| self.tell(text))
    }

    pub fn copies_that_wait(&self) -> u64 {
        let items = self.waiting.items().iter();
        let copies = items.filter(|item| item.candidate.copy_of.is_some());
        copies.count() as u64
    }

    /// The group after the open one that takes space for nothing and has a file that can
    /// go.
    fn next_to_sort(&self) -> Option<u32> {
        let Screen::Ready(explorer) = &self.screen else {
            return None;
        };
        let results = explorer.copies.results.as_ref()?;
        let mut groups = results.found.groups.iter();
        groups.find(|group| Some(group.number) == results.open)?;
        let next =
            groups.find(|group| !group.is_shared() && self.free_to_go(group).next().is_some());
        next.map(|group| group.number)
    }

    /// Why a part cannot wait next to the bin: a copy that waits needs it.
    pub(super) fn needed_by_a_copy(&self, path: &Path) -> Option<Refusal> {
        let copy = self.waiting.copy_that_needs(path)?;
        Some(Refusal::KeptFor(copy.to_path_buf()))
    }
}

impl Results {
    fn take_shared(&mut self, shared: Shared) {
        let mut returned = 0;
        if let Some(group) = self.group_mut(shared.group) {
            let before = group.gain_of_sharing();
            for (path, number) in &shared.blocks {
                let mut twins = group.twins.iter_mut();
                if let Some(twin) = twins.find(|twin| twin.path == *path) {
                    twin.blocks = *number;
                }
            }
            returned = before.saturating_sub(group.gain_of_sharing());
        }
        self.returned += returned;
        self.ticked.remove(&shared.group);
        if let Some(sharing) = &mut self.sharing {
            sharing.returned += returned;
            sharing.troubles += shared.troubles.len();
        }
        self.troubles.extend(shared.troubles);
        self.weigh();
    }
}

impl Explorer {
    /// What a search found, in the tree as it is now.
    fn take_found(&mut self, found: Found) {
        let mut results = Results {
            found,
            ..Results::default()
        };
        results.follow(self.tree());
        self.copies.results = Some(results);
        self.copies.search = None;
        self.copies.is_choosing = false;
    }

    /// Goes on with the copies of the analysis before, of the same place.
    pub fn take_copies_of(&mut self, before: &mut Self) {
        let mut copies = std::mem::take(&mut before.copies);
        copies.follow(self.tree());
        self.copies = copies;
    }

    /// The key of the sentence that says why nobody looks for copies in a folder.
    pub fn closed_to_search(&self, node: NodeId) -> Option<&'static str> {
        let tree = self.tree();
        let path = tree.path(node);
        if self.is_kept_whole(node, &path) {
            Some("copies_place_locked")
        } else if self.is_in_a_cache(node) {
            Some("copies_place_cache")
        } else {
            let is_store = path.components().any(|part| part.as_os_str() == ".git");
            is_store.then_some("copies_place_git")
        }
    }

    /// Goes to the nearest folder that holds all of `nodes`, unless they are all in the
    /// one on screen.
    fn show_all_of(&mut self, nodes: &[NodeId]) {
        let tree = self.tree();
        let holds = |folder: NodeId| {
            let is_in = |node: &NodeId| tree.ancestors(*node).any(|above| above == folder);
            nodes.iter().all(is_in)
        };
        if nodes.is_empty() || holds(self.folder()) {
            return;
        }
        let around = tree.ancestors(nodes[0]).find(|folder| holds(*folder));
        if let Some(folder) = around {
            self.visit(folder);
        }
    }
}
