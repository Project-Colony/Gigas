//! What can go below the chosen part: the known caches, grouped by kind, with
//! what happens once they are gone. Nothing is ticked in advance.

use super::list::foot;
use super::{folder_name, list_line, short_path, side_title};
use crate::app::explorer::{CacheLine, Explorer};
use crate::app::{App, Message, SIDE};
use crate::engine::advice::{Advice, What};
use crate::engine::caches::Rule;
use crate::engine::tree::NodeId;
use crate::i18n::{t, t_with};
use crate::ui::Look;
use crate::ui::controls::{
    Tick, bold, command, detail, link_in, links, lock, one_line, outline, tick, unfold, waits,
    words,
};
use crate::ui::fit::measure;
use crate::ui::rows::{Heights, Rows};
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::{Column, column, container, row, space};
use iced::{Element, Length, Padding};
use std::path::Path;

pub fn view<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    width: f32,
    line: usize,
) -> Element<'a, Message> {
    let tree = explorer.tree();
    let below = explorer.caches_below();
    let is_everything = below == tree.root();
    let place = folder_name(app, &tree.path(below));
    let title = if is_everything {
        t("what_can_go").to_string()
    } else {
        t_with("what_can_go_in", &[("folder", &place)])
    };
    let (kept, kept_size) = explorer.protected_caches();
    let kept = (kept > 0).then(|| {
        let count = wording::count("caches_kept", kept as u64);
        let size = wording::size(kept_size);
        let text = t_with("caches_kept_size", &[("count", &count), ("size", &size)]);
        words(look, text, 12.0, look.faint)
    });
    let page = column![side_title(look, &title, width)].spacing(look.px(10.0));

    let lines = explorer.cache_lines();
    if lines.is_empty() {
        let nothing = if is_everything {
            t("no_cache_here").to_string()
        } else {
            t_with("no_cache", &[("folder", &place)])
        };
        let everywhere = outline(look, t("see_all_caches"), Some(Message::ShowAllCaches));
        return page
            .push(words(look, nothing, 15.0, look.muted))
            .push(kept)
            .push((!is_everything).then_some(everywhere))
            .into();
    }

    let rows = Rows {
        id: SIDE,
        heights: heights(app, explorer, look, width),
        offset: app.side_offset,
        view: app.window.height,
        has_head: false,
    };
    let look = *look;
    let list = rows.view(
        &look,
        |index| {
            let (top, bottom) = rows.heights.place(index);
            if lines[index] == CacheLine::ToOthers {
                return to_others(&look, bottom - top);
            }
            let entry = Entry::new(app, explorer, &lines[index]);
            entry.view(&look, width, bottom - top, index, index == line)
        },
        Message::SideScrolled,
    );
    page.push(words(&look, t("nothing_ticked_first"), 13.0, look.muted))
        .push(app.prefs.protected.is_empty().then(|| own_list(&look)))
        .push(list)
        .push(kept)
        .push(foot(&look, explorer.ticked().len(), explorer.ticked_gain()))
        .into()
}

/// Gigas cannot tell which caches the user wants to keep: their own list does.
fn own_list<'a>(look: &Look) -> Element<'a, Message> {
    let empty = container(words(look, t("own_list_empty"), 12.0, look.muted));
    let empty = empty.padding(Padding::from([look.px(5.0), 0.0]));
    let color = look.text_in(look.accent);
    let fill = link_in(
        look,
        t("own_list_fill"),
        color,
        Some(Message::ShowProtection),
    );
    links(look, [empty.into(), fill.into()])
}

/// Above what other programs clean.
fn to_others<'a>(look: &Look, height: f32) -> Element<'a, Message> {
    let texts = column![
        bold(look, t("to_others"), 14.0, look.heading),
        words(look, t("to_others_desc"), 11.0, look.muted),
    ]
    .spacing(look.px(1.0));
    container(texts)
        .padding(Padding::ZERO.left(look.px(9.0)).bottom(look.px(4.0)))
        .align_bottom(height)
        .into()
}

