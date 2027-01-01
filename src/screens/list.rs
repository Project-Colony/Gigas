//! The folder as a sorted list, and the large files (list.png, large.png): the same
//! content as the dial, on a surface of its own, for the keyboard and for small
//! windows. Under it, the disk as a ruler, and the lines about the analysis.

use crate::app::explorer::{Explorer, Filter, Stage};
use crate::app::{App, Message, Side, TABLE};
use crate::engine::history::Change;
use crate::engine::tree::{Kind, NodeId};
use crate::i18n::{t, t_with};
use crate::screens::about::no_file_matches;
use crate::screens::page::{self, Type};
use crate::screens::{circle, corners, find, past, short_path};
use crate::ui::controls::{self, Plate, Tick, bold, one_line, words};
use crate::ui::fit::measure;
use crate::ui::hovered::Hovered;
use crate::ui::look::mix;
use crate::ui::plan::Form;
use crate::ui::rows::{Heights, Rows, SCROLLBAR};
use crate::ui::{Look, Press, icons, unroll};
use crate::wording;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{Frame, Path, Stroke};
use iced::widget::{Row, column, container, rich_text, row, space, span};
use iced::{Color, Element, Length, Point, Rectangle, Size};

/// The ranks of the first ring of the dial, from the largest part (kit.py RANK): the
/// bars of the list take the same colours.
const RANKS: [f32; 7] = [1.0, 0.90, 0.56, 0.37, 0.21, 0.09, 0.0];

/// A length of list.png in pixels of the window: the mock-up was drawn at text
/// scale 1.25, the words of its lines are 20 pixels high.
fn unit(look: &Look, kind: &Type) -> f32 {
    look.px(kind.item.0 / 20.0)
}

/// Whether the lines come from many folders: the large files, and what was found.
fn from_many_folders(app: &App, stage: Stage) -> bool {
    stage == Stage::LargeFiles || app.listed_matches().is_some()
}

/// The height of a line of the list (87 pixels of list.png) or of the large files (91).
pub fn line_height(app: &App, look: &Look, stage: Stage) -> f32 {
    let kind = super::page_type(app, look);
    let height = if from_many_folders(app, stage) {
        kind.rows.1
    } else {
        kind.rows.0
    };
    look.px(height).round()
}

/// The widths of the columns of a line, from its left. The bar goes first when the
/// list gets narrow, then what changed.
#[derive(Debug, Clone, Copy)]
struct Columns {
    /// One list.png pixel.
    u: f32,
    width: f32,
    bar: f32,
    change: f32,
    size: f32,
    /// The icon before the name, which goes first in the narrowest tables, with the air
    /// before the box.
    icon: bool,
    /// The room of the box to tick.
    tick: f32,
}

impl Columns {
    fn new(look: &Look, kind: &Type, width: f32, large: bool) -> Self {
        let u = unit(look, kind);
        let fixed = 94.0 * u + 12.0 * u + if large { 198.0 } else { 142.0 } * u;
        // large.png: the date ends 210 pixels before the right of the size.
        let (bar, change, size) = if large {
            (0.0, 198.0 * u, 198.0 * u)
        } else {
            (330.0 * u, 204.0 * u, 142.0 * u)
        };
        // The name keeps 300 pixels of list.png before the bar goes.
        let least = 300.0 * u;
        let (bar, change) = if width - fixed - bar - change >= least {
            (bar, change)
        } else if width - fixed - change >= least * 0.6 {
            (0.0, change)
        } else {
            (0.0, 0.0)
        };
        // In the narrowest tables the icon and the air before the box go, then the size
        // column gets narrower, so that the name keeps its first letters (a window of
        // 400 pixels at 168 %).
        let least_name = 100.0 * u;
        let room = |icon: bool, size: f32| {
            width - Self::name_at(u, icon) - bar - change - size - 12.0 * u - 8.0
        };
        let icon = room(true, size) >= least_name;
        let short = least_name - room(icon, size);
        let size = if short > 0.0 {
            (size - short).max(96.0 * u)
        } else {
            size
        };
        Self {
            u,
            width,
            bar,
            change,
            size,
            icon,
            tick: if icon { 52.0 * u } else { 34.0 * u },
        }
    }

    fn name_at(u: f32, icon: bool) -> f32 {
        if icon { 94.0 * u } else { 36.0 * u }
    }

    /// Where the name starts.
    fn name(&self) -> f32 {
        Self::name_at(self.u, self.icon)
    }

    /// The room of the name.
    fn name_room(&self) -> f32 {
        (self.width - self.name() - self.bar - self.change - self.size - 12.0 * self.u - 8.0)
            .max(40.0)
    }

    /// Where the commands of a line under the pointer start (list.png: 424), before
    /// the bar at the latest.
    fn commands(&self) -> f32 {
        (424.0 * self.u).min(self.name() + self.name_room())
    }
}

/// Where the commands of a line under the pointer start, from the left of the lines.
#[cfg(test)]
pub fn commands_from_the_left(app: &App, explorer: &Explorer, look: &Look, node: NodeId) -> f32 {
    let kind = super::page_type(app, look);
    let width = super::table_width(app, look);
    let large = from_many_folders(app, explorer.stage);
    // Whether the list scrolls is not known here: the room of a scrollbar is kept.
    let columns = Columns::new(look, &kind, width - SCROLLBAR, large);
    columns
        .commands_place(look, &kind, &command_list(app, explorer, node))
        .0
}

