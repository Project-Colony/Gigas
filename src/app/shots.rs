//! Draws the window in all of its states, without a display. Every run checks
//! that each one can be drawn. To look at them, name a folder that exists:
//!
//! `GIGAS_SHOTS=/some/folder cargo test shots`

use super::again::ToRead;
use super::basket::{Shared, State};
use super::copies::{Ask, Copies};
use super::copies_tests::{found as copies_found, on_the_line_of, one_large_group};
use super::demo::{self, HOME, app, app_with, report, with_globals};
use super::explorer::{Explorer, Filter, Stage, Step};
use super::{App, Message, Notice, Reading, Screen, Side, live};
use crate::engine::advice::What;
use crate::engine::analysis;
use crate::engine::bin::emptying::Returned;
use crate::engine::bin::{Caution, Ignored, Refusal, Review};
use crate::engine::changed::News;
use crate::engine::copies::search::{self as copies_search, Step as Part};
use crate::engine::copies::share as copies_share;
use crate::engine::find::{Pattern, search};
use crate::engine::git::Work;
use crate::engine::problem::Problem;
use crate::engine::scan::{Progress, Request, ScanError};
use crate::engine::tree::NodeId;
use crate::i18n::{Locale, set_locale};
use colony_ui::preferences::Change;
use colony_ui::{FontSize, TextSize};
use iced::advanced::clipboard;
use iced::advanced::renderer::{Headless, Style};
use iced::advanced::widget::operation::Outcome;
use iced::time::{Duration, Instant};
use iced::{Color, Event, Point, Renderer, Size, Task, Theme, mouse, window};
use iced_test::runtime::user_interface::{Cache, UserInterface};
use iced_test::runtime::{Action, task};
use std::fs::File;
use std::path::PathBuf;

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
        let mut renderer = live::renderer();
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
        let mut operation = live::tab_operation();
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
    fn save(self, name: &str) -> Vec<u8> {
        self.save_at(name, SCALE)
    }

    /// The same at `scale` pixels for one, as the mock-ups were drawn at 1.
    fn save_at(mut self, name: &str, scale: f32) -> Vec<u8> {
        self.settle();
        self.save_now(name, scale)
    }

    /// Draws it as it is, without waiting for what comes after a moment.
    fn save_now(mut self, name: &str, scale: f32) -> Vec<u8> {
        let theme = self.app.theme();
        let style = Style {
            text_color: Color::BLACK,
        };
        self.interface
            .draw(&mut self.renderer, &theme, &style, self.cursor);
        let size = Size::new(
            (self.app.window.width * scale) as u32,
            (self.app.window.height * scale) as u32,
        );
        let ground = theme.palette().background;
        let mut pixels = self.renderer.screenshot(size, scale, ground);
        // The graphics card takes pictures of 2 MiB or more a moment after they are
        // first drawn, as the real window does: the picture is taken again then.
        if std::env::var("ICED_TEST_BACKEND").is_ok_and(|backend| backend == "wgpu") {
            std::thread::sleep(Duration::from_millis(300));
            self.interface
                .draw(&mut self.renderer, &theme, &style, self.cursor);
            pixels = self.renderer.screenshot(size, scale, ground);
        }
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
fn asked(mut app: App, paths: &[&str], answers: Vec<Result<Review, Refusal>>) -> App {
    let ticks: Vec<_> = paths.iter().map(|path| node(&app, path)).collect();
    app = with(app, [Message::SetAside(ticks), Message::AskToMove]);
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
        &["Documents/Repositories", BUILDS, ".cache/uv"],
        vec![Err(refusal), Ok(Review::default()), Ok(Review::default())],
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
            (8, "focus-last"),
        ] {
            let mut window = Window::new(&app);
            (0..stops).for_each(|_| window.tab());
            let picture = window.save(name);
            assert!(!seen.contains(&picture), "{name}");
            seen.push(picture);
        }

        let mut left = main_screen();
        if let Screen::Ready(explorer) = &mut left.screen {
            let lines = explorer.lines().to_vec();
            explorer.choose_rank(&lines, 3);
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
        again.bin.items = demo::binned();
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
            circle: Vec::new(),
            cancelled: std::sync::Arc::default(),
            before: None,
            done: ToRead::default(),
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
            can_undo: false,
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
        let checked = asked(
            main_screen(),
            &two,
            vec![Ok(Review::default()), Ok(Review::default())],
        );
        still(&checked, "confirmation");
        still(
            &asked(main_screen(), &two, vec![Ok(Review::default())]),
            "checking",
        );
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
        nothing.bin.items.clear();
        still(&nothing, "bin-empty-corner");
        still(&with(nothing, [Message::ShowBin]), "bin-empty");
    });
}

/// The window of the design with two parts next to the bin.
fn waiting() -> App {
    let app = main_screen();
    let nodes = [BUILDS, ".cache/uv", "Jeux/Skyrim"].map(|path| node(&app, path));
    with(app, [Message::SetAside(nodes.into())])
}

/// Everything that a question can say.
fn careful_question() -> App {
    let home = PathBuf::from(HOME);
    let whole = Review {
        cautions: vec![Caution::WinePrefix(home.join("Jeux/Skyrim/pfx"))],
        ..Review::default()
    };
    let ignored = Review {
        ignored: Ignored {
            first: [".env", "notes", "données/clients.csv"]
                .map(|name| home.join("Documents/Repositories").join(name))
                .into(),
            count: 5,
        },
        ..Review::default()
    };
    let mut app = asked(
        main_screen(),
        &["Jeux", "Documents/Repositories", ".cache/uv"],
        vec![Ok(whole), Ok(ignored), Ok(Review::default())],
    );
    let Side::Basket(basket) = &mut app.side else {
        panic!("the question is asked");
    };
    basket.shared = Shared::Known(14 * demo::GIB);
    basket.last = Some(Returned {
        announced: 62 * demo::GIB,
        returned: 28 * demo::GIB,
    });
    app
}

