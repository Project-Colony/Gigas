//! What was asked to go to the bin, from the check to the result.

use crate::engine::bin::emptying::Returned;
use crate::engine::bin::{Candidate, Entry, Original, Refusal, Review};
use crate::engine::tree::NodeId;
use crate::wording;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The keys and clicks of what came before the question are not answers to it.
pub const DEAF: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Waiting,
    Accepted(Review),
    /// It stays where it is, with the reason to show.
    Refused(Refusal),
    Moved(Entry),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub candidate: Candidate,
    /// `None` when the analysis on screen does not have it.
    pub node: Option<NodeId>,
    pub state: State,
    /// What the user wrote, when the name has to be written.
    pub typed: String,
}

impl Item {
    /// The name to write.
    pub fn name(&self) -> String {
        let path = &self.candidate.path;
        wording::visible(path.file_name().unwrap_or(path.as_os_str()))
    }

    pub fn is_accepted(&self) -> bool {
        matches!(self.state, State::Accepted(_))
    }

    /// Whether the name is still missing.
    pub fn needs_its_name(&self) -> bool {
        matches!(&self.state, State::Accepted(review) if !review.cautions.is_empty())
            && !self.is_named()
    }

    /// Without its accents and its capitals: writing it is what counts.
    pub fn is_named(&self) -> bool {
        let path = &self.candidate.path;
        let raw = path.file_name().unwrap_or(path.as_os_str());
        let typed = wording::bare(&self.typed);
        if typed.is_empty() {
            return !self.typed.trim().is_empty() && self.typed.trim() == self.name();
        }
        typed == wording::bare(&raw.to_string_lossy()) || typed == wording::bare(&self.name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Checking,
    /// The user decides.
    Ready,
    Moving,
    Done,
}

/// The part of the items that other files use too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shared {
    Counting,
    /// The disk does not say.
    Unknown,
    Known(u64),
}

/// The count of the shared part, which starts again when an item is left out.
#[derive(Debug, Default)]
pub struct Count {
    /// Tells its answer from those of the counts before.
    pub number: u64,
    pub cancelled: Arc<AtomicBool>,
}

impl Drop for Count {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

#[derive(Debug)]
pub struct Basket {
    /// Tells its answers from those of a basket that was closed.
    pub number: u64,
    pub items: Vec<Item>,
    pub phase: Phase,
    /// The space that the accepted items free at most.
    pub gain: u64,
    pub shared: Shared,
    pub sharing: Count,
    /// What the last emptying gave back.
    pub last: Option<Returned>,
    pub asked_at: Instant,
    pub ready_at: Option<Instant>,
    /// The items being moved, in the order they were sent.
    sent: Vec<usize>,
    /// The bytes that were read to compare the copies, and all there are. `None` when no
    /// copy goes.
    pub compared: Option<(u64, u64)>,
    pub cancelled: Arc<AtomicBool>,
}

impl Basket {
    pub fn new(
        number: u64,
        items: Vec<(Candidate, Option<NodeId>)>,
        last: Option<Returned>,
    ) -> Self {
        Self {
            number,
            items: items
                .into_iter()
                .map(|(candidate, node)| Item {
                    candidate,
                    node,
                    state: State::Waiting,
                    typed: String::new(),
                })
                .collect(),
            phase: Phase::Checking,
            gain: 0,
            shared: Shared::Counting,
            sharing: Count::default(),
            last,
            asked_at: Instant::now(),
            ready_at: None,
            sent: Vec::new(),
            compared: None,
            cancelled: Arc::default(),
        }
    }

    pub fn candidates(&self) -> Vec<Candidate> {
        self.items
            .iter()
            .map(|item| item.candidate.clone())
            .collect()
    }

    pub fn reviewed(&mut self, position: usize, answer: Result<Review, Refusal>) {
        if let Some(item) = self.items.get_mut(position) {
            item.state = match answer {
                Ok(review) => State::Accepted(review),
                Err(refusal) => State::Refused(refusal),
            };
        }
        if self.waiting() == 0 {
            self.ready();
        }
    }

