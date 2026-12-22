//! Draws the window in all of its states, without a display. Every run checks
//! that each one can be drawn. To look at them, name a folder that exists:
//!
//! `GIGAS_SHOTS=/some/folder cargo test shots`

use super::basket::{Basket, State};
use super::demo::{self, HOME, app, app_with, report, with_globals};
use super::explorer::Stage;
use super::{App, Message, Notice, Reading, Screen, Side};
use crate::engine::bin::Candidate;
use crate::engine::scan::{Progress, Request};
use crate::i18n::{Locale, set_locale};
use colony_ui::preferences::Change;
use colony_ui::{FontSize, TextSize};
use iced::advanced::clipboard;
use iced::advanced::graphics::text::font_system;
use iced::advanced::renderer::{Headless, Style};
use iced::advanced::widget::operation::{Operation, Outcome, focusable};
use iced::time::{Duration, Instant};
use iced::{Color, Event, Pixels, Point, Renderer, Size, Theme, mouse, window};
use iced_test::runtime::user_interface::{Cache, UserInterface};
use std::fs::File;
use std::path::PathBuf;
use std::sync::Once;

/// Two pixels for one, as on a sharp screen.
const SCALE: f32 = 2.0;

/// A window without a screen.
struct Window<'a> {
    app: &'a App,
    interface: UserInterface<'a, Message, Theme, Renderer>,
    renderer: Renderer,
    cursor: mouse::Cursor,
}

impl<'a> Window<'a> {
    fn new(app: &'a App) -> Self {
        static FONTS: Once = Once::new();
        FONTS.call_once(|| {
            let mut fonts = font_system().write().unwrap();
            for font in colony_ui::fonts::BYTES {
                fonts.load_font(font.into());
            }
        });
        let renderer = Renderer::new(colony_ui::ui_font(), Pixels(16.0), Some("tiny-skia"));
        let mut renderer = iced::futures::executor::block_on(renderer).unwrap();
        let interface =
            UserInterface::build(app.view(), app.window, Cache::default(), &mut renderer);
        let mut window = Self {
            app,
            interface,
            renderer,
            cursor: mouse::Cursor::Unavailable,
        };
        // The first frame puts everything in place.
        window.frame(Instant::now());
        window
    }

    fn send(&mut self, event: Event) {
        let _ = self.interface.update(
            &[event],
            self.cursor,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut Vec::new(),
        );
    }

    fn frame(&mut self, now: Instant) {
        self.send(Event::Window(window::Event::RedrawRequested(now)));
    }

    /// Lets what moves come to its end.
    fn settle(&mut self) {
        let now = Instant::now();
        self.frame(now);
        self.frame(now + Duration::from_secs(2));
    }

    fn point_at(&mut self, at: Point) {
        self.cursor = mouse::Cursor::Available(at);
        self.send(Event::Mouse(mouse::Event::CursorMoved { position: at }));
    }

    fn press(&mut self) {
        let button = mouse::Button::Left;
        self.send(Event::Mouse(mouse::Event::ButtonPressed(button)));
    }

    /// Presses Tab.
    fn tab(&mut self) {
        let mut operation: Box<dyn Operation<()>> = Box::new(focusable::focus_next());
        loop {
            self.interface.operate(
                &self.renderer,
                &mut iced::advanced::widget::operation::black_box(operation.as_mut()),
            );
            match operation.finish() {
                Outcome::Chain(next) => operation = next,
                Outcome::None | Outcome::Some(()) => break,
            }
        }
    }

