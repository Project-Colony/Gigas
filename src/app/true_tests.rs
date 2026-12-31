//! The circle stays true: live, read again, looked at, searched, and gone through.

use super::demo::{self, GIB, HOME, app_with, report, with_globals};
use super::explorer::{CacheLine, Stage, Step};
use super::live::Live;
use super::tests::for_real::{real_app, run};
use super::tests::{chosen_name, demo as home, letter, named, node, press, send, view};
use super::*;
use crate::engine::bin::Refusal;
use crate::engine::scan::ScanError;
use crate::engine::scan::tests::write;
use crate::engine::tree::Kind;
use crate::preferences::tests::Folder;
use iced::keyboard::Key;
use iced::keyboard::Modifiers;
use iced::keyboard::key::{Code, Named};
use std::fs;
use std::time::Instant;

fn reading(before: Option<App>) -> App {
    let mut app = before.unwrap_or_else(demo::app);
    app.data = Some("/nowhere/data".into());
    match app.screen {
        Screen::Ready(_) => send(&mut app, Message::AnalyseAgain),
        _ => send(&mut app, Message::Analyse(Request::folder(HOME))),
    }
    app
}

fn finish(app: &mut App, report: Report) {
    let finished = analysis::Event::Finished(Arc::new(report));
    let number = app.number;
    send(app, Message::Analysis(number, finished));
}

#[test]
fn a_stopped_analysis_can_be_looked_at_and_nothing_goes() {
    with_globals(|| {
        let mut app = reading(None);
        let number = app.number;
        let circle = analysis::Event::Circle(demo::growing(50));
        send(&mut app, Message::Analysis(number, circle));
        assert!(matches!(&app.screen, Screen::Reading(reading) if reading.circle.len() == 4));
        named(&mut app, Named::Escape);
        assert!(
            matches!(&app.screen, Screen::Reading(reading) if reading.cancelled.load(Ordering::Relaxed))
        );
        finish(&mut app, demo::partial_report());
        assert!(view(&app).is_partial());

        let games = node(&app, "Jeux");
        send(&mut app, Message::SetAside(vec![games]));
        assert!(app.waiting.items().is_empty());
        assert_eq!(view(&app).locked(games), Some(Refusal::Partial));
        // Enter goes in all the same.
        send(&mut app, Message::Enter(games));
        assert_eq!(view(&app).folder(), games);
        let choices = app.choices(view(&app), games, Path::new("/x"));
        assert_eq!(choices.len(), 2, "go in, and the file manager");
        // Reading a part of it again would not make it whole.
        send(&mut app, Message::ReadPartAgain);
        assert!(app.again.is_none() && matches!(app.screen, Screen::Reading(_)));
    });
}

#[test]
fn a_stopped_analysis_of_a_known_place_changes_nothing() {
    with_globals(|| {
        let mut app = reading(Some(home()));
        assert!(matches!(&app.screen, Screen::Reading(reading) if reading.is_known()));
        finish(&mut app, demo::partial_report());
        assert!(!view(&app).is_partial(), "the whole one comes back");

        // Nothing was read yet: there is nothing to look at.
        let mut app = reading(None);
        let mut nothing = demo::partial_report();
        nothing.scan.tree = demo::tree_of(HOME.as_ref(), &[]);
        let root = nothing.scan.tree.root();
        assert!(nothing.scan.tree.node(root).size > 0);
        finish(&mut app, nothing);
        assert!(view(&app).is_partial());
        let mut app = reading(None);
        let number = app.number;
        let cancelled = analysis::Event::Failed(ScanError::Cancelled);
        send(&mut app, Message::Analysis(number, cancelled));
        assert!(matches!(app.screen, Screen::Start));
    });
}