#[test]
fn shots_of_the_way_to_the_bin() {
    with_globals(|| {
        still(&waiting(), "waiting");
        still(&with(waiting(), [Message::ShowBin]), "waiting-list");
        still(
            &with(waiting(), [Message::Show(Stage::List)]),
            "waiting-in-list",
        );
        let carry = |app: App, path: &str| {
            let part = node(&app, path);
            with(app, [Message::Carry(vec![part])])
        };
        hovered(&carry(main_screen(), "Jeux"), "carry", 700.0, 330.0);
        hovered(
            &carry(main_screen(), "Jeux"),
            "carry-over-the-bin",
            950.0,
            480.0,
        );
        hovered(
            &carry(main_screen(), ".cache"),
            "carry-refused",
            950.0,
            480.0,
        );
        let list = with(main_screen(), [Message::Show(Stage::List)]);
        hovered(&carry(list, "Jeux"), "carry-from-the-list", 700.0, 330.0);
        let caches = with(main_screen(), [Message::ShowCaches]);
        hovered(&carry(caches, "Jeux"), "carry-over-a-list", 700.0, 330.0);
        let small = sized(main_screen(), 400.0, 640.0);
        hovered(&carry(small, "Jeux"), "carry-window-400x640", 200.0, 300.0);

        let menu = |app: App, path: &str, x: f32, y: f32| {
            let part = node(&app, path);
            with(app, [Message::OpenMenu(part, Point::new(x, y))])
        };
        hovered(
            &menu(main_screen(), "Jeux", 300.0, 225.0),
            "menu",
            340.0,
            330.0,
        );
        still(
            &menu(main_screen(), ".cache", 1100.0, 540.0),
            "menu-in-a-corner",
        );

        let games = node(&main_screen(), "Jeux");
        let protected = with(
            main_screen(),
            [Message::Press(games), Message::Protect(games)],
        );
        still(&protected, "protected");
        still(&with(main_screen(), [Message::Press(games)]), "chosen-free");

        still(&careful_question(), "confirmation-careful");
        let mut dangers = careful_question();
        if let Side::Basket(basket) = &mut dangers.side
            && let State::Accepted(review) = &mut basket.items[0].state
        {
            let games = PathBuf::from(HOME).join("Jeux");
            let prefix = |number| Caution::WinePrefix(games.join(format!("Prefixes/{number}")));
            review.cautions = (0..12).map(prefix).collect();
            let disk = games.join("Windows 98.vdi");
            review.cautions.push(Caution::VirtualDisk(disk));
        }
        still(&dangers, "confirmation-dangers");
        let named = with(careful_question(), [Message::TypeName(0, "jeux".into())]);
        still(&named, "confirmation-named");

        let mut bin = with(main_screen(), [Message::ShowContents]);
        bin.bin.items = demo::binned_by_others();
        still(&bin, "bin-of-everybody");
        bin.bin.taken.insert(bin.bin.items[0].entry.trashed.clone());
        bin.needs_command = true;
        still(&bin, "bin-command");
        bin = with(bin, [Message::BinOpened(Ok(crate::desktop::Shown::Bin))]);
        still(&bin, "bin-emptying");

        let mut building = report(true);
        building.caches[0].busy = true;
        let building = app_with(building);
        still(
            &with(building, [Message::ShowCaches]),
            "what-can-go-building",
        );
    });
}

#[test]
fn shots_of_the_way_to_the_bin_for_all_eyes() {
    with_globals(|| {
        let large = [
            Change::FontSize(FontSize::Large),
            Change::TextSize(TextSize::XLarge),
        ];
        let mut careful = change(careful_question(), large);
        still(&careful, "text-168-careful");
        let task = careful.update(Message::AskForName);
        let mut window = Window::new(&careful);
        window.operate(task);
        window.save("text-168-name-asked");
        still(&change(waiting(), large), "text-168-waiting");
        let list = with(waiting(), [Message::ShowBin]);
        still(&change(list, large), "text-168-waiting-list");
        crate::preferences::Prefs::default().apply();
        let light = Change::Theme {
            family: "stellar_blade",
            variant: "enya",
        };
        still(&change(waiting(), [light]), "light-waiting");
        still(&change(careful_question(), [light]), "light-careful");
        crate::preferences::Prefs::default().apply();
        still(
            &change(waiting(), [Change::HighContrast(true)]),
            "high-contrast-waiting",
        );
        crate::preferences::Prefs::default().apply();
        still(&sized(waiting(), 400.0, 640.0), "window-400x640-waiting");
        still(
            &sized(careful_question(), 400.0, 640.0),
            "window-400x640-careful",
        );
        set_locale(Locale::En);
        still(&waiting(), "english-waiting");
        still(&careful_question(), "english-careful");
        still(&with(waiting(), [Message::ShowBin]), "english-waiting-list");
    });
}

/// The window of the cadran's mock-ups, with their numbers, and `.cache` chosen.
fn cadran_at(width: f32, height: f32) -> App {
    let mut app = sized(demo::cadran(), width, height);
    let cache = node(&app, ".cache");
    if explorer(&app).chosen() != Some(cache) {
        drop(app.update(Message::Press(cache)));
    }
    app
}

fn at_one(app: &App, name: &str) -> Vec<u8> {
    Window::new(app).save_at(name, 1.0)
}

/// The frames of the cadran at the sizes of its mock-ups, at one pixel for one, to
/// put next to main.png, half.png and short.png.
#[test]
fn shots_of_the_cadran() {
    with_globals(|| {
        let main = at_one(&cadran_at(2540.0, 1400.0), "cadran-main");
        let half = at_one(&cadran_at(1270.0, 1400.0), "cadran-half");
        let short = at_one(&cadran_at(1270.0, 700.0), "cadran-short");
        assert!(main != half && half != short);
        let choosing = with(cadran_at(2540.0, 1400.0), [Message::ChooseWhere(true)]);
        at_one(&choosing, "cadran-chooser");
        let mut typed = cadran_at(2540.0, 1400.0);
        drop(typed.update(Message::EditPath));
        at_one(&typed, "cadran-path");
        let mut waits = cadran_at(2540.0, 1400.0);
        let paru = node(&waits, ".cache/paru");
        drop(waits.update(Message::SetAside(vec![paru])));
        drop(waits.update(Message::CloseSide));
        at_one(&waits, "cadran-waiting");
        at_one(&sized(main_screen(), 900.0, 700.0), "cadran-narrow");
        at_one(&sized(app(), 2540.0, 1400.0), "cadran-start");
        for (family, variant, name) in [
            ("parchment", "light", "cadran-light-parchment"),
            ("nord", "dark", "cadran-cold-nord"),
        ] {
            let app = change(
                cadran_at(2540.0, 1400.0),
                [Change::Theme { family, variant }],
            );
            at_one(&app, name);
        }
        crate::preferences::Prefs::default().standard.apply();
        let strong = change(cadran_at(2540.0, 1400.0), [Change::HighContrast(true)]);
        at_one(&strong, "cadran-high-contrast");
        crate::preferences::Prefs::default().standard.apply();
        let large = [
            Change::FontSize(FontSize::Large),
            Change::TextSize(TextSize::XLarge),
        ];
        at_one(&change(cadran_at(2540.0, 1400.0), large), "cadran-text-168");
        at_one(
            &change(cadran_at(1270.0, 700.0), large),
            "cadran-short-text-168",
        );
        crate::preferences::Prefs::default().standard.apply();
        let calm = change(cadran_at(2540.0, 1400.0), [Change::ReduceMotion(true)]);
        at_one(&calm, "cadran-reduced-motion");
        crate::preferences::Prefs::default().standard.apply();
    });
}

/// The dial in each of its modes, at one pixel for one, to put next to go.png,
/// bin.png, copies.png and past.png. Then the flat drawing before the matter comes,
/// an analysis that runs, the disk around an analysis and a search.
#[test]
fn shots_of_the_dial() {
    with_globals(|| {
        let mut go = cadran_at(2540.0, 1400.0);
        let gigas = node(&go, ".cache/colony-builds/Gigas-target");
        let paru = node(&go, ".cache/paru/clone");
        go = with(
            go,
            [
                Message::ShowAllCaches,
                Message::Tick(gigas),
                Message::Tick(paru),
            ],
        );
        at_one(&go, "cadran-go");
        // The computer of the lists: its Vidéos hold the film of 8 GiB of bin.png.
        let mut bin = sized(demo::cadran_lists(), 2540.0, 1400.0);
        let items =
            ["Jeux/Skyrim", ".cache/paru", "Vidéos/vacances 2024.mkv"].map(|path| node(&bin, path));
        bin = with(bin, [Message::SetAside(items.to_vec()), Message::ShowBin]);
        at_one(&bin, "cadran-bin");
        let copies = sized(copies_found("btrfs"), 2540.0, 1400.0);
        // Two ticked, as in copies.png.
        let ticked: Vec<Message> = explorer(&copies)
            .copies
            .results()
            .map(|results| results.found.groups.iter().take(2))
            .into_iter()
            .flatten()
            .map(|group| Message::Copies(Ask::TickGroup(group.number)))
            .collect();
        let copies = with(copies, ticked);
        at_one(&copies, "cadran-copies");
        let past = with(cadran_at(2540.0, 1400.0), [Message::TravelTo(3)]);
        at_one(&past, "cadran-past");
        // A size of its own: painted by another test of this process, the matter would
        // be there at once.
        let flat = Window::new(&cadran_at(2540.0, 1399.0)).save_now("cadran-flat", 1.0);
        let painted = at_one(&cadran_at(2540.0, 1399.0), "cadran-main-1399");
        at_one(&cadran_at(2540.0, 1400.0), "cadran-main");
        assert!(flat != painted, "the matter comes after a moment");
        at_one(&sized(reading_at(60), 2540.0, 1400.0), "cadran-live");
        let disk = with(sized(demo::cadran(), 2540.0, 1400.0), [Message::Up]);
        at_one(&disk, "cadran-disk");
        at_one(
            &searched(cadran_at(2540.0, 1400.0), "target"),
            "cadran-search",
        );
        for (width, height, name) in [
            (1270.0, 1400.0, "cadran-half"),
            (1270.0, 700.0, "cadran-short"),
        ] {
            at_one(&cadran_at(width, height), name);
        }
    });
}

