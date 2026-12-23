//! What the window shows. One file per part of the design; this one puts them
//! together.

mod about;
mod basket;
pub mod bin;
pub mod caches;
mod circle;
pub mod copies;
mod find;
pub mod list;
mod menu;
pub mod not_read;
mod over_time;
mod past;
pub mod preferences;
mod rest;
mod start;
mod waiting;

use crate::NAME;
use crate::app::copies::Ask;
use crate::app::explorer::{About, Explorer, Stage, Step};
use crate::app::{App, Message, Notice, Screen, Side};
use crate::engine::bin::contents::SEES_ALL;
use crate::engine::trash;
use crate::engine::tree::NodeId;
use crate::i18n::{t, t_with};
use crate::ui::carry::Carry;
use crate::ui::controls::{
    self, LINK_GAP, LINK_SIDE, beside_links, bold, lines_of_links, link, link_height, link_in,
    links, links_width, one_line, words,
};
use crate::ui::fit::{fit, measure};
use crate::ui::look::mix;
use crate::ui::plan::{NARROW_MARGIN, link_line, views_width};
use crate::ui::{Look, Plan, Press, ring};
use crate::wording;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{Frame, Path};
use iced::widget::{Column, Space, column, container, pin, row, space, stack};
use iced::{Element, Length, Padding, Point, Rectangle, Size, border};
use std::path::Path as FilePath;

/// The height of a line of the lists on the right: two texts.
pub fn side_line_height(look: &Look) -> f32 {
    look.px(31.0 + 15.0 * f32::from(look.detail_lines)).round()
}

/// Free space around a message.
const NOTICE_MARGIN: f32 = 10.0;

/// The width of the text of a message, and the height of the whole of it.
fn notice_size(look: &Look, notice: &Notice, window: Size) -> Size {
    let regular = look.typo.regular;
    let small = look.px(12.0).round();
    let button = measure(t("dismiss"), regular, small, f32::MAX).width;
    let undo = if notice.can_undo {
        measure(t("undo"), regular, small, f32::MAX).width + look.px(18.0 + 2.0 * LINK_SIDE)
    } else {
        0.0
    };
    let around = 2.0 * NOTICE_MARGIN + look.px(3.0 * 18.0) + button + undo + 4.0;
    let most = look.px(620.0).min(window.width - around);
    let text = measure(&notice.text, regular, look.px(13.0).round(), most);
    let height = text.height + look.px(2.0 * 12.0) + 2.0 * NOTICE_MARGIN;
    Size::new(text.width.ceil() + 1.0, height)
}

/// What the page has of the window. An error stays until it is read, so it
/// takes a place of its own and hides nothing.
pub fn page_size(app: &App) -> Size {
    let error = app.notice.as_ref().filter(|notice| notice.is_error);
    let taken = error.map_or(0.0, |notice| {
        notice_size(&Look::current(app.window), notice, app.window).height
    });
    Size::new(app.window.width, (app.window.height - taken).max(0.0))
}

pub fn view(app: &App) -> Element<'_, Message> {
    let wide_side = !matches!(app.side, Side::About);
    let look = Look::current(app.window);
    let room = page_size(app);
    let plan = Plan::new(room, &look, wide_side);

    let page = if app.preferences_open {
        preferences::view(app, &look)
    } else if plan.narrow {
        one_column(app, &look, &plan)
    } else {
        as_designed(app, &look, &plan)
    };
    let page = container(page).height(room.height);
    let notice = app.notice.as_ref().map(|notice| {
        let is_beside = !notice.is_error && !plan.narrow && !app.preferences_open;
        let (side, margin, room) = if !is_beside {
            (Horizontal::Center, NOTICE_MARGIN, app.window)
        } else if wide_side {
            // The title of the list starts at the top: it goes beside it, after the
            // name of the program.
            let name = plan.actions.x + look.px(100.0);
            let room = Size::new(plan.side.x - name, app.window.height);
            (
                Horizontal::Right,
                app.window.width - plan.side.x + 16.0,
                room,
            )
        } else {
            // Above the explanation, it hides no line of the circle.
            let margin = app.window.width - plan.side.x - plan.side.width;
            (Horizontal::Right, margin, app.window)
        };
        let width = notice_size(&look, notice, room).width;
        let toast = container(toast(&look, notice, width)).width(Length::Fill);
        toast
            .padding(Padding::new(NOTICE_MARGIN).right(margin))
            .align_x(side)
    });
    // The same boxes with and without a message: the lists stay scrolled.
    stack![column![
        space().height(app.window.height - room.height),
        page
    ]]
    .push(notice)
    .push(menu::view(app, &look))
    .push(carried(app, &look, &plan))
    .into()
}

