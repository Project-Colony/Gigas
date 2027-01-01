//! What stands around the dial: when it was analysed and what follows from it (top
//! left), what could not be read (bottom left), the disk (top right), the bin and what
//! waits beside it (bottom right).

use super::{not_read, start_name};
use crate::app::explorer::Explorer;
use crate::app::{App, Message, Screen, Side};
use crate::i18n::{t, t_with};
use crate::ui::controls::{
    Plate, bold, button, double_key, double_key_width, link_in, plate_ring, words,
};
use crate::ui::metal::{self, BinState};
use crate::ui::plan::{Corners, Form};
use crate::ui::press::Status;
use crate::ui::{Look, Plan, Press, icons};
use crate::wording;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{self, Frame};
use iced::widget::{Space, column, container, pin, row, stack, text};
use iced::{Element, Length, Point, Rectangle, Size, alignment};

/// What the corners say about an analysis.
pub struct Lines {
    /// When it was analysed.
    pub when: String,
    /// The hour, when it was analysed today: half and short windows say only that.
    pub today_at: Option<String>,
    /// Under it: reading again, changes, the other analysis.
    pub top: Vec<(String, Message)>,
    /// Why a disk does not add up.
    pub rest: Option<(String, Message)>,
    /// Folders that could not be read (a warning), or that were left out.
    pub unread: Option<(String, bool, Message)>,
    pub unread_count: u64,
}

pub fn lines(app: &App, explorer: &Explorer) -> Lines {
    let report = explorer.report();
    let date = wording::day(report.date, app.now);
    let time = wording::clock(report.date);
    let key = match (explorer.is_partial(), date == t("today")) {
        (true, _) => "stopped_at",
        (_, true) => "analysed_today",
        _ => "analysed",
    };
    let mut top = Vec::new();
    if let Some(again) = &app.again {
        let text = if again.progress.size == 0 {
            t("stop_again").to_string()
        } else {
            let size = wording::size(again.progress.size);
            t_with("stop_again_at", &[("size", &size)])
        };
        top.push((text, Message::StopAgain));
    } else {
        let outdated = explorer.outdated().len() as u64;
        if outdated > 0 {
            top.push((
                wording::count("read_changed", outdated),
                Message::ReadChangedAgain,
            ));
        }
    }
    if let Some(other) = app.other() {
        let place = start_name(app, &other.report().request.root);
        top.push((t_with("back_to", &[("place", &place)]), Message::GoToOther));
    }
    let closed = report.scan.unreadable.len() as u64;
    let (unread, unread_count) = if closed > 0 {
        (
            Some((
                wording::count("closed_folders", closed),
                true,
                Message::ShowNotRead,
            )),
            closed,
        )
    } else {
        let left = not_read::count(explorer) as u64;
        let line = (left > 0).then(|| {
            (
                wording::count("not_read", left),
                false,
                Message::ShowNotRead,
            )
        });
        (line, left)
    };
    Lines {
        when: t_with(key, &[("day", &date), ("time", &time)]),
        today_at: (key == "analysed_today").then_some(time),
        top,
        rest: explorer
            .rest()
            .is_some()
            .then(|| (t("rest_title").to_string(), Message::ShowRest)),
        unread,
        unread_count,
    }
}

/// `under_list`: a list takes the place of the dial, and the lines about the analysis
/// go under it, with the list (`list::below`).
pub fn view<'a>(app: &'a App, look: &Look, plan: &Plan, under_list: bool) -> Element<'a, Message> {
    let mut layers = stack![Space::new()];
    if let Screen::Ready(explorer) = &app.screen {
        if under_list {
            // A list takes the place of the dial: what it says goes under the list.
            return layers.width(Length::Fill).height(Length::Fill).into();
        }
        let lines = lines(app, explorer);
        let (key, ..) = disk_key_of(app, look, plan);
        layers = layers.push(top_left(look, plan, &lines, key));
        layers = layers.push(bottom_left(look, plan, lines, key));
    }
    layers = layers.push(disk_key(app, look, plan));
    layers.width(Length::Fill).height(Length::Fill).into()
}

/// The bin and what waits beside it: last for the keyboard, after the page.
pub fn bin_corner<'a>(app: &'a App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let corners = plan.corners;
    let mut layers = stack![Space::new()];
    if app.carried.is_none() {
        layers = layers.push(bin(app, look, &corners));
    }
    if let Some(at) = corners.waiting_key {
        layers = layers.push(waiting_key(app, look, at, corners.small));
    }
    layers.width(Length::Fill).height(Length::Fill).into()
}

/// The width the top left corner has before the housing of the keys.
fn corner_width(look: &Look, plan: &Plan) -> f32 {
    let s = look.typo.scale;
    match plan.form {
        Form::Wide => 196.0 * s / 1.25,
        Form::Stacked => 150.0 * s,
        Form::Short | Form::Narrow => 260.0 * s,
    }
}

