use super::basket::State;
use super::demo::{HOME, NOW, app, app_with, explorer, guard, report, with_globals};
use super::explorer::{CacheLine, Explorer, Stage, Step};
use super::*;
use crate::engine::scan::ScanError;
use crate::engine::tree::{Found, Kind, Tree};
use crate::preferences::tests::Folder;
use colony_ui::FontSize;
use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Location, Modifiers};
use iced::{Point, Settings};
use iced_test::simulator::Simulator;
use std::path::Path;

fn demo() -> App {
    app_with(report(true))
}

fn view(app: &App) -> &Explorer {
    match &app.screen {
        Screen::Ready(explorer) => explorer,
        other => panic!("no analysis on screen: {other:?}"),
    }
}

fn node(app: &App, path: &str) -> NodeId {
    view(app).tree().find(&Path::new(HOME).join(path)).unwrap()
}

fn chosen_name(explorer: &Explorer) -> String {
    let name = explorer.tree().name(explorer.chosen().unwrap());
    name.to_string_lossy().into_owned()
}

/// Does what a message asks, without running the tasks it starts.
fn send(app: &mut App, message: Message) {
    drop(app.update(message));
}

fn press(app: &mut App, key: Key, code: Code, modifiers: Modifiers) {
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

fn named(app: &mut App, key: Named) {
    // The place of a named key is never looked at.
    press(app, Key::Named(key), Code::F24, Modifiers::empty());
}

fn letter(app: &mut App, letter: &str, code: Code) {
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

    let (slices, _) = explorer.slices();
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
                CacheLine::Folder(_) => None,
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

/// A demo window that asks to move two folders.
fn asked() -> App {
    let mut app = demo();
    send(&mut app, Message::Show(Stage::List));
    for path in ["Jeux", "Vidéos"] {
        let tick = node(&app, path);
        send(&mut app, Message::Tick(tick));
    }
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
    send(&mut app, Message::Reviewed(number, 1, Ok(())));
    assert_eq!(basket(&app).phase, Phase::Ready);
    let size = view(&app).tree().node(node(&app, "Vidéos")).size;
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
    send(&mut app, Message::Moved(number, 0, Ok(entry("Vidéos"))));
    assert_eq!(basket(&app).phase, Phase::Done);
    assert!(matches!(basket(&app).items[0].state, State::Refused(_)));
    let explorer = view(&app);
    let after = explorer.tree().node(explorer.folder()).size;
    assert_eq!(before - after, size);
    let gone = Path::new(HOME).join("Vidéos");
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
    assert!(matches!(app.side, Side::About));
    assert!(cancelled.load(Ordering::Relaxed), "the checks stop");
    assert!(view(&app).ticked().is_empty());

    named(&mut app, Named::Delete);
    assert_ne!(basket(&app).number, number);
    send(&mut app, Message::Reviewed(number, 0, Ok(())));
    assert_eq!(basket(&app).waiting(), basket(&app).items.len());
}

#[test]
fn checks_that_die_refuse_what_is_left() {
    let mut app = asked();
    let number = basket(&app).number;
    send(&mut app, Message::Reviewed(number, 0, Ok(())));
    send(&mut app, Message::BasketEnded(number));
    assert_eq!(basket(&app).phase, Phase::Ready);
    assert_eq!(basket(&app).accepted().count(), 1);
}

#[test]
fn without_the_list_of_protected_folders_nothing_moves() {
    let mut app = demo();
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
        let mut app = demo();
        // Documents, in the first ring, then in it.
        let documents = Point::new(441.0, 430.0);
        click(&mut app, documents);
        assert_eq!(chosen_name(view(&app)), "Documents");
        click(&mut app, documents);
        assert_eq!(view(&app).folder(), node(&app, "Documents"));
        click(&mut app, Point::new(430.0, 290.0));
        assert_eq!(view(&app).folder(), view(&app).tree().root());

        // The button of the design, when its folder is chosen.
        click(&mut app, Point::new(549.0, 220.0));
        assert_eq!(chosen_name(view(&app)), ".cache");
        click(&mut app, Point::new(909.0, 380.0));
        assert!(matches!(app.side, Side::Caches(_)));
        send(&mut app, Message::CloseSide);

        click(&mut app, Point::new(1030.0, 480.0));
        assert!(matches!(app.side, Side::Bin(_)));
        send(&mut app, Message::CloseSide);
        click(&mut app, Point::new(60.0, 40.0));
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

mod for_real {
    //! The whole way, on real folders, with the tasks that the window starts.

    use super::*;
    use crate::engine::scan::tests::write;
    use iced_test::runtime::{Action, task};

    /// Does what `message` asks, and all that follows from it.
    fn run(app: &mut App, message: Message) {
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

    fn real_app(folder: &Folder) -> App {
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
        let project = view(&app).tree().path(view(&app).chosen().unwrap());
        run(&mut app, Message::AskToMove);
        run(&mut app, Message::Move);
        assert_eq!(basket(&app).phase, Phase::Done);
        assert!(!project.exists());
        assert_eq!(app.bin.len(), 1);
        assert_eq!(chosen_name(view(&app)), "other");

        if bin::CAN_PUT_BACK {
            let entries = app.bin.clone();
            run(&mut app, Message::PutBack(entries));
            assert!(project.join("deep/two").exists());
            assert!(app.bin.is_empty());
        }
    }
}

#[test]
fn the_guard_of_the_tests_protects_the_invented_home() {
    let home = Path::new(HOME);
    assert!(guard().protection.reason(home).is_some());
}
