//! A control of any shape: it draws itself through a closure, can be reached
//! with Tab, and is pressed with the mouse, Enter or Space.
//!
//! The standard button of iced is a rounded rectangle and cannot be focused.

use super::focus::Focus;
use colony_ui::effects_enabled;
use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget, mouse, overlay, renderer};
use iced::animation::Animation;
use iced::keyboard::{self, Key, key::Named};
use iced::time::Instant;
use iced::widget::Id;
use iced::widget::canvas::{Frame, Path};
use iced::{
    Color, Element, Event, Length, Padding, Point, Rectangle, Renderer, Size, Theme, Vector, touch,
};
use iced::{alignment, window};

/// What the drawing of a control depends on.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Status {
    /// From 0 to 1: the pointer has been over it long enough.
    pub hover: f32,
    pub pressed: bool,
    /// The keyboard is on it. Not after a click, where a ring would be noise.
    pub focused: bool,
    pub disabled: bool,
}

type Paint<'a> = Box<dyn Fn(&mut Frame, Status) + 'a>;
type AtPoint<'a, Message> = Box<dyn Fn(Point) -> Message + 'a>;

/// How far the pointer goes, button down, before a click becomes a drag.
pub const DRAG_FROM: f32 = 8.0;

pub struct Press<'a, Message> {
    content: Element<'a, Message>,
    id: Option<Id>,
    paint: Paint<'a>,
    on_press: Option<Message>,
    /// The start of a drag, and its end if nothing else took it.
    on_drag: Option<(Message, Message)>,
    on_menu: Option<AtPoint<'a, Message>>,
    deaf_until: Option<Instant>,
    width: Length,
    height: Length,
    padding: Padding,
    align_x: alignment::Horizontal,
    align_y: alignment::Vertical,
    tab_stop: bool,
}

impl<'a, Message> Press<'a, Message> {
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        paint: impl Fn(&mut Frame, Status) + 'a,
    ) -> Self {
        Self {
            content: content.into(),
            id: None,
            paint: Box::new(paint),
            on_press: None,
            on_drag: None,
            on_menu: None,
            deaf_until: None,
            width: Length::Shrink,
            height: Length::Shrink,
            padding: Padding::ZERO,
            align_x: alignment::Horizontal::Center,
            align_y: alignment::Vertical::Center,
            tab_stop: true,
        }
    }

    /// Whether Tab stops here. Not in a list, which the arrows go through.
    pub fn tab_stop(mut self, stops: bool) -> Self {
        self.tab_stop = stops;
        self
    }

    pub fn id(mut self, id: impl Into<Id>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// The message of a click, of Space and of Enter. Without one, the control
    /// is disabled and the keyboard skips it.
    pub fn on_press(mut self, message: Message) -> Self {
        self.on_press = Some(message);
        self
    }

    pub fn on_press_maybe(mut self, message: Option<Message>) -> Self {
        self.on_press = message;
        self
    }

    /// Lets the pointer carry it: a message when it leaves, one when the button
    /// goes up.
    pub fn on_drag(mut self, start: Message, end: Message) -> Self {
        self.on_drag = Some((start, end));
        self
    }

    /// The message of the other button of the mouse, with the place of the
    /// pointer.
    pub fn on_menu(mut self, message: impl Fn(Point) -> Message + 'a) -> Self {
        self.on_menu = Some(Box::new(message));
        self
    }

    /// Ignores the keys until then: they were meant for what was there before.
    pub fn deaf_until(mut self, until: Instant) -> Self {
        self.deaf_until = Some(until);
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    pub fn align(mut self, x: alignment::Horizontal, y: alignment::Vertical) -> Self {
        self.align_x = x;
        self.align_y = y;
        self
    }
}

#[derive(Debug)]
struct State {
    focus: Focus,
    pressed: bool,
    pressed_at: Option<Point>,
    dragged: bool,
    hover: Animation<bool>,
    now: Option<Instant>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            focus: Focus::default(),
            pressed: false,
            pressed_at: None,
            dragged: false,
            hover: Animation::new(false).duration(std::time::Duration::from_millis(120)),
            now: None,
        }
    }
}

impl State {
    fn set_hover<Message>(&mut self, over: bool, shell: &mut Shell<'_, Message>) {
        if self.hover.value() != over {
            self.hover.go_mut(over, Instant::now());
            shell.request_redraw();
        }
    }

