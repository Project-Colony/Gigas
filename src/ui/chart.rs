//! The small chart of the call-out: the size of a folder at each analysis, with
//! a handle that goes back in time.

use super::fit::measure;
use super::focus::Focus;
use super::look::{Look, mix};
use super::press::paint;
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
use iced::widget::canvas::{self, Frame, Gradient, LineCap, LineJoin, Path, Stroke, gradient};
use iced::{
    Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, border, touch, window,
};

/// The height of the drawing in the design (main.png: 240 at text scale 1.25), and
/// the least that says something.
pub const HEIGHT: std::ops::RangeInclusive<f32> = 60.0..=192.0;
/// The height of the line of time and the dates under the drawing.
pub const DATES: f32 = 44.0;
/// The room of the numbers at the left.
const AXIS: f32 = 35.2;

/// The name of the chart, for the keyboard.
pub const HANDLE_ID: &str = "chart";

pub struct Chart<'a, Message> {
    pub look: Look,
    /// From the oldest to the latest. There are at least two of them.
    pub marks: Vec<Mark>,
    /// The folder has grown since the day it is compared with: the curve turns orange
    /// there.
    pub grown: bool,
    /// Of the drawing, in pixels of the design.
    pub height: f32,
    /// How much larger its words are than main.png's: half.png and short.png write
    /// the same 15 px at a text scale of 1, 1.25 times main.png's at 1.25.
    pub words: f32,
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

/// 1, 2 or 5 times a power of ten, at least `value`.
fn nice(value: f64) -> f64 {
    if value <= 0.0 {
        return 1.0;
    }
    let power = 10f64.powf(value.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|step| step * power)
        .find(|step| *step >= value * 0.999)
        .unwrap_or(10.0 * power)
}

/// The numbers of the scale at the left, in one unit, and the top of the drawing: from
/// nothing, as the mock-up draws it.
fn scale_of(most: u64) -> (Vec<(f64, String)>, f64) {
    let (_, unit) = wording::amount(most.max(1));
    let units = t("size_units").split(' ').collect::<Vec<_>>();
    let power = units.iter().position(|name| *name == unit).unwrap_or(0);
    let per_unit = 1024f64.powi(power as i32);
    let most_in_unit = most as f64 / per_unit;
    let step = nice(most_in_unit / 2.0);
    let mut ticks = Vec::new();
    let mut value = 0.0;
    while value <= most_in_unit * 1.1 + f64::EPSILON || ticks.len() < 2 {
        ticks.push((value * per_unit, format!("{value}")));
        value += step;
    }
    let last = ticks.last().map_or(1.0, |(bytes, _)| *bytes);
    let top = (most as f64 * 1.08).max(last * 1.075).max(1.0);
    (ticks, top)
}

