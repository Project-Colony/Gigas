//! The texts, the buttons and the bin of the design.

use super::fit::{fit, measure};
use super::look::{Look, mix};
use super::press::{Press, Status, cover};
use colony_ui::contrast_on;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{Frame, LineCap, LineJoin, Path, Stroke};
use iced::widget::{Row, Text, column, container, row, scrollable, space, text, text_input};
use iced::{Border, Color, Element, Length, Padding, Point, Rectangle, Size, Theme, border};

/// A text in the interface font.
pub fn words<'a>(look: &Look, content: impl Into<String>, size: f32, color: Color) -> Text<'a> {
    text(content.into())
        .size(look.px(size).round())
        .font(look.typo.regular)
        .color(color)
}

pub fn bold<'a>(look: &Look, content: impl Into<String>, size: f32, color: Color) -> Text<'a> {
    words(look, content, size, color).font(look.typo.bold)
}

/// One line, with letters taken out of the middle when it is too long.
pub fn one_line<'a>(
    look: &Look,
    content: &str,
    size: f32,
    color: Color,
    width: f32,
    is_bold: bool,
) -> Text<'a> {
    let font = if is_bold {
        look.typo.bold
    } else {
        look.typo.regular
    };
    let content = fit(content, font, look.px(size).round(), width, 1);
    words(look, content, size, color)
        .font(font)
        .wrapping(text::Wrapping::None)
}

/// A small text under the name of a line, on as many lines as large letters
/// need.
pub fn detail<'a>(look: &Look, content: &str, width: f32) -> Text<'a> {
    let size = look.px(11.0).round();
    let content = fit(content, look.typo.regular, size, width, look.detail_lines);
    words(look, content, 11.0, look.muted)
}

/// The first of `sentences` that fits whole on such a line, or the last one: a
/// sentence is not cut like a path.
pub fn whole_detail(look: &Look, sentences: [&str; 2], width: f32) -> String {
    let size = look.px(11.0).round();
    let [long, short] = sentences;
    let is_whole = fit(long, look.typo.regular, size, width, look.detail_lines).as_str() == long;
    if is_whole { long } else { short }.to_string()
}

/// The ring that shows where the keyboard is.
pub fn draw_ring(frame: &mut Frame, look: &Look, background: Color, radius: f32) {
    let size = Size::new(frame.width() - 2.0, frame.height() - 2.0);
    cover(frame);
    let outline = Path::rounded_rectangle(Point::new(1.0, 1.0), size, border::radius(radius));
    let line = Stroke::default()
        .with_color(look.ring(background))
        .with_width(2.0);
    frame.stroke(&outline, line);
}

fn fill_rounded(frame: &mut Frame, inset: f32, radius: f32, color: Color) {
    let size = Size::new(frame.width() - 2.0 * inset, frame.height() - 2.0 * inset);
    let at = Point::new(inset, inset);
    frame.fill(
        &Path::rounded_rectangle(at, size, border::radius(radius)),
        color,
    );
}

/// The main action of a screen: the full pill of the design. Without a
/// message, it is there and cannot be pressed.
pub fn pill<'a, Message: Clone + 'a>(
    look: &Look,
    label: &str,
    message: Option<Message>,
) -> Press<'a, Message> {
    let is_on = message.is_some();
    pill_that(look, label, is_on).on_press_maybe(message)
}

/// The same while something is missing: it looks as if it could not be pressed,
/// and `message` shows what it waits for.
pub fn pill_not_yet<'a, Message: Clone + 'a>(
    look: &Look,
    label: &str,
    message: Message,
) -> Press<'a, Message> {
    pill_that(look, label, false).on_press(message)
}

