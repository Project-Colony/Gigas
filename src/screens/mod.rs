//! What the window shows: the cadran. One file per part of the design; this one puts
//! them together, in the form the plan chose for the window.

mod about;
mod basket;
pub mod bin;
pub mod caches;
mod circle;
pub mod copies;
mod corners;
mod find;
pub mod list;
mod menu;
pub mod not_read;
mod over_time;
mod page;
mod past;
pub mod preferences;
mod rest;
mod start;
mod top;
mod waiting;
mod where_to;

use crate::NAME;
use crate::app::copies::Ask;
use crate::app::explorer::{About, Explorer, Stage, Step};
use crate::app::{App, Message, Notice, Screen, Side};
use crate::engine::scan::Request;
use crate::engine::trash;
use crate::engine::tree::NodeId;
use crate::i18n::{t, t_with};
use crate::ui::carry::Carry;
use crate::ui::controls::{self, LINK_SIDE, bold, lines_of_links, link, link_in, links, words};
use crate::ui::crown::{self, Key};
use crate::ui::fit::{fit, measure};
use crate::ui::look::mix;
use crate::ui::metal::{self, Paint, Shape, Sheet};
use crate::ui::plan::{Keys, NARROW_MARGIN};
use crate::ui::tones::Face;
use crate::ui::{Look, Plan, Press, ring};
use crate::wording;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{Frame, Path};
use iced::widget::{Space, column, container, pin, row, space, stack};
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
    let look = Look::current(app.window);
    let room = page_size(app);
    let plan = Plan::new(room, &look);

    let page = if app.preferences_open {
        preferences::view(app, &look)
    } else if plan.narrow {
        one_column(app, &look, &plan)
    } else {
        cadran(app, &look, &plan)
    };
    let page = container(page).height(room.height);
    let notice = app.notice.as_ref().map(|notice| {
        let is_beside = !notice.is_error && !plan.narrow && !app.preferences_open;
        if is_beside {
            // Over the head of the page, for seven seconds.
            let margins = page::margins(&look, &plan);
            let width = (plan.side.width - 2.0 * margins.side).max(0.0);
            let text = notice_size(&look, notice, Size::new(width, app.window.height)).width;
            let toast = toast(&look, notice, text.min(width));
            let above = app.window.height - room.height;
            pin(container(toast).width(width).align_x(Horizontal::Right))
                .x(plan.side.x + margins.side)
                .y(above + plan.side.y + margins.top * 0.5)
                .into()
        } else {
            let width = notice_size(&look, notice, app.window).width;
            let toast = container(toast(&look, notice, width)).width(Length::Fill);
            let toast: Element<'_, Message> = toast
                .padding(Padding::new(NOTICE_MARGIN))
                .align_x(Horizontal::Center)
                .into();
            toast
        }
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

/// The inner width of the page, where its lists are.
pub fn content_width(app: &App) -> f32 {
    let look = Look::current(app.window);
    let plan = Plan::new(page_size(app), &look);
    if plan.narrow {
        plan.side.width
    } else {
        page::inner(&look, &plan, plan.side, false).width
    }
}

/// What the pointer carries, and the bin that takes it: in its corner, or in a
/// band at the bottom of a narrow window.
fn carried<'a>(app: &'a App, look: &Look, plan: &Plan) -> Option<Element<'a, Message>> {
    let carried = app.carried.as_ref()?;
    let (bin, picture, bin_size) = if plan.narrow {
        let margin = 16.0;
        let size = Size::new(
            look.px(330.0).min(plan.window.width - 2.0 * margin),
            look.px(84.0),
        );
        let corner = Point::new(
            plan.window.width - margin - size.width,
            plan.window.height - margin - size.height,
        );
        let k = size.height / 300.0 * 0.95 * 300.0 / 190.0;
        let picture = Rectangle::new(
            Point::new(corner.x + size.width - 150.0 * k, corner.y - 100.0 * k),
            Size::new(210.0 * k, 300.0 * k),
        );
        (Rectangle::new(corner, size), picture, k)
    } else {
        let picture = corners::bin_picture(&plan.corners);
        let k = plan.corners.bin_size;
        let width = (230.0 * k).max(look.px(140.0));
        let bin = Rectangle::new(
            Point::new(
                plan.corners.bin.x - width / 2.0,
                plan.corners.bin.y - 20.0 * k,
            ),
            Size::new(width, 250.0 * k),
        );
        (bin, picture, k)
    };
    // An error pushes the page down.
    let above = app.window.height - plan.window.height;
    let down = |r: Rectangle| Rectangle {
        y: r.y + above,
        ..r
    };
    let carry = Carry {
        look: *look,
        bin: down(bin),
        name: carried.name.clone(),
        size: wording::size(carried.size),
        invite: t("drop_here"),
        accept: t("let_go"),
        refuses: carried.refusal.as_deref(),
        picture: down(picture),
        bin_size,
        empty: app.bin.items.is_empty(),
        on_drop: Box::new(Message::Drop),
    };
    Some(carry.into())
}

