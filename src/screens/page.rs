//! The page: the explanation and the other pages on a raised surface, lit at its top
//! edge, with its commands on a shelf at its foot.

use crate::app::Message;
use crate::i18n::t;
use crate::ui::controls::{Plate, bold, button, one_line, words};
use crate::ui::fit::{fit, measure};
use crate::ui::look::mix;
use crate::ui::plan::Form;
use crate::ui::{Look, Plan, icons};
use iced::alignment::Vertical;
use iced::widget::canvas::{self, Frame, Geometry, Gradient, Path, Program, Stroke, gradient};
use iced::widget::{Canvas, Space, column, container, pin, row, space, stack, text};
use iced::{Color, Element, Length, Padding, Point, Rectangle, Renderer, Size, Theme, mouse};

/// The room of the shadows around the surface.
const AROUND: f32 = 16.0;

/// The sizes of the page for a form, in pixels of the design at text scale 1: the
/// mock-up's pixels over 1.25 in the wide form (main.png), its pixels in the stacked
/// and short forms (half.png, short.png), where the text scale is 1.
#[derive(Debug, Clone, Copy)]
pub struct Type {
    pub form: Form,
    /// Room on each side of what the page holds, and above it.
    pub side: f32,
    pub top: f32,
    /// The line above the name: where the part is, and its share.
    pub head: f32,
    pub name: f32,
    /// A name of twelve letters or more.
    pub long_name: f32,
    /// The sentence about growth, and the line under it.
    pub sentence: f32,
    pub explain: f32,
    /// "Dans ce dossier", and its rows.
    pub section: f32,
    pub row: f32,
    pub row_pitch: f32,
    /// "153 Gio peuvent partir d'ici", and the lines under it.
    pub heading: f32,
    pub body: f32,
    /// The note beside the main button, and the hint under the chart.
    pub note: f32,
    /// The title of a page of its own ("Ce qui peut partir") and its total.
    pub title: f32,
    /// The main button: words, height, width.
    pub main: (f32, f32, f32),
    /// The other buttons of the foot: words, height.
    pub second: (f32, f32),
    /// Fermer, Retirer, Lesquels: words, height.
    pub small: (f32, f32),
    /// A line of a list of the page: name, line under it, height.
    pub item: (f32, f32, f32),
    /// The free room above and below the rows of the foot.
    pub shelf_pad: f32,
    /// The lines of the list and of the large files (list.png, large.png).
    pub rows: (f32, f32),
}

pub fn margins(look: &Look, plan: &Plan) -> Type {
    sizes(look, plan.form)
}

pub fn sizes(look: &Look, form: Form) -> Type {
    let _ = look;
    // main.png's pixels at text scale 1.25.
    let m = |v: f32| v / 1.25;
    match form {
        Form::Wide => Type {
            form,
            side: m(52.0),
            top: m(30.0),
            head: m(18.0),
            name: m(68.0),
            long_name: m(46.0),
            sentence: m(30.0),
            explain: m(20.0),
            section: m(21.0),
            row: m(20.0),
            row_pitch: m(48.0),
            heading: m(27.0),
            body: m(19.0),
            note: m(17.0),
            title: m(46.0),
            main: (m(20.0), m(72.0), m(424.0)),
            second: (m(18.0), m(52.0)),
            small: (m(17.0), m(44.0)),
            item: (m(20.0), m(17.0), m(84.0)),
            shelf_pad: m(26.0),
            rows: (m(87.0), m(91.0)),
        },
        Form::Stacked => Type {
            form,
            side: 32.0,
            top: 16.0,
            head: 15.0,
            name: 44.0,
            long_name: 32.0,
            sentence: 22.0,
            explain: 16.0,
            section: 17.0,
            row: 15.0,
            row_pitch: 36.0,
            heading: 20.0,
            body: 16.0,
            note: 15.0,
            title: 32.0,
            main: (17.0, 58.0, 330.0),
            second: (16.0, 44.0),
            small: (15.0, 38.0),
            item: (16.0, 14.0, 62.0),
            shelf_pad: 20.0,
            rows: (66.0, 69.0),
        },
        Form::Short | Form::Narrow => Type {
            form,
            side: 28.0,
            top: 18.0,
            head: 14.0,
            name: 38.0,
            long_name: 28.0,
            sentence: 20.0,
            explain: 15.0,
            section: 16.0,
            row: 14.0,
            row_pitch: 32.0,
            heading: 19.0,
            body: 15.0,
            note: 13.0,
            title: 28.0,
            main: (17.0, 54.0, 330.0),
            second: (15.0, 42.0),
            small: (14.0, 36.0),
            item: (15.0, 13.0, 56.0),
            shelf_pad: 16.0,
            // One column has little height: its lines are closer.
            rows: if form == Form::Narrow {
                (50.0, 52.0)
            } else {
                (60.0, 62.0)
            },
        },
    }
}

