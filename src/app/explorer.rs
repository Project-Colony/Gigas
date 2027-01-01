//! A finished analysis and where the user is in it. No drawing here, and
//! nothing that touches the user's files.

use super::again::ToRead;
use super::copies::Copies;
use crate::engine::advice::Advice;
use crate::engine::analysis::Report;
use crate::engine::bin::{Candidate, Refusal};
use crate::engine::caches::{self, Cache, CachePart, Rule};
use crate::engine::calendar;
use crate::engine::changed::{News, Seen};
use crate::engine::culprit::{self, Culprit};
use crate::engine::history::{Baseline, Change, Missing, Past, Point, Why};
use crate::engine::protection::Protection;
use crate::engine::rest::Rest;
use crate::engine::steam::{self, Steam};
use crate::engine::trash;
use crate::engine::tree::{Kind, NodeId, Tree};
use crate::i18n::t;
use crate::preferences::{Growth, LeftOut, Prefs};
use crate::ui::ring::{self, Move, Part, Slice};
use crate::wording;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// What takes the main part of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Circle,
    List,
    LargeFiles,
}

/// Which large files are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filter {
    pub minimum: u64,
    /// Not changed for this many days.
    pub days: Option<u32>,
}

impl Filter {
    const MIB: u64 = 1 << 20;
    pub const SIZES: [u64; 4] = [
        100 * Self::MIB,
        500 * Self::MIB,
        1024 * Self::MIB,
        5 * 1024 * Self::MIB,
    ];
    /// Always, six months, a year, two years.
    pub const DAYS: [Option<u32>; 4] = [None, Some(182), Some(365), Some(730)];
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            minimum: Self::SIZES[0],
            days: Self::DAYS[0],
        }
    }
}

/// What the call-out says about the chosen part.
#[derive(Debug, Clone, PartialEq)]
pub struct About {
    pub node: NodeId,
    pub change: Option<Change>,
    pub grown: bool,
    /// What is behind the growth.
    pub culprit: Option<Culprit>,
    /// Where it may have been before, or where it may have gone.
    pub moved: Option<PathBuf>,
    /// Why it is not compared.
    pub uneven: Option<(PathBuf, Why)>,
    pub points: Vec<Point>,
    /// The caches in it, for each rule, largest first.
    pub caches: Vec<(Rule, u64)>,
    /// Why it stays where it is.
    pub locked: Option<Refusal>,
    /// How much of it is in the bin.
    pub thrown_away: u64,
}

/// The arrows, from the chosen part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Next,
    Previous,
    /// To the second ring, or to the first line of a list.
    Outwards,
    /// To the first ring, or to the last line of a list.
    Inwards,
}

/// A day of the past that is shown in the place of today.
#[derive(Debug)]
pub struct Travel {
    pub column: usize,
    /// The folder on screen, as it was. `None` when its size was not kept.
    pub past: Option<Past>,
}

#[derive(Debug)]
pub struct Explorer {
    report: Arc<Report>,
    protection: Protection,
    growth: Growth,
    /// What today is compared with.
    baseline: Option<Baseline>,
    /// The user chose that day.
    is_chosen_day: bool,
    /// What the analysis on screen does not count.
    missing: Missing,
    travel: Option<Travel>,
    /// The folders that were left out, and what they took before.
    left_out: HashMap<NodeId, u64>,
    /// What is no longer on the disk, and what it took.
    gone: HashMap<NodeId, u64>,
    /// The parts whose content is not what the analysis saw.
    changed: HashSet<NodeId>,
    /// The disks that were not there at the last look.
    away: Vec<PathBuf>,
    pub to_read: ToRead,
    /// The search for files with the same content, and what it gave.
    pub copies: Copies,
    /// The room that what does not count still has in the circle, in each folder
    /// around it.
    kept_room: HashMap<NodeId, u64>,
    /// The thinnest part that the circle draws, as an angle.
    thinnest: f32,
    /// The build folders whose parts are listed.
    opened: HashSet<NodeId>,
    pub stage: Stage,
    folder: NodeId,
    chosen: Option<NodeId>,
    /// Whether the user chose it. A part that was chosen for them goes nowhere
    /// with a key.
    is_picked: bool,
    about: Option<About>,
    /// What is ticked in the list on screen. It is emptied when another list
    /// is shown: nobody sends to the bin what is out of sight.
    ticked: HashSet<NodeId>,
    /// The space that what is ticked frees at most. Kept, because it takes a
    /// walk through the whole tree.
    ticked_gain: u64,
    /// Other disks and subvolumes, seen and not read. Kept for the same reason.
    not_entered: Vec<NodeId>,
    /// The bins, for the same reason too.
    bins: Vec<NodeId>,
    filter: Filter,
    large: Vec<NodeId>,
    /// The caches below this folder, grouped by rule.
    caches_below: NodeId,
    groups: Vec<CacheLine>,
    motion: Option<(u64, Move)>,
    /// What cannot go, among the parts that were drawn. The answer takes a look
    /// at the disk, which no frame waits for twice.
    locks: RefCell<HashMap<NodeId, Option<Refusal>>>,
    /// The changes that were worked out, for the same reason.
    changes: RefCell<HashMap<NodeId, Option<Change>>>,
}

/// A line of the list of what can go. The folder of a group of one has no line
/// of its own.
#[derive(Debug, Clone, PartialEq)]
pub enum CacheLine {
    Group {
        rule: Rule,
        size: u64,
        nodes: Vec<NodeId>,
    },
    Folder(NodeId),
    /// A part of the line above that can go on its own.
    Part(NodeId, Rule),
    /// A build writes in this one: it cannot be ticked.
    Busy(NodeId),
    /// What follows is for another program to do.
    ToOthers,
    /// The rank of it in the analysis.
    Advice(usize),
}

/// The circle of a folder.
#[derive(Debug)]
pub struct Rings {
    /// The first ring, then the second one.
    pub slices: Vec<Slice<NodeId>>,
    /// The size of what is too thin for a slice.
    pub small: u64,
    /// What the disk uses and no file explains. Only for a whole disk.
    pub hidden: u64,
    pub total: u64,
}