/// The pages of the cadran and the cards of details.png, at one pixel for one: the page
/// of a file (large.png), the menus of a folder, of one protected by the user and of one
/// left out, a message that can be undone, an error and a notice.
#[test]
fn shots_of_the_page() {
    with_globals(|| {
        let clip = node(&cadran_at(2540.0, 1400.0), "Vidéos/clip 0.mkv");
        let menu_at = Point::new(1100.0, 360.0);
        let app = cadran_at(2540.0, 1400.0);
        let jeux = node(&app, "Jeux");
        at_one(
            &with(app, [Message::OpenMenu(jeux, menu_at)]),
            "cadran-states-menu",
        );
        let app = cadran_at(2540.0, 1400.0);
        let photos = node(&app, "Documents/Photos");
        let own = with(
            app,
            [Message::Protect(photos), Message::OpenMenu(photos, menu_at)],
        );
        at_one(&own, "cadran-states-menu-own");
        let app = cadran_at(2540.0, 1400.0);
        let lib = node(&app, ".local/lib");
        let out = with(app, [Message::DoNotCount(lib)]);
        let lib = node(&out, ".local/lib");
        at_one(
            &with(out, [Message::CloseMenu, Message::OpenMenu(lib, menu_at)]),
            "cadran-states-menu-left-out",
        );
        let mut failed = cadran_at(2540.0, 1400.0);
        drop(failed.update(Message::EditPath));
        drop(failed.update(Message::TypePath("/nowhere/that/is/not/there".into())));
        drop(failed.update(Message::GoToPath));
        at_one(&failed, "cadran-states-error");
        let mut told = cadran_at(2540.0, 1400.0);
        drop(told.tell(crate::wording::count("was_put_back", 2)));
        at_one(&told, "cadran-states-notice");
        let file = with(cadran_at(1270.0, 700.0), [Message::Press(clip)]);
        at_one(&file, "cadran-file-short");
        let results = searched(cadran_at(2540.0, 1400.0), "target");
        at_one(&results, "cadran-search-results");
        let large_text = [
            Change::FontSize(FontSize::Large),
            Change::TextSize(TextSize::XLarge),
        ];
        for (width, height, name) in [
            (2540.0, 1400.0, "cadran-page-168"),
            (1270.0, 1400.0, "cadran-half-168"),
        ] {
            at_one(&change(cadran_at(width, height), large_text), name);
        }
        crate::preferences::Prefs::default().standard.apply();
        let light = change(
            cadran_at(2540.0, 1400.0),
            [Change::Theme {
                family: "parchment",
                variant: "light",
            }],
        );
        at_one(&with(light, [Message::ShowAllCaches]), "cadran-go-light");
        crate::preferences::Prefs::default().standard.apply();
    });
}

/// The computer of list.png and large.png in the list, `.cache` chosen.
fn listed_at(width: f32, height: f32) -> App {
    let mut app = sized(demo::cadran_lists(), width, height);
    let cache = node(&app, ".cache");
    if explorer(&app).chosen() != Some(cache) {
        drop(app.update(Message::Press(cache)));
    }
    with(app, [Message::Show(Stage::List)])
}

/// The large files of large.png: from 1 GiB, the video chosen.
fn large_at(width: f32, height: f32) -> App {
    let app = listed_at(width, height);
    let video = node(&app, "Vidéos/vacances 2024.mkv");
    let filter = Filter {
        minimum: Filter::SIZES[2],
        days: None,
    };
    with(
        app,
        [
            Message::Filter(filter),
            Message::Show(Stage::LargeFiles),
            Message::Press(video),
        ],
    )
}

/// The middle of line `index` of the table, `x` pixels of list.png from its left.
fn on_line(app: &App, index: usize, x: f32) -> Point {
    let look = crate::ui::Look::current(app.window);
    let kind = crate::screens::page_type(app, &look);
    let u = look.px(kind.item.0 / 20.0);
    let height = crate::screens::list::line_height(app, &look, explorer(app).stage);
    Point::new(
        crate::screens::table_left(app, &look) + x * u,
        crate::screens::table_top(app, &look) + (index as f32 + 0.5) * height,
    )
}

/// The list and the large files at one pixel for one, to put next to list.png and
/// large.png (the pointer on the line of Jeux, over Entrer, as in the mock-up), then in
/// the other forms, in light, in high contrast, at 168 % and in English, and the crown
/// half unrolled.
#[test]
fn shots_of_the_cadran_lists() {
    with_globals(|| {
        let list = listed_at(2540.0, 1400.0);
        let jeux = node(&list, "Jeux");
        let index = list
            .listed(explorer(&list))
            .iter()
            .position(|one| *one == jeux);
        let at = on_line(&list, index.unwrap_or(3), 470.0);
        let mut window = Window::new(&list);
        window.point_at(at);
        window.save_at("cadran-list", 1.0);
        at_one(&large_at(2540.0, 1400.0), "cadran-large");
        for (width, height, name) in [
            (1270.0, 1400.0, "cadran-list-half"),
            (1270.0, 700.0, "cadran-list-short"),
            (900.0, 700.0, "cadran-list-narrow"),
            (400.0, 640.0, "cadran-list-400x640"),
            (360.0, 320.0, "cadran-list-360x320"),
        ] {
            at_one(&listed_at(width, height), name);
        }
        at_one(&large_at(1270.0, 700.0), "cadran-large-short");
        let light = Change::Theme {
            family: "parchment",
            variant: "light",
        };
        at_one(
            &change(listed_at(2540.0, 1400.0), [light]),
            "cadran-list-light",
        );
        at_one(
            &change(large_at(2540.0, 1400.0), [light]),
            "cadran-large-light",
        );
        crate::preferences::Prefs::default().standard.apply();
        let strong = change(listed_at(2540.0, 1400.0), [Change::HighContrast(true)]);
        at_one(&strong, "cadran-list-high-contrast");
        crate::preferences::Prefs::default().standard.apply();
        let large_text = [
            Change::FontSize(FontSize::Large),
            Change::TextSize(TextSize::XLarge),
        ];
        at_one(
            &change(listed_at(2540.0, 1400.0), large_text),
            "cadran-list-168",
        );
        at_one(
            &change(large_at(2540.0, 1400.0), large_text),
            "cadran-large-168",
        );
        crate::preferences::Prefs::default().standard.apply();
        set_locale(Locale::En);
        at_one(&listed_at(2540.0, 1400.0), "cadran-list-english");
        at_one(&large_at(2540.0, 1400.0), "cadran-large-english");
        set_locale(Locale::Fr);
        // Half way from the circle to the list, and back.
        for (to_list, name) in [
            (true, "cadran-unroll-to-list"),
            (false, "cadran-unroll-to-circle"),
        ] {
            let app = if to_list {
                listed_at(2540.0, 1400.0)
            } else {
                with(listed_at(2540.0, 1400.0), [Message::Show(Stage::Circle)])
            };
            let mut window = Window::new(&app);
            let start = Instant::now();
            window.frame(start);
            window.frame(start + Duration::from_millis(125));
            window.save_now(name, 1.0);
        }
    });
}

