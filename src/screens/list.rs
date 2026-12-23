//! The folder as a sorted list, and the large files: the same content as the
//! circle, for the keyboard and for small windows.

use crate::app::explorer::{Explorer, Filter, Stage};
use crate::app::{App, Message, Side, TABLE};
use crate::engine::history::Change;
use crate::engine::tree::{Kind, NodeId};
use crate::i18n::{t, t_with};
use crate::screens::about::no_file_matches;
use crate::screens::{find, folder_name, list_line, past, short_path, side_line_height};
use crate::ui::controls::{
    self, Tick, beside_links, choice, detail, link, one_line, pill, tick, words,
};
use crate::ui::rows::{Heights, Rows, SCROLLBAR};
use crate::ui::{Look, Press};
use crate::wording;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::Frame;
use iced::widget::{Row, column, container, rich_text, row, space, span};
use iced::{Element, Length, Point, Rectangle, Size};

pub fn line_height(app: &App, look: &Look, stage: Stage) -> f32 {
    // What was found comes from many folders, as large files do.
    if stage == Stage::LargeFiles || app.listed_matches().is_some() {
        side_line_height(look)
    } else {
        look.px(38.0).round()
    }
}

pub fn view<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    width: f32,
) -> Element<'a, Message> {
    if let Some(past) = past::of(explorer) {
        return past::list(app, explorer, past, look, width);
    }
    let is_filtered = explorer.stage == Stage::LargeFiles;
    let finder = app.finder.as_ref().filter(|_| !is_filtered);
    let large = is_filtered || app.listed_matches().is_some();
    let head = if is_filtered {
        beside_links(look, filters(explorer.filter(), look))
    } else if let Some(finder) = finder {
        beside_links(look, find::above_the_list(finder, look))
    } else {
        way_up(app, explorer, look, width)
    };
    let nodes = app.listed(explorer);
    let folder = explorer.tree().node(explorer.folder());
    let has_small = !large && folder.small_files > 0;
    let height = line_height(app, look, explorer.stage);

    let lines: Element<'a, Message> = if nodes.is_empty() && !has_small {
        let nothing = if finder.is_some() && large {
            t("find_limit").to_string()
        } else if large {
            no_file_matches(explorer.filter())
        } else {
            t("folder_is_empty").to_string()
        };
        container(words(look, nothing, 15.0, look.muted))
            .padding(look.px(12.0))
            .height(Length::Fill)
            .into()
    } else {
        let rows = Rows {
            id: TABLE,
            heights: Heights::Same(nodes.len() + usize::from(has_small), height),
            offset: app.table_offset,
            view: app.window.height,
            has_head: true,
        };
        let look = *look;
        rows.view(
            &look,
            |index| match nodes.get(index) {
                Some(node) if large => large_file(app, explorer, &look, *node, width),
                Some(node) => entry(app, explorer, &look, *node, width),
                None => small_files(explorer, &look, height),
            },
            Message::TableScrolled,
        )
    };
    let is_asked = matches!(app.side, Side::Basket(_));
    let foot = (!is_asked).then(|| chosen_foot(explorer, look)).flatten();
    let aligned = |content| beside_links(look, content);
    column![head, container(aligned(lines)).height(Length::Fill)]
        .push(foot.map(aligned))
        .spacing(look.px(6.0))
        .into()
}

/// The folder above, which is the first thing to reach with Tab, then the name
/// and the size of the one that is listed.
fn way_up<'a>(app: &App, explorer: &Explorer, look: &Look, width: f32) -> Element<'a, Message> {
    let tree = explorer.tree();
    let folder = tree.node(explorer.folder());
    let name = folder_name(app, &tree.path(explorer.folder()));
    let room = (width - look.px(200.0)).max(look.px(60.0));
    row![
        link(look, t("go_up"), Some(Message::Up)),
        space().width(look.px(14.0)),
        one_line(look, &name, 13.0, look.heading, room, true).width(Length::Fill),
        words(look, wording::size(folder.size), 13.0, look.heading).font(look.typo.bold),
        // Above the sizes of the lines.
        space().width(look.px(14.0) + SCROLLBAR),
    ]
    .align_y(Vertical::Center)
    .into()
}

fn filters<'a>(filter: Filter, look: &Look) -> Element<'a, Message> {
    let sizes = Filter::SIZES.map(|minimum| {
        let text = t_with("at_least", &[("size", &wording::size(minimum))]);
        let message = Message::Filter(Filter { minimum, ..filter });
        choice(look, &text, filter.minimum == minimum, message).into()
    });
    let ages =
        Filter::DAYS
            .iter()
            .zip(["age_any", "age_six_months", "age_one_year", "age_two_years"]);
    let ages = ages.map(|(days, key)| {
        let message = Message::Filter(Filter {
            days: *days,
            ..filter
        });
        choice(look, t(key), filter.days == *days, message).into()
    });
    let line = |choices: Vec<Element<'a, Message>>| {
        Row::with_children(choices).spacing(look.px(4.0)).wrap()
    };
    column![line(sizes.into()), line(ages.collect())]
        .spacing(look.px(4.0))
        .into()
}

