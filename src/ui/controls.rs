//! The texts, the buttons and the bin of the design.

use super::fit::{fit, measure};
use super::look::{Look, mix};
use super::metal::{self, Paint, relief};
use super::press::{Press, Status};
use super::tones::Face;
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

/// The main action of a screen while something is missing: it looks as if it could
/// not be pressed, and `message` shows what it waits for.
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

/// A box to tick, `side` pixels of the design square (kit.py `tick`): a yellow plate
/// when ticked, a hollow otherwise.
pub fn tick_sized<'a, Message: Clone + 'a>(
    look: &Look,
    tick: Tick,
    side: f32,
    message: Message,
) -> Press<'a, Message> {
    tick_lit(look, tick, side, message, false)
}

/// The same, drawn as under the pointer when `lit`: the line it stands in is.
pub fn tick_lit<'a, Message: Clone + 'a>(
    look: &Look,
    tick: Tick,
    side: f32,
    message: Message,
    lit: bool,
) -> Press<'a, Message> {
    let look = *look;
    let side = look.px(side);
    let margin = look.px(4.0);
    Press::new(space(), move |frame: &mut Frame, mut status: Status| {
        if lit {
            status.hover = 1.0;
        }
        let t = &look.tones;
        let at = Point::new(margin, (frame.height() - side) / 2.0);
        let radius = border::radius(side * 0.24);
        let shape = Path::rounded_rectangle(at, Size::new(side, side), radius);
        if tick == Tick::No {
            let fill = if status.pressed {
                mix(t.field, t.accent, 0.5)
            } else {
                mix(t.field, t.accent, 0.25 * status.hover)
            };
            frame.fill(&shape, fill);
            let calm = mix(t.soft, t.surface, 0.25);
            let edge = mix(
                calm,
                t.accent,
                status.hover.max(f32::from(u8::from(status.pressed))),
            );
            let line = Stroke::default()
                .with_color(edge)
                .with_width(look.px(1.6).max(1.5));
            frame.stroke(&shape, line);
        } else {
            frame.fill(&shape, mix(t.accent, Color::WHITE, 0.2 * status.hover));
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
                        .with_color(t.on_accent)
                        .with_width((side * 0.1).max(2.0))
                },
            );
        }
        if status.focused {
            let around = look.px(4.8);
            let ring = Path::rounded_rectangle(
                Point::new(at.x - around, at.y - around),
                Size::new(side + 2.0 * around, side + 2.0 * around),
                border::radius(side * 0.24 + around),
            );
            frame.stroke(&ring, Stroke::default().with_color(t.ink).with_width(2.4));
        }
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
        frame.stroke(&shape, line);
        if status.focused {
            draw_ring(frame, &look, look.ground, 6.0);
        }
    })
    .on_press(message)
    .padding([0.0, side])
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

/// What a plate is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plate {
    /// The main command of a page: the accent.
    Main,
    /// Every other button: raised, with a fine edge.
    Second,
}

/// The colour and the relief of a plate in a state (kit.py `button`).
fn plate_of(look: &Look, kind: Plate, state: Face, height: f32) -> (Color, Paint) {
    let t = &look.tones;
    let colour = match (kind, state) {
        (_, Face::Off) => mix(t.raised, t.surface, 0.62),
        (Plate::Main, Face::Hover) => mix(t.accent, Color::WHITE, 0.30),
        (Plate::Main, Face::Pressed) => mix(t.accent, Color::BLACK, 0.22),
        (Plate::Main, _) => t.accent,
        (Plate::Second, state) => t.face(state),
    };
    let mut paint = relief(
        t,
        if state == Face::Focus {
            Face::Rest
        } else {
            state
        },
    );
    paint.drop = if height < 50.0 { 3.0 } else { 4.0 };
    if paint.shadow > 0.0 {
        paint.shadow = 0.6;
    }
    if kind == Plate::Second && state != Face::Off && !t.strong {
        let towards = if t.dark { t.ink } else { t.matter };
        paint.line = Some(if state == Face::Hover {
            t.accent
        } else {
            mix(colour, towards, if t.dark { 0.16 } else { 0.45 })
        });
        paint.line_width = 1.5;
    }
    (colour, paint)
}

