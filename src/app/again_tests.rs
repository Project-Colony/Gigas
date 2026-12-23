//! What the window knows after something moved, came back, was unmounted or was read
//! again, on real folders.

use super::basket::DEAF;
use super::demo::{self, HOME, app_with, report, with_globals};
use super::explorer::{CacheLine, Stage, Step};
use super::tests::for_real::{outputs, real_app, run};
use super::tests::{chosen_name, demo as home_app, node, send, view};
use super::*;
use crate::engine::bin::Refusal;
use crate::engine::scan::tests::write;
use crate::engine::tree::Kind;
use crate::preferences::tests::Folder;
use std::fs;
use std::time::Instant;

fn home_of(folder: &Folder) -> PathBuf {
    folder.0.canonicalize().unwrap().join("home")
}

fn has(app: &App, path: &Path) -> bool {
    view(app).tree().find(path).is_some()
}

fn found(app: &App) -> Vec<NodeId> {
    app.listed_matches().unwrap_or_default().to_vec()
}

fn look_for(app: &mut App, name: &str) {
    run(app, Message::Show(Stage::List));
    run(app, Message::OpenFinder);
    run(app, Message::TypeToFind(name.into()));
}

#[test]
#[ignore = "puts a file in the bin of whoever runs it"]
fn what_was_found_and_moved_is_no_longer_found() {
    with_globals(|| {
        let folder = Folder::new("again-find-bin");
        let mut app = real_app(&folder);
        let file = home_of(&folder).join("other/three");
        look_for(&mut app, "three");
        let three = found(&app)[0];
        run(&mut app, Message::Tick(three));
        run(&mut app, Message::SetTickedAside);
        run(&mut app, Message::AskToMove);
        let Side::Basket(question) = &mut app.side else {
            panic!("the question is asked");
        };
        question.ready_at = Some(Instant::now() - DEAF);
        run(&mut app, Message::Move);
        assert!(!file.exists());
        run(&mut app, Message::CloseSide);

        assert_eq!(found(&app), []);
        let finder = app.finder.as_ref().unwrap();
        assert_eq!(finder.found.as_ref().unwrap().size, 0);
        assert_eq!(view(&app).locked(three), Some(Refusal::Missing));
        run(&mut app, Message::SetAside(vec![three]));
        assert!(app.waiting.items().is_empty(), "it cannot go twice");

        if engine_bin::CAN_PUT_BACK {
            run(&mut app, Message::Undo);
            assert!(file.exists() && has(&app, &file));
            assert_eq!(found(&app).len(), 1, "it is found where it came back");
        }
    });
}

#[test]
fn what_leaves_the_tree_leaves_what_was_found() {
    with_globals(|| {
        let folder = Folder::new("again-find");
        let mut app = real_app(&folder);
        let home = home_of(&folder);
        look_for(&mut app, "o");
        let names = |app: &App| -> Vec<_> {
            let tree = view(app).tree();
            let names = found(app).into_iter();
            names
                .map(|node| tree.name(node).display().to_string())
                .collect()
        };
        assert_eq!(names(&app), ["project", "one", "two", "other"]);
        assert_eq!(chosen_name(view(&app)), "project", "the first one");
        assert!(!view(&app).is_picked());

        // Not counted any more: what is in it has no name now.
        let project = view(&app).tree().find(&home.join("project")).unwrap();
        run(&mut app, Message::DoNotCount(project));
        assert_eq!(names(&app), ["other", "project"]);

        fs::remove_dir_all(home.join("other")).unwrap();
        run(&mut app, Message::Focused);
        assert_eq!(names(&app), ["project"]);
    });
}