/// A whole frame of the cadran on the processor, as without a graphics card: the
/// pointer moves over the dial, the window is drawn and made into pixels. At one pixel
/// for one in the window of main.png, then at two for one in the window of half of it.
///
/// Run with `cargo test --release -- --ignored --nocapture a_frame_of_the_cadran`.
#[test]
#[ignore = "measures the time of a frame, which says something in release only"]
fn a_frame_of_the_cadran_on_the_processor() {
    with_globals(|| {
        for (width, height, scale) in [(2540.0, 1400.0, 1.0), (1270.0, 700.0, 2.0)] {
            let app = cadran_at(width, height);
            let mut window = Window::new(&app);
            window.settle();
            let theme = app.theme();
            let style = Style {
                text_color: Color::BLACK,
            };
            let size = Size::new((width * scale) as u32, (height * scale) as u32);
            let ground = theme.palette().background;
            let look = crate::ui::Look::current(app.window);
            let plan = crate::ui::Plan::new(app.window, &look);
            let mut times: Vec<_> = (0..30)
                .map(|step| {
                    let start = Instant::now();
                    let angle = step as f32 * 0.2;
                    let far = plan.radius * 0.7;
                    window.point_at(Point::new(
                        plan.circle.x + far * angle.cos(),
                        plan.circle.y + far * angle.sin(),
                    ));
                    window.frame(Instant::now());
                    window
                        .interface
                        .draw(&mut window.renderer, &theme, &style, window.cursor);
                    let pixels = window.renderer.screenshot(size, scale, ground);
                    assert!(!pixels.is_empty());
                    start.elapsed()
                })
                .collect();
            times.sort();
            println!(
                "{width}x{height} at {scale}: half under {:?}, all under {:?}",
                times[15], times[29]
            );
            // 80 and 120 ms on a processor of 2026 (the old circle: 10 ms): the
            // painted pictures are blended at each frame. Twice that is a fault.
            assert!(
                times[15] < Duration::from_millis(250),
                "{width}x{height} at {scale}: {:?}",
                times[15]
            );
        }
    });
}

/// The windows the cadran is drawn in: the three of the mock-ups, the usual screens,
/// halves and quarters of them, and the smallest window.
const SIZES: [(f32, f32); 10] = [
    (2540.0, 1400.0),
    (1920.0, 1080.0),
    (3440.0, 1440.0),
    (1270.0, 1400.0),
    (1270.0, 700.0),
    (1160.0, 560.0),
    (960.0, 540.0),
    (760.0, 1200.0),
    (400.0, 640.0),
    (360.0, 320.0),
];

/// The cadran and its list in every window of `SIZES`, and at 168 % in four of them.
#[test]
fn shots_of_the_cadran_at_every_size() {
    with_globals(|| {
        for (width, height) in SIZES {
            at_one(
                &cadran_at(width, height),
                &format!("cadran-{width}x{height}"),
            );
        }
        for (width, height) in [
            (1920.0, 1080.0),
            (3440.0, 1440.0),
            (1160.0, 560.0),
            (960.0, 540.0),
            (760.0, 1200.0),
        ] {
            let name = format!("cadran-list-{width}x{height}");
            at_one(&listed_at(width, height), &name);
        }
        for (width, height) in [
            (1920.0, 1080.0),
            (1270.0, 1400.0),
            (960.0, 540.0),
            (400.0, 640.0),
        ] {
            let name = format!("cadran-{width}x{height}-168");
            at_one(&change(cadran_at(width, height), LARGE), &name);
        }
        crate::preferences::Prefs::default().standard.apply();
    });
}

/// The mean light of a picture's pixels, from 0 (black) to 1 (white).
fn lightness(pixels: &[u8]) -> f32 {
    let sum: u64 = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| u64::from(pixel[0]) + u64::from(pixel[1]) + u64::from(pixel[2]))
        .sum();
    sum as f32 / (pixels.len() / 4 * 3 * 255) as f32
}

/// Every light theme of colony-ui draws a light window, in the stacked form of
/// half.png, which has the crown, the dial, the bin and the page.
#[test]
fn shots_of_the_light_themes() {
    with_globals(|| {
        let mut count = 0;
        for family in colony_ui::theme::THEME_FAMILIES {
            for variant in family.variants.iter().filter(|variant| variant.is_light()) {
                let app = change(
                    cadran_at(1270.0, 1400.0),
                    [Change::Theme {
                        family: family.key,
                        variant: variant.key,
                    }],
                );
                let name = format!("cadran-light-{}-{}", family.key, variant.key);
                let light = lightness(&at_one(&app, &name));
                assert!(light > 0.55, "{name}: {light}");
                count += 1;
            }
        }
        assert_eq!(count, 23, "the light themes of colony-ui");
        crate::preferences::Prefs::default().standard.apply();
        let dark = lightness(&at_one(&cadran_at(1270.0, 1400.0), "cadran-half"));
        assert!(dark < 0.3, "Lily is dark: {dark}");
    });
}

