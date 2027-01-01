//! The bar at the top: the name (which opens Preferences), back, forward and up, the
//! path as crumbs (Ctrl+L writes it), and the search, always there (Ctrl+F, /).

use super::start_name;
use crate::NAME;
use crate::app::PATH_FIELD;
use crate::app::explorer::Step;
use crate::app::finder::FIELD;
use crate::app::{App, Message, Screen};
use crate::engine::tree::NodeId;
use crate::i18n::t;
use crate::ui::controls::{Plate, plate_ring, plate_under};
use crate::ui::fit::{fit, measure};
use crate::ui::look::mix;
use crate::ui::plan::Top;
use crate::ui::press::{Status, paint};
use crate::ui::{Look, Plan, Press, icons};
use crate::wording;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{Frame, Path, Stroke};
use iced::widget::{Space, container, pin, row, stack, text, text_input};
use iced::{Element, Length, Padding, Point, Rectangle, Size, border};

/// The size of the words of the bar, in pixels of the design at text scale 1.
fn word_size(top: &Top) -> f32 {
    if top.small { 16.0 } else { 14.4 }
}

pub fn view<'a>(app: &'a App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let top = plan.top;
    let mut layers = stack![Space::new()];
    if top.name_size > 0.0 {
        layers = layers.push(name(app, look, &top));
    }
    layers = layers.push(ways(app, look, &top));
    if let Some(path) = top.path {
        layers = layers.push(path_field(app, look, &top, path));
    }
    // In a narrow window the path, while it is written, takes the place of the search.
    if top.path.is_none() && app.path_typed.is_some() {
        layers = layers.push(path_field(app, look, &top, top.search));
    } else {
        layers = layers.push(search(app, look, &top));
    }
    layers.width(Length::Fill).height(Length::Fill).into()
}

fn name<'a>(app: &App, look: &Look, top: &Top) -> Element<'a, Message> {
    let look = *look;
    let size = top.name_size.round();
    let label = text(NAME)
        .size(size)
        .font(look.typo.bold)
        .color(look.text_in(look.accent));
    let open = app.preferences_open;
    let press = Press::new(label, move |frame: &mut Frame, status: Status| {
        let shown = if open || status.focused {
            1.0
        } else {
            status.hover
        };
        if shown > 0.0 {
            let fill = mix(look.ground, look.accent, 0.1 * shown);
            let shape = Path::rounded_rectangle(Point::ORIGIN, frame.size(), border::radius(8.0));
            frame.fill(&shape, fill);
        }
        if status.focused {
            plate_ring(frame, &look, 8.0);
        }
    })
    .on_press(Message::TogglePreferences)
    .padding(Padding::from([look.px(3.0), look.px(6.0)]));
    let height = size * 1.3 + 2.0 * look.px(3.0);
    pin(press)
        .x(top.name.x - look.px(6.0))
        .y(top.name.y - height / 2.0)
        .into()
}

