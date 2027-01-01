//! What the window shows: the cadran. One file per part of the design; this one puts
//! them together, in the form the plan chose for the window.

mod about;
mod basket;
pub mod bin;
pub mod caches;
pub mod circle;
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
pub mod waiting;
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
use crate::ui::controls::{self, LINK_SIDE, lines_of_links, link, link_in, links, words};
use crate::ui::crown::{self, Key};
use crate::ui::fit::measure;
use crate::ui::look::mix;
use crate::ui::metal;
use crate::ui::plan::{Form, Keys, NARROW_MARGIN};
use crate::ui::tones::Face;
use crate::ui::{Look, Plan, Press, ring, unroll};
use crate::wording;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{Frame, Path};
use iced::widget::{Space, column, container, pin, row, space, stack};
use iced::{Element, Length, Padding, Point, Rectangle, Size, border};
use std::path::Path as FilePath;

/// Free space around a message.
const NOTICE_MARGIN: f32 = 10.0;

/// A message in two parts: its first sentence, as a title, and the rest.
fn notice_parts(text: &str) -> (String, Option<String>) {
    match text.find(". ") {
        Some(end) if end + 2 < text.len() => (
            text[..=end].to_string(),
            Some(text[end + 2..].trim().to_string()),
        ),
        _ => (text.to_string(), None),
    }
}

/// The label of the one button of a message.
fn notice_button(notice: &Notice) -> &'static str {
    if notice.can_undo {
        t("undo")
    } else {
        t("dismiss")
    }
}

/// The width of the text of a message, and the height of the whole of it.
fn notice_size(look: &Look, notice: &Notice, window: Size) -> Size {
    let regular = look.typo.regular;
    let small = look.px(13.6).round();
    let button = measure(notice_button(notice), look.typo.medium, small, f32::MAX).width
        + look.px(13.6 * 3.9);
    let around =
        2.0 * NOTICE_MARGIN + look.px(5.0 + 14.0 + 22.0 + 14.0 + 18.0 + 14.0) + button + 4.0;
    let most = look.px(560.0).min(window.width - around);
    let (title, line) = notice_parts(&notice.text);
    let title = measure(&title, look.typo.bold, look.px(13.6).round(), most);
    let line = line.map_or(Size::ZERO, |line| {
        measure(&line, regular, look.px(12.0).round(), most)
    });
    let text = Size::new(title.width.max(line.width), title.height + line.height);
    let height = text.height.max(look.px(35.2)) + look.px(2.0 * 12.0) + 2.0 * NOTICE_MARGIN;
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
            let width = (plan.side.width - 2.0 * look.px(margins.side)).max(0.0);
            let text = notice_size(&look, notice, Size::new(width, app.window.height)).width;
            let toast = toast(&look, notice, text.min(width));
            let above = app.window.height - room.height;
            pin(container(toast).width(width).align_x(Horizontal::Right))
                .x(plan.side.x + look.px(margins.side))
                .y(above + plan.side.y + look.px(margins.top) * 0.5)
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

/// The sizes of the page in the window of `app`.
pub fn page_type(app: &App, look: &Look) -> page::Type {
    page::sizes(look, Plan::new(page_size(app), look).form)
}

/// "Dans le dossier personnel", "Dans Jeux": where a page looks.
pub(super) fn in_place(app: &App, path: &FilePath) -> String {
    let is_home = app
        .places
        .as_ref()
        .is_some_and(|places| places.home == path);
    if is_home {
        t("in_the_home_folder").to_string()
    } else {
        t_with("in_folder", &[("folder", &folder_name(app, path))])
    }
}

/// The inner width of the page, where its lists are.
pub fn content_width(app: &App) -> f32 {
    let look = Look::current(app.window);
    let plan = Plan::new(page_size(app), &look);
    if plan.narrow {
        plan.side.width
    } else {
        page::inner(&look, &plan, plan.side, &page::Foot::default()).width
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
        // In the middle of the part, in its ring.
        let far = place.map_or(0.0, |slice| {
            let (inner, outer) = ring::band(slice);
            f32::midpoint(inner, outer)
        }) * plan.unit;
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
    Point::new(
        table_left(app, &look) + look.px(80.0),
        table_top(app, &look) + (line + 0.5) * height - app.table_offset,
    )
}

/// The room around what the table of the lists holds, in pixels of list.png: 22 on its
/// sides, 8 above and below.
fn table_padding(app: &App, look: &Look) -> Padding {
    let kind = page_type(app, look);
    let u = look.px(kind.item.0 / 20.0);
    Padding::new(22.0 * u).top(8.0 * u).bottom(8.0 * u)
}

/// Where the table of the lists is: its surface in the window.
fn table_place(app: &App, look: &Look) -> Rectangle {
    let plan = Plan::new(page_size(app), look);
    let above = app.window.height - plan.window.height;
    let mut table = plan.table;
    if plan.narrow {
        // In one column the surface keeps the room of its shadows in its place.
        table = table.shrink(6.0);
    }
    Rectangle {
        y: table.y + above,
        ..table
    }
}

/// The width of the lines of the table.
#[cfg(test)]
pub fn table_width(app: &App, look: &Look) -> f32 {
    let padding = table_padding(app, look);
    table_place(app, look).width - padding.left - padding.right
}

/// The left of the lines of the table, in the window.
pub fn table_left(app: &App, look: &Look) -> f32 {
    table_place(app, look).x + table_padding(app, look).left
}

/// The top of the first line of the table, in the window: under the titles of the
/// columns, and the chips of the large files.
pub fn table_top(app: &App, look: &Look) -> f32 {
    let kind = page_type(app, look);
    let u = look.px(kind.item.0 / 20.0);
    let filtered =
        matches!(&app.screen, Screen::Ready(explorer) if explorer.stage == Stage::LargeFiles);
    let chips = if filtered {
        2.0 * look.px(kind.small.1) + 44.0 * u
    } else {
        0.0
    };
    table_place(app, look).y + table_padding(app, look).top + chips + 50.0 * u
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
            layers = layers.push(circle::of_folder(app, explorer, look, plan));
        }
        Screen::Ready(explorer) => {
            let place = plan.table;
            let padding = table_padding(app, look);
            let width = place.width - padding.left - padding.right;
            let height = place.height - padding.top - padding.bottom;
            let table =
                container(list::view(app, explorer, look, width, Some(height))).padding(padding);
            let below = list::below(app, explorer, look, below_the_table(look, plan));
            layers = layers.push(stack![page::table(look, place, table.into()), below]);
        }
        _ if dial => {
            layers = layers.push(start::circle(app, look, plan));
        }
        _ => layers = layers.push(Space::new()),
    }
    layers = layers.push(unrolling(app, look, plan));
    layers = layers.push(corners::view(app, look, plan, !dial));
    layers = layers.push(the_page(app, look, plan));
    layers = layers.push(corners::bin_corner(app, look, plan));
    layers = layers.push(where_to::view(app, look, plan));
    layers.into()
}