/// The other eyes: the dyslexia font, the cold themes, high contrast on pages and on
/// a light theme, the names of the keys at 168 % under the pointer and the keyboard,
/// the effects off, and the pages in English.
#[test]
fn shots_of_the_cadran_for_every_eye() {
    with_globals(|| {
        let letters = [Change::DyslexiaFont(true)];
        at_one(
            &change(cadran_at(2540.0, 1400.0), letters),
            "cadran-dyslexia",
        );
        at_one(
            &change(listed_at(2540.0, 1400.0), letters),
            "cadran-list-dyslexia",
        );
        at_one(
            &change(cadran_at(1270.0, 700.0), letters),
            "cadran-short-dyslexia",
        );
        crate::preferences::Prefs::default().standard.apply();

        for (family, variant, name) in [
            ("tokyonight", "night", "cadran-cold-tokyonight"),
            ("nord", "dark", "cadran-cold-nord-list"),
        ] {
            let theme = [Change::Theme { family, variant }];
            let app = if name.ends_with("list") {
                listed_at(2540.0, 1400.0)
            } else {
                cadran_at(2540.0, 1400.0)
            };
            at_one(&change(app, theme), name);
        }
        let nord = [Change::Theme {
            family: "nord",
            variant: "dark",
        }];
        let go = change(cadran_at(2540.0, 1400.0), nord);
        at_one(&with(go, [Message::ShowAllCaches]), "cadran-cold-nord-go");
        crate::preferences::Prefs::default().standard.apply();

        let strong = [Change::HighContrast(true)];
        let go = change(cadran_at(2540.0, 1400.0), strong);
        at_one(
            &with(go, [Message::ShowAllCaches]),
            "cadran-high-contrast-go",
        );
        let past = change(cadran_at(2540.0, 1400.0), strong);
        at_one(
            &with(past, [Message::TravelTo(3)]),
            "cadran-high-contrast-past",
        );
        let light = [
            Change::Theme {
                family: "parchment",
                variant: "light",
            },
            Change::HighContrast(true),
        ];
        at_one(
            &change(cadran_at(2540.0, 1400.0), light),
            "cadran-high-contrast-light",
        );
        crate::preferences::Prefs::default().standard.apply();

        // At 168 % the keys show their icons only and tell their names in a tip.
        let large = change(cadran_at(2540.0, 1400.0), LARGE);
        let look = crate::ui::Look::current(large.window);
        let plan = crate::ui::Plan::new(large.window, &look);
        let crate::ui::crown::Places::Rail(keys) =
            crate::ui::crown::places(&look, plan.circle, plan.radius, plan.keys)
        else {
            panic!("at 168 % the keys are a rail");
        };
        let key = keys[1].center();
        let mut window = Window::new(&large);
        window.point_at(key);
        window.save_at("cadran-168-tip-hover", 1.0);
        let mut window = Window::new(&large);
        (0..7).for_each(|_| window.tab());
        window.save_at("cadran-168-tip-focus", 1.0);
        // Without effects, and with the matter painted above, the two frames differ by
        // the tip only.
        let calm = change(large, [Change::Animations(false)]);
        let under_the_pointer = |after: u64| {
            let mut window = Window::new(&calm);
            window.point_at(key);
            let start = Instant::now();
            window.frame(start);
            window.frame(start + Duration::from_millis(after));
            window.save_now(&format!("cadran-168-tip-after-{after}"), 1.0)
        };
        let before = under_the_pointer(200);
        assert!(
            before != under_the_pointer(400),
            "the tip shows after a moment under the pointer"
        );
        crate::preferences::Prefs::default().standard.apply();

        let still = [Change::Animations(false)];
        at_one(
            &change(listed_at(2540.0, 1400.0), still),
            "cadran-effects-off-list",
        );
        crate::preferences::Prefs::default().standard.apply();

        set_locale(Locale::En);
        at_one(&cadran_at(1270.0, 1400.0), "cadran-english-half");
        at_one(&cadran_at(1270.0, 700.0), "cadran-english-short");
        let mut bin = cadran_at(2540.0, 1400.0);
        let items = ["Jeux/Skyrim", ".cache/paru"].map(|path| node(&bin, path));
        bin = with(bin, [Message::SetAside(items.to_vec()), Message::ShowBin]);
        at_one(&bin, "cadran-english-bin");
        set_locale(Locale::Fr);
    });
}

/// An error takes a band at the top and moves the window down: each painted picture
/// (the keys, the bin, the dial) moves with its widget. Under the band the window is
/// the one of a window that much lower.
#[test]
fn an_error_moves_the_pictures_with_the_window() {
    with_globals(|| {
        // Large enough for the text to stay at its largest scale with and without
        // the band: both windows then have the same plan under it.
        let (width, height) = (3440.0, 1500.0);
        let mut failed = cadran_at(width, height);
        drop(failed.update(Message::EditPath));
        drop(failed.update(Message::TypePath("/nowhere/that/is/not/there".into())));
        drop(failed.update(Message::GoToPath));
        let room = crate::screens::page_size(&failed).height;
        let taken = (height - room).round();
        assert!(taken > 20.0, "the error takes a band: {taken}");
        let moved = at_one(&failed, "error-moves-the-window");
        let plain = at_one(&cadran_at(width, height - taken), "error-without-it");
        // The crown, the corners of the dial and the bin, under the band.
        let (line, band) = (width as usize * 4, taken as usize);
        let mut far = 0;
        let mut seen = 0;
        for y in (150..1100).step_by(3) {
            for x in (30..1600).step_by(3) {
                let a = &moved[(y + band) * line + x * 4..][..3];
                let b = &plain[y * line + x * 4..][..3];
                seen += 1;
                if a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 40) {
                    far += 1;
                }
            }
        }
        assert!(far * 100 < seen, "{far} of {seen} pixels are elsewhere");
    });
}

/// The four pictures of the README, in English: the dial of the mock-ups, a day of
/// the past, what can go with two ticked, identical files with two groups ticked.
#[test]
fn shots_for_the_readme() {
    with_globals(|| {
        set_locale(Locale::En);
        at_one(&cadran_at(2540.0, 1400.0), "readme-circle");
        let past = with(cadran_at(2540.0, 1400.0), [Message::TravelTo(3)]);
        at_one(&past, "readme-past");
        let mut go = cadran_at(2540.0, 1400.0);
        let gigas = node(&go, ".cache/colony-builds/Gigas-target");
        let paru = node(&go, ".cache/paru/clone");
        go = with(
            go,
            [
                Message::ShowAllCaches,
                Message::Tick(gigas),
                Message::Tick(paru),
            ],
        );
        at_one(&go, "readme-what-can-go");
        let copies = sized(copies_found("btrfs"), 2540.0, 1400.0);
        let ticked: Vec<Message> = explorer(&copies)
            .copies
            .results()
            .map(|results| results.found.groups.iter().take(2))
            .into_iter()
            .flatten()
            .map(|group| Message::Copies(Ask::TickGroup(group.number)))
            .collect();
        at_one(&with(copies, ticked), "readme-copies");
        set_locale(Locale::Fr);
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
        still(&sized(main_screen(), 960.0, 540.0), "window-960x540");
        still(&sized(main_screen(), 1160.0, 500.0), "window-1160x500");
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
        let app = change(sized(main_screen(), 960.0, 540.0), large);
        still(&app, "window-960x540-text-168");
        still(
            &with(app, [Message::TravelTo(3)]),
            "window-960x540-text-168-past",
        );
    });
}

/// Folders that the design does not have: none, one, and many of one size.
/// A home folder with these items and nothing else.
fn of(items: Vec<demo::Item>) -> App {
    let mut report = report(false);
    report.scan.tree = demo::tree_of(HOME.as_ref(), &items);
    report.caches.clear();
    app_with(report)
}

/// iced writes such a line at the end of its room. Without an end, that was a panic on
/// the processor and a missing name on the graphics card.
#[test]
fn names_that_are_read_from_the_right_are_in_the_circle() {
    with_globals(|| {
        let circle = |name| {
            let app = of(vec![demo::Item::of(name, 900)]);
            let line = (app.window.width * SCALE) as usize * 4;
            let pixels = still(&app, "from-the-right");
            // The text beside the circle has the name too.
            let left = pixels.chunks(line).flat_map(|line| &line[..line.len() / 2]);
            left.copied().collect::<Vec<_>>()
        };
        let names = [("سفر", "صور العائلة"), ("סרט", "סרטים מהחופש")];
        for (short, long) in names {
            assert!(circle(short) != circle(long), "{long} is not written");
        }
    });
}