/// Back, forward and up: three buttons on one plate, with engraved lines between.
fn ways<'a>(app: &App, look: &Look, top: &Top) -> Element<'a, Message> {
    let at = top.ways;
    let corner = look.px(9.6);
    let plate = plate_under(look, Plate::Second, corner, false);
    let has_analysis = matches!(app.screen, Screen::Ready(_)) || app.analysis_at_hand().is_some();
    let can_go_up = matches!(app.screen, Screen::Ready(_)) && !app.is_asking();
    let buttons = [
        (
            "back",
            t("way_back"),
            app.can_walk(false).then_some(Message::Back),
        ),
        (
            "forward",
            t("way_forward"),
            app.can_walk(true).then_some(Message::Forward),
        ),
        (
            "up",
            t("way_up"),
            (can_go_up || has_analysis && !matches!(app.screen, Screen::Reading(_)))
                .then_some(Message::Up),
        ),
    ];
    let third = at.width / 3.0;
    let look_copy = *look;
    // The plate is one picture under the three.
    let mut layers = stack![
        Press::new(Space::new(), move |frame: &mut Frame, _status| {
            let t = &look_copy.tones;
            for index in 1..3 {
                let x = third * index as f32;
                let engraved = Path::line(
                    Point::new(x - 1.0, 3.0),
                    Point::new(x - 1.0, frame.height() - 3.0),
                );
                frame.stroke(
                    &engraved,
                    Stroke::default().with_color(t.well).with_width(2.0),
                );
                let lit = Path::line(
                    Point::new(x + 1.0, 3.0),
                    Point::new(x + 1.0, frame.height() - 3.0),
                );
                frame.stroke(
                    &lit,
                    Stroke::default()
                        .with_color(mix(t.raised, t.ink, 0.12))
                        .with_width(1.0),
                );
            }
        })
        .under(plate)
        .tab_stop(false)
        .width(at.width)
        .height(at.height)
    ];
    for (index, (icon, tip, message)) in buttons.into_iter().enumerate() {
        let look = *look;
        let off = message.is_none();
        let press = Press::new(Space::new(), move |frame: &mut Frame, status: Status| {
            let t = &look.tones;
            if status.hover > 0.0 || status.pressed {
                let shade = if status.pressed { t.well } else { t.ink };
                let fill = iced::Color {
                    a: if status.pressed {
                        0.35
                    } else {
                        0.10 * status.hover
                    },
                    ..shade
                };
                let shape = Path::rounded_rectangle(
                    Point::new(2.0, 2.0),
                    Size::new(frame.width() - 4.0, frame.height() - 4.0),
                    border::radius(7.0),
                );
                frame.fill(&shape, fill);
            }
            let color = if off {
                mix(t.soft, t.raised, 0.6)
            } else {
                t.icon_on(crate::ui::tones::Face::Rest)
            };
            let middle = Point::new(frame.width() / 2.0, frame.height() / 2.0);
            icons::draw(frame, icon, middle, look.px(18.4), look.px(1.7), color);
            if status.focused {
                plate_ring(frame, &look, 7.0);
            }
        })
        .on_press_maybe(message)
        .tip(tip_of(&look, tip))
        .width(third)
        .height(at.height);
        layers = layers.push(pin(press).x(third * index as f32));
    }
    pin(container(layers).width(at.width).height(at.height))
        .x(at.x)
        .y(at.y)
        .into()
}

fn tip_of(look: &Look, text: &str) -> crate::ui::press::Tip {
    crate::ui::press::Tip {
        text: text.to_string(),
        font: look.typo.medium,
        size: look.px(13.0).round(),
        ink: look.tones.ink,
        card: look.tones.raised,
        edge: look.tones.line,
    }
}

/// A field drawn hollow: what is typed in is lower than the ground.
fn hollow(look: &Look, focused: bool) -> impl Fn(&mut Frame, Status) + use<> {
    let look = *look;
    move |frame: &mut Frame, status: Status| {
        let t = &look.tones;
        let size = Size::new(frame.width() - 1.5, frame.height() - 1.5);
        let shape =
            Path::rounded_rectangle(Point::new(0.75, 0.75), size, border::radius(look.px(9.6)));
        frame.fill(&shape, t.field);
        let edge = if focused || status.focused {
            t.accent
        } else if status.hover > 0.0 {
            mix(mix(t.line, t.ground, 0.2), t.ink, 0.4 * status.hover)
        } else {
            mix(t.line, t.ground, 0.2)
        };
        let width = if focused || status.focused { 2.5 } else { 1.5 };
        frame.stroke(&shape, Stroke::default().with_color(edge).with_width(width));
        let shade = if t.dark { iced::Color::BLACK } else { t.matter };
        let line = Path::line(
            Point::new(look.px(9.6), 2.2),
            Point::new(frame.width() - look.px(9.6), 2.2),
        );
        let shade = iced::Color {
            a: if t.dark { 0.55 } else { 0.30 },
            ..shade
        };
        frame.stroke(&line, Stroke::default().with_color(shade).with_width(2.0));
    }
}

/// A key hint at the right end of a field: "Ctrl L".
fn hint<'a>(look: &Look, words: &'static str) -> Element<'a, Message> {
    let look = *look;
    let label = text(words)
        .size(look.px(12.0).round())
        .font(look.typo.medium)
        .color(look.tones.soft_on(look.tones.surface));
    container(label)
        .padding(Padding::from([look.px(3.0), look.px(7.0)]))
        .style(move |_| container::Style {
            background: Some(
                if look.tones.dark {
                    look.tones.surface
                } else {
                    look.tones.ground
                }
                .into(),
            ),
            border: border::rounded(5.0),
            ..container::Style::default()
        })
        .into()
}