/// The table in `width`, and `height` when it is known: a list that fits in it keeps
/// no room for a scrollbar.
pub fn view<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    width: f32,
    height: Option<f32>,
) -> Element<'a, Message> {
    if let Some(past) = past::of(explorer) {
        return past::list(app, explorer, past, look, width);
    }
    let kind = super::page_type(app, look);
    let is_filtered = explorer.stage == Stage::LargeFiles;
    let finder = app.finder.as_ref().filter(|_| !is_filtered);
    let large = from_many_folders(app, explorer.stage);
    let nodes = app.listed(explorer);
    let folder = explorer.tree().node(explorer.folder());
    let has_small = !large && folder.small_files > 0;
    let line = line_height(app, look, explorer.stage);
    let u = unit(look, &kind);
    let count = nodes.len() + usize::from(has_small);
    let above = if is_filtered {
        2.0 * look.px(kind.small.1) + 44.0 * u
    } else if finder.is_some() {
        look.px(30.0)
    } else {
        0.0
    };
    let below = if explorer.ticked().is_empty() {
        0.0
    } else {
        look.px(kind.small.1) + 4.0 * u
    };
    let fits =
        height.is_some_and(|height| count as f32 * line + above + 54.0 * u + below <= height);
    let scrollbar = if fits { 0.0 } else { SCROLLBAR };
    let columns = Columns::new(look, &kind, width - scrollbar, large);
    let height = line;

    let mut top = column![];
    if is_filtered {
        top = top.push(space().height(16.0 * u));
        top = top.push(filters(explorer, nodes, look, &kind, u));
        top = top.push(space().height(14.0 * u));
    } else if let Some(finder) = finder {
        top = top.push(find::above_the_list(finder, look));
        top = top.push(space().height(8.0 * u));
    }
    let change = if large {
        t("list_last_change").to_string()
    } else {
        change_heading(app, explorer)
    };
    // One column keeps its height for the lines.
    let narrow = kind.form == Form::Narrow;
    if !narrow {
        top = top.push(head(look, &kind, &columns, large, &change, scrollbar));
    }

    let lines: Element<'a, Message> = if nodes.is_empty() && !has_small {
        let nothing = if finder.is_some() && large {
            t("find_limit").to_string()
        } else if large {
            no_file_matches(explorer.filter())
        } else {
            t("folder_is_empty").to_string()
        };
        container(words(look, nothing, kind.body, look.tones.soft))
            .padding(12.0 * u)
            .height(Length::Fill)
            .into()
    } else {
        let rows = Rows {
            id: TABLE,
            heights: Heights::Same(count, height),
            offset: app.table_offset,
            view: app.window.height,
            has_head: !fits,
        };
        let look = *look;
        let chosen = explorer.chosen();
        rows.view(
            &look,
            move |index| {
                // No line between two lines when one of them is chosen.
                let is_chosen = |at: usize| nodes.get(at).is_some_and(|node| chosen == Some(*node));
                let rule = index > 0 && !is_chosen(index) && !is_chosen(index - 1);
                let place = Place {
                    index,
                    rule,
                    height,
                };
                match nodes.get(index) {
                    Some(node) if large => {
                        large_file(app, explorer, &look, &kind, columns, *node, place)
                    }
                    Some(node) => entry(app, explorer, &look, &kind, columns, *node, place),
                    None => small_files(explorer, &look, &kind, columns, place),
                }
            },
            Message::TableScrolled,
        )
    };
    let is_asked = matches!(app.side, Side::Basket(_));
    let foot = (!is_asked)
        .then(|| chosen_foot(explorer, look, &kind))
        .flatten();
    column![top, container(lines).height(Length::Fill)]
        .push(foot)
        .spacing(4.0 * u)
        .into()
}

/// Where a line is in the list.
#[derive(Debug, Clone, Copy)]
struct Place {
    index: usize,
    /// A line at its top, between it and the one above.
    rule: bool,
    height: f32,
}

/// "En trois semaines", "Depuis le 31 octobre": the time the changes are counted over.
fn change_heading(app: &App, explorer: &Explorer) -> String {
    let Some(since) = explorer.baseline() else {
        return String::new();
    };
    let span = if explorer.is_chosen_day() {
        wording::since_day(since.date, app.now)
    } else {
        wording::within(since.date, explorer.report().date)
    };
    let mut letters = span.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The titles of the columns, with the order of the lines at the right.
fn head<'a>(
    look: &Look,
    kind: &Type,
    columns: &Columns,
    large: bool,
    change: &str,
    scrollbar: f32,
) -> Element<'a, Message> {
    let u = columns.u;
    let size = kind.note;
    let soft = look.tones.soft;
    let name = if large {
        t("list_name_and_folder")
    } else {
        t("list_name")
    };
    let mut line = row![
        space().width(columns.name()),
        one_line(look, name, size, soft, columns.name_room(), false).width(Length::Fill),
    ];
    if columns.bar > 0.0 {
        line = line.push(
            one_line(look, t("list_share"), size, soft, columns.bar, false).width(columns.bar),
        );
    }
    if columns.change > 0.0 {
        // "En trois semaines" on two lines rather than cut in a word, when the
        // letters are wide (the dyslexia font).
        let wide = measure(change, look.typo.regular, look.px(size).round(), f32::MAX).width;
        let heading = if wide <= columns.change {
            one_line(look, change, size, soft, columns.change, false)
        } else {
            words(look, change, size, soft)
        };
        line = line.push(heading.width(columns.change).align_x(Horizontal::Right));
    }
    let sort = row![
        icons::view("down", (19.0 * u).round(), look.px(1.9), look.tones.accent),
        space().width(8.0 * u),
        bold(look, t("list_size"), size, look.tones.ink),
    ]
    .align_y(Vertical::Center);
    line = line.push(
        container(sort)
            .width(columns.size)
            .align_x(Horizontal::Right),
    );
    let line = line
        .push(space().width(12.0 * u + scrollbar))
        .align_y(Vertical::Center)
        .height(46.0 * u);
    column![line, page::rule(look), space().height(2.0 * u)].into()
}