    fn ready(&mut self) {
        self.phase = Phase::Ready;
        self.ready_at = Some(Instant::now());
    }

    /// Whether the button that moves everything works: something can go, every
    /// name that is asked for is written, and the question was there to be seen.
    pub fn can_move(&self) -> bool {
        self.is_complete() && self.ready_at.is_some_and(|since| since.elapsed() >= DEAF)
    }

    pub fn is_complete(&self) -> bool {
        self.phase == Phase::Ready
            && self.accepted().next().is_some()
            && self.missing_name().is_none()
    }

    /// The first item whose name is still to be written.
    pub fn missing_name(&self) -> Option<usize> {
        self.items.iter().position(Item::needs_its_name)
    }

    /// Takes the accepted items, which are to be moved now.
    pub fn send(&mut self) -> Vec<Candidate> {
        self.phase = Phase::Moving;
        self.sent = (0..self.items.len())
            .filter(|index| self.items[*index].is_accepted())
            .collect();
        let copies = self.sent.iter().map(|index| &self.items[*index].candidate);
        let copies = copies.filter_map(|copy| copy.copy_of.as_ref());
        let bytes = copies.map(Original::bytes_to_compare).sum();
        self.compared = (bytes > 0).then_some((0, bytes));
        self.sent
            .iter()
            .map(|index| {
                let item = &mut self.items[*index];
                let is_named = item.is_named();
                if let State::Accepted(review) = &mut item.state
                    && is_named
                {
                    item.candidate.agreed = std::mem::take(&mut review.cautions);
                }
                item.state = State::Waiting;
                item.candidate.clone()
            })
            .collect()
    }

    /// Notes the answer for the item at `position` among those sent. Returns
    /// what is gone.
    pub fn moved(
        &mut self,
        position: usize,
        answer: Result<Entry, Refusal>,
    ) -> Option<(PathBuf, Option<NodeId>)> {
        let item = &mut self.items[*self.sent.get(position)?];
        let gone = match answer {
            Ok(entry) => {
                item.state = State::Moved(entry);
                Some((item.candidate.path.clone(), item.node))
            }
            Err(refusal) => {
                item.state = State::Refused(refusal);
                None
            }
        };
        if self.waiting() == 0 {
            self.phase = Phase::Done;
        }
        gone
    }

    /// The thread behind the answers ended. What it did not answer for did not
    /// move, or the analysis will tell.
    pub fn ended(&mut self) {
        for item in &mut self.items {
            if item.state == State::Waiting {
                item.state = State::Refused(Refusal::Stopped);
            }
        }
        match self.phase {
            Phase::Checking => self.ready(),
            Phase::Moving => self.phase = Phase::Done,
            Phase::Ready | Phase::Done => {}
        }
    }

    pub fn waiting(&self) -> usize {
        self.count(|state| *state == State::Waiting)
    }

    pub fn count(&self, is: impl Fn(&State) -> bool) -> usize {
        self.items.iter().filter(|item| is(&item.state)).count()
    }

    pub fn accepted(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|item| item.is_accepted())
    }

    /// What stays only because the analysis is too old.
    pub fn outdated(&self) -> Vec<PathBuf> {
        let is_outdated =
            |state: &State| matches!(state, State::Refused(refusal) if refusal.is_outdated());
        let items = self.items.iter().filter(|item| is_outdated(&item.state));
        items.map(|item| item.candidate.path.clone()).collect()
    }

    /// What moved, to put it back.
    pub fn entries(&self) -> Vec<Entry> {
        self.items
            .iter()
            .filter_map(|item| match &item.state {
                State::Moved(entry) => Some(entry.clone()),
                _ => None,
            })
            .collect()
    }
}

impl Drop for Basket {
    /// Closing it stops the checks and leaves the rest in place.
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}