#[test]
fn reading_again_keeps_the_view_and_writes_no_history() {
    with_globals(|| {
        let folder = Folder::new("true-again");
        let mut app = real_app(&folder);
        let home = folder.0.canonicalize().unwrap().join("home");
        let find = |app: &App, path: &str| view(app).tree().find(&home.join(path)).unwrap();
        let history = || {
            let files = fs::read_dir(folder.0.join("data/history"))
                .unwrap()
                .flatten();
            let mut all: Vec<_> = files.map(|file| fs::read(file.path()).unwrap()).collect();
            all.sort();
            all
        };
        let written = history();
        write(&home.join("project/deep/third"), 150_000);
        let project = find(&app, "project");
        send(&mut app, Message::Show(Stage::List));
        send(&mut app, Message::Enter(project));
        let deep = find(&app, "project/deep");
        send(&mut app, Message::Press(deep));
        run(&mut app, Message::SetAside(vec![deep]));
        let before = view(&app).tree().node(view(&app).tree().root()).size;

        let mut again = app.act(Message::ReadPartAgain);
        assert!(app.again.is_some());
        assert_eq!(app.read_now(view(&app)).len(), 1);
        drop(std::mem::replace(&mut again, Task::none()));
        run(&mut app, Message::ReadPartAgain);

        assert!(app.again.is_none());
        let explorer = view(&app);
        assert_eq!(explorer.folder(), find(&app, "project"));
        assert_eq!(explorer.chosen(), Some(find(&app, "project/deep")));
        assert_eq!(explorer.stage, Stage::List);
        assert!(explorer.is_picked());
        let tree = explorer.tree();
        assert!(tree.node(tree.root()).size >= before + 150_000);
        assert_eq!(written, history());
        // What waits is what is there now, or the move would refuse it.
        assert_eq!(
            app.waiting.items()[0].node,
            Some(find(&app, "project/deep"))
        );
        run(&mut app, Message::AskToMove);
        assert_eq!(super::tests::for_real::accepted(&app), 1);
    });
}

#[test]
fn a_cancelled_reading_leaves_everything_as_it_was() {
    with_globals(|| {
        let folder = Folder::new("true-cancel");
        let mut app = real_app(&folder);
        let home = folder.0.canonicalize().unwrap().join("home");
        write(&home.join("project/new"), 150_000);
        let task = app.act(Message::ReadPartAgain);
        send(&mut app, Message::StopAgain);
        // The answers of the thread, after it was told to stop.
        for message in super::tests::for_real::outputs(task) {
            send(&mut app, message);
        }
        assert!(app.again.is_none());
        assert_eq!(view(&app).tree().find(&home.join("project/new")), None);
    });
}

#[test]
fn coming_back_to_the_window_tells_what_changed() {
    with_globals(|| {
        let folder = Folder::new("true-look");
        let mut app = real_app(&folder);
        let home = folder.0.canonicalize().unwrap().join("home");
        let find = |app: &App, path: &str| view(app).tree().find(&home.join(path)).unwrap();
        let size = |app: &App| {
            let tree = view(app).tree();
            tree.node(tree.root()).size
        };
        let (other, before) = (find(&app, "other"), size(&app));
        run(&mut app, Message::SetAside(vec![other]));
        run(&mut app, Message::Focused);
        assert!(view(&app).outdated().is_empty());

        let taken = view(&app).tree().node(other).size;
        fs::remove_dir_all(home.join("other")).unwrap();
        write(&home.join("project/deep/new"), 100_000);
        run(&mut app, Message::Focused);
        let explorer = view(&app);
        assert_eq!(explorer.tree().node(other).kind, Kind::Gone);
        assert_eq!(explorer.gone().get(&other), Some(&taken));
        assert_eq!(size(&app), before - taken, "out of the totals");
        assert_eq!(explorer.room_of(other), taken, "and still in its place");
        assert!(
            app.waiting.items().is_empty(),
            "nothing is left to throw away"
        );
        assert_eq!(app.choices(explorer, other, &home.join("other")).len(), 1);
        // Windows does not say in time when a folder changed.
        if cfg!(not(windows)) {
            assert!(explorer.has_changed(find(&app, "project/deep")));
        }
        // Looking again tells the same.
        run(&mut app, Message::Focused);
        assert_eq!(size(&app), before - taken);

        run(&mut app, Message::ReadChangedAgain);
        assert!(view(&app).outdated().is_empty());
        assert_eq!(view(&app).tree().find(&home.join("other")), None);
        run(&mut app, Message::Focused);
        assert!(view(&app).outdated().is_empty(), "everything is true again");
    });
}