/// What the pointer carries, and the bin that takes it: in its corner, or in
/// that place of the window when something else is there.
fn carried<'a>(app: &'a App, look: &Look, plan: &Plan) -> Option<Element<'a, Message>> {
    let carried = app.carried.as_ref()?;
    let bin = if has_bin_corner(app, look, plan) {
        let place = bin_place(look, plan);
        let more = look.px(4.0);
        Rectangle {
            y: place.y - more,
            height: place.height + 2.0 * more,
            ..place
        }
    } else {
        let margin = 16.0;
        let size = Size::new(
            look.px(330.0).min(plan.window.width - 2.0 * margin),
            look.px(84.0),
        );
        let corner = Point::new(
            plan.window.width - margin - size.width,
            plan.window.height - margin - size.height,
        );
        Rectangle::new(corner, size)
    };
    // An error pushes the page down.
    let above = app.window.height - plan.window.height;
    let carry = Carry {
        look: *look,
        bin: Rectangle {
            y: bin.y + above,
            ..bin
        },
        name: carried.name.clone(),
        size: wording::size(carried.size),
        invite: t("drop_here"),
        accept: t("let_go"),
        refuses: carried.refusal.as_deref(),
        level: bin_level(app),
        on_drop: Box::new(Message::Drop),
    };
    Some(carry.into())
}

/// Where a part is drawn, for a menu that the keyboard opens.
pub fn place_of(app: &App, explorer: &Explorer, node: NodeId) -> Point {
    let look = Look::current(app.window);
    let plan = Plan::new(page_size(app), &look, !matches!(app.side, Side::About));
    let above = app.window.height - plan.window.height;
    if plan.circle_fits && explorer.stage == Stage::Circle {
        let slices = explorer.rings().slices;
        let place = slices.iter().find(|slice| slice.what == node);
        let (x, y) = place.map_or((0.0, 0.0), |slice| ring::direction(slice.middle()));
        let far = 150.0 * plan.unit;
        let margin = if plan.narrow { NARROW_MARGIN } else { 0.0 };
        return Point::new(
            plan.circle.x + margin + x * far,
            above + plan.circle.y + margin * 2.0 + y * far,
        );
    }
    let line = app.chosen_line(explorer).unwrap_or(0) as f32;
    let height = list::line_height(app, &look, explorer.stage);
    let table = table_place(app, explorer, &look, &plan);
    Point::new(
        table.x + look.px(80.0),
        above + table.y + look.px(40.0) + (line + 0.5) * height - app.table_offset,
    )
}

fn name(app: &App, look: &Look) -> Element<'static, Message> {
    controls::name(look, NAME, app.preferences_open, Message::TogglePreferences).into()
}

