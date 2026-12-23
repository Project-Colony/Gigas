//! The bin, from what waits next to it to what comes back when it is emptied.

use super::basket::{Basket, Count, Phase, Shared, State};
use super::waiting;
use super::{App, CANCEL, Message, Screen, Side};
use crate::desktop::{self, Shown};
use crate::engine::background;
use crate::engine::bin::contents;
use crate::engine::bin::emptying::{self, Returned};
use crate::engine::bin::{
    self, Binned, Candidate, Entry, Journal, Naming, PutBackError, Refusal, Review,
};
use crate::engine::problem::Problem;
use crate::engine::shared;
use crate::engine::tree::NodeId;
use crate::i18n::{t, t_with};
use crate::preferences::LeftOut;
use crate::ui::focus;
use crate::wording;
use iced::Task;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the bins hold, as far as it was read.
#[derive(Debug, Default)]
pub struct Contents {
    /// Last one first.
    pub items: Vec<Binned>,
    /// Those whose old place is taken: a second name is offered.
    pub taken: HashSet<PathBuf>,
    /// The reading that runs, or the last one.
    number: u64,
    cancelled: Arc<AtomicBool>,
}

impl Contents {
    pub fn size(&self) -> u64 {
        self.items.iter().map(|item| item.entry.size).sum()
    }

    /// Whether the size of something is still being worked out.
    pub fn is_measuring(&self) -> bool {
        self.items.iter().any(|item| !item.measured)
    }

    /// What Gigas put there and can put back.
    pub fn own(&self) -> Vec<Entry> {
        self.items
            .iter()
            .filter(|item| item.by_gigas)
            .map(|item| item.entry.clone())
            .collect()
    }
}

/// The user empties the bin in the file manager, and Gigas looks at the disks.
#[derive(Debug)]
pub struct Emptying {
    number: u64,
    /// The space, or `None` as long as nothing left the bin.
    pub returned: Option<u64>,
    /// What was in the bins before: their folders are read again after it.
    was_there: Vec<PathBuf>,
    cancelled: Arc<AtomicBool>,
}

impl Drop for Emptying {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

/// What Ctrl+Z takes back, in this window.
#[derive(Debug, Clone, PartialEq)]
pub enum Undo {
    Move(Vec<Entry>),
    Protect(String),
    /// With those in it that were on the list before.
    LeaveOut(PathBuf, Vec<LeftOut>),
}

pub type PutBackAnswer = (Entry, Result<PathBuf, PutBackError>);

impl App {
    pub(super) fn journal(&self) -> Option<Journal> {
        Some(Journal::new(self.data.as_ref()?.join("bin.json")))
    }

    fn returned_file(&self) -> Option<PathBuf> {
        Some(self.data.as_ref()?.join("returned.json"))
    }

    pub(super) fn load_returned(&mut self) {
        self.last_returned = self.returned_file().and_then(|file| Returned::load(&file));
    }

    /// Reads the bins again. The sizes that are known stay.
    pub(super) fn read_bin(&mut self) -> Task<Message> {
        let (Some(journal), Some(places)) = (self.journal(), &self.places) else {
            return Task::none();
        };
        let data = places.data.clone();
        self.number += 1;
        let number = self.number;
        self.bin.cancelled.store(true, Ordering::Relaxed);
        self.bin.cancelled = Arc::default();
        self.bin.number = number;
        let known = self.bin.items.iter().filter(|item| item.measured);
        let known = known.map(|item| (item.entry.trashed.clone(), item.entry.size));
        let cancelled = Arc::clone(&self.bin.cancelled);
        Task::run(
            contents::read(data, journal, known.collect(), cancelled),
            move |event| Message::BinRead(number, event),
        )
    }

    pub(super) fn bin_read(&mut self, number: u64, event: contents::Event) {
        if number != self.bin.number {
            return;
        }
        match event {
            contents::Event::Listed(items, problem) => {
                self.bin.items = items;
                if !self.bin.taken.is_empty() {
                    let items = self.bin.items.iter();
                    let there: HashSet<_> = items.map(|item| &item.entry.trashed).collect();
                    self.bin.taken.retain(|path| there.contains(path));
                }
                if let Side::Bin(line) = &mut self.side {
                    *line = (*line).min(self.bin.items.len().saturating_sub(1));
                }
                if let Some(problem) = problem {
                    self.list_unreadable(&problem);
                }
            }
            contents::Event::Measured(sizes) => {
                // A bin can hold thousands of items: they are gone through once.
                let sizes: HashMap<_, _> = sizes.into_iter().collect();
                for item in &mut self.bin.items {
                    if let Some(size) = sizes.get(&item.entry.trashed) {
                        item.entry.size = *size;
                        item.measured = true;
                    }
                }
            }
        }
    }

