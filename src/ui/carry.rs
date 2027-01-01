//! What the pointer carries, above everything else, and the bin that opens to
//! take it.

use super::fit::{fit, measure};
use super::look::{Look, mix};
use super::metal::{self, BinState};
use super::press::paint;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, renderer};
use iced::widget::canvas::{self, Frame, Path, Stroke};
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme};
use iced::{alignment, border, touch, window};
use std::f32::consts::TAU;

pub struct Carry<'a, Message> {
    pub look: Look,
    /// The bin, where the part is let go.
    pub bin: Rectangle,
    pub name: String,
    pub size: String,
    /// What the bin says while the pointer is not over it, and over it.
    pub invite: &'a str,
    pub accept: &'a str,
    /// The bin does not take it.
    pub refuses: Option<&'a str>,
    /// Where the picture of the bin goes, and its size (1 for 150 by 170 pixels).
    pub picture: Rectangle,
    pub bin_size: f32,
    /// Its window says "empty".
    pub empty: bool,
    pub on_drop: Box<dyn Fn(bool) -> Message + 'a>,
}

#[derive(Debug, Default)]
struct State {
    at: Option<Point>,
}

impl<Message> Carry<'_, Message> {
    fn is_over(&self, state: &State) -> bool {
        state.at.is_some_and(|at| self.bin.contains(at))
    }

    fn draw_target(&self, frame: &mut Frame, is_over: bool) {
        let look = &self.look;
        let takes = self.refuses.is_none();
        let edge = if takes {
            look.accent
        } else {
            look.text_in(look.error)
        };
        let shape = Path::rounded_rectangle(
            self.bin.position(),
            self.bin.size(),
            border::radius(look.px(12.0)),
        );
        let strength = if is_over { 0.22 } else { 0.07 };
        frame.fill(&shape, mix(look.ground, edge, strength));
        let line = Stroke {
            line_dash: canvas::LineDash {
                segments: if is_over { &[] } else { &[6.0, 5.0] },
                offset: 0,
            },
            ..Stroke::default()
                .with_color(edge)
                .with_width(if is_over { 2.5 } else { 1.5 })
        };
        frame.stroke(&shape, line);

        let text = match (self.refuses, is_over) {
            (Some(refusal), _) => refusal,
            (None, true) => self.accept,
            (None, false) => self.invite,
        };
        // Beside the bin when it stands at the right of a band, under it in its corner.
        let beside = self.picture.x + self.picture.width > self.bin.x + self.bin.width - 1.0;
        let room = if beside {
            self.picture.x - self.bin.x - look.px(14.0)
        } else {
            self.bin.width - look.px(16.0)
        };
        let high = if beside {
            self.bin.height - look.px(8.0)
        } else {
            (self.bin.y + self.bin.height - (self.picture.y + 290.0 * self.bin_size))
                .max(look.px(30.0))
        };
        // A long reason is written smaller rather than cut.
        let small = look.px(11.0).round();
        let size = [13.0, 12.0]
            .map(|size| look.px(size).round())
            .into_iter()
            .find(|size| measure(text, look.typo.regular, *size, room).height <= high)
            .unwrap_or(small);
        let lines = (high / (size * 1.3)).floor().max(1.0) as u8;
        let text = fit(text, look.typo.regular, size, room, lines);
        let (position, align_x) = if beside {
            (
                Point::new(self.picture.x - look.px(8.0), self.bin.center_y()),
                iced::advanced::text::Alignment::Right,
            )
        } else {
            (
                Point::new(
                    self.bin.center_x(),
                    self.picture.y + 290.0 * self.bin_size + high / 2.0,
                ),
                iced::advanced::text::Alignment::Center,
            )
        };
        frame.fill_text(canvas::Text {
            content: text,
            position,
            max_width: room,
            color: look.heading,
            size: size.into(),
            font: look.typo.regular,
            align_x,
            align_y: alignment::Vertical::Center,
            shaping: iced::advanced::text::Shaping::Advanced,
            ..canvas::Text::default()
        });
    }

    /// The name of what is carried, next to the pointer and always in the
    /// window.
    fn draw_label(&self, frame: &mut Frame, at: Point) {
        let look = &self.look;
        let (bold, regular) = (look.typo.bold, look.typo.regular);
        let (big, small) = (look.px(13.0).round(), look.px(12.0).round());
        let name = fit(&self.name, bold, big, look.px(260.0), 1);
        let width = |text: &str, font, size| measure(text, font, size, f32::MAX).width;
        let (name_width, size_width) = (width(&name, bold, big), width(&self.size, regular, small));
        let lock = if self.refuses.is_some() {
            look.px(18.0)
        } else {
            0.0
        };
        let gap = look.px(10.0);
        let around = look.px(12.0);
        let box_size = Size::new(
            2.0 * around + lock + name_width + gap + size_width,
            look.px(32.0),
        );
        let keep = |place: f32, size: f32, most: f32| place.min(most - size - 4.0).max(4.0);
        // Over the bin, it leaves the words there free.
        let top = if self.bin.contains(at) {
            self.bin.y - box_size.height - 6.0
        } else {
            at.y + 12.0
        };
        let corner = Point::new(
            keep(at.x + 14.0, box_size.width, frame.width()),
            keep(top, box_size.height, frame.height()),
        );
        let shape = Path::rounded_rectangle(corner, box_size, border::radius(look.px(8.0)));
        let fill = mix(look.surface, look.accent, 0.1);
        frame.fill(&shape, fill);
        let edge = Stroke::default().with_color(look.accent).with_width(1.5);
        frame.stroke(&shape, edge);
        let middle = corner.y + box_size.height / 2.0;
        if lock > 0.0 {
            let place = Point::new(corner.x + around + look.px(5.0), middle);
            draw_lock(frame, place, look.px(10.0), look.on(fill), fill);
        }
        let mut write = |content: &str, x: f32, size: f32, font, color: Color| {
            frame.fill_text(canvas::Text {
                content: content.to_string(),
                position: Point::new(x, middle),
                color,
                size: size.into(),
                font,
                align_y: alignment::Vertical::Center,
                shaping: iced::advanced::text::Shaping::Advanced,
                ..canvas::Text::default()
            });
        };
        let start = corner.x + around + lock;
        write(&name, start, big, bold, look.on(fill));
        let quiet = look.readable_on(look.muted, fill);
        write(&self.size, start + name_width + gap, small, regular, quiet);
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Carry<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }

    /// The button that goes up is not captured: what was pressed first has to
    /// know that it is over.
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
        let origin = layout.bounds().position();
        let at = cursor
            .position()
            .map(|at| Point::new(at.x - origin.x, at.y - origin.y));
        match event {
            Event::Window(window::Event::RedrawRequested(_)) => state.at = at.or(state.at),
            Event::Mouse(mouse::Event::CursorMoved { .. })
            | Event::Touch(touch::Event::FingerMoved { .. }) => {
                state.at = at;
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                state.at = at.or(state.at);
                shell.publish((self.on_drop)(self.is_over(state)));
            }
            // The button went up where nobody saw it.
            Event::Mouse(mouse::Event::ButtonPressed(_))
            | Event::Touch(touch::Event::FingerLost { .. }) => {
                shell.publish((self.on_drop)(false));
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
        let is_over = self.is_over(state);
        // Shapes before pictures in one layer: the picture of the bin is over the fill.
        let open = if is_over && self.refuses.is_none() {
            BinState::Open
        } else {
            BinState::Rest
        };
        let look = &self.look;
        let picture = metal::bin(
            look.tones,
            look.strong,
            self.bin_size,
            open,
            self.empty,
            metal::scale(),
        );
        let origin = layout.bounds().position();
        let at = Rectangle::new(
            Point::new(origin.x + self.picture.x, origin.y + self.picture.y),
            self.picture.size(),
        );
        metal::show(renderer, &picture, at, 1.0);
        paint(renderer, layout.bounds(), |frame| {
            self.draw_target(frame, is_over);
        });
        if let Some(at) = state.at {
            use iced::advanced::Renderer as _;
            // Above the words of the bin.
            renderer.with_layer(layout.bounds(), |renderer| {
                paint(renderer, layout.bounds(), |frame| {
                    self.draw_label(frame, at)
                });
            });
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let is_over = self.is_over(tree.state.downcast_ref::<State>());
        match (is_over, self.refuses.is_some()) {
            (true, true) => mouse::Interaction::NotAllowed,
            _ => mouse::Interaction::Grabbing,
        }
    }
}

impl<'a, Message: 'a> From<Carry<'a, Message>> for Element<'a, Message> {
    fn from(carry: Carry<'a, Message>) -> Self {
        Self::new(carry)
    }
}

/// A small closed lock in the middle of `at`. `hole` is what is behind it.
fn draw_lock(frame: &mut Frame, at: Point, width: f32, color: Color, hole: Color) {
    let body = Size::new(width, width * 0.75);
    let top = Point::new(at.x - width / 2.0, at.y - width * 0.15);
    let radius = width * 0.29;
    let shackle = Path::new(|path| {
        path.move_to(Point::new(at.x - radius, top.y));
        path.line_to(Point::new(at.x - radius, top.y - width * 0.16));
        path.arc(canvas::path::Arc {
            center: Point::new(at.x, top.y - width * 0.16),
            radius,
            start_angle: iced::Radians(std::f32::consts::PI),
            end_angle: iced::Radians(TAU),
        });
        path.line_to(Point::new(at.x + radius, top.y));
    });
    let line = Stroke::default().with_color(color).with_width(width * 0.17);
    frame.stroke(&shackle, line);
    let corners = iced::border::radius(width * 0.14);
    frame.fill(&Path::rounded_rectangle(top, body, corners), color);
    let middle = Point::new(at.x, top.y + body.height / 2.0);
    frame.fill(&Path::circle(middle, width * 0.11), hole);
}