/// Where a part is drawn, for a menu that the keyboard opens.
pub fn place_of(app: &App, explorer: &Explorer, node: NodeId) -> Point {
    let look = Look::current(app.window);
    let plan = Plan::new(page_size(app), &look);
    let above = app.window.height - plan.window.height;
    if plan.circle_fits && explorer.stage == Stage::Circle {
        let slices = explorer.rings().slices;
        let place = slices.iter().find(|slice| slice.what == node);
        let (x, y) = place.map_or((0.0, 0.0), |slice| ring::direction(slice.middle()));
        let far = 150.0 * plan.unit;
        let (dx, dy) = if plan.narrow {
            (NARROW_MARGIN, plan.side.y)
        } else {
            (0.0, 0.0)
        };
        return Point::new(
            plan.circle.x + dx + x * far,
            above + plan.circle.y + dy + y * far,
        );
    }
    let line = app.chosen_line(explorer).unwrap_or(0) as f32;
    let height = list::line_height(app, &look, explorer.stage);
    let table = plan.table;
    Point::new(
        table.x + look.px(80.0),
        above + table.y + look.px(40.0) + (line + 0.5) * height - app.table_offset,
    )
}

fn name(app: &App, look: &Look) -> Element<'static, Message> {
    controls::name(look, NAME, app.preferences_open, Message::TogglePreferences).into()
}

/// Whether the dial is on screen, or a list in its place.
fn shows_dial(app: &App, plan: &Plan) -> bool {
    match &app.screen {
        Screen::Ready(explorer) => plan.circle_fits && explorer.stage == Stage::Circle,
        _ => plan.circle_fits,
    }
}

/// The window of the design: the ground, the keys, the dial or a list, the corners,
/// the bar at the top, the page, and the choice of what to look at.
fn cadran<'a>(app: &'a App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let ground = metal::ground(
        look.tones,
        plan.window,
        plan.circle,
        plan.radius + 356.0 * look.typo.scale / 1.25,
    );
    let mut layers = stack![metal::Shown {
        handle: ground,
        at: Rectangle::with_size(plan.window),
        opacity: 1.0,
    }];
    // The order is the one of the keyboard: the bar, the keys, the corners, the page,
    // the bin. The housing of the keys goes under the rim of the dial.
    layers = layers.push(top::view(app, look, plan));
    let dial = shows_dial(app, plan);
    let keys = if dial { plan.keys } else { plan.list_keys };
    layers = layers.push(crown::view(
        look,
        plan.circle,
        plan.radius,
        keys,
        key_list(app, plan),
    ));
    match &app.screen {
        Screen::Ready(explorer) if dial => {
            layers = layers.push(dial_box(look, plan));
            layers = layers.push(circle::of_folder(app, explorer, look, plan));
        }
        Screen::Ready(explorer) => {
            let place = plan.table;
            let link_side = look.px(LINK_SIDE);
            let table = container(list::view(app, explorer, look, place.width))
                .width(place.width + link_side)
                .height(place.height);
            layers = layers.push(pin(table).x(place.x - link_side).y(place.y));
        }
        _ if dial => {
            layers = layers.push(dial_box(look, plan));
            layers = layers.push(start::circle(app, look, plan));
        }
        _ => {}
    }
    layers = layers.push(corners::view(app, look, plan, !dial));
    layers = layers.push(the_page(app, look, plan));
    layers = layers.push(corners::bin_corner(app, look, plan));
    layers = layers.push(where_to::view(app, look, plan));
    layers.into()
}