fn pill_that<'a, Message: Clone + 'a>(look: &Look, label: &str, is_on: bool) -> Press<'a, Message> {
    let look = *look;
    let (fill, label) = if is_on {
        let ink = contrast_on(look.accent);
        (look.accent, bold(&look, label, 15.0, ink))
    } else {
        let fill = mix(look.ground, look.accent, 0.07);
        (fill, words(&look, label, 15.0, look.disabled))
    };
    Press::new(label, move |frame: &mut Frame, status: Status| {
        let resting = fill;
        let strength = if status.pressed {
            0.3
        } else {
            0.16 * status.hover
        };
        let fill = mix(resting, look.heading, strength);
        // The ring needs room around the pill.
        let inset = if status.focused { 4.0 } else { 0.0 };
        let radius = frame.height() / 2.0;
        fill_rounded(frame, inset, radius - inset, fill);
        if status.focused {
            draw_ring(frame, &look, look.ground, radius);
        }
    })
    .padding(Padding::from([look.px(13.0), look.px(21.5)]))
}

/// Another action next to the main one: the outline of a pill.
pub fn outline<'a, Message: Clone + 'a>(
    look: &Look,
    label: &str,
    message: Option<Message>,
) -> Press<'a, Message> {
    let look = *look;
    let ink = if message.is_some() {
        look.heading
    } else {
        look.disabled
    };
    let label = words(&look, label, 15.0, ink);
    Press::new(label, move |frame: &mut Frame, status: Status| {
        let strength = if status.pressed {
            0.24
        } else {
            0.12 * status.hover
        };
        let radius = frame.height() / 2.0;
        fill_rounded(frame, 1.0, radius, mix(look.ground, look.accent, strength));
        let edge = if status.focused {
            look.ring(look.ground)
        } else {
            mix(look.line, look.accent, 0.35 + 0.65 * status.hover)
        };
        let size = Size::new(frame.width() - 2.0, frame.height() - 2.0);
        let path = Path::rounded_rectangle(Point::new(1.0, 1.0), size, border::radius(radius));
        let width = if status.focused { 2.0 } else { 1.5 };
        cover(frame);
        frame.stroke(&path, Stroke::default().with_color(edge).with_width(width));
    })
    .on_press_maybe(message)
    .padding(Padding::from([look.px(13.0), look.px(19.0)]))
}

/// The margin of a link on each side, for the ring of the keyboard. What stands
/// above a link is moved by as much, so that the words are aligned.
pub const LINK_SIDE: f32 = 3.0;

/// A quiet action: a few words, underlined under the pointer.
pub fn link<'a, Message: Clone + 'a>(
    look: &Look,
    label: impl Into<String>,
    message: Option<Message>,
) -> Press<'a, Message> {
    link_in(look, label, look.muted, message)
}

pub fn link_in<'a, Message: Clone + 'a>(
    look: &Look,
    label: impl Into<String>,
    color: Color,
    message: Option<Message>,
) -> Press<'a, Message> {
    let look = *look;
    let color = if message.is_some() {
        color
    } else {
        look.disabled
    };
    let label = words(&look, label, 12.0, color).wrapping(text::Wrapping::None);
    let side = look.px(LINK_SIDE);
    Press::new(label, move |frame: &mut Frame, status: Status| {
        if status.pressed {
            fill_rounded(frame, 0.0, 6.0, mix(look.ground, look.accent, 0.18));
        }
        if status.hover > 0.0 {
            let width = (frame.width() - 2.0 * side) * status.hover;
            let line = Size::new(width, 1.5);
            let at = Point::new(side, frame.height() - look.px(3.0));
            frame.fill_rectangle(at, line, look.accent);
        }
        if status.focused {
            draw_ring(frame, &look, look.ground, 6.0);
        }
    })
    .on_press_maybe(message)
    .padding(Padding::from([look.px(5.0), side]))
}