/// The window of the design.
fn as_designed<'a>(app: &'a App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let zoom = look.zoom.min(1.5);
    let margin = plan.actions.x;
    // The words of a link have a margin.
    let link_side = look.px(LINK_SIDE);
    let mut layers = stack![];

    match &app.screen {
        Screen::Ready(explorer) if plan.circle_fits && explorer.stage == Stage::Circle => {
            layers = layers.push(circle::of_folder(app, explorer, look, plan));
            let finder = app.finder.as_ref();
            layers = layers.push(finder.map(|finder| find::in_the_centre(finder, look, plan)));
        }
        Screen::Ready(explorer) => {
            let place = table_place(app, explorer, look, plan);
            let table = container(list::view(app, explorer, look, place.width))
                .width(place.width + link_side)
                .height(place.height);
            layers = layers.push(pin(table).x(place.x - link_side).y(place.y));
        }
        _ if plan.circle_fits => layers = layers.push(start::circle(app, look, plan)),
        _ => {}
    }

    let bin_y = bin_place(look, plan).y;
    // Before an analysis, only a bin that holds something matters, and the disks
    // need the room.
    let is_ready = matches!(app.screen, Screen::Ready(_));
    let is_empty = app.bin.items.is_empty() && app.waiting.items().is_empty();
    let has_bin = matches!(app.side, Side::About) && (is_ready || !is_empty);
    let as_words = !has_bin_corner(app, look, plan);
    let (bin, bin_y) = match (has_bin, as_words) {
        (false, _) => (None, bin_y),
        (true, false) => (Some(bin_corner(app, look)), bin_y),
        (true, true) => (
            Some(bin_link(app, look, plan.side.width)),
            plan.actions.y - look.px(10.0),
        ),
    };
    let side_height = if bin.is_some() {
        bin_y - plan.side.y - 3.0
    } else {
        plan.side.height
    };
    // The explanation ends with links.
    let has_links = matches!(app.side, Side::About);
    let shift = if has_links { link_side } else { 0.0 };
    let side = container(side(
        app,
        look,
        plan,
        Size::new(plan.side.width, side_height),
    ))
    .width(plan.side.width + shift)
    .height(side_height);
    layers = layers.push(pin(side).x(plan.side.x - shift).y(plan.side.y));
    if let Some(bin) = bin {
        // The drawing ends where the chart above it does.
        let width = if as_words {
            plan.side.width + link_side
        } else {
            bin_place(look, plan).width
        };
        let bin = container(bin).width(width).align_x(Horizontal::Right);
        layers = layers.push(pin(bin).x(plan.side.x).y(bin_y));
    }

    layers = layers.push(
        pin(name(app, look))
            .x(margin - look.px(8.0))
            .y(25.0 * zoom - look.px(4.0)),
    );
    if let Screen::Ready(explorer) = &app.screen {
        let y = state_top(look);
        let mut state = State::new(app, explorer);
        // Lower than its place in the plan by the margin of the words.
        let actions_y = plan.actions.y - look.px(10.0);
        let (state, actions, actions_y) = if explorer.stage == Stage::Circle && plan.circle_fits {
            let line = look.px(26.0);
            let room = |bottom| plan.left_of_circle(y + bottom - line..=y + bottom, has_links);
            let (top, taken) = state.beside_circle(look, room);
            let rest = std::mem::take(&mut state.links);
            let rest = if has_links { rest } else { Vec::new() };
            let (bottom, more) = below_circle(explorer, look, plan, rest);
            // The centre has the name of the folder: its path can do without a place.
            let end = taken + line + look.px(8.0);
            let path = (y + end <= actions_y - more).then(|| state.path_line(look, room(end)));
            let top: Element<_> = top.push(path.flatten()).into();
            (top, bottom, actions_y - more)
        } else {
            let width = plan.table.width;
            state.keep_within(look, width, room_of_state(look, plan));
            let line = container(state.view(look, width)).width(width);
            (
                line.into(),
                actions(explorer, look, plan, Vec::new()),
                actions_y,
            )
        };
        layers = layers.push(pin(state).x(margin - link_side).y(y));
        layers = layers.push(pin(actions).x(margin - link_side).y(actions_y));
    }
    layers.into()
}

/// Where the lines under the name of the program begin.
fn state_top(look: &Look) -> f32 {
    25.0 * look.zoom.min(1.5) + look.px(29.0)
}

/// The place of the list: under the lines about the analysis, however many there are.
fn table_place(app: &App, explorer: &Explorer, look: &Look, plan: &Plan) -> Rectangle {
    let mut state = State::new(app, explorer);
    state.keep_within(look, plan.table.width, room_of_state(look, plan));
    let state = state.height(look, plan.table.width);
    let y = plan.table.y.max(state_top(look) + state + look.px(4.0));
    Rectangle {
        y,
        height: (plan.table.y + plan.table.height - y).max(60.0),
        ..plan.table
    }
}

/// The height that the lines about the analysis can take: a few lines of the list are
/// more useful.
fn room_of_state(look: &Look, plan: &Plan) -> f32 {
    plan.table.y + plan.table.height - look.px(120.0) - state_top(look)
}

/// The ways to the other views at the bottom left, with what had no room at the top.
/// The circle leaves less room to each line above the last one. Gives how much
/// higher than one line it is.
fn below_circle<'a>(
    explorer: &Explorer,
    look: &Look,
    plan: &Plan,
    rest: Vec<(String, bool, Message)>,
) -> (Element<'a, Message>, f32) {
    let line = link_height(look);
    let last = link_line(look, plan.actions);
    let mut rest: Vec<_> = rest.into_iter().enumerate().collect();
    // A warning first, then the longest: they need the last line.
    rest.sort_by_key(|(_, (text, warns, _))| (!warns, std::cmp::Reverse(text.chars().count())));
    let mut lines = Vec::new();
    while !rest.is_empty() {
        let up = line * lines.len() as f32;
        let mut room = plan.left_of_circle(last.start() - up..=last.end() - up, true);
        if lines.is_empty() {
            room -= views_width(look) + look.px(LINK_GAP);
        }
        let fits = |(_, (text, ..)): &mut (usize, (String, bool, Message))| {
            let own = links_width(look, &[text]);
            let has_room = own <= room;
            if has_room {
                room -= own + look.px(LINK_GAP);
            }
            has_room
        };
        let mut taken: Vec<_> = rest.extract_if(.., fits).collect();
        if taken.is_empty() && !lines.is_empty() {
            // Higher up there is even less.
            let (rank, (text, warns, message)) = rest.remove(0);
            let size = look.px(12.0).round();
            let room = room - 2.0 * look.px(LINK_SIDE);
            let text = fit(&text, look.typo.regular, size, room, 1);
            taken.push((rank, (text, warns, message)));
        }
        taken.sort_by_key(|(rank, _)| *rank);
        lines.push(taken.into_iter().map(|(_, link)| link).collect::<Vec<_>>());
    }
    let mut lines = lines.into_iter();
    let first = actions(explorer, look, plan, lines.next().unwrap_or_default());
    let above: Vec<_> = lines
        .rev()
        .map(|line| links(look, line.into_iter().map(|one| state_link(look, one))))
        .collect();
    let more = line * above.len() as f32;
    (column(above).push(first).into(), more)
}