impl Explorer {
    pub fn new(mut report: Arc<Report>, protection: Protection, prefs: &Prefs) -> Self {
        // The user's list may have changed during the analysis.
        mark_protected(&mut report, &protection);
        let tree = &report.scan.tree;
        let folder = tree.root();
        let not_entered = tree
            .below(folder)
            .filter(|node| tree.node(*node).kind.is_elsewhere())
            .collect();
        let bins = tree
            .below(folder)
            .filter(|node| trash::may_be_bin(tree.name(*node)) && tree.node(*node).is_folder())
            .filter(|node| trash::is_bin(&tree.path(*node)))
            .collect();
        let missing = Missing::of(&report.request, &report.scan);
        let mut explorer = Self {
            baseline: report.history.baseline(&missing),
            is_chosen_day: false,
            missing,
            travel: None,
            growth: prefs.growth,
            left_out: HashMap::new(),
            gone: HashMap::new(),
            changed: HashSet::new(),
            away: Vec::new(),
            to_read: ToRead::default(),
            copies: Copies::default(),
            kept_room: HashMap::new(),
            thinnest: ring::thinnest(1.0),
            opened: HashSet::new(),
            report,
            protection,
            stage: Stage::Circle,
            folder,
            chosen: None,
            is_picked: false,
            about: None,
            ticked: HashSet::new(),
            ticked_gain: 0,
            not_entered,
            bins,
            filter: Filter::default(),
            large: Vec::new(),
            caches_below: folder,
            groups: Vec::new(),
            motion: None,
            locks: RefCell::default(),
            changes: RefCell::default(),
        };
        explorer.find_left_out(&prefs.left_out);
        explorer.choose_first();
        explorer
    }

    pub fn report(&self) -> &Report {
        &self.report
    }

    /// The same to hold for a moment, away from the window.
    pub fn shared_report(&self) -> Arc<Report> {
        Arc::clone(&self.report)
    }

    /// Whether the analysis was stopped before the end.
    pub fn is_partial(&self) -> bool {
        self.report.scan.is_partial
    }

    /// How a part is called: Steam gives numbers to the folders of its games, and the
    /// bin has an English name.
    pub fn name_of(&self, node: NodeId) -> String {
        let tree = self.tree();
        if self.bins.contains(&node) {
            return t("bin").to_string();
        }
        let game = match self.game_of(node) {
            Some(steam::About::Shaders(game) | steam::About::Prefix(game)) => Some(game),
            None => tree
                .parent(node)
                .filter(|parent| tree.name(*parent) == "common")
                .and_then(|_| self.steam().game_in(&tree.path(node))),
        };
        let name = game.and_then(|game| self.steam().name(game));
        name.map_or_else(|| wording::visible(tree.name(node)), wording::visible)
    }

    /// What a folder of Steam is about.
    pub fn game_of(&self, node: NodeId) -> Option<steam::About> {
        let tree = self.tree();
        // A whole path for each part of each frame would be a waste.
        let name = tree.name(node).as_encoded_bytes();
        name.iter()
            .all(u8::is_ascii_digit)
            .then(|| Steam::about(&tree.path(node)))
            .flatten()
    }

    pub fn steam(&self) -> &Steam {
        &self.report.steam
    }

    /// The disk as a whole, when that is what is on screen.
    pub fn rest(&self) -> Option<&Rest> {
        let rest = self.report.rest.as_ref();
        rest.filter(|_| self.folder == self.tree().root())
    }

    /// What the disk uses and no file explains. What was left out or is gone is
    /// told on its own.
    pub fn hidden(&self) -> u64 {
        let root = self.tree().root();
        self.rest()
            .map_or(0, |rest| rest.hidden(self.room_of(root)))
    }

    pub fn tree(&self) -> &Tree {
        &self.report.scan.tree
    }

    pub fn folder(&self) -> NodeId {
        self.folder
    }

    pub fn chosen(&self) -> Option<NodeId> {
        self.chosen
    }

    pub fn is_picked(&self) -> bool {
        self.is_picked
    }

    pub fn about(&self) -> Option<&About> {
        self.about.as_ref()
    }

    pub fn filter(&self) -> Filter {
        self.filter
    }

    pub fn motion(&self) -> Option<(u64, Move)> {
        self.motion
    }

    /// What today is compared with. `None` for a first analysis.
    pub fn baseline(&self) -> Option<&Baseline> {
        self.baseline.as_ref()
    }

    /// Whether the user chose the day that today is compared with.
    pub fn is_chosen_day(&self) -> bool {
        self.is_chosen_day
    }

    /// Compares today with an analysis of the user's choice, or with the usual
    /// one again.
    pub fn compare_with(&mut self, column: Option<usize>) {
        let history = &self.report.history;
        self.is_chosen_day = column.is_some();
        self.baseline = match column {
            Some(column) => Some(history.compared_with(column, &self.missing)),
            None => history.baseline(&self.missing),
        };
        self.travel = None;
        self.changes.borrow_mut().clear();
        self.refresh();
    }

    pub fn set_growth(&mut self, growth: Growth) {
        self.growth = growth;
        self.refresh();
    }

    /// What happened to a folder since then. `None` for a file: the history only
    /// has folders.
    pub fn change(&self, node: NodeId) -> Option<Change> {
        if let Some(known) = self.changes.borrow().get(&node) {
            return *known;
        }
        let tree = self.tree();
        let data = tree.node(node);
        let change = self
            .baseline
            .as_ref()
            .filter(|_| data.is_folder())
            .and_then(|since| {
                let history = &self.report.history;
                history.change(&tree.path(node), data.size, since)
            });
        self.changes.borrow_mut().insert(node, change);
        change
    }

    /// Whether it is drawn as one that has grown, as far as the user's limits
    /// say.
    pub fn has_grown(&self, node: NodeId) -> bool {
        let size = self.tree().node(node).size;
        let gain = culprit::gain(self.change(node));
        gain > 0
            && gain >= self.growth.minimum
            && u128::from(gain) * 100 >= u128::from(size) * u128::from(self.growth.percent)
    }

    /// Whether a part is a bin, or in one.
    pub fn is_thrown_away(&self, node: NodeId) -> bool {
        self.bins.iter().any(|bin| self.is_in(node, *bin))
    }

    /// How much of a part is in bins.
    fn thrown_away(&self, node: NodeId) -> u64 {
        let tree = self.tree();
        let bins = self.bins.iter().filter(|bin| self.is_in(**bin, node));
        bins.map(|bin| tree.node(*bin).size).sum()
    }

    /// The sizes of a folder over time, one for each day. The last one is what it
    /// takes now: something may have gone to the bin since the analysis.
    fn points(&self, node: NodeId) -> Vec<Point> {
        let tree = self.tree();
        if !tree.node(node).is_folder() {
            return Vec::new();
        }
        let history = &self.report.history;
        let mut points = history.points(&tree.path(node));
        let last = history.columns().len().checked_sub(1);
        if let Some(today) = points.last_mut().filter(|one| Some(one.column) == last) {
            today.size = tree.node(node).size;
        }
        one_a_day(points)
    }

    /// The day of the past on screen.
    pub fn travel(&self) -> Option<&Travel> {
        self.travel.as_ref()
    }

