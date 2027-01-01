//! What the pointer does with a part: carrying it to the bin, and the menu that
//! opens on it. Both keep the part they started with, whatever is under the
//! pointer later.

use super::copies::Ask;
use super::explorer::Explorer;
use super::{App, Message, Screen};
use crate::engine::tree::NodeId;
use crate::i18n::t;
use crate::wording;
use iced::{Point, Task};
use std::path::PathBuf;

/// The group of a choice of the menu, as the mock-up orders them: the ways in, what
/// goes or is looked at again, what keeps or leaves the total.
pub fn group_of(message: &Message) -> u8 {
    match message {
        Message::Enter(_) | Message::OpenFolder(_) | Message::CountAgain(_) => 0,
        Message::Protect(_)
        | Message::RemoveEntry(_)
        | Message::ShowProtection
        | Message::DoNotCount(_) => 2,
        _ => 1,
    }
}

/// Parts on their way to the bin.
#[derive(Debug, Clone, PartialEq)]
pub struct Carried {
    pub nodes: Vec<NodeId>,
    /// Its name, or how many there are.
    pub name: String,
    pub size: u64,
    /// Why the bin does not take it.
    pub refusal: Option<String>,
}

/// The menu of one part.
#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    pub node: NodeId,
    pub path: PathBuf,
    pub at: Point,
    /// The line that the arrows are on.
    pub line: Option<usize>,
}

impl App {
    pub(super) fn carry(&mut self, nodes: Vec<NodeId>) {
        if self.is_asking() {
            return;
        }
        let Screen::Ready(explorer) = &self.screen else {
            return;
        };
        let name = match nodes.as_slice() {
            [] => return,
            [only] => explorer.name_of(*only),
            several => wording::count("items", several.len() as u64),
        };
        let refusal = nodes.iter().find_map(|node| explorer.locked(*node));
        self.menu = None;
        self.carried = Some(Carried {
            size: explorer.gain(nodes.iter().copied()),
            refusal: refusal.map(|refusal| refusal.message()),
            name,
            nodes,
        });
    }

    pub(super) fn drop_carried(&mut self, on_the_bin: bool) -> Task<Message> {
        match self.carried.take() {
            Some(carried) if on_the_bin => self.set_aside(&carried.nodes),
            _ => Task::none(),
        }
    }

    pub(super) fn open_menu(&mut self, node: NodeId, at: Point) {
        if self.is_asking() {
            return;
        }
        if let Screen::Ready(explorer) = &self.screen {
            self.carried = None;
            self.menu = Some(Menu {
                node,
                path: explorer.tree().path(node),
                at,
                line: None,
            });
        }
    }

    /// What the menu offers, in order: in their groups, each keeping its order.
    pub fn menu_choices(&self) -> Vec<(&'static str, Message)> {
        let (Some(menu), Screen::Ready(explorer)) = (&self.menu, &self.screen) else {
            return Vec::new();
        };
        let mut choices = self.choices(explorer, menu.node, &menu.path);
        choices.sort_by_key(|(_, message)| group_of(message));
        choices
    }

    /// Everything that can be done with a part, the same in the menu and under
    /// its explanation.
    pub fn choices(
        &self,
        explorer: &Explorer,
        node: NodeId,
        path: &std::path::Path,
    ) -> Vec<(&'static str, Message)> {
        use crate::engine::bin::Refusal;
        use crate::engine::protection::Reason;
        let open = Message::OpenFolder(path.to_path_buf());
        if explorer.gone().contains_key(&node) {
            let again = Message::ReadAgain(vec![path.to_path_buf()]);
            return vec![(t("read_around"), again)];
        }
        if explorer.left_out().contains_key(&node) {
            let again = Message::CountAgain(path.to_path_buf());
            return vec![(t("count_again"), again), (t("open_folder"), open)];
        }
        let mut choices = if explorer.tree().node(node).is_folder() {
            vec![(t("enter"), Message::Enter(node)), (t("open_folder"), open)]
        } else {
            vec![(t("open_its_folder"), open)]
        };
        if explorer.is_partial() {
            return choices;
        }
        if let Some(game) = explorer.steam().game_in(path) {
            choices.push((t("uninstall"), Message::Uninstall(game)));
        }
        match (explorer.locked(node), self.waiting.holding(path)) {
            (Some(Refusal::Protected(Reason::Own(entry))), _) => {
                let home = self.places.as_ref().map(|places| places.home.clone());
                let exact = home.is_some_and(|home| {
                    crate::engine::protection::Protection::names_exactly(&entry, &home, path)
                });
                // Taking a pattern away would free other folders.
                if exact {
                    choices.push((t("stop_protecting"), Message::RemoveEntry(entry)));
                } else {
                    choices.push((t("own_list_show"), Message::ShowProtection));
                }
            }
            (Some(_), _) => {}
            (None, Some(waiting)) => {
                choices.push((t("take_out"), Message::TakeOut(waiting.to_path_buf())));
            }
            (None, None) => {
                choices.push((t("set_aside"), Message::SetAside(vec![node])));
                choices.push((t("protect"), Message::Protect(node)));
            }
        }
        let again = Message::ReadAgain(vec![path.to_path_buf()]);
        choices.push((t("read_again"), again));
        if self.can_look_for_copies(explorer, node, path) {
            let look = Ask::LookIn(path.to_path_buf());
            choices.push((t("copies_in"), Message::Copies(look)));
        }
        if explorer.tree().node(node).is_folder() {
            choices.push((t("do_not_count"), Message::DoNotCount(node)));
        }
        choices
    }
}