/// A narrow window: the circle or the list, then the explanation under it. The
/// lists of the right side take the whole window.
fn one_column<'a>(app: &'a App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let width = plan.window.width - 2.0 * NARROW_MARGIN;
    // The name of the program and the links have margins of their own.
    let name_side = look.px(8.0);
    let link_side = look.px(LINK_SIDE);
    let aligned = |content: Element<'a, Message>, own: f32| {
        container(content).padding(Padding::ZERO.left(name_side - own))
    };
    let boxed = |circle: Element<'a, Message>| container(circle).height(plan.box_height);
    let gap = look.px(8.0);

    let body: Element<'a, Message> = match (&app.screen, &app.side) {
        (Screen::Ready(explorer), Side::About) => {
            let state = State::new(app, explorer);
            let state_lines = f32::from(state.lines(look, width));
            let state = state.view(look, width);
            let page = column![aligned(state, link_side)].spacing(gap);
            if plan.circle_fits && explorer.stage == Stage::Circle {
                let field = app.finder.as_ref();
                let field = field.map(|finder| find::in_the_centre(finder, look, plan));
                let circle = stack![circle::of_folder(app, explorer, look, plan)].push(field);
                let circle = circle.into();
                let actions = actions(explorer, look, plan, Vec::new());
                let used = plan.box_height + 2.0 * NARROW_MARGIN + look.px(135.0);
                let about = Size::new(width, plan.window.height - used);
                page.push(aligned(boxed(circle).into(), 0.0))
                    .push(aligned(actions, link_side))
                    .push(aligned(rule(look), 0.0))
                    .push(aligned(side(app, look, plan, about), link_side).height(Length::Fill))
                    .into()
            } else {
                let table = list::view(app, explorer, look, width);
                let about = under_the_list(app, explorer, look, plan, state_lines);
                let has_about = about.is_some();
                // What the explanation leads to stays within reach without it.
                let more = if !has_about {
                    without_explanation(explorer)
                } else if has_button_out_of_sight(explorer) {
                    vec![what_can_go()]
                } else {
                    Vec::new()
                };
                let actions = actions(explorer, look, plan, more);
                let page = page
                    .push(aligned(table, link_side).height(Length::Fill))
                    .push(aligned(actions, link_side));
                if let Some(about) = about {
                    let side = side(app, look, plan, Size::new(width, about));
                    page.push(aligned(rule(look), 0.0))
                        .push(aligned(side, link_side).height(about))
                        .into()
                } else {
                    page.into()
                }
            }
        }
        (_, Side::About) => {
            let start = side(app, look, plan, Size::new(width, plan.window.height));
            let start = aligned(start, link_side).height(Length::Fill);
            let circle = plan
                .circle_fits
                .then(|| aligned(boxed(start::circle(app, look, plan)).into(), 0.0));
            column![].push(circle).push(start).spacing(gap).into()
        }
        _ => aligned(
            side(app, look, plan, Size::new(width, plan.window.height)),
            0.0,
        )
        .into(),
    };
    let head = row![
        name(app, look),
        space().width(Length::Fill),
        bin_link(app, look, width - look.px(110.0)),
    ]
    .align_y(Vertical::Center);
    let left = (NARROW_MARGIN - name_side).max(0.0);
    column![head, container(body).height(Length::Fill)]
        .spacing(gap)
        .padding(Padding::new(NARROW_MARGIN).left(left))
        .into()
}

/// The height of the explanation under a list, which scrolls. It goes away before
/// the list does.
fn under_the_list(
    app: &App,
    explorer: &Explorer,
    look: &Look,
    plan: &Plan,
    state_lines: f32,
) -> Option<f32> {
    let line = list::line_height(app, look, explorer.stage);
    let others = 2.0 * (NARROW_MARGIN + line) + look.px(150.0 + 26.0 * state_lines);
    // A question is there with its answers.
    let (part, most) = if app.asks_for_daily() {
        (0.52, 310.0)
    } else {
        (0.42, 250.0)
    };
    let height = (plan.window.height * part)
        .min(look.px(most))
        .min(plan.window.height - others);
    (height >= look.px(60.0)).then_some(height)
}