/// The frame of the dial: its rim, the hollow of the free space, the plate under the
/// folders. What is on the plate is today's circle, until the dial itself comes.
fn dial_box<'a>(look: &Look, plan: &Plan) -> Element<'a, Message> {
    let tones = look.tones;
    let flat = look.strong;
    let scale = metal::scale();
    let (centre, radius) = (plan.circle, plan.radius);
    let k = radius / 624.0;
    let margin = 66.0;
    let area = Rectangle::new(
        Point::new(centre.x - radius - margin, centre.y - radius - margin),
        Size::new(2.0 * (radius + margin), 2.0 * (radius + margin)),
    );
    let key = (
        metal::Kind::Dial,
        tones.key(),
        flat,
        [centre.x, centre.y, radius].map(metal::quarter),
        metal::quarter(scale),
    );
    let handle = metal::picture(key, || {
        let mut sheet = Sheet::new(tones, flat, area, centre, scale);
        let rim = Paint {
            brush: 0.9,
            shadow: 0.8,
            reach: 26.0,
            drop: 12.0,
            bevel: 1.2,
            ..Paint::default()
        };
        sheet.paint(&Shape::Disc { radius }, tones.case, rim);
        let hollow = Paint {
            brush: 0.0,
            sunk: true,
            reach: 5.0,
            drop: 2.0,
            ..Paint::default()
        };
        sheet.paint(
            &Shape::sector(570.0 * k, 610.0 * k, 0.0, 360.0, 0.0, 1.0),
            tones.free,
            hollow,
        );
        let plate = Paint {
            brush: 0.7,
            bevel: 0.8,
            ..Paint::default()
        };
        sheet.paint(&Shape::Disc { radius: 569.0 * k }, tones.plate, plate);
        sheet
    });
    metal::Shown {
        handle,
        at: area,
        opacity: 1.0,
    }
    .into()
}

/// The eight keys, in their four groups.
fn key_list(app: &App, plan: &Plan) -> Vec<Key<Message>> {
    let explorer = match &app.screen {
        Screen::Ready(explorer) => Some(explorer.as_ref()),
        _ => None,
    };
    let asking = app.is_asking();
    let ready = explorer.is_some() && !asking;
    let key = |icon, word: &str, more: String, face, message: Option<Message>| Key {
        icon,
        word: word.to_string(),
        more,
        face: if message.is_none() && face == Face::Rest {
            Face::Off
        } else {
            face
        },
        message,
    };
    let analyse = match &app.screen {
        Screen::Ready(_) | Screen::Failed { .. } => Some(Message::AnalyseAgain),
        Screen::Start => app
            .places
            .as_ref()
            .map(|places| Message::Analyse(Request::folder(places.home.clone()))),
        Screen::Reading(_) => None,
    };
    let analyse_more = match &app.screen {
        Screen::Start => t("home_folder").to_string(),
        _ => t("key_analyse_more").to_string(),
    };
    let stage = explorer.map(|explorer| explorer.stage);
    let list_instead = !plan.circle_fits;
    let view = |shown: bool| if shown { Face::View } else { Face::Rest };
    let can_go = explorer.map_or(0, Explorer::can_go_in_all);
    let copies_open =
        explorer.is_some_and(|explorer| explorer.travel().is_none() && !explorer.is_partial());
    let page = |open: bool| if open { Face::Page } else { Face::Rest };
    vec![
        key(
            "again",
            t("key_analyse"),
            analyse_more,
            Face::Rest,
            analyse.filter(|_| !asking),
        ),
        key(
            "open",
            t("key_open"),
            t("key_open_more").to_string(),
            page(app.choosing),
            (!asking && !matches!(app.screen, Screen::Reading(_)))
                .then_some(Message::ChooseWhere(!app.choosing)),
        ),
        key(
            "circle",
            t("show_circle"),
            String::new(),
            view(stage == Some(Stage::Circle) && !list_instead),
            (ready && !list_instead).then_some(Message::Show(Stage::Circle)),
        ),
        key(
            "list",
            t("show_list"),
            String::new(),
            view(stage == Some(Stage::List) || stage == Some(Stage::Circle) && list_instead),
            ready.then_some(Message::Show(Stage::List)),
        ),
        key(
            "large",
            t("show_large"),
            String::new(),
            view(stage == Some(Stage::LargeFiles)),
            ready.then_some(Message::Show(Stage::LargeFiles)),
        ),
        key(
            "same",
            t("key_copies"),
            // How far a search is, or what it found.
            explorer
                .filter(|explorer| {
                    explorer.copies.search().is_some() || explorer.copies.results().is_some()
                })
                .map_or_else(|| t("key_copies_more").to_string(), copies::link_text),
            page(matches!(app.side, Side::Copies(_))),
            (ready && copies_open).then_some(Message::Copies(Ask::Open)),
        ),
        key(
            "go",
            t("key_go"),
            if can_go > 0 {
                wording::size(can_go)
            } else {
                String::new()
            },
            page(matches!(app.side, Side::Caches(_))),
            ready.then_some(Message::ShowAllCaches),
        ),
        key(
            "prefs",
            t("key_preferences"),
            String::new(),
            page(app.preferences_open),
            Some(Message::TogglePreferences),
        ),
    ]
}