/// The chips of the large files: size and age, with the count and the total at the
/// right (large.png).
fn filters<'a>(
    explorer: &Explorer,
    nodes: &[NodeId],
    look: &Look,
    kind: &Type,
    u: f32,
) -> Element<'a, Message> {
    let filter = explorer.filter();
    let sizes = Filter::SIZES.map(|minimum| {
        let text = t_with("at_least", &[("size", &wording::size(minimum))]);
        let message = Message::Filter(Filter { minimum, ..filter });
        page::chip(look, kind, &text, filter.minimum == minimum, message)
    });
    let ages = Filter::DAYS
        .iter()
        .zip(["age_any", "age_six_months", "age_one_year", "age_two_years"])
        .map(|(days, key)| {
            let message = Message::Filter(Filter {
                days: *days,
                ..filter
            });
            page::chip(look, kind, t(key), filter.days == *days, message)
        });
    let label_width = 100.0 * u;
    let label = |text: &str| {
        container(words(look, text.to_string(), kind.head, look.tones.soft))
            .width(label_width)
            .padding(iced::Padding::ZERO.left(14.0 * u))
    };
    let chips = |all: Vec<Element<'a, Message>>| Row::with_children(all).spacing(10.0 * u).wrap();
    let tree = explorer.tree();
    let total: u64 = nodes.iter().map(|node| tree.node(*node).size).sum();
    let count = t_with(
        "count_and_size",
        &[
            ("count", &wording::count("files", nodes.len() as u64)),
            ("size", &wording::size(total)),
        ],
    );
    if kind.form == Form::Narrow {
        // One column has no height for two rows of chips: one row, which scrolls.
        let gap = 10.0 * u;
        let line = Row::new()
            .push(label(t("list_size")))
            .extend(sizes)
            .push(space().width(12.0 * u))
            .push(label(t("filter_age")))
            .extend(ages)
            .push(space().width(12.0 * u))
            .push(bold(look, count, kind.row, look.tones.ink))
            .spacing(gap)
            .align_y(Vertical::Center);
        let bar = crate::ui::controls::scrollbar().spacing(4.0);
        return controls::scroll(
            look,
            container(line).padding(iced::Padding::ZERO.bottom(8.0)),
        )
        .direction(iced::widget::scrollable::Direction::Horizontal(bar))
        .into();
    }
    let sizes = row![
        label(t("list_size")),
        container(chips(sizes.into())).width(Length::Fill),
        bold(look, count, kind.row, look.tones.ink),
        space().width(12.0 * u),
    ]
    .align_y(Vertical::Center);
    let ages = row![
        label(t("filter_age")),
        container(chips(ages.collect())).width(Length::Fill),
    ]
    .align_y(Vertical::Center);
    column![sizes, ages].spacing(14.0 * u).into()
}

/// The box to tick where the line can go, or what stands there instead: nothing for
/// what stays (a lock under the pointer), a clock for what waits already.
fn tick_of<'a>(
    app: &App,
    explorer: &Explorer,
    look: &Look,
    columns: &Columns,
    node: NodeId,
    hovered: bool,
) -> Element<'a, Message> {
    let u = columns.u;
    let slot = columns.tick;
    let sign = |name: &'static str, color: Color| -> Element<'a, Message> {
        container(icons::view(name, (24.0 * u).round(), look.px(1.6), color))
            .padding(iced::Padding::ZERO.left(slot - 32.0 * u))
            .width(slot)
            .into()
    };
    let is_apart = explorer.left_out().contains_key(&node) || explorer.gone().contains_key(&node);
    if is_apart || explorer.is_partial() {
        return space().width(slot).into();
    }
    if explorer.locked(node).is_some() {
        return if hovered {
            sign("lock", look.tones.soft)
        } else {
            space().width(slot).into()
        };
    }
    let mut carried = app.carried.iter().flat_map(|carried| &carried.nodes);
    let is_carried = carried.any(|one| *one == node);
    if is_carried || app.waiting.holding(&explorer.tree().path(node)).is_some() {
        return sign("later", look.text_in(look.accent));
    }
    let is_ticked = explorer.ticked().contains(&node);
    let state = if is_ticked { Tick::Yes } else { Tick::No };
    row![
        space().width((slot - 38.0 * u).max(0.0)),
        controls::tick_lit(
            look,
            state,
            28.0 * u / look.typo.scale,
            Message::Tick(node),
            hovered
        ),
    ]
    .width(slot)
    .into()
}

/// Whether the line can be set aside.
fn can_go(app: &App, explorer: &Explorer, node: NodeId) -> bool {
    let is_apart = explorer.left_out().contains_key(&node) || explorer.gone().contains_key(&node);
    let path = explorer.tree().path(node);
    !is_apart
        && !explorer.is_partial()
        && explorer.locked(node).is_none()
        && app.waiting.holding(&path).is_none()
}