/// One command of the foot.
#[derive(Debug, Clone)]
pub struct Command {
    pub label: String,
    pub icon: Option<&'static str>,
    /// Without one it is drawn off.
    pub message: Option<Message>,
    /// The yellow one.
    pub main: bool,
}

impl Command {
    pub fn second(label: impl Into<String>, icon: Option<&'static str>, message: Message) -> Self {
        Self {
            label: label.into(),
            icon,
            message: Some(message),
            main: false,
        }
    }

    pub fn main(
        label: impl Into<String>,
        icon: Option<&'static str>,
        message: Option<Message>,
    ) -> Self {
        Self {
            label: label.into(),
            icon,
            message,
            main: true,
        }
    }
}

/// The foot of a page: a title and a sentence, then rows of commands. A row that holds
/// the main command is taller.
#[derive(Debug, Clone, Default)]
pub struct Foot {
    pub title: Option<String>,
    pub sentence: Option<String>,
    pub rows: Vec<Vec<Command>>,
}

impl Foot {
    /// Commands on one row, or two when they do not fit.
    pub fn of(commands: Vec<Command>) -> Self {
        Self {
            rows: vec![commands],
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.title.is_none() && self.rows.iter().all(Vec::is_empty)
    }
}

/// What one foot command needs, as the mock-up's `need`.
fn need(look: &Look, command: &Command, size: f32) -> f32 {
    let font = if command.main {
        look.typo.bold
    } else {
        look.typo.medium
    };
    let words = measure(&command.label, font, look.px(size).round(), f32::MAX).width;
    let icon = if command.icon.is_some() {
        (look.px(size) * 1.85).round()
    } else {
        0.0
    };
    words + icon + look.px(size) * 2.1
}

/// The rows of the foot as they will be laid out in `room`: a row that does not fit
/// goes on two, and a short window always keeps two rows of ordinary commands.
fn laid_rows(look: &Look, kind: &Type, foot: &Foot, room: f32) -> Vec<Vec<Command>> {
    let gap = look.px(10.0);
    let mut rows = Vec::new();
    for row in &foot.rows {
        if row.is_empty() {
            continue;
        }
        let size = |command: &Command| {
            if command.main {
                kind.main.0
            } else {
                kind.second.0
            }
        };
        let needed: f32 = row
            .iter()
            .map(|command| need(look, command, size(command)))
            .sum::<f32>()
            + gap * row.len().saturating_sub(1) as f32;
        let short = matches!(kind.form, Form::Short | Form::Narrow);
        let all_second = row.iter().all(|command| !command.main);
        let split = row.len() > 1 && (needed > room || short && all_second && row.len() > 3);
        if split {
            let half = row.len().div_ceil(2);
            rows.push(row[..half].to_vec());
            rows.push(row[half..].to_vec());
        } else {
            rows.push(row.clone());
        }
    }
    rows
}

/// The height of one row of the foot.
fn row_height(look: &Look, kind: &Type, row: &[Command]) -> f32 {
    if row.iter().any(|command| command.main) {
        look.px(kind.main.1)
    } else {
        look.px(kind.second.1)
    }
}

fn foot_height_in(look: &Look, kind: &Type, foot: &Foot, room: f32) -> f32 {
    if foot.is_empty() {
        return 0.0;
    }
    let rows = laid_rows(look, kind, foot, room);
    let gap = look.px(12.0);
    let mut height = 2.0 * look.px(kind.shelf_pad);
    if let Some(title) = &foot.title {
        height += measure(title, look.typo.bold, look.px(kind.heading).round(), room).height;
        height += look.px(8.0);
    }
    if let Some(sentence) = &foot.sentence {
        height += measure(
            sentence,
            look.typo.regular,
            look.px(kind.body).round(),
            room,
        )
        .height;
        height += look.px(14.0);
    }
    height += rows
        .iter()
        .map(|row| row_height(look, kind, row))
        .sum::<f32>();
    height + gap * rows.len().saturating_sub(1) as f32
}

/// The surface at `at`, holding `content`, with `foot` on its shelf.
pub fn view<'a>(
    look: &Look,
    plan: &Plan,
    at: Rectangle,
    content: Element<'a, Message>,
    foot: Foot,
) -> Element<'a, Message> {
    let kind = sizes(look, plan.form);
    let side = look.px(kind.side);
    let room = at.width - 2.0 * side;
    let foot_height = foot_height_in(look, &kind, &foot, room);
    let surface = Canvas::new(Surface {
        look: *look,
        foot: foot_height,
        around: AROUND,
    })
    .width(at.width + 2.0 * AROUND)
    .height(at.height + 2.0 * AROUND);
    let shelf = (foot_height > 0.0).then(|| {
        container(shelf(look, &kind, foot, room))
            .padding(Padding::from([look.px(kind.shelf_pad), side]))
            .width(at.width)
            .height(foot_height)
    });
    let body = column![
        container(content)
            .padding(
                Padding::new(side)
                    .top(look.px(kind.top))
                    .bottom(look.px(kind.top) * 0.5)
            )
            .width(at.width)
            .height(Length::Fill),
    ]
    .push(shelf);
    let body = container(body).width(at.width).height(at.height);
    stack![
        pin(surface).x(at.x - AROUND).y(at.y - AROUND),
        pin(body).x(at.x).y(at.y),
    ]
    .into()
}

