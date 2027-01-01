//! What can go below the chosen part: the known caches, grouped by kind, with
//! what happens once they are gone. Nothing is ticked in advance.

use super::page::{self, Command, Foot, Type};
use super::{folder_name, short_path};
use crate::app::explorer::{CacheLine, Explorer};
use crate::app::{App, Message, SIDE};
use crate::engine::advice::{Advice, What};
use crate::engine::caches::Rule;
use crate::engine::tree::NodeId;
use crate::i18n::{t, t_with};
use crate::ui::controls::{Tick, bold, command, lock, one_line, tick_sized, unfold, waits, words};
use crate::ui::fit::{fit, measure};
use crate::ui::rows::{Heights, Rows};
use crate::ui::{Look, icons};
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::{Column, column, container, row, space};
use iced::{Element, Length, Padding};
use std::path::Path;

/// The page of what can go, and its foot: what is ticked, what the disk will have, and
/// the way to the bin.
pub fn view<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    kind: &Type,
    width: f32,
    line: usize,
) -> (Element<'a, Message>, Foot) {
    let tree = explorer.tree();
    let below = explorer.caches_below();
    let is_everything = below == tree.root();
    let place = folder_name(app, &tree.path(below));
    let title = if is_everything {
        t("what_can_go").to_string()
    } else {
        t_with("what_can_go_in", &[("folder", &place)])
    };
    let total = explorer.what_can_go().in_folder(below);
    let total = wording::size(total);
    let page = column![
        scope(app, explorer, look, kind, width),
        space().height(look.px(kind.title * 0.45)),
        page::title_line(look, kind, &title, Some(&total), width),
    ];
    let lines = explorer.cache_lines();
    if lines.is_empty() {
        let nothing = if is_everything {
            t("no_cache_here").to_string()
        } else {
            t_with("no_cache", &[("folder", &place)])
        };
        let everywhere = page::small_button(
            look,
            kind,
            Some("go"),
            t("see_all_caches"),
            Some(Message::ShowAllCaches),
        );
        let page = page
            .push(space().height(look.px(10.0)))
            .push(page::said(look, kind.body, nothing, true))
            .push(space().height(look.px(14.0)))
            .push((!is_everything).then_some(everywhere))
            .push(protected(explorer, look, kind, width));
        return (page.into(), Foot::default());
    }

    let rows = Rows {
        id: SIDE,
        heights: heights(app, explorer, look, width),
        offset: app.side_offset,
        view: app.window.height,
        has_head: false,
    };
    let look = *look;
    let kind_copy = *kind;
    let list = rows.view(
        &look,
        |index| {
            let (top, bottom) = rows.heights.place(index);
            if lines[index] == CacheLine::ToOthers {
                return to_others(&look, &kind_copy, bottom - top);
            }
            let entry = Entry::new(app, explorer, &lines[index]);
            entry.view(&look, &kind_copy, width, bottom - top, index, index == line)
        },
        Message::SideScrolled,
    );
    let page = page
        .push(space().height(look.px(kind.body * 0.5)))
        .push(page::said(
            &look,
            kind.body,
            t("nothing_ticked_first"),
            true,
        ))
        .push(space().height(look.px(kind.body * 0.8)))
        .push(page::rule(&look))
        .push(list)
        .push(protected(explorer, &look, kind, width));
    (page.into(), foot_of(app, explorer, kind))
}

/// The switch between the whole analysis and the chosen part, when the chosen part has
/// caches of its own; otherwise where the page looks. Then the way back.
fn scope<'a>(
    app: &App,
    explorer: &Explorer,
    look: &Look,
    kind: &Type,
    width: f32,
) -> Element<'a, Message> {
    let tree = explorer.tree();
    let root = tree.root();
    let below = explorer.caches_below();
    let chosen = explorer
        .about()
        .filter(|about| about.node != root && !about.caches.is_empty());
    let close = page::small_button(
        look,
        kind,
        Some("cross"),
        t("close"),
        Some(Message::CloseSide),
    );
    let Some(about) = chosen.filter(|_| explorer.travel().is_none()) else {
        let place = super::in_place(app, &tree.path(below));
        return page::closing(look, kind, &place, width);
    };
    let all = t_with(
        "scope_of",
        &[
            ("folder", &folder_name(app, &tree.path(root))),
            ("size", &wording::size(explorer.can_go_in_all())),
        ],
    );
    let own: u64 = about.caches.iter().map(|(_, size)| size).sum();
    let part = t_with(
        "scope_of",
        &[
            ("folder", &explorer.name_of(about.node)),
            ("size", &wording::size(own)),
        ],
    );
    let room = (width - look.px(150.0)).max(look.px(200.0));
    let switch = page::switch(
        look,
        kind,
        [
            (all, below == root, Message::ShowAllCaches),
            (part, below == about.node, Message::ShowCaches),
        ],
        room,
    );
    row![switch, space().width(Length::Fill), close]
        .align_y(Vertical::Center)
        .width(width)
        .into()
}

