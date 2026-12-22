//! What the window shows. One file per part of the design; this one puts them
//! together.

mod about;
mod basket;
mod bin;
mod caches;
mod circle;
pub mod list;
pub mod not_read;
pub mod preferences;
mod start;

use crate::NAME;
use crate::app::explorer::{Explorer, Stage};
use crate::app::{App, Message, Notice, Screen, Side};
use crate::i18n::{t, t_with};
use crate::ui::controls::{self, bold, link, link_in, links, words};
use crate::ui::look::mix;
use crate::ui::{Look, Plan, Press};
use crate::wording;
use colony_ui::is_dyslexia_font;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{Frame, Path};
use iced::widget::{Space, column, container, pin, row, space, stack};
use iced::{Element, Length, Padding, Point, Size, border};
use std::path::Path as FilePath;

/// The height of a line of the lists on the right: two texts.
pub fn side_line_height(look: &Look) -> f32 {
    look.px(31.0 + 15.0 * f32::from(look.detail_lines)).round()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let wide_side = !matches!(app.side, Side::About);
    let look = Look::current(app.window);
    let plan = Plan::new(app.window, &look, wide_side);

    let page = if app.preferences_open {
        preferences::view(app, &look)
    } else if plan.narrow {
        one_column(app, &look, &plan)
    } else {
        as_designed(app, &look, &plan)
    };
    let toast = app.notice.as_ref().map(|notice| {
        container(toast(&look, notice))
            .padding(look.px(20.0))
            .width(Length::Fill)
            .align_x(Horizontal::Center)
            .align_bottom(Length::Fill)
    });
    stack![page].push(toast).into()
}

fn name(app: &App, look: &Look) -> Element<'static, Message> {
    controls::name(look, NAME, app.preferences_open, Message::TogglePreferences).into()
}

/// The window of the design.
fn as_designed<'a>(app: &'a App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let zoom = look.zoom.min(1.5);
    let margin = plan.actions.x;
    let mut layers = stack![];

    match &app.screen {
        Screen::Ready(explorer) if plan.circle_fits && explorer.stage == Stage::Circle => {
            layers = layers.push(circle::of_folder(app, explorer, look, plan));
        }
        Screen::Ready(explorer) => {
            let table = container(list::view(app, explorer, look, plan.table.width))
                .width(plan.table.width)
                .height(plan.table.height);
            layers = layers.push(pin(table).x(plan.table.x).y(plan.table.y));
        }
        _ if plan.circle_fits => layers = layers.push(start::circle(app, look, plan)),
        _ => {}
    }

    // Large letters or a low window leave no room for the drawing.
    let is_low = plan.side.height / look.typo.scale < 380.0;
    // The bottom of the drawing is 50 pixels above the bottom of the design.
    let bin_height = look.px(53.0) + 2.0 * look.px(8.0);
    let bin_y = plan.window.height - 50.0 * zoom + look.px(8.0) - bin_height;
    // Before an analysis, only a bin that holds something matters.
    let has_bin = matches!(app.side, Side::About)
        && (matches!(app.screen, Screen::Ready(_)) || !app.bin.is_empty());
    let (bin, bin_y) = match (has_bin, is_low) {
        (false, _) => (None, bin_y),
        (true, false) => (Some(bin_corner(app, look)), bin_y),
        (true, true) => (Some(bin_link(app, look)), plan.actions.y - look.px(10.0)),
    };
    let side_height = if bin.is_some() {
        bin_y - plan.side.y - 3.0
    } else {
        plan.side.height
    };
    let side = container(side(app, look, Size::new(plan.side.width, side_height)))
        .width(plan.side.width)
        .height(side_height);
    layers = layers.push(pin(side).x(plan.side.x).y(plan.side.y));
    if let Some(bin) = bin {
        // Aligned with the texts above, as far to the right as the design.
        let width = if is_dyslexia_font() || is_low {
            plan.side.width
        } else {
            look.px(280.0).min(plan.side.width)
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
        let y = 25.0 * zoom + look.px(34.0);
        let room = if explorer.stage == Stage::Circle && plan.circle_fits {
            plan.left_of_circle(y + look.px(50.0))
        } else {
            plan.table.width
        };
        let state = container(state(app, explorer, look, room)).width(room);
        layers = layers.push(pin(state).x(margin).y(y));
        let actions = actions(explorer, look, plan);
        // Lower than its place in the plan by the margin of the words.
        layers = layers.push(
            pin(actions)
                .x(margin - look.px(3.0))
                .y(plan.actions.y - look.px(10.0)),
        );
    }
    layers.into()
}

/// A narrow window: the list, then the explanation under it. The lists of the
/// right side take the whole window.
fn one_column<'a>(app: &'a App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let margin = 16.0;
    let width = plan.window.width - 2.0 * margin;
    let head = row![
        name(app, look),
        space().width(Length::Fill),
        bin_link(app, look),
    ]
    .align_y(Vertical::Center);

    let body: Element<'a, Message> = match (&app.screen, &app.side) {
        (Screen::Ready(explorer), Side::About) => {
            // The explanation scrolls: a short window keeps the list.
            let about = (plan.window.height * 0.42).min(look.px(250.0));
            column![
                state(app, explorer, look, width),
                container(list::view(app, explorer, look, width)).height(Length::Fill),
                actions(explorer, look, plan),
                rule(look),
                container(side(app, look, Size::new(width, about))).height(about),
            ]
            .spacing(look.px(8.0))
            .into()
        }
        _ => side(app, look, Size::new(width, plan.window.height)),
    };
    column![head, container(body).height(Length::Fill)]
        .spacing(look.px(8.0))
        .padding(margin)
        .into()
}