/// A surface without a foot at `at`, holding `content`: the table of the lists.
pub fn table<'a>(
    look: &Look,
    at: Rectangle,
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    let surface = Canvas::new(Surface {
        look: *look,
        foot: 0.0,
        around: AROUND,
    })
    .width(at.width + 2.0 * AROUND)
    .height(at.height + 2.0 * AROUND);
    let body = container(content).width(at.width).height(at.height);
    stack![
        pin(surface).x(at.x - AROUND).y(at.y - AROUND),
        pin(body).x(at.x).y(at.y),
    ]
    .into()
}

/// The same in a column: the surface keeps a little room for its shadows inside the
/// place it is given.
pub fn table_in_place<'a>(look: &Look, content: Element<'a, Message>) -> Element<'a, Message> {
    const IN_PLACE: f32 = 6.0;
    let surface = Canvas::new(Surface {
        look: *look,
        foot: 0.0,
        around: IN_PLACE,
    })
    .width(Length::Fill)
    .height(Length::Fill);
    stack![
        surface,
        container(content)
            .padding(IN_PLACE)
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .into()
}

/// What stands on the shelf: its title and sentence, then the rows of commands, each
/// command as wide as its words and the rest of the row shared out.
fn shelf<'a>(look: &Look, kind: &Type, foot: Foot, room: f32) -> Element<'a, Message> {
    let rows = laid_rows(look, kind, &foot, room);
    let mut shelf = column![];
    if let Some(title) = foot.title {
        shelf = shelf.push(bold(look, title, kind.heading, look.tones.ink));
        shelf = shelf.push(space().height(look.px(8.0)));
    }
    if let Some(sentence) = foot.sentence {
        shelf = shelf.push(words(look, sentence, kind.body, look.tones.soft));
        shelf = shelf.push(space().height(look.px(14.0)));
    }
    let count = rows.len();
    for (index, line) in rows.into_iter().enumerate() {
        let height = row_height(look, kind, &line);
        let mut buttons = row![].spacing(look.px(10.0));
        for command in line {
            let size = if command.main {
                kind.main.0
            } else {
                kind.second.0
            };
            let share = need(look, &command, size).round().max(1.0) as u16;
            let plate = if command.main {
                Plate::Main
            } else {
                Plate::Second
            };
            let press = button(
                look,
                command.icon,
                command.label,
                size,
                plate,
                command.message,
            )
            .width(Length::FillPortion(share))
            .height(height);
            buttons = buttons.push(press);
        }
        shelf = shelf.push(buttons);
        if index + 1 < count {
            shelf = shelf.push(space().height(look.px(12.0)));
        }
    }
    shelf.into()
}