    fn hover_now(&self) -> f32 {
        match self.now {
            Some(now) if effects_enabled() => self.hover.interpolate(0.0, 1.0, now),
            _ => f32::from(u8::from(self.hover.value())),
        }
    }
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for Press<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::positioned(
            limits,
            self.width,
            self.height,
            self.padding,
            |limits| {
                self.content.as_widget_mut().layout(
                    &mut tree.children[0],
                    renderer,
                    &limits.loose(),
                )
            },
            |content, size| content.align(self.align_x.into(), self.align_y.into(), size),
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        if self.on_press.is_some() && self.tab_stop {
            operation.focusable(self.id.as_ref(), layout.bounds(), &mut state.focus);
        } else {
            state.focus = Focus::default();
        }
        operation.container(self.id.as_ref(), layout.bounds());
        operation.traverse(&mut |operation| {
            self.content.as_widget_mut().operate(
                &mut tree.children[0],
                layout.child(0),
                renderer,
                operation,
            );
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.child(0),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let state = tree.state.downcast_mut::<State>();
        let Some(on_press) = &self.on_press else {
            state.pressed = false;
            state.set_hover(false, shell);
            return;
        };
        if shell.is_event_captured() {
            return;
        }

        let over = cursor.is_over(layout.bounds());
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                state.now = Some(*now);
                state.set_hover(over, shell);
                if effects_enabled() && state.hover.is_animating(*now) {
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                state.focus.clicked(over && self.tab_stop);
                if over {
                    state.pressed = true;
                    state.pressed_at = cursor.position();
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) if over => {
                if let (Some(on_menu), Some(at)) = (&self.on_menu, cursor.position()) {
                    shell.publish(on_menu(at));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. })
            | Event::Touch(touch::Event::FingerMoved { .. })
                if state.pressed && self.on_drag.is_some() =>
            {
                let far = state.pressed_at.zip(cursor.land().position());
                if let Some((start, _)) = &self.on_drag
                    && far.is_some_and(|(from, to)| from.distance(to) >= DRAG_FROM)
                {
                    state.pressed = false;
                    state.dragged = true;
                    shell.publish(start.clone());
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. })
                if state.dragged =>
            {
                state.dragged = false;
                if let Some((_, end)) = &self.on_drag {
                    shell.publish(end.clone());
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. })
                if state.pressed =>
            {
                state.pressed = false;
                if over {
                    shell.publish(on_press.clone());
                }
                shell.request_redraw();
                shell.capture_event();
            }
            Event::Touch(touch::Event::FingerLost { .. }) => state.pressed = false,
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Enter | Named::Space),
                modifiers,
                repeat: false,
                ..
            }) if state.focus.shows_ring() && modifiers.is_empty() => {
                if self.deaf_until.is_none_or(|until| Instant::now() >= until) {
                    shell.publish(on_press.clone());
                }
                shell.capture_event();
            }
            // The keyboard is on a button: this key is not for the list or the
            // circle behind it.
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Delete),
                ..
            }) if state.focus.shows_ring() => shell.capture_event(),
            _ => state.set_hover(over, shell),
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.intersection(viewport).is_none() {
            return;
        }
        let state = tree.state.downcast_ref::<State>();
        let status = Status {
            hover: state.hover_now(),
            pressed: state.pressed && cursor.is_over(bounds),
            focused: state.focus.shows_ring(),
            disabled: self.on_press.is_none(),
        };
        paint(renderer, bounds, |frame| (self.paint)(frame, status));
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.child(0),
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.on_press.is_some() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.child(0),
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: Clone + 'a> From<Press<'a, Message>> for Element<'a, Message> {
    fn from(press: Press<'a, Message>) -> Self {
        Self::new(press)
    }
}

/// Marks the whole of a drawing as its place. The software renderer of iced erases a
/// line as if it had no width, and would leave its edges when it goes: two points in
/// the corners, which nobody sees, make it erase everything.
pub fn cover(frame: &mut Frame) {
    let size = frame.size();
    let points = Path::new(|path| {
        for corner in [
            Point::ORIGIN,
            Point::new(size.width - 1.0, size.height - 1.0),
        ] {
            path.rectangle(corner, Size::new(1.0, 1.0));
        }
    });
    frame.fill(&points, Color::TRANSPARENT);
}

/// Draws paths inside `bounds`.
pub(super) fn paint(renderer: &mut Renderer, bounds: Rectangle, draw: impl FnOnce(&mut Frame)) {
    let mut frame = Frame::new(renderer, bounds.size());
    draw(&mut frame);
    renderer.with_translation(bounds.position() - Point::ORIGIN, |renderer| {
        renderer.draw_geometry(frame.into_geometry());
    });
}