/// The build folder that a line is about, when it has parts that can go alone.
pub fn build_folder(explorer: &Explorer, line: &CacheLine) -> Option<NodeId> {
    let node = match line {
        CacheLine::Group { nodes, .. } if nodes.len() == 1 => nodes[0],
        CacheLine::Folder(node) => *node,
        _ => return None,
    };
    (!explorer.parts_of_cache(node).is_empty()).then_some(node)
}

/// The heights of the lines: what is written in them differs.
pub fn heights(app: &App, explorer: &Explorer, look: &Look, width: f32) -> Heights {
    let lines = explorer.cache_lines().iter();
    Heights::Each(
        lines
            .map(|line| match line {
                CacheLine::ToOthers => look.px(56.0).round(),
                line => Entry::new(app, explorer, line).height(look, width),
            })
            .collect(),
    )
}

/// What stands before a line.
enum Sign {
    /// The box and what it does.
    Box(Tick, Message),
    /// It waits next to the bin already.
    Waits,
    /// A program is at work in it.
    Busy,
    /// Another program does it.
    Command,
}

/// What a line says: a kind of cache, one of its folders, or both when it has
/// only one.
struct Entry {
    name: String,
    details: Vec<String>,
    size: u64,
    sign: Sign,
    /// What the pointer carries with the line.
    nodes: Vec<NodeId>,
    /// How far it is under the line of its kind.
    depth: u8,
    /// The build folder whose parts it shows, whether they are there, and how many it
    /// has.
    parts: Option<(NodeId, bool, usize)>,
    /// What to type in a terminal.
    command: Option<String>,
}

/// What the Space key does on a line: the same as its box.
pub fn on_space(app: &App, explorer: &Explorer, line: &CacheLine) -> Option<Message> {
    match Entry::new(app, explorer, line).sign {
        Sign::Box(_, message) => Some(message),
        Sign::Waits | Sign::Busy | Sign::Command => None,
    }
}

impl Entry {
    fn new(app: &App, explorer: &Explorer, line: &CacheLine) -> Self {
        let tree = explorer.tree();
        let ticked = |node: &&NodeId| explorer.ticked().contains(node);
        let changed = |node: NodeId| {
            let ago = wording::ago(explorer.modified(node), app.now);
            t_with("changed_short", &[("ago", &ago)])
        };
        let waits = |node: &&NodeId| app.waiting.holding(&tree.path(**node)).is_some();
        let parts = build_folder(explorer, line).map(|node| {
            let count = explorer.parts_of_cache(node).len();
            (node, explorer.is_open(node), count)
        });
        let plain = Self {
            name: String::new(),
            details: Vec::new(),
            size: 0,
            sign: Sign::Busy,
            nodes: Vec::new(),
            depth: 0,
            parts,
            command: None,
        };
        let sign = |node: &NodeId| {
            if waits(&node) {
                Sign::Waits
            } else {
                let is_ticked = explorer.is_ticked(*node);
                let tick = if is_ticked { Tick::Yes } else { Tick::No };
                Sign::Box(tick, Message::Tick(*node))
            }
        };
        match line {
            CacheLine::Group { rule, size, nodes } => {
                let free: Vec<_> = nodes.iter().filter(|node| !waits(node)).copied().collect();
                let mut details = vec![t(rule.consequence_key()).to_string()];
                details.push(t(rule.proof_key()).to_string());
                if let [only] = nodes[..] {
                    let path = short_path(app, &tree.path(only));
                    details.push(format!("{path}, {}", changed(only)));
                }
                Self {
                    name: t(rule.name_key()).to_string(),
                    details,
                    size: *size,
                    nodes: free.clone(),
                    sign: if free.is_empty() {
                        Sign::Waits
                    } else {
                        let tick = match free.iter().filter(ticked).count() {
                            0 => Tick::No,
                            all if all == free.len() => Tick::Yes,
                            _ => Tick::Some,
                        };
                        Sign::Box(tick, Message::TickAll(free))
                    },
                    ..plain
                }
            }
            CacheLine::Folder(node) => {
                let path = tree.path(*node);
                let (mut name, above) = split(&path);
                if explorer.game_of(*node).is_some() {
                    name = game(explorer, *node);
                }
                let above = short_path(app, above);
                Self {
                    name,
                    details: vec![format!("{above}, {}", changed(*node))],
                    size: tree.node(*node).size,
                    nodes: explorer.with_ticked(*node),
                    sign: sign(node),
                    depth: 1,
                    ..plain
                }
            }
            CacheLine::Part(node, rule) => {
                let whole = tree.parent(*node).map(|above| tree.name(above));
                let name = Path::new(whole.unwrap_or_default()).join(tree.name(*node));
                Self {
                    // `debug`, and `debug/incremental` below it.
                    name: if *rule == Rule::CargoIncremental {
                        t_with("part_incremental", &[("name", &wording::visible(name))])
                    } else {
                        t_with(
                            "part_profile",
                            &[("name", &wording::visible(tree.name(*node)))],
                        )
                    },
                    details: vec![changed(*node)],
                    size: tree.node(*node).size,
                    nodes: explorer.with_ticked(*node),
                    sign: sign(node),
                    depth: if *rule == Rule::CargoIncremental {
                        3
                    } else {
                        2
                    },
                    ..plain
                }
            }
            CacheLine::Advice(rank) => {
                let advice = explorer.advice(*rank);
                let (name, details) = advised(advice);
                Self {
                    name,
                    details,
                    size: tree.node(advice.node).size,
                    sign: Sign::Command,
                    command: advice.command.clone(),
                    ..plain
                }
            }
            CacheLine::ToOthers => plain,
            CacheLine::Busy(node) => {
                let path = tree.path(*node);
                let (name, above) = split(&path);
                Self {
                    name,
                    details: vec![t("cache_busy").to_string(), short_path(app, above)],
                    size: tree.node(*node).size,
                    ..plain
                }
            }
        }
    }