/// Under the table of the lists: from its foot to the bottom of the window, and to
/// the bin (list.png: 32 pixels under the table, 162 to the left of the bin).
fn below_the_table(look: &Look, plan: &Plan) -> Rectangle {
    let q = look.typo.scale / if plan.form == Form::Wide { 1.25 } else { 1.0 };
    let table = plan.table;
    let (gap, right) = match plan.form {
        Form::Wide => (32.0 * q, plan.corners.bin.x - 162.0 * q),
        Form::Stacked => (20.0 * q, table.x + table.width),
        Form::Short | Form::Narrow => (16.0 * q, plan.corners.bin.x - 62.0 * q),
    };
    let top = table.y + table.height + gap;
    let bottom = plan.corners.zone.y + plan.corners.zone.height;
    Rectangle::new(
        Point::new(table.x, top),
        Size::new(
            (right.min(table.x + table.width) - table.x).max(0.0),
            (bottom - top).max(0.0),
        ),
    )
}

/// The crown that becomes a rail and the band that becomes a ruler, between the
/// circle and a list. Always a layer, so that the ones after it keep their rank.
fn unrolling<'a>(app: &App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let Some(unrolling) = app.unrolling else {
        return unroll::none();
    };
    let ends = match &app.screen {
        Screen::Ready(explorer) if !plan.narrow && plan.circle_fits => {
            let here = explorer.tree().node(explorer.folder()).size;
            let band = circle::band(app, explorer, here, 0);
            let total = band.as_ref().map_or(1, |band| band.total.max(1)) as f32;
            let (here, used) = band.as_ref().map_or((0.0, 0.0), |band| {
                (
                    band.here as f32 / total,
                    band.used.unwrap_or(band.here) as f32 / total,
                )
            });
            let zone = below_the_table(look, plan);
            let kind = page_type(app, look);
            let u = look.px(kind.item.0 / 20.0);
            let ruler = band.is_some().then_some(Rectangle::new(
                Point::new(zone.x, zone.y + look.px(kind.small.1) + 27.0 * u),
                Size::new(zone.width, (70.0 * u).round()),
            ));
            let bar_bottom = plan.top.search.y + plan.top.search.height;
            let cover = if plan.form == Form::Stacked {
                Rectangle::new(
                    Point::new(0.0, bar_bottom + 4.0),
                    Size::new(
                        plan.window.width,
                        (plan.side.y - bar_bottom - 12.0).max(0.0),
                    ),
                )
            } else {
                Rectangle::new(
                    Point::new(0.0, bar_bottom + 4.0),
                    Size::new(
                        (plan.side.x - 12.0).max(0.0),
                        (plan.window.height - bar_bottom - 4.0).max(0.0),
                    ),
                )
            };
            let keys = key_list(app, plan);
            let mut icons = ["again"; 8];
            for (icon, key) in icons.iter_mut().zip(&keys) {
                *icon = key.icon;
            }
            let view = keys
                .iter()
                .position(|key| key.face == Face::View)
                .unwrap_or(3);
            Some(unroll::Ends {
                crown: crown::places(look, plan.circle, plan.radius, plan.keys),
                rail: crown::places(look, plan.circle, plan.radius, plan.list_keys),
                view,
                icons,
                centre: plan.circle,
                unit: plan.unit,
                ruler,
                here,
                used,
                cover,
                ground: metal::ground(
                    look.tones,
                    plan.window,
                    plan.circle,
                    plan.radius + 356.0 * look.typo.scale / 1.25,
                ),
                window: Rectangle::with_size(plan.window),
            })
        }
        _ => None,
    };
    unroll::Unroll {
        number: unrolling.number,
        to_list: unrolling.to_list,
        ends,
        tones: look.tones,
        look: *look,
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
pub(super) fn icon_of(message: &Message) -> Option<&'static str> {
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
        Message::TakeOut(_) => "cross",
        Message::Uninstall(_) | Message::ToTheBin(_) | Message::AskToMove => "bin",
        _ => return None,
    })
}