/// The answer of a look that began before another tree took its place.
#[test]
fn a_late_look_is_about_nothing() {
    let mut app = home();
    let games = node(&app, "Jeux");
    let news = |app: &mut App, number| {
        let news = News {
            gone: vec![games],
            ..News::default()
        };
        send(app, Message::Looked(number, news));
    };
    app.look_number = 4;
    news(&mut app, 3);
    assert!(view(&app).gone().is_empty());
    news(&mut app, 4);
    assert_eq!(view(&app).gone().len(), 1);

    // One that went to the bin meanwhile was taken out once, and is not again.
    let mut app = home();
    let root = view(&app).tree().root();
    let Screen::Ready(explorer) = &mut app.screen else {
        panic!("an analysis is on screen");
    };
    explorer.remove(games);
    let left = explorer.tree().node(root).size;
    let number = app.look_number;
    news(&mut app, number);
    assert_eq!(view(&app).tree().node(root).size, left);
    assert!(view(&app).gone().is_empty());

    // The folder on screen itself: the one around it is shown.
    let mut app = home();
    let documents = node(&app, "Documents");
    send(&mut app, Message::Enter(documents));
    let gone = News {
        gone: vec![documents, node(&app, "Documents/Repositories")],
        ..News::default()
    };
    let number = app.look_number;
    send(&mut app, Message::Looked(number, gone));
    assert_eq!(view(&app).folder(), view(&app).tree().root());
    assert_eq!(view(&app).chosen(), Some(documents));
    assert_eq!(view(&app).gone().len(), 1, "once for all that it held");
}

#[test]
fn a_name_is_written_in_the_centre_and_enter_goes_from_one_to_the_next() {
    with_globals(|| {
        let mut live = Live::new(home());
        letter(&mut live.app, "/", Code::Slash);
        assert!(live.app.finder.is_some());
        live.operate(Box::new(
            iced::advanced::widget::operation::focusable::focus::<()>(finder::FIELD.into()),
        ));
        live.typewrite("TARGET");
        assert_eq!(live.app.finder.as_ref().unwrap().typed, "TARGET");
        assert_eq!(
            view(&live.app).stage,
            Stage::Circle,
            "no letter is a shortcut"
        );
        run(&mut live.app, Message::TypeToFind("TARGET".into()));
        let found = live.app.finder.as_ref().unwrap().found.as_ref().unwrap();
        assert_eq!(found.nodes.len(), 3);
        assert_eq!(found.size / GIB, 115);
        let explorer = view(&live.app);
        let finder = live.app.finder.as_ref().unwrap();
        assert!(
            finder.is_about(explorer, node(&live.app, ".cache")),
            "it holds them"
        );
        assert!(!finder.is_about(explorer, node(&live.app, "Jeux")));

        live.key(Named::Enter, Modifiers::empty());
        assert_eq!(chosen_name(view(&live.app)), "Gigas-target");
        assert_eq!(
            view(&live.app).folder(),
            node(&live.app, ".cache/colony-builds")
        );
        live.key(Named::Enter, Modifiers::empty());
        assert_eq!(chosen_name(view(&live.app)), "Providence-target");
        send(&mut live.app, Message::FindNext(Step::Previous));
        send(&mut live.app, Message::FindNext(Step::Previous));
        assert_eq!(
            chosen_name(view(&live.app)),
            "Levoire-target",
            "it goes around"
        );

        // The field takes it first.
        live.key(Named::Escape, Modifiers::empty());
        assert!(live.app.finder.is_none());
        assert_eq!(
            chosen_name(view(&live.app)),
            "Levoire-target",
            "where it led"
        );
    });
}