fn what_can_go() -> (String, bool, Message) {
    (t("what_can_go").to_string(), false, Message::ShowCaches)
}

/// The button of the explanation is under the chart, and has to be scrolled to.
fn has_button_out_of_sight(explorer: &Explorer) -> bool {
    let has_both = |about: &About| about.points.len() > 2 && !about.caches.is_empty();
    explorer.travel().is_none() && explorer.about().is_some_and(has_both)
}

/// The ways that start in the explanation.
fn without_explanation(explorer: &Explorer) -> Vec<(String, bool, Message)> {
    let way = |key: &str, message| (t(key).to_string(), false, message);
    if let Some(travel) = explorer.travel() {
        let compare = Message::CompareWith(Some(travel.column));
        return vec![way("compare_with_day", compare)];
    }
    let mut ways = vec![what_can_go()];
    let has_a_past = |about: &About| about.points.len() > 1;
    if explorer.is_chosen_day() {
        ways.push(way("compare_as_usual", Message::CompareWith(None)));
    } else if explorer.about().is_some_and(has_a_past) {
        ways.push(way("go_back", Message::TravelBy(Step::Previous)));
    }
    ways
}

/// Whether the explanation of the chosen part has a place in this window.
pub fn has_explanation(app: &App, explorer: &Explorer) -> bool {
    let look = Look::current(app.window);
    let plan = Plan::new(page_size(app), &look, false);
    let is_under_a_circle = plan.circle_fits && explorer.stage == Stage::Circle;
    if !plan.narrow || is_under_a_circle {
        return true;
    }
    let width = plan.window.width - 2.0 * NARROW_MARGIN;
    let lines = f32::from(State::new(app, explorer).lines(&look, width));
    under_the_list(app, explorer, &look, &plan, lines).is_some()
}

fn rule<'a>(look: &Look) -> Element<'a, Message> {
    let line = look.line;
    container(Space::new())
        .width(Length::Fill)
        .height(1)
        .style(move |_theme| container::background(line))
        .into()
}

fn side<'a>(app: &'a App, look: &Look, plan: &Plan, size: Size) -> Element<'a, Message> {
    let width = size.width;
    match (&app.side, &app.screen) {
        (Side::Waiting(line), _) => waiting::view(app, look, width, *line),
        (Side::Bin(line), _) => bin::view(app, look, width, *line),
        (Side::About, Screen::Ready(explorer)) => about::view(app, explorer, look, size),
        (Side::Rest, Screen::Ready(explorer)) if let Some(rest) = explorer.rest() => {
            rest::view(explorer, rest, look, width)
        }
        (Side::Caches(line), Screen::Ready(explorer)) => {
            caches::view(app, explorer, look, width, *line)
        }
        (Side::NotRead(line), Screen::Ready(explorer)) => {
            not_read::view(app, explorer, look, width, *line)
        }
        (Side::Copies(line), Screen::Ready(explorer)) => {
            copies::view(app, explorer, look, size, *line)
        }
        (Side::Basket(basket), _) => basket::view(app, basket, look, size),
        _ => start::view(app, look, width, plan.circle_fits),
    }
}

/// When the folder was analysed, the way to do it again, and what was left out.
struct State {
    when: String,
    /// The words of each link, and whether they are a warning.
    links: Vec<(String, bool, Message)>,
    /// The folder on screen, when it is not the one that was analysed.
    path: Option<String>,
}

