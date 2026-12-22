//! What was asked to go to the bin, from the check to the result.

use crate::engine::bin::{Candidate, Entry, Refusal};
use crate::engine::tree::NodeId;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Waiting,
    Accepted,
    /// It stays where it is, with the reason to show.
    Refused(Refusal),
    Moved(Entry),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub candidate: Candidate,
    pub node: NodeId,
    pub state: State,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Checking,
    /// The user decides.
    Ready,
    Moving,
    Done,
}

#[derive(Debug)]
pub struct Basket {
    /// Tells its answers from those of a basket that was closed.
    pub number: u64,
    pub items: Vec<Item>,
    pub phase: Phase,
    /// The space that the accepted items free at most.
    pub gain: u64,
    /// The items being moved, in the order they were sent.
    sent: Vec<usize>,
    pub cancelled: Arc<AtomicBool>,
}

impl Basket {
    pub fn new(number: u64, items: Vec<(Candidate, NodeId)>) -> Self {
        Self {
            number,
            items: items
                .into_iter()
                .map(|(candidate, node)| Item {
                    candidate,
                    node,
                    state: State::Waiting,
                })
                .collect(),
            phase: Phase::Checking,
            gain: 0,
            sent: Vec::new(),
            cancelled: Arc::default(),
        }
    }

    pub fn candidates(&self) -> Vec<Candidate> {
        self.items
            .iter()
            .map(|item| item.candidate.clone())
            .collect()
    }

    pub fn reviewed(&mut self, position: usize, answer: Result<(), Refusal>) {
        if let Some(item) = self.items.get_mut(position) {
            item.state = match answer {
                Ok(()) => State::Accepted,
                Err(refusal) => State::Refused(refusal),
            };
        }
        if self.waiting() == 0 {
            self.phase = Phase::Ready;
        }
    }

    /// Takes the accepted items, which are to be moved now.
    pub fn send(&mut self) -> Vec<Candidate> {
        self.phase = Phase::Moving;
        self.sent = (0..self.items.len())
            .filter(|index| self.items[*index].state == State::Accepted)
            .collect();
        self.sent
            .iter()
            .map(|index| {
                self.items[*index].state = State::Waiting;
                self.items[*index].candidate.clone()
            })
            .collect()
    }

    /// Notes the answer for the item at `position` among those sent. Returns
    /// the node that is gone.
    pub fn moved(&mut self, position: usize, answer: Result<Entry, Refusal>) -> Option<NodeId> {
        let item = &mut self.items[*self.sent.get(position)?];
        let gone = match answer {
            Ok(entry) => {
                item.state = State::Moved(entry);
                Some(item.node)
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
        self.phase = match self.phase {
            Phase::Checking => Phase::Ready,
            Phase::Moving => Phase::Done,
            phase => phase,
        };
    }

    pub fn waiting(&self) -> usize {
        self.count(|state| *state == State::Waiting)
    }

    pub fn count(&self, is: impl Fn(&State) -> bool) -> usize {
        self.items.iter().filter(|item| is(&item.state)).count()
    }

    pub fn accepted(&self) -> impl Iterator<Item = &Item> {
        self.items
            .iter()
            .filter(|item| item.state == State::Accepted)
    }

    /// Whether something stays only because the analysis is too old.
    pub fn is_outdated(&self) -> bool {
        self.count(|state| matches!(state, State::Refused(refusal) if refusal.is_outdated())) > 0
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