/// The empty room of a page without its foot, for what it holds.
pub fn inner(look: &Look, plan: &Plan, at: Rectangle, foot: &Foot) -> Size {
    let kind = sizes(look, plan.form);
    let side = look.px(kind.side);
    let foot = foot_height_in(look, &kind, foot, at.width - 2.0 * side);
    Size::new(
        (at.width - 2.0 * side).max(0.0),
        (at.height - look.px(kind.top) * 1.5 - foot).max(0.0),
    )
}

// What the pages are made of.

/// The line above the name: an icon, where the part is, and its share at the right.
pub fn head_line<'a>(
    look: &Look,
    kind: &Type,
    icon: &'static str,
    icon_color: iced::Color,
    place: &str,
    share: &str,
    width: f32,
) -> Element<'a, Message> {
    let size = kind.head;
    let icon_size = look.px(size * 1.39).round();
    let gap = look.px(size * 0.55);
    let share_width = measure(share, look.typo.regular, look.px(size).round(), f32::MAX).width;
    let room = (width - icon_size - gap - share_width - look.px(16.0)).max(0.0);
    row![
        icons::view(icon, icon_size, look.px(1.6), icon_color),
        space().width(gap),
        one_line(look, place, size, look.tones.soft, room, false),
        space().width(Length::Fill),
        words(look, share.to_string(), size, look.tones.soft),
    ]
    .align_y(Vertical::Center)
    .width(width)
    .into()
}

/// The name and the size, large, on one line: a long name is written smaller, and
/// shortened in its middle when it still does not fit.
pub fn name_line<'a>(
    look: &Look,
    kind: &Type,
    name: &str,
    size: &str,
    width: f32,
) -> Element<'a, Message> {
    let (z, room) = name_size(look, kind, name, size, width);
    let name = fit(name, look.typo.bold, look.px(z).round(), room, 1);
    row![
        bold(look, name, z, look.tones.ink).wrapping(text::Wrapping::None),
        space().width(Length::Fill),
        words(look, size.to_string(), z, look.tones.ink).wrapping(text::Wrapping::None),
    ]
    .align_y(Vertical::Bottom)
    .width(width)
    .into()
}

/// The size of the words of [`name_line`], and the room left for the name.
pub fn name_size(look: &Look, kind: &Type, name: &str, size: &str, width: f32) -> (f32, f32) {
    let room_at = |z: f32| {
        let taken = measure(size, look.typo.regular, look.px(z).round(), f32::MAX).width;
        width - taken - look.px(z * 0.5)
    };
    let fits =
        |z: f32| measure(name, look.typo.bold, look.px(z).round(), f32::MAX).width <= room_at(z);
    let long = name.chars().count() >= 12;
    let z = if !long && fits(kind.name) {
        kind.name
    } else {
        kind.long_name
    };
    (z, room_at(z).max(0.0))
}