    /// Shows the folder as it was at an analysis. The last one is today.
    pub fn travel_to(&mut self, column: usize) {
        let history = &self.report.history;
        self.travel = (column + 1 < history.columns().len()).then(|| Travel {
            column,
            past: history.past(self.tree(), self.folder, column),
        });
        self.untick_all();
    }

    pub fn back_to_today(&mut self) {
        self.travel = None;
    }

    /// Goes to the analysis before or after the one on screen, among those that
    /// know the chosen folder.
    pub fn travel_by(&mut self, step: Step) {
        let Some(about) = &self.about else {
            return;
        };
        let points = &about.points;
        let Some(last) = points.len().checked_sub(1) else {
            return;
        };
        let shown = self.travel.as_ref().map(|travel| travel.column);
        let place = points.iter().position(|point| Some(point.column) == shown);
        let place = place.unwrap_or(last);
        let next = match step {
            Step::Previous => place.saturating_sub(1),
            Step::Next => (place + 1).min(last),
            Step::Outwards => 0,
            Step::Inwards => last,
        };
        self.travel_to(points[next].column);
    }

    /// The folders that were left out, with what they took when they were last
    /// read.
    pub fn left_out(&self) -> &HashMap<NodeId, u64> {
        &self.left_out
    }

    /// How many of them are in `folder`.
    pub fn left_out_in(&self, folder: NodeId) -> usize {
        let nodes = self.left_out.keys();
        nodes.filter(|node| self.is_in(**node, folder)).count()
    }

    /// Stops counting a folder, without reading anything again.
    pub fn leave_out(&mut self, node: NodeId) {
        let path = self.tree().path(node);
        let size = self.room_of(node);
        self.without(&[node], |report| report.scan.tree.leave_out(node));
        self.missing.left_out.push(path.clone());
        self.find_left_out(&[LeftOut { path, size }]);
        self.changed.remove(&node);
        let column = self.baseline.as_ref().map(|since| since.column);
        self.compare_with(column.filter(|_| self.is_chosen_day));
        self.choose(Some(node));
    }

    fn find_left_out(&mut self, list: &[LeftOut]) {
        let tree = &self.report.scan.tree;
        for LeftOut { path, size } in list {
            let node = tree.find(path);
            if let Some(node) = node.filter(|node| tree.node(*node).kind == Kind::LeftOut) {
                self.left_out.insert(node, *size);
            }
        }
        self.keep_room();
    }

    fn keep_room(&mut self) {
        let tree = &self.report.scan.tree;
        self.kept_room.clear();
        for (node, size) in self.left_out.iter().chain(&self.gone) {
            for around in std::iter::once(*node).chain(tree.ancestors(*node)) {
                *self.kept_room.entry(around).or_default() += size;
            }
        }
    }

    /// The parts that are drawn or listed now, for a look at the disk.
    pub fn on_screen(&self) -> Vec<Seen> {
        /// Nobody reads more lines than this before the next look.
        const MOST: usize = 500;
        let tree = self.tree();
        let mut nodes: HashSet<NodeId> = HashSet::from([self.folder]);
        nodes.extend(self.chosen);
        if self.stage == Stage::Circle {
            nodes.extend(self.rings().slices.iter().map(|slice| slice.what));
        } else {
            nodes.extend(self.lines().iter().take(MOST));
        }
        let listed = self.groups.iter().filter_map(|line| match line {
            CacheLine::Group { nodes, .. } => nodes.first().copied(),
            CacheLine::Folder(node) | CacheLine::Part(node, _) | CacheLine::Busy(node) => {
                Some(*node)
            }
            CacheLine::ToOthers | CacheLine::Advice(_) => None,
        });
        nodes.extend(listed);
        // They may be back.
        nodes.extend(self.gone.keys());
        let mut nodes: Vec<_> = nodes
            .into_iter()
            .filter(|node| {
                let kind = tree.node(*node).kind;
                kind != Kind::LeftOut && !kind.is_elsewhere()
            })
            .collect();
        nodes.sort_unstable();
        nodes
            .into_iter()
            .map(|node| Seen::new(tree, node))
            .collect()
    }

    /// Takes in what became of those parts. Returns whether it is news.
    pub fn learn(&mut self, news: &News) -> bool {
        self.away.clone_from(&news.away);
        let tree = self.tree();
        // One that went to the bin during the look was taken out already.
        let is_there = |node: &NodeId| tree.is_there(*node);
        let all: HashSet<_> = news.gone.iter().copied().collect();
        // What it held went with it.
        let is_alone = |node: &NodeId| !tree.ancestors(*node).any(|above| all.contains(&above));
        let gone: Vec<_> = news
            .gone
            .iter()
            .copied()
            .filter(|node| is_there(node) && tree.parent(*node).is_some() && is_alone(node))
            .collect();
        let changed: Vec<_> = news.changed.iter().copied().filter(is_there).collect();
        let before = self.changed.len();
        self.changed.extend(changed);
        if !gone.is_empty() {
            self.lose(&gone);
        }
        !gone.is_empty() || self.changed.len() != before
    }

    /// The disks that were not there at the last look.
    pub fn away(&self) -> &[PathBuf] {
        &self.away
    }

    /// Takes what is no longer on the disk out of the totals. It keeps its place, so
    /// that nothing moves under the pointer.
    fn lose(&mut self, nodes: &[NodeId]) {
        let sizes: Vec<_> = nodes.iter().map(|node| self.room_of(*node)).collect();
        self.without(nodes, |report| report.scan.tree.mark_gone(nodes));
        self.gone.extend(nodes.iter().copied().zip(sizes));
        self.keep_room();
        self.leave_what_is_gone();
        let tree = self.tree();
        // It is told about the whole that went.
        let whole = self.chosen.and_then(|chosen| {
            let mut around = tree.ancestors(chosen);
            around.find(|above| self.gone.contains_key(above))
        });
        match whole {
            Some(whole) => self.choose(Some(whole)),
            None => self.refresh(),
        }
    }

    /// The folder on screen went: the nearest one around it is shown.
    fn leave_what_is_gone(&mut self) {
        while !self.tree().is_there(self.folder)
            && let Some(parent) = self.tree().parent(self.folder)
        {
            self.folder = parent;
            self.motion = None;
        }
    }

    pub fn gone(&self) -> &HashMap<NodeId, u64> {
        &self.gone
    }

    pub fn has_changed(&self, node: NodeId) -> bool {
        self.changed.contains(&node)
    }

    /// The folders to read again for everything to be true.
    pub fn outdated(&self) -> Vec<PathBuf> {
        let nodes = self.gone.keys().chain(&self.changed);
        let mut paths: Vec<_> = nodes.map(|node| self.tree().path(*node)).collect();
        paths.sort();
        paths
    }