impl State {
    fn new(app: &App, explorer: &Explorer) -> Self {
        let report = explorer.report();
        let date = wording::day(report.date, app.now);
        let time = wording::clock(report.date);
        let key = match (explorer.is_partial(), date == t("today")) {
            (true, _) => "stopped_at",
            (_, true) => "analysed_today",
            _ => "analysed",
        };
        let mut links = Vec::new();
        if let Some(again) = &app.again {
            let text = if again.progress.size == 0 {
                t("stop_again").to_string()
            } else {
                let size = wording::size(again.progress.size);
                t_with("stop_again_at", &[("size", &size)])
            };
            links.push((text, false, Message::StopAgain));
        } else {
            let outdated = explorer.outdated().len() as u64;
            if outdated > 0 {
                let text = wording::count("read_changed", outdated);
                links.push((text, false, Message::ReadChangedAgain));
            }
            links.push((t("analyse_again").to_string(), false, Message::AnalyseAgain));
        }
        if let Some(other) = app.other() {
            let place = start_name(app, &other.report().request.root);
            let back = t_with("back_to", &[("place", &place)]);
            links.push((back, false, Message::GoToOther));
        }
        if app.finder.is_some() {
            links.push((t("find_close").to_string(), false, Message::CloseFinder));
        } else if explorer.travel().is_none() {
            links.push((t("find").to_string(), false, Message::OpenFinder));
        }
        if explorer.travel().is_none() && !explorer.is_partial() {
            let open = Message::Copies(Ask::Open);
            links.push((copies::link_text(explorer), false, open));
        }
        if explorer.rest().is_some() {
            links.push((t("rest_title").to_string(), false, Message::ShowRest));
        }
        let closed = explorer.report().scan.unreadable.len() as u64;
        if closed > 0 {
            let text = wording::count("closed_folders", closed);
            links.push((text, true, Message::ShowNotRead));
        } else if not_read::count(explorer) > 0 {
            // What the user left out is not a problem.
            let text = wording::count("not_read", not_read::count(explorer) as u64);
            links.push((text, false, Message::ShowNotRead));
        }
        let is_below = explorer.folder() != explorer.tree().root();
        Self {
            when: t_with(key, &[("day", &date), ("time", &time)]),
            links,
            path: is_below.then(|| short_path(app, &explorer.tree().path(explorer.folder()))),
        }
    }

    /// With the margins of a link, to stand on the same line.
    fn when<'a>(&self, look: &Look) -> Element<'a, Message> {
        container(words(look, self.when.clone(), 12.0, look.faint))
            .padding([look.px(5.0), look.px(LINK_SIDE)])
            .into()
    }

    /// How many lines [`State::view`] takes.
    fn lines(&self, look: &Look, width: f32) -> u8 {
        let links = self.links.iter().map(|(text, ..)| text.as_str());
        let all: Vec<_> = std::iter::once(self.when.as_str()).chain(links).collect();
        lines_of_links(look, &all, width) + u8::from(self.path.is_some())
    }

    /// Leaves out what is said elsewhere, or has a key of its own, until the rest
    /// takes no more than `height`.
    fn keep_within(&mut self, look: &Look, width: f32, height: f32) {
        while self.height(look, width) > height {
            if self.path.take().is_some() {
                continue;
            }
            if self.links.len() < 2 {
                break;
            }
            self.links.remove(0);
        }
    }

    /// The height of [`State::view`].
    fn height(&self, look: &Look, width: f32) -> f32 {
        let path = u8::from(self.path.is_some());
        let links = self.lines(look, width) - path;
        let path = f32::from(path) * look.px(12.0).round() * 1.3;
        f32::from(links) * link_height(look) + path
    }

    /// On as few lines as possible, above a list.
    fn view<'a>(self, look: &Look, width: f32) -> Element<'a, Message> {
        let all = std::iter::once(self.when(look))
            .chain(self.links.into_iter().map(|one| state_link(look, one)));
        let path = self
            .path
            .map(|path| beside_links(look, one_line(look, &path, 12.0, look.muted, width, false)));
        column![links(look, all)].push(path).into()
    }

    /// Next to the circle, one thing per line. `room` gives the free width of the
    /// line that ends at a height. What has no room is left in `self.links`. Gives the
    /// height of it too.
    fn beside_circle<'a>(
        &mut self,
        look: &Look,
        room: impl Fn(f32) -> f32,
    ) -> (Column<'a, Message>, f32) {
        let line = look.px(26.0);
        let fits = |text: &str, bottom: f32| {
            let size = look.px(12.0).round();
            measure(text, look.typo.regular, size, f32::MAX).width <= room(bottom)
        };
        let mut bottom = line;
        let mut lines = column![];
        if fits(&self.when, bottom) {
            lines = lines.push(self.when(look));
        }
        while let Some((text, ..)) = self.links.first()
            && fits(text, bottom + line)
        {
            bottom += line;
            lines = lines.push(state_link(look, self.links.remove(0)));
        }
        (lines, bottom)
    }

    /// The folder on screen, under those lines.
    fn path_line<'a>(&self, look: &Look, room: f32) -> Option<Element<'a, Message>> {
        let path = self.path.as_ref()?;
        let path = one_line(look, path, 12.0, look.faint, room.max(60.0), false);
        // Apart from the links: it leads nowhere.
        let path = column![space().height(look.px(8.0)), beside_links(look, path)];
        Some(path.into())
    }
}

fn state_link<'a>(
    look: &Look,
    (text, warns, message): (String, bool, Message),
) -> Element<'a, Message> {
    let color = if warns {
        look.text_in(look.grown)
    } else {
        look.muted
    };
    link_in(look, text, color, Some(message)).into()
}