/// An icon for a command of the foot of the page.
fn icon_of(message: &Message) -> Option<&'static str> {
    Some(match message {
        Message::Enter(_) => "enter",
        Message::OpenFolder(_) => "explorer",
        Message::ReadAgain(_) | Message::ReadPartAgain | Message::ReadRefusedAgain => "reread",
        Message::DoNotCount(_) => "uncount",
        Message::CountAgain(_) => "count",
        Message::SetAside(_) | Message::SetTickedAside => "later",
        Message::Protect(_) => "lock",
        Message::RemoveEntry(_) => "unlock",
        Message::ShowProtection => "list",
        Message::StopAgain => "cross",
        Message::CompareWith(_) => "compare",
        Message::BackToToday => "undo",
        Message::Copies(_) => "same",
        Message::ShowCaches | Message::ShowAllCaches => "go",
        Message::Up => "up",
        Message::ShowBin => "later",
        _ => return None,
    })
}

/// The page, with what it holds for the side that is open.
fn the_page<'a>(app: &'a App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let at = plan.side;
    let mut room = page::inner(look, plan, at, true);
    let lines = corners::lines_for_the_page(app, look, plan);
    if lines.is_some() {
        room.height -= look.px(12.0).round() * 1.3 + look.px(10.0) + look.px(8.0);
    }
    let (content, foot) = side(app, look, plan, room, true);
    let content = match lines {
        Some(lines) => column![lines, content].spacing(look.px(8.0)).into(),
        None => content,
    };
    let mut foot: Vec<_> = foot
        .into_iter()
        .map(|(label, message)| (label, icon_of(&message), message))
        .collect();
    if plan.corners.waiting_key.is_none()
        && let Some(waiting) = corners::waiting_in_foot(app)
    {
        foot.push(waiting);
    }
    page::view(look, plan, at, content, foot)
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
    let plan = Plan::new(page_size(app), &look);
    let is_under_a_circle = plan.circle_fits && explorer.stage == Stage::Circle;
    if !plan.narrow || is_under_a_circle {
        return true;
    }
    let width = plan.window.width - 2.0 * NARROW_MARGIN;
    let lines = f32::from(state_lines(app, explorer, &look, width));
    under_the_list(app, explorer, &look, &plan, lines).is_some()
}

fn rule<'a>(look: &Look) -> Element<'a, Message> {
    let line = look.tones.line;
    container(Space::new())
        .width(Length::Fill)
        .height(1)
        .style(move |_theme| container::background(line))
        .into()
}

/// What the page holds, and the commands of its foot when `in_foot`.
fn side<'a>(
    app: &'a App,
    look: &Look,
    plan: &Plan,
    size: Size,
    in_foot: bool,
) -> (Element<'a, Message>, Vec<(String, Message)>) {
    let width = size.width;
    let only = |element| (element, Vec::new());
    match (&app.side, &app.screen) {
        (Side::Waiting(line), _) => only(waiting::view(app, look, width, *line)),
        (Side::Bin(line), _) => only(bin::view(app, look, width, *line)),
        (Side::About, Screen::Ready(explorer)) => about::view(app, explorer, look, size, in_foot),
        (Side::Rest, Screen::Ready(explorer)) if let Some(rest) = explorer.rest() => {
            only(rest::view(explorer, rest, look, width))
        }
        (Side::Caches(line), Screen::Ready(explorer)) => {
            only(caches::view(app, explorer, look, width, *line))
        }
        (Side::NotRead(line), Screen::Ready(explorer)) => {
            only(not_read::view(app, explorer, look, width, *line))
        }
        (Side::Copies(line), Screen::Ready(explorer)) => {
            only(copies::view(app, explorer, look, size, *line))
        }
        (Side::Basket(basket), _) => only(basket::view(app, basket, look, size)),
        _ => only(start::view(app, look, width, plan.circle_fits)),
    }
}