/// Lets the pointer carry a line, and opens its menu.
fn with_hand<'a>(
    app: &App,
    explorer: &Explorer,
    line: Press<'a, Message>,
    node: NodeId,
) -> Element<'a, Message> {
    if matches!(app.side, Side::Basket(_)) || explorer.is_partial() {
        return line.into();
    }
    // The list gives places from its top, wherever it is scrolled.
    let offset = app.table_offset;
    line.on_drag(
        Message::Carry(explorer.with_ticked(node)),
        Message::Drop(false),
    )
    .on_menu(move |at| Message::OpenMenu(node, Point::new(at.x, at.y - offset)))
    .into()
}

/// How a line is marked.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mark {
    None,
    /// The chosen part of a folder, in the colour of growth (list.png).
    Chosen,
    /// The chosen file, in the colour between the accent and growth (large.png).
    ChosenFile,
}

/// A line of the table: raised under the pointer with a fine edge, a warm plate and
/// a mark at the left when it is chosen, a line above it between two lines.
fn plate<'a>(
    look: &Look,
    content: impl Into<Element<'a, Message>>,
    place: Place,
    mark: Mark,
    message: Message,
) -> Press<'a, Message> {
    let look = *look;
    Press::new(content, move |frame: &mut Frame, status| {
        let t = &look.tones;
        let (w, h) = (frame.width(), frame.height());
        let inset = look.px(2.4);
        let radius = look.px(9.6);
        let shape = Path::rounded_rectangle(
            Point::new(0.0, inset),
            Size::new(w, h - 2.0 * inset),
            radius.into(),
        );
        if place.rule && mark == Mark::None && status.hover == 0.0 {
            frame.fill_rectangle(Point::ORIGIN, Size::new(w, 1.5), t.line);
        }
        let warm = match mark {
            Mark::Chosen => Some((
                mix(t.surface, t.growth, if t.dark { 0.20 } else { 0.09 }),
                t.growth,
            )),
            Mark::ChosenFile => {
                Some((mix(t.surface, mix(t.accent, t.growth, 0.4), 0.15), t.accent))
            }
            Mark::None => None,
        };
        if let Some((fill, _)) = warm {
            frame.fill(&shape, fill);
        }
        if status.hover > 0.0 && mark == Mark::None {
            let fill = mix(t.surface, t.raised, 0.55);
            frame.fill(
                &shape,
                Color {
                    a: status.hover,
                    ..fill
                },
            );
            let edge = mix(t.line, t.ink, 0.12);
            frame.stroke(
                &shape,
                Stroke::default()
                    .with_color(Color {
                        a: status.hover,
                        ..edge
                    })
                    .with_width(1.5),
            );
        }
        if status.pressed {
            frame.fill(
                &shape,
                Color {
                    a: 0.12,
                    ..t.accent
                },
            );
        }
        if let Some((_, color)) = warm {
            let mark = Path::rounded_rectangle(
                Point::new(0.0, look.px(13.6)),
                Size::new(look.px(4.0), h - look.px(27.2)),
                look.px(2.0).into(),
            );
            frame.fill(&mark, color);
        }
        if status.focused {
            controls::draw_ring(frame, &look, t.surface, radius);
        }
    })
    .on_press(message)
    .tab_stop(false)
    .align(Horizontal::Left, Vertical::Center)
    .width(Length::Fill)
    .height(place.height)
}

/// An icon of the design in the column of icons.
fn icon_of<'a>(
    look: &Look,
    columns: &Columns,
    name: &'static str,
    color: Color,
) -> Element<'a, Message> {
    let u = columns.u;
    if !columns.icon {
        return space().width(0).into();
    }
    row![
        icons::view(name, (27.0 * u).round(), look.px(1.6), color),
        space().width(14.0 * u),
    ]
    .align_y(Vertical::Center)
    .into()
}

fn icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Folder | Kind::LeftOut | Kind::Gone => "folder",
        Kind::Mount | Kind::Subvolume => "drive",
        Kind::File | Kind::SharedFile | Kind::CountedElsewhere => "file",
    }
}

/// The name on its first line and a fact under it: the long form of the fact when
/// it is whole in `room`, else the short one, cut if it has to be.
fn two_lines<'a>(
    look: &Look,
    kind: &Type,
    name: Element<'a, Message>,
    under: &Fact,
    room: f32,
) -> Element<'a, Message> {
    let size = look.px(kind.item.1).round();
    let is_whole = measure(&under.long, look.typo.regular, size, f32::MAX).width <= room;
    let said = if is_whole { &under.long } else { &under.short };
    column![
        name,
        one_line(look, said, kind.item.1, look.tones.soft, room, false),
    ]
    .spacing(look.px(1.6))
    .width(Length::Fill)
    .into()
}

/// The line under a name, long and short: "surtout colony-builds, 116 Gio", then
/// "surtout colony-builds" where the size has no room.
struct Fact {
    long: String,
    short: String,
}

impl From<String> for Fact {
    fn from(said: String) -> Self {
        Self {
            long: said.clone(),
            short: said,
        }
    }
}