    fn indent(&self, look: &Look) -> f32 {
        look.px(18.0) * f32::from(self.depth)
    }

    /// The room of the texts: the tick and the margins are taken off.
    fn room(&self, look: &Look, width: f32) -> f32 {
        width - look.px(32.0 + 26.0) - self.indent(look)
    }

    fn height(&self, look: &Look, width: f32) -> f32 {
        let size = look.px(11.0).round();
        let room = self.room(look, width);
        let lines = self.details.iter().map(|text| {
            let taken = measure(text, look.typo.regular, size, room).height;
            (taken / (size * 1.3))
                .round()
                .clamp(1.0, f32::from(look.detail_lines))
        });
        let more = if self.command.is_some() {
            let size = look.px(12.0).round();
            let room = room - look.px(20.0 + 12.0 + 60.0);
            let command = self.command.as_deref().unwrap_or_default();
            let taken = measure(command, look.typo.regular, size, room).height;
            taken / look.typo.scale + 20.0
        } else {
            0.0
        };
        look.px(31.0 + 15.0 * lines.sum::<f32>() + more).round()
    }

    fn view<'a>(
        &self,
        look: &Look,
        width: f32,
        height: f32,
        index: usize,
        is_chosen: bool,
    ) -> Element<'a, Message> {
        let room = self.room(look, width);
        let size = if self.depth > 0 { 13.0 } else { 14.0 };
        let ways = self.parts.map(|(node, is_open, count)| {
            let label = wording::count("parts", count as u64);
            let taken = measure(&label, look.typo.regular, look.px(12.0).round(), f32::MAX).width;
            let message = Message::OpenParts(node, !is_open);
            let way = unfold(look, &label, is_open, message);
            (way, taken + look.px(12.0 + 16.0))
        });
        let taken = ways.as_ref().map_or(0.0, |(_, taken)| *taken);
        let name_room = room - look.px(84.0) - taken;
        let amount = words(look, wording::size(self.size), size, look.heading);
        let amount = if self.depth > 0 {
            amount
        } else {
            amount.font(look.typo.bold)
        };
        let first = row![
            one_line(look, &self.name, size, look.heading, name_room, true).width(Length::Fill),
        ]
        .push(ways.map(|(way, _)| way))
        .push(amount)
        .spacing(look.px(10.0))
        .align_y(Vertical::Center);
        let details = self
            .details
            .iter()
            .map(|text| detail(look, text, room).into());
        let (sign, message) = match &self.sign {
            Sign::Box(state, message) => {
                let sign = tick(look, *state, message.clone()).into();
                (sign, message.clone())
            }
            Sign::Waits => (waits(look), Message::SideLine(index)),
            Sign::Busy => (lock(look), Message::SideLine(index)),
            Sign::Command => (terminal(look), Message::SideLine(index)),
        };
        let command = self.command.as_ref().map(|text| {
            let copy = Message::CopyCommand(text.clone());
            let command = command(look, text, t("copy_command"), copy);
            container(command).padding(Padding::ZERO.top(look.px(4.0)))
        });
        let line = row![
            space().width(self.indent(look)),
            sign,
            column![first, Column::with_children(details)]
                .push(command)
                .spacing(look.px(1.0))
                .width(Length::Fill),
            space().width(look.px(14.0)),
        ]
        .align_y(Vertical::Center);
        let line = container(line)
            .height(Length::Fill)
            .align_y(Vertical::Center);
        let line = list_line(look, line, height, is_chosen, message);
        match &self.sign {
            Sign::Box(..) => line
                .on_drag(Message::Carry(self.nodes.clone()), Message::Drop(false))
                .into(),
            Sign::Waits | Sign::Busy | Sign::Command => line.into(),
        }
    }
}

