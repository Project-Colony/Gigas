//! The small chart of the call-out: the size of a folder at each analysis, with
//! a handle that goes back in time.

use super::fit::measure;
use super::focus::Focus;
use super::look::{Look, mix};
use super::press::{cover, paint};
use crate::engine::history::Point as Mark;
use crate::i18n::{t, t_with};
use crate::wording;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{Alignment, Shaping};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, renderer};
use iced::alignment::Vertical;
use iced::keyboard::{self, Key, key::Named};
use iced::widget::Id;
use iced::widget::canvas::{self, Frame, LineCap, LineJoin, Path, Stroke};
use iced::{
    Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, border, touch, window,
};

/// The height of the drawing in the design, and the least that says something.
pub const HEIGHT: std::ops::RangeInclusive<f32> = 42.0..=90.0;
/// The height of the dates under it.
pub const DATES: f32 = 26.0;
/// The size of the handle, which sits on the line under the drawing.
const HANDLE: Size = Size::new(9.0, 15.0);

/// The name of the chart, for the keyboard.
pub const HANDLE_ID: &str = "chart";

pub struct Chart<'a, Message> {
    pub look: Look,
    /// From the oldest to the latest. There are at least two of them.
    pub marks: Vec<Mark>,
    pub color: Color,
    /// Of the drawing, in pixels of the design.
    pub height: f32,
    pub now: i64,
    /// The analysis on screen. The last one is today.
    pub shown: usize,
    /// The one that today is compared with.
    pub compared: Option<usize>,
    /// The handle went to the analysis of this mark.
    pub on_move: Box<dyn Fn(Mark) -> Message + 'a>,
}

#[derive(Debug, Default)]
struct State {
    focus: Focus,
    hover: Option<usize>,
    held: bool,
}