/// A choice among a few, of which one holds.
pub fn choice<'a, Message: Clone + 'a>(
    look: &Look,
    label: &str,
    chosen: bool,
    message: Message,
) -> Press<'a, Message> {
    let look = *look;
    let fill = if chosen { look.accent } else { look.ground };
    let ink = if chosen {
        contrast_on(fill)
    } else {
        look.muted
    };
    let label = words(&look, label, 12.0, ink).wrapping(text::Wrapping::None);
    Press::new(label, move |frame: &mut Frame, status: Status| {
        let strength = if status.pressed {
            0.24
        } else {
            0.12 * status.hover
        };
        let radius = frame.height() / 2.0;
        let tint = if chosen { look.heading } else { look.accent };
        fill_rounded(frame, 0.0, radius, mix(fill, tint, strength));
        if status.focused {
            draw_ring(frame, &look, fill, radius);
        }
    })
    .on_press(message)
    .padding(Padding::from([look.px(5.0), look.px(10.0)]))
}

/// A line with a switch at its right end, over the empty place that `line` keeps
/// there.
pub fn switch<'a, Message: Clone + 'a>(
    look: &Look,
    line: impl Into<Element<'a, Message>>,
    is_on: bool,
    message: Message,
) -> Press<'a, Message> {
    const TRACK: Size = Size::new(34.0, 18.0);
    let look = *look;
    Press::new(line, move |frame: &mut Frame, status: Status| {
        let strength = if status.pressed {
            0.16
        } else {
            0.08 * status.hover
        };
        if strength > 0.0 {
            fill_rounded(frame, 0.0, 6.0, mix(look.ground, look.accent, strength));
        }
        let at = Point::new(
            frame.width() - TRACK.width - 8.0,
            (frame.height() - TRACK.height) / 2.0,
        );
        let radius = TRACK.height / 2.0;
        let track = Path::rounded_rectangle(at, TRACK, border::radius(radius));
        let knob = |x: f32| Path::circle(Point::new(at.x + x, at.y + radius), 6.0);
        if is_on {
            frame.fill(&track, look.accent);
            frame.fill(&knob(TRACK.width - radius), contrast_on(look.accent));
        } else {
            let edge = Stroke::default().with_color(look.muted).with_width(1.5);
            frame.stroke(&track, edge);
            frame.fill(&knob(radius), look.muted);
        }
        if status.focused {
            draw_ring(frame, &look, look.ground, 6.0);
        }
    })
    .on_press(message)
    .width(Length::Fill)
}

/// What a tick box says. Some of a group is neither yes nor no.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    No,
    Yes,
    Some,
}

/// A box to tick, in a line that the arrows go through.
pub fn tick<'a, Message: Clone + 'a>(
    look: &Look,
    tick: Tick,
    message: Message,
) -> Press<'a, Message> {
    let look = *look;
    let side = look.px(16.0);
    let margin = look.px(8.0);
    Press::new(space(), move |frame: &mut Frame, status: Status| {
        let at = Point::new(margin, (frame.height() - side) / 2.0);
        let shape =
            Path::rounded_rectangle(at, Size::new(side, side), border::radius(look.px(4.0)));
        if tick == Tick::No {
            let fill = mix(look.ground, look.accent, 0.2 * status.hover);
            frame.fill(&shape, fill);
            let edge = mix(look.muted, look.accent, status.hover);
            let line = Stroke::default().with_color(edge).with_width(1.5);
            frame.stroke(&shape, line);
            return;
        }
        frame.fill(&shape, mix(look.accent, look.heading, 0.25 * status.hover));
        let point = |x: f32, y: f32| Point::new(at.x + side * x, at.y + side * y);
        let sign = Path::new(|path| {
            if tick == Tick::Yes {
                path.move_to(point(0.24, 0.52));
                path.line_to(point(0.43, 0.71));
                path.line_to(point(0.77, 0.31));
            } else {
                path.move_to(point(0.27, 0.5));
                path.line_to(point(0.73, 0.5));
            }
        });
        frame.stroke(
            &sign,
            Stroke {
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
                    .with_color(contrast_on(look.accent))
                    .with_width(look.px(2.0))
            },
        );
    })
    .on_press(message)
    .tab_stop(false)
    .width(side + 2.0 * margin)
    .height(Length::Fill)
}