    /// The part that "read again" is about: the one that the user chose, or the
    /// folder on screen.
    pub fn part_to_read(&self) -> NodeId {
        let tree = self.tree();
        let chosen = self.chosen.filter(|_| self.is_picked);
        let is_a_folder = |node: &NodeId| tree.node(*node).is_folder();
        chosen.filter(is_a_folder).unwrap_or(self.folder)
    }

    /// Takes the place of `before`, an analysis of the same place: the user stays in
    /// the same view, with the same part chosen.
    pub fn resume(&mut self, before: &Self) {
        let old = before.tree();
        let find = |node: NodeId| self.tree().find(&old.path(node));
        let around = |node: NodeId| {
            let mut above = std::iter::once(node).chain(old.ancestors(node));
            above.find_map(find)
        };
        let folder = around(before.folder).filter(|node| self.tree().node(*node).is_folder());
        let chosen = before.chosen.and_then(find);
        let below = around(before.caches_below);
        let opened = before.opened.iter().copied().filter_map(find).collect();
        // Those that can still go. The window looks at which are in its list.
        let ticked = before.ticked.iter().copied().filter_map(find);
        let ticked = ticked.filter(|node| self.locked(*node).is_none()).collect();
        self.ticked = ticked;
        self.opened = opened;
        self.caches_below = below.unwrap_or(self.tree().root());
        self.filter = before.filter;
        self.motion = before.motion;
        self.folder = folder.unwrap_or(self.tree().root());
        self.stage = before.stage;
        if self.stage == Stage::LargeFiles {
            self.list_large();
        }
        match chosen.filter(|node| self.stage == Stage::LargeFiles || self.is_shown(*node)) {
            Some(node) => {
                self.choose(Some(node));
                self.is_picked = before.is_picked;
            }
            None if self.stage != Stage::LargeFiles => self.choose_first(),
            None => {}
        }
    }

    /// Why `node` cannot go to the bin, as far as can be told without reading it
    /// again.
    pub fn locked(&self, node: NodeId) -> Option<Refusal> {
        if let Some(known) = self.locks.borrow().get(&node) {
            return known.clone();
        }
        let answer = self.look_at_lock(node);
        self.locks.borrow_mut().insert(node, answer.clone());
        answer
    }

    fn look_at_lock(&self, node: NodeId) -> Option<Refusal> {
        let tree = self.tree();
        let path = tree.path(node);
        if self.is_partial() {
            return Some(Refusal::Partial);
        }
        if !tree.is_there(node) {
            return Some(Refusal::Missing);
        }
        if tree.node(node).kind.is_elsewhere() {
            return Some(Refusal::OtherDisk(path));
        }
        if let Some(reason) = self.protection.reason(&path) {
            return Some(Refusal::Protected(reason));
        }
        if let Some(refusal) = self.report.kept.refusal(tree, node) {
            return Some(refusal.clone());
        }
        // Before the move, everything in it is read, and it would not be the same.
        if let Some(left_out) = self.left_out.keys().find(|other| self.is_in(**other, node)) {
            return Some(Refusal::LeftOut(tree.path(*left_out)));
        }
        if path.components().any(|part| part.as_os_str() == ".git") {
            return Some(Refusal::GitStore);
        }
        let caches = &self.report.caches;
        let holds =
            |cache: &Cache| cache.node == node || cache.parts.iter().any(|part| part.node == node);
        let is_building = caches.iter().any(|cache| cache.busy && holds(cache));
        is_building.then_some(Refusal::Building)
    }

    /// Whether a folder is locked with everything in it.
    pub fn is_kept_whole(&self, node: NodeId, path: &Path) -> bool {
        let mut whole = self.report.kept.whole();
        self.protection.keeps_all_of(path) || whole.any(|folder| self.is_in(node, folder))
    }

    /// Whether a folder is a known cache, or in one.
    pub fn is_in_a_cache(&self, node: NodeId) -> bool {
        let caches = self.report.caches.iter().map(|cache| cache.node);
        let advised = self.report.advice.iter().map(|advice| advice.node);
        caches.chain(advised).any(|cache| self.is_in(node, cache))
    }

    /// Whether `node` is `above` or somewhere in it.
    fn is_in(&self, node: NodeId, above: NodeId) -> bool {
        node == above || self.tree().ancestors(node).any(|folder| folder == above)
    }

    /// The circle of the folder on screen.
    pub fn rings(&self) -> Rings {
        /// More of them would be too thin.
        const MOST: usize = 400;
        let parts = self.parts_of(self.folder).take(MOST);
        let parts = parts.map(|(what, size)| Part {
            what,
            size,
            inside: self.parts_of(what).take(MOST).collect(),
        });
        let hidden = self.hidden();
        let total = self.room_of(self.folder) + hidden;
        let (slices, left) = ring::lay_out(parts, total, self.thinnest);
        Rings {
            slices,
            small: left - hidden,
            hidden,
            total,
        }
    }

    /// The circle of what can go (go.png): in the second ring, what can go takes the
    /// place of the folder that holds it, largest first, and the folder keeps the rest
    /// under its own name. What would be too thin to be drawn stays in the rest.
    pub fn with_what_can_go(&self, slices: Vec<Slice<NodeId>>, lit: &CanGo) -> Vec<Slice<NodeId>> {
        let tree = self.tree();
        let second: HashMap<NodeId, usize> = slices
            .iter()
            .enumerate()
            .filter(|(_, slice)| slice.ring == 1)
            .map(|(index, slice)| (slice.what, index))
            .collect();
        // The outermost of what can go below each part of the second ring.
        let mut given: HashMap<usize, Vec<NodeId>> = HashMap::new();
        for node in &lit.nodes {
            if second.contains_key(node) {
                continue;
            }
            for above in tree.ancestors(*node) {
                if lit.nodes.contains(&above) {
                    break;
                }
                if let Some(index) = second.get(&above) {
                    given.entry(*index).or_default().push(*node);
                    break;
                }
            }
        }
        let mut out = Vec::with_capacity(slices.len());
        for (index, slice) in slices.into_iter().enumerate() {
            let Some(inside) = given.get(&index) else {
                out.push(slice);
                continue;
            };
            let room = self.room_of(slice.what).max(1);
            let sweep_of = |size: u64| slice.sweep * (size as f64 / room as f64) as f32;
            let mut parts: Vec<(NodeId, u64)> = inside
                .iter()
                .map(|node| (*node, tree.node(*node).size))
                .filter(|(_, size)| sweep_of(*size) >= self.thinnest)
                .collect();
            let rest = room.saturating_sub(parts.iter().map(|(_, size)| size).sum());
            if sweep_of(rest) >= self.thinnest {
                parts.push((slice.what, rest));
            }
            parts.sort_by_key(|(node, size)| (std::cmp::Reverse(*size), *node));
            let mut start = slice.start;
            for (node, size) in parts {
                let sweep = sweep_of(size);
                out.push(Slice {
                    what: node,
                    start,
                    sweep,
                    ..slice.clone()
                });
                start += sweep;
            }
        }
        out
    }