/// A path with `~` for the home folder, as people write it.
fn short_path(app: &App, path: &FilePath) -> String {
    let home = app.places.as_ref().map(|places| places.home.as_path());
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => wording::visible(FilePath::new("~").join(rest)),
        None => wording::visible(path),
    }
}

/// A sentence of the engine, which writes whole paths, with `~` in them.
fn with_short_paths(app: &App, text: &str) -> String {
    let home = app
        .places
        .as_ref()
        .map(|places| wording::visible(&places.home));
    match home {
        Some(home) if !home.is_empty() => {
            let separator = std::path::MAIN_SEPARATOR;
            text.replace(&format!("{home}{separator}"), &format!("~{separator}"))
        }
        _ => text.to_string(),
    }
}

/// Where an analysis starts: the home folder has a name of its own.
fn start_name(app: &App, path: &FilePath) -> String {
    match short_path(app, path).as_str() {
        "~" => t("home_folder").to_string(),
        path => path.to_string(),
    }
}

/// The same with the last name of the path only.
fn folder_name(app: &App, path: &FilePath) -> String {
    if trash::is_bin(path) {
        return t("bin").to_string();
    }
    let is_home = app
        .places
        .as_ref()
        .is_some_and(|places| places.home == path);
    if is_home {
        t("home_folder").to_string()
    } else {
        wording::visible(path.file_name().unwrap_or(path.as_os_str()))
    }
}

/// The quiet line at the bottom left, with what had no room at the top.
fn actions<'a>(
    explorer: &Explorer,
    look: &Look,
    plan: &Plan,
    more: Vec<(String, bool, Message)>,
) -> Element<'a, Message> {
    let stage = explorer.stage;
    let mut all: Vec<(&str, Message, bool)> = Vec::new();
    if plan.circle_fits {
        all.push((
            "show_circle",
            Message::Show(Stage::Circle),
            stage == Stage::Circle,
        ));
        all.push((
            "show_list",
            Message::Show(Stage::List),
            stage == Stage::List,
        ));
    } else {
        let is_list = stage != Stage::LargeFiles;
        all.push(("show_list", Message::Show(Stage::List), is_list));
    }
    all.push((
        "show_large",
        Message::Show(Stage::LargeFiles),
        stage == Stage::LargeFiles,
    ));
    let stages = all.into_iter().map(|(key, message, is_on)| {
        // What is on screen is not a way to somewhere.
        if is_on {
            container(words(look, t(key), 12.0, look.heading))
                .padding(Padding::from([look.px(5.0), look.px(3.0)]))
                .into()
        } else {
            link(look, t(key), Some(message)).into()
        }
    });
    let more = more.into_iter().map(|one| state_link(look, one));
    links(look, stages.chain(more))
}

/// Whether the bin is drawn in the corner of the design. Large letters or a low
/// window leave no room for it.
fn has_bin_corner(app: &App, look: &Look, plan: &Plan) -> bool {
    let is_low = plan.side.height / look.typo.scale < 380.0;
    let is_ready = matches!(app.screen, Screen::Ready(_));
    !plan.narrow && !is_low && is_ready && matches!(app.side, Side::About)
}

/// That corner, with the margin around the drawing. The bottom of the drawing is
/// 50 pixels above the bottom of the design, and it ends where the chart does.
fn bin_place(look: &Look, plan: &Plan) -> Rectangle {
    let margin = look.px(8.0);
    let height = look.px(53.0) + 2.0 * margin;
    Rectangle {
        x: plan.side.x,
        y: plan.window.height - 50.0 * look.zoom.min(1.5) + margin - height,
        width: plan.side.width + margin,
        height,
    }
}

/// The bin as a few words, where the drawing has no room: what waits, or what it
/// holds if that fits in `width`.
fn bin_link<'a>(app: &App, look: &Look, width: f32) -> Element<'a, Message> {
    let count = app.waiting.items().len() as u64;
    if count > 0 {
        let text = wording::count("waiting", count);
        return link_in(
            look,
            text,
            look.text_in(look.accent),
            Some(Message::ShowBin),
        )
        .into();
    }
    let size = wording::size(bin_size(app));
    let mut text = t_with("bin_short", &[("size", &size)]);
    let taken = measure(&text, look.typo.regular, look.px(12.0).round(), f32::MAX).width;
    if app.bin.items.is_empty() || taken > width {
        text = t("bin").to_string();
    }
    link(look, text, Some(Message::ShowBin)).into()
}

fn bin_size(app: &App) -> u64 {
    app.bin.size()
}

