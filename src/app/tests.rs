use super::basket::State;
use super::demo::{HOME, NOW, app, app_with, explorer, guard, report, with_globals};
use super::explorer::{CacheLine, Explorer, Stage, Step};
use super::*;
use crate::engine::bin::CAN_PUT_BACK;
use crate::engine::scan::ScanError;
use crate::engine::tree::{Found, Kind, Tree};
use crate::preferences::tests::Folder;
use colony_ui::FontSize;
use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Location, Modifiers};
use iced::{Point, Settings};
use iced_test::simulator::Simulator;
use std::path::Path;

pub(super) fn demo() -> App {
    app_with(report(true))
}

pub(super) fn view(app: &App) -> &Explorer {
    match &app.screen {
        Screen::Ready(explorer) => explorer,
        other => panic!("no analysis on screen: {other:?}"),
    }
}

pub(super) fn node(app: &App, path: &str) -> NodeId {
    view(app).tree().find(&Path::new(HOME).join(path)).unwrap()
}

pub(super) fn chosen_name(explorer: &Explorer) -> String {
    let name = explorer.tree().name(explorer.chosen().unwrap());
    name.to_string_lossy().into_owned()
}

/// Does what a message asks, without running the tasks it starts.
pub(super) fn send(app: &mut App, message: Message) {
    drop(app.update(message));
}

pub(super) fn press(app: &mut App, key: Key, code: Code, modifiers: Modifiers) {
    send(
        app,
        Message::Key(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: Physical::Code(code),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        }),
    );
}

pub(super) fn named(app: &mut App, key: Named) {
    // The place of a named key is never looked at.
    press(app, Key::Named(key), Code::F24, Modifiers::empty());
}

pub(super) fn letter(app: &mut App, letter: &str, code: Code) {
    press(app, Key::Character(letter.into()), code, Modifiers::empty());
}

fn settings() -> Settings {
    Settings {
        fonts: colony_ui::fonts::BYTES
            .into_iter()
            .map(Into::into)
            .collect(),
        default_font: colony_ui::ui_font(),
        ..Settings::default()
    }
}

/// Clicks in the window, and does what it asks.
fn click(app: &mut App, at: Point) {
    let messages: Vec<Message> = {
        let mut window = Simulator::with_size(settings(), app.window, app.view());
        let _ = window.snapshot(&app.theme()).unwrap();
        window.point_at(at);
        window.simulate(iced_test::simulator::click());
        window.into_messages().collect()
    };
    for message in messages {
        send(app, message);
    }
}

#[test]
fn the_analysis_opens_on_what_grew_and_nothing_is_ticked() {
    let explorer = explorer(report(true));
    assert_eq!(chosen_name(&explorer), ".cache");
    assert!(explorer.about().unwrap().grown);
    assert!(explorer.ticked().is_empty());

    let slices = explorer.rings().slices;
    let popped = &slices[explorer.popped(&slices).unwrap()];
    let name = explorer.tree().name(popped.what);
    assert_eq!(name, "colony-builds", "what explains the growth comes out");
    let documents = slices
        .iter()
        .find(|slice| slice.ring == 0 && explorer.tree().name(slice.what) == "Documents");
    assert!(!explorer.has_grown(documents.unwrap().what));
}

#[test]
fn the_arrows_go_around_the_rings_and_between_them() {
    let mut explorer = explorer(report(true));
    let mut go = |step| {
        explorer.step_in_circle(step);
        chosen_name(&explorer)
    };
    assert_eq!(go(Step::Next), "Documents");
    assert_eq!(go(Step::Outwards), "Repositories");
    assert_eq!(go(Step::Next), "Photos de famille");
    assert_eq!(go(Step::Inwards), "Documents");
    assert_eq!(go(Step::Previous), ".cache");
    assert_ne!(go(Step::Previous), ".cache", "it goes around");
    assert_eq!(go(Step::Next), ".cache");
}

#[test]
fn a_folder_opens_and_closes_at_the_same_place() {
    let mut app = demo();
    named(&mut app, Named::ArrowRight);
    named(&mut app, Named::Enter);
    let explorer = view(&app);
    assert_eq!(explorer.folder(), node(&app, "Documents"));
    assert_eq!(chosen_name(explorer), "Repositories");
    assert!(explorer.motion().is_some());

    named(&mut app, Named::Backspace);
    assert_eq!(chosen_name(view(&app)), "Documents");
    named(&mut app, Named::Backspace);
    assert!(
        matches!(app.screen, Screen::Start),
        "above the first folder"
    );
}

#[test]
fn ticks_do_not_follow_to_a_place_where_they_are_out_of_sight() {
    let mut app = demo();
    letter(&mut app, "l", Code::KeyL);
    assert_eq!(view(&app).stage, Stage::List);
    named(&mut app, Named::Space);
    named(&mut app, Named::ArrowDown);
    named(&mut app, Named::Space);
    assert_eq!(view(&app).ticked().len(), 2);
    named(&mut app, Named::Space);
    assert_eq!(view(&app).ticked().len(), 1);

    for leave in [
        Message::Enter(node(&app, "Documents")),
        Message::Show(Stage::LargeFiles),
        Message::ShowCaches,
        Message::Show(Stage::Circle),
    ] {
        let mut app = demo();
        send(&mut app, Message::Show(Stage::List));
        let tick = node(&app, "Jeux");
        send(&mut app, Message::Tick(tick));
        let name = format!("{leave:?}");
        send(&mut app, leave);
        assert!(view(&app).ticked().is_empty(), "after {name}");
    }
}

#[test]
fn digits_work_by_place_and_letters_open_the_views() {
    let mut app = demo();
    // The third key of a French keyboard, without Shift.
    letter(&mut app, "\"", Code::Digit3);
    assert_eq!(chosen_name(view(&app)), ".local");
    letter(&mut app, "f", Code::KeyF);
    assert_eq!(view(&app).stage, Stage::LargeFiles);
    assert_eq!(chosen_name(view(&app)), "vacances 2024.mkv");
    letter(&mut app, "b", Code::KeyB);
    assert!(matches!(app.side, Side::Bin(0)));
    named(&mut app, Named::ArrowDown);
    named(&mut app, Named::ArrowDown);
    assert!(matches!(app.side, Side::Bin(1)), "it stops at the last one");

    named(&mut app, Named::Escape);
    assert!(matches!(app.side, Side::About));
    named(&mut app, Named::Escape);
    assert_eq!(view(&app).stage, Stage::Circle);
}