    fn list_unreadable(&mut self, problem: &Problem) {
        let file = self.journal().map(|journal| wording::short(journal.file()));
        self.fail(t_with(
            "bin_unreadable",
            &[
                ("path", &file.unwrap_or_default()),
                ("error", &problem.message()),
            ],
        ));
    }

    /// Puts parts next to the bin. Nothing moves.
    pub(super) fn set_aside(&mut self, nodes: &[NodeId]) -> Task<Message> {
        if self.is_moving() {
            return Task::none();
        }
        let Screen::Ready(explorer) = &self.screen else {
            return Task::none();
        };
        let tree = explorer.tree();
        // The folder on screen holds everything that is drawn: nobody means it.
        let on_screen = |node: NodeId| {
            node == explorer.folder() || tree.ancestors(explorer.folder()).any(|one| one == node)
        };
        let (held, free): (Vec<_>, Vec<_>) =
            nodes.iter().copied().partition(|node| on_screen(*node));
        let free = free.into_iter();
        let free = free.map(|node| (node, explorer.candidate(node))).collect();
        let told = self.set_candidates_aside(free);
        let held = (!held.is_empty()).then(|| t("refusal_on_screen").to_string());
        told.or(held).map_or(Task::none(), |text| self.tell(text))
    }

    /// The same for parts of the analysis on screen. Gives what to say when one of them
    /// stays.
    pub(super) fn set_candidates_aside(
        &mut self,
        candidates: Vec<(NodeId, Candidate)>,
    ) -> Option<String> {
        let mut told = None;
        let is_alone = candidates.len() == 1;
        for (node, candidate) in candidates {
            let Screen::Ready(explorer) = &self.screen else {
                return None;
            };
            let refusal = explorer.locked(node);
            let refusal = refusal.or_else(|| self.needed_by_a_copy(&candidate.path));
            if let Some(refusal) = refusal {
                told = Some(refusal.message());
                continue;
            }
            let item = waiting::Item {
                candidate,
                node: Some(node),
            };
            if !self.waiting.add(item) && is_alone {
                told = Some(t("waits_already").to_string());
            }
        }
        self.weigh_waiting();
        told
    }

    pub(super) fn take_out(&mut self, path: &Path) {
        self.waiting.take_out(path);
        self.weigh_waiting();
        if let Side::Waiting(line) = &mut self.side {
            *line = (*line).min(self.waiting.items().len().saturating_sub(1));
            if self.waiting.items().is_empty() {
                self.close_side();
            }
        }
    }

    fn weigh_waiting(&mut self) {
        self.waiting.gain = match &self.screen {
            Screen::Ready(explorer) => {
                let elsewhere = self.waiting.size(|item| item.node.is_none());
                explorer.gain(self.waiting.nodes()) + elsewhere
            }
            _ => self.waiting.size(|_| true),
        };
    }

    /// Finds what waits in the analysis that is now on screen, and says when
    /// something is no longer there.
    pub(super) fn follow_waiting(&mut self) -> Task<Message> {
        match self.rebind_waiting() {
            0 => Task::none(),
            gone => self.tell(wording::count("no_longer_waiting", gone as u64)),
        }
    }

    /// The same without a word. Returns how many are gone.
    pub(super) fn rebind_waiting(&mut self) -> usize {
        let Screen::Ready(explorer) = &self.screen else {
            return 0;
        };
        let tree = explorer.tree();
        let root = tree.path(tree.root());
        let gone = self.waiting.follow(&root, |path| {
            let node = tree.find(path)?;
            let is_free = explorer.locked(node).is_none();
            is_free.then(|| waiting::Item {
                candidate: explorer.candidate(node),
                node: Some(node),
            })
        });
        self.weigh_waiting();
        if self.waiting.items().is_empty() && matches!(self.side, Side::Waiting(_)) {
            self.side = Side::About;
        }
        gone
    }