/// How full the drawing is for a size. 50 GiB fill it, and a small amount can
/// still be seen.
fn level_of(size: u64) -> f32 {
    (size as f32 / (50.0 * 1024.0 * 1024.0 * 1024.0))
        .sqrt()
        .clamp(0.08, 1.0)
}

fn bin_level(app: &App) -> f32 {
    if app.bin.items.is_empty() {
        0.0
    } else {
        level_of(bin_size(app))
    }
}

fn bin_corner<'a>(app: &App, look: &Look) -> Element<'a, Message> {
    let count = app.waiting.items().len() as u64;
    let level = bin_level(app);
    if count > 0 {
        let gain = wording::size(app.waiting.gain);
        return controls::bin(
            look,
            &wording::count("waiting", count),
            t_with("up_to", &[("size", &gain)]),
            // What is there leaves room for what waits.
            (level.min(0.5), Some(level_of(app.waiting.gain) * 0.5)),
            None,
            Message::ShowBin,
        )
        .into();
    }
    let detail = if app.bin.items.is_empty() {
        t(if SEES_ALL {
            "bin_empty"
        } else {
            "bin_empty_own"
        })
        .to_string()
    } else if app.bin.is_measuring() {
        t("bin_measuring").to_string()
    } else {
        t_with("bin_holds", &[("size", &wording::size(bin_size(app)))])
    };
    controls::bin(
        look,
        t("bin"),
        detail,
        (level, None),
        Some(t("drag_here")),
        Message::ShowBin,
    )
    .into()
}

/// The title of a list on the right, with the way back.
fn side_title<'a>(look: &Look, title: &str, width: f32) -> Element<'a, Message> {
    let close = link(look, t("close"), Some(Message::CloseSide));
    let room = width - look.px(70.0);
    let title = fit(title, look.typo.bold, look.px(22.0).round(), room, 2);
    let title = bold(look, title, 22.0, look.heading).width(room);
    row![title, space().width(Length::Fill), close]
        .align_y(Vertical::Center)
        .into()
}

/// A line of a list: lit under the pointer, and marked when the arrows are on
/// it.
fn list_line<'a>(
    look: &Look,
    content: impl Into<Element<'a, Message>>,
    height: f32,
    is_chosen: bool,
    message: Message,
) -> Press<'a, Message> {
    let look = *look;
    Press::new(content, move |frame: &mut Frame, status| {
        let strength = if status.pressed {
            0.2
        } else if is_chosen {
            0.14
        } else {
            0.08 * status.hover
        };
        if strength > 0.0 {
            let fill = mix(look.ground, look.accent, strength);
            let size = Size::new(frame.width(), frame.height() - 2.0);
            let at = Point::new(0.0, 1.0);
            let shape = Path::rounded_rectangle(at, size, border::radius(6.0));
            crate::ui::press::cover(frame);
            frame.fill(&shape, fill);
        }
        if is_chosen {
            let size = Size::new(3.0, frame.height() - 14.0);
            let mark = Path::rounded_rectangle(Point::new(0.0, 7.0), size, border::radius(1.5));
            frame.fill(&mark, look.accent);
        }
        if status.focused {
            controls::draw_ring(frame, &look, look.ground, 6.0);
        }
    })
    .on_press(message)
    .tab_stop(false)
    .align(Horizontal::Left, Vertical::Center)
    .width(Length::Fill)
    .height(height)
}

fn toast<'a>(look: &Look, notice: &Notice, width: f32) -> Element<'a, Message> {
    let look = *look;
    let edge = if notice.is_error {
        look.text_in(look.error)
    } else {
        look.accent
    };
    let undo = notice.can_undo.then(|| {
        link_in(
            &look,
            t("undo"),
            look.on_card(look.accent),
            Some(Message::Undo),
        )
    });
    let content = row![words(&look, notice.text.clone(), 13.0, look.heading).width(width)]
        .push(undo)
        .push(words(&look, t("dismiss"), 12.0, look.muted))
        .spacing(look.px(18.0))
        .align_y(Vertical::Center);
    Press::new(content, move |frame: &mut Frame, status| {
        use iced::widget::canvas::Stroke;
        let size = Size::new(frame.width() - 2.0, frame.height() - 2.0);
        let radius = border::radius(10.0);
        let shape = Path::rounded_rectangle(Point::new(1.0, 1.0), size, radius);
        frame.fill(&shape, mix(look.surface, look.accent, 0.1 * status.hover));
        let width = if status.focused { 3.0 } else { 1.5 };
        crate::ui::press::cover(frame);
        frame.stroke(&shape, Stroke::default().with_color(edge).with_width(width));
    })
    .on_press(Message::DismissNotice)
    .padding(Padding::from([look.px(12.0), look.px(18.0)]))
    .into()
}