/// The name of the program, which opens and closes Preferences. The gear says
/// so under the pointer, and while they are open.
pub fn name<'a, Message: Clone + 'a>(
    look: &Look,
    name: &str,
    open: bool,
    message: Message,
) -> Press<'a, Message> {
    let look = *look;
    let label = row![
        bold(&look, name, 22.0, look.text_in(look.accent)),
        space().width(look.px(24.0)),
    ];
    Press::new(label, move |frame: &mut Frame, status: Status| {
        let shown = if open || status.focused {
            1.0
        } else {
            status.hover
        };
        if shown == 0.0 {
            return;
        }
        let fill = mix(look.ground, look.accent, 0.1 * shown);
        fill_rounded(frame, 0.0, 8.0, fill);
        gear(
            frame,
            Point::new(frame.width() - look.px(16.0), frame.height() / 2.0),
            look.px(5.5),
            mix(fill, look.accent, shown),
            fill,
        );
        if status.focused {
            draw_ring(frame, &look, look.ground, 8.0);
        }
    })
    .on_press(message)
    .padding(Padding::from([look.px(4.0), look.px(8.0)]))
}

fn gear(frame: &mut Frame, at: Point, radius: f32, color: Color, hole: Color) {
    for tooth in 0..8_u8 {
        let (sin, cos) = (f32::from(tooth) * std::f32::consts::FRAC_PI_4).sin_cos();
        let far = radius * 1.38;
        let line = Path::line(at, Point::new(at.x + cos * far, at.y + sin * far));
        let width = radius * 0.5;
        frame.stroke(&line, Stroke::default().with_color(color).with_width(width));
    }
    frame.fill(&Path::circle(at, radius), color);
    frame.fill(&Path::circle(at, radius * 0.42), hole);
}

/// The size of the drawing of the bin, in the design.
const BIN: Size = Size::new(52.0, 53.0);

/// The bin in its corner: what it holds, and how full it is from 0 to 1. With
/// `waiting`, how full it would be: it is outlined, because nothing moved yet.
/// `hint` comes under the pointer.
pub fn bin<'a, Message: Clone + 'a>(
    look: &Look,
    title: &str,
    detail: String,
    (level, waiting): (f32, Option<f32>),
    hint: Option<&'static str>,
    message: Message,
) -> Press<'a, Message> {
    let look = *look;
    let drawing = Size::new(look.px(BIN.width), look.px(BIN.height));
    let margin = look.px(8.0);
    let content = row![
        column![
            words(&look, title, 14.0, look.heading),
            words(&look, detail, 12.0, look.muted),
        ]
        .align_x(Horizontal::Right)
        .width(Length::Fill)
        .spacing(look.px(2.0)),
        space().width(drawing.width).height(drawing.height),
    ]
    .spacing(look.px(14.0))
    .align_y(Vertical::Center);

    Press::new(content, move |frame: &mut Frame, status: Status| {
        let strength = if status.pressed {
            0.16
        } else {
            0.08 * status.hover
        };
        if strength > 0.0 {
            fill_rounded(frame, 0.0, 10.0, mix(look.ground, look.accent, strength));
        }
        if status.focused {
            draw_ring(frame, &look, look.ground, 10.0);
        } else if waiting.is_some() {
            let size = Size::new(frame.width() - 2.0, frame.height() - 2.0);
            cover(frame);
            let shape = Path::rounded_rectangle(Point::new(1.0, 1.0), size, border::radius(10.0));
            let line = Stroke::default().with_color(look.accent).with_width(1.5);
            frame.stroke(&shape, line);
        }
        let at = Point::new(
            frame.width() - margin - drawing.width / 2.0,
            (frame.height() - drawing.height) / 2.0 + look.px(29.0),
        );
        if let Some(hint) = hint.filter(|_| status.hover > 0.0) {
            frame.fill_text(iced::widget::canvas::Text {
                content: hint.to_string(),
                // The line after the two of the content.
                position: Point::new(
                    frame.width() - margin - drawing.width - look.px(14.0),
                    frame.height() / 2.0 + look.px(25.0),
                ),
                color: mix(look.ground, look.text_in(look.accent), status.hover),
                size: look.px(11.0).round().into(),
                font: look.typo.regular,
                align_x: iced::advanced::text::Alignment::Right,
                align_y: Vertical::Center,
                shaping: iced::advanced::text::Shaping::Advanced,
                ..iced::widget::canvas::Text::default()
            });
        }
        // Under the pointer, the lid opens a little.
        let lift = status.hover * look.px(if waiting.is_some() { 2.0 } else { 4.0 });
        draw_bin(frame, &look, at, (level, waiting), lift);
    })
    .on_press(message)
    .width(Length::Fill)
    .padding(margin)
}