    /// The name of something that can go in its circle (go.png): a Rust build says
    /// its project ("Gigas" for `Gigas-target`, "Shift" for `Shift/target`); another
    /// cache says its kind when it is the only one of that kind, as the page does,
    /// without what its parentheses add ("Paquets AUR").
    pub fn name_in_what_can_go(&self, node: NodeId) -> String {
        let tree = self.tree();
        let below = self.caches_below;
        let caches = self
            .caches_that_can_go()
            .filter(|cache| self.is_in(cache.node, below));
        let Some(rule) = self
            .report
            .caches
            .iter()
            .find(|cache| cache.node == node)
            .map(|cache| cache.rule)
        else {
            return self.name_of(node);
        };
        let name = tree.name(node).to_str().unwrap_or_default();
        let project = match name.strip_suffix("-target") {
            Some(project) if !project.is_empty() => Some(std::ffi::OsStr::new(project)),
            _ if name == "target" => tree.parent(node).map(|above| tree.name(above)),
            _ => None,
        };
        match project {
            Some(project) if rule == Rule::CargoTarget => wording::visible(project),
            _ if caches.filter(|cache| cache.rule == rule).count() == 1 => {
                let kind = t(rule.name_key());
                kind.split(" (").next().unwrap_or(kind).to_string()
            }
            _ => self.name_of(node),
        }
    }

    /// A small circle draws fewer parts.
    pub fn draw_from(&mut self, thinnest: f32) {
        self.thinnest = thinnest;
    }

    /// The size that a part is drawn with: what was left out keeps its place.
    pub fn room_of(&self, node: NodeId) -> u64 {
        self.tree().node(node).size + self.kept_room.get(&node).unwrap_or(&0)
    }

    /// What is in a folder, largest first.
    fn parts_of(&self, folder: NodeId) -> impl Iterator<Item = (NodeId, u64)> {
        let mut children = std::borrow::Cow::Borrowed(self.tree().children(folder));
        if self.kept_room.contains_key(&folder) {
            children
                .to_mut()
                .sort_by_key(|node| std::cmp::Reverse(self.room_of(*node)));
        }
        let nodes = (0..children.len()).map(move |index| children[index]);
        nodes.map(|node| (node, self.room_of(node)))
    }

    /// The slice that explains the chosen one: what grew the most in it, or
    /// its largest part.
    pub fn popped(&self, slices: &[Slice<NodeId>]) -> Option<usize> {
        let chosen = slices
            .iter()
            .position(|slice| Some(slice.what) == self.chosen)?;
        let gain = |slice: &Slice<NodeId>| culprit::gain(self.change(slice.what));
        let inside = slices
            .iter()
            .enumerate()
            .filter(|(_, slice)| slices[chosen].ring == 0 && slice.parent == Some(chosen));
        // The first of equal ones is the largest.
        let most = inside.rev().max_by_key(|(_, slice)| gain(slice));
        Some(most.map_or(chosen, |(index, _)| index))
    }

    /// Chooses what grew the most in the folder, or its largest part.
    fn choose_first(&mut self) {
        let grown = |id: &NodeId| match self.change(*id) {
            Some(Change::Grown(gain)) => gain,
            _ => 0,
        };
        let children = self.tree().children(self.folder);
        let is_there = |id: &&NodeId| self.tree().node(**id).kind != Kind::Gone;
        let children = children.iter().filter(is_there).take(200);
        // The first of equal ones is the largest.
        let first = children.reduce(|a, b| if grown(b) > grown(a) { b } else { a });
        let first = first.copied();
        self.choose(first);
        self.is_picked = false;
    }

    /// Chooses a part for the user, who can still choose another one.
    pub fn suggest(&mut self, node: NodeId) {
        self.choose(Some(node));
        self.is_picked = false;
    }

    /// Keeps the chosen part when the folder on screen shows it.
    pub fn choose_in_sight(&mut self) {
        if !self.chosen.is_some_and(|node| self.is_shown(node)) {
            self.choose_first();
        }
    }

    /// The part of the circle that is `node` or holds it.
    pub fn drawn_around(&self, node: NodeId) -> Option<NodeId> {
        let slices = self.rings().slices;
        let mut around = std::iter::once(node).chain(self.tree().ancestors(node));
        around.find(|node| slices.iter().any(|slice| slice.what == *node))
    }

    pub fn choose(&mut self, node: Option<NodeId>) {
        self.chosen = node;
        self.is_picked = node.is_some();
        self.refresh();
    }

    /// Works out again what is said about the chosen part.
    fn refresh(&mut self) {
        self.about = self.chosen.map(|node| {
            let tree = &self.report.scan.tree;
            let history = &self.report.history;
            let path = tree.path(node);
            let change = self.change(node);
            let culprit = culprit::find(tree, node, |node| self.change(node));
            // A folder that moved is found as it is, not in what is around it.
            let (moved, gain) = match (&culprit, change) {
                (Some(Culprit::One(deepest, gain)), _) => (Some(*deepest), gain.cast_signed()),
                (_, Some(Change::Grown(gain) | Change::Appeared(gain))) => {
                    (Some(node), gain.cast_signed())
                }
                (_, Some(Change::Shrunk(loss))) => (Some(node), -loss.cast_signed()),
                _ => (None, 0),
            };
            let is_large = gain.unsigned_abs() >= self.growth.minimum;
            let moved = moved.filter(|_| is_large).zip(self.baseline.as_ref());
            About {
                node,
                change,
                grown: self.has_grown(node),
                culprit,
                moved: moved.and_then(|(node, since)| history.moved(&tree.path(node), gain, since)),
                uneven: self
                    .baseline
                    .as_ref()
                    .filter(|_| change == Some(Change::NotCompared))
                    .and_then(|since| since.uneven_for(&path).cloned()),
                points: self.points(node),
                caches: caches::totals_below(&self.report.caches, tree, node),
                locked: self.locked(node),
                thrown_away: self.thrown_away(node),
            }
        });
    }

    /// Goes to a part wherever it is, and chooses it.
    pub fn go_to(&mut self, node: NodeId) {
        let Some(folder) = self.tree().parent(node) else {
            return;
        };
        if folder != self.folder {
            let down = self.is_in(folder, self.folder);
            let place = if down { self.place_of(folder) } else { None };
            self.go(folder, |start, sweep| Move::Into { start, sweep }, place);
        }
        self.choose(Some(node));
    }

