//! The small chart of the call-out: the size of a folder at each analysis.

use super::look::{Look, mix};
use crate::engine::history::Point as Mark;
use crate::i18n::t_with;
use crate::wording;
use iced::advanced::text::Alignment;
use iced::alignment::Vertical;
use iced::widget::canvas::{self, Event, Frame, Geometry, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Theme, mouse};

pub struct Chart {
    look: Look,
    marks: Vec<Mark>,
    color: Color,
    /// Of the drawing, in pixels of the design.
    height: f32,
    now: i64,
}

/// The height of the drawing in the design, and the least that says something.
pub const HEIGHT: std::ops::RangeInclusive<f32> = 42.0..=90.0;
/// The height of the dates under it.
pub const DATES: f32 = 26.0;

/// `marks` go from the oldest to the latest. There are at least two of them.
pub fn chart<'a, Message: 'a>(
    look: &Look,
    marks: Vec<Mark>,
    color: Color,
    height: f32,
    now: i64,
) -> Element<'a, Message> {
    canvas::Canvas::new(Chart {
        look: *look,
        marks,
        color,
        height,
        now,
    })
    .width(Length::Fill)
    .height(look.px(height + DATES))
    .into()
}

impl Chart {
    /// Where each mark is. The lowest one stays above the edge, so that a
    /// small folder does not look empty.
    fn points(&self, width: f32, height: f32) -> Vec<Point> {
        let sizes = || self.marks.iter().map(|mark| mark.size as f32);
        let (least, most) = (
            sizes().fold(f32::MAX, f32::min),
            sizes().fold(0.0, f32::max),
        );
        let (first, last) = (self.marks[0].date, self.marks[self.marks.len() - 1].date);
        let (time, range) = ((last - first).max(1) as f32, most - least);
        self.marks
            .iter()
            .map(|mark| {
                let part = if range > 0.0 {
                    (mark.size as f32 - least) / range
                } else {
                    0.5
                };
                Point::new(
                    (mark.date - first) as f32 / time * width,
                    height * (0.83 - 0.8 * part),
                )
            })
            .collect()
    }

    /// The mark nearest to the pointer.
    fn under(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<usize> {
        let at = cursor.position_in(bounds)?;
        let points = self.points(bounds.width, bounds.height);
        (0..points.len()).min_by(|a, b| {
            let far = |index: &usize| (points[*index].x - at.x).abs();
            far(a).total_cmp(&far(b))
        })
    }
}

impl<Message> canvas::Program<Message> for Chart {
    type State = Option<usize>;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) = event
        else {
            return None;
        };
        let under = self.under(bounds, cursor);
        (std::mem::replace(state, under) != under).then(canvas::Action::request_redraw)
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let look = &self.look;
        let mut frame = Frame::new(renderer, bounds.size());
        let height = look.px(self.height);
        let width = bounds.width;
        let points = self.points(width, height);

        let area = Path::new(|path| {
            path.move_to(Point::new(0.0, height));
            for point in &points {
                path.line_to(*point);
            }
            path.line_to(Point::new(width, height));
            path.close();
        });
        frame.fill(&area, mix(look.ground, self.color, 0.2));
        let line = Path::new(|path| {
            path.move_to(points[0]);
            for point in &points[1..] {
                path.line_to(*point);
            }
        });
        frame.stroke(
            &line,
            Stroke {
                line_cap: LineCap::Butt,
                line_join: LineJoin::Round,
                ..Stroke::default()
                    .with_color(self.color)
                    .with_width(3.0 * look.zoom.min(1.5))
            },
        );

        let mut write = |content: String, x: f32, align_x: Alignment| {
            frame.fill_text(canvas::Text {
                content,
                position: Point::new(x, height + look.px(DATES) - look.px(4.0)),
                color: look.faint,
                size: look.px(12.0).into(),
                font: look.typo.regular,
                align_x,
                align_y: Vertical::Bottom,
                ..canvas::Text::default()
            });
        };
        if let Some(index) = state.filter(|index| *index < points.len()) {
            let mark = self.marks[index];
            let (day, size) = (wording::day(mark.date, self.now), wording::size(mark.size));
            let text = t_with("chart_point", &[("day", &day), ("size", &size)]);
            write(text, width / 2.0, Alignment::Center);
            let point = points[index];
            let line = Path::line(point, Point::new(point.x, height));
            let faint = Stroke::default().with_color(self.color).with_width(1.0);
            frame.stroke(&line, faint);
            frame.fill(&Path::circle(point, look.px(5.0)), self.color);
        } else {
            write(
                wording::day(self.marks[0].date, self.now),
                0.0,
                Alignment::Left,
            );
            let last = self.marks[self.marks.len() - 1].date;
            write(wording::day(last, self.now), width, Alignment::Right);
        }
        vec![frame.into_geometry()]
    }
}