    /// Draws it, and saves it when the pictures were asked for.
    fn save(mut self, name: &str) -> Vec<u8> {
        self.settle();
        let theme = self.app.theme();
        let style = Style {
            text_color: Color::BLACK,
        };
        self.interface
            .draw(&mut self.renderer, &theme, &style, self.cursor);
        let size = Size::new(
            (self.app.window.width * SCALE) as u32,
            (self.app.window.height * SCALE) as u32,
        );
        let ground = theme.palette().background;
        let pixels = self.renderer.screenshot(size, SCALE, ground);
        if let Some(folder) = std::env::var_os("GIGAS_SHOTS") {
            let file = File::create(PathBuf::from(folder).join(format!("{name}.png"))).unwrap();
            let mut picture = png::Encoder::new(file, size.width, size.height);
            picture.set_color(png::ColorType::Rgba);
            let mut picture = picture.write_header().unwrap();
            picture.write_image_data(&pixels).unwrap();
        }
        pixels
    }
}

fn still(app: &App, name: &str) -> Vec<u8> {
    Window::new(app).save(name)
}

fn hovered(app: &App, name: &str, x: f32, y: f32) -> Vec<u8> {
    let mut window = Window::new(app);
    window.point_at(Point::new(x, y));
    window.save(name)
}

fn sized(mut app: App, width: f32, height: f32) -> App {
    app.window = Size::new(width, height);
    app
}

fn main_screen() -> App {
    app_with(report(true))
}

/// Lets `app` do something, without the tasks that would touch the computer.
fn with(mut app: App, messages: impl IntoIterator<Item = Message>) -> App {
    for message in messages {
        drop(app.update(message));
    }
    app
}

fn change(app: App, changes: impl IntoIterator<Item = Change>) -> App {
    let mut app = app;
    for change in changes {
        drop(app.update(Message::Preference(change)));
    }
    app.notice = None;
    app
}

fn basket(app: &App, refused: bool) -> Side {
    let Screen::Ready(explorer) = &app.screen else {
        panic!("an analysis is on screen");
    };
    let items = [
        ".cache/colony-builds/Gigas-target",
        ".cache/uv",
        "Documents",
    ]
    .map(|path| {
        let path = PathBuf::from(HOME).join(path);
        let node = explorer.tree().find(&path).unwrap();
        (Candidate::new(explorer.tree(), node, None), node)
    });
    let count = if refused { 3 } else { 2 };
    let mut basket = Basket::new(1, items.into_iter().take(count).collect());
    basket.reviewed(0, Ok(()));
    basket.reviewed(1, Ok(()));
    if refused {
        let repository = PathBuf::from(HOME).join("Documents/Repositories/Shift");
        let work = crate::engine::git::Work::Unpushed;
        basket.reviewed(2, Err(crate::engine::bin::Refusal::Git(repository, work)));
    }
    basket.gain = 71 * demo::GIB;
    Side::Basket(basket)
}

#[test]
fn shots_of_the_design() {
    with_globals(|| {
        still(&main_screen(), "main");
        still(&sized(main_screen(), 1920.0, 1080.0), "main-1920x1080");
        still(&sized(main_screen(), 3440.0, 1440.0), "main-3440x1440");
        for (family, variant, name) in [
            ("stellar_blade", "enya", "main-light-enya"),
            ("catppuccin", "mocha", "main-dark-mocha"),
            ("parchment", "light", "main-light-parchment"),
            ("gruvbox", "dark", "main-dark-gruvbox"),
        ] {
            let app = change(main_screen(), [Change::Theme { family, variant }]);
            still(&app, name);
        }
    });
}