/// The lines under the time, where the corner has no room for them: at the head of
/// the page in the stacked and short forms.
pub fn lines_for_the_page<'a>(app: &App, look: &Look, plan: &Plan) -> Option<Element<'a, Message>> {
    let Screen::Ready(explorer) = &app.screen else {
        return None;
    };
    // Beside the dial of the wide form they are in its corner; under a list they go
    // to the page as in the other forms.
    let is_list = explorer.stage != crate::app::explorer::Stage::Circle;
    if plan.form == Form::Wide && !is_list || plan.narrow {
        return None;
    }
    let lines = lines(app, explorer);
    if lines.top.is_empty() {
        return None;
    }
    let all = lines
        .top
        .into_iter()
        .map(|(words_of, message)| link_in(look, words_of, look.tones.ink, Some(message)).into());
    Some(crate::ui::controls::links(look, all))
}

/// `key`: where the disk key is; the corner stays clear of it.
fn top_left<'a>(look: &Look, plan: &Plan, lines: &Lines, key: Rectangle) -> Element<'a, Message> {
    let width = corner_width(look, plan).min(key.x - plan.corners.zone.x - look.px(16.0));
    let lines = &Lines {
        top: if plan.form == Form::Wide {
            lines.top.clone()
        } else {
            Vec::new()
        },
        // "Analysé / à 13 h 00" in half.png, "à 13 h 00" in short.png.
        when: match (plan.form, &lines.today_at) {
            (Form::Stacked, Some(time)) => t_with("analysed_at", &[("time", time)]),
            (Form::Short, Some(time)) => t_with("at_time", &[("time", time)]),
            _ => lines.when.clone(),
        },
        today_at: lines.today_at.clone(),
        rest: None,
        unread: None,
        unread_count: 0,
    };
    // main.png's 18 px at the scale 1.25 it was drawn with, or the 15 px of half.png
    // and short.png, drawn at 1.
    let size = if plan.corners.small { 15.0 } else { 14.4 };
    let icon = look.px(if plan.corners.small { 21.0 } else { 18.4 });
    let gap = icon + look.px(7.0);
    let look_copy = *look;
    let clock = Press::new(Space::new(), move |frame: &mut Frame, _| {
        let at = Point::new(icon / 2.0, look_copy.px(size) * 0.7);
        icons::draw(
            frame,
            "later",
            at,
            icon,
            look_copy.px(1.5),
            look_copy.tones.soft,
        );
    })
    .tab_stop(false)
    .width(gap)
    .height(icon * 1.4);
    // main.png, half.png and short.png write the hour on a line of its own, brighter.
    let split = lines.today_at.as_ref().and_then(|time| {
        let hour = t_with("at_time", &[("time", time)]);
        let head = lines
            .when
            .strip_suffix(hour.as_str())?
            .trim_end()
            .to_string();
        Some((head, hour))
    });
    let (head, hour) = split.map_or((lines.when.clone(), None), |(head, hour)| {
        (head, Some(hour))
    });
    let when = column![]
        .push(
            (!head.is_empty()).then(|| words(look, head, size, look.tones.soft).width(width - gap)),
        )
        .push(hour.map(|hour| bold(look, hour, size, look.tones.ink).width(width - gap)));
    let mut block = column![row![clock, when]].spacing(look.px(4.0));
    for (words_of, message) in &lines.top {
        let link = link_in(
            look,
            words_of.clone(),
            look.tones.ink,
            Some(message.clone()),
        );
        block = block.push(row![Space::new().width(gap - look.px(3.0)), link]);
    }
    pin(container(block).width(width + look.px(8.0)))
        .x(plan.corners.zone.x)
        .y(plan.corners.zone.y)
        .into()
}