fn icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Folder => "\u{f07b}",
        Kind::Mount | Kind::Subvolume => "\u{f0a0}",
        Kind::LeftOut => "\u{f070}",
        Kind::Gone => "\u{f00d}",
        Kind::File => "\u{f15b}",
        Kind::SharedFile | Kind::CountedElsewhere => "\u{f0c1}",
    }
}

fn icon_text<'a>(look: &Look, kind: Kind, grown: bool) -> Element<'a, Message> {
    let color = if grown { look.grown } else { look.muted };
    words(look, icon(kind), 13.0, color)
        .font(colony_ui::fonts::glyph_font())
        .width(look.px(24.0))
        .into()
}

/// The box to tick, or what is there instead: a lock for what stays, a small
/// bin for what waits already.
fn tick_of<'a>(app: &App, explorer: &Explorer, look: &Look, node: NodeId) -> Element<'a, Message> {
    let is_apart = explorer.left_out().contains_key(&node) || explorer.gone().contains_key(&node);
    if is_apart || explorer.is_partial() {
        return space().width(look.px(32.0)).into();
    }
    if explorer.locked(node).is_some() {
        return controls::lock(look);
    }
    let mut carried = app.carried.iter().flat_map(|carried| &carried.nodes);
    let is_carried = carried.any(|one| *one == node);
    if is_carried || app.waiting.holding(&explorer.tree().path(node)).is_some() {
        return controls::waits(look);
    }
    let is_ticked = explorer.ticked().contains(&node);
    let state = if is_ticked { Tick::Yes } else { Tick::No };
    tick(look, state, Message::Tick(node)).into()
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

/// The widths of the columns after the name.
struct Columns {
    bar: f32,
    change: f32,
    size: f32,
}

impl Columns {
    /// The bar goes first when the list gets narrow, then the change.
    fn new(look: &Look, width: f32) -> Self {
        let text = width / look.typo.scale;
        Self {
            bar: if text > 560.0 { look.px(110.0) } else { 0.0 },
            change: if text > 400.0 { look.px(92.0) } else { 0.0 },
            size: look.px(80.0),
        }
    }
}

fn entry<'a>(
    app: &App,
    explorer: &Explorer,
    look: &Look,
    id: NodeId,
    width: f32,
) -> Element<'a, Message> {
    let tree = explorer.tree();
    let node = tree.node(id);
    let whole = tree.node(explorer.folder()).size.max(1);
    let change = explorer.change(id);
    let grown = explorer.has_grown(id);
    let columns = Columns::new(look, width);
    let gaps = look.px(32.0 + 24.0 + 26.0 + 14.0);
    let room = (width - gaps - columns.bar - columns.change - columns.size).max(look.px(60.0));

    let is_gone = node.kind == Kind::Gone;
    let color = if is_gone { look.muted } else { look.heading };
    let name = explorer.name_of(id);
    let name: Element<'a, Message> = if is_gone {
        let letters = look.px(14.0).round();
        let name = crate::ui::fit::fit(&name, look.typo.regular, letters, room, 1);
        let name = span(name).size(letters).font(look.typo.regular);
        let name = name.color(color).strikethrough(true);
        rich_text::<(), Message, _, _>([name])
            .width(Length::Fill)
            .into()
    } else {
        one_line(look, &name, 14.0, color, room, node.is_folder())
            .width(Length::Fill)
            .into()
    };
    let (change, color) = match change {
        _ if is_gone => (t("gone_short").to_string(), look.muted),
        _ if explorer.has_changed(id) => (t("has_changed_short").to_string(), look.muted),
        Some(Change::Grown(gain)) => (
            format!("+{}", wording::size(gain)),
            if grown {
                look.text_in(look.grown)
            } else {
                look.muted
            },
        ),
        Some(Change::Shrunk(loss)) => (format!("-{}", wording::size(loss)), look.muted),
        Some(Change::Appeared(_)) => (
            t("new").to_string(),
            if grown {
                look.text_in(look.grown)
            } else {
                look.muted
            },
        ),
        Some(Change::Same | Change::NotCompared) | None => (String::new(), look.muted),
    };
    let size = if let Some(size) = explorer.gone().get(&id) {
        wording::size(*size)
    } else if node.kind.is_elsewhere() || node.kind == Kind::LeftOut {
        t("not_counted").to_string()
    } else {
        wording::size(node.size)
    };
    let bar = bar(look, node.size as f32 / whole as f32, grown, columns.bar);
    let line = row![
        tick_of(app, explorer, look, id),
        icon_text(look, node.kind, grown),
        name,
    ]
    .push((columns.bar > 0.0).then_some(bar))
    .push((columns.change > 0.0).then(|| {
        words(look, change, 12.0, color)
            .width(columns.change)
            .align_x(Horizontal::Right)
    }))
    .push(
        words(look, size, 13.0, look.heading)
            .width(columns.size)
            .align_x(Horizontal::Right),
    )
    .push(space().width(look.px(14.0)))
    .align_y(Vertical::Center);

    let height = line_height(app, look, Stage::List);
    let is_chosen = explorer.chosen() == Some(id);
    let line = list_line(look, line, height, is_chosen, Message::Press(id));
    with_hand(app, explorer, line, id)
}