#[test]
fn shots_of_the_circle() {
    with_globals(|| {
        let app = main_screen();
        let plain = still(&app, "main");
        let hover = hovered(&app, "hover-part", 300.0, 350.0);
        let mut window = Window::new(&app);
        window.point_at(Point::new(300.0, 350.0));
        window.press();
        let pressed = window.save("pressed-part");
        assert!(plain != hover && hover != pressed, "each state is seen");
        hovered(&app, "hover-centre", 430.0, 290.0);
        hovered(&app, "hover-button", 900.0, 390.0);
        hovered(&app, "hover-chart", 1000.0, 200.0);
        hovered(&app, "hover-bin", 1030.0, 480.0);
        hovered(&app, "hover-name", 60.0, 40.0);

        // Tab stops at every button, and each stop is seen.
        let mut seen = vec![plain];
        for (stops, name) in [
            (1, "focus-first"),
            (2, "focus-second"),
            (5, "focus-fifth"),
            (9, "focus-ninth"),
        ] {
            let mut window = Window::new(&app);
            (0..stops).for_each(|_| window.tab());
            let picture = window.save(name);
            assert!(!seen.contains(&picture), "{name}");
            seen.push(picture);
        }

        let mut left = main_screen();
        if let Screen::Ready(explorer) = &mut left.screen {
            explorer.choose_rank(3);
        }
        still(&left, "chosen-on-the-left");
        let mut inside = main_screen();
        let paru = {
            let Screen::Ready(explorer) = &inside.screen else {
                panic!("an analysis is on screen");
            };
            let path = PathBuf::from(HOME).join(".cache/paru");
            explorer.tree().find(&path).unwrap()
        };
        drop(inside.update(Message::Press(paru)));
        still(&inside, "chosen-in-the-second-ring");
        drop(inside.update(Message::Up));
        let Screen::Ready(explorer) = &mut inside.screen else {
            // The first folder has nothing above: the start.
            still(&inside, "above-the-home-folder");
            return;
        };
        let _ = explorer;
        panic!("up from the top goes to the start");
    });
}

#[test]
fn shots_of_the_states() {
    with_globals(|| {
        still(&app(), "start");
        let mut searching = app();
        searching.disks = None;
        still(&searching, "start-before-the-disks");
        let mut lost = app();
        lost.places = None;
        still(&lost, "no-home-folder");

        let mut reading = app();
        reading.screen = Screen::Reading(Reading {
            number: 1,
            request: Request::folder(HOME),
            progress: Progress {
                files: 1_284_310,
                folders: 201_877,
                size: 213 * demo::GIB,
                unreadable: 3,
            },
            cancelled: std::sync::Arc::default(),
            before: None,
        });
        still(&reading, "reading");
        let mut failed = app();
        failed.screen = Screen::Failed {
            request: Request::folder(HOME),
            reason: crate::i18n::t_with(
                "scan_root_unreadable",
                &[("error", "Permission denied (os error 13)")],
            ),
        };
        still(&failed, "failed");

        still(&app_with(report(false)), "first-analysis");
        let mut empty = report(false);
        empty.scan.tree = demo::tree_of(HOME.as_ref(), &[]);
        empty.caches.clear();
        still(&app_with(empty), "empty-folder");

        let mut problems = report(true);
        problems.scan.unreadable = [
            ("lost+found", "Permission denied (os error 13)"),
            (
                ".cache/un dossier dont le nom est vraiment très long, presque trop pour une ligne",
                "Permission denied (os error 13)",
            ),
        ]
        .into_iter()
        .map(|(path, why)| (PathBuf::from(HOME).join(path), why.to_string()))
        .collect();
        let mut problems = app_with(problems);
        problems.notice = Some(Notice {
            number: 1,
            text: crate::i18n::t_with(
                "history_unreadable",
                &[
                    (
                        "path",
                        "/nowhere/lin/.local/share/Colony/Gigas/history/0f.json",
                    ),
                    ("error", "expected value at line 1 column 1"),
                ],
            ),
            is_error: true,
        });
        still(&problems, "error-message");
        problems.notice = None;
        still(&with(problems, [Message::ShowNotRead]), "left-out");
    });
}