    /// Opens a folder in the circle or the list.
    pub fn enter(&mut self, node: NodeId) {
        if !self.tree().node(node).is_folder() || node == self.folder {
            return;
        }
        let place = self.place_of(node);
        self.go(node, |start, sweep| Move::Into { start, sweep }, place);
    }

    /// Goes to a folder wherever it is, the way the circle opens and closes.
    pub fn visit(&mut self, folder: NodeId) {
        if folder == self.folder || !self.tree().node(folder).is_folder() {
            return;
        }
        let left = self.folder;
        if self.is_in(folder, left) {
            self.enter(folder);
            return;
        }
        // The part of `folder` that was open, when it is an ancestor.
        let tree = self.tree();
        let mut path = std::iter::once(left).chain(tree.ancestors(left));
        let part = path.find(|node| tree.parent(*node) == Some(folder));
        drop(path);
        self.folder = folder;
        let place = part.and_then(|part| self.place_of(part));
        self.folder = left;
        self.go(folder, |start, sweep| Move::OutOf { start, sweep }, place);
        if let Some(part) = part {
            self.choose(Some(part));
        }
    }

    /// Opens the folder above. False at the top.
    pub fn up(&mut self) -> bool {
        let Some(above) = self.tree().parent(self.folder) else {
            return false;
        };
        self.visit(above);
        true
    }

    fn go(&mut self, folder: NodeId, motion: impl Fn(f32, f32) -> Move, place: Option<(f32, f32)>) {
        self.folder = folder;
        self.travel = None;
        self.untick_all();
        let number = self.motion.map_or(0, |(number, _)| number) + 1;
        self.motion = place.map(|(start, sweep)| (number, motion(start, sweep)));
        self.choose_first();
    }

    fn place_of(&self, node: NodeId) -> Option<(f32, f32)> {
        let slices = self.rings().slices;
        let slice = slices.iter().find(|slice| slice.what == node)?;
        Some((slice.start, slice.sweep))
    }

    pub fn show(&mut self, stage: Stage) {
        if self.stage == stage {
            return;
        }
        self.stage = stage;
        self.travel = None;
        self.untick_all();
        if stage == Stage::LargeFiles {
            self.list_large();
        } else {
            self.choose_in_sight();
        }
    }

    /// Whether the circle or the list of the folder shows `node`.
    fn is_shown(&self, node: NodeId) -> bool {
        let tree = self.tree();
        let above = tree.parent(node);
        above == Some(self.folder)
            || self.stage == Stage::Circle
                && above.and_then(|above| tree.parent(above)) == Some(self.folder)
    }

    pub fn set_filter(&mut self, filter: Filter) {
        self.filter = filter;
        self.untick_all();
        self.list_large();
    }

    fn list_large(&mut self) {
        let since = self.filter.days.and_then(|days| {
            SystemTime::now().checked_sub(Duration::from_secs(u64::from(days) * 86_400))
        });
        self.large = self.tree().large_files(self.filter.minimum, since);
        self.choose(self.large.first().copied());
        self.is_picked = false;
    }

    /// Lists the folder from its first part that the circle does not draw.
    pub fn show_small(&mut self) {
        let drawn: HashSet<_> = self.rings().slices.iter().map(|slice| slice.what).collect();
        let children = self.tree().children(self.folder).iter();
        let first = children.copied().find(|node| !drawn.contains(node));
        self.show(Stage::List);
        if first.is_some() {
            self.choose(first);
        }
    }

    /// The lines of the list on screen.
    pub fn lines(&self) -> &[NodeId] {
        match self.stage {
            Stage::LargeFiles => &self.large,
            Stage::Circle | Stage::List => self.tree().children(self.folder),
        }
    }

    /// Moves in the list on screen, which has these lines.
    pub fn step_in_list(&mut self, lines: &[NodeId], step: Step) {
        let last = lines.len().saturating_sub(1);
        let chosen = lines.iter().position(|node| Some(*node) == self.chosen);
        let line = match (chosen, step) {
            (_, Step::Inwards) => last,
            (Some(line), Step::Next) => (line + 1).min(last),
            (Some(line), Step::Previous) => line.saturating_sub(1),
            _ => 0,
        };
        self.choose(lines.get(line).copied());
    }

    /// Moves along a ring, or from one to the other.
    pub fn step_in_circle(&mut self, step: Step) {
        let slices = self.rings().slices;
        let chosen = slices
            .iter()
            .position(|slice| Some(slice.what) == self.chosen);
        let Some(chosen) = chosen else {
            self.choose(slices.first().map(|slice| slice.what));
            return;
        };
        let ring: Vec<usize> = (0..slices.len())
            .filter(|index| slices[*index].ring == slices[chosen].ring)
            .collect();
        let place = ring.iter().position(|index| *index == chosen).unwrap_or(0);
        let next = match step {
            Step::Next => Some(ring[(place + 1) % ring.len()]),
            Step::Previous => Some(ring[(place + ring.len() - 1) % ring.len()]),
            Step::Outwards => slices
                .iter()
                .position(|slice| slice.parent == Some(chosen) && slices[chosen].ring == 0),
            Step::Inwards => slices[chosen].parent,
        };
        if let Some(next) = next {
            self.choose(Some(slices[next].what));
        }
    }

    /// Chooses the part of this rank among `lines`, the largest being 0.
    pub fn choose_rank(&mut self, lines: &[NodeId], rank: usize) {
        if let Some(node) = lines.get(rank).copied() {
            self.choose(Some(node));
        }
    }

    pub fn ticked(&self) -> &HashSet<NodeId> {
        &self.ticked
    }

    /// A folder and something in it are never ticked together: the last one says what
    /// goes.
    pub fn tick(&mut self, node: NodeId) {
        if !self.ticked.remove(&node) {
            let tree = &self.report.scan.tree;
            let inside = |one: NodeId, above: NodeId| tree.ancestors(one).any(|id| id == above);
            self.ticked
                .retain(|other| !inside(*other, node) && !inside(node, *other));
            self.ticked.insert(node);
        }
        self.weigh_ticked();
    }

    /// Unticks what `is_listed` does not know.
    pub fn keep_ticked(&mut self, is_listed: impl Fn(NodeId) -> bool) {
        self.ticked.retain(|node| is_listed(*node));
        self.weigh_ticked();
    }