impl<Message> Chart<'_, Message> {
    /// The drawing: the room of the numbers at the left, then the days.
    fn plot(&self, width: f32) -> (f32, f32) {
        let left = (self.look.px(AXIS) * self.words).min(width * 0.3);
        // The dot of today stays whole at the right end.
        let right = self.look.px(7.0);
        (left, (width - left - right).max(1.0))
    }

    /// Where each mark is, over the time from the first to the last.
    fn points(&self, width: f32, height: f32) -> Vec<Point> {
        let (left, room) = self.plot(width);
        let above = self.top();
        let most = self.marks.iter().map(|mark| mark.size).max().unwrap_or(1);
        let (_, top) = scale_of(most);
        let (first, last) = (self.marks[0].date, self.marks[self.marks.len() - 1].date);
        let time = (last - first).max(1) as f32;
        self.marks
            .iter()
            .map(|mark| {
                let part = (mark.size as f64 / top) as f32;
                Point::new(
                    left + (mark.date - first) as f32 / time * room,
                    height - (height - above) * part,
                )
            })
            .collect()
    }

    /// The mark nearest to the pointer, which may have left the chart.
    fn nearest(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<usize> {
        let at = cursor.land().position()?.x - bounds.x;
        let height = self.top() + self.look.px(self.height);
        let points = self.points(bounds.width, height);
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

    /// The room above the drawing, for the number over the curve.
    fn top(&self) -> f32 {
        self.look.px(16.0)
    }

    /// The colour of the steady part of the curve.
    fn steady(&self) -> Color {
        let t = &self.look.tones;
        mix(t.warm, t.ink, if t.dark { 0.22 } else { 0.30 })
    }

    /// The numbers and lines of the scale.
    fn draw_scale(&self, frame: &mut Frame, width: f32, height: f32) {
        let look = &self.look;
        let t = &look.tones;
        let most = self.marks.iter().map(|mark| mark.size).max().unwrap_or(1);
        let (ticks, top) = scale_of(most);
        let (left, _) = self.plot(width);
        for (bytes, label) in ticks {
            let y = height - (height - self.top()) * (bytes / top) as f32;
            let rule = Path::line(Point::new(left, y), Point::new(width, y));
            frame.stroke(&rule, self.line(t.line, 1.2));
            frame.fill_text(canvas::Text {
                content: label,
                position: Point::new(left - look.px(9.6), y),
                color: t.soft,
                size: (look.px(12.0) * self.words).round().into(),
                font: look.typo.regular,
                align_x: Alignment::Right,
                align_y: Vertical::Center,
                shaping: Shaping::Advanced,
                ..canvas::Text::default()
            });
        }
    }

    /// The marks between two gaps: the steady part, then from the day compared the
    /// part that grew, in orange.
    fn draw_curve(&self, frame: &mut Frame, points: &[Point], height: f32) {
        let look = &self.look;
        let t = &look.tones;
        let width = look.px(2.8);
        let turn = if self.grown {
            self.compared.unwrap_or(points.len() - 1)
        } else {
            points.len() - 1
        };
        let starts: Vec<_> = (0..points.len())
            .filter(|index| *index == 0 || self.marks[*index].after_a_gap)
            .chain([points.len()])
            .collect();
        for run in starts.windows(2) {
            let run = run[0]..run[1];
            let parts = [
                (
                    run.start..(turn + 1).clamp(run.start, run.end),
                    self.steady(),
                    t.warm,
                    (0.46, 0.06),
                ),
                (
                    turn.clamp(run.start, run.end)..run.end,
                    t.growth,
                    t.growth,
                    (0.60, 0.08),
                ),
            ];
            for (part, color, fill, (from, to)) in parts {
                let points = &points[part];
                if points.is_empty() {
                    continue;
                }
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
                let shade = Gradient::Linear(
                    gradient::Linear::new(Point::new(0.0, 0.0), Point::new(0.0, height))
                        .add_stop(0.0, Color { a: from, ..fill })
                        .add_stop(1.0, Color { a: to, ..fill }),
                );
                frame.fill(&area, shade);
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
        let (font, size) = (self.look.typo.regular, self.look.px(12.0) * self.words);
        if measure(&whole, font, size, f32::MAX).width <= width {
            whole
        } else {
            text
        }
    }

    /// A number over the curve.
    fn number(
        &self,
        frame: &mut Frame,
        content: String,
        at: Point,
        color: Color,
        align_x: Alignment,
    ) {
        let look = &self.look;
        frame.fill_text(canvas::Text {
            content,
            position: at,
            color,
            size: (look.px(13.6) * self.words).round().into(),
            font: look.typo.bold,
            align_x,
            align_y: Vertical::Bottom,
            shaping: Shaping::Advanced,
            ..canvas::Text::default()
        });
    }

    /// The day that today is compared with: a ring on the curve with its size, and a
    /// dotted line down to the time.
    fn draw_compared(&self, frame: &mut Frame, index: usize, point: Point, height: f32) {
        let look = &self.look;
        let t = &look.tones;
        let mut y = point.y + look.px(7.2);
        let dash = look.px(1.6);
        let color = mix(t.soft, t.surface, 0.3);
        while y < height {
            let step = Path::line(
                Point::new(point.x, y),
                Point::new(point.x, (y + dash).min(height)),
            );
            frame.stroke(&step, self.line(color, 1.5));
            y += dash + look.px(4.0);
        }
        let ring = Path::circle(point, look.px(5.2));
        frame.fill(&ring, t.surface);
        frame.stroke(&ring, self.line(t.ink, look.px(2.0)));
        let (amount, _) = wording::amount(self.marks[index].size);
        let above = Point::new(point.x, point.y - look.px(9.6));
        self.number(frame, amount, above, t.ink, Alignment::Center);
    }

    /// The hand: a line through the chart at the day on screen, a dot on the curve, and
    /// the knob on the line of time.
    fn draw_handle(&self, state: &State, frame: &mut Frame, point: Point, height: f32) {
        let look = &self.look;
        let t = &look.tones;
        let width = frame.width();
        let (left, _) = self.plot(width);
        let is_past = self.shown + 1 < self.marks.len();
        let x = point.x;
        let hand = Path::line(Point::new(x, self.top()), Point::new(x, height));
        frame.stroke(&hand, self.line(t.ink, look.px(1.6)));
        let dot = Path::circle(point, look.px(5.6));
        let fill = if is_past || !self.grown {
            t.ink
        } else {
            t.growth
        };
        frame.fill(&dot, fill);
        frame.stroke(&dot, self.line(t.surface, look.px(2.0)));
        let (amount, _) = wording::amount(self.marks[self.shown].size);
        if is_past {
            let at = Point::new(x + look.px(11.2), point.y - look.px(4.0));
            self.number(frame, amount, at, t.ink, Alignment::Left);
        } else {
            let color = if self.grown { t.grown_text } else { t.ink };
            let size = (look.px(13.6) * self.words).round();
            let words = measure(&amount, look.typo.bold, size, f32::MAX);
            let right = x - look.px(20.8);
            let back = Path::rounded_rectangle(
                Point::new(right - words.width - look.px(6.0), point.y - look.px(20.0)),
                Size::new(words.width + look.px(10.0), look.px(19.2)),
                border::radius(look.px(4.0)),
            );
            frame.fill(&back, t.surface);
            let at = Point::new(right, point.y - look.px(5.6));
            self.number(frame, amount, at, color, Alignment::Right);
        }
        // The line of time, filled up to the day on screen.
        let track_y = height + look.px(9.6);
        let track_h = look.px(4.8);
        let track = Path::rounded_rectangle(
            Point::new(left, track_y),
            Size::new(width - left, track_h),
            border::radius(track_h / 2.0),
        );
        frame.fill(&track, t.well);
        let done = Path::rounded_rectangle(
            Point::new(left, track_y),
            Size::new((x - left).max(track_h), track_h),
            border::radius(track_h / 2.0),
        );
        frame.fill(&done, self.steady());
        let grown = if state.held || state.hover.is_some() {
            1.1
        } else {
            1.0
        };
        let knob = Size::new(look.px(20.8 * grown), look.px(22.4 * grown));
        let knob_x = x.clamp(knob.width / 2.0 + 1.0, width - knob.width / 2.0 - 1.0);
        let at = Point::new(
            knob_x - knob.width / 2.0,
            track_y + track_h / 2.0 - knob.height / 2.0,
        );
        let shape = Path::rounded_rectangle(at, knob, border::radius(look.px(6.4)));
        if !look.strong {
            let shadow = Path::rounded_rectangle(
                Point::new(at.x, at.y + look.px(2.4)),
                knob,
                border::radius(look.px(6.4)),
            );
            frame.fill(&shadow, Color { a: 0.35, ..t.shade });
        }
        frame.fill(&shape, t.accent);
        let edge = if look.strong {
            t.ink
        } else {
            mix(t.accent, Color::WHITE, 0.35)
        };
        frame.stroke(&shape, self.line(edge, if look.strong { 2.0 } else { 1.0 }));
        for dx in [-3.2, 3.2] {
            let bar = Path::line(
                Point::new(knob_x + look.px(dx), at.y + knob.height * 0.3),
                Point::new(knob_x + look.px(dx), at.y + knob.height * 0.7),
            );
            frame.stroke(&bar, self.line(t.on_accent, look.px(1.6)));
        }
        if state.focus.shows_ring() {
            let around = look.px(4.0);
            let at = Point::new(at.x - around, at.y - around);
            let size = Size::new(knob.width + 2.0 * around, knob.height + 2.0 * around);
            let ring = Path::rounded_rectangle(at, size, border::radius(look.px(9.0)));
            frame.stroke(&ring, self.line(look.ring(t.surface), look.px(2.4)));
        }
    }

    /// The dates under the line of time: the first, the one compared with, the one on
    /// screen and today, each where it is when they do not meet.
    fn draw_dates(&self, frame: &mut Frame, points: &[Point], height: f32) {
        let look = &self.look;
        let t = &look.tones;
        let width = frame.width();
        let (left, _) = self.plot(width);
        let size = (look.px(12.0) * self.words).round();
        let y = height + look.px(DATES) - look.px(2.0);
        let last = points.len() - 1;
        let is_past = self.shown < last;
        let day = |index: usize| wording::day(self.marks[index].date, self.now);
        // The ends first: they always show.
        let mut placed: Vec<(f32, f32)> = Vec::new();
        let mut write = |content: String,
                         x: f32,
                         align_x: Alignment,
                         color: Color,
                         font,
                         placed: &mut Vec<(f32, f32)>| {
            let wide = measure(&content, font, size, f32::MAX).width;
            let from = match align_x {
                Alignment::Left => x,
                Alignment::Right => x - wide,
                _ => x - wide / 2.0,
            }
            .clamp(0.0, (width - wide).max(0.0));
            let gap = look.px(12.0);
            if placed
                .iter()
                .any(|(a, b)| from < b + gap && from + wide + gap > *a)
            {
                return;
            }
            placed.push((from, from + wide));
            frame.fill_text(canvas::Text {
                content,
                position: Point::new(from, y),
                color,
                size: size.into(),
                font,
                align_x: Alignment::Left,
                align_y: Vertical::Bottom,
                shaping: Shaping::Advanced,
                ..canvas::Text::default()
            });
        };
        let today_color = if is_past { t.soft } else { t.ink };
        write(
            day(last),
            width,
            Alignment::Right,
            today_color,
            look.typo.medium,
            &mut placed,
        );
        write(
            day(0),
            left,
            Alignment::Left,
            t.soft,
            look.typo.regular,
            &mut placed,
        );
        if is_past {
            let x = points[self.shown].x;
            write(
                day(self.shown),
                x,
                Alignment::Center,
                t.ink,
                look.typo.medium,
                &mut placed,
            );
        }
        if let Some(index) = self.compared.filter(|index| *index > 0 && *index < last) {
            write(
                day(index),
                points[index].x,
                Alignment::Center,
                t.soft,
                look.typo.regular,
                &mut placed,
            );
        }
        // A date halfway, when there is room for it.
        let middle = (left + points[self.compared.unwrap_or(last)].x) / 2.0;
        let near = (0..points.len()).min_by(|a, b| {
            (points[*a].x - middle)
                .abs()
                .total_cmp(&(points[*b].x - middle).abs())
        });
        if let Some(index) = near.filter(|index| *index > 0 && *index < last) {
            write(
                day(index),
                points[index].x,
                Alignment::Center,
                t.soft,
                look.typo.regular,
                &mut placed,
            );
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
        let height = self.top() + self.look.px(self.height + DATES);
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
        let (width, height) = (bounds.width, self.top() + look.px(self.height));
        let points = self.points(width, height);
        paint(renderer, bounds, |frame| {
            let t = &look.tones;
            self.draw_scale(frame, width, height);
            self.draw_curve(frame, &points, height);
            let last = points.len() - 1;
            if self.shown < last {
                // What comes after the day on screen steps back.
                let x = points[self.shown].x + 1.0;
                let top = self.top();
                let veil =
                    Path::rectangle(Point::new(x, top), Size::new(width - x + 2.0, height - top));
                frame.fill(
                    &veil,
                    Color {
                        a: 0.55,
                        ..t.surface
                    },
                );
            }
            if let Some(index) = self.compared.filter(|index| *index != self.shown) {
                self.draw_compared(frame, index, points[index], height);
            }
            let hover = state.hover.filter(|index| *index < points.len());
            match hover {
                Some(index) if index != self.shown || state.held => {
                    let mark = self.marks[index];
                    let day = wording::moment(mark.date, self.now);
                    let size = wording::size(mark.size);
                    let text = t_with("chart_point", &[("day", &day), ("size", &size)]);
                    let text = if state.held {
                        text
                    } else {
                        self.hint_of(index, text, width)
                    };
                    if index != self.shown {
                        let point = points[index];
                        let line = Path::line(point, Point::new(point.x, height));
                        frame.stroke(&line, self.line(t.soft, 1.0));
                        frame.fill(&Path::circle(point, look.px(4.0)), t.soft);
                    }
                    self.draw_handle(state, frame, points[self.shown], height);
                    frame.fill_text(canvas::Text {
                        content: text,
                        position: Point::new(width / 2.0, height + look.px(DATES) - look.px(2.0)),
                        color: t.ink,
                        size: (look.px(12.0) * self.words).round().into(),
                        font: look.typo.regular,
                        align_x: Alignment::Center,
                        align_y: Vertical::Bottom,
                        shaping: Shaping::Advanced,
                        ..canvas::Text::default()
                    });
                }
                _ => {
                    self.draw_handle(state, frame, points[self.shown], height);
                    self.draw_dates(frame, &points, height);
                }
            }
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