#[test]
fn what_was_found_is_a_list_too() {
    with_globals(|| {
        let mut app = home();
        send(&mut app, Message::Show(Stage::List));
        run(&mut app, Message::OpenFinder);
        run(&mut app, Message::TypeToFind("*.mkv".into()));
        assert_eq!(
            app.listed(view(&app)),
            [node(&app, "Vidéos/vacances 2024.mkv")]
        );
        named(&mut app, Named::ArrowDown);
        assert_eq!(chosen_name(view(&app)), "vacances 2024.mkv");
        named(&mut app, Named::Space);
        assert_eq!(view(&app).ticked().len(), 1);
        send(&mut app, Message::CloseFinder);
        assert_eq!(
            view(&app).folder(),
            node(&app, "Vidéos"),
            "the folder it is in"
        );
        assert_eq!(app.listed(view(&app)), view(&app).lines());

        // An older search does not take the place of the last one.
        run(&mut app, Message::OpenFinder);
        send(&mut app, Message::TypeToFind("a".into()));
        let number = app.number;
        send(&mut app, Message::TypeToFind("ab".into()));
        send(&mut app, Message::Found(number, Found::default()));
        assert_eq!(app.finder.as_ref().unwrap().found, None);
    });
}

#[test]
fn a_part_of_a_build_goes_in_the_place_of_the_whole() {
    use crate::engine::caches::Rule;
    let mut app = app_with(demo::rich_report());
    send(&mut app, Message::ShowAllCaches);
    let target = node(&app, ".cache/colony-builds/Gigas-target");
    let debug = node(&app, ".cache/colony-builds/Gigas-target/debug");
    let incremental = node(&app, ".cache/colony-builds/Gigas-target/debug/incremental");
    let has = |app: &App, line: &CacheLine| view(app).cache_lines().contains(line);
    let part = CacheLine::Part(debug, Rule::CargoProfile);
    assert!(!has(&app, &part), "the whole is offered first");
    // The second line is the largest build folder.
    send(&mut app, Message::SideLine(1));
    named(&mut app, Named::ArrowRight);
    assert!(has(&app, &part));

    send(&mut app, Message::Tick(target));
    assert!(view(&app).is_ticked(incremental), "with the whole");
    send(&mut app, Message::Tick(incremental));
    let ticked: Vec<_> = view(&app).ticked().iter().copied().collect();
    assert_eq!(ticked, [incremental], "the last one says what goes");
    assert_eq!(view(&app).ticked_gain() / (GIB / 10), 130);
    assert_eq!(
        view(&app).candidate(incremental).rule,
        Some(Rule::CargoIncremental)
    );
    // Hidden, they are not ticked any more.
    named(&mut app, Named::ArrowLeft);
    assert!(!has(&app, &part) && view(&app).ticked().is_empty());

    // What another program cleans has a command and no box.
    let lines = view(&app).cache_lines();
    let advice: Vec<_> = lines
        .iter()
        .filter(|line| matches!(line, CacheLine::Advice(_)))
        .collect();
    assert_eq!(advice.len(), 3);
    let uv = node(&app, ".cache/uv");
    let boxed = lines
        .iter()
        .any(|line| matches!(line, CacheLine::Group { nodes, .. } if nodes.contains(&uv)));
    assert!(!boxed);
    let first = lines
        .iter()
        .position(|line| *line == CacheLine::Advice(0))
        .unwrap();
    send(&mut app, Message::SideLine(first));
    named(&mut app, Named::Enter);
    assert!(app.notice.is_some(), "the command is copied");
}

#[test]
fn games_have_their_names_and_saves_are_not_offered() {
    let app = app_with(demo::rich_report());
    let explorer = view(&app);
    let name = |path: &str| explorer.name_of(node(&app, path));
    assert_eq!(name("Jeux/steamapps/shadercache/1091500"), "Cyberpunk 2077");
    assert_eq!(name("Jeux/steamapps/shadercache/999"), "999");
    assert_eq!(name("Jeux/steamapps/compatdata/570"), "Dota 2");
    assert_eq!(name("Jeux/steamapps/common/dota 2 beta"), "Dota 2");
    let prefix = node(&app, "Jeux/steamapps/compatdata/570");
    assert_eq!(explorer.rule_of(prefix), None);
    let path = Path::new(HOME).join("Jeux/steamapps/common/dota 2 beta");
    let game = explorer.tree().find(&path).unwrap();
    let choices = app.choices(explorer, game, &path);
    let removes = |message: &Message| matches!(message, Message::Uninstall(570));
    assert!(choices.iter().any(|(_, message)| removes(message)));
}

/// An invented computer whose home folder is in a disk.
fn on_a_disk() -> App {
    let mut app = home();
    let disk = &mut app.disks.as_mut().unwrap()[0];
    disk.root = Path::new(HOME).parent().unwrap().into();
    app
}