fn bottom_left<'a>(look: &Look, plan: &Plan, lines: Lines, key: Rectangle) -> Element<'a, Message> {
    let zone = plan.corners.zone;
    let small = plan.corners.small;
    let s = look.typo.scale;
    let width = corner_width(look, plan).min(key.x - zone.x - look.px(16.0));
    let mut block = column![].spacing(look.px(6.0));
    if let Some((words_of, message)) = lines.rest {
        block = block.push(link_in(look, words_of, look.tones.soft, Some(message)));
    }
    if let Some((words_of, warns, message)) = lines.unread {
        if plan.form == Form::Short {
            let label = if warns {
                wording::count("unreadable_short", lines.unread_count)
            } else {
                words_of
            };
            let press = button(
                look,
                Some(if warns { "warn" } else { "count" }),
                label,
                15.0,
                Plate::Second,
                Some(message),
            )
            .height(36.0 * s);
            block = block.push(press);
        } else {
            let size = if small { 15.0 } else { 14.4 };
            let icon = look.px(if small { 21.0 } else { 18.4 });
            let gap = icon + look.px(7.0);
            let look_copy = *look;
            let sign = Press::new(Space::new(), move |frame: &mut Frame, _| {
                let at = Point::new(icon / 2.0, look_copy.px(size) * 0.7);
                let color = if warns {
                    look_copy.tones.growth
                } else {
                    look_copy.tones.soft
                };
                icons::draw(
                    frame,
                    if warns { "warn" } else { "uncount" },
                    at,
                    icon,
                    look_copy.px(1.5),
                    color,
                );
            })
            .tab_stop(false)
            .width(gap)
            .height(icon * 1.4);
            let color = if warns {
                look.tones.ink
            } else {
                look.tones.soft
            };
            let font = if warns {
                look.typo.bold
            } else {
                look.typo.regular
            };
            let told = words(look, words_of, size, color)
                .font(font)
                .width(width * 0.82 - gap);
            let see = button(
                look,
                Some("right"),
                t("see"),
                size * 0.95,
                Plate::Second,
                Some(message),
            )
            .height(look.px(if small { 36.0 } else { 38.4 }));
            block = block.push(row![sign, told]).push(see);
        }
    }
    let block = container(block)
        .width(width + look.px(8.0))
        .height(zone.height)
        .align_y(Vertical::Bottom);
    pin(block).x(zone.x).y(zone.y).into()
}

/// The disk of the analysis, which opens the choice of what to look at.
/// Where the disk key is, and its two lines.
fn disk_key_of(app: &App, look: &Look, plan: &Plan) -> (Rectangle, String, String) {
    let corners = &plan.corners;
    let at = corners.disk_key;
    let place = match &app.screen {
        Screen::Ready(explorer) => Some(explorer.report().request.root.clone()),
        _ => app.places.as_ref().map(|places| places.home.clone()),
    };
    let disk = place.as_deref().and_then(|place| app.disk_holding(place));
    let (title, detail) = match disk {
        Some(disk) => {
            let title = if disk.root == std::path::Path::new("/") {
                t("system_disk").to_string()
            } else {
                wording::visible(disk.root.file_name().unwrap_or(disk.root.as_os_str()))
            };
            let detail = disk.space.map_or_else(
                || disk.format.clone(),
                |space| {
                    if corners.waiting_key.is_none() {
                        t_with("disk_free_of", &[("free", &wording::size(space.free))])
                    } else {
                        // "654 Gio sur 930": the unit once when both have it.
                        let (used, unit) = wording::amount(space.used);
                        let (total, total_unit) = wording::amount(space.total);
                        let used = format!("{used}\u{a0}{unit}");
                        let total = if unit == total_unit {
                            total
                        } else {
                            format!("{total}\u{a0}{total_unit}")
                        };
                        t_with("used_of", &[("used", &used), ("total", &total)])
                    }
                },
            );
            (title, detail)
        }
        None => (t("this_computer").to_string(), t("all_disks").to_string()),
    };
    // Wider words (the dyslexia font) widen the key to its left, as long as it stays
    // beside the rim; past that they are cut.
    let needed = double_key_width(look, &title, &detail, corners.small);
    let mut at = at;
    while at.width < needed.min(at.width * 1.4) {
        let wider = Rectangle {
            x: at.x - 2.0,
            width: at.width + 2.0,
            ..at
        };
        if !crate::ui::plan::beside(wider, plan.circle, plan.radius + 2.0) {
            break;
        }
        at = wider;
    }
    (at, title, detail)
}

fn disk_key<'a>(app: &App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let (at, title, detail) = disk_key_of(app, look, plan);
    let corners = &plan.corners;
    let open = !app.is_asking() && !matches!(app.screen, Screen::Reading(_));
    let key = double_key(
        look,
        "drive",
        title,
        detail,
        "down",
        at.size(),
        corners.small,
        app.choosing,
        open.then_some(Message::ChooseWhere(!app.choosing)),
    );
    pin(key).x(at.x).y(at.y).into()
}

/// What the bin's window says.
pub fn bin_words(app: &App) -> (String, bool) {
    if app.bin.items.is_empty() {
        (t("bin_empty").to_string(), true)
    } else {
        (wording::size(app.bin.size()), false)
    }
}

/// Where the picture of the bin goes: 210 by 300 times its size, its lid 118 from
/// its top and its middle 90 from its left.
pub fn bin_picture(corners: &Corners) -> Rectangle {
    let k = corners.bin_size;
    Rectangle::new(
        Point::new(corners.bin.x - 90.0 * k, corners.bin.y - 118.0 * k),
        Size::new(210.0 * k, 300.0 * k),
    )
}