/// The list and the explanation are about what was found, in the circle too.
#[test]
fn the_first_match_is_chosen_until_the_user_chooses() {
    with_globals(|| {
        let mut app = home_app();
        let documents = node(&app, "Documents");
        send(&mut app, Message::Press(documents));
        send(&mut app, Message::Show(Stage::List));
        run(&mut app, Message::OpenFinder);
        // The part that the user chose has not the name.
        run(&mut app, Message::TypeToFind("target".into()));
        assert_eq!(chosen_name(view(&app)), "Gigas-target");
        send(&mut app, Message::FindNext(Step::Next));
        assert_eq!(chosen_name(view(&app)), "Providence-target");
        // Another letter keeps the one that the user went to.
        run(&mut app, Message::TypeToFind("-target".into()));
        assert_eq!(chosen_name(view(&app)), "Providence-target");
        send(&mut app, Message::FindNext(Step::Next));
        assert_eq!(chosen_name(view(&app)), "Levoire-target");

        // Nothing was chosen: the list goes back to the folder it was on.
        let mut app = home_app();
        send(&mut app, Message::Show(Stage::List));
        run(&mut app, Message::OpenFinder);
        run(&mut app, Message::TypeToFind("target".into()));
        let folder = view(&app).folder();
        send(&mut app, Message::CloseFinder);
        assert_eq!(view(&app).folder(), folder);
        assert!(app.chosen_line(view(&app)).is_some());

        // A small window has the list in the place of the circle.
        let mut app = home_app();
        app.window = Size::new(400.0, 640.0);
        run(&mut app, Message::OpenFinder);
        run(&mut app, Message::TypeToFind("target".into()));
        assert_eq!(chosen_name(view(&app)), "Gigas-target");

        // In the circle, the part that holds the first one.
        let mut app = home_app();
        let documents = node(&app, "Documents");
        send(&mut app, Message::Press(documents));
        send(&mut app, Message::Show(Stage::Circle));
        run(&mut app, Message::OpenFinder);
        run(&mut app, Message::TypeToFind("skyrim".into()));
        assert_eq!(view(&app).chosen(), Some(node(&app, "Jeux/Skyrim")));
        run(&mut app, Message::TypeToFind("steam".into()));
        assert_eq!(view(&app).chosen(), Some(node(&app, ".local/share")));
        assert_eq!(view(&app).folder(), view(&app).tree().root());
    });
}

#[test]
#[cfg(unix)]
fn an_unmounted_disk_is_not_a_disk_that_lost_everything() {
    with_globals(|| {
        let folder = Folder::new("again-unmounted");
        let mut app = real_app(&folder);
        let home = home_of(&folder);
        let away = folder.0.join("away");
        let size = |app: &App| {
            let tree = view(app).tree();
            tree.node(tree.root()).size
        };
        let whole = size(&app);
        let other = view(&app).tree().find(&home.join("other")).unwrap();
        run(&mut app, Message::SetAside(vec![other]));

        fs::rename(&home, &away).unwrap();
        fs::create_dir(&home).unwrap();
        // Forgets the notice of the look, which goes away at once in the tests.
        let looked = app.act(Message::Focused);
        for message in outputs(looked) {
            send(&mut app, message);
        }
        assert!(app.notice.take().is_some(), "it is told");
        assert_eq!(size(&app), whole);
        assert!(view(&app).outdated().is_empty());
        assert_eq!(app.waiting.items().len(), 1);
        run(&mut app, Message::Focused);
        assert!(app.notice.is_none(), "once");

        run(&mut app, Message::ReadPartAgain);
        assert_eq!(
            size(&app),
            whole,
            "nothing takes the place of what is known"
        );
        assert!(app.notice.take().is_some_and(|notice| notice.is_error));
        assert!(app.again.is_none() && view(&app).to_read.is_empty());

        fs::remove_dir(&home).unwrap();
        fs::rename(&away, &home).unwrap();
        run(&mut app, Message::Focused);
        assert!(view(&app).away().is_empty() && view(&app).outdated().is_empty());
        run(&mut app, Message::ReadPartAgain);
        assert_eq!(size(&app), whole);
    });
}

#[test]
fn a_part_that_is_there_again_counts_again() {
    with_globals(|| {
        let folder = Folder::new("again-back");
        let mut app = real_app(&folder);
        let home = home_of(&folder);
        let tree = view(&app).tree();
        let whole = tree.node(tree.root()).size;
        let away = folder.0.join("away");
        fs::rename(home.join("other"), &away).unwrap();
        run(&mut app, Message::Focused);
        assert_eq!(view(&app).gone().len(), 1);

        fs::rename(&away, home.join("other")).unwrap();
        run(&mut app, Message::Focused);
        assert!(view(&app).gone().is_empty());
        assert!(has(&app, &home.join("other/three")));
        let tree = view(&app).tree();
        // A folder that was written in can take another size.
        assert!(tree.node(tree.root()).size.abs_diff(whole) < 10_000);
    });
}

#[test]
fn a_second_reading_does_not_forget_the_first() {
    with_globals(|| {
        let folder = Folder::new("again-two");
        let mut app = real_app(&folder);
        let home = home_of(&folder);
        let new = ["project/new", "other/new"].map(|path| home.join(path));
        for path in &new {
            write(path, 150_000);
        }
        let first = app.act(Message::ReadAgain(vec![home.join("project")]));
        let second = app.act(Message::ReadAgain(vec![home.join("other")]));
        for message in outputs(first).into_iter().chain(outputs(second)) {
            run(&mut app, message);
        }
        assert!(new.iter().all(|path| has(&app, path)));
        assert!(app.again.is_none() && view(&app).to_read.is_empty());

        // The same behind a question, the way up and a folder that is left out.
        let next = ["project/next", "other/next"].map(|path| home.join(path));
        for (index, path) in next.iter().enumerate() {
            write(path, 160_000 + index * 10_000);
        }
        let folders = vec![home.join("project"), home.join("other")];
        drop(app.act(Message::ReadAgain(folders)));
        send(&mut app, Message::Up);
        assert!(matches!(app.screen, Screen::Start) && app.again.is_none());
        send(&mut app, Message::GoDown);
        assert!(app.again.is_some(), "it goes on");
        let project = view(&app).tree().find(&home.join("project")).unwrap();
        run(&mut app, Message::SetAside(vec![project]));
        run(&mut app, Message::AskToMove);
        assert!(app.again.is_none(), "the question is about what is known");
        send(&mut app, Message::CloseSide);
        assert!(app.again.is_some());
        run(&mut app, Message::DoNotCount(project));
        assert!(has(&app, &next[1]) && !has(&app, &next[0]));
        let project = view(&app).tree().find(&home.join("project")).unwrap();
        assert_eq!(view(&app).tree().node(project).kind, Kind::LeftOut);
    });
}

