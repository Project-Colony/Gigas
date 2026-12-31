//! The page: the explanation and the other pages on a raised surface, lit at its top
//! edge, with its commands on a shelf at its foot.

use crate::app::Message;
use crate::ui::controls::{Plate, button};
use crate::ui::fit::measure;
use crate::ui::look::mix;
use crate::ui::plan::Form;
use crate::ui::{Look, Plan};
use iced::widget::canvas::{self, Frame, Geometry, Gradient, Path, Program, Stroke, gradient};
use iced::widget::{Canvas, column, container, pin, row, stack};
use iced::{Color, Element, Length, Padding, Point, Rectangle, Renderer, Size, Theme, mouse};

/// The room of the shadows around the surface.
const AROUND: f32 = 16.0;

/// The margins of the page and the height of one row of its foot, for a form.
pub struct Margins {
    /// Room on each side of what the page holds.
    pub side: f32,
    pub top: f32,
    pub foot_row: f32,
    pub button: f32,
    pub words: f32,
}

pub fn margins(look: &Look, plan: &Plan) -> Margins {
    let s = look.typo.scale;
    match plan.form {
        Form::Wide => Margins {
            side: 41.6 * s,
            top: 26.0 * s,
            foot_row: 83.2 * s,
            button: 41.6 * s,
            words: 14.4,
        },
        Form::Stacked => Margins {
            side: 32.0 * s,
            top: 22.0 * s,
            foot_row: 84.0 * s,
            button: 44.0 * s,
            words: 16.0,
        },
        Form::Short | Form::Narrow => Margins {
            side: 28.0 * s,
            top: 18.0 * s,
            foot_row: 58.0 * s,
            button: 42.0 * s,
            words: 15.0,
        },
    }
}

/// The surface at `at`, holding `content`, with `foot` on its shelf.
pub fn view<'a>(
    look: &Look,
    plan: &Plan,
    at: Rectangle,
    content: Element<'a, Message>,
    foot: Vec<(String, Option<&'static str>, Message)>,
) -> Element<'a, Message> {
    let margins = margins(look, plan);
    let room = at.width - 2.0 * margins.side;
    let rows = foot_rows(look, &margins, &foot, room);
    // A short window keeps room for two rows, so that the page above keeps its height
    // between a day of the past and today.
    let short = margins.foot_row < 60.0 * look.typo.scale;
    let count = if short && !rows.is_empty() {
        2
    } else {
        rows.len()
    };
    let foot_height = if count == 0 {
        0.0
    } else {
        count as f32 * margins.foot_row - (count - 1) as f32 * margins.foot_row * 0.2
    };
    let surface = Canvas::new(Surface {
        look: *look,
        foot: foot_height,
    })
    .width(at.width + 2.0 * AROUND)
    .height(at.height + 2.0 * AROUND);
    let mut shelf = column![].spacing(margins.foot_row * 0.18);
    for line in rows {
        let mut buttons = row![].spacing(look.px(10.0));
        for (label, icon, message) in line {
            // Each takes room for its words, and the rest is shared.
            let words = measure(
                &label,
                look.typo.medium,
                look.px(margins.words).round(),
                f32::MAX,
            )
            .width;
            let share = (words + look.px(margins.words) * 4.0).round().max(1.0) as u16;
            let press = button(
                look,
                icon,
                label,
                margins.words,
                Plate::Second,
                Some(message),
            )
            .width(Length::FillPortion(share))
            .height(margins.button);
            buttons = buttons.push(press);
        }
        shelf = shelf.push(buttons);
    }
    let shelf = container(shelf)
        .padding(Padding::from([0.0, margins.side]))
        .center_y(foot_height)
        .width(at.width);
    let body = column![
        container(content)
            .padding(
                Padding::new(margins.side)
                    .top(margins.top)
                    .bottom(margins.top * 0.5)
            )
            .width(at.width)
            .height(Length::Fill),
    ]
    .push((foot_height > 0.0).then_some(shelf));
    let body = container(body).width(at.width).height(at.height);
    stack![
        pin(surface).x(at.x - AROUND).y(at.y - AROUND),
        pin(body).x(at.x).y(at.y),
    ]
    .into()
}

/// The commands of the foot in rows: one when they fit, two otherwise.
fn foot_rows(
    look: &Look,
    margins: &Margins,
    foot: &[(String, Option<&'static str>, Message)],
    room: f32,
) -> Vec<Vec<(String, Option<&'static str>, Message)>> {
    if foot.is_empty() {
        return Vec::new();
    }
    let size = look.px(margins.words).round();
    let need = |items: &[(String, Option<&'static str>, Message)]| {
        items
            .iter()
            .map(|(label, _, _)| {
                measure(label, look.typo.medium, size, f32::MAX).width + size * 4.0
            })
            .sum::<f32>()
            + look.px(10.0) * items.len().saturating_sub(1) as f32
    };
    // The same number of rows whatever the page says, so that what is above keeps
    // its height: two in a short window, one elsewhere unless the words cannot fit.
    let short = margins.foot_row < 60.0 * look.typo.scale;
    if foot.len() < 2 || !short && need(foot) <= room * 1.15 {
        return vec![foot.to_vec()];
    }
    let half = foot.len().div_ceil(2);
    vec![foot[..half].to_vec(), foot[half..].to_vec()]
}

/// The empty room of a page without its foot, for what it holds.
pub fn inner(look: &Look, plan: &Plan, at: Rectangle, has_foot: bool) -> Size {
    let margins = margins(look, plan);
    let short = margins.foot_row < 60.0 * look.typo.scale;
    let foot = match (has_foot, short) {
        (false, _) => 0.0,
        (true, false) => margins.foot_row,
        (true, true) => 1.8 * margins.foot_row,
    };
    Size::new(
        (at.width - 2.0 * margins.side).max(0.0),
        (at.height - margins.top * 1.5 - foot).max(0.0),
    )
}

/// The drawing of the surface: three soft shadows, a face lit from above, an edge
/// lit at its top, the shelf.
struct Surface {
    look: Look,
    foot: f32,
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
        let (w, h) = (bounds.width - 2.0 * AROUND, bounds.height - 2.0 * AROUND);
        let at = Point::new(AROUND, AROUND);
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