/// The bin of the corner: a turned vessel whose window tells what it holds.
fn bin<'a>(app: &App, look: &Look, corners: &Corners) -> Element<'a, Message> {
    let k = corners.bin_size;
    let picture = bin_picture(corners);
    let width = (230.0 * k).max(look.px(140.0));
    let bounds = Rectangle::new(
        Point::new(corners.bin.x - width / 2.0, corners.bin.y - 4.0 * k),
        Size::new(width, 0.0),
    );
    let (value, empty) = bin_words(app);
    let off = app.is_asking();
    // What is ticked falls into it along the lane of the dial: its lid is up.
    let ticked = match (&app.side, &app.screen) {
        (Side::Caches(_), Screen::Ready(explorer)) => explorer.ticked_gain(),
        _ => 0,
    };
    let opens = ticked > 0;
    let short = corners.waiting_key.is_none();
    // main.png's 19 and 16 px at its scale 1.25; half.png 17 and 15, short.png 15.
    let (title_size, more_size) = if short {
        (15.0, 15.0)
    } else if corners.small {
        (17.0, 15.0)
    } else {
        (15.2, 12.8)
    };
    // What is ticked is told under it, as go.png: "+ 95 Gio cochés".
    let (title, more) = if opens {
        let title = t_with("bin_ticked", &[("size", &wording::size(ticked))]);
        (title, t("bin_nothing_moved_yet"))
    } else if app.bin.items.is_empty() {
        (t("bin").to_string(), t("bin_nothing_back"))
    } else {
        (t("bin").to_string(), t("bin_can_come_back"))
    };
    let mut labels = column![
        Space::new().height(176.0 * k),
        text(title)
            .size(look.px(title_size).round())
            .font(look.typo.bold)
            .color(look.tones.ink),
    ]
    .align_x(alignment::Horizontal::Center);
    if !short {
        labels = labels.push(
            text(more)
                .size(look.px(more_size).round())
                .font(look.typo.regular)
                .color(look.tones.soft),
        );
    }
    let look = *look;
    let window_at = Point::new(
        corners.bin.x - bounds.x,
        corners.bin.y + 91.0 * k - bounds.y,
    );
    let size = if k > 0.8 { 21.0 * k / 0.97 } else { 26.8 * k };
    let press = Press::new(labels, move |frame: &mut Frame, status: Status| {
        let t = &look.tones;
        frame.fill_text(canvas::Text {
            content: value.clone(),
            position: window_at,
            color: if empty { t.soft } else { t.accent },
            size: iced::Pixels(size.round()),
            font: look.typo.bold,
            align_x: iced::widget::text::Alignment::Center,
            align_y: alignment::Vertical::Center,
            ..canvas::Text::default()
        });
        if status.focused {
            plate_ring(frame, &look, 10.0);
        }
    })
    .under(move |renderer, shown, status| {
        // Painted in the plan's place; the window may have moved the bin (an error
        // takes a band at the top).
        let picture = picture + (shown.position() - bounds.position());
        let flat = look.strong;
        let scale = metal::scale();
        let state = if off {
            BinState::Off
        } else if opens {
            BinState::Open
        } else {
            BinState::Rest
        };
        let rest = metal::bin(look.tones, flat, k, state, empty, scale);
        let opacity = if off { 0.55 } else { 1.0 };
        metal::show(renderer, &rest, picture, opacity);
        if !off && status.hover > 0.0 {
            let hover = metal::bin(look.tones, flat, k, BinState::Hover, empty, scale);
            metal::show(renderer, &hover, picture, status.hover);
        }
    })
    .on_press_maybe((!off).then_some(Message::ShowBin))
    .align(Horizontal::Center, Vertical::Top)
    .width(width);
    pin(press).x(bounds.x).y(bounds.y).into()
}

fn waiting_key<'a>(app: &App, look: &Look, at: Rectangle, small: bool) -> Element<'a, Message> {
    let count = app.waiting.items().len() as u64;
    if count == 0 {
        return Space::new().into();
    }
    let key = double_key(
        look,
        "later",
        wording::count("waiting_short", count),
        t_with(
            "set_aside_size",
            &[("size", &wording::size(app.waiting.gain))],
        ),
        "right",
        at.size(),
        small,
        matches!(app.side, Side::Waiting(_) | Side::Bin(_)),
        Some(Message::ShowBin),
    );
    pin(key).x(at.x).y(at.y).into()
}

/// What waits, as a button of the foot of the page when the corner has no room
/// for it (the short form).
pub fn waiting_in_foot(app: &App) -> Option<(String, Option<&'static str>, Message)> {
    let count = app.waiting.items().len() as u64;
    (count > 0).then(|| {
        (
            wording::count("waiting_short", count),
            Some("later"),
            Message::ShowBin,
        )
    })
}