/// The height of [`name_line`].
pub fn name_height(look: &Look, kind: &Type, name: &str, size: &str, width: f32) -> f32 {
    let (z, _) = name_size(look, kind, name, size, width);
    (look.px(z).round() * 1.3).ceil()
}

/// What a page of its own starts with: where it looks, and the way back.
pub fn closing<'a>(look: &Look, kind: &Type, place: &str, width: f32) -> Element<'a, Message> {
    let close = small_button(
        look,
        kind,
        Some("cross"),
        t("close"),
        Some(Message::CloseSide),
    );
    let room = width - look.px(140.0);
    row![
        one_line(look, place, kind.head, look.tones.soft, room, false),
        space().width(Length::Fill),
        close,
    ]
    .align_y(Vertical::Center)
    .width(width)
    .into()
}

/// The title of a page of its own, and its total at the right.
pub fn title_line<'a>(
    look: &Look,
    kind: &Type,
    title: &str,
    total: Option<&str>,
    width: f32,
) -> Element<'a, Message> {
    let total_width = total.map_or(0.0, |total| {
        measure(
            total,
            look.typo.regular,
            look.px(kind.title).round(),
            f32::MAX,
        )
        .width
            + look.px(kind.title * 0.5)
    });
    let room = (width - total_width).max(0.0);
    let z = if measure(title, look.typo.bold, look.px(kind.title).round(), f32::MAX).width <= room {
        kind.title
    } else {
        kind.heading
    };
    let title = fit(title, look.typo.bold, look.px(z).round(), room, 2);
    row![bold(look, title, z, look.tones.ink).width(room)]
        .push(total.map(|total| words(look, total.to_string(), kind.title, look.tones.ink)))
        .align_y(Vertical::Bottom)
        .width(width)
        .into()
}

/// A title inside the page: "Dans ce dossier".
pub fn section<'a>(look: &Look, kind: &Type, text: impl Into<String>) -> Element<'a, Message> {
    bold(look, text, kind.section, look.tones.ink).into()
}

/// A larger one: "153 Gio peuvent partir d'ici".
pub fn heading<'a>(look: &Look, kind: &Type, text: impl Into<String>) -> Element<'a, Message> {
    bold(look, text, kind.heading, look.tones.ink)
        .width(Length::Fill)
        .into()
}

/// A sentence of the page, in ink or in the softer colour.
pub fn said<'a>(
    look: &Look,
    size: f32,
    text: impl Into<String>,
    soft: bool,
) -> Element<'a, Message> {
    let color = if soft {
        look.tones.soft
    } else {
        look.tones.ink
    };
    words(look, text, size, color).width(Length::Fill).into()
}

/// The line between two parts of the page.
pub fn rule<'a>(look: &Look) -> Element<'a, Message> {
    let line = look.tones.line;
    container(Space::new())
        .width(Length::Fill)
        .height(1.5)
        .style(move |_theme| container::background(line))
        .into()
}

/// A sentence that leads somewhere: underlined under the pointer.
pub fn text_link<'a>(
    look: &Look,
    label: impl Into<String>,
    size: f32,
    color: Color,
    message: Message,
) -> crate::ui::Press<'a, Message> {
    let look = *look;
    let label = words(&look, label, size, color);
    crate::ui::Press::new(
        label,
        move |frame: &mut Frame, status: crate::ui::press::Status| {
            if status.hover > 0.0 || status.pressed {
                let width = frame.width() * status.hover.max(f32::from(u8::from(status.pressed)));
                let at = Point::new(0.0, frame.height() - 2.0);
                frame.fill_rectangle(at, Size::new(width, 1.5), look.tones.accent);
            }
            if status.focused {
                crate::ui::controls::draw_ring(frame, &look, look.tones.surface, 6.0);
            }
        },
    )
    .on_press(message)
}