/// The page, with what it holds for the side that is open.
fn the_page<'a>(app: &'a App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let at = plan.side;
    let lines = corners::lines_for_the_page(app, look, plan);
    let mut room = at;
    if lines.is_some() {
        room.height -= look.px(12.0).round() * 1.3 + look.px(10.0) + look.px(8.0);
    }
    let (content, mut foot) = side(app, look, plan, room, true);
    let content = match lines {
        Some(lines) => column![lines, content].spacing(look.px(8.0)).into(),
        None => content,
    };
    if plan.corners.waiting_key.is_none()
        && let Some((label, icon, message)) = corners::waiting_in_foot(app)
        && let Some(last) = foot.rows.last_mut()
    {
        last.push(page::Command::second(label, icon, message));
    }
    let page = page::view(look, plan, at, content, foot);
    // The mark of the leader on the edge of the page, at the sentence about growth, or
    // on its top when it is under the dial (main.png: 6 by 52, half.png: 44 by 5).
    match circle::leader_on_the_page(app, look, plan) {
        Some(leader) => {
            let tones = look.tones;
            let color = if leader.grown {
                tones.growth
            } else {
                mix(tones.soft, tones.plate, 0.2)
            };
            let k = plan.unit;
            let (size, at) = if leader.under {
                let size = Size::new(44.0 * k.max(0.8), 5.0);
                (
                    size,
                    Point::new(leader.to.x - size.width / 2.0, leader.to.y - 2.5),
                )
            } else {
                let size = Size::new(6.0, 52.0 * k.max(0.8));
                (
                    size,
                    Point::new(leader.to.x - 3.0, leader.to.y - size.height / 2.0),
                )
            };
            let mark = container(Space::new())
                .width(size.width)
                .height(size.height)
                .style(move |_theme| container::background(color).border(border::rounded(2.0)));
            stack![page, pin(mark).x(at.x).y(at.y)].into()
        }
        None => page,
    }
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
    // The list keeps three lines: the bar, the row of keys, the links and the gaps
    // between them take the rest.
    let others = 2.0 * NARROW_MARGIN + 3.0 * line + look.px(190.0 + 26.0 * state_lines);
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