/// What the line under the name says of a part: where most of a folder is, or how
/// many files it holds; when a file last changed.
fn fact(app: &App, explorer: &Explorer, node: NodeId) -> Fact {
    let tree = explorer.tree();
    let one = tree.node(node);
    match one.kind {
        Kind::Gone => return t("gone_short").to_string().into(),
        Kind::LeftOut => return t("menu_left_out").to_string().into(),
        Kind::Mount | Kind::Subvolume => return t("other_disk_short").to_string().into(),
        _ => {}
    }
    if !one.is_folder() {
        let ago = wording::ago(explorer.modified(node), app.now);
        return t_with("modified_ago", &[("ago", &ago)]).into();
    }
    // A folder that holds half of it is named; otherwise the count of files.
    let largest = tree.children(node).first().copied();
    match largest {
        Some(inside) if tree.node(inside).is_folder() && tree.node(inside).size * 2 >= one.size => {
            let name = explorer.name_of(inside);
            Fact {
                long: t_with(
                    "mostly",
                    &[
                        ("name", &name),
                        ("size", &wording::size(tree.node(inside).size)),
                    ],
                ),
                short: t_with("mostly_short", &[("name", &name)]),
            }
        }
        _ => wording::count("files", u64::from(one.files)).into(),
    }
}

/// What changed, and its colour.
fn change_of(look: &Look, explorer: &Explorer, id: NodeId) -> (String, Color) {
    let tree = explorer.tree();
    let is_gone = tree.node(id).kind == Kind::Gone;
    let grown = explorer.has_grown(id);
    let soft = look.tones.soft;
    let lit = if grown { look.tones.grown_text } else { soft };
    match explorer.change(id) {
        _ if is_gone => (t("gone_short").to_string(), soft),
        _ if explorer.has_changed(id) => (t("has_changed_short").to_string(), soft),
        Some(Change::Grown(gain)) => (format!("+{}", wording::size(gain)), lit),
        Some(Change::Shrunk(loss)) => (format!("-{}", wording::size(loss)), soft),
        Some(Change::Appeared(_)) => (t("new").to_string(), lit),
        Some(Change::Same | Change::NotCompared) | None => (String::new(), soft),
    }
}

/// A command of a line under the pointer: its icon, words and message.
type Command = (Option<&'static str>, String, Message);

/// What a line under the pointer offers: enter a folder, the file manager, and set it
/// aside where it can go (list.png, the line of Jeux). The menu comes after them.
fn command_list(app: &App, explorer: &Explorer, id: NodeId) -> Vec<Command> {
    let tree = explorer.tree();
    let mut all = Vec::new();
    if tree.node(id).is_folder() {
        all.push((Some("enter"), t("enter").to_string(), Message::Enter(id)));
    }
    all.push((
        Some("explorer"),
        t("open_folder").to_string(),
        Message::OpenFolder(tree.path(id)),
    ));
    if can_go(app, explorer, id) {
        all.push((
            Some("later"),
            t("set_aside").to_string(),
            Message::SetAside(vec![id]),
        ));
    }
    all
}

/// The width of the button of a command.
fn command_width(look: &Look, kind: &Type, label: &str) -> f32 {
    let size = kind.small.0;
    measure(label, look.typo.medium, look.px(size).round(), f32::MAX).width
        + (look.px(size) * 1.3).round()
        + (look.px(size) * 0.55).round()
        + 2.0 * look.px(size) * 1.05
}

impl Columns {
    /// Where the commands of a line start and the room they have: at 424 pixels of
    /// list.png, earlier when they would not fit before the size, never over the
    /// first 220 pixels of the name (list.png's "surtout Skyrim, 37 Gio").
    fn commands_place(&self, look: &Look, kind: &Type, list: &[Command]) -> (f32, f32) {
        let u = self.u;
        let wanted: f32 = list
            .iter()
            .map(|(_, label, _)| command_width(look, kind, label) + 10.0 * u)
            .sum::<f32>()
            + 52.0 * u;
        let end = self.width - self.size - 12.0 * u;
        let at = self
            .commands()
            .min(end - wanted)
            .max(self.name() + 220.0 * u);
        (at, (end - at).max(0.0))
    }
}

/// The commands of a line under the pointer, in `room` from `at`: what does not fit
/// goes, from the last one; the menu stays.
#[expect(clippy::too_many_arguments, reason = "a line and the room it leaves")]
fn commands<'a>(
    app: &App,
    look: &Look,
    kind: &Type,
    u: f32,
    list: Vec<Command>,
    id: NodeId,
    place: Place,
    (at, room): (f32, f32),
) -> Element<'a, Message> {
    let (size, height) = (kind.small.0, look.px(kind.small.1));
    let gap = 10.0 * u;
    let more = 52.0 * u;
    let mut used = more;
    let mut shown = Vec::new();
    for (icon, label, message) in list {
        let width = command_width(look, kind, &label) + gap;
        if used + width > room {
            break;
        }
        used += width;
        shown.push((icon, label, message));
    }
    let mut line = row![].spacing(gap).align_y(Vertical::Center);
    for (icon, label, message) in shown {
        line = line.push(
            controls::button(look, icon, label, size, Plate::Second, Some(message))
                .tab_stop(false)
                .height(height),
        );
    }
    // The menu opens under its button.
    let top = super::table_top(app, look);
    let y = top + (place.index as f32 + 0.5) * place.height - app.table_offset + height * 0.5;
    let x = super::table_left(app, look) + at + used - more;
    let look_copy = *look;
    let menu = Press::new(space(), move |frame: &mut Frame, status| {
        let at = Point::new(frame.width() / 2.0, frame.height() / 2.0);
        icons::draw(
            frame,
            "more",
            at,
            look_copy.px(20.8),
            look_copy.px(2.7),
            look_copy.tones.accent,
        );
        if status.focused {
            controls::plate_ring(frame, &look_copy, look_copy.px(8.0));
        }
    })
    .under(controls::plate_under(
        look,
        Plate::Second,
        look.px(8.0),
        false,
    ))
    .on_press(Message::OpenMenu(id, Point::new(x, y)))
    .tab_stop(false)
    .width(more)
    .height(height);
    line.push(menu).into()
}

