//! A window without a screen that keeps its state from one event to the next, as
//! the real one does: for what takes several steps, such as a drag.

use super::App;
use iced::advanced::clipboard;
use iced::advanced::graphics::text::font_system;
use iced::advanced::renderer::Headless;
use iced::advanced::widget::operation::{Operation, Outcome, focusable};
use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{self, Key, Location, Modifiers};
use iced::{Event, Pixels, Point, Renderer, mouse, window};
use iced_test::runtime::user_interface::{Cache, State, UserInterface};
use std::sync::Once;
use std::time::Instant;

/// Loads the fonts of the program once for all the tests.
pub fn renderer() -> Renderer {
    static FONTS: Once = Once::new();
    FONTS.call_once(|| {
        let mut fonts = font_system().write().unwrap();
        for font in colony_ui::fonts::BYTES {
            fonts.load_font(font.into());
        }
    });
    let backend = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    let renderer = Renderer::new(colony_ui::ui_font(), Pixels(16.0), Some(&backend));
    iced::futures::executor::block_on(renderer).unwrap()
}

/// Goes to the next control, as Tab does.
pub fn tab_operation() -> Box<dyn Operation<()>> {
    Box::new(focusable::focus_next())
}

pub struct Live {
    pub app: App,
    cache: Cache,
    renderer: Renderer,
    cursor: mouse::Cursor,
}

impl Live {
    pub fn new(app: App) -> Self {
        let mut live = Self {
            app,
            cache: Cache::default(),
            renderer: renderer(),
            cursor: mouse::Cursor::Unavailable,
        };
        live.redraw();
        live
    }

    fn redraw(&mut self) {
        self.send(Event::Window(
            window::Event::RedrawRequested(Instant::now()),
        ));
    }

    /// Draws at `now`, and says whether the window wants another frame after it.
    pub fn wants_more(&mut self, now: Instant) -> bool {
        let redraw = Event::Window(window::Event::RedrawRequested(now));
        self.send(redraw) != window::RedrawRequest::Wait
    }

    /// Gives an event to the window, then its messages to the program, without
    /// the tasks that would touch the computer.
    pub fn send(&mut self, event: Event) -> window::RedrawRequest {
        self.send_all(&[event])
    }

    /// The messages of an event, without giving them to the program.
    pub fn heard(&mut self, event: Event) -> Vec<super::Message> {
        let mut interface = UserInterface::build(
            self.app.view(),
            self.app.window,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let _ = interface.update(
            &[event],
            self.cursor,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = interface.into_cache();
        messages
    }

    /// The same for events that came together, as they do after a moment without an
    /// answer.
    pub fn send_all(&mut self, events: &[Event]) -> window::RedrawRequest {
        let mut interface = UserInterface::build(
            self.app.view(),
            self.app.window,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let (state, _) = interface.update(
            events,
            self.cursor,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = interface.into_cache();
        for message in messages {
            drop(self.app.update(message));
        }
        match state {
            State::Updated { redraw_request, .. } => redraw_request,
            State::Outdated => window::RedrawRequest::NextFrame,
        }
    }

    /// Builds the window and makes the list of what to draw. The graphics card, or the
    /// processor, comes after that.
    pub fn draw(&mut self) {
        let mut interface = UserInterface::build(
            self.app.view(),
            self.app.window,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let style = iced::advanced::renderer::Style {
            text_color: iced::Color::BLACK,
        };
        interface.draw(&mut self.renderer, &self.app.theme(), &style, self.cursor);
        self.cache = interface.into_cache();
    }

    /// The list of what to draw, for the processor.
    pub fn on_the_processor(&mut self) -> &mut iced_tiny_skia::Renderer {
        match &mut self.renderer {
            Renderer::Secondary(renderer) => renderer,
            Renderer::Primary(_) => panic!("the tests draw with the processor"),
        }
    }

    pub fn point_at(&mut self, at: Point) {
        self.cursor = mouse::Cursor::Available(at);
        self.send(Event::Mouse(mouse::Event::CursorMoved { position: at }));
        self.redraw();
    }

    pub fn press(&mut self, button: mouse::Button) {
        self.send(Event::Mouse(mouse::Event::ButtonPressed(button)));
    }

    pub fn release(&mut self, button: mouse::Button) {
        self.send(Event::Mouse(mouse::Event::ButtonReleased(button)));
    }

    pub fn click(&mut self, at: Point) {
        self.point_at(at);
        self.press(mouse::Button::Left);
        self.release(mouse::Button::Left);
    }

    /// Presses the button at `from` and goes to `to` in a few steps.
    pub fn drag(&mut self, from: Point, to: Point) {
        self.point_at(from);
        self.press(mouse::Button::Left);
        for step in 1..=4_u8 {
            self.point_at(from + (to - from) * (f32::from(step) / 4.0));
        }
    }

    pub fn key(&mut self, key: Named, modifiers: Modifiers) {
        self.send(Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(key),
            modified_key: Key::Named(key),
            physical_key: Physical::Code(Code::F24),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        }));
    }

    pub fn typewrite(&mut self, text: &str) {
        for event in iced_test::simulator::typewrite(text) {
            self.send(event);
        }
    }

    /// Goes to the next control `times` times.
    pub fn tab(&mut self, times: usize) {
        for _ in 0..times {
            self.operate(tab_operation());
        }
    }

    pub fn operate(&mut self, mut operation: Box<dyn Operation<()>>) {
        let mut interface = UserInterface::build(
            self.app.view(),
            self.app.window,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        loop {
            interface.operate(
                &self.renderer,
                &mut iced::advanced::widget::operation::black_box(operation.as_mut()),
            );
            match operation.finish() {
                Outcome::Chain(next) => operation = next,
                Outcome::None | Outcome::Some(()) => break,
            }
        }
        self.cache = interface.into_cache();
    }
}