fn rule<'a>(look: &Look) -> Element<'a, Message> {
    let line = look.line;
    container(Space::new())
        .width(Length::Fill)
        .height(1)
        .style(move |_theme| container::background(line))
        .into()
}

fn side<'a>(app: &'a App, look: &Look, size: Size) -> Element<'a, Message> {
    let width = size.width;
    match (&app.side, &app.screen) {
        (Side::Bin(line), _) => bin::view(app, look, width, *line),
        (Side::About, Screen::Ready(explorer)) => about::view(app, explorer, look, size),
        (Side::Caches(line), Screen::Ready(explorer)) => {
            caches::view(app, explorer, look, width, *line)
        }
        (Side::NotRead(line), Screen::Ready(explorer)) => {
            not_read::view(app, explorer, look, width, *line)
        }
        (Side::Basket(basket), _) => basket::view(basket, look),
        _ => start::view(app, look, width),
    }
}

/// The folder on screen and when it was analysed, under the name.
fn state<'a>(app: &App, explorer: &Explorer, look: &Look, width: f32) -> Element<'a, Message> {
    let report = explorer.report();
    let unread = report.scan.unreadable.len() + explorer.not_entered().len();
    let date = wording::day(report.date, app.now);
    let time = wording::clock(report.date);
    let key = if date == t("today") {
        "analysed_today"
    } else {
        "analysed"
    };
    let when = t_with(key, &[("day", &date), ("time", &time)]);
    let mut lines = column![words(look, when, 12.0, look.faint)].spacing(look.px(2.0));
    if explorer.folder() != explorer.tree().root() {
        let path = short_path(app, &explorer.tree().path(explorer.folder()));
        lines = lines.push(controls::one_line(
            look, &path, 12.0, look.muted, width, false,
        ));
    }
    if unread > 0 {
        let text = wording::count("not_read", unread as u64);
        lines = lines.push(
            container(link_in(
                look,
                text,
                look.text_in(look.grown),
                Some(Message::ShowNotRead),
            ))
            .padding(Padding::ZERO.left(0.0)),
        );
    }
    lines.into()
}

/// A path with `~` for the home folder, as people write it.
fn short_path(app: &App, path: &FilePath) -> String {
    let home = app.places.as_ref().map(|places| places.home.as_path());
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => FilePath::new("~").join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}

/// How the folder of an analysis is called: the home folder has a name of its
/// own.
fn folder_name(app: &App, path: &FilePath) -> String {
    let is_home = app
        .places
        .as_ref()
        .is_some_and(|places| places.home == path);
    if is_home {
        t("home_folder").to_string()
    } else {
        path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }
}

/// The quiet line at the bottom left.
fn actions<'a>(explorer: &Explorer, look: &Look, plan: &Plan) -> Element<'a, Message> {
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
    all.push(("analyse_again", Message::AnalyseAgain, false));
    links(
        look,
        all.into_iter().map(|(key, message, is_on)| {
            // What is on screen is not a way to somewhere.
            if is_on {
                container(words(look, t(key), 12.0, look.heading))
                    .padding(Padding::from([look.px(5.0), look.px(3.0)]))
                    .into()
            } else {
                link(look, t(key), Some(message)).into()
            }
        }),
    )
}

/// The bin as a few words, where the drawing has no room.
fn bin_link<'a>(app: &App, look: &Look) -> Element<'a, Message> {
    let text = if app.bin.is_empty() {
        t("bin").to_string()
    } else {
        let size = wording::size(bin_size(app));
        t_with("bin_short", &[("size", &size)])
    };
    link(look, text, Some(Message::ShowBin)).into()
}

fn bin_size(app: &App) -> u64 {
    app.bin.iter().map(|entry| entry.size).sum()
}

fn bin_corner<'a>(app: &App, look: &Look) -> Element<'a, Message> {
    let size = bin_size(app);
    let detail = if app.bin.is_empty() {
        t("bin_empty").to_string()
    } else {
        t_with("bin_holds", &[("size", &wording::size(size))])
    };
    // 50 GiB fill the drawing. Below, a small amount can still be seen.
    let level = if app.bin.is_empty() {
        0.0
    } else {
        (size as f32 / (50.0 * 1024.0 * 1024.0 * 1024.0))
            .sqrt()
            .clamp(0.08, 1.0)
    };
    controls::bin(look, t("bin"), detail, level, Message::ShowBin).into()
}

/// The title of a list on the right, with the way back.
fn side_title<'a>(look: &Look, title: &str, width: f32) -> Element<'a, Message> {
    let close = link(look, t("close"), Some(Message::CloseSide));
    let title = bold(look, title, 22.0, look.heading).width(width - look.px(70.0));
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

fn toast<'a>(look: &Look, notice: &Notice) -> Element<'a, Message> {
    let look = *look;
    let edge = if notice.is_error {
        look.text_in(look.error)
    } else {
        look.accent
    };
    let content = row![
        container(words(&look, notice.text.clone(), 13.0, look.heading)).max_width(look.px(620.0)),
        words(&look, t("dismiss"), 12.0, look.muted),
    ]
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