#[test]
fn a_folder_stays_left_out_when_its_reading_is_stopped() {
    with_globals(|| {
        let folder = Folder::new("again-count-stop");
        let mut app = real_app(&folder);
        let home = home_of(&folder);
        let kind = |app: &App, path: &str| {
            let tree = view(app).tree();
            tree.node(tree.find(&home.join(path)).unwrap()).kind
        };
        let find = |app: &App, path: &str| view(app).tree().find(&home.join(path)).unwrap();
        let deep = find(&app, "project/deep");
        run(&mut app, Message::DoNotCount(deep));
        let project = find(&app, "project");
        run(&mut app, Message::DoNotCount(project));
        let left_out = app.prefs.left_out.clone();
        assert_eq!(left_out.len(), 1);

        for way in [Message::CountAgain(home.join("project")), Message::Undo] {
            let task = app.act(way);
            send(&mut app, Message::StopAgain);
            for message in outputs(task) {
                run(&mut app, message);
            }
            assert_eq!(app.prefs.left_out, left_out);
            assert_eq!(kind(&app, "project"), Kind::LeftOut);
        }
        // An analysis of everything has it, and says so.
        let task = app.act(Message::Undo);
        drop(task);
        run(&mut app, Message::AnalyseAgain);
        assert_eq!(kind(&app, "project"), Kind::Folder);
        assert_eq!(kind(&app, "project/deep"), Kind::LeftOut);
        assert_eq!(app.prefs.left_out.len(), 1);
        assert!(app.prefs.left_out[0].path.ends_with("deep"));
        assert!(view(&app).to_read.is_empty());
    });
}

#[test]
fn what_comes_back_during_another_reading_is_read_too() {
    with_globals(|| {
        let folder = Folder::new("again-put-back");
        let mut app = real_app(&folder);
        let home = home_of(&folder);
        write(&home.join("other/back"), 150_000);
        write(&home.join("project/new"), 150_000);
        let mut entry = demo::entries().remove(0);
        entry.original = home.join("other/back");
        drop(app.act(Message::ReadAgain(vec![home.join("project")])));
        let answers = vec![(entry, Ok(home.join("other/back")))];
        run(&mut app, Message::WasPutBack(answers));
        assert!(has(&app, &home.join("other/back")));
        assert!(has(&app, &home.join("project/new")));
    });
}

#[test]
fn ticks_stay_after_a_reading() {
    with_globals(|| {
        let folder = Folder::new("again-ticks");
        let mut app = real_app(&folder);
        let home = home_of(&folder);
        run(&mut app, Message::Show(Stage::List));
        let find = |app: &App, path: &str| view(app).tree().find(&home.join(path)).unwrap();
        let project = find(&app, "project");
        run(&mut app, Message::Enter(project));
        let ticks = ["project/deep", "project/one"].map(|path| find(&app, path));
        run(&mut app, Message::TickAll(ticks.into()));
        fs::remove_file(home.join("project/one")).unwrap();
        write(&home.join("project/another"), 90_000);
        for message in [Message::ReadPartAgain, Message::AnalyseAgain] {
            run(&mut app, message);
            let ticked: Vec<_> = view(&app).ticked().iter().copied().collect();
            assert_eq!(ticked, [find(&app, "project/deep")]);
            let size = view(&app).tree().node(ticked[0]).size;
            assert_eq!(view(&app).ticked_gain(), size);
        }
        // Nobody sends to the bin what is out of sight.
        run(&mut app, Message::Show(Stage::Circle));
        assert!(view(&app).ticked().is_empty());

        // The caches, with a part of a build.
        let mut app = app_with(demo::rich_report());
        send(&mut app, Message::ShowAllCaches);
        let target = node(&app, ".cache/colony-builds/Gigas-target");
        let debug = node(&app, ".cache/colony-builds/Gigas-target/debug");
        send(&mut app, Message::OpenParts(target, true));
        send(&mut app, Message::Tick(debug));
        drop(app.act(Message::ReadPartAgain));
        let number = app.number;
        let finished = crate::engine::again::Event::Finished(Arc::new(demo::rich_report()));
        send(&mut app, Message::Again(number, finished));
        assert!(matches!(app.side, Side::Caches(_)));
        assert!(view(&app).is_ticked(debug));
        let lines = view(&app).cache_lines();
        assert!(
            lines
                .iter()
                .any(|line| matches!(line, CacheLine::Part(one, _) if *one == debug))
        );
    });
}