/// Draws the plate of a control under it: its state, and the hover plate over it
/// as the pointer comes.
pub fn plate_under(
    look: &Look,
    kind: Plate,
    corner: f32,
    off: bool,
) -> impl Fn(&mut iced::Renderer, Rectangle, Status) + use<> {
    let look = *look;
    move |renderer, bounds, status| {
        let draw = |renderer: &mut iced::Renderer, state: Face, opacity: f32| {
            let (colour, paint) = plate_of(&look, kind, state, bounds.height);
            let (handle, margin) = metal::plate(
                look.tones,
                look.strong,
                bounds.size(),
                corner,
                colour,
                paint,
                metal::scale(),
            );
            metal::show(renderer, &handle, bounds.expand(margin), opacity);
        };
        if off {
            draw(renderer, Face::Off, 1.0);
        } else if status.pressed {
            draw(renderer, Face::Pressed, 1.0);
        } else {
            draw(renderer, Face::Rest, 1.0);
            if status.hover > 0.0 {
                draw(renderer, Face::Hover, status.hover);
            }
        }
    }
}

/// The words on a plate.
pub fn plate_words(look: &Look, kind: Plate, off: bool) -> Color {
    let t = &look.tones;
    match (kind, off) {
        (_, true) => t.words_on(Face::Off),
        (Plate::Main, false) => t.on_accent,
        (Plate::Second, false) => t.words_on(Face::Rest),
    }
}

/// The colour of an icon on a plate.
pub fn plate_icon(look: &Look, kind: Plate, off: bool) -> Color {
    let t = &look.tones;
    match (kind, off) {
        (_, true) => t.icon_on(Face::Off),
        (Plate::Main, false) => t.on_accent,
        (Plate::Second, false) => t.icon_on(Face::Rest),
    }
}

/// The ring of the keyboard around a plate, in ink.
pub fn plate_ring(frame: &mut Frame, look: &Look, corner: f32) {
    let size = Size::new(frame.width() - 3.0, frame.height() - 3.0);
    let outline = Path::rounded_rectangle(Point::new(1.5, 1.5), size, border::radius(corner));
    let width = if look.strong { 3.5 } else { 3.0 };
    frame.stroke(
        &outline,
        Stroke::default()
            .with_color(look.tones.ink)
            .with_width(width),
    );
}

/// A button of the cadran: a plate, an icon and words. `size` is the size of the
/// words in the design's pixels at text scale 1.
pub fn button<'a, Message: Clone + 'a>(
    look: &Look,
    icon: Option<&'static str>,
    label: impl Into<String>,
    size: f32,
    kind: Plate,
    message: Option<Message>,
) -> Press<'a, Message> {
    let look = *look;
    let off = message.is_none();
    let font = if kind == Plate::Main {
        look.typo.bold
    } else {
        look.typo.medium
    };
    let label = words(&look, label, size, plate_words(&look, kind, off)).font(font);
    let icon_size = (look.px(size) * 1.3).round();
    let gap = (look.px(size) * 0.55).round();
    let mut content = row![].align_y(Vertical::Center);
    if let Some(icon) = icon {
        let color = plate_icon(&look, kind, off);
        content = content.push(super::icons::view(icon, icon_size, look.px(1.6), color));
        content = content.push(space().width(gap));
    }
    let content = content.push(label);
    let corner = look.px(10.0);
    let height = look.px(size * 2.55).round();
    Press::new(content, move |frame: &mut Frame, status: Status| {
        if status.focused {
            plate_ring(frame, &look, corner);
        }
    })
    .under(plate_under(&look, kind, corner, off))
    .on_press_maybe(message)
    .height(height)
    .padding(Padding::from([0.0, look.px(size) * 1.05]))
}