    /// Lists again what can go, and keeps the ticks of what is still there.
    pub fn keep_ticked_caches(&mut self) {
        self.group_caches();
        let mut listed = HashSet::new();
        for line in &self.groups {
            match line {
                CacheLine::Group { nodes, .. } => listed.extend(nodes.iter().copied()),
                CacheLine::Folder(node) | CacheLine::Part(node, _) => {
                    listed.insert(*node);
                }
                CacheLine::Busy(_) | CacheLine::ToOthers | CacheLine::Advice(_) => {}
            }
        }
        self.keep_ticked(|node| listed.contains(&node));
    }

    pub fn untick_all(&mut self) {
        self.ticked.clear();
        self.ticked_gain = 0;
    }

    /// The space that what is ticked frees at most.
    pub fn ticked_gain(&self) -> u64 {
        self.ticked_gain
    }

    /// Whether it goes with what is ticked.
    pub fn is_ticked(&self, node: NodeId) -> bool {
        let tree = self.tree();
        self.ticked.contains(&node)
            || tree
                .ancestors(node)
                .any(|above| self.ticked.contains(&above))
    }

    fn weigh_ticked(&mut self) {
        self.ticked_gain = self.gain(self.ticked.iter().copied());
    }

    /// Ticks all of `nodes`, or none of them when they all are.
    pub fn tick_all(&mut self, nodes: &[NodeId]) {
        if nodes.iter().all(|node| self.ticked.contains(node)) {
            for node in nodes {
                self.ticked.remove(node);
            }
        } else {
            for node in nodes {
                if !self.ticked.contains(node) {
                    self.tick(*node);
                }
            }
        }
        self.weigh_ticked();
    }

    /// Lists the caches that can go below a folder, grouped by rule. Nothing is
    /// ticked.
    pub fn list_caches(&mut self, below: NodeId) {
        self.untick_all();
        self.caches_below = below;
        self.group_caches();
    }

    /// Shows or hides what can go in the place of a whole build folder.
    pub fn open_parts(&mut self, node: NodeId, opens: bool) {
        if opens {
            self.opened.insert(node);
        } else {
            self.opened.remove(&node);
            // Nobody sends to the bin what is out of sight.
            let parts: Vec<_> = self
                .parts_of_cache(node)
                .iter()
                .map(|part| part.node)
                .collect();
            self.ticked.retain(|ticked| !parts.contains(ticked));
            self.weigh_ticked();
        }
        self.group_caches();
    }

    pub fn is_open(&self, node: NodeId) -> bool {
        self.opened.contains(&node)
    }

    pub fn parts_of_cache(&self, node: NodeId) -> &[CachePart] {
        let mut caches = self.report.caches.iter();
        caches
            .find(|cache| cache.node == node)
            .map_or(&[], |cache| &cache.parts)
    }

    fn group_caches(&mut self) {
        let below = self.caches_below;
        let mut groups: HashMap<Rule, Vec<NodeId>> = HashMap::new();
        for cache in self.caches_that_can_go() {
            if self.is_in(cache.node, below) {
                groups.entry(cache.rule).or_default().push(cache.node);
            }
        }
        let tree = &self.report.scan.tree;
        let size = |nodes: &[NodeId]| nodes.iter().map(|node| tree.node(*node).size).sum::<u64>();
        let mut groups: Vec<_> = groups
            .into_iter()
            .map(|(rule, nodes)| (rule, size(&nodes), nodes))
            .collect();
        groups.sort_by_key(|(rule, size, _)| (std::cmp::Reverse(*size), rule.name_key()));
        let mut lines = Vec::new();
        for (rule, size, nodes) in groups {
            let with_parts = |node: NodeId| {
                let parts = if self.opened.contains(&node) {
                    self.parts_of_cache(node)
                } else {
                    &[]
                };
                parts
                    .iter()
                    .map(|part| CacheLine::Part(part.node, part.rule))
            };
            let only = (nodes.len() == 1).then(|| nodes[0]);
            let folders = if only.is_none() { &nodes[..] } else { &[] };
            let folders = folders.iter().flat_map(|node| {
                std::iter::once(CacheLine::Folder(*node)).chain(with_parts(*node))
            });
            let folders: Vec<_> = folders
                .chain(only.into_iter().flat_map(with_parts))
                .collect();
            lines.push(CacheLine::Group { rule, size, nodes });
            lines.extend(folders);
        }
        lines.extend(self.busy_caches().into_iter().map(CacheLine::Busy));
        let advice = self.report.advice.iter().enumerate();
        let advice = advice
            .filter(|(_, advice)| self.is_in(advice.node, below))
            .map(|(rank, _)| CacheLine::Advice(rank));
        let advice: Vec<_> = advice.collect();
        if !advice.is_empty() {
            lines.push(CacheLine::ToOthers);
            lines.extend(advice);
        }
        self.groups = lines;
    }

    pub fn advice(&self, rank: usize) -> &Advice {
        &self.report.advice[rank]
    }

    pub fn cache_lines(&self) -> &[CacheLine] {
        &self.groups
    }

    /// The folder whose caches are listed.
    pub fn caches_below(&self) -> NodeId {
        self.caches_below
    }

    fn caches_that_can_go(&self) -> impl Iterator<Item = &Cache> {
        let caches = self.report.caches.iter();
        caches
            .filter(|cache| cache.protected.is_none() && !cache.busy)
            .filter(|cache| !self.kept_room.contains_key(&cache.node))
            // The command of its own program does it better.
            .filter(|cache| {
                !self
                    .report
                    .advice
                    .iter()
                    .any(|advice| advice.node == cache.node)
            })
    }

    /// The caches of the listed folder that a build was writing in, largest
    /// first.
    pub fn busy_caches(&self) -> Vec<NodeId> {
        let below = self.caches_below;
        let caches = self.report.caches.iter();
        caches
            .filter(|cache| cache.busy && cache.protected.is_none())
            .map(|cache| cache.node)
            .filter(|node| self.is_in(*node, below))
            .collect()
    }

    /// The caches of the listed folder that a rule protects, and their size.
    pub fn protected_caches(&self) -> (usize, u64) {
        let below = self.caches_below;
        let kept = self
            .report
            .caches
            .iter()
            .filter(|cache| cache.protected.is_some() && self.is_in(cache.node, below));
        kept.fold((0, 0), |(count, size), cache| {
            (count + 1, size + self.tree().node(cache.node).size)
        })
    }

    /// What can go in the whole analysis: the second line of the key "Can go".
    pub fn can_go_in_all(&self) -> u64 {
        let tree = self.tree();
        let caches: Vec<NodeId> = self.caches_that_can_go().map(|cache| cache.node).collect();
        let inside = |node: NodeId| {
            caches
                .iter()
                .any(|cache| *cache == node || tree.ancestors(node).any(|above| above == *cache))
        };
        let advice = self.report.advice.iter().map(|advice| advice.node);
        let advice: Vec<NodeId> = advice.filter(|node| !inside(*node)).collect();
        caches
            .iter()
            .chain(&advice)
            .map(|node| tree.node(*node).size)
            .sum()
    }