#[test]
fn the_analysis_of_another_place_stays_at_hand() {
    with_globals(|| {
        for is_stopped in [true, false] {
            let mut app = home_app();
            app.data = Some("/nowhere/data".into());
            let games = node(&app, "Jeux");
            send(&mut app, Message::Enter(games));
            send(&mut app, Message::Analyse(Request::folder("/other")));
            assert!(matches!(&app.screen, Screen::Reading(reading) if reading.other().is_some()));
            let mut other = if is_stopped {
                demo::partial_report()
            } else {
                report(false)
            };
            other.request = Request::folder("/other");
            other.scan.tree = demo::tree_of(Path::new("/other"), &[demo::Item::of("Films", 900)]);
            other.caches.clear();
            let number = app.number;
            let finished = analysis::Event::Finished(Arc::new(other));
            send(&mut app, Message::Analysis(number, finished));
            let place = |app: &App| view(app).tree().path(view(app).folder());
            assert_eq!(place(&app), Path::new("/other"));
            assert_eq!(view(&app).is_partial(), is_stopped);

            let home = Path::new(HOME).join("Jeux");
            send(&mut app, Message::Back);
            assert_eq!(place(&app), home, "in the view that the user left");
            assert!(!view(&app).is_partial());
            send(&mut app, Message::Forward);
            assert_eq!(place(&app), Path::new("/other"));
            // The list of protected folders is for both.
            app.entry = "~/Jeux".into();
            send(&mut app, Message::AddEntry);
            send(&mut app, Message::GoToOther);
            assert_eq!(place(&app), home);
            assert!(view(&app).locked(games).is_some());
            send(&mut app, Message::GoToOther);
            assert_eq!(place(&app), Path::new("/other"));

            // Stopped again, the whole one is not lost for a part of it.
            send(&mut app, Message::Analyse(Request::folder(HOME)));
            assert!(matches!(&app.screen, Screen::Reading(reading) if reading.is_known()));
            let number = app.number;
            let part = analysis::Event::Finished(Arc::new(demo::partial_report()));
            send(&mut app, Message::Analysis(number, part));
            assert_eq!(place(&app), home);
            assert!(!view(&app).is_partial());
            assert_eq!(app.other().unwrap().is_partial(), is_stopped);
        }
    });
}

/// The window waits for it. Run with
/// `cargo test --release -- --ignored --nocapture hundreds_of_parts`.
#[test]
#[ignore = "measures a time that says something in release only"]
fn hundreds_of_parts_that_go_at_once_take_one_pass() {
    use crate::engine::find::{Pattern, search};
    use crate::engine::tree::{Found, Tree};
    with_globals(|| {
        let found = |name: &str, kind, size| {
            let name: &'static str = String::from(name).leak();
            Found {
                name: name.as_ref(),
                kind,
                size,
                modified: 1,
                seal: size,
            }
        };
        let mut tree = Tree::new(HOME.as_ref(), found("", Kind::Folder, 4096));
        let tops: Vec<_> = (0..500)
            .map(|top| {
                let folder = found(&format!("top-{top}"), Kind::Folder, 4096);
                tree.add(tree.root(), folder).unwrap()
            })
            .collect();
        for file in 0..1_000_000_u64 {
            let archive = found("archive.data", Kind::File, 70_000 + file % 100_000);
            tree.add(tops[(file % 500) as usize], archive);
        }
        tree.finish();
        for typed in ["a", "zzz"] {
            let start = Instant::now();
            let pattern = Pattern::new(typed).unwrap();
            let count = search(&tree, &pattern, &false.into()).unwrap().nodes.len();
            println!("{count} found in {:?}", start.elapsed());
        }
        let mut many = report(false);
        many.scan.tree = tree;
        many.caches.clear();
        let mut app = app_with(many);
        let gone = view(&app).lines()[..400].to_vec();
        let number = app.look_number;
        let news = News {
            gone,
            ..News::default()
        };
        let start = Instant::now();
        send(&mut app, Message::Looked(number, news));
        let taken = start.elapsed();
        println!("400 of 500 folders gone in {taken:?}");
        assert_eq!(view(&app).gone().len(), 400);
        assert!(taken < Duration::from_millis(150), "{taken:?}");
    });
}