/// The protected folders are never offered, and the caches that a rule keeps.
fn protected<'a>(
    explorer: &Explorer,
    look: &Look,
    kind: &Type,
    width: f32,
) -> Element<'a, Message> {
    let (kept, kept_size) = explorer.protected_caches();
    let kept = (kept > 0).then(|| {
        let count = wording::count("caches_kept", kept as u64);
        let size = wording::size(kept_size);
        let text = t_with("caches_kept_size", &[("count", &count), ("size", &size)]);
        page::said(look, kind.note, text, true)
    });
    let which = page::small_button(
        look,
        kind,
        Some("list"),
        t("which_ones"),
        Some(Message::ShowProtection),
    );
    let icon = look.px(kind.body * 1.25).round();
    let line = row![
        icons::view("lock", icon, look.px(1.5), look.tones.soft),
        space().width(look.px(kind.body * 0.9)),
        words(
            look,
            t("protected_never_offered"),
            kind.body,
            look.tones.soft
        )
        .width(Length::Fill),
        which,
    ]
    .align_y(Vertical::Center)
    .width(width);
    column![page::rule(look), space().height(look.px(14.0)), line]
        .push(kept)
        .spacing(look.px(4.0))
        .into()
}

/// What is ticked, what the disk will have once the bin is emptied, and the two ways.
fn foot_of(app: &App, explorer: &Explorer, kind: &Type) -> Foot {
    let _ = kind;
    let count = explorer.ticked().len();
    let gain = explorer.ticked_gain();
    let title = if count == 0 {
        t("nothing_ticked").to_string()
    } else {
        let count = wording::count("ticked", count as u64);
        t_with(
            "ticked_total",
            &[("count", &count), ("size", &wording::size(gain))],
        )
    };
    let space = app
        .disk_holding(&explorer.report().request.root)
        .and_then(|disk| disk.space);
    let sentence = space.filter(|_| gain > 0).map(|space| {
        t_with(
            "bin_emptied_free",
            &[
                ("after", &wording::size(space.free + gain)),
                ("free", &wording::amount(space.free).0),
            ],
        )
    });
    let ticked = count > 0;
    Foot {
        title: Some(title),
        sentence: sentence.or_else(|| Some(t("tick_to_see").to_string())),
        rows: vec![vec![
            Command::main(
                t("put_in_the_bin"),
                Some("bin"),
                ticked.then_some(Message::TickedToTheBin),
            ),
            Command {
                label: t("set_aside").to_string(),
                icon: Some("later"),
                message: ticked.then_some(Message::SetTickedAside),
                main: false,
            },
        ]],
    }
}