#[test]
fn shots_of_other_folders() {
    with_globals(|| {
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
        let file = explorer(&misleading).chosen().unwrap();
        misleading = with(
            misleading,
            [Message::SetAside(vec![file]), Message::AskToMove],
        );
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

/// A past of a few analyses only, `.cache` taking this many GiB at each one.
fn with_past(sizes: &[(i64, u64)]) -> App {
    app_with(demo::report_after(sizes))
}

fn in_the_past(column: usize) -> App {
    with(main_screen(), [Message::TravelTo(column)])
}

#[test]
fn shots_of_the_past() {
    with_globals(|| {
        let past = in_the_past(3);
        still(&past, "past");
        hovered(&past, "past-hover-rest", 380.0, 95.0);
        hovered(&past, "past-hover-chart", 1000.0, 190.0);
        let mut window = Window::new(&past);
        window.operate(crate::ui::focus::on(crate::ui::chart::HANDLE_ID));
        window.save("past-focus");
        still(
            &with(in_the_past(3), [Message::CompareWith(Some(3))]),
            "compared",
        );
        let documents = node(&main_screen(), "Documents");
        let same = [Message::Press(documents), Message::TravelTo(0)];
        still(&with(main_screen(), same), "past-documents");
        let list = [Message::Show(Stage::List), Message::TravelTo(2)];
        still(&with(main_screen(), list), "past-list");
        still(&with_past(&[(12, 100)]), "two-analyses");
        let other = [Message::TravelTo(0)];
        still(&with(with_past(&[(12, 100)]), other), "two-analyses-past");
        // Folders that were there and are gone, and some that were too small.
        let gone = demo::report_with_gone();
        still(&with(app_with(gone), [Message::TravelTo(0)]), "past-gone");
        still(&sized(in_the_past(3), 400.0, 640.0), "past-400x640");
        still(&sized(in_the_past(3), 760.0, 1200.0), "past-760x1200");
        still(&sized(in_the_past(3), 1920.0, 1080.0), "past-1920x1080");
        let enya = Change::Theme {
            family: "stellar_blade",
            variant: "enya",
        };
        still(&change(in_the_past(3), [enya]), "past-light");
        crate::preferences::Prefs::default().apply();
        let large = [
            Change::FontSize(FontSize::Large),
            Change::TextSize(TextSize::XLarge),
        ];
        still(&change(in_the_past(3), large), "past-text-168");
        crate::preferences::Prefs::default().apply();
        set_locale(Locale::En);
        still(&in_the_past(3), "past-english");
    });
}

#[test]
fn shots_of_what_does_not_count() {
    with_globals(|| {
        let app = main_screen();
        let parts = [".cache/colony-builds", "Jeux"].map(|path| node(&app, path));
        let out = || {
            let mut app = with(main_screen(), parts.map(Message::DoNotCount));
            app.notice = None;
            app
        };
        still(&out(), "left-out-chosen");
        let cache = Message::Press(node(&app, ".cache"));
        still(&with(out(), [cache]), "left-out-around");
        still(&with(out(), [Message::Show(Stage::List)]), "left-out-list");
        still(&with(out(), [Message::ShowNotRead]), "left-out-names");
        let told = with(main_screen(), [Message::DoNotCount(parts[1])]);
        still(&told, "left-out-told");
        let menu = Message::OpenMenu(parts[1], Point::new(260.0, 200.0));
        still(&with(main_screen(), [menu]), "menu-of-a-folder");
        let enya = Change::Theme {
            family: "stellar_blade",
            variant: "enya",
        };
        still(&change(out(), [enya]), "left-out-light");
    });
}

#[test]
fn shots_of_the_daily_measure() {
    use crate::engine::measure::{Failure, Place, Run};
    use crate::engine::schedule::TimerState;
    with_globals(|| {
        let asked = |report| {
            let mut app = app_with(report);
            app.daily.timer = Some(TimerState::Missing);
            app
        };
        still(&asked(report(false)), "daily-question");
        still(&asked(report(true)), "daily-question-later");
        still(
            &sized(asked(report(false)), 400.0, 640.0),
            "daily-question-400x640",
        );
        set_locale(Locale::En);
        still(&asked(report(false)), "daily-question-english");
        set_locale(Locale::Fr);

        let page = |timer, on: bool| {
            let mut app = asked(report(true));
            app.daily.timer = Some(timer);
            if on {
                app.prefs.daily.places = vec![
                    Place::of(&Request::folder(HOME)),
                    Place::of(&Request::folder("/mnt/Jeux")),
                ];
                app.prefs.left_out = vec![crate::preferences::LeftOut {
                    path: PathBuf::from(HOME).join(".cache/colony-builds"),
                    size: 116 * demo::GIB,
                }];
                app.daily.log.last = Some(Run {
                    date: demo::NOW - 43_000,
                    seconds: 14,
                    measured: 1,
                    failed: Vec::new(),
                });
            }
            let open = [Message::TogglePreferences, Message::Category(4)];
            let log = app.daily.log.clone();
            let mut app = with(app, open);
            app.daily.log = log;
            sized(app, 1160.0, 900.0)
        };
        still(&page(TimerState::Missing, false), "preferences-time-off");
        let mut lost = page(TimerState::Missing, true);
        lost.prefs.daily.stopped = true;
        lost.prefs.left_out_lost = true;
        still(&lost, "preferences-time-lost");
        still(&page(TimerState::Active, true), "preferences-time");
        let mut broken = page(TimerState::Stopped, true);
        broken.daily.log.last.as_mut().unwrap().failed = vec![Failure {
            place: "/mnt/Jeux".into(),
            reason: Problem::DiskAway.message(),
        }];
        broken.daily.log.untold = Some(crate::engine::measure::Untold {
            date: demo::NOW - 42_000,
            title: "colony-builds a pris 21 Gio".into(),
            reason: "org.freedesktop.DBus.Error.ServiceUnknown".into(),
        });
        still(&broken, "preferences-time-broken");
        still(
            &page(TimerState::Unsupported, false),
            "preferences-time-unsupported",
        );
        still(
            &sized(page(TimerState::Active, true), 420.0, 640.0),
            "preferences-time-narrow",
        );
    });
}

/// One folder that explains the growth, one that moved, and one that is not
/// compared.
#[test]
fn shots_of_the_culprit() {
    with_globals(|| {
        still(&app_with(demo::report_with_culprit()), "culprit");
        let app = app_with(demo::report_with_culprit());
        let videos = Message::Press(node(&app, "Vidéos"));
        still(&with(app, [videos]), "culprit-moved");
        let app = app_with(demo::report_with_culprit());
        let large = [
            Change::FontSize(FontSize::Large),
            Change::TextSize(TextSize::XLarge),
        ];
        still(&change(app, large), "culprit-text-168");
        crate::preferences::Prefs::default().apply();
        let small = sized(app_with(demo::report_with_culprit()), 400.0, 640.0);
        still(&small, "culprit-400x640");
    });
}

fn searched(app: App, typed: &str) -> App {
    let mut app = with(
        app,
        [Message::OpenFinder, Message::TypeToFind(typed.into())],
    );
    if let Some(pattern) = Pattern::new(typed) {
        let tree = explorer(&app).tree();
        let found = search(tree, &pattern, &false.into()).unwrap();
        let number = app.number;
        drop(app.update(Message::Found(number, found)));
    }
    app
}

/// What the look at the disk finds when the user comes back.
fn after_a_while() -> App {
    let mut app = main_screen();
    let news = News {
        gone: vec![node(&app, "Jeux")],
        changed: vec![node(&app, ".cache/paru"), node(&app, "Documents")],
        ..News::default()
    };
    let number = app.look_number;
    drop(app.update(Message::Looked(number, news)));
    app
}

fn reading_at(part: u64) -> App {
    let mut app = app();
    app.screen = Screen::Reading(Reading {
        number: 1,
        request: Request::folder(HOME),
        progress: Progress {
            files: 684_310,
            folders: 101_877,
            size: 220 * part * demo::GIB / 100,
            unreadable: 1,
        },
        circle: demo::growing(part),
        cancelled: std::sync::Arc::default(),
        before: None,
        done: ToRead::default(),
    });
    app
}

const ENYA: Change = Change::Theme {
    family: "stellar_blade",
    variant: "enya",
};
const LARGE: [Change; 2] = [
    Change::FontSize(FontSize::Large),
    Change::TextSize(TextSize::XLarge),
];

#[test]
fn shots_of_a_circle_that_stays_true() {
    with_globals(|| {
        still(&reading_at(60), "live");
        still(&sized(reading_at(60), 400.0, 640.0), "live-400x640");
        still(&change(reading_at(60), [ENYA]), "live-light");
        crate::preferences::Prefs::default().apply();
        still(&app_with(demo::partial_report()), "partial");
        let list = with(
            app_with(demo::partial_report()),
            [Message::Show(Stage::List)],
        );
        still(&list, "partial-list");

        still(&after_a_while(), "changed");
        let games = node(&after_a_while(), "Jeux");
        still(&with(after_a_while(), [Message::Press(games)]), "gone");
        let documents = node(&after_a_while(), "Documents");
        let documents = Message::Press(documents);
        still(&with(after_a_while(), [documents]), "changed-chosen");
        let list = with(after_a_while(), [Message::Show(Stage::List)]);
        still(&list, "changed-list");
        still(&change(after_a_while(), [ENYA]), "changed-light");
        crate::preferences::Prefs::default().apply();

        let mut again = main_screen();
        let documents = node(&again, "Documents");
        again = with(again, [Message::Press(documents), Message::ReadPartAgain]);
        still(&again, "reading-again");

        // Another place, stopped before the end.
        let mut other = main_screen();
        other.data = Some("/nowhere/data".into());
        let place = PathBuf::from("/nowhere/disk");
        other = with(other, [Message::Analyse(Request::folder(&place))]);
        let Screen::Reading(reading) = &mut other.screen else {
            panic!("an analysis runs");
        };
        reading.circle = demo::growing(60);
        reading.progress.size = 130 * demo::GIB;
        still(&other, "live-other-place");
        let mut report = demo::partial_report();
        report.request = Request::folder(&place);
        let films = demo::Item::of("Films", 900);
        report.scan.tree = demo::tree_of(&place, &[films, demo::Item::of("Musique", 300)]);
        let finished = analysis::Event::Finished(std::sync::Arc::new(report));
        let number = other.number;
        let mut other = with(other, [Message::Analysis(number, finished)]);
        other.notice = None;
        still(&other, "partial-other-place");
    });
}

#[test]
fn shots_of_finding() {
    with_globals(|| {
        still(&searched(main_screen(), ""), "find-empty");
        let found = searched(main_screen(), "target");
        still(&found, "find");
        still(&with(found, [Message::FindNext(Step::Next)]), "find-next");
        still(&searched(main_screen(), "xyz"), "find-nothing");
        let list = with(main_screen(), [Message::Show(Stage::List)]);
        still(&searched(list, "*"), "find-list");
        let small = sized(main_screen(), 400.0, 640.0);
        still(&searched(small, "target"), "find-400x640");
        let high = sized(main_screen(), 760.0, 1200.0);
        still(&searched(high, "target"), "find-760x1200");
        let large = sized(main_screen(), 2560.0, 1440.0);
        still(&searched(large, "target"), "find-2560x1440");
        still(
            &searched(change(main_screen(), LARGE), "target"),
            "find-text-168",
        );
        crate::preferences::Prefs::default().apply();
        still(
            &searched(change(main_screen(), [ENYA]), "target"),
            "find-light",
        );
    });
}

#[test]
fn shots_of_everything_that_can_go() {
    with_globals(|| {
        let rich = || with(app_with(demo::rich_report()), [Message::ShowAllCaches]);
        still(&rich(), "all-that-can-go");
        let target = node(&rich(), BUILDS);
        let debug = node(&rich(), &format!("{BUILDS}/debug/incremental"));
        let opened = [Message::OpenParts(target, true), Message::Tick(debug)];
        still(&with(rich(), opened.clone()), "parts-of-a-build");
        still(
            &sized(with(rich(), opened.clone()), 1160.0, 1100.0),
            "parts-high",
        );
        still(&sized(rich(), 600.0, 900.0), "all-that-can-go-600x900");
        still(&sized(rich(), 2560.0, 1440.0), "all-that-can-go-2560x1440");
        still(
            &change(sized(rich(), 1160.0, 1100.0), LARGE),
            "all-that-can-go-text-168",
        );
        crate::preferences::Prefs::default().apply();
        still(
            &change(sized(with(rich(), opened), 1160.0, 1100.0), [ENYA]),
            "all-that-can-go-light",
        );
        crate::preferences::Prefs::default().apply();

        let app = app_with(demo::rich_report());
        let steam = [
            ("Jeux/steamapps/common/dota 2 beta", "steam-game"),
            ("Jeux/steamapps/compatdata/570", "steam-prefix"),
            ("Jeux/steamapps/shadercache/999", "steam-unknown"),
        ];
        for (path, name) in steam {
            let part = Message::GoTo(node(&app, path));
            still(&with(app_with(demo::rich_report()), [part]), name);
        }
        let prefix = "Jeux/steamapps/compatdata/570";
        let caution = Caution::WinePrefix(PathBuf::from(HOME).join(prefix));
        let review = Review {
            cautions: vec![caution],
            ..Review::default()
        };
        let app = asked(app_with(demo::rich_report()), &[prefix], vec![Ok(review)]);
        still(&app, "steam-prefix-asked");

        // A store that programs run from: a command, and no box.
        let mut report = demo::rich_report();
        report.advice[0].what = What::Pnpm {
            holds_programs: true,
        };
        report.advice[0].command = Some("pnpm store prune".into());
        let pnpm = with(app_with(report), [Message::ShowAllCaches]);
        still(&sized(pnpm, 1160.0, 1100.0), "pnpm");
    });
}

#[test]
fn shots_of_a_whole_disk() {
    with_globals(|| {
        let disk = |used, is_tight| app_with(demo::disk_report(used, is_tight));
        still(&disk(520, false), "disk");
        still(&with(disk(520, false), [Message::ShowRest]), "rest");
        let tight = || with(sized(disk(520, true), 1160.0, 1000.0), [Message::ShowRest]);
        still(&tight(), "rest-tight");
        still(&with(disk(390, false), [Message::ShowRest]), "rest-less");
        hovered(&disk(520, false), "disk-hover-hidden", 330.0, 165.0);
        still(
            &sized(with(disk(520, true), [Message::ShowRest]), 400.0, 640.0),
            "rest-400x640",
        );
        still(&change(tight(), [ENYA]), "rest-light");
        crate::preferences::Prefs::default().apply();

        let mut home = main_screen();
        // The invented home folder is on this disk.
        home.disks.as_mut().unwrap()[0].root = PathBuf::from(HOME).parent().unwrap().into();
        let up = with(home, [Message::Up]);
        still(&up, "disk-above");
        hovered(&up, "disk-above-hover", 250.0, 380.0);
        let computer = with(up, [Message::Up]);
        still(&computer, "computer-above");
        set_locale(Locale::En);
        still(&with(disk(520, true), [Message::ShowRest]), "rest-english");
        still(
            &with(app_with(demo::rich_report()), [Message::ShowAllCaches]),
            "all-that-can-go-english",
        );
        still(&after_a_while(), "changed-english");
    });
}

#[test]
fn shots_of_every_width() {
    with_globals(|| {
        still(&sized(main_screen(), 600.0, 800.0), "window-600x800");
        still(&sized(main_screen(), 2560.0, 1440.0), "window-2560x1440");
        let page = [
            Message::TogglePreferences,
            Message::ToggleSection("drawing"),
        ];
        still(&with(main_screen(), page), "preferences-drawing");
    });
}

fn ask(app: App, asks: impl IntoIterator<Item = Ask>) -> App {
    with(app, asks.into_iter().map(Message::Copies))
}

#[test]
fn shots_of_the_copies() {
    with_globals(|| {
        let folders = || ask(app_with(demo::report_with_copies()), [Ask::Open]);
        still(&folders(), "copies-folders");
        let chosen =
            ["Documents", "Vidéos"].map(|name| Ask::Folder(PathBuf::from(HOME).join(name)));
        still(&ask(folders(), chosen.clone()), "copies-folders-chosen");
        still(
            &sized(ask(folders(), chosen.clone()), 400.0, 640.0),
            "copies-folders-400x640",
        );

        let progress = |step, done, total| copies_search::Progress { step, done, total };
        for (name, progress) in [
            ("copies-lengths", progress(Part::Lengths, 41_200, 0)),
            (
                "copies-searching",
                progress(Part::Contents, 14 * demo::GIB, 38 * demo::GIB),
            ),
        ] {
            let mut app = ask(folders(), chosen.clone());
            if let Screen::Ready(explorer) = &mut app.screen {
                let folders = explorer.copies.folders.clone();
                explorer.copies = Copies::searching(progress);
                explorer.copies.folders = folders;
            }
            still(&app, name);
            still(&with(app, [Message::CloseSide]), &format!("{name}-closed"));
        }

        still(&copies_found("btrfs"), "copies");
        let app = copies_found("btrfs");
        let line = on_the_line_of(&app, 3);
        hovered(&app, "copies-hover-line", line.x, line.y);
        still(&copies_found("ext4"), "copies-ext4");
        let ticked = [0, 1, 4].map(Ask::TickGroup);
        still(&ask(copies_found("btrfs"), ticked.clone()), "copies-ticked");
        still(
            &sized(ask(copies_found("btrfs"), ticked.clone()), 400.0, 640.0),
            "copies-400x640",
        );
        still(
            &sized(ask(copies_found("btrfs"), ticked), 2560.0, 1440.0),
            "copies-2560x1440",
        );

        let group = |format: &str, number| ask(copies_found(format), [Ask::OpenGroup(number)]);
        still(&group("btrfs", 0), "copies-group");
        still(&group("btrfs", 1), "copies-pair");
        still(&group("ext4", 1), "copies-pair-ext4");
        still(&group("btrfs", 6), "copies-pair-shared");
        still(&group("btrfs", 4), "copies-pair-of-a-program");
        let home = |path: &str| PathBuf::from(HOME).join(path);
        let leave = |path: &str| Ask::Tick(home(path));
        let leaving = || {
            let two = [COPY_DOWNLOADED, COPY_OF_FILMS].map(leave);
            ask(group("btrfs", 0), two)
        };
        still(&leaving(), "copies-group-ticked");
        still(&sized(leaving(), 400.0, 640.0), "copies-group-400x640");
        still(&group("btrfs", 2), "copies-group-of-five");
        still(&one_large_group(300), "copies-group-300");
        let locked = ask(group("btrfs", 4), [Ask::Keep(home(COPY_OF_A_GAME))]);
        still(&locked, "copies-none-goes");
        still(&sized(locked, 400.0, 640.0), "copies-none-goes-400x640");
        let one = ask(group("btrfs", 4), [Ask::Tick(home(COPY_OF_A_GAME))]);
        still(&one, "copies-one-ticked");
        let waiting = ask(leaving(), [Ask::SetAside]);
        still(&waiting, "copies-next-group");
        let waiting = ask(waiting, [Ask::CloseGroup]);
        still(&waiting, "copies-wait");
        let list = with(waiting, [Message::ShowBin]);
        still(&list, "copies-waiting-list");
        let mut asked = with(list, [Message::AskToMove]);
        if let Side::Basket(basket) = &mut asked.side {
            let number = basket.number;
            let answers =
                (0..2).map(|index| Message::Reviewed(number, index, Ok(Review::default())));
            asked = with(asked, answers.collect::<Vec<_>>());
        }
        still(&asked, "copies-confirmation");
        if let Side::Basket(basket) = &mut asked.side {
            basket.send();
            let (_, all) = basket.compared.unwrap();
            basket.compared = Some((all / 3, all));
        }
        still(&asked, "copies-comparing");
        still(&sized(asked, 400.0, 640.0), "copies-comparing-400x640");
        let mut sharing = ask(copies_found("btrfs"), [Ask::TickGroup(0), Ask::Share]);
        let number = sharing.number;
        let half = copies_share::Event::Progress {
            done: 5 * demo::GIB,
            total: 12 * demo::GIB,
        };
        sharing = with(sharing, [Message::CopiesShared(number, Some(half))]);
        still(&sharing, "copies-sharing");
        let done = copies_share::Shared {
            group: 0,
            troubles: Vec::new(),
            blocks: explorer(&sharing).copies.results().unwrap().found.groups[0]
                .twins
                .iter()
                .map(|twin| (twin.path.clone(), 0))
                .collect(),
        };
        let done = Message::CopiesShared(number, Some(copies_share::Event::Group(done)));
        let done = with(sharing, [done, Message::CopiesShared(number, None)]);
        still(&done, "copies-shared");

        let very_large = [
            Change::FontSize(FontSize::Large),
            Change::TextSize(TextSize::XLarge),
        ];
        still(
            &change(copies_found("btrfs"), very_large),
            "copies-text-168",
        );
        still(&change(leaving(), very_large), "copies-group-text-168");
        still(
            &change(ask(folders(), chosen.clone()), very_large),
            "copies-folders-text-168",
        );
    });
    with_globals(|| {
        let light = Change::Theme {
            family: "stellar_blade",
            variant: "enya",
        };
        still(&change(copies_found("btrfs"), [light]), "copies-light");
        let pair = ask(copies_found("btrfs"), [Ask::OpenGroup(1)]);
        still(&change(pair, [light]), "copies-pair-light");
    });
    with_globals(|| {
        set_locale(Locale::En);
        still(&copies_found("btrfs"), "copies-english");
        let pair = ask(copies_found("btrfs"), [Ask::OpenGroup(1)]);
        still(&pair, "copies-pair-english");
        let folders = ask(app_with(demo::report_with_copies()), [Ask::Open]);
        still(&folders, "copies-folders-english");
    });
}

const COPY_DOWNLOADED: &str = "Téléchargements/mariage (1).mkv";
const COPY_OF_A_GAME: &str = "Téléchargements/textures.bsa";
const COPY_OF_FILMS: &str = "Vidéos/mariage.mkv";

/// Thrown away, not emptied yet, with a folder that nobody could read.
#[test]
fn shots_after_a_cleaning() {
    with_globals(|| {
        let app = || app_with(super::demo::report_after_cleaning());
        let local = node(&app(), ".local");
        still(&with(app(), [Message::GoTo(local)]), "cleaned");
        let bin = node(&app(), ".local/share/Trash");
        still(&with(app(), [Message::GoTo(bin)]), "cleaned-bin");
        let below = with(app(), [Message::Enter(bin)]);
        still(&sized(below, 1160.0, 525.0), "cleaned-below");
        let list = [Message::Enter(bin), Message::Show(Stage::List)];
        let mut list = with(app(), list);
        list.other = Some(Box::new(super::demo::explorer(
            super::demo::partial_report(),
        )));
        let list = with(sized(list, 950.0, 1050.0), [Message::ShowContents]);
        still(&list, "cleaned-list");
        still(&with(app(), [Message::ShowNotRead]), "cleaned-not-read");
        let mut told = with(app(), [Message::ShowContents]);
        drop(told.tell(crate::wording::count("was_put_back", 1)));
        still(&told, "cleaned-message");
    });
}
