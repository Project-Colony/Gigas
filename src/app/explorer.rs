//! A finished analysis and where the user is in it. No drawing here, and
//! nothing that touches the user's files.

use crate::engine::analysis::Report;
use crate::engine::bin::{Candidate, Refusal};
use crate::engine::caches::{self, Cache, Rule};
use crate::engine::culprit::{self, Culprit};
use crate::engine::history::{Baseline, Change, Missing, Past, Point, Why};
use crate::engine::protection::Protection;
use crate::engine::tree::{Kind, NodeId, Tree};
use crate::preferences::{Growth, LeftOut, Prefs};
use crate::ui::ring::{self, Move, Part, Slice};
use crate::wording;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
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
    /// The room that they still have in the circle, in each folder around them.
    kept_room: HashMap<NodeId, u64>,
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
    /// A build writes in this one: it cannot be ticked.
    Busy(NodeId),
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
        let missing = Missing::of(&report.request, &report.scan);
        let mut explorer = Self {
            baseline: report.history.baseline(&missing),
            is_chosen_day: false,
            missing,
            travel: None,
            growth: prefs.growth,
            left_out: HashMap::new(),
            kept_room: HashMap::new(),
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
        let gain = match self.change(node) {
            Some(Change::Grown(gain)) => gain,
            Some(Change::Appeared) => size,
            _ => return false,
        };
        gain >= self.growth.minimum
            && u128::from(gain) * 100 >= u128::from(size) * u128::from(self.growth.percent)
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
        let size = self.tree().node(node).size;
        self.without(node, |report| report.scan.tree.leave_out(node));
        self.missing.left_out.push(path.clone());
        self.find_left_out(&[LeftOut { path, size }]);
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
        self.kept_room.clear();
        for (node, size) in &self.left_out {
            for around in std::iter::once(*node).chain(tree.ancestors(*node)) {
                *self.kept_room.entry(around).or_default() += size;
            }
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
        let is_building = caches.iter().any(|cache| cache.node == node && cache.busy);
        is_building.then_some(Refusal::Building)
    }

    /// Whether `node` is `above` or somewhere in it.
    fn is_in(&self, node: NodeId, above: NodeId) -> bool {
        node == above || self.tree().ancestors(node).any(|folder| folder == above)
    }

    /// The slices of the circle, and the size of what is too thin for one.
    pub fn slices(&self) -> (Vec<Slice<NodeId>>, u64) {
        /// More of them would be too thin.
        const MOST: usize = 400;
        let parts = self.parts_of(self.folder).take(MOST);
        let parts = parts.map(|(what, size)| Part {
            what,
            size,
            inside: self.parts_of(what).take(MOST).collect(),
        });
        ring::lay_out(parts, self.room_of(self.folder))
    }

    /// The size that a part is drawn with: what was left out keeps its place.
    fn room_of(&self, node: NodeId) -> u64 {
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
        let gain = |slice: &Slice<NodeId>| match self.change(slice.what) {
            Some(Change::Grown(gain)) => gain,
            Some(Change::Appeared) => self.tree().node(slice.what).size,
            _ => 0,
        };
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
        let first = children.iter().take(200).rev().max_by_key(|id| grown(id));
        let first = first.copied();
        self.choose(first);
        self.is_picked = false;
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
                (_, Some(Change::Grown(gain))) => (Some(node), gain.cast_signed()),
                (_, Some(Change::Appeared)) => (Some(node), tree.node(node).size.cast_signed()),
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
                points: if tree.node(node).is_folder() {
                    history.points(&path)
                } else {
                    Vec::new()
                },
                caches: caches::totals_below(&self.report.caches, tree, node),
                locked: self.locked(node),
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

    /// Opens the folder above. False at the top.
    pub fn up(&mut self) -> bool {
        let Some(above) = self.tree().parent(self.folder) else {
            return false;
        };
        let left = self.folder;
        self.folder = above;
        let place = self.place_of(left);
        self.folder = left;
        self.go(above, |start, sweep| Move::OutOf { start, sweep }, place);
        self.choose(Some(left));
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
        let (slices, _) = self.slices();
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
        } else if !self.chosen.is_some_and(|node| self.is_shown(node)) {
            self.choose_first();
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

    /// The lines of the list on screen.
    pub fn lines(&self) -> &[NodeId] {
        match self.stage {
            Stage::LargeFiles => &self.large,
            Stage::Circle | Stage::List => self.tree().children(self.folder),
        }
    }

    /// The place of the chosen part in the list on screen.
    pub fn chosen_line(&self) -> Option<usize> {
        let chosen = self.chosen?;
        self.lines().iter().position(|node| *node == chosen)
    }

    /// Moves in the list on screen.
    pub fn step_in_list(&mut self, step: Step) {
        let last = self.lines().len().saturating_sub(1);
        let line = match (self.chosen_line(), step) {
            (_, Step::Inwards) => last,
            (Some(line), Step::Next) => (line + 1).min(last),
            (Some(line), Step::Previous) => line.saturating_sub(1),
            _ => 0,
        };
        self.choose(self.lines().get(line).copied());
    }

    /// Moves along a ring, or from one to the other.
    pub fn step_in_circle(&mut self, step: Step) {
        let (slices, _) = self.slices();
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

    /// Chooses the part of this rank in the folder, the largest being 0.
    pub fn choose_rank(&mut self, rank: usize) {
        if let Some(node) = self.lines().get(rank).copied() {
            self.choose(Some(node));
        }
    }

    pub fn ticked(&self) -> &HashSet<NodeId> {
        &self.ticked
    }

    pub fn tick(&mut self, node: NodeId) {
        if !self.ticked.remove(&node) {
            self.ticked.insert(node);
        }
        self.weigh_ticked();
    }

    pub fn untick_all(&mut self) {
        self.ticked.clear();
        self.ticked_gain = 0;
    }

    /// The space that what is ticked frees at most.
    pub fn ticked_gain(&self) -> u64 {
        self.ticked_gain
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
            self.ticked.extend(nodes);
        }
        self.weigh_ticked();
    }

    /// Lists the caches that can go below a folder, grouped by rule. Nothing is
    /// ticked.
    pub fn list_caches(&mut self, below: NodeId) {
        self.untick_all();
        self.caches_below = below;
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
        self.groups = groups
            .into_iter()
            .flat_map(|(rule, size, nodes)| {
                let folders = if nodes.len() > 1 { &nodes[..] } else { &[] };
                let folders: Vec<_> = folders.iter().copied().map(CacheLine::Folder).collect();
                std::iter::once(CacheLine::Group { rule, size, nodes }).chain(folders)
            })
            .collect();
        let busy = self.busy_caches().into_iter().map(CacheLine::Busy);
        self.groups.extend(busy);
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

    /// The folders of the circle that hold a cache that can go.
    pub fn holds_caches(&self) -> HashSet<NodeId> {
        let below = self.caches_below;
        self.caches_that_can_go()
            .filter(|cache| self.is_in(cache.node, below))
            .flat_map(|cache| std::iter::once(cache.node).chain(self.tree().ancestors(cache.node)))
            .collect()
    }

    pub fn rule_of(&self, node: NodeId) -> Option<Rule> {
        self.report
            .caches
            .iter()
            .find(|cache| cache.node == node)
            .map(|cache| cache.rule)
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
        let parent = self.tree().parent(node);
        self.without(node, |report| report.scan.tree.remove(node));
        let tree = &self.report.scan.tree;
        let is_gone = |one: NodeId| one == node || tree.ancestors(one).any(|above| above == node);
        if is_gone(self.folder)
            && let Some(parent) = parent
        {
            self.folder = parent;
            self.motion = None;
        }
        match self.chosen {
            Some(chosen) if is_gone(chosen) => self.choose_first(),
            _ => self.refresh(),
        }
    }

    /// Takes everything below a part out of the lists, and changes the tree.
    fn without(&mut self, node: NodeId, change: impl FnOnce(&mut Report)) {
        let gone: HashSet<NodeId> = self.tree().below(node).collect();
        self.travel = None;
        self.locks.borrow_mut().clear();
        self.changes.borrow_mut().clear();
        let report = Arc::make_mut(&mut self.report);
        report.caches.retain(|cache| !gone.contains(&cache.node));
        change(report);

        self.ticked.retain(|node| !gone.contains(node));
        self.weigh_ticked();
        self.not_entered.retain(|node| !gone.contains(node));
        self.large.retain(|node| !gone.contains(node));
        self.left_out.retain(|node, _| !gone.contains(node));
        self.find_left_out(&[]);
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
    pub fn rest(&self, slices: &[Slice<NodeId>]) -> usize {
        let drawn = slices.iter().filter(|slice| slice.ring == 0).count();
        let children = self.tree().children(self.folder).len();
        children - drawn + self.tree().node(self.folder).small_files as usize
    }

    pub fn modified(&self, node: NodeId) -> i64 {
        wording::seconds(self.tree().node(node).modified())
    }
}

fn mark_protected(report: &mut Arc<Report>, protection: &Protection) {
    for cache in &mut Arc::make_mut(report).caches {
        cache.protected = protection.reason(&cache.path);
    }
}