/// Above what other programs clean.
fn to_others<'a>(look: &Look, kind: &Type, height: f32) -> Element<'a, Message> {
    let texts = column![
        bold(look, t("to_others"), kind.item.0 * 1.1, look.tones.ink),
        words(look, t("to_others_desc"), kind.item.1, look.tones.soft),
    ]
    .spacing(look.px(2.0));
    container(texts)
        .padding(Padding::ZERO.bottom(look.px(8.0)))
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
    let kind = super::page_type(app, look);
    let lines = explorer.cache_lines().iter();
    Heights::Each(
        lines
            .map(|line| match line {
                CacheLine::ToOthers => look.px(72.0).round(),
                line => Entry::new(app, explorer, line).height(look, &kind, width),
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
                // The kind above says where they are: the line says when it changed.
                let _ = above;
                Self {
                    name,
                    details: vec![changed(*node)],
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
        look.px(38.4) * f32::from(self.depth)
    }

    /// The sizes of the words: larger for a kind, as the mock-up.
    fn sizes(&self, kind: &Type) -> (f32, f32) {
        let (name, detail, _) = kind.item;
        if self.depth == 0 {
            (name * 1.2, detail * 1.06)
        } else {
            (name, detail)
        }
    }

    /// The room of the texts: the tick and the margins are taken off.
    fn room(&self, look: &Look, width: f32) -> f32 {
        width - look.px(40.0 + 16.0) - self.indent(look)
    }

    fn height(&self, look: &Look, kind: &Type, width: f32) -> f32 {
        let (name, detail) = self.sizes(kind);
        let size = look.px(detail).round();
        let room = self.room(look, width);
        // A folder of a kind says when it changed beside its name.
        let details: &[String] = if self.depth > 0 { &[] } else { &self.details };
        let lines = details.iter().map(|text| {
            let taken = measure(text, look.typo.regular, size, room).height;
            (taken / (size * 1.3)).round().clamp(1.0, 2.0)
        });
        let more = if self.command.is_some() {
            let size = look.px(12.0).round();
            let room = room - look.px(20.0 + 12.0 + 60.0);
            let command = self.command.as_deref().unwrap_or_default();
            let taken = measure(command, look.typo.regular, size, room).height;
            taken + look.px(20.0)
        } else {
            0.0
        };
        let pad = if self.depth > 0 { 18.0 } else { 20.0 };
        (look.px(2.0 * pad + name * 1.3) + lines.sum::<f32>() * (size * 1.3 + look.px(4.0)) + more)
            .round()
    }

    fn view<'a>(
        &self,
        look: &Look,
        kind: &Type,
        width: f32,
        height: f32,
        index: usize,
        is_chosen: bool,
    ) -> Element<'a, Message> {
        let tones = look.tones;
        let room = self.room(look, width);
        let (size, detail_size) = self.sizes(kind);
        let ways = self.parts.map(|(node, is_open, count)| {
            let label = wording::count("parts", count as u64);
            let taken = measure(&label, look.typo.regular, look.px(12.0).round(), f32::MAX).width;
            let message = Message::OpenParts(node, !is_open);
            let way = unfold(look, &label, is_open, message);
            (way, taken + look.px(12.0 + 16.0))
        });
        let taken = ways.as_ref().map_or(0.0, |(_, taken)| *taken);
        let is_deep = self.depth > 0;
        let beside = if is_deep {
            self.details.first().cloned().unwrap_or_default()
        } else {
            String::new()
        };
        let beside_width = measure(
            &beside,
            look.typo.regular,
            look.px(detail_size).round(),
            f32::MAX,
        )
        .width;
        let name_room = (room - look.px(110.0) - taken - beside_width).max(look.px(60.0));
        let font = if is_deep {
            look.typo.medium
        } else {
            look.typo.bold
        };
        let amount = words(look, wording::size(self.size), size, tones.ink).font(font);
        let first = row![
            one_line(look, &self.name, size, tones.ink, name_room, !is_deep)
                .font(font)
                .width(Length::Fill),
        ]
        .push(ways.map(|(way, _)| way))
        .push(is_deep.then(|| {
            container(one_line(
                look,
                &beside,
                detail_size,
                tones.soft,
                beside_width + 2.0,
                false,
            ))
            .padding(Padding::ZERO.right(look.px(24.0)))
        }))
        .push(amount)
        .spacing(look.px(10.0))
        .align_y(Vertical::Center);
        let details = if is_deep { &[][..] } else { &self.details[..] };
        let details = details.iter().map(|text| {
            let text = fit(
                text,
                look.typo.regular,
                look.px(detail_size).round(),
                room,
                2,
            );
            words(look, text, detail_size, tones.soft).into()
        });
        let box_size = kind.item.0 * 1.5;
        let (sign, message, ticked) = match &self.sign {
            Sign::Box(state, message) => {
                let tick = tick_sized(look, *state, box_size, message.clone());
                let sign: Element<'a, Message> = if is_deep {
                    tick.into()
                } else {
                    // Level with the name, as in the mock-up.
                    container(tick).height(look.px(size * 1.3)).into()
                };
                (sign, message.clone(), *state == Tick::Yes)
            }
            Sign::Waits => (waits(look), Message::SideLine(index), false),
            Sign::Busy => (lock(look), Message::SideLine(index), false),
            Sign::Command => (terminal(look), Message::SideLine(index), false),
        };
        let command = self.command.as_ref().map(|text| {
            let copy = Message::CopyCommand(text.clone());
            let command = command(look, text, t("copy_command"), copy);
            container(command).padding(Padding::ZERO.top(look.px(4.0)))
        });
        let line = row![
            space().width(self.indent(look)),
            sign,
            space().width(look.px(12.0)),
            column![first, Column::with_children(details)]
                .push(command)
                .spacing(look.px(4.0))
                .width(Length::Fill),
            space().width(look.px(12.0)),
        ]
        .align_y(if is_deep {
            Vertical::Center
        } else {
            Vertical::Top
        });
        let line = container(line)
            .height(Length::Fill)
            .padding(Padding::ZERO.top(if is_deep { 0.0 } else { look.px(18.0) }))
            .align_y(if is_deep {
                Vertical::Center
            } else {
                Vertical::Top
            });
        let lit = ticked && is_deep;
        // A kind starts with a rule, as in the mock-up: the first one has the rule of
        // the page above it.
        let line: Element<'a, Message> = if is_deep || index == 0 {
            line.into()
        } else {
            column![page::rule(look), line].into()
        };
        let line = page::line(
            look,
            line,
            height,
            is_chosen,
            lit,
            self.indent(look),
            message,
        );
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