/// A plate of one colour, as wide as its place: a part of a whole.
pub fn plain_bar<'a>(look: &Look, color: Color, height: f32) -> Element<'a, Message> {
    let radius = look.px(5.6);
    container(Space::new())
        .width(Length::Fill)
        .height(height)
        .style(move |_theme| container::background(color).border(iced::border::rounded(radius)))
        .into()
}

/// A bar to scale: a hollow, the share of the part, and what grew in it at its end.
pub fn bar<'a>(
    look: &Look,
    share: f32,
    grown: f32,
    grew: bool,
    width: f32,
    height: f32,
) -> Element<'a, Message> {
    Canvas::new(Bar {
        look: *look,
        share,
        grown,
        grew,
    })
    .width(width)
    .height(height)
    .into()
}

struct Bar {
    look: Look,
    share: f32,
    grown: f32,
    grew: bool,
}

impl<Message> Program<Message> for Bar {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let t = &self.look.tones;
        let mut frame = Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let radius = (h * 0.3).min(4.0);
        frame.fill(
            &Path::rounded_rectangle(Point::ORIGIN, Size::new(w, h), radius.into()),
            t.well,
        );
        let filled = (w * self.share.clamp(0.0, 1.0)).max(if self.share > 0.0 { h } else { 0.0 });
        let body = if self.grew { t.fed } else { t.rank(0.85) };
        if filled > 0.0 {
            frame.fill(
                &Path::rounded_rectangle(Point::ORIGIN, Size::new(filled, h), radius.into()),
                body,
            );
        }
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

/// A line of a list of the page: lit under the pointer, a short accent mark when the
/// arrows are on it, a warm plate when it is ticked. `from` leaves the room of its
/// indent unlit.
pub fn line<'a>(
    look: &Look,
    content: impl Into<Element<'a, Message>>,
    height: f32,
    is_chosen: bool,
    lit: bool,
    from: f32,
    message: Message,
) -> crate::ui::Press<'a, Message> {
    let look = *look;
    crate::ui::Press::new(
        content,
        move |frame: &mut Frame, status: crate::ui::press::Status| {
            let t = &look.tones;
            let warm = mix(t.surface, mix(t.accent, t.growth, 0.4), 0.15);
            let strength = if status.pressed {
                0.22
            } else if is_chosen {
                0.12
            } else {
                0.07 * status.hover
            };
            let base = if lit { warm } else { t.surface };
            let fill = mix(base, t.accent, strength);
            let at = Point::new(from, look.px(3.0));
            let size = Size::new(
                (frame.width() - from).max(0.0),
                frame.height() - look.px(6.0),
            );
            if lit || strength > 0.0 {
                let shape = Path::rounded_rectangle(at, size, look.px(8.0).into());
                frame.fill(&shape, fill);
            }
            if is_chosen {
                let mark = Path::rounded_rectangle(
                    Point::new(from, look.px(9.0)),
                    Size::new(look.px(3.0), frame.height() - look.px(18.0)),
                    look.px(1.5).into(),
                );
                frame.fill(&mark, t.accent);
            }
            if status.focused {
                crate::ui::controls::draw_ring(frame, &look, t.surface, 8.0);
            }
        },
    )
    .tab_stop(false)
    .on_press(message)
    .align(iced::alignment::Horizontal::Left, Vertical::Center)
    .width(Length::Fill)
    .height(height)
}