/// The part of the folder that a line takes.
fn bar<'a>(look: &Look, part: f32, grown: bool, width: f32) -> Element<'a, Message> {
    let drawing = Bar {
        look: *look,
        part,
        grown,
    };
    iced::widget::canvas::Canvas::new(drawing)
        .width(width)
        .height(look.px(6.0))
        .into()
}

struct Bar {
    look: Look,
    part: f32,
    grown: bool,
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
        let mut frame = Frame::new(renderer, bounds.size());
        let at = Rectangle::new(Point::ORIGIN, Size::new(bounds.width - 10.0, bounds.height));
        let color = self.look.part(self.grown, 0.85);
        controls::bar(&mut frame, &self.look, at, self.part, color);
        vec![frame.into_geometry()]
    }
}

/// The last line of a folder: what is too small to have a name here.
fn small_files<'a>(explorer: &Explorer, look: &Look, height: f32) -> Element<'a, Message> {
    let folder = explorer.tree().node(explorer.folder());
    let count = wording::count("small_files", u64::from(folder.small_files));
    let line = row![
        space().width(look.px(56.0)),
        words(look, count, 13.0, look.muted).width(Length::Fill),
        words(look, wording::size(folder.small_size), 13.0, look.muted),
        space().width(look.px(14.0)),
    ]
    .align_y(Vertical::Center);
    container(line).center_y(height).into()
}

fn large_file<'a>(
    app: &App,
    explorer: &Explorer,
    look: &Look,
    id: NodeId,
    width: f32,
) -> Element<'a, Message> {
    let tree = explorer.tree();
    let node = tree.node(id);
    let side = look.px(110.0);
    let room = (width - look.px(32.0 + 24.0 + 30.0) - side).max(look.px(60.0));
    let name = explorer.name_of(id);
    let folder = tree.parent(id).map(|folder| tree.path(folder));
    let folder = folder.map_or(String::new(), |folder| short_path(app, &folder));
    let line = row![
        tick_of(app, explorer, look, id),
        icon_text(look, node.kind, false),
        column![
            one_line(look, &name, 13.0, look.heading, room, true),
            detail(look, &folder, room),
        ]
        .width(Length::Fill)
        .spacing(look.px(1.0)),
        column![
            words(look, wording::size(node.size), 13.0, look.heading),
            words(
                look,
                wording::ago(explorer.modified(id), app.now),
                11.0,
                look.muted
            ),
        ]
        .align_x(Horizontal::Right)
        .spacing(look.px(1.0))
        .width(side),
        space().width(look.px(14.0)),
    ]
    .align_y(Vertical::Center);
    let height = line_height(app, look, Stage::LargeFiles);
    let is_chosen = explorer.chosen() == Some(id);
    let line = list_line(look, line, height, is_chosen, Message::Press(id));
    with_hand(app, explorer, line, id)
}

/// What is ticked, and where it can go. Nothing while nothing is.
fn chosen_foot<'a>(explorer: &Explorer, look: &Look) -> Option<Element<'a, Message>> {
    let ticked = explorer.ticked();
    if ticked.is_empty() {
        return None;
    }
    Some(foot(look, ticked.len(), explorer.ticked_gain()))
}

/// The count of what is ticked, the space it frees at most, and the button.
pub fn foot<'a>(look: &Look, count: usize, gain: u64) -> Element<'a, Message> {
    let text = if count == 0 {
        t("nothing_ticked").to_string()
    } else {
        let count = wording::count("ticked", count as u64);
        t_with(
            "ticked_at_most",
            &[("count", &count), ("size", &wording::size(gain))],
        )
    };
    let message = (count > 0).then_some(Message::SetTickedAside);
    row![
        words(look, text, 13.0, look.heading).width(Length::Fill),
        pill(look, t("set_aside"), message),
    ]
    .spacing(look.px(12.0))
    .align_y(Vertical::Center)
    .into()
}