    /// The parts of the circle that hold what can go, and those that are made of it.
    pub fn what_can_go(&self) -> CanGo {
        let below = self.caches_below;
        let tree = self.tree();
        let advice = self.report.advice.iter().map(|advice| advice.node);
        let nodes: Vec<_> = self
            .caches_that_can_go()
            .map(|cache| cache.node)
            .chain(advice)
            .filter(|node| self.is_in(*node, below))
            .collect();
        let mut sizes: HashMap<NodeId, u64> = HashMap::new();
        for node in &nodes {
            let size = tree.node(*node).size;
            for around in std::iter::once(*node).chain(tree.ancestors(*node)) {
                *sizes.entry(around).or_default() += size;
            }
        }
        CanGo {
            nodes: nodes.into_iter().collect(),
            sizes,
        }
    }

    pub fn rule_of(&self, node: NodeId) -> Option<Rule> {
        self.report.caches.iter().find_map(|cache| {
            if cache.node == node {
                return Some(cache.rule);
            }
            let part = cache.parts.iter().find(|part| part.node == node);
            part.map(|part| part.rule)
        })
    }

    /// `node` as it goes to the bin.
    pub fn candidate(&self, node: NodeId) -> Candidate {
        Candidate::new(self.tree(), node, self.rule_of(node))
    }

    /// `nodes`, largest first.
    pub fn by_size(&self, nodes: impl IntoIterator<Item = NodeId>) -> Vec<NodeId> {
        let mut nodes: Vec<_> = nodes.into_iter().collect();
        nodes.sort_by_key(|node| std::cmp::Reverse(self.tree().node(*node).size));
        nodes
    }

    /// What moves along with `node`: everything that is ticked when it is.
    pub fn with_ticked(&self, node: NodeId) -> Vec<NodeId> {
        if self.ticked.contains(&node) {
            self.by_size(self.ticked.iter().copied())
        } else {
            vec![node]
        }
    }

    pub fn gain(&self, nodes: impl IntoIterator<Item = NodeId>) -> u64 {
        let nodes: Vec<_> = nodes.into_iter().collect();
        self.tree().gain(&nodes)
    }

    /// Takes out what went to the bin.
    pub fn remove(&mut self, node: NodeId) {
        self.without(&[node], |report| report.scan.tree.remove(node));
        self.leave_what_is_gone();
        match self.chosen {
            Some(chosen) if !self.tree().is_there(chosen) => self.choose_first(),
            _ => self.refresh(),
        }
    }

    /// Takes everything below some parts out of the lists, and changes the tree.
    fn without(&mut self, nodes: &[NodeId], change: impl FnOnce(&mut Report)) {
        let tree = self.tree();
        let gone: HashSet<NodeId> = nodes.iter().flat_map(|node| tree.below(*node)).collect();
        self.travel = None;
        self.locks.borrow_mut().clear();
        self.changes.borrow_mut().clear();
        let report = Arc::make_mut(&mut self.report);
        report.caches.retain(|cache| !gone.contains(&cache.node));
        for cache in &mut report.caches {
            cache.parts.retain(|part| !gone.contains(&part.node));
        }
        report.advice.retain(|advice| !gone.contains(&advice.node));
        change(report);

        self.ticked.retain(|node| !gone.contains(node));
        self.weigh_ticked();
        self.not_entered.retain(|node| !gone.contains(node));
        self.bins.retain(|node| !gone.contains(node));
        self.large.retain(|node| !gone.contains(node));
        self.left_out.retain(|node, _| !gone.contains(node));
        self.gone.retain(|node, _| !gone.contains(node));
        self.changed.retain(|node| !gone.contains(node));
        self.copies.forget(&self.report.scan.tree, &gone);
        self.find_left_out(&[]);
        self.group_caches();
    }

    /// The user's list of protected folders changed.
    pub fn protect(&mut self, protection: Protection) {
        mark_protected(&mut self.report, &protection);
        self.protection = protection;
        self.locks.borrow_mut().clear();
        self.refresh();
    }

    /// What the analysis saw and did not read: other disks and subvolumes.
    pub fn not_entered(&self) -> &[NodeId] {
        &self.not_entered
    }

    /// The small files and the thin parts of the folder, for the circle.
    pub fn small_count(&self, slices: &[Slice<NodeId>]) -> usize {
        let drawn = slices.iter().filter(|slice| slice.ring == 0).count();
        let children = self.tree().children(self.folder).len();
        children - drawn + self.tree().node(self.folder).small_files as usize
    }

    pub fn modified(&self, node: NodeId) -> i64 {
        wording::seconds(self.tree().node(node).modified())
    }
}

/// What can go, for the circle.
#[derive(Debug, Default)]
pub struct CanGo {
    nodes: HashSet<NodeId>,
    /// How much of it is in each folder.
    sizes: HashMap<NodeId, u64>,
}

impl CanGo {
    /// Whether this part can go as a whole.
    pub fn holds(&self, node: NodeId) -> bool {
        self.nodes.contains(&node)
    }

    /// How much of it is in this folder.
    pub fn in_folder(&self, node: NodeId) -> u64 {
        self.sizes.get(&node).copied().unwrap_or(0)
    }

    /// Whether some of it is in this part, or around it.
    pub fn is_about(&self, tree: &Tree, node: NodeId) -> bool {
        self.sizes.contains_key(&node) || self.is_inside(tree, node)
    }

    fn is_inside(&self, tree: &Tree, node: NodeId) -> bool {
        self.nodes.contains(&node)
            || tree
                .ancestors(node)
                .any(|above| self.nodes.contains(&above))
    }
}

/// The last size of each day. What was cleaned the same day would be a peak in the
/// place of the end. Without another day, all of them stay.
fn one_a_day(points: Vec<Point>) -> Vec<Point> {
    let day = |point: &Point| calendar::day(point.date);
    if points.first().map(day) == points.last().map(day) {
        return points;
    }
    let mut days: Vec<Point> = Vec::new();
    for point in points {
        match days.last_mut() {
            Some(last) if day(last) == day(&point) => {
                *last = Point {
                    after_a_gap: last.after_a_gap,
                    ..point
                };
            }
            _ => days.push(point),
        }
    }
    days
}

fn mark_protected(report: &mut Arc<Report>, protection: &Protection) {
    for cache in &mut Arc::make_mut(report).caches {
        cache.protected = protection.reason(&cache.path);
    }
}