    pub(super) fn basket(&mut self, number: u64) -> Option<&mut Basket> {
        match &mut self.side {
            Side::Basket(basket) if basket.number == number => Some(basket),
            _ => None,
        }
    }

    /// Checks everything that waits, then asks.
    pub(super) fn ask_to_move(&mut self) -> Task<Message> {
        // An analysis that runs may be about the same folders.
        if self.is_asking() || matches!(self.screen, Screen::Reading(_)) {
            return Task::none();
        }
        self.read_protected();
        if self.prefs.protection_lost {
            self.fail(t("protection_lost").to_string());
            return Task::none();
        }
        let Some(guards) = self.guards() else {
            return Task::none();
        };
        let wanted = self.waiting.candidates();
        if wanted.is_empty() {
            return Task::none();
        }
        self.menu = None;
        // It would give other numbers to what is asked about, and begins again after
        // the answer.
        self.again = None;
        self.number += 1;
        let number = self.number;
        let basket = Basket::new(number, wanted, self.last_returned);
        let answers = bin::review_all(basket.candidates(), guards, Arc::clone(&basket.cancelled));
        self.side = Side::Basket(basket);
        self.side_offset = 0.0;
        Task::batch([
            Task::run(answers, move |(position, answer)| {
                Message::Reviewed(number, position, answer)
            })
            .chain(Task::done(Message::BasketEnded(number))),
            focus::on(CANCEL),
        ])
    }

    pub(super) fn reviewed(
        &mut self,
        number: u64,
        position: usize,
        answer: Result<Review, Refusal>,
    ) -> Task<Message> {
        let Some(basket) = self.basket(number) else {
            return Task::none();
        };
        basket.reviewed(position, answer);
        if basket.phase == Phase::Ready {
            return self.basket_is_ready();
        }
        Task::none()
    }

    /// Everything was checked: says what comes back, and looks for what may not.
    fn basket_is_ready(&mut self) -> Task<Message> {
        self.count_gain();
        self.number += 1;
        let number = self.number;
        let Side::Basket(basket) = &mut self.side else {
            return Task::none();
        };
        // The count before was about more items, and can end after this one.
        basket.sharing = Count {
            number,
            cancelled: Arc::default(),
        };
        let paths: Vec<_> = basket
            .accepted()
            .map(|item| item.candidate.path.clone())
            .collect();
        if paths.is_empty() {
            return Task::none();
        }
        Task::run(
            shared::count(paths, Arc::clone(&basket.sharing.cancelled)),
            move |part| Message::SharedCounted(number, part),
        )
    }

    pub(super) fn shared_counted(&mut self, number: u64, part: Option<u64>) {
        if let Side::Basket(basket) = &mut self.side
            && basket.sharing.number == number
        {
            basket.shared = part.map_or(Shared::Unknown, Shared::Known);
        }
    }

    /// Leaves an item out of the question, and out of what waits.
    pub(super) fn leave_out(&mut self, index: usize) -> Task<Message> {
        let Side::Basket(basket) = &mut self.side else {
            return Task::none();
        };
        if basket.phase != Phase::Ready || index >= basket.items.len() {
            return Task::none();
        }
        let item = basket.items.remove(index);
        basket.shared = Shared::Counting;
        let is_empty = basket.items.is_empty();
        self.waiting.take_out(&item.candidate.path);
        self.weigh_waiting();
        if is_empty {
            self.close_side();
            return Task::none();
        }
        self.basket_is_ready()
    }

    fn count_gain(&mut self) {
        if let Side::Basket(basket) = &mut self.side {
            let nodes: Vec<_> = basket.accepted().filter_map(|item| item.node).collect();
            let elsewhere: u64 = basket
                .accepted()
                .filter(|item| item.node.is_none())
                .map(|item| item.candidate.size)
                .sum();
            let here = match &self.screen {
                Screen::Ready(explorer) => explorer.gain(nodes),
                _ => 0,
            };
            basket.gain = here + elsewhere;
        }
    }

    pub(super) fn move_basket(&mut self) -> Task<Message> {
        let (Some(guards), Some(journal)) = (self.guards(), self.journal()) else {
            return Task::none();
        };
        let Side::Basket(basket) = &mut self.side else {
            return Task::none();
        };
        if !basket.can_move() {
            return Task::none();
        }
        let number = basket.number;
        let cancelled = Arc::clone(&basket.cancelled);
        let answers = bin::move_all(basket.send(), guards, journal, cancelled);
        Task::run(answers, move |step| match step {
            bin::Step::Compared { done, total } => Message::Compared(number, done, total),
            bin::Step::Answer(position, answer) => Message::Moved(number, position, answer),
        })
        .chain(Task::done(Message::BasketEnded(number)))
    }