/// `at` is the origin of the drawing in the design. What waits is drawn above
/// what is there, as an empty shape.
pub fn draw_bin(
    frame: &mut Frame,
    look: &Look,
    at: Point,
    (level, waiting): (f32, Option<f32>),
    lift: f32,
) {
    let point = |x: f32, y: f32| Point::new(at.x + look.px(x), at.y + look.px(y));
    let line = Stroke::default()
        .with_color(look.accent)
        .with_width(look.px(2.5));
    let body = Path::new(|path| {
        path.move_to(point(-20.0, -22.0));
        path.line_to(point(20.0, -22.0));
        path.line_to(point(15.0, 24.0));
        path.line_to(point(-15.0, 24.0));
        path.close();
    });
    let content = |from: f32, to: f32| {
        let height = |level: f32| 24.0 - 44.0 * level.clamp(0.0, 1.0);
        let half = |y: f32| 15.0 + 5.0 * (24.0 - y) / 46.0;
        let (bottom, top) = (height(from), height(to));
        Path::new(|path| {
            path.move_to(point(-half(top), top));
            path.line_to(point(half(top), top));
            path.line_to(point(half(bottom), bottom));
            path.line_to(point(-half(bottom), bottom));
            path.close();
        })
    };
    if let Some(waiting) = waiting {
        let shape = content(level, (level + waiting).max(level + 0.12));
        frame.fill(&shape, mix(look.ground, look.accent, 0.22));
        let dashes = Stroke {
            line_dash: iced::widget::canvas::LineDash {
                segments: &[3.0, 3.0],
                offset: 0,
            },
            ..Stroke::default()
                .with_color(look.accent)
                .with_width(look.px(1.2))
        };
        frame.stroke(&shape, dashes);
    }
    frame.stroke(&body, line);
    if level > 0.0 {
        frame.fill(&content(0.0, level), look.accent);
    }
    let lid = |x: f32, y: f32| {
        let point = point(x, y);
        Point::new(point.x, point.y - lift)
    };
    for (from, to) in [
        ((-26.0, -22.0), (26.0, -22.0)),
        ((-8.0, -29.0), (8.0, -29.0)),
    ] {
        frame.stroke(&Path::line(lid(from.0, from.1), lid(to.0, to.1)), line);
    }
}

/// How much of something is taken, as a thin bar.
pub fn bar(frame: &mut Frame, look: &Look, at: Rectangle, part: f32, color: Color) {
    let radius = border::radius(at.height / 2.0);
    let track = Path::rounded_rectangle(at.position(), at.size(), radius);
    frame.fill(&track, look.part(false, 0.12));
    let width = (at.width * part.clamp(0.0, 1.0)).max(at.height);
    if part > 0.0 {
        let taken = Path::rounded_rectangle(at.position(), Size::new(width, at.height), radius);
        frame.fill(&taken, color);
    }
}

/// The thin bar of this window.
pub fn scrollbar() -> scrollable::Scrollbar {
    scrollable::Scrollbar::new().width(6.0).scroller_width(6.0)
}