/// A switch in a hollow: the choice that holds is raised, with an accent edge.
pub fn switch<'a, const N: usize>(
    look: &Look,
    kind: &Type,
    choices: [(String, bool, Message); N],
    width: f32,
) -> Element<'a, Message> {
    let look_copy = *look;
    let size = kind.small.0;
    let height = look.px(kind.small.1) - look.px(8.0);
    let mut buttons = row![].spacing(look.px(2.0));
    let pad = look.px(24.0);
    let needs: Vec<f32> = choices
        .iter()
        .map(|(label, _, _)| {
            measure(label, look.typo.bold, look.px(size).round(), f32::MAX).width + pad + 4.0
        })
        .collect();
    let total: f32 = needs.iter().sum::<f32>() + look.px(8.0 + 2.0 * N as f32);
    // Each as wide as its words; cut in the same measure when they do not fit.
    let scale = if total > width { width / total } else { 1.0 };
    for ((label, holds, message), need) in choices.into_iter().zip(needs) {
        let room = need * scale;
        let color = if holds {
            look.tones.ink
        } else {
            look.tones.soft
        };
        let font = if holds {
            look.typo.bold
        } else {
            look.typo.medium
        };
        let words = one_line(look, &label, size, color, room - pad, holds).font(font);
        let look = look_copy;
        let press = crate::ui::Press::new(
            words,
            move |frame: &mut Frame, status: crate::ui::press::Status| {
                let t = &look.tones;
                let shape = Path::rounded_rectangle(
                    Point::new(1.0, 1.0),
                    Size::new(frame.width() - 2.0, frame.height() - 2.0),
                    look.px(7.2).into(),
                );
                if holds {
                    frame.fill(&shape, t.raised);
                    frame.stroke(
                        &shape,
                        Stroke::default().with_color(t.accent).with_width(2.0),
                    );
                } else if status.hover > 0.0 || status.pressed {
                    let strength = if status.pressed {
                        0.2
                    } else {
                        0.1 * status.hover
                    };
                    frame.fill(&shape, mix(t.well, t.accent, strength));
                }
                if status.focused {
                    crate::ui::controls::plate_ring(frame, &look, look.px(7.2));
                }
            },
        )
        .on_press(message)
        .padding(Padding::from([0.0, look.px(12.0)]))
        .height(height);
        buttons = buttons.push(press);
    }
    let well = look.tones.well;
    let line = mix(look.tones.line, look.tones.ground, 0.2);
    container(buttons)
        .padding(look.px(3.2))
        .style(move |_theme| {
            container::background(well).border(iced::border::rounded(9.6).color(line).width(1.5))
        })
        .into()
}

/// A chip of a filter: raised at rest, yellow when it holds (details.png "Filtre").
pub fn chip<'a>(
    look: &Look,
    kind: &Type,
    label: &str,
    holds: bool,
    message: Message,
) -> Element<'a, Message> {
    let plate = if holds { Plate::Main } else { Plate::Second };
    button(
        look,
        None,
        label.to_string(),
        kind.small.0,
        plate,
        Some(message),
    )
    .height(look.px(kind.small.1))
    .into()
}

/// The yellow button of the page.
pub fn main_button<'a>(
    look: &Look,
    kind: &Type,
    icon: Option<&'static str>,
    label: impl Into<String>,
    message: Option<Message>,
) -> crate::ui::Press<'a, Message> {
    button(look, icon, label, kind.main.0, Plate::Main, message).height(look.px(kind.main.1))
}

/// An ordinary button of the page, as high as the main one.
pub fn second_button<'a>(
    look: &Look,
    kind: &Type,
    icon: Option<&'static str>,
    label: impl Into<String>,
    message: Option<Message>,
) -> crate::ui::Press<'a, Message> {
    button(look, icon, label, kind.second.0, Plate::Second, message).height(look.px(kind.main.1))
}

/// Fermer, Retirer, Remettre, Lesquels.
pub fn small_button<'a>(
    look: &Look,
    kind: &Type,
    icon: Option<&'static str>,
    label: impl Into<String>,
    message: Option<Message>,
) -> crate::ui::Press<'a, Message> {
    button(look, icon, label, kind.small.0, Plate::Second, message).height(look.px(kind.small.1))
}