#[test]
fn shots_of_the_lists() {
    with_globals(|| {
        let list = with(main_screen(), [Message::Show(Stage::List)]);
        still(&list, "list");
        hovered(&list, "list-hover", 300.0, 250.0);
        still(
            &with(main_screen(), [Message::Show(Stage::LargeFiles)]),
            "large-files",
        );
        let mut caches = with(main_screen(), [Message::ShowCaches]);
        still(&caches, "what-can-go");
        if let Screen::Ready(explorer) = &mut caches.screen {
            let nodes: Vec<_> = explorer
                .report()
                .caches
                .iter()
                .map(|cache| cache.node)
                .collect();
            explorer.tick(nodes[0]);
            explorer.tick(nodes[3]);
        }
        caches.side = Side::Caches(2);
        still(&caches, "what-can-go-ticked");

        let mut asked = main_screen();
        asked.side = basket(&asked, false);
        still(&asked, "confirmation");
        asked.side = basket(&asked, true);
        still(&asked, "confirmation-refused");
        if let Side::Basket(basket) = &mut asked.side {
            basket.send();
            basket.items[0].state = State::Moved(demo::entries()[0].clone());
            basket.items[1].state = State::Moved(demo::entries()[1].clone());
            basket.phase = super::Phase::Done;
        }
        still(&asked, "moved");

        still(&with(main_screen(), [Message::ShowBin]), "bin");
        let mut nothing = main_screen();
        nothing.bin.clear();
        still(&nothing, "bin-empty-corner");
        still(&with(nothing, [Message::ShowBin]), "bin-empty");
    });
}

#[test]
fn shots_of_the_accessibility() {
    with_globals(|| {
        let large = [
            Change::FontSize(FontSize::Large),
            Change::TextSize(TextSize::XLarge),
        ];
        let app = change(main_screen(), large);
        still(&app, "text-168");
        still(&with(app, [Message::ShowCaches]), "text-168-what-can-go");
        let app = change(main_screen(), large);
        still(&with(app, [Message::Show(Stage::List)]), "text-168-list");
        still(&change(super::demo::app(), large), "text-168-start");
        crate::preferences::Prefs::default().apply();

        still(
            &change(main_screen(), [Change::DyslexiaFont(true)]),
            "dyslexia",
        );
        crate::preferences::Prefs::default().apply();
        still(
            &change(main_screen(), [Change::HighContrast(true)]),
            "high-contrast",
        );
        let enya = Change::Theme {
            family: "stellar_blade",
            variant: "enya",
        };
        still(
            &change(main_screen(), [Change::HighContrast(true), enya]),
            "high-contrast-light",
        );
        crate::preferences::Prefs::default().apply();
        still(
            &change(main_screen(), [Change::ReduceMotion(true)]),
            "reduced-motion",
        );
    });
}

#[test]
fn shots_of_small_windows() {
    with_globals(|| {
        still(&sized(main_screen(), 900.0, 560.0), "window-900x560");
        still(&sized(main_screen(), 640.0, 700.0), "window-640x700");
        still(&sized(main_screen(), 400.0, 640.0), "window-400x640");
        still(&sized(main_screen(), 1160.0, 340.0), "window-1160x340");
        let caches = with(sized(main_screen(), 400.0, 640.0), [Message::ShowCaches]);
        still(&caches, "window-400x640-what-can-go");
        still(&sized(app(), 400.0, 640.0), "window-400x640-start");
    });
}

#[test]
fn shots_of_preferences_and_english() {
    with_globals(|| {
        let open = |category| {
            with(
                main_screen(),
                [Message::TogglePreferences, Message::Category(category)],
            )
        };
        let general = with(open(0), [Message::ToggleSection("shortcuts")]);
        still(&general, "preferences");
        still(&open(1), "preferences-appearance");
        let mut protection = open(3);
        protection.prefs.protected = vec!["~/.cache/sbo-*".into(), "Documents".into()];
        protection.entry = "Images".into();
        drop(protection.update(Message::AddEntry));
        still(&protection, "preferences-protection");
        still(&sized(open(3), 420.0, 640.0), "preferences-narrow");

        set_locale(Locale::En);
        still(&main_screen(), "english");
        still(
            &with(main_screen(), [Message::ShowCaches]),
            "english-what-can-go",
        );
        still(&app(), "english-start");
    });
}