/// One crumb of the path: its words, and where it leads.
pub struct Crumb {
    words: String,
    to: Option<Message>,
}

fn crumbs(app: &App, small: bool) -> Vec<Crumb> {
    let crumb = |words: String, to: Option<Message>| Crumb { words, to };
    let Screen::Ready(explorer) = &app.screen else {
        let words = match &app.screen {
            Screen::Reading(reading) => start_name(app, &reading.request.root),
            Screen::Failed { request, .. } => start_name(app, &request.root),
            _ => t("this_computer").to_string(),
        };
        return vec![crumb(words, None)];
    };
    let tree = explorer.tree();
    let root_path = &explorer.report().request.root;
    let mut all = Vec::new();
    let disk = app.disk_holding(root_path);
    if let Some(disk) = disk {
        let words = if small || disk.root != std::path::Path::new("/") {
            match disk.root.file_name() {
                Some(name) if !small => wording::visible(name),
                _ => wording::visible(&disk.root),
            }
        } else {
            t("system_disk").to_string()
        };
        let up = (disk.root != *root_path).then_some(Message::UpToDisk);
        all.push(crumb(words, up));
        // The folders between the disk and the analysis lead nowhere.
        if let Ok(between) = root_path.strip_prefix(&disk.root) {
            let parts: Vec<_> = between.components().collect();
            for part in parts.iter().take(parts.len().saturating_sub(1)) {
                all.push(crumb(wording::visible(part.as_os_str()), None));
            }
        }
    }
    let mut path: Vec<NodeId> = std::iter::once(explorer.folder())
        .chain(tree.ancestors(explorer.folder()))
        .collect();
    path.reverse();
    for node in path {
        let words = if node == tree.root() {
            start_name(app, root_path)
        } else {
            explorer.name_of(node)
        };
        let to = (node != explorer.folder()).then_some(Message::Enter(node));
        all.push(crumb(words, to));
    }
    all
}

fn path_field<'a>(app: &'a App, look: &Look, top: &Top, at: Rectangle) -> Element<'a, Message> {
    let look_copy = *look;
    let size = look.px(word_size(top)).round();
    let icon = look.px(18.4);
    let inside: Element<'a, Message> = if let Some(typed) = &app.path_typed {
        text_input("", typed)
            .id(PATH_FIELD)
            .on_input(Message::TypePath)
            .on_submit(Message::GoToPath)
            .size(size)
            .font(look.typo.regular)
            .padding([look.px(2.0), look.px(6.0)])
            .style(move |_theme, status| clear_field(&look_copy, status))
            .into()
    } else {
        crumbs_row(app, look, top, path_room(look, at))
    };
    let field = row![
        Space::new().width(look.px(14.0) + icon + look.px(13.0)),
        container(inside).width(Length::Fill)
    ]
    .push(hint(look, "Ctrl L"))
    .push(Space::new().width(look.px(9.6)))
    .align_y(Vertical::Center);
    let editing = app.path_typed.is_some();
    let look = *look;
    let press = Press::new(field, |_: &mut Frame, _: Status| {})
        .under(move |renderer, bounds, status| {
            paint(renderer, bounds, |frame| {
                hollow(&look, editing)(frame, status);
                let at = Point::new(look.px(14.0) + icon / 2.0, frame.height() / 2.0);
                let color = look.tones.soft_on(look.tones.field);
                icons::draw(frame, "drive", at, icon, look.px(1.5), color);
            });
        })
        .on_press_maybe((!editing).then_some(Message::EditPath))
        .align(Horizontal::Left, Vertical::Center)
        .width(at.width)
        .height(at.height);
    pin(press).x(at.x).y(at.y).into()
}

/// The crumbs, the middle ones left out when they do not fit in `room`.
/// The room of the crumbs in the path field `at`: without the icon, the key hint and
/// the air around them.
fn path_room(look: &Look, at: Rectangle) -> f32 {
    let hint = measure("Ctrl L", look.typo.medium, look.px(12.0).round(), f32::MAX).width
        + 2.0 * look.px(7.0);
    at.width - look.px(14.0 + 18.4 + 13.0 + 9.6 + 4.0) - hint
}