#[test]
fn up_goes_to_the_disk_then_to_the_computer_and_down_again() {
    with_globals(|| {
        let mut app = on_a_disk();
        let games = node(&app, "Jeux");
        send(&mut app, Message::SetAside(vec![games]));
        named(&mut app, Named::Backspace);
        assert!(matches!(app.screen, Screen::Start));
        assert!(app.disk_above().is_some(), "first the disk around it");
        named(&mut app, Named::Backspace);
        assert!(app.disk_above().is_none(), "then every disk");
        assert_eq!(app.waiting.items().len(), 1);
        assert_eq!(app.waiting.items()[0].node, None);

        named(&mut app, Named::Enter);
        assert_eq!(view(&app).folder(), view(&app).tree().root());
        assert_eq!(app.waiting.items()[0].node, Some(games));
        assert!(app.below.is_none());

        // A list that is protected meanwhile is known below too.
        send(&mut app, Message::Up);
        app.entry = "~/Jeux".into();
        send(&mut app, Message::AddEntry);
        send(&mut app, Message::GoDown);
        assert!(view(&app).locked(games).is_some());
        assert!(app.waiting.items().is_empty());

        // The analysis of a whole disk has no disk around it.
        let mut app = home();
        app.disks.as_mut().unwrap()[0].root = HOME.into();
        send(&mut app, Message::Up);
        assert!(matches!(app.screen, Screen::Start) && app.disk_above().is_none());
    });
}

#[test]
fn back_and_forward_go_through_the_views() {
    with_globals(|| {
        let mut app = on_a_disk();
        let alt = |app: &mut App, key| press(app, Key::Named(key), Code::F24, Modifiers::ALT);
        let place = |app: &App| app.view_now().unwrap();
        let start = place(&app);
        for message in [
            Message::Enter(node(&app, "Documents")),
            Message::Show(Stage::List),
            Message::Up,
            Message::Up,
            Message::Up,
        ] {
            send(&mut app, message);
        }
        let last = place(&app);
        assert_eq!(last, views::View::Computer);
        let mut seen = vec![last.clone()];
        for _ in 0..5 {
            alt(&mut app, Named::ArrowLeft);
            seen.push(place(&app));
        }
        assert_eq!(seen[5], start);
        assert!(seen.windows(2).all(|two| two[0] != two[1]));
        alt(&mut app, Named::ArrowLeft);
        assert_eq!(place(&app), start, "nothing before the first one");
        for index in (0..5).rev() {
            send(&mut app, Message::Forward);
            assert_eq!(place(&app), seen[index]);
        }
        // Another way forgets the one that was ahead.
        send(&mut app, Message::Back);
        send(&mut app, Message::GoDown);
        send(&mut app, Message::Forward);
        assert!(matches!(app.screen, Screen::Ready(_)));

        // Choosing a part is not a view.
        let mut app = home();
        named(&mut app, Named::ArrowRight);
        send(&mut app, Message::Back);
        assert_eq!(chosen_name(view(&app)), "Documents");
    });
}

#[test]
fn what_is_too_thin_opens_the_list_on_its_first_line() {
    let mut app = home();
    send(&mut app, Message::ShowSmall);
    let explorer = view(&app);
    assert_eq!(explorer.stage, Stage::List);
    let chosen = explorer.chosen().unwrap();
    let drawn = explorer.rings().slices;
    assert!(!drawn.iter().any(|slice| slice.what == chosen));
    let line = app.chosen_line(explorer).unwrap();
    let before = &explorer.lines()[..line];
    assert!(
        before
            .iter()
            .all(|node| drawn.iter().any(|slice| slice.what == *node))
    );
}

