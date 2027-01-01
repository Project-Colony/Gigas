//! Finding files and folders by their name, in the analysis on screen.

use super::explorer::{Explorer, Stage, Step};
use super::{App, Message, Screen, Side};
use crate::engine::find::{self, Found, Pattern};
use crate::engine::tree::NodeId;
use crate::ui::focus;
use iced::Task;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The field where the name is written.
pub const FIELD: &str = "find";

#[derive(Debug, Default)]
pub struct Finder {
    number: u64,
    pub typed: String,
    /// `None` while it is looked for, and when nothing was typed.
    pub found: Option<Found>,
    /// The one that the user went to.
    at: Option<usize>,
    cancelled: Arc<AtomicBool>,
}

impl Drop for Finder {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

impl Finder {
    /// Whether a part has the name, holds something that has it, or is in it.
    pub fn is_about(&self, explorer: &Explorer, node: NodeId) -> bool {
        let Some(found) = &self.found else {
            return true;
        };
        let has_the_name = |node: NodeId| found.nodes.contains(&node);
        found.around.contains(&node) || explorer.tree().ancestors(node).any(has_the_name)
    }

    pub fn is_empty(&self) -> bool {
        self.typed.trim().is_empty()
    }
}

impl App {
    pub(super) fn open_finder(&mut self) -> Task<Message> {
        if self.is_asking() {
            return Task::none();
        }
        let Screen::Ready(explorer) = &mut self.screen else {
            return Task::none();
        };
        explorer.back_to_today();
        if self.finder.is_none() {
            self.finder = Some(Finder::default());
        }
        // The large files are a list of their own.
        if explorer.stage == Stage::LargeFiles {
            explorer.show(Stage::List);
        }
        self.menu = None;
        self.side = Side::About;
        self.side_offset = 0.0;
        self.table_offset = 0.0;
        focus::on(FIELD)
    }

    pub(super) fn type_name_to_find(&mut self, typed: String) -> Task<Message> {
        // The field at the top is always there: writing in it opens the search.
        if self.finder.is_none() {
            if self.is_asking() || !matches!(self.screen, Screen::Ready(_)) {
                return Task::none();
            }
            let _ = self.open_finder();
        }
        if let Some(finder) = &mut self.finder {
            finder.typed = typed;
        }
        self.table_offset = 0.0;
        self.search_again()
    }

    /// Looks for what is typed in the analysis as it is now.
    pub(super) fn search_again(&mut self) -> Task<Message> {
        let (Some(finder), Screen::Ready(explorer)) = (&mut self.finder, &self.screen) else {
            return Task::none();
        };
        self.number += 1;
        let number = self.number;
        finder.cancelled.store(true, Ordering::Relaxed);
        finder.cancelled = Arc::default();
        finder.number = number;
        finder.at = None;
        let Some(pattern) = Pattern::new(&finder.typed) else {
            finder.found = None;
            return Task::none();
        };
        let cancelled = Arc::clone(&finder.cancelled);
        let found = find::start(explorer.shared_report(), pattern, cancelled);
        Task::run(found, move |found| Message::Found(number, found))
    }

    /// Takes what left the tree out of what was found, until it is looked for again.
    pub(super) fn prune_found(&mut self) {
        if let (Some(finder), Screen::Ready(explorer)) = (&mut self.finder, &self.screen)
            && let Some(found) = &mut finder.found
        {
            let tree = explorer.tree();
            found.nodes.retain(|node| tree.is_there(*node));
        }
    }

    /// Whether a list is on screen: a small window has one in the place of the circle.
    pub(super) fn shows_a_list(&self) -> bool {
        self.home_stage() == Stage::List
            || matches!(&self.screen, Screen::Ready(explorer) if explorer.stage != Stage::Circle)
    }

    pub(super) fn found(&mut self, number: u64, found: Found) {
        let is_list = self.shows_a_list();
        let Screen::Ready(explorer) = &mut self.screen else {
            return;
        };
        let Some(finder) = self.finder.as_mut().filter(|one| one.number == number) else {
            return;
        };
        if is_list && !explorer.ticked().is_empty() {
            let nodes: HashSet<_> = found.nodes.iter().copied().collect();
            explorer.keep_ticked(|node| nodes.contains(&node));
        }
        // The one that the user went to, or the largest: the explanation is about
        // something that was found.
        let chosen = explorer.chosen().filter(|_| explorer.is_picked());
        finder.at = chosen.and_then(|chosen| found.nodes.iter().position(|one| *one == chosen));
        if finder.at.is_none()
            && let Some(first) = found.nodes.first()
        {
            if is_list {
                finder.at = Some(0);
                explorer.suggest(*first);
            } else if let Some(part) = explorer.drawn_around(*first) {
                explorer.suggest(part);
            }
        }
        finder.found = Some(found);
    }

    /// Goes to the next one that has the name, largest first, and around.
    pub(super) fn find_next(&mut self, step: Step) -> Task<Message> {
        let is_list = self.shows_a_list();
        let (Some(finder), Screen::Ready(explorer)) = (&mut self.finder, &mut self.screen) else {
            return Task::none();
        };
        let Some(found) = finder
            .found
            .as_ref()
            .filter(|found| !found.nodes.is_empty())
        else {
            return Task::none();
        };
        let count = found.nodes.len();
        let next = match (step, finder.at) {
            (Step::Previous, Some(at)) => (at + count - 1) % count,
            (Step::Previous, None) => count - 1,
            (_, Some(at)) => (at + 1) % count,
            (_, None) => 0,
        };
        finder.at = Some(next);
        let node = found.nodes[next];
        if is_list {
            explorer.choose(Some(node));
        } else {
            explorer.go_to(node);
        }
        self.side = Side::About;
        self.follow_table()
    }

    /// A line that the user chose is where the next one counts from.
    pub(super) fn find_from(&mut self, node: NodeId) {
        if let Some(finder) = &mut self.finder
            && let Some(found) = &finder.found
        {
            finder.at = found
                .nodes
                .iter()
                .position(|one| *one == node)
                .or(finder.at);
        }
    }

    /// Leaves the parts as they are, with the one that was found.
    pub(super) fn close_finder(&mut self) {
        self.finder = None;
        self.table_offset = 0.0;
        let is_list = self.shows_a_list();
        if let Screen::Ready(explorer) = &mut self.screen {
            // The list goes back to one folder, the one of the part that the user chose.
            if is_list {
                match explorer.chosen().filter(|_| explorer.is_picked()) {
                    Some(chosen) => explorer.go_to(chosen),
                    None => explorer.choose_in_sight(),
                }
            }
        }
    }

    /// What was found, for the list. `None` when the list is the one of a folder.
    pub fn listed_matches(&self) -> Option<&[NodeId]> {
        let finder = self.finder.as_ref()?;
        finder.found.as_ref().map(|found| found.nodes.as_slice())
    }
}