impl<Message> Chart<'_, Message> {
    /// Where each mark is. The lowest one stays above the edge, so that a small folder
    /// does not look empty, and the highest one has room for the ring around it.
    fn points(&self, width: f32, height: f32) -> Vec<Point> {
        let sizes = || self.marks.iter().map(|mark| mark.size as f32);
        let (least, most) = (
            sizes().fold(f32::MAX, f32::min),
            sizes().fold(0.0, f32::max),
        );
        let (first, last) = (self.marks[0].date, self.marks[self.marks.len() - 1].date);
        let (time, range) = ((last - first).max(1) as f32, most - least);
        let (top, bottom) = (self.look.px(6.0), height * 0.83);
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
                    bottom - (bottom - top) * part,
                )
            })
            .collect()
    }

    /// The mark nearest to the pointer, which may have left the chart.
    fn nearest(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<usize> {
        let at = cursor.land().position()?.x - bounds.x;
        let points = self.points(bounds.width, bounds.height);
        let far = |index: &usize| (points[*index].x - at).abs();
        (0..points.len()).min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    fn go_to<'m>(&self, mark: usize, shell: &mut Shell<'m, Message>) {
        if mark != self.shown {
            shell.publish((self.on_move)(self.marks[mark]));
        }
    }

    fn line(&self, color: Color, width: f32) -> Stroke<'static> {
        Stroke {
            line_cap: LineCap::Butt,
            line_join: LineJoin::Round,
            ..Stroke::default().with_color(color).with_width(width)
        }
    }

    /// The marks between two gaps, each with the strength of its colour.
    fn draw_curve(&self, frame: &mut Frame, points: &[Point], height: f32) {
        let look = &self.look;
        let width = 3.0 * look.zoom.min(1.5);
        let starts: Vec<_> = (0..points.len())
            .filter(|index| *index == 0 || self.marks[*index].after_a_gap)
            .chain([points.len()])
            .collect();
        for run in starts.windows(2) {
            let run = run[0]..run[1];
            // What is after the day on screen steps back.
            let shown = self.shown.clamp(run.start, run.end - 1);
            for (part, strength) in [(run.start..shown + 1, 1.0), (shown..run.end, 0.3)] {
                let is_ahead = strength < 1.0;
                if (is_ahead && self.shown + 1 >= run.end) || (!is_ahead && self.shown < run.start)
                {
                    continue;
                }
                let points = &points[part];
                let color = mix(look.ground, self.color, strength);
                let (first, last) = (points[0], points[points.len() - 1]);
                if points.len() == 1 {
                    if run.len() == 1 {
                        frame.fill(&Path::circle(first, width), color);
                    }
                    continue;
                }
                let area = Path::new(|path| {
                    path.move_to(Point::new(first.x, height));
                    for point in points {
                        path.line_to(*point);
                    }
                    path.line_to(Point::new(last.x, height));
                    path.close();
                });
                frame.fill(&area, mix(look.ground, self.color, 0.2 * strength));
                let line = Path::new(|path| {
                    path.move_to(first);
                    for point in &points[1..] {
                        path.line_to(*point);
                    }
                });
                frame.stroke(&line, self.line(color, width));
            }
        }
    }

    /// What a press does with the mark under the pointer, when it has room.
    fn hint_of(&self, index: usize, text: String, width: f32) -> String {
        if index == self.shown {
            return text;
        }
        let is_today = index + 1 == self.marks.len();
        let hint = t(if is_today { "hint_today" } else { "chart_go" });
        let whole = format!("{text} ({hint})");
        let (font, size) = (self.look.typo.regular, self.look.px(12.0));
        if measure(&whole, font, size, f32::MAX).width <= width {
            whole
        } else {
            text
        }
    }

    /// The day that today is compared with: a ring on the curve, and a tick on
    /// the line of time.
    fn draw_compared(&self, frame: &mut Frame, point: Point, height: f32) {
        let look = &self.look;
        let tick = Path::line(
            Point::new(point.x, height - look.px(4.0)),
            Point::new(point.x, height + look.px(6.0)),
        );
        frame.stroke(&tick, self.line(look.heading, 2.0));
        let ring = Path::circle(point, look.px(4.0));
        frame.fill(&ring, look.ground);
        frame.stroke(&ring, self.line(look.heading, 1.8));
    }

    /// The handle at the bottom of the day on screen, with a line up to the
    /// curve.
    fn draw_handle(&self, state: &State, frame: &mut Frame, point: Point, height: f32) {
        let look = &self.look;
        let is_past = self.shown + 1 < self.marks.len();
        let grown = if state.held || state.hover.is_some() {
            1.2
        } else {
            1.0
        };
        let size = Size::new(
            look.px(HANDLE.width * grown),
            look.px(HANDLE.height * grown),
        );
        // Whole at both ends of the time.
        let half = size.width / 2.0 + 1.0;
        let x = point.x.clamp(half, frame.width() - half);
        if is_past {
            let line = Path::line(point, Point::new(point.x, height));
            frame.stroke(&line, self.line(look.heading, 1.5));
            frame.fill(&Path::circle(point, look.px(4.5)), look.heading);
        }
        let at = Point::new(x - size.width / 2.0, height - size.height / 2.0);
        let shape = Path::rounded_rectangle(at, size, border::radius(size.width / 2.0));
        let fill = if is_past { look.heading } else { self.color };
        frame.stroke(&shape, self.line(look.ground, look.px(4.0)));
        frame.fill(&shape, fill);
        if state.focus.shows_ring() {
            let around = look.px(3.5);
            let at = Point::new(at.x - around, at.y - around);
            let size = Size::new(size.width + 2.0 * around, size.height + 2.0 * around);
            let ring = Path::rounded_rectangle(at, size, border::radius(size.width / 2.0));
            frame.stroke(&ring, self.line(look.ring(look.ground), 2.0));
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Chart<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let height = self.look.px(self.height + DATES);
        layout::atomic(limits, Length::Fill, height)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let id = Id::new(HANDLE_ID);
        operation.focusable(Some(&id), layout.bounds(), &mut state.focus);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        let over = cursor.is_over(bounds);
        match event {
            Event::Window(window::Event::RedrawRequested(_)) => {
                state.hover = self.nearest(bounds, cursor).filter(|_| over);
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                state.focus.clicked(over);
                state.held = over;
                if let Some(mark) = self.nearest(bounds, cursor).filter(|_| over) {
                    self.go_to(mark, shell);
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft)
            | Event::Touch(touch::Event::FingerMoved { .. }) => {
                let nearest = self.nearest(bounds, cursor);
                if let Some(mark) = nearest.filter(|_| state.held) {
                    self.go_to(mark, shell);
                }
                let hover = nearest.filter(|_| over || state.held);
                if state.hover != hover {
                    state.hover = hover;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. })
                if state.held =>
            {
                state.held = false;
                shell.request_redraw();
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(key),
                modifiers,
                ..
            }) if state.focus.shows_ring() && modifiers.is_empty() => {
                let last = self.marks.len() - 1;
                let mark = match key {
                    Named::ArrowLeft => self.shown.saturating_sub(1),
                    Named::ArrowRight => (self.shown + 1).min(last),
                    Named::Home => 0,
                    Named::End => last,
                    // As on a button: it is not for the circle behind.
                    Named::Delete => return shell.capture_event(),
                    _ => return,
                };
                self.go_to(mark, shell);
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let look = &self.look;
        let (width, height) = (bounds.width, look.px(self.height));
        let points = self.points(width, height);
        paint(renderer, bounds, |frame| {
            cover(frame);
            self.draw_curve(frame, &points, height);
            if let Some(compared) = self.compared.and_then(|index| points.get(index)) {
                // Whole at both ends of the time.
                let x = compared.x.clamp(look.px(5.0), width - look.px(5.0));
                self.draw_compared(frame, Point::new(x, compared.y), height);
            }
            let mut write = |content: String, x: f32, align_x: Alignment| {
                frame.fill_text(canvas::Text {
                    content,
                    position: Point::new(x, height + look.px(DATES) - look.px(4.0)),
                    color: look.faint,
                    size: look.px(12.0).into(),
                    font: look.typo.regular,
                    align_x,
                    align_y: Vertical::Bottom,
                    shaping: Shaping::Advanced,
                    ..canvas::Text::default()
                });
            };
            let hover = state.hover.filter(|index| *index < points.len());
            if let Some(index) = hover {
                let mark = self.marks[index];
                let day = wording::moment(mark.date, self.now);
                let size = wording::size(mark.size);
                let text = t_with("chart_point", &[("day", &day), ("size", &size)]);
                let text = if state.held {
                    text
                } else {
                    self.hint_of(index, text, width)
                };
                write(text, width / 2.0, Alignment::Center);
                if index != self.shown {
                    let point = points[index];
                    let line = Path::line(point, Point::new(point.x, height));
                    frame.stroke(&line, self.line(self.color, 1.0));
                    frame.fill(&Path::circle(point, look.px(4.0)), self.color);
                }
            } else {
                let day = |mark: &Mark| wording::day(mark.date, self.now);
                write(day(&self.marks[0]), 0.0, Alignment::Left);
                let last = &self.marks[self.marks.len() - 1];
                write(day(last), width, Alignment::Right);
            }
            self.draw_handle(state, frame, points[self.shown], height);
        });
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if tree.state.downcast_ref::<State>().held {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::None
        }
    }
}

impl<'a, Message: 'a> From<Chart<'a, Message>> for Element<'a, Message> {
    fn from(chart: Chart<'a, Message>) -> Self {
        Self::new(chart)
    }
}