#[test]
fn what_no_file_explains_has_its_part_and_its_reasons() {
    with_globals(|| {
        let mut app = app_with(demo::disk_report(520, false));
        let rings = view(&app).rings();
        let root = view(&app).tree().root();
        assert_eq!(rings.hidden, 520 * GIB - view(&app).tree().node(root).size);
        assert_eq!(rings.total, 520 * GIB);
        let documents = node(&app, "Documents");
        send(&mut app, Message::Enter(documents));
        assert_eq!(view(&app).rings().hidden, 0, "only for the whole disk");
        send(&mut app, Message::ShowRest);
        assert!(matches!(app.side, Side::Rest));
        assert_eq!(view(&app).folder(), root);

        // Compressed files can be more than what the disk uses.
        let app = app_with(demo::disk_report(390, false));
        assert_eq!(view(&app).rings().hidden, 0);
        let app = home();
        assert!(view(&app).rest().is_none());
    });
}

/// A graphics card that works while nobody does anything was the first complaint
/// about two of the other programs.
#[test]
fn nothing_is_drawn_while_nothing_happens() {
    with_globals(|| {
        let with = |mut app: App, messages: Vec<Message>| {
            for message in messages {
                send(&mut app, message);
            }
            app
        };
        let gone = {
            let mut app = home();
            let news = News {
                gone: vec![node(&app, "Jeux")],
                changed: vec![node(&app, "Documents")],
                ..News::default()
            };
            let number = app.look_number;
            send(&mut app, Message::Looked(number, news));
            app
        };
        let screens = [
            ("circle", home()),
            ("start", demo::app()),
            ("list", with(home(), vec![Message::Show(Stage::List)])),
            (
                "large files",
                with(home(), vec![Message::Show(Stage::LargeFiles)]),
            ),
            (
                "caches",
                with(app_with(demo::rich_report()), vec![Message::ShowAllCaches]),
            ),
            (
                "rest",
                with(
                    app_with(demo::disk_report(520, true)),
                    vec![Message::ShowRest],
                ),
            ),
            ("bin", with(home(), vec![Message::ShowBin])),
            ("past", with(home(), vec![Message::TravelTo(2)])),
            (
                "preferences",
                with(home(), vec![Message::TogglePreferences]),
            ),
            ("disk", with(on_a_disk(), vec![Message::Up])),
            ("gone", gone),
            ("copies", super::copies_tests::found("btrfs")),
        ];
        for (name, app) in screens {
            let mut live = Live::new(app);
            let start = Instant::now();
            // The pointer rests on a part, and what moves comes to its end.
            live.point_at(Point::new(430.0, 130.0));
            for moment in 0..40 {
                live.wants_more(start + Duration::from_millis(50 * moment));
            }
            let drawn = (0..10)
                .filter(|moment| {
                    live.wants_more(start + Duration::from_millis(2000 + 500 * moment))
                })
                .count();
            assert_eq!(drawn, 0, "{name}");
        }
        // The light of an analysis does move.
        let mut live = Live::new(reading(None));
        assert!(live.wants_more(Instant::now() + Duration::from_secs(3)));
    });
}

/// Run with `cargo test --release -- --ignored --nocapture ten_thousand`.
#[test]
#[ignore = "measures the time of a frame, which says something in release only"]
fn ten_thousand_folders_are_drawn_in_time() {
    with_globals(|| {
        let names: Vec<&'static str> = (0..10_000)
            .map(|number| &*format!("Dossier {number}").leak())
            .collect();
        let items = names.into_iter().enumerate();
        let items: Vec<_> = items
            .map(|(rank, name)| demo::Item::of(name, 20_000 / (rank as u64 + 1) + 1))
            .collect();
        let mut many = report(false);
        many.scan.tree = demo::tree_of(HOME.as_ref(), &items);
        many.caches.clear();
        for stage in [Stage::Circle, Stage::List] {
            let mut app = app_with(many.clone());
            app.window = Size::new(1920.0, 1080.0);
            send(&mut app, Message::Show(stage));
            let mut live = Live::new(app);
            let mut times: Vec<_> = (0..60)
                .map(|step| {
                    let start = Instant::now();
                    // Another part is under the pointer each time.
                    live.point_at(Point::new(300.0 + 5.0 * step as f32, 400.0));
                    live.draw();
                    start.elapsed()
                })
                .collect();
            times.sort();
            println!(
                "{stage:?}: half under {:?}, all under {:?}",
                times[30], times[59]
            );
            assert!(
                times[30] < Duration::from_millis(16),
                "{stage:?}: {:?}",
                times[30]
            );
        }
    });
}