/// A scrollable area with it.
pub fn scroll<'a, Message: 'a>(
    look: &Look,
    content: impl Into<Element<'a, Message>>,
) -> scrollable::Scrollable<'a, Message> {
    let look = *look;
    scrollable(content)
        .direction(scrollable::Direction::Vertical(scrollbar().spacing(6.0)))
        .width(Length::Fill)
        .style(move |theme: &Theme, status| {
            let held = matches!(
                status,
                scrollable::Status::Hovered {
                    is_vertical_scrollbar_hovered: true,
                    ..
                } | scrollable::Status::Dragged { .. }
            );
            let color = if held {
                look.accent
            } else {
                look.part(false, 0.41)
            };
            let mut style = scrollable::default(theme, status);
            style.container.background = None;
            style.vertical_rail.background = None;
            style.vertical_rail.border = Border::default();
            style.vertical_rail.scroller.background = color.into();
            style.vertical_rail.scroller.border = border::rounded(3);
            style
        })
}

/// What stands above or below links, aligned with their words.
pub fn beside_links<'a, Message: 'a>(
    look: &Look,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(content)
        .padding(Padding::ZERO.left(look.px(LINK_SIDE)))
        .into()
}

/// The width of a link with these words.
fn link_width(look: &Look, label: &str) -> f32 {
    let size = look.px(12.0).round();
    let words = measure(label, look.typo.regular, size, f32::MAX).width;
    words + 2.0 * look.px(LINK_SIDE)
}

/// The width of [`links`] with these words, on one line.
pub fn links_width(look: &Look, labels: &[&str]) -> f32 {
    let widths = labels.iter().map(|label| link_width(look, label));
    widths.sum::<f32>() + look.px(LINK_GAP) * labels.len().saturating_sub(1) as f32
}

/// The height of a line of [`links`].
pub fn link_height(look: &Look) -> f32 {
    look.px(12.0).round() * 1.3 + 2.0 * look.px(5.0)
}

/// How many lines [`links`] with these words take in `width`.
pub fn lines_of_links(look: &Look, labels: &[&str], width: f32) -> u8 {
    let (mut lines, mut taken) = (1, 0.0);
    for label in labels {
        let label = link_width(look, label);
        if taken > 0.0 && taken + label > width {
            lines += 1;
            taken = 0.0;
        }
        taken += label + look.px(LINK_GAP);
    }
    lines
}

/// Between two links of a line.
pub const LINK_GAP: f32 = 10.0;

/// Links side by side, on a second line when they do not fit.
pub fn links<'a, Message: 'a>(
    look: &Look,
    links: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    Row::with_children(links)
        .spacing(look.px(LINK_GAP))
        .wrap()
        .vertical_spacing(0.0)
        .into()
}

/// A command to type in a terminal, with a way to copy it.
pub fn command<'a, Message: Clone + 'a>(
    look: &Look,
    command: &str,
    copy: &str,
    message: Message,
) -> Element<'a, Message> {
    let look = *look;
    let command = words(&look, command, 12.0, look.on_card(look.heading))
        .wrapping(text::Wrapping::WordOrGlyph)
        .width(Length::Fill);
    let label = words(&look, copy, 12.0, look.on_card(look.accent));
    let content = row![command, label]
        .spacing(look.px(12.0))
        .align_y(Vertical::Center);
    Press::new(content, move |frame: &mut Frame, status: Status| {
        let strength = if status.pressed {
            0.2
        } else {
            0.1 * status.hover
        };
        let fill = mix(look.surface, look.accent, strength);
        fill_rounded(frame, 0.0, look.px(7.0), fill);
        if status.focused {
            draw_ring(frame, &look, fill, look.px(7.0));
        }
    })
    .on_press(message)
    .align(Horizontal::Left, Vertical::Center)
    .padding(Padding::from([look.px(7.0), look.px(10.0)]))
    .width(Length::Fill)
    .into()
}