/// What the page at `at` holds, and the commands of its foot when `in_foot`.
fn side<'a>(
    app: &'a App,
    look: &Look,
    plan: &Plan,
    at: Rectangle,
    in_foot: bool,
) -> (Element<'a, Message>, page::Foot) {
    let inner = page::inner(look, plan, at, &page::Foot::default());
    let kind = page::sizes(look, plan.form);
    let width = inner.width;
    let size = inner;
    let only = |element| (element, page::Foot::default());
    match (&app.side, &app.screen) {
        (Side::Waiting(_) | Side::Bin(_), _) => waiting::view(app, look, &kind, width),
        (Side::About, Screen::Ready(explorer)) => {
            about::view(app, explorer, look, plan, at, in_foot)
        }
        (Side::Rest, Screen::Ready(explorer)) if let Some(rest) = explorer.rest() => {
            only(rest::view(explorer, rest, look, &kind, width))
        }
        (Side::Caches(line), Screen::Ready(explorer)) => {
            caches::view(app, explorer, look, &kind, width, *line)
        }
        (Side::NotRead(line), Screen::Ready(explorer)) => {
            not_read::view(app, explorer, look, &kind, width, *line)
        }
        (Side::Copies(line), Screen::Ready(explorer)) => {
            copies::view(app, explorer, look, &kind, size, *line)
        }
        (Side::Basket(basket), _) => only(basket::view(app, basket, look, &kind, size)),
        _ => start::view(app, look, &kind, width, plan.circle_fits),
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
    let about_of = |size: Size| side(app, look, plan, Rectangle::with_size(size), false).0;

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
                let padding = table_padding(app, look);
                let inner = width - 12.0 - padding.left - padding.right;
                let table =
                    container(list::view(app, explorer, look, inner, None)).padding(padding);
                let table = page::table_in_place(look, table.into());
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
                    .push(aligned(table, look.px(8.0)).height(Length::Fill))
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

/// A message on a card of the page's colour, with a bar of its colour at the left: the
/// accent for news, the colour of errors for what failed (details.png "Les messages").
fn toast<'a>(look: &Look, notice: &Notice, width: f32) -> Element<'a, Message> {
    let look = *look;
    let tones = look.tones;
    let edge = if notice.is_error {
        look.text_in(look.error)
    } else {
        tones.accent
    };
    let icon = if notice.is_error {
        "warn"
    } else if notice.can_undo {
        "bin"
    } else {
        "tick"
    };
    let (title, line) = notice_parts(&notice.text);
    let button = if notice.can_undo {
        controls::button(
            &look,
            Some("undo"),
            t("undo"),
            13.6,
            controls::Plate::Second,
            Some(Message::Undo),
        )
    } else {
        controls::button(
            &look,
            Some("cross"),
            t("dismiss"),
            13.6,
            controls::Plate::Second,
            Some(Message::DismissNotice),
        )
    }
    .height(look.px(35.2));
    let texts = column![controls::bold(&look, title, 13.6, tones.ink).width(width)]
        .push(line.map(|line| words(&look, line, 12.0, tones.soft).width(width)))
        .spacing(look.px(2.0));
    let content = row![
        space().width(look.px(5.0 + 14.0)),
        crate::ui::icons::view(icon, look.px(22.0), look.px(1.7), edge),
        space().width(look.px(14.0)),
        texts,
        space().width(look.px(18.0)),
        button,
        space().width(look.px(14.0)),
    ]
    .align_y(Vertical::Center);
    Press::new(content, move |frame: &mut Frame, status| {
        use iced::widget::canvas::Stroke;
        let size = Size::new(frame.width() - 2.0, frame.height() - 2.0);
        let radius = border::radius(look.px(10.0));
        let shape = Path::rounded_rectangle(Point::new(1.0, 1.0), size, radius);
        frame.fill(
            &shape,
            mix(tones.surface, tones.raised, 0.35 + 0.3 * status.hover),
        );
        let bar = Path::rounded_rectangle(
            Point::new(1.0, 1.0),
            Size::new(look.px(5.0), frame.height() - 2.0),
            border::radius(look.px(2.5)),
        );
        frame.fill(&bar, edge);
        let line = if status.focused {
            Stroke::default().with_color(tones.ink).with_width(3.0)
        } else {
            Stroke::default()
                .with_color(mix(tones.line, tones.ink, 0.15))
                .with_width(1.5)
        };
        frame.stroke(&shape, line);
    })
    .on_press(Message::DismissNotice)
    .padding(Padding::from([look.px(12.0), 0.0]))
    .into()
}