/// The crumbs that fit in `room`, with their words as they are written: the first
/// ones after the disk give way to an ellipsis, then the folder on screen takes what
/// the others leave, so that it never runs into the key hint.
pub fn fitted_crumbs(app: &App, look: &Look, top: &Top, room: f32) -> Vec<(Crumb, String)> {
    let size = look.px(word_size(top)).round();
    let chevron = look.px(26.0);
    let mut all = crumbs(app, top.small);
    let width = |crumbs: &[Crumb]| {
        crumbs
            .iter()
            .map(|crumb| measure(&crumb.words, look.typo.bold, size, f32::MAX).width + chevron)
            .sum::<f32>()
    };
    while all.len() > 2 && width(&all) > room {
        // The first after the disk goes, and an ellipsis takes its place. The last
        // one, the folder on screen, stays.
        if all[1].words == "…" {
            if all.len() == 3 {
                break;
            }
            all.remove(2);
        } else {
            all[1] = Crumb {
                words: "…".to_string(),
                to: None,
            };
        }
    }
    let others = |all: &[Crumb]| -> f32 {
        let last = all.len().saturating_sub(1);
        all[..last]
            .iter()
            .map(|crumb| {
                let words = measure(&crumb.words, look.typo.regular, size, f32::MAX).width;
                words.min(room * 0.3) + chevron
            })
            .sum()
    };
    // In a very short field the crumbs before the folder on screen go, the ellipsis
    // first, then the disk.
    let least = measure("…", look.typo.bold, size, f32::MAX).width;
    while all.len() > 1 && others(&all) + least > room {
        all.remove(if all.len() > 2 { 1 } else { 0 });
    }
    let last = all.len().saturating_sub(1);
    let others = others(&all);
    all.into_iter()
        .enumerate()
        .map(|(index, crumb)| {
            let (font, room) = if index == last {
                (look.typo.bold, (room - others).max(0.0))
            } else {
                (look.typo.regular, room * 0.3)
            };
            let words = fit(&crumb.words, font, size, room, 1);
            (crumb, words)
        })
        .collect()
}

fn crumbs_row<'a>(app: &App, look: &Look, top: &Top, room: f32) -> Element<'a, Message> {
    let size = look.px(word_size(top)).round();
    let chevron = look.px(26.0);
    let all = fitted_crumbs(app, look, top, room);
    let last = all.len().saturating_sub(1);
    let mut line = row![].align_y(Vertical::Center);
    for (index, (crumb, words)) in all.into_iter().enumerate() {
        let is_last = index == last;
        let t = &look.tones;
        let color = if is_last { t.ink } else { t.soft_on(t.field) };
        let font = if is_last {
            look.typo.bold
        } else {
            look.typo.regular
        };
        let label = text(words)
            .size(size)
            .font(font)
            .color(color)
            .wrapping(text::Wrapping::None);
        let element: Element<'a, Message> = match crumb.to {
            Some(to) => {
                let look = *look;
                Press::new(label, move |frame: &mut Frame, status: Status| {
                    if status.hover > 0.0 {
                        let y = frame.height() - 3.0;
                        let underline =
                            Path::line(Point::new(0.0, y), Point::new(frame.width(), y));
                        let color = iced::Color {
                            a: status.hover,
                            ..look.tones.accent
                        };
                        frame.stroke(
                            &underline,
                            Stroke::default().with_color(color).with_width(1.5),
                        );
                    }
                    if status.focused {
                        plate_ring(frame, &look, 4.0);
                    }
                })
                .on_press(to)
                .padding(Padding::from([look.px(2.0), 0.0]))
                .into()
            }
            None => label.into(),
        };
        line = line.push(element);
        if !is_last {
            let look = *look;
            let sign = Press::new(Space::new(), move |frame: &mut Frame, _| {
                let at = Point::new(frame.width() / 2.0, frame.height() / 2.0);
                icons::draw(
                    frame,
                    "right",
                    at,
                    look.px(14.4),
                    look.px(1.5),
                    look.tones.soft_on(look.tones.field),
                );
            })
            .tab_stop(false)
            .width(chevron)
            .height(size * 1.3);
            line = line.push(sign);
        }
    }
    line.into()
}