#[test]
fn preferences_keep_the_keys_away_from_the_circle() {
    let mut app = demo();
    press(
        &mut app,
        Key::Character(",".into()),
        Code::Comma,
        Modifiers::COMMAND,
    );
    assert!(app.preferences_open);
    named(&mut app, Named::Delete);
    named(&mut app, Named::ArrowRight);
    assert!(matches!(app.side, Side::About));
    assert_eq!(chosen_name(view(&app)), ".cache");
    named(&mut app, Named::Escape);
    assert!(!app.preferences_open);
}

#[test]
fn what_can_go_is_grouped_and_leaves_out_what_is_protected() {
    let mut app = demo();
    send(&mut app, Message::ShowCaches);
    assert!(
        view(&app).ticked().is_empty(),
        "nothing is ticked in advance"
    );
    let groups = |app: &App| -> Vec<_> {
        let lines = view(app).cache_lines().iter();
        lines
            .filter_map(|line| match line {
                CacheLine::Group { rule, nodes, .. } => Some((*rule, nodes.len())),
                _ => None,
            })
            .collect()
    };
    use crate::engine::caches::Rule;
    assert_eq!(
        groups(&app),
        [(Rule::CargoTarget, 3), (Rule::Paru, 1), (Rule::Uv, 1)],
        "largest first"
    );
    let lines = view(&app).cache_lines().len();
    assert_eq!(lines, 3 + 3, "a group of one is one line");
    // The first line is the group: Space ticks all of it.
    named(&mut app, Named::Space);
    assert_eq!(view(&app).ticked().len(), 3);
    named(&mut app, Named::Space);
    assert!(view(&app).ticked().is_empty());

    send(&mut app, Message::ShowProtection);
    assert!(app.preferences_open);
    app.entry = "~/.cache/colony-*".into();
    send(&mut app, Message::AddEntry);
    send(&mut app, Message::TogglePreferences);
    assert!(app.entry.is_empty());
    assert!(matches!(app.side, Side::About), "the list may be wrong now");
    send(&mut app, Message::ShowCaches);
    assert_eq!(groups(&app), [(Rule::Paru, 1), (Rule::Uv, 1)]);
    assert_eq!(view(&app).protected_caches().0, 3);

    let line = "~/.cache/colony-*".to_string();
    send(&mut app, Message::RemoveEntry(line));
    send(&mut app, Message::ShowCaches);
    assert_eq!(groups(&app).len(), 3);
}

#[test]
fn an_entry_that_protects_nothing_is_not_added() {
    let mut app = demo();
    for wrong in ["Documents", "/", "~/../other"] {
        app.entry = wrong.into();
        send(&mut app, Message::AddEntry);
        assert!(app.entry_error.is_some(), "{wrong}");
        assert_eq!(app.entry, wrong, "it stays to be corrected");
    }
    assert!(app.prefs.protected.is_empty());
}

/// A name that is changed on its way into the list would protect nothing.
#[test]
fn a_picked_folder_is_protected_or_an_error_is_shown() {
    let folder = Folder::new("app-picked");
    let home = folder.0.canonicalize().unwrap();
    let mut app = App::new(Prefs::default(), None, Some(Places::below(&home)), None);
    let names = [
        std::ffi::OsString::from("Thèse"),
        "Docs ".into(),
        #[cfg(target_os = "linux")]
        std::os::unix::ffi::OsStringExt::from_vec(b"Th\xe8se".to_vec()),
    ];
    for name in names {
        let picked = home.join(&name);
        send(&mut app, Message::EntryPicked(Some(picked.clone())));
        let reason = app.guard().unwrap().protection.reason(&picked);
        assert_ne!(reason.is_some(), app.entry_error.is_some(), "{name:?}");
    }
    assert_eq!(app.prefs.protected.len(), 1);
}

fn accepted() -> Result<Review, Refusal> {
    Ok(Review::default())
}

/// A demo window that asks to move two folders.
fn asked() -> App {
    let mut app = demo();
    send(&mut app, Message::Show(Stage::List));
    for path in ["Jeux", "Documents/Factures"] {
        let tick = node(&app, path);
        send(&mut app, Message::Tick(tick));
    }
    send(&mut app, Message::SetTickedAside);
    send(&mut app, Message::AskToMove);
    app
}

fn basket(app: &App) -> &Basket {
    match &app.side {
        Side::Basket(basket) => basket,
        other => panic!("no question on screen: {other:?}"),
    }
}

fn entry(path: &str) -> Entry {
    let mut entry = super::demo::entries().remove(0);
    entry.original = Path::new(HOME).join(path);
    entry
}

#[test]
fn only_what_was_accepted_moves_and_leaves_the_circle() {
    let mut app = asked();
    let number = basket(&app).number;
    assert_eq!(basket(&app).phase, Phase::Checking);
    send(&mut app, Message::Move);
    assert_eq!(basket(&app).phase, Phase::Checking, "not before the checks");

    let refusal = Refusal::InUse("steam".into());
    send(&mut app, Message::Reviewed(number, 0, Err(refusal)));
    send(&mut app, Message::Reviewed(number, 1, accepted()));
    assert_eq!(basket(&app).phase, Phase::Ready);
    let size = view(&app)
        .tree()
        .node(node(&app, "Documents/Factures"))
        .size;
    assert_eq!(basket(&app).gain, size);

    let candidates = match &mut app.side {
        Side::Basket(basket) => basket.send(),
        _ => unreachable!(),
    };
    assert_eq!(candidates.len(), 1);
    // Nothing else can happen until it is done.
    send(&mut app, Message::AnalyseAgain);
    send(&mut app, Message::Show(Stage::Circle));
    send(&mut app, Message::CloseSide);
    assert_eq!(basket(&app).phase, Phase::Moving);
    assert!(basket(&app).cancelled.load(Ordering::Relaxed));

    let before = view(&app).tree().node(view(&app).folder()).size;
    send(
        &mut app,
        Message::Moved(number, 0, Ok(entry("Documents/Factures"))),
    );
    assert_eq!(basket(&app).phase, Phase::Done);
    assert!(matches!(basket(&app).items[0].state, State::Refused(_)));
    let explorer = view(&app);
    let after = explorer.tree().node(explorer.folder()).size;
    assert_eq!(before - after, size);
    let gone = Path::new(HOME).join("Documents/Factures");
    assert_eq!(explorer.tree().find(&gone), None);
    assert!(
        explorer
            .ticked()
            .is_subset(&HashSet::from([node(&app, "Jeux")]))
    );
}