/// The drawing of the surface: three soft shadows, a face lit from above, an edge
/// lit at its top, the shelf.
struct Surface {
    look: Look,
    foot: f32,
    /// The room left around it for its shadows.
    around: f32,
}

impl<Message> Program<Message> for Surface {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let t = &self.look.tones;
        let mut frame = Frame::new(renderer, bounds.size());
        let around = self.around;
        let (w, h) = (bounds.width - 2.0 * around, bounds.height - 2.0 * around);
        let at = Point::new(around, around);
        let dark_shade = if t.dark { Color::BLACK } else { t.matter };
        if !self.look.strong {
            for (e, o) in [(14.0, 0.10), (8.0, 0.14), (3.0, 0.20)] {
                let shadow = Path::rounded_rectangle(
                    Point::new(at.x - e * 0.3, at.y + e * 0.9),
                    Size::new(w + e * 0.6, h - e * 0.9),
                    (20.0 + e * 0.3).into(),
                );
                let alpha = if t.dark { o } else { o * 0.5 };
                frame.fill(
                    &shadow,
                    Color {
                        a: alpha,
                        ..dark_shade
                    },
                );
            }
        }
        let face = Path::rounded_rectangle(at, Size::new(w, h), 18.0.into());
        let top = mix(t.surface, t.raised, 0.30);
        let fill = Gradient::Linear(
            gradient::Linear::new(at, Point::new(at.x, at.y + h))
                .add_stop(0.0, top)
                .add_stop(0.22, t.surface)
                .add_stop(1.0, t.surface),
        );
        frame.fill(&face, fill);
        if self.foot > 0.0 {
            let y = at.y + h - self.foot;
            let shelf = Path::new(|path| {
                let r = 16.5;
                path.move_to(Point::new(at.x + 1.5, y));
                path.line_to(Point::new(at.x + w - 1.5, y));
                path.line_to(Point::new(at.x + w - 1.5, at.y + h - r - 1.5));
                path.arc_to(
                    Point::new(at.x + w - 1.5, at.y + h - 1.5),
                    Point::new(at.x + w - r - 1.5, at.y + h - 1.5),
                    r,
                );
                path.line_to(Point::new(at.x + r + 1.5, at.y + h - 1.5));
                path.arc_to(
                    Point::new(at.x + 1.5, at.y + h - 1.5),
                    Point::new(at.x + 1.5, at.y + h - r - 1.5),
                    r,
                );
                path.close();
            });
            frame.fill(
                &shelf,
                mix(t.surface, dark_shade, if t.dark { 0.24 } else { 0.13 }),
            );
            let line = Path::rectangle(Point::new(at.x + 1.5, y), Size::new(w - 3.0, 1.5));
            frame.fill(
                &line,
                mix(t.surface, dark_shade, if t.dark { 0.5 } else { 0.4 }),
            );
        }
        let lit = if t.dark {
            mix(t.surface, t.ink, 0.36)
        } else {
            Color::WHITE
        };
        let edge = if t.dark {
            mix(t.surface, t.line, 0.6)
        } else {
            t.line
        };
        let edge = if self.look.strong { t.ink } else { edge };
        let stroke = Gradient::Linear(
            gradient::Linear::new(at, Point::new(at.x, at.y + h))
                .add_stop(0.0, if self.look.strong { edge } else { lit })
                .add_stop(0.05, edge)
                .add_stop(1.0, edge),
        );
        let outline = Path::rounded_rectangle(
            Point::new(at.x + 0.9, at.y + 0.9),
            Size::new(w - 1.8, h - 1.8),
            17.1.into(),
        );
        frame.stroke(
            &outline,
            Stroke {
                style: canvas::Style::Gradient(stroke),
                width: if self.look.strong { 2.0 } else { 1.8 },
                ..Stroke::default()
            },
        );
        vec![frame.into_geometry()]
    }
}