fn entry<'a>(
    app: &App,
    explorer: &Explorer,
    look: &Look,
    kind: &Type,
    columns: Columns,
    id: NodeId,
    place: Place,
) -> Element<'a, Message> {
    let tree = explorer.tree();
    let node = tree.node(id);
    let u = columns.u;
    let t_ = &look.tones;
    let is_chosen = explorer.chosen() == Some(id);
    let grown = explorer.has_grown(id);
    let is_gone = node.kind == Kind::Gone;
    let name = explorer.name_of(id);
    let name_of = |room: f32| -> Element<'a, Message> {
        let color = if is_gone { t_.soft } else { t_.ink };
        if is_gone {
            let letters = look.px(kind.item.0).round();
            let name = crate::ui::fit::fit(&name, look.typo.regular, letters, room, 1);
            let name = span(name).size(letters).font(look.typo.regular);
            rich_text::<(), Message, _, _>([name.color(color).strikethrough(true)]).into()
        } else {
            one_line(look, &name, kind.item.0, color, room, node.is_folder()).into()
        }
    };
    let under = fact(app, explorer, id);
    let size = if let Some(size) = explorer.gone().get(&id) {
        wording::size(*size)
    } else if node.kind.is_elsewhere() || node.kind == Kind::LeftOut {
        t("not_counted").to_string()
    } else {
        wording::size(node.size)
    };
    let icon_color = if is_chosen || grown {
        t_.growth
    } else {
        mix(t_.warm, t_.ink, 0.30)
    };
    let size_words = || {
        bold(look, size.clone(), kind.item.0 * 1.05, t_.ink)
            .width(columns.size)
            .align_x(Horizontal::Right)
    };
    let (change, change_color) = change_of(look, explorer, id);
    let whole = tree.node(explorer.folder()).size.max(1);
    let rank = RANKS.get(place.index).copied().unwrap_or(0.0) * 0.9 + 0.08;
    let gain = match explorer.change(id) {
        Some(Change::Grown(gain)) if grown => gain,
        _ => 0,
    };
    let bar = Bar {
        look: *look,
        share: node.size as f32 / whole as f32,
        grown: gain as f32 / whole as f32,
        rank,
        fed: grown,
    };
    let room = columns.name_room();
    let rest = {
        let mut line = row![
            tick_of(app, explorer, look, &columns, id, false),
            icon_of(look, &columns, icon(node.kind), icon_color),
            two_lines(look, kind, name_of(room), &under, room),
        ];
        if columns.bar > 0.0 {
            line = line.push(
                iced::widget::Canvas::new(bar)
                    .width(columns.bar)
                    .height((16.0 * u).round()),
            );
        }
        if columns.change > 0.0 {
            line = line.push(
                bold(look, change.clone(), kind.row, change_color)
                    .width(columns.change)
                    .align_x(Horizontal::Right),
            );
        }
        line.push(size_words())
            .push(space().width(12.0 * u))
            .align_y(Vertical::Center)
            .width(Length::Fill)
            .height(Length::Fill)
    };
    let over = {
        let list = command_list(app, explorer, id);
        let place_of_commands = columns.commands_place(look, kind, &list);
        let before = place_of_commands.0 - columns.name();
        let name_room = (before - 12.0 * u).max(20.0);
        row![
            tick_of(app, explorer, look, &columns, id, true),
            icon_of(look, &columns, icon(node.kind), icon_color),
            container(two_lines(look, kind, name_of(name_room), &under, name_room)).width(before),
            container(commands(
                app,
                look,
                kind,
                u,
                list,
                id,
                place,
                place_of_commands
            ))
            .width(Length::Fill),
            size_words(),
            space().width(12.0 * u),
        ]
        .align_y(Vertical::Center)
        .width(Length::Fill)
        .height(Length::Fill)
    };
    let mark = if is_chosen { Mark::Chosen } else { Mark::None };
    let line = plate(
        look,
        Hovered::new(rest, over),
        place,
        mark,
        Message::Press(id),
    );
    with_hand(app, explorer, line, id)
}

/// The part of the folder that a line takes, in the rank of its part on the dial,
/// what grew at its end.
struct Bar {
    look: Look,
    share: f32,
    grown: f32,
    rank: f32,
    fed: bool,
}