#[test]
fn answers_for_a_closed_question_are_ignored() {
    let mut app = asked();
    let number = basket(&app).number;
    let cancelled = Arc::clone(&basket(&app).cancelled);
    named(&mut app, Named::Escape);
    assert!(matches!(app.side, Side::Waiting(0)));
    assert!(cancelled.load(Ordering::Relaxed), "the checks stop");
    assert!(view(&app).ticked().is_empty());

    assert_eq!(app.waiting.items().len(), 2, "they still wait");
    named(&mut app, Named::Enter);
    assert_ne!(basket(&app).number, number);
    send(&mut app, Message::Reviewed(number, 0, accepted()));
    assert_eq!(basket(&app).waiting(), basket(&app).items.len());
}

#[test]
fn checks_that_die_refuse_what_is_left() {
    let mut app = asked();
    let number = basket(&app).number;
    send(&mut app, Message::Reviewed(number, 0, accepted()));
    send(&mut app, Message::BasketEnded(number));
    assert_eq!(basket(&app).phase, Phase::Ready);
    assert_eq!(basket(&app).accepted().count(), 1);
}

#[test]
fn without_the_list_of_protected_folders_nothing_moves() {
    let mut app = demo();
    let games = node(&app, "Jeux");
    send(&mut app, Message::SetAside(vec![games]));
    app.prefs.protection_lost = true;
    send(&mut app, Message::AskToMove);
    assert!(matches!(app.side, Side::About));
    assert!(app.notice.as_ref().unwrap().is_error);

    send(&mut app, Message::ListIsComplete);
    send(&mut app, Message::AskToMove);
    assert!(matches!(app.side, Side::Basket(_)));
}

#[test]
fn a_cancelled_analysis_gives_back_the_one_before() {
    let mut app = demo();
    app.data = Some("/nowhere/data".into());
    let documents = node(&app, "Documents");
    send(&mut app, Message::Enter(documents));
    send(&mut app, Message::AnalyseAgain);
    let Screen::Reading(Reading { number, .. }) = &app.screen else {
        panic!("it reads");
    };
    let number = *number;
    let cancelled = analysis::Event::Failed(ScanError::Cancelled);
    send(&mut app, Message::Analysis(number - 1, cancelled.clone()));
    assert!(matches!(app.screen, Screen::Reading(_)), "an older one");
    send(&mut app, Message::Analysis(number, cancelled));
    assert_eq!(view(&app).folder(), node(&app, "Documents"));

    // A new analysis opens on the same folder.
    send(&mut app, Message::AnalyseAgain);
    let finished = analysis::Event::Finished(Arc::new(report(true)));
    let number = app.number;
    send(&mut app, Message::Analysis(number, finished));
    assert_eq!(view(&app).folder(), node(&app, "Documents"));
    let late = Message::AnalysisEnded(app.number);
    send(&mut app, late);
    assert!(matches!(app.screen, Screen::Ready(_)));
}

#[test]
fn enter_starts_with_the_home_folder_and_a_dead_analysis_says_so() {
    let mut app = app();
    app.data = Some("/nowhere/data".into());
    named(&mut app, Named::Enter);
    assert!(
        matches!(&app.screen, Screen::Reading(reading) if reading.request.root == Path::new(HOME))
    );
    let ended = Message::AnalysisEnded(app.number);
    send(&mut app, ended);
    assert!(matches!(&app.screen, Screen::Failed { reason, .. } if !reason.is_empty()));
}

#[test]
fn the_window_answers_to_the_mouse() {
    with_globals(|| {
        let app = demo();
        let look = Look::current(app.window);
        let plan = Plan::new(app.window, &look);
        let place = |app: &App, path: &str| screens::place_of(app, view(app), node(app, path));
        // Documents, in the first ring, then in it.
        let mut app = app;
        let documents = place(&app, "Documents");
        click(&mut app, documents);
        assert_eq!(chosen_name(view(&app)), "Documents");
        click(&mut app, documents);
        assert_eq!(view(&app).folder(), node(&app, "Documents"));
        click(&mut app, plan.circle);
        assert_eq!(view(&app).folder(), view(&app).tree().root());

        // The button of the page, when its folder is chosen.
        let cache = place(&app, ".cache");
        click(&mut app, cache);
        assert_eq!(chosen_name(view(&app)), ".cache");
        let mut live = super::live::Live::new(app);
        let button = super::layout_tests::texts(&mut live)
            .into_iter()
            .find(|(text, _)| text == t("see_what_can_go"))
            .map(|(_, bounds)| bounds.center());
        let mut app = live.app;
        click(&mut app, button.expect("the button of the page"));
        assert!(matches!(app.side, Side::Caches(_)));
        send(&mut app, Message::CloseSide);

        let bin = Point::new(
            plan.corners.bin.x,
            plan.corners.bin.y + 85.0 * plan.corners.bin_size,
        );
        click(&mut app, bin);
        assert!(matches!(app.side, Side::Bin(_)));
        send(&mut app, Message::CloseSide);
        click(
            &mut app,
            Point::new(plan.top.name.x + 20.0, plan.top.name.y),
        );
        assert!(app.preferences_open);
    });
}

#[test]
fn a_disk_left_out_is_read_when_the_user_asks() {
    with_globals(|| {
        let found = |name: &'static str, kind| Found {
            name: name.as_ref(),
            kind,
            size: 0,
            modified: 0,
            seal: 0,
        };
        let mut tree = Tree::new(Path::new(HOME), found("ada", Kind::Folder));
        tree.add(tree.root(), found("Disque externe", Kind::Mount));
        tree.finish();
        let mut report = report(false);
        report.scan.tree = tree;
        report.caches.clear();
        let mut app = app_with(report);
        app.data = Some("/nowhere/data".into());

        let asked: Vec<_> = {
            let mut window = Simulator::with_size(settings(), app.window, app.view());
            window.click("Analyser aussi").unwrap();
            window.into_messages().collect()
        };
        for message in asked {
            send(&mut app, message);
        }
        let Screen::Reading(reading) = &app.screen else {
            panic!("it reads");
        };
        assert_eq!(
            reading.request.enter,
            [Path::new(HOME).join("Disque externe")]
        );
    });
}

/// The window gives the keyboard to this button by its name.
#[test]
fn the_question_opens_on_cancel() {
    with_globals(|| {
        let app = asked();
        let mut window = Simulator::with_size(Settings::default(), app.window, app.view());
        assert!(window.find(iced_test::selector::id(CANCEL)).is_ok());
    });
}