    pub(super) fn moved(
        &mut self,
        number: u64,
        position: usize,
        answer: Result<Entry, Refusal>,
    ) -> Task<Message> {
        let Some(basket) = self.basket(number) else {
            return Task::none();
        };
        let gone = basket.moved(position, answer);
        let is_done = basket.phase == Phase::Done;
        if let Some((path, node)) = gone {
            self.menu = None;
            // Of the analysis on screen, or of the one below the disks.
            if let Some(explorer) = self.analysis_at_hand_mut()
                && let Some(node) = node.or_else(|| explorer.tree().find(&path))
            {
                explorer.remove(node);
            }
            self.prune_found();
            self.waiting.take_out(&path);
            self.weigh_waiting();
        }
        if is_done {
            return self.basket_is_done();
        }
        Task::none()
    }

    pub(super) fn basket_ended(&mut self, number: u64) -> Task<Message> {
        let Some(basket) = self.basket(number) else {
            return Task::none();
        };
        if basket.waiting() == 0 {
            return Task::none();
        }
        basket.ended();
        if basket.phase == Phase::Ready {
            self.basket_is_ready()
        } else {
            self.basket_is_done()
        }
    }

    fn basket_is_done(&mut self) -> Task<Message> {
        let mut entries = Vec::new();
        if let Side::Basket(basket) = &self.side {
            entries = basket.entries();
        }
        // The bin takes what they took, until it is emptied.
        let seen = self.read_around(entries.iter().map(|entry| entry.trashed.as_path()));
        if !entries.is_empty() && bin::CAN_PUT_BACK {
            self.undo.push(Undo::Move(entries));
        }
        Task::batch([self.read_bin(), self.search_again(), seen])
    }

    pub(super) fn take_back(&mut self) -> Task<Message> {
        match self.undo.pop() {
            Some(Undo::Move(entries)) => self.put_back(entries, Naming::Same),
            Some(Undo::Protect(entry)) => {
                self.notice = None;
                self.act(Message::RemoveEntry(entry))
            }
            Some(Undo::LeaveOut(path, inner)) => {
                self.notice = None;
                self.count_again(&path, inner)
            }
            None => self.tell(t("nothing_to_undo").to_string()),
        }
    }

    pub(super) fn put_back(&mut self, entries: Vec<Entry>, naming: Naming) -> Task<Message> {
        let Some(journal) = self.journal() else {
            return Task::none();
        };
        Task::run(
            background::run(move |send| {
                let answers: Vec<_> = entries
                    .into_iter()
                    .map(|entry| {
                        let answer = bin::put_back(&entry, &journal, naming);
                        (entry, answer)
                    })
                    .collect();
                send(answers);
            }),
            Message::WasPutBack,
        )
    }

    pub(super) fn was_put_back(&mut self, answers: Vec<PutBackAnswer>) -> Task<Message> {
        if matches!(self.side, Side::Basket(_)) {
            self.side = Side::About;
            self.side_offset = 0.0;
        }
        let mut back = Vec::new();
        let mut failed = Vec::new();
        for (entry, answer) in answers {
            // It is no longer something to take back.
            for undo in &mut self.undo {
                if let Undo::Move(entries) = undo {
                    entries.retain(|one| one.trashed != entry.trashed);
                }
            }
            match answer {
                Ok(place) => back.push((entry, place)),
                Err(error) => {
                    if error == PutBackError::PlaceTaken {
                        self.bin.taken.insert(entry.trashed.clone());
                    }
                    failed.push((entry, error));
                }
            }
        }
        self.undo
            .retain(|undo| !matches!(undo, Undo::Move(entries) if entries.is_empty()));

        let told = match (failed.first(), back.as_slice()) {
            (Some((entry, error)), _) => {
                // The list offers a second name.
                if *error == PutBackError::PlaceTaken {
                    self.open_side(Side::Bin(0));
                }
                let name = if entry.original == PathBuf::new() {
                    &entry.trashed
                } else {
                    &entry.original
                };
                self.fail(t_with(
                    "put_back_not_done",
                    &[
                        ("path", &wording::short(name)),
                        ("reason", &error.message()),
                    ],
                ));
                Task::none()
            }
            (None, [(entry, place)]) if *place != entry.original => {
                let name = place.file_name().map(wording::visible).unwrap_or_default();
                self.tell(t_with("was_put_back_as", &[("name", &name)]))
            }
            (None, back) => self.tell(wording::count("was_put_back", back.len() as u64)),
        };
        // They are seen again where they were, and no longer in the bin.
        let places = back
            .iter()
            .flat_map(|(entry, place)| [&entry.trashed, place]);
        let seen = self.read_around(places.map(PathBuf::as_path));
        Task::batch([told, self.read_bin(), seen])
    }