/// Opens and closes the lines below this one: an arrow that points at them once they
/// are there.
pub fn unfold<'a, Message: Clone + 'a>(
    look: &Look,
    label: &str,
    is_open: bool,
    message: Message,
) -> Press<'a, Message> {
    let look = *look;
    let side = look.px(LINK_SIDE);
    let arrow = look.px(12.0);
    let label = words(&look, label, 12.0, look.muted).wrapping(text::Wrapping::None);
    let content = row![space().width(arrow), label];
    Press::new(content, move |frame: &mut Frame, status: Status| {
        if status.pressed {
            fill_rounded(frame, 0.0, 6.0, mix(look.ground, look.accent, 0.18));
        }
        let (x, y) = (side + arrow * 0.35, frame.height() / 2.0);
        let half = look.px(3.4);
        let points = if is_open {
            [(-half, -half * 0.5), (0.0, half * 0.5), (half, -half * 0.5)]
        } else {
            [(-half * 0.5, -half), (half * 0.5, 0.0), (-half * 0.5, half)]
        };
        let shape = Path::new(|path| {
            path.move_to(Point::new(x + points[0].0, y + points[0].1));
            path.line_to(Point::new(x + points[1].0, y + points[1].1));
            path.line_to(Point::new(x + points[2].0, y + points[2].1));
        });
        let line = Stroke {
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
                .with_color(mix(look.muted, look.accent, status.hover))
                .with_width(look.px(1.6))
        };
        cover(frame);
        frame.stroke(&shape, line);
        if status.focused {
            draw_ring(frame, &look, look.ground, 6.0);
        }
    })
    .on_press(message)
    .padding([0.0, side])
}

/// Takes a line out of its list.
pub fn cross<'a, Message: Clone + 'a>(look: &Look, message: Message) -> Press<'a, Message> {
    let look = *look;
    let side = look.px(26.0);
    Press::new(space(), move |frame: &mut Frame, status: Status| {
        let strength = if status.pressed {
            0.3
        } else {
            0.18 * status.hover
        };
        if strength > 0.0 {
            fill_rounded(frame, 0.0, 7.0, mix(look.ground, look.accent, strength));
        }
        let color = mix(look.muted, look.heading, status.hover);
        let line = Stroke {
            line_cap: LineCap::Round,
            ..Stroke::default().with_color(color).with_width(look.px(1.7))
        };
        let (near, far) = (side * 0.32, side * 0.68);
        for (from, to) in [((near, near), (far, far)), ((far, near), (near, far))] {
            let line_at = Path::line(Point::new(from.0, from.1), Point::new(to.0, to.1));
            frame.stroke(&line_at, line);
        }
    })
    .on_press(message)
    .tab_stop(false)
    .width(side)
    .height(side)
}

/// In the place of a tick box: this line stays where it is.
pub fn lock<'a, Message: 'a>(look: &Look) -> Element<'a, Message> {
    words(look, "\u{f023}", 11.0, look.faint)
        .font(colony_ui::fonts::glyph_font())
        .width(look.px(16.0) + 2.0 * look.px(8.0))
        .align_x(Horizontal::Center)
        .into()
}

/// In the place of a tick box: this line waits next to the bin.
pub fn waits<'a, Message: 'a>(look: &Look) -> Element<'a, Message> {
    words(look, "\u{f1f8}", 12.0, look.text_in(look.accent))
        .font(colony_ui::fonts::glyph_font())
        .width(look.px(16.0) + 2.0 * look.px(8.0))
        .align_x(Horizontal::Center)
        .into()
}

/// A line to write in, as wide as its place.
pub fn field<'a, Message: Clone + 'a>(
    look: &Look,
    example: &str,
    value: &str,
    on_input: impl Fn(String) -> Message + 'a,
) -> text_input::TextInput<'a, Message> {
    let look = *look;
    text_input(example, value)
        .on_input(on_input)
        .size(look.px(13.0).round())
        .font(look.typo.regular)
        .padding(Padding::from([look.px(7.0), look.px(11.0)]))
        .style(move |_theme, status| {
            let focused = matches!(status, text_input::Status::Focused { .. });
            text_input::Style {
                background: look.surface.into(),
                border: border::rounded(8)
                    .color(if focused { look.accent } else { look.line })
                    .width(if focused { 2.0 } else { 1.0 }),
                icon: look.muted,
                placeholder: look.faint,
                value: look.heading,
                selection: mix(look.ground, look.accent, 0.35),
            }
        })
}