impl iced::widget::canvas::Program<Message> for Bar {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<iced::widget::canvas::Geometry> {
        let t = &self.look.tones;
        let mut frame = Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let radius = (h * 0.31).min(5.0);
        frame.fill(
            &Path::rounded_rectangle(Point::ORIGIN, Size::new(w, h), radius.into()),
            t.well,
        );
        let filled = (w * self.share.clamp(0.0, 1.0)).max(4.0);
        let body = if self.fed { t.fed } else { t.rank(self.rank) };
        frame.fill(
            &Path::rounded_rectangle(
                Point::ORIGIN,
                Size::new(filled, h),
                radius.min(filled / 2.0).into(),
            ),
            body,
        );
        let gained = (w * self.grown.clamp(0.0, 1.0)).min(filled);
        if gained > 0.0 {
            frame.fill(
                &Path::rounded_rectangle(
                    Point::new(filled - gained, 0.0),
                    Size::new(gained, h),
                    radius.into(),
                ),
                t.growth,
            );
        }
        if self.look.strong {
            let edge = Path::rounded_rectangle(
                Point::new(0.5, 0.5),
                Size::new(w - 1.0, h - 1.0),
                radius.into(),
            );
            frame.stroke(&edge, Stroke::default().with_color(t.ink).with_width(1.0));
        }
        vec![frame.into_geometry()]
    }
}

/// The last line of a folder: what is too small to have a name here.
fn small_files<'a>(
    explorer: &Explorer,
    look: &Look,
    kind: &Type,
    columns: Columns,
    place: Place,
) -> Element<'a, Message> {
    let folder = explorer.tree().node(explorer.folder());
    let count = wording::count("small_files", u64::from(folder.small_files));
    let u = columns.u;
    let t_ = &look.tones;
    let room = columns.name_room();
    let mut line = row![
        space().width(columns.tick),
        icon_of(look, &columns, "files", mix(t_.warm, t_.ink, 0.30)),
        two_lines(
            look,
            kind,
            one_line(look, &count, kind.item.0, t_.ink, room, false).into(),
            &t("at_the_root").to_string().into(),
            room,
        ),
    ];
    if columns.bar > 0.0 {
        let whole = folder.size.max(1);
        let bar = Bar {
            look: *look,
            share: folder.small_size as f32 / whole as f32,
            grown: 0.0,
            rank: 0.08,
            fed: false,
        };
        line = line.push(
            iced::widget::Canvas::new(bar)
                .width(columns.bar)
                .height((16.0 * u).round()),
        );
    }
    if columns.change > 0.0 {
        line = line.push(space().width(columns.change));
    }
    let line = line
        .push(
            bold(
                look,
                wording::size(folder.small_size),
                kind.item.0 * 1.05,
                t_.ink,
            )
            .width(columns.size)
            .align_x(Horizontal::Right),
        )
        .push(space().width(12.0 * u))
        .align_y(Vertical::Center)
        .width(Length::Fill)
        .height(Length::Fill);
    plate(look, line, place, Mark::None, Message::ShowSmall).into()
}

fn large_file<'a>(
    app: &App,
    explorer: &Explorer,
    look: &Look,
    kind: &Type,
    columns: Columns,
    id: NodeId,
    place: Place,
) -> Element<'a, Message> {
    let tree = explorer.tree();
    let node = tree.node(id);
    let u = columns.u;
    let t_ = &look.tones;
    let is_chosen = explorer.chosen() == Some(id);
    let name = explorer.name_of(id);
    let folder = tree.parent(id).map(|folder| tree.path(folder));
    let folder = folder.map_or(String::new(), |folder| short_path(app, &folder));
    let age = wording::ago(explorer.modified(id), app.now);
    let icon_color = mix(t_.warm, t_.ink, 0.30);
    let form = |hovered: bool, room: f32, commands_place: Option<(f32, f32)>| {
        let name_words = one_line(look, &name, kind.item.0, t_.ink, room, is_chosen);
        let mut line = row![
            tick_of(app, explorer, look, &columns, id, hovered),
            icon_of(look, &columns, icon(node.kind), icon_color),
            container(two_lines(
                look,
                kind,
                name_words.into(),
                &folder.clone().into(),
                room
            ))
            .width(room + 12.0 * u),
        ];
        match commands_place {
            Some(commands_place) => {
                let list = command_list(app, explorer, id);
                line = line.push(
                    container(commands(
                        app,
                        look,
                        kind,
                        u,
                        list,
                        id,
                        place,
                        commands_place,
                    ))
                    .width(Length::Fill),
                );
            }
            None => {
                line = line.push(space().width(Length::Fill));
                if columns.change > 0.0 {
                    let color = if is_chosen { t_.ink } else { t_.soft };
                    line = line.push(
                        words(look, age.clone(), kind.head, color)
                            .width(columns.change)
                            .align_x(Horizontal::Right),
                    );
                }
            }
        }
        line.push(
            bold(look, wording::size(node.size), kind.item.0 * 1.05, t_.ink)
                .width(columns.size)
                .align_x(Horizontal::Right),
        )
        .push(space().width(12.0 * u))
        .align_y(Vertical::Center)
        .width(Length::Fill)
        .height(Length::Fill)
    };
    let room = columns.name_room() + columns.bar;
    let place_of_commands = columns.commands_place(look, kind, &command_list(app, explorer, id));
    let name_room = (place_of_commands.0 - columns.name() - 12.0 * u).max(20.0);
    let rest = form(false, room, None);
    let over = form(true, name_room, Some(place_of_commands));
    let mark = if is_chosen {
        Mark::ChosenFile
    } else {
        Mark::None
    };
    let line = plate(
        look,
        Hovered::new(rest, over),
        place,
        mark,
        Message::Press(id),
    );
    with_hand(app, explorer, line, id)
}

/// What is ticked, and where it can go. Nothing while nothing is.
fn chosen_foot<'a>(explorer: &Explorer, look: &Look, kind: &Type) -> Option<Element<'a, Message>> {
    let ticked = explorer.ticked();
    if ticked.is_empty() {
        return None;
    }
    Some(foot(look, kind, ticked.len(), explorer.ticked_gain()))
}