/// In the place of the box: a prompt.
fn terminal<'a>(look: &Look) -> Element<'a, Message> {
    words(look, "\u{f120}", 11.0, look.muted)
        .font(colony_ui::fonts::glyph_font())
        .width(look.px(32.0))
        .align_x(iced::alignment::Horizontal::Center)
        .into()
}

/// The name of a game, or its number when Steam does not know it any more.
pub fn game(explorer: &Explorer, node: NodeId) -> String {
    let number = wording::visible(explorer.tree().name(node));
    let name = explorer.name_of(node);
    if name == number {
        t_with("unknown_game", &[("number", &number)])
    } else {
        name
    }
}

/// What another program cleans, and what that does.
fn advised(advice: &Advice) -> (String, Vec<String>) {
    let both = |name: &str, detail: &str| (t(name).to_string(), vec![t(detail).to_string()]);
    match &advice.what {
        What::Uv => both("cache_uv", "advice_unused"),
        What::Pnpm { holds_programs } => {
            let kept = holds_programs.then_some("advice_programs");
            let cleaned = advice.command.as_ref().map(|_| "advice_unused");
            let details = kept.into_iter().chain(cleaned);
            (
                t("cache_pnpm").to_string(),
                details.map(|key| t(key).to_string()).collect(),
            )
        }
        What::Toolchain { name, is_default } => {
            let detail = if *is_default {
                "advice_toolchain_default"
            } else {
                "advice_toolchain"
            };
            let title = t_with("advice_toolchain_name", &[("name", name)]);
            (title, vec![t(detail).to_string()])
        }
        What::Pacman => both("advice_pacman_name", "advice_pacman"),
        What::Journal => both("advice_journal_name", "advice_journal"),
        What::CrashReports => both("advice_crashes_name", "advice_crashes"),
    }
}

/// The name of a cache, whole, and the folder it is in. `target` says nothing
/// without its project.
fn split(path: &Path) -> (String, &Path) {
    const SAY_NOTHING: [&str; 2] = ["target", "node_modules"];
    let name = path.file_name().unwrap_or(path.as_os_str());
    let above = path.parent().unwrap_or(path);
    match (above.file_name(), above.parent()) {
        (Some(project), Some(further)) if SAY_NOTHING.iter().any(|one| name == *one) => {
            let both = Path::new(project).join(name);
            (wording::visible(both), further)
        }
        _ => (wording::visible(name), above),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_folder_goes_by_the_name_of_its_project() {
        let split = |path| {
            let (name, above) = split(Path::new(path));
            (name.replace('\\', "/"), above.to_path_buf())
        };
        assert_eq!(
            split("/ada/Code/Shift/target"),
            ("Shift/target".into(), "/ada/Code".into())
        );
        assert_eq!(
            split("/ada/.cache/Gigas-target"),
            ("Gigas-target".into(), "/ada/.cache".into())
        );
        assert_eq!(split("/target"), ("target".into(), "/".into()));
    }
}