#[test]
fn a_preference_change_is_saved_at_once() {
    with_globals(|| {
        let folder = Folder::new("app-save");
        let path = folder.0.join("preferences").join("preferences.json");
        let mut app = app();
        app.prefs_path = Some(path.clone());

        send(
            &mut app,
            Message::Preference(Change::FontSize(FontSize::Large)),
        );
        assert_eq!(app.notice, None);
        let theme = Change::Theme {
            family: "gruvbox",
            variant: "dark",
        };
        send(&mut app, Message::Preference(theme));
        assert!(app.notice.is_some(), "a theme change says so");

        let saved = preferences::load(&path).unwrap();
        assert_eq!(saved, app.prefs);
        assert_eq!(saved.standard.font_size, FontSize::Large);
    });
}

/// Whatever is changed first, the user has to confirm the list.
#[test]
fn a_list_lost_with_a_damaged_file_stays_lost_until_it_is_confirmed() {
    with_globals(|| {
        let folder = Folder::new("app-damaged");
        let path = folder.0.join("preferences.json");
        std::fs::write(&path, r#"{"protected": ["~/keep"], "language": "#).unwrap();
        let mut app = demo();
        let games = node(&app, "Jeux");
        send(&mut app, Message::SetAside(vec![games]));
        app.prefs = Prefs::after_a_loss();
        app.prefs_path = Some(path.clone());

        send(&mut app, Message::Language(Language::Fr));
        app.entry = "~/one".into();
        send(&mut app, Message::AddEntry);
        let saved = preferences::load(&path).unwrap();
        assert_eq!(saved.protected, ["~/one"]);
        assert!(saved.protection_lost, "after a restart too");
        send(&mut app, Message::AskToMove);
        assert!(matches!(app.side, Side::About));
        let kept = std::fs::read_to_string(preferences::damaged_path(&path));
        assert!(kept.unwrap().contains("~/keep"));

        send(&mut app, Message::ListIsComplete);
        assert!(!preferences::load(&path).unwrap().protection_lost);
        send(&mut app, Message::AskToMove);
        assert!(matches!(app.side, Side::Basket(_)));
    });
}

#[test]
fn a_second_window_keeps_and_follows_the_list_of_the_first() {
    with_globals(|| {
        let folder = Folder::new("app-two-windows");
        let path = folder.0.join("preferences.json");
        let [mut one, mut two] = [demo(), demo()];
        one.prefs_path = Some(path.clone());
        two.prefs_path = Some(path.clone());

        one.entry = "~/Jeux".into();
        send(&mut one, Message::AddEntry);
        // What the second window moves is checked with what the first wrote.
        let guards = two.guards().unwrap();
        let games = Path::new(HOME).join("Jeux");
        assert!(guards().unwrap().protection.reason(&games).is_some());
        send(&mut two, Message::AskToMove);
        assert_eq!(two.prefs.protected, ["~/Jeux"]);

        two.entry = "~/Musique".into();
        send(&mut two, Message::AddEntry);
        send(&mut one, Message::Language(Language::En));
        assert_eq!(one.prefs.protected, ["~/Jeux", "~/Musique"]);
        send(&mut two, Message::RemoveEntry("~/Jeux".into()));
        let saved = preferences::load(&path).unwrap();
        assert_eq!(saved.protected, ["~/Musique"]);
        assert_eq!(saved.language, Language::En);

        std::fs::write(&path, "{").unwrap();
        assert!(matches!(guards(), Err(Refusal::ListLost)));
    });
}

/// The disk is full: the change is not forgotten at the next one.
#[test]
fn a_change_that_was_not_saved_is_saved_with_the_next_one() {
    with_globals(|| {
        let folder = Folder::new("app-unsaved");
        let path = folder.0.join("config").join("preferences.json");
        let mut app = demo();
        app.prefs_path = Some(path.clone());
        // A file where the folder should be.
        std::fs::write(folder.0.join("config"), "").unwrap();
        app.entry = "~/keep".into();
        send(&mut app, Message::AddEntry);
        assert_eq!(app.prefs.protected, ["~/keep"]);
        assert!(app.notice.as_ref().unwrap().is_error);

        std::fs::remove_file(folder.0.join("config")).unwrap();
        send(&mut app, Message::Language(Language::Fr));
        assert_eq!(preferences::load(&path).unwrap().protected, ["~/keep"]);
    });
}

#[test]
fn what_is_protected_during_an_analysis_is_not_offered_after_it() {
    let mut app = demo();
    app.data = Some("/nowhere/data".into());
    send(&mut app, Message::AnalyseAgain);
    app.entry = "~/.cache/uv".into();
    send(&mut app, Message::AddEntry);
    let finished = analysis::Event::Finished(Arc::new(report(true)));
    let number = app.number;
    send(&mut app, Message::Analysis(number, finished));
    send(&mut app, Message::ShowCaches);
    assert_eq!(view(&app).protected_caches().0, 1);
}

/// A click leaves no ring, so the keys belong to the list.
#[test]
fn space_after_a_click_is_not_for_the_button() {
    with_globals(|| {
        let mut app = demo();
        send(&mut app, Message::Show(Stage::LargeFiles));
        let mut window = Simulator::with_size(settings(), app.window, app.view());
        let label = "dès 500\u{a0}Mio";
        window.click(label).unwrap();
        for key in [Named::ArrowDown, Named::Space, Named::Enter] {
            window.tap_key(key);
        }
        let asked = window.into_messages();
        assert_eq!(
            asked
                .filter(|message| matches!(message, Message::Filter(_)))
                .count(),
            1
        );
    });
}

mod by_hand {
    //! What the pointer and the keys do to what waits, over several events.

    use super::super::live::Live;
    use super::*;
    use crate::engine::bin::Caution;
    use iced::mouse::Button;
    use std::time::{Duration, Instant};

    const LONG_AGO: Duration = Duration::from_secs(2);

    /// The middle of the bin in its corner.
    fn bin(live: &Live) -> Point {
        let look = Look::current(live.app.window);
        let corners = Plan::new(screens::page_size(&live.app), &look).corners;
        Point::new(corners.bin.x, corners.bin.y + 85.0 * corners.bin_size)
    }

    /// The centre of the circle.
    fn centre(live: &Live) -> Point {
        let look = Look::current(live.app.window);
        Plan::new(screens::page_size(&live.app), &look).circle
    }

    fn place(live: &Live, path: &str) -> Point {
        let node = node(&live.app, path);
        screens::place_of(&live.app, view(&live.app), node)
    }

    fn waiting(app: &App) -> Vec<String> {
        let items = app.waiting.items().iter();
        items
            .map(|item| item.candidate.path.strip_prefix(HOME).unwrap())
            .map(|path| path.display().to_string().replace('\\', "/"))
            .collect()
    }

    /// A fast mouse moves a thousand times a second, and all of it comes at once after
    /// a moment without an answer. The key behind it was lost.
    #[test]
    fn a_key_behind_thousands_of_moves_is_heard() {
        with_globals(|| {
            let mut live = Live::new(demo());
            let moved = |step: u16| {
                let position = Point::new(f32::from(step % 600), 200.0);
                Event::Mouse(mouse::Event::CursorMoved { position })
            };
            let mut events: Vec<_> = (0..3000).map(moved).collect();
            events.extend(iced_test::simulator::typewrite("l"));
            live.send_all(&events);
            assert_eq!(view(&live.app).stage, Stage::List);
            live.press(Button::Back);
            assert_eq!(view(&live.app).stage, Stage::Circle, "the side buttons too");
        });
    }

    #[test]
    fn a_part_is_carried_to_the_bin_and_nothing_moves() {
        with_globals(|| {
            let mut live = Live::new(demo());
            let games = place(&live, "Jeux");
            live.point_at(games);
            live.press(Button::Left);
            live.point_at(games + iced::Vector::new(5.0, 4.0));
            assert_eq!(live.app.carried, None, "a hand that shakes is a click");
            live.release(Button::Left);
            assert_eq!(chosen_name(view(&live.app)), "Jeux");

            live.drag(games, Point::new(700.0, 400.0));
            let carried = live.app.carried.as_ref().unwrap();
            assert_eq!((carried.name.as_str(), &carried.refusal), ("Jeux", &None));
            live.release(Button::Left);
            assert_eq!(live.app.carried, None);
            assert!(live.app.waiting.items().is_empty(), "away from the bin");

            live.drag(games, bin(&live));
            live.key(Named::Escape, Modifiers::empty());
            assert_eq!(live.app.carried, None);
            live.release(Button::Left);
            assert!(live.app.waiting.items().is_empty(), "Escape takes it back");

            live.drag(games, bin(&live));
            live.release(Button::Left);
            assert_eq!(waiting(&live.app), ["Jeux"]);
            assert_eq!(view(&live.app).folder(), node(&live.app, ""));
            let size = view(&live.app).tree().node(node(&live.app, "Jeux")).size;
            assert_eq!(live.app.waiting.gain, size);

            // A click on the bin shows it, and the cross takes it out.
            live.click(bin(&live));
            assert!(matches!(live.app.side, Side::Waiting(0)));
            live.key(Named::Delete, Modifiers::empty());
            assert!(waiting(&live.app).is_empty());
            assert!(matches!(live.app.side, Side::About));
        });
    }

    #[test]
    fn the_bin_does_not_take_what_stays_nor_the_centre() {
        with_globals(|| {
            let mut live = Live::new(demo());
            let cache = place(&live, ".cache");
            live.drag(cache, bin(&live));
            let carried = live.app.carried.as_ref().unwrap();
            assert!(carried.refusal.is_some());
            live.release(Button::Left);
            assert!(live.app.waiting.items().is_empty());
            let told = live.app.notice.as_ref().unwrap();
            assert_eq!(told.text, t("refusal_base"));

            live.drag(centre(&live), bin(&live));
            assert_eq!(live.app.carried, None);
            live.release(Button::Left);
            let root = view(&live.app).tree().root();
            send(&mut live.app, Message::SetAside(vec![root]));
            assert!(live.app.waiting.items().is_empty());
        });
    }

    #[test]
    fn a_line_is_carried_too_and_takes_the_ticked_ones_along() {
        with_globals(|| {
            let mut app = demo();
            let documents = node(&app, "Documents");
            send(&mut app, Message::Enter(documents));
            send(&mut app, Message::Show(Stage::List));
            let mut live = Live::new(app);
            for path in ["Documents/Photos de famille", "Documents/Factures"] {
                let tick = node(&live.app, path);
                send(&mut live.app, Message::Tick(tick));
            }
            // The three lines of the folder, from the largest.
            let look = Look::current(live.app.window);
            let height = screens::list::line_height(&live.app, &look, Stage::List);
            let first = live.app.window.height;
            let line = |live: &Live, path: &str| {
                let at = place(live, path);
                assert!(at.y < first);
                at
            };
            let top = line(&live, "Documents/Repositories");
            live.drag(top + iced::Vector::new(0.0, height), bin(&live));
            assert_eq!(live.app.carried.as_ref().unwrap().nodes.len(), 2);
            live.release(Button::Left);
            assert_eq!(
                waiting(&live.app),
                ["Documents/Photos de famille", "Documents/Factures"]
            );
            live.drag(top, bin(&live));
            live.release(Button::Left);
            assert_eq!(live.app.waiting.items().len(), 3);
        });
    }

    /// The menu acts on the line it opened on, wherever the pointer went since.
    #[test]
    fn a_menu_keeps_its_item() {
        with_globals(|| {
            let mut live = Live::new(demo());
            let at = place(&live, "Jeux");
            live.point_at(at);
            live.press(Button::Right);
            live.release(Button::Right);
            let menu = live.app.menu.clone().unwrap();
            assert_eq!(menu.node, node(&live.app, "Jeux"));
            assert_eq!(
                chosen_name(view(&live.app)),
                ".cache",
                "nothing else changes"
            );

            // Another part is chosen, by a click that only closes the menu. It is one
            // that the card of the menu does not cover.
            live.point_at(place(&live, ".local"));
            assert_eq!(live.app.menu.as_ref().unwrap().node, menu.node);
            live.press(Button::Left);
            live.release(Button::Left);
            assert_eq!(live.app.menu, None);
            assert_eq!(chosen_name(view(&live.app)), ".cache");

            live.point_at(at);
            live.press(Button::Right);
            // Go in, file manager, to the bin.
            for _ in 0..3 {
                live.key(Named::ArrowDown, Modifiers::empty());
            }
            live.key(Named::Enter, Modifiers::empty());
            assert_eq!(waiting(&live.app), ["Jeux"]);
            assert_eq!(live.app.menu, None);

            // By the keyboard, on the chosen part. It cannot go to the bin.
            live.key(Named::ContextMenu, Modifiers::empty());
            assert_eq!(
                live.app.menu.as_ref().unwrap().node,
                node(&live.app, ".cache")
            );
            let choices = live.app.menu_choices();
            assert!(
                !choices.iter().any(|(_, message)| matches!(
                    message,
                    Message::SetAside(_) | Message::Protect(_)
                ))
            );
            letter(&mut live.app, "b", Code::KeyB);
            assert!(matches!(live.app.side, Side::About), "a letter waits");
            live.key(Named::Escape, Modifiers::empty());
            assert_eq!(live.app.menu, None);
        });
    }

    #[test]
    fn delete_is_for_the_circle_and_only_for_what_was_chosen() {
        with_globals(|| {
            let mut app = demo();
            send(&mut app, Message::Show(Stage::List));
            let games = node(&app, "Jeux");
            send(&mut app, Message::Show(Stage::Circle));
            let mut live = Live::new(app);
            // The analysis chose a part to talk about. Nobody chose it to go.
            live.key(Named::Delete, Modifiers::empty());
            assert!(live.app.waiting.items().is_empty());
            assert_eq!(live.app.notice.as_ref().unwrap().text, t("choose_before"));

            send(&mut live.app, Message::DismissNotice);
            send(&mut live.app, Message::Press(games));
            live.tab(1);
            live.key(Named::Delete, Modifiers::empty());
            assert!(
                live.app.waiting.items().is_empty(),
                "the keyboard is on a button"
            );

            let mut live = Live::new(live.app);
            live.key(Named::Delete, Modifiers::empty());
            assert_eq!(waiting(&live.app), ["Jeux"]);
            assert!(matches!(live.app.side, Side::About), "nothing is asked");
            live.key(Named::Delete, Modifiers::empty());
            assert_eq!(waiting(&live.app), ["Jeux"], "once");
        });
    }

    /// A demo window with the question on screen, and its answers.
    fn asking(answers: Vec<Result<Review, Refusal>>) -> Live {
        let mut app = asked();
        let number = basket(&app).number;
        for (position, answer) in answers.into_iter().enumerate() {
            send(&mut app, Message::Reviewed(number, position, answer));
        }
        // The move that the tests start finds none of these folders.
        app.data = Some("/nowhere/data".into());
        Live::new(app)
    }

    fn make_old(live: &mut Live) {
        let Side::Basket(basket) = &mut live.app.side else {
            panic!("a question is asked");
        };
        basket.asked_at = Instant::now() - LONG_AGO;
        basket.ready_at = Some(Instant::now() - LONG_AGO);
    }

    fn focus(live: &mut Live, control: impl Into<iced::widget::Id>) {
        use iced::advanced::widget::operation::focusable;
        live.operate(Box::new(focusable::focus(control.into())));
    }

    #[test]
    fn the_first_half_second_of_a_question_answers_nothing() {
        with_globals(|| {
            let mut live = asking(vec![accepted(), accepted()]);
            focus(&mut live, CANCEL);
            live.key(Named::Enter, Modifiers::empty());
            assert!(matches!(live.app.side, Side::Basket(_)));
            send(&mut live.app, Message::Move);
            assert_eq!(basket(&live.app).phase, Phase::Ready, "a double click");

            make_old(&mut live);
            live.key(Named::Enter, Modifiers::empty());
            assert!(
                matches!(live.app.side, Side::Waiting(0)),
                "Cancel had the keyboard, and what waited still does"
            );
            assert_eq!(live.app.waiting.items().len(), 2);

            let mut live = asking(vec![accepted(), accepted()]);
            make_old(&mut live);
            send(&mut live.app, Message::Move);
            assert_eq!(basket(&live.app).phase, Phase::Moving);
        });
    }

    /// The checks end while the question is on screen, and what is shared is
    /// counted after them.
    #[test]
    fn cancel_keeps_the_keyboard_while_the_answers_come() {
        with_globals(|| {
            let mut live = Live::new(asked());
            focus(&mut live, CANCEL);
            let number = basket(&live.app).number;
            for message in [
                Message::Reviewed(number, 0, accepted()),
                Message::Reviewed(number, 1, accepted()),
                Message::SharedCounted(number + 1, None),
            ] {
                send(&mut live.app, message);
                live.point_at(Point::new(5.0, 5.0));
            }
            make_old(&mut live);
            live.key(Named::Enter, Modifiers::empty());
            assert!(matches!(live.app.side, Side::Waiting(0)));
        });
    }

    #[test]
    fn the_name_of_a_whole_folder_is_written_before_it_goes() {
        with_globals(|| {
            let careful = Ok(Review {
                cautions: vec![Caution::WholeFolder],
                ..Review::default()
            });
            let mut live = asking(vec![careful, accepted()]);
            make_old(&mut live);
            send(&mut live.app, Message::Move);
            assert_eq!(basket(&live.app).phase, Phase::Ready);

            focus(&mut live, format!("{NAME_FIELD}0"));
            live.typewrite("jeu");
            assert_eq!(
                basket(&live.app).items[0].typed,
                "jeu",
                "the field is there"
            );
            assert!(!basket(&live.app).is_complete());
            live.typewrite("x");
            assert!(basket(&live.app).is_complete());
            // A letter in the field is not a shortcut.
            assert!(matches!(live.app.side, Side::Basket(_)));

            live.key(Named::Enter, Modifiers::empty());
            let Side::Basket(basket) = &live.app.side else {
                panic!("it moves");
            };
            assert_eq!(basket.phase, Phase::Moving);
            assert_eq!(basket.items[0].candidate.agreed, [Caution::WholeFolder]);
            assert_eq!(basket.items[1].candidate.agreed, []);
        });
    }

    /// The button does nothing without the name, so it shows where to write it.
    #[test]
    fn the_button_leads_to_the_name_that_is_missing() {
        with_globals(|| {
            let careful = || {
                Ok(Review {
                    cautions: vec![Caution::WholeFolder],
                    ..Review::default()
                })
            };
            let mut live = asking(vec![careful(), careful()]);
            make_old(&mut live);
            send(&mut live.app, Message::TypeName(0, "jeux".into()));
            let mut window = Simulator::with_size(settings(), live.app.window, live.app.view());
            window.click("Mettre 2 éléments à la corbeille").unwrap();
            let asked: Vec<_> = window.into_messages().collect();
            assert!(matches!(asked[..], [Message::AskForName]), "{asked:?}");
            assert_eq!(basket(&live.app).missing_name(), Some(1));

            send(&mut live.app, Message::TypeName(1, "factures".into()));
            let mut window = Simulator::with_size(settings(), live.app.window, live.app.view());
            window.click("Mettre 2 éléments à la corbeille").unwrap();
            let asked: Vec<_> = window.into_messages().collect();
            assert!(matches!(asked[..], [Message::Move]), "{asked:?}");
        });
    }

    #[test]
    fn an_item_can_be_left_out_of_the_question() {
        with_globals(|| {
            let mut live = asking(vec![Err(Refusal::GitStore), accepted()]);
            send(&mut live.app, Message::LeaveOut(0));
            assert_eq!(basket(&live.app).items.len(), 1);
            assert_eq!(waiting(&live.app), ["Documents/Factures"]);
            send(&mut live.app, Message::LeaveOut(0));
            assert!(matches!(live.app.side, Side::About));
            assert!(waiting(&live.app).is_empty());
        });
    }
}

#[test]
fn protecting_a_part_takes_it_off_the_bin_and_can_be_undone() {
    let mut app = demo();
    let (uv, builds) = (node(&app, ".cache/uv"), node(&app, ".cache/colony-builds"));
    send(&mut app, Message::SetAside(vec![uv, builds]));
    assert_eq!(app.waiting.items().len(), 2);

    send(&mut app, Message::Protect(uv));
    let entry = Path::new("~")
        .join(".cache")
        .join("uv")
        .display()
        .to_string();
    assert_eq!(app.prefs.protected, std::slice::from_ref(&entry));
    assert_eq!(app.waiting.items().len(), 1, "it no longer waits");
    assert!(app.notice.as_ref().unwrap().can_undo);
    let locked = view(&app).locked(uv);
    assert_eq!(
        locked,
        Some(Refusal::Protected(crate::engine::protection::Reason::Own(
            entry
        )))
    );

    let undo = |app: &mut App| {
        press(
            app,
            Key::Character("z".into()),
            Code::KeyW,
            Modifiers::COMMAND,
        );
    };
    undo(&mut app);
    assert!(app.prefs.protected.is_empty());
    assert_eq!(view(&app).locked(uv), None);
    undo(&mut app);
    assert_eq!(app.notice.as_ref().unwrap().text, t("nothing_to_undo"));
}

#[test]
fn what_waits_follows_to_the_next_analysis() {
    let mut app = demo();
    app.data = Some("/nowhere/data".into());
    let nodes = [node(&app, "Jeux"), node(&app, ".cache/uv")];
    send(&mut app, Message::SetAside(nodes.into()));
    send(&mut app, Message::AnalyseAgain);
    send(&mut app, Message::AskToMove);
    assert!(!matches!(app.side, Side::Basket(_)), "not while it reads");

    // Without the games.
    let mut next = report(true);
    let games = next.scan.tree.find(&Path::new(HOME).join("Jeux")).unwrap();
    next.scan.tree.remove(games);
    let finished = analysis::Event::Finished(Arc::new(next));
    let number = app.number;
    send(&mut app, Message::Analysis(number, finished));
    assert_eq!(app.waiting.items().len(), 1);
    assert_eq!(app.waiting.items()[0].node, Some(node(&app, ".cache/uv")));
    assert!(app.notice.is_some(), "it says that one is gone");

    // The choice of another disk: it still waits, with its size.
    let gain = app.waiting.gain;
    send(&mut app, Message::Start);
    send(&mut app, Message::SideLine(0));
    assert_eq!(app.waiting.items()[0].node, None);
    send(&mut app, Message::AskToMove);
    assert_eq!(basket(&app).items.len(), 1);
    assert_eq!(app.waiting.gain, gain);
}

#[test]
#[cfg(unix)] // Elsewhere, the system's bin puts back.
fn a_place_that_is_taken_offers_a_second_name() {
    use crate::engine::bin::PutBackError;
    let mut app = demo();
    let entry = app.bin.items[0].entry.clone();
    let way_back = |app: &App| match screens::bin::way_back(app, &app.bin.items[0]) {
        Some(Message::PutBack(_, naming)) => naming,
        other => panic!("{other:?}"),
    };
    assert_eq!(way_back(&app), Naming::Same);
    let answer = vec![(entry.clone(), Err(PutBackError::PlaceTaken))];
    send(&mut app, Message::WasPutBack(answer));
    assert!(matches!(app.side, Side::Bin(0)), "where the offer is");
    assert!(app.notice.as_ref().unwrap().is_error);
    assert_eq!(way_back(&app), Naming::Second);

    let place = entry.original.with_file_name("target (2)");
    send(&mut app, Message::WasPutBack(vec![(entry, Ok(place))]));
    assert!(app.notice.as_ref().unwrap().text.contains("target (2)"));

    app.bin.items[0].entry.original = PathBuf::new();
    let item = &app.bin.items[0];
    assert!(
        screens::bin::way_back(&app, item).is_none(),
        "nobody knows where"
    );
}

#[test]
fn what_came_back_is_told_and_kept_for_the_next_question() {
    let folder = Folder::new("app-emptied");
    let mut app = demo();
    app.data = Some(folder.0.clone());
    send(&mut app, Message::BinOpened(Ok(desktop::Shown::Files)));
    assert!(app.needs_command, "no program here empties the bin");
    if !contents::SEES_ALL {
        return;
    }
    let number = app.number;
    let over = |announced| emptying::Event::Over {
        announced,
        returned: 28 << 30,
    };
    let old = Message::Emptying(number - 1, over(Some(62 << 30)));
    send(&mut app, old);
    assert!(app.emptying.is_some(), "an answer for another time");
    send(
        &mut app,
        Message::Emptying(number, emptying::Event::Returning(28 << 30)),
    );
    send(&mut app, Message::Emptying(number, over(Some(62 << 30))));
    assert!(app.emptying.is_none());
    assert!(app.notice.as_ref().unwrap().text.contains("28"));

    // Emptied before its size was known: nothing to compare with.
    send(&mut app, Message::BinOpened(Ok(desktop::Shown::Bin)));
    let number = app.number;
    send(&mut app, Message::Emptying(number, over(None)));
    assert!(app.emptying.is_none());

    let returned = Returned {
        announced: 62 << 30,
        returned: 28 << 30,
    };
    let mut later = demo();
    later.data = Some(folder.0.clone());
    later.load_returned();
    let games = node(&later, "Jeux");
    send(&mut later, Message::SetAside(vec![games]));
    send(&mut later, Message::AskToMove);
    assert_eq!(basket(&later).last, Some(returned));
}

/// All the sizes of a full bin come together, on the thread that draws.
#[test]
fn a_bin_with_thousands_of_items_does_not_stop_the_window() {
    const MANY: u64 = 20_000;
    let mut app = demo();
    let model = app.bin.items.remove(0);
    let place = |number: u64| PathBuf::from(format!("/nowhere/bin/files/photo-{number}.jpg"));
    let items = (0..MANY).map(|number| {
        let mut item = model.clone();
        item.entry.trashed = place(number);
        item.entry.size = 0;
        item.measured = false;
        item
    });
    drop(app.read_bin());
    let number = app.number;
    let listed = contents::Event::Listed(items.collect(), None);
    send(&mut app, Message::BinRead(number, listed));
    assert!(app.bin.is_measuring());

    let sizes = (0..MANY).rev().map(|number| (place(number), number));
    let sizes = contents::Event::Measured(sizes.collect());
    let start = std::time::Instant::now();
    send(&mut app, Message::BinRead(number, sizes));
    let taken = start.elapsed();
    assert!(!app.bin.is_measuring());
    assert_eq!(app.bin.size(), MANY * (MANY - 1) / 2);
    // It took 7 seconds in a release build when each size looked for its item.
    assert!(taken.as_secs() < 2, "{taken:?}");
}

/// The count of three items can end after the count of the two that are left.
#[test]
fn a_late_count_of_the_shared_part_is_not_for_this_question() {
    let mut app = asked();
    let number = basket(&app).number;
    for position in 0..2 {
        send(&mut app, Message::Reviewed(number, position, accepted()));
    }
    let count = |app: &App| {
        let sharing = &basket(app).sharing;
        (sharing.number, Arc::clone(&sharing.cancelled))
    };
    let (old, stopped) = count(&app);
    send(&mut app, Message::LeaveOut(0));
    let (new, goes_on) = count(&app);
    assert!(stopped.load(Ordering::Relaxed) && !goes_on.load(Ordering::Relaxed));

    send(&mut app, Message::SharedCounted(new, Some(102_400)));
    send(&mut app, Message::SharedCounted(old, Some(400_000)));
    assert_eq!(basket(&app).shared, basket::Shared::Known(102_400));
    send(&mut app, Message::CloseSide);
    assert!(goes_on.load(Ordering::Relaxed), "nobody waits for it");
}

pub(super) mod for_real {
    //! The whole way, on real folders, with the tasks that the window starts.

    use super::*;
    use crate::engine::scan::tests::write;
    use iced_test::runtime::{Action, task};

    /// Does what `message` asks, and all that follows from it.
    pub fn run(app: &mut App, message: Message) {
        let mut waiting = vec![message];
        while let Some(message) = waiting.pop() {
            if let Some(stream) = task::into_stream(app.update(message)) {
                for action in iced::futures::executor::block_on_stream(stream) {
                    if let Action::Output(message) = action {
                        // In order: a move must not be known before its check.
                        run(app, message);
                    }
                }
            }
        }
    }

    /// The messages that a task gives, without what they ask.
    pub fn outputs(task: Task<Message>) -> Vec<Message> {
        let stream = task::into_stream(task).expect("a task that does something");
        let actions = iced::futures::executor::block_on_stream(stream);
        actions
            .filter_map(|action| match action {
                Action::Output(message) => Some(message),
                _ => None,
            })
            .collect()
    }

    /// How many items of the question may go.
    pub fn accepted(app: &App) -> usize {
        basket(app).accepted().count()
    }

    pub fn real_app(folder: &Folder) -> App {
        let home = folder.0.canonicalize().unwrap().join("home");
        write(&home.join("project/one"), 300_000);
        write(&home.join("project/deep/two"), 200_000);
        write(&home.join("other/three"), 100_000);
        let mut app = App::new(
            Prefs::default(),
            None,
            Some(Places::below(&home)),
            Some(folder.0.join("data")),
        );
        app.now = NOW;
        run(&mut app, Message::Analyse(Request::folder(home)));
        app
    }

    #[test]
    fn an_analysis_then_a_question_on_real_folders() {
        let folder = Folder::new("app-real");
        let mut app = real_app(&folder);
        assert_eq!(chosen_name(view(&app)), "project");
        assert!(folder.0.join("data/history").is_dir());

        let project = view(&app).chosen().unwrap();
        run(&mut app, Message::SetAside(vec![project]));
        run(&mut app, Message::AskToMove);
        assert_eq!(basket(&app).phase, Phase::Ready);
        assert_eq!(basket(&app).accepted().count(), 1);
        assert!(basket(&app).gain >= 500_000);

        // Something changed since: the same question is refused.
        send(&mut app, Message::CloseSide);
        let home = folder.0.canonicalize().unwrap().join("home");
        write(&home.join("project/new"), 10);
        run(&mut app, Message::AskToMove);
        assert_eq!(basket(&app).accepted().count(), 0);
    }

    #[test]
    #[ignore = "puts a folder in the bin of whoever runs it"]
    fn the_real_bin_from_the_window_and_back() {
        let folder = Folder::new("app-real-bin");
        let mut app = real_app(&folder);
        let chosen = view(&app).chosen().unwrap();
        let project = view(&app).tree().path(chosen);
        run(&mut app, Message::SetAside(vec![chosen]));
        run(&mut app, Message::AskToMove);
        // It is right in the home folder.
        run(&mut app, Message::Move);
        assert!(project.exists(), "its name is missing");
        run(&mut app, Message::TypeName(0, "Project".into()));
        let Side::Basket(question) = &mut app.side else {
            panic!("the question is asked");
        };
        question.ready_at = Some(std::time::Instant::now() - basket::DEAF);
        run(&mut app, Message::Move);
        assert_eq!(basket(&app).phase, Phase::Done);
        assert!(!project.exists());
        assert_eq!(app.bin.items.len(), 1);
        assert_eq!(chosen_name(view(&app)), "other");

        if CAN_PUT_BACK {
            run(&mut app, Message::Undo);
            assert!(project.join("deep/two").exists());
            assert!(app.undo.is_empty());
            assert!(app.bin.own().is_empty());
            // It is read again where it came back.
            let node = view(&app).tree().find(&project.join("deep/two"));
            assert!(node.is_some());
        }
    }
}

#[test]
fn the_guard_of_the_tests_protects_the_invented_home() {
    let home = Path::new(HOME);
    assert!(guard().protection.reason(home).is_some());
}