    /// Shows the bins in the file manager, where they are emptied, and follows
    /// what comes back.
    pub(super) fn open_bin(&mut self) -> Task<Message> {
        let Some(places) = &self.places else {
            return Task::none();
        };
        let data = places.data.clone();
        Task::run(
            background::run(move |send| {
                send(desktop::show_bin(&data).map_err(Problem::from));
            }),
            Message::BinOpened,
        )
    }

    pub(super) fn bin_opened(&mut self, answer: Result<Shown, Problem>) -> Task<Message> {
        // A folder of files is not a place where a bin is emptied.
        self.needs_command = !matches!(answer, Ok(Shown::Bin));
        if let Err(problem) = answer {
            self.fail(t_with("open_failed", &[("error", &problem.message())]));
        }
        let Some(places) = &self.places else {
            return Task::none();
        };
        if self.bin.items.is_empty() || !contents::SEES_ALL {
            return Task::none();
        }
        self.number += 1;
        let number = self.number;
        let cancelled = Arc::new(AtomicBool::new(false));
        let events = emptying::follow(
            self.bin.items.clone(),
            places.data.clone(),
            Arc::clone(&cancelled),
        );
        let items = self.bin.items.iter();
        self.emptying = Some(Emptying {
            number,
            returned: None,
            was_there: items.map(|item| item.entry.trashed.clone()).collect(),
            cancelled,
        });
        Task::run(events, move |event| Message::Emptying(number, event))
    }

    pub(super) fn emptied(&mut self, number: u64, event: emptying::Event) -> Task<Message> {
        let Some(emptying) = self
            .emptying
            .as_mut()
            .filter(|emptying| emptying.number == number)
        else {
            return Task::none();
        };
        match event {
            emptying::Event::Returning(returned) => {
                let is_first = emptying.returned.replace(returned).is_none();
                if is_first {
                    self.bins_changed()
                } else {
                    Task::none()
                }
            }
            emptying::Event::Nothing => {
                self.emptying = None;
                Task::none()
            }
            emptying::Event::Over {
                announced,
                returned,
            } => {
                if let Some(announced) = announced {
                    let both = Returned {
                        announced,
                        returned,
                    };
                    self.last_returned = Some(both);
                    if let Some(file) = self.returned_file()
                        && let Err(error) = both.save(&file)
                    {
                        tracing::warn!("cannot write {}: {error}", file.display());
                    }
                }
                let size = wording::size(returned);
                let told = self.tell(t_with("came_back", &[("size", &size)]));
                let changed = self.bins_changed();
                self.emptying = None;
                Task::batch([told, changed])
            }
        }
    }

    /// Something left the bins: reads them again, in the analyses too.
    fn bins_changed(&mut self) -> Task<Message> {
        let was_there = self.emptying.as_ref().map(|one| one.was_there.clone());
        let was_there = was_there.unwrap_or_default();
        let seen = self.read_around(was_there.iter().map(PathBuf::as_path));
        Task::batch([self.read_bin(), seen])
    }

    /// Whether the question before a move, or its result, is on screen.
    pub(super) fn is_asking(&self) -> bool {
        matches!(self.side, Side::Basket(_))
    }

    pub(super) fn is_moving(&self) -> bool {
        matches!(&self.side, Side::Basket(basket) if basket.phase == Phase::Moving)
    }

    /// Whether something of the question stays where it is and still waits.
    pub(super) fn has_leftovers(&self) -> bool {
        matches!(&self.side, Side::Basket(basket)
            if basket.phase != Phase::Done
                || basket.count(|state| matches!(state, State::Refused(_))) > 0)
            && !self.waiting.items().is_empty()
    }
}