/// A text field without its own box: the hollow is drawn under it. The keyboard on
/// it shows as an accent edge around the words.
fn clear_field(look: &Look, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: iced::Color::TRANSPARENT.into(),
        border: border::rounded(5.0)
            .color(if focused {
                look.tones.accent
            } else {
                iced::Color::TRANSPARENT
            })
            .width(if focused { 2.0 } else { 0.0 }),
        icon: look.tones.soft,
        placeholder: look.tones.soft_on(look.tones.field),
        value: look.tones.ink,
        selection: mix(look.tones.field, look.tones.accent, 0.4),
    }
}

fn search<'a>(app: &'a App, look: &Look, top: &Top) -> Element<'a, Message> {
    let at = top.search;
    let look_copy = *look;
    let size = look.px(word_size(top)).round();
    let icon = look.px(18.4);
    let is_ready = matches!(app.screen, Screen::Ready(_)) && !app.is_asking();
    let typed = app
        .finder
        .as_ref()
        .map_or("", |finder| finder.typed.as_str());
    // "Chercher un nom", or "Chercher" when the field is too short for it: never a
    // word cut in its middle.
    let hint_width =
        crate::ui::fit::measure("Ctrl F", look.typo.medium, look.px(12.0).round(), f32::MAX).width
            + 2.0 * look.px(7.0);
    let room = at.width
        - (look.px(14.0) + icon + look.px(13.0))
        - look.px(9.6)
        - 3.0 * look.px(6.0)
        - 2.0 * look.px(6.0)
        - hint_width;
    let width =
        |words: &str| crate::ui::fit::measure(words, look.typo.regular, size, f32::MAX).width;
    let (placeholder, has_hint) = search_words(width, room, hint_width);
    let field = text_input(placeholder, typed)
        .id(FIELD)
        .on_input_maybe(is_ready.then_some(Message::TypeToFind))
        .on_submit(Message::FindNext(Step::Next))
        .size(size)
        .font(look.typo.regular)
        .padding([look.px(2.0), look.px(6.0)])
        .style(move |_theme, status| clear_field(&look_copy, status));
    let end: Element<'a, Message> = match app
        .finder
        .as_ref()
        .and_then(|finder| finder.found.as_ref().filter(|_| !finder.is_empty()))
    {
        Some(found) => {
            let count = wording::count("found", found.nodes.len() as u64);
            let told = text(format!("{count}, {}", wording::size(found.size)))
                .size(look.px(12.0).round())
                .font(look.typo.regular)
                .color(look.tones.soft_on(look.tones.field))
                .wrapping(text::Wrapping::None);
            row![told, close_search(look)]
                .spacing(look.px(8.0))
                .align_y(Vertical::Center)
                .into()
        }
        None if app.finder.is_some() => close_search(look),
        None if has_hint => hint(look, "Ctrl F"),
        None => Space::new().into(),
    };
    let content = row![
        Space::new().width(look.px(14.0) + icon + look.px(13.0)),
        container(field).width(Length::Fill),
        end,
        Space::new().width(look.px(9.6)),
    ]
    .spacing(look.px(6.0))
    .align_y(Vertical::Center);
    let focused = app.finder.is_some();
    let look = *look;
    // The hollow under a layer of its own: a shape would hide the edge of the field.
    let press = Press::new(content, |_: &mut Frame, _: Status| {})
        .under(move |renderer, bounds, status| {
            paint(renderer, bounds, |frame| {
                hollow(&look, focused)(frame, status);
                let at = Point::new(look.px(14.0) + icon / 2.0, frame.height() / 2.0);
                let color = if is_ready {
                    look.tones.icon_on(crate::ui::tones::Face::Rest)
                } else {
                    mix(look.tones.accent, look.tones.field, 0.6)
                };
                icons::draw(frame, "search", at, icon, look.px(1.7), color);
            });
        })
        .on_press_maybe(is_ready.then_some(Message::OpenFinder))
        .tab_stop(false)
        .align(Horizontal::Left, Vertical::Center)
        .width(at.width)
        .height(at.height);
    pin(press).x(at.x).y(at.y).into()
}