/// A narrow window: the bar at the top, the dial or the list, the explanation under
/// it, and the keys in a row at the bottom. The lists of the page take the window.
fn one_column<'a>(app: &'a App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let width = plan.window.width - 2.0 * NARROW_MARGIN;
    let link_side = look.px(LINK_SIDE);
    let aligned = |content: Element<'a, Message>, own: f32| {
        container(content).padding(Padding::ZERO.left(look.px(8.0) - own))
    };
    let boxed = |circle: Element<'a, Message>| container(circle).height(plan.box_height);
    let gap = look.px(8.0);
    let about_of = |size: Size| side(app, look, plan, size, false).0;

    let body: Element<'a, Message> = match (&app.screen, &app.side) {
        (Screen::Ready(explorer), Side::About) => {
            let state_count = f32::from(state_lines(app, explorer, look, width));
            let state = state_view(app, explorer, look);
            let page = column![aligned(state, link_side)].spacing(gap);
            if plan.circle_fits && explorer.stage == Stage::Circle {
                let circle: Element<'a, Message> =
                    stack![circle::of_folder(app, explorer, look, plan)].into();
                let used = plan.box_height + 2.0 * NARROW_MARGIN + look.px(135.0) + plan.side.y;
                let about = Size::new(width, plan.window.height - used);
                page.push(aligned(boxed(circle).into(), 0.0))
                    .push(aligned(rule(look), 0.0))
                    .push(aligned(about_of(about), link_side).height(Length::Fill))
                    .into()
            } else {
                let table = list::view(app, explorer, look, width);
                let about = under_the_list(app, explorer, look, plan, state_count);
                let has_about = about.is_some();
                // What the explanation leads to stays within reach without it.
                let more = if !has_about {
                    without_explanation(explorer)
                } else if has_button_out_of_sight(explorer) {
                    vec![what_can_go()]
                } else {
                    Vec::new()
                };
                let more = links(look, more.into_iter().map(|one| state_link(look, one)));
                let page = page
                    .push(aligned(table, link_side).height(Length::Fill))
                    .push(aligned(more, link_side));
                if let Some(about) = about {
                    let side = about_of(Size::new(width, about));
                    page.push(aligned(rule(look), 0.0))
                        .push(aligned(side, link_side).height(about))
                        .into()
                } else {
                    page.into()
                }
            }
        }
        (_, Side::About) => {
            let start = about_of(Size::new(width, plan.side.height));
            let start = aligned(start, link_side).height(Length::Fill);
            let circle = plan
                .circle_fits
                .then(|| aligned(boxed(start::circle(app, look, plan)).into(), 0.0));
            column![].push(circle).push(start).spacing(gap).into()
        }
        _ => aligned(about_of(Size::new(width, plan.side.height)), 0.0).into(),
    };
    let ground = metal::ground(
        look.tones,
        plan.window,
        Point::new(plan.window.width / 2.0, plan.side.y + plan.box_height / 2.0),
        plan.window.width.max(plan.window.height),
    );
    let row_height = match plan.keys {
        Keys::Row { at } => at.height,
        _ => 0.0,
    };
    let left = (NARROW_MARGIN - look.px(8.0)).max(0.0);
    let column = column![
        space().height(plan.side.y - NARROW_MARGIN),
        container(body).height(Length::Fill),
        space().height(row_height + gap),
    ]
    .padding(Padding::new(NARROW_MARGIN).left(left));
    stack![
        metal::Shown {
            handle: ground,
            at: Rectangle::with_size(plan.window),
            opacity: 1.0,
        },
        top::view(app, look, plan),
        column,
        crown::view(
            look,
            plan.circle,
            plan.radius,
            plan.keys,
            key_list(app, plan)
        ),
    ]
    .push(where_to::view(app, look, plan))
    .into()
}

/// The lines about the analysis in one column: when, and what follows from it, with
/// the bin.
fn state_view<'a>(app: &App, explorer: &Explorer, look: &Look) -> Element<'a, Message> {
    let lines = corners::lines(app, explorer);
    let when = container(words(look, lines.when.clone(), 12.0, look.faint))
        .padding([look.px(5.0), look.px(LINK_SIDE)]);
    let mut all: Vec<Element<'a, Message>> = vec![when.into()];
    for (text, message) in lines.top.into_iter().chain(lines.rest) {
        all.push(state_link(look, (text, false, message)));
    }
    if let Some(unread) = lines.unread {
        all.push(state_link(look, unread));
    }
    all.push(bin_link(app, look, look.px(240.0)));
    links(look, all)
}

/// How many lines [`state_view`] takes in `width`.
fn state_lines(app: &App, explorer: &Explorer, look: &Look, width: f32) -> u8 {
    let lines = corners::lines(app, explorer);
    let mut all = vec![lines.when];
    all.extend(lines.top.into_iter().map(|(text, _)| text));
    all.extend(lines.rest.map(|(text, _)| text));
    all.extend(lines.unread.map(|(text, ..)| text));
    all.push(t("bin").to_string());
    let labels: Vec<&str> = all.iter().map(String::as_str).collect();
    lines_of_links(look, &labels, width)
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
        frame.stroke(&shape, Stroke::default().with_color(edge).with_width(width));
    })
    .on_press(Message::DismissNotice)
    .padding(Padding::from([look.px(12.0), look.px(18.0)]))
    .into()
}