/// How wide a [`double_key`] has to be for its words to be whole.
pub fn double_key_width(look: &Look, title: &str, detail: &str, small: bool) -> f32 {
    let sizes = DoubleKey::of(small);
    let left = look.px(sizes.left);
    let title = super::fit::measure(
        title,
        look.typo.bold,
        look.px(sizes.title).round(),
        f32::MAX,
    );
    let detail = super::fit::measure(
        detail,
        look.typo.regular,
        look.px(sizes.detail).round(),
        f32::MAX,
    );
    left + title.width.max(detail.width).ceil() + look.px(sizes.end_room) + 2.0
}

/// The sizes of a [`double_key`]: main.png's at the scale 1.25 it was drawn with, or
/// those of half.png and short.png (`small`), drawn at 1.
#[derive(Debug, Clone, Copy)]
struct DoubleKey {
    title: f32,
    detail: f32,
    icon: f32,
    icon_x: f32,
    left: f32,
    end: f32,
    end_x: f32,
    end_room: f32,
}

impl DoubleKey {
    fn of(small: bool) -> Self {
        if small {
            Self {
                title: 15.0,
                detail: 15.0,
                icon: 24.0,
                icon_x: 24.0,
                left: 44.0,
                end: 20.0,
                end_x: 19.0,
                end_room: 32.0,
            }
        } else {
            Self {
                title: 13.6,
                detail: 12.0,
                icon: 21.6,
                icon_x: 22.4,
                left: 41.6,
                end: 16.0,
                end_x: 15.2,
                end_room: 26.0,
            }
        }
    }
}

/// A key with two lines beside an icon and a chevron: the disk, what waits. `open`:
/// what it opens is on screen, and its edge is lit (details.png, "page open").
#[expect(clippy::too_many_arguments, reason = "two texts, two icons and a size")]
pub fn double_key<'a, Message: Clone + 'a>(
    look: &Look,
    icon: &'static str,
    title: String,
    detail: String,
    end: &'static str,
    size: Size,
    small: bool,
    open: bool,
    message: Option<Message>,
) -> Press<'a, Message> {
    let look = *look;
    let off = message.is_none();
    let sizes = DoubleKey::of(small);
    let z = sizes.title;
    let icon_size = look.px(sizes.icon);
    let left = look.px(sizes.left);
    let room = (size.width - left - look.px(sizes.end_room)).max(20.0);
    let texts = column![
        one_line(
            &look,
            &title,
            z,
            plate_words(&look, Plate::Second, off),
            room,
            true
        ),
        one_line(
            &look,
            &detail,
            sizes.detail,
            look.tones.soft_on(look.tones.raised),
            room,
            false
        ),
    ];
    let corner = look.px(10.0);
    Press::new(
        row![space().width(left), texts].align_y(Vertical::Center),
        move |frame: &mut Frame, status: Status| {
            let middle = frame.height() / 2.0;
            let color = plate_icon(&look, Plate::Second, off);
            let x = look.px(sizes.icon_x);
            super::icons::draw(
                frame,
                icon,
                Point::new(x, middle),
                icon_size,
                look.px(1.6),
                color,
            );
            let end_at = Point::new(frame.width() - look.px(sizes.end_x), middle);
            super::icons::draw(frame, end, end_at, look.px(sizes.end), look.px(1.8), color);
            if open {
                let inside = Size::new(frame.width() - 2.6, frame.height() - 2.6);
                let edge =
                    Path::rounded_rectangle(Point::new(1.3, 1.3), inside, border::radius(corner));
                let stroke = Stroke::default()
                    .with_color(look.tones.accent)
                    .with_width(2.6);
                frame.stroke(&edge, stroke);
            }
            if status.focused {
                plate_ring(frame, &look, corner);
            }
        },
    )
    .under(plate_under(&look, Plate::Second, corner, off))
    .on_press_maybe(message)
    .align(Horizontal::Left, Vertical::Center)
    .width(size.width)
    .height(size.height)
}