/// The words of the empty search field and whether the key hint is beside them, when
/// `room` is left for them beside a hint `hint` wide. The hint goes before "Chercher"
/// does (it wrapped on two lines at 400 pixels and 168 %); without room for "Chercher"
/// either, the magnifier says it alone (it showed "Che").
fn search_words(width: impl Fn(&str) -> f32, room: f32, hint: f32) -> (&'static str, bool) {
    let (long, short) = (t("find_a_name"), t("find"));
    let has_hint = width(short) <= room;
    let words = if width(long) <= room {
        long
    } else if width(short) <= room + hint {
        short
    } else {
        ""
    };
    (words, has_hint)
}

fn close_search<'a>(look: &Look) -> Element<'a, Message> {
    let look = *look;
    let side = look.px(28.0);
    Press::new(Space::new(), move |frame: &mut Frame, status: Status| {
        let t = &look.tones;
        if status.hover > 0.0 {
            let shape = Path::rounded_rectangle(Point::ORIGIN, frame.size(), border::radius(6.0));
            frame.fill(
                &shape,
                iced::Color {
                    a: 0.12 * status.hover,
                    ..t.ink
                },
            );
        }
        let at = Point::new(frame.width() / 2.0, frame.height() / 2.0);
        icons::draw(
            frame,
            "cross",
            at,
            look.px(15.2),
            look.px(1.6),
            t.icon_on(crate::ui::tones::Face::Rest),
        );
        if status.focused {
            plate_ring(frame, &look, 6.0);
        }
    })
    .on_press(Message::CloseFinder)
    .tip(tip_of(&look, t("find_close")))
    .width(side)
    .height(side)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::demo::{self, HOME, with_globals};
    use colony_ui::preferences::Change;
    use colony_ui::{FontSize, TextSize};
    use iced::Size;

    /// The crumbs fit in their field, at every width, text size and font: they never
    /// run into the key hint.
    #[test]
    fn the_search_field_never_shows_a_word_cut_short() {
        with_globals(|| {
            let width = |words: &str| 10.0 * words.chars().count() as f32;
            let (long, short) = (t("find_a_name"), t("find"));
            let (long_width, short_width) = (width(long), width(short));
            assert_eq!(search_words(width, long_width, 60.0), (long, true));
            assert_eq!(search_words(width, short_width, 60.0), (short, true));
            assert_eq!(
                search_words(width, short_width - 30.0, 60.0),
                (short, false)
            );
            assert_eq!(search_words(width, short_width - 70.0, 60.0), ("", false));
        });
    }

    #[test]
    fn the_path_never_runs_into_its_hint() {
        with_globals(|| {
            let large = [
                Change::FontSize(FontSize::Large),
                Change::TextSize(TextSize::XLarge),
            ];
            let dyslexia = [Change::DyslexiaFont(true)];
            for changes in [&[][..], &large[..], &dyslexia[..]] {
                crate::preferences::Prefs::default().standard.apply();
                let mut app = demo::cadran();
                for change in changes {
                    drop(app.update(Message::Preference(*change)));
                }
                let Screen::Ready(explorer) = &app.screen else {
                    panic!("an analysis is on screen");
                };
                let path = std::path::Path::new(HOME).join(".cache/colony-builds/Gigas-target");
                let deep = explorer.tree().find(&path).expect("the build folder");
                drop(app.update(Message::Enter(deep)));
                for width in (1000..3500).step_by(61) {
                    for height in [560.0, 700.0, 1080.0, 1400.0] {
                        let window = Size::new(width as f32, height);
                        app.window = window;
                        let look = Look::current(window);
                        let plan = Plan::new(window, &look);
                        let Some(at) = plan.top.path else {
                            continue;
                        };
                        let room = path_room(&look, at);
                        let size = look.px(word_size(&plan.top)).round();
                        let crumbs = fitted_crumbs(&app, &look, &plan.top, room);
                        let last = crumbs.len() - 1;
                        let written: f32 = crumbs
                            .iter()
                            .enumerate()
                            .map(|(index, (_, words))| {
                                let font = if index == last {
                                    look.typo.bold
                                } else {
                                    look.typo.regular
                                };
                                measure(words, font, size, f32::MAX).width
                            })
                            .sum::<f32>()
                            + look.px(26.0) * last as f32;
                        assert!(
                            written <= room + 1.0,
                            "{width}x{height} {changes:?}: {written} in {room}: {:?}",
                            crumbs.iter().map(|(_, words)| words).collect::<Vec<_>>()
                        );
                    }
                }
            }
            crate::preferences::Prefs::default().standard.apply();
        });
    }
}
