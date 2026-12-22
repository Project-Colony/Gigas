//! Draws the window in all of its states, without a display. Every run checks
//! that each one can be drawn. To look at them, name a folder that exists:
//!
//! `GIGAS_SHOTS=/some/folder cargo test shots`

use super::demo::{self, HOME, app, app_with, report, with_globals};
use super::explorer::{Explorer, Filter, Stage};
use super::{App, Message, Notice, Reading, Screen, Side};
use crate::engine::bin::Refusal;
use crate::engine::git::Work;
use crate::engine::problem::Problem;
use crate::engine::scan::{Progress, Request, ScanError};
use crate::engine::tree::NodeId;
use crate::i18n::{Locale, set_locale};
use colony_ui::preferences::Change;
use colony_ui::{FontSize, TextSize};
use iced::advanced::clipboard;
use iced::advanced::graphics::text::font_system;
use iced::advanced::renderer::{Headless, Style};
use iced::advanced::widget::operation::{Operation, Outcome, focusable};
use iced::time::{Duration, Instant};
use iced::{Color, Event, Pixels, Point, Renderer, Size, Task, Theme, mouse, window};
use iced_test::runtime::user_interface::{Cache, UserInterface};
use iced_test::runtime::{Action, task};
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

    /// Does what a task asks of the widgets.
    fn operate(&mut self, task: Task<Message>) {
        let stream = task::into_stream(task).expect("a task that does something");
        for action in iced::futures::executor::block_on_stream(stream) {
            if let Action::Widget(mut operation) = action {
                self.interface.operate(&self.renderer, operation.as_mut());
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

fn pressed(key: iced::keyboard::key::Named) -> iced::keyboard::Event {
    use iced::keyboard::key::{Code, Physical};
    use iced::keyboard::{Event, Key, Location, Modifiers};
    Event::KeyPressed {
        key: Key::Named(key),
        modified_key: Key::Named(key),
        physical_key: Physical::Code(Code::F24),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: None,
        repeat: false,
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

fn explorer(app: &App) -> &Explorer {
    match &app.screen {
        Screen::Ready(explorer) => explorer,
        _ => panic!("an analysis is on screen"),
    }
}

fn node(app: &App, path: &str) -> NodeId {
    let path = PathBuf::from(HOME).join(path);
    explorer(app).tree().find(&path).unwrap()
}

/// Asks to move `paths`, largest first, and gives the answers of the check.
fn asked(mut app: App, paths: &[&str], answers: Vec<Result<(), Refusal>>) -> App {
    let ticks: Vec<_> = paths.iter().map(|path| node(&app, path)).collect();
    app = with(app, [Message::TickAll(ticks), Message::AskToMove]);
    let Side::Basket(basket) = &app.side else {
        panic!("the question is asked");
    };
    let number = basket.number;
    let answers = answers.into_iter().enumerate();
    with(
        app,
        answers.map(|(position, answer)| Message::Reviewed(number, position, answer)),
    )
}

/// Three folders, one of which has to stay.
fn asked_for_three() -> App {
    let repository = PathBuf::from(HOME).join("Documents/Repositories/Shift");
    let refusal = Refusal::Git(repository, Work::Unpushed);
    asked(
        main_screen(),
        &["Documents", BUILDS, ".cache/uv"],
        vec![Err(refusal), Ok(()), Ok(())],
    )
}

const BUILDS: &str = ".cache/colony-builds/Gigas-target";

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
        hovered(&app(), "start-hover", 430.0, 130.0);
        let mut again = app();
        again.prefs.last_folder = Some(PathBuf::from(HOME).join("Documents/Repositories"));
        again.bin = demo::entries();
        still(&again, "start-again");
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
            reason: ScanError::Root(Problem::NotAllowed).message(),
        };
        still(&failed, "failed");

        still(&app_with(report(false)), "first-analysis");
        let mut problems = report(true);
        problems.scan.unreadable = [
            ("lost+found", Problem::NotAllowed),
            (
                ".cache/un dossier dont le nom est vraiment très long, presque trop pour une ligne",
                Problem::DiskAway,
            ),
        ]
        .into_iter()
        .map(|(path, why)| (PathBuf::from(HOME).join(path), why))
        .collect();
        let mut problems = app_with(problems);
        problems.notice = Some(Notice {
            number: 1,
            text: crate::i18n::t_with(
                "history_unreadable",
                &[
                    (
                        "path",
                        "/nowhere/ada/.local/share/Colony/Gigas/history/0f.json",
                    ),
                    ("error", &Problem::Damaged.message()),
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

        let two = [BUILDS, ".cache/uv"];
        let checked = asked(main_screen(), &two, vec![Ok(()), Ok(())]);
        still(&checked, "confirmation");
        still(&asked(main_screen(), &two, vec![Ok(())]), "checking");
        let old = vec![Err(Refusal::Changed), Err(Refusal::Missing)];
        still(&asked(main_screen(), &two, old), "all-refused");

        let mut three = asked_for_three();
        still(&three, "confirmation-refused");
        let Side::Basket(basket) = &mut three.side else {
            panic!("the question is asked");
        };
        basket.send();
        let number = basket.number;
        let moved = [0, 1].map(|position| {
            let entry = demo::entries()[position].clone();
            Message::Moved(number, position, Ok(entry))
        });
        still(&with(three, moved), "moved");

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
        still(&change(asked_for_three(), large), "text-168-confirmation");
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
        still(&sized(app(), 760.0, 1200.0), "window-760x1200-start");
        still(&sized(main_screen(), 760.0, 1200.0), "window-760x1200");
        still(&sized(main_screen(), 360.0, 320.0), "window-360x320");
        still(&sized(main_screen(), 1160.0, 320.0), "window-1160x320");
        let mut problem = sized(main_screen(), 400.0, 640.0);
        problem.fail(crate::i18n::t("protection_lost").to_string());
        still(&problem, "window-400x640-error");
        let large = [
            Change::FontSize(FontSize::Large),
            Change::TextSize(TextSize::XLarge),
        ];
        still(
            &change(sized(main_screen(), 400.0, 640.0), large),
            "window-400x640-text-168",
        );
    });
}

/// Folders that the design does not have: none, one, and many of one size.
#[test]
fn shots_of_other_folders() {
    with_globals(|| {
        let of = |items: Vec<demo::Item>| {
            let mut report = report(false);
            report.scan.tree = demo::tree_of(HOME.as_ref(), &items);
            report.caches.clear();
            app_with(report)
        };
        let nothing = of(Vec::new());
        still(&nothing, "empty-folder");
        still(&with(nothing, [Message::ShowCaches]), "no-cache-at-all");
        let long = "Un seul dossier, dont le nom est vraiment très long pour un cercle";
        still(&of(vec![demo::Item::of(long, 900)]), "single-folder");
        let names: Vec<&'static str> = (1..=40)
            .map(|number| &*format!("Lot {number}").leak())
            .collect();
        let many = names.into_iter().zip((0..40).rev());
        let many = many.map(|(name, more)| demo::Item::of(name, 100 + more));
        still(&of(many.collect()), "forty-folders");

        let app = main_screen();
        let documents = Message::Press(node(&app, "Documents"));
        still(&with(app, [documents, Message::ShowCaches]), "no-cache");
        let none = Filter {
            minimum: Filter::SIZES[3],
            days: Filter::DAYS[3],
        };
        let filtered = [Message::Show(Stage::LargeFiles), Message::Filter(none)];
        still(&with(main_screen(), filtered), "large-files-none");
        let mut misleading = of(vec![demo::Item::of("photo\u{202e}gpj.exe\nautre", 200)]);
        misleading = with(misleading, [Message::AskToMove]);
        still(&misleading, "misleading-name");
    });
}

/// Everything that would go can be read with the keyboard, and the last
/// shortcuts too.
#[test]
fn the_keys_scroll_what_has_no_lines() {
    use iced::keyboard::key::Named;
    with_globals(|| {
        let mut question = asked_for_three();
        question.window.height = 330.0;
        let mut page = with(main_screen(), [Message::TogglePreferences]);
        page = with(page, [Message::ToggleSection("shortcuts")]);
        for (mut app, name) in [(question, "confirmation"), (page, "preferences")] {
            let keys = [Named::End, Named::PageDown, Named::ArrowDown];
            let tasks = keys.map(|key| app.key(pressed(key)));
            let before = still(&app, &format!("{name}-top"));
            for (task, key) in tasks.into_iter().zip(keys) {
                let mut window = Window::new(&app);
                window.operate(task);
                let name = format!("{name}-{key:?}").to_lowercase();
                assert!(window.save(&name) != before, "{name}");
            }
        }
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
        protection.prefs.protected = vec!["~/.cache/keep-*".into(), "Documents".into()];
        protection.entry = "Images".into();
        drop(protection.update(Message::AddEntry));
        protection.prefs.protection_lost = true;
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