/// The count of what is ticked, the space it frees at most, and the button.
fn foot<'a>(look: &Look, kind: &Type, count: usize, gain: u64) -> Element<'a, Message> {
    let count = wording::count("ticked", count as u64);
    let text = t_with(
        "ticked_at_most",
        &[("count", &count), ("size", &wording::size(gain))],
    );
    row![
        bold(look, text, kind.body, look.tones.ink).width(Length::Fill),
        page::small_button(
            look,
            kind,
            Some("later"),
            t("set_aside"),
            Some(Message::SetTickedAside)
        ),
    ]
    .spacing(look.px(12.0))
    .align_y(Vertical::Center)
    .into()
}

/// Under the table (list.png): the disk, what is left on it and the way to another
/// one; the disk unrolled as a ruler; when it was analysed and what could not be read.
/// `zone` is its place in the window. Without room for the ruler, it goes.
pub fn below<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    zone: Rectangle,
) -> Element<'a, Message> {
    let kind = super::page_type(app, look);
    let u = unit(look, &kind);
    let t_ = &look.tones;
    let disk = app.disk_holding(&explorer.report().request.root);
    let title = disk.map_or_else(
        || t("this_computer").to_string(),
        |disk| {
            if disk.root == std::path::Path::new("/") {
                t("system_disk").to_string()
            } else {
                wording::visible(disk.root.file_name().unwrap_or(disk.root.as_os_str()))
            }
        },
    );
    let left = disk
        .and_then(|disk| disk.space)
        .map(|space| t_with("free_left", &[("free", &wording::size(space.free))]));
    // What is left goes when the line has no room for it.
    let taken =
        |text: &str, font, size: f32| measure(text, font, look.px(size).round(), f32::MAX).width;
    let needed = taken(&title, look.typo.bold, kind.row)
        + left.as_deref().map_or(0.0, |left| {
            22.0 * u + taken(left, look.typo.regular, kind.head)
        })
        + command_width(look, &kind, t("change_disk"))
        + 24.0 * u;
    let left = left.filter(|_| needed <= zone.width);
    let open = !app.is_asking();
    let change = page::small_button(
        look,
        &kind,
        Some("drive"),
        t("change_disk"),
        open.then_some(Message::ChooseWhere(!app.choosing)),
    );
    let disk_line = row![bold(look, title, kind.row, t_.ink), space().width(22.0 * u),]
        .push(left.map(|left| words(look, left, kind.head, t_.soft)))
        .push(space().width(Length::Fill))
        .push(change)
        .align_y(Vertical::Center)
        .height(look.px(kind.small.1));

    let lines = corners::lines(app, explorer);
    // The time takes what the rest leaves, on two lines if it must.
    let mut when = column![words(look, lines.when.clone(), kind.head, t_.soft)];
    if let Some((words_of, message)) = lines.rest {
        when = when.push(page::text_link(look, words_of, kind.head, t_.soft, message));
    }
    let when = row![
        icons::view("later", (23.0 * u).round(), look.px(1.5), t_.soft),
        space().width(9.0 * u),
        when.width(Length::Fill),
    ]
    .align_y(Vertical::Center)
    .width(Length::Fill);
    let mut bottom = row![when].align_y(Vertical::Center).spacing(18.0 * u);
    if let Some((words_of, warns, message)) = lines.unread {
        let (sign, color, font) = if warns {
            ("warn", t_.growth, look.typo.bold)
        } else {
            ("uncount", t_.soft, look.typo.regular)
        };
        let told = row![
            icons::view(sign, (23.0 * u).round(), look.px(1.5), color),
            space().width(9.0 * u),
            words(
                look,
                words_of,
                kind.head,
                if warns { t_.ink } else { t_.soft }
            )
            .font(font),
        ]
        .align_y(Vertical::Center);
        bottom = bottom.push(told);
        bottom = bottom.push(
            controls::button(
                look,
                Some("right"),
                t("see"),
                kind.small.0,
                Plate::Second,
                Some(message),
            )
            .height(48.0 * u),
        );
    }
    let bottom = container(bottom)
        .height(Length::Shrink)
        .align_y(Vertical::Center);

    let ruler_height = (70.0 * u).round();
    let band = explorer
        .travel()
        .is_none()
        .then(|| {
            circle::band(
                app,
                explorer,
                explorer.tree().node(explorer.folder()).size,
                0,
            )
        })
        .flatten();
    let needed = look.px(kind.small.1) + 27.0 * u + ruler_height + 20.0 * u + 48.0 * u;
    let mut block = column![disk_line];
    if let Some(band) = band.filter(|_| zone.height >= needed) {
        let rest_words = t_with(
            "ruler_rest",
            &[(
                "size",
                &wording::size(band.used.unwrap_or(band.here).saturating_sub(band.here)),
            )],
        );
        let at = Rectangle::new(
            Point::new(zone.x, zone.y + look.px(kind.small.1) + 27.0 * u),
            Size::new(zone.width, ruler_height),
        );
        block = block
            .push(space().height(27.0 * u))
            .push(unroll::ruler(look, at, band, rest_words));
    }
    let block = block
        .push(space().height(Length::Fill))
        .push(bottom)
        .width(zone.width)
        .height(zone.height);
    iced::widget::pin(block).x(zone.x).y(zone.y).into()
}
