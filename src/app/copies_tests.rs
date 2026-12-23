//! Files with the same content, from the choice of the folders to the bin.

use super::copies::{Ask, Copies, Page};
use super::demo::{self, GIB, HOME, app_with, guard, with_globals};
use super::live::Live;
use super::tests::for_real::{accepted, real_app, run};
use super::tests::{letter, named, node, send, view};
use super::*;
use crate::engine::copies::search::{Event as Search, Progress as Read, Step as Part};
use crate::engine::copies::share::{Event as Share, Shared, Trouble};
use crate::engine::copies::tests::content;
use crate::preferences::tests::Folder;
use crate::ui::ring;
use iced::Vector;
use iced::keyboard::key::{Code, Named};
use std::fs;

fn ask(app: &mut App, what: Ask) {
    send(app, Message::Copies(what));
}

fn path(path: &str) -> PathBuf {
    Path::new(HOME).join(path)
}

/// The results on screen, on a disk with this format.
pub fn found(format: &str) -> App {
    let mut app = app_with(demo::report_with_copies());
    if let Screen::Ready(explorer) = &mut app.screen {
        explorer.copies = Copies::with(demo::copies(format), explorer.tree());
    }
    ask(&mut app, Ask::Open);
    app
}

/// A point of the window on the line of this group.
pub fn on_the_line_of(app: &App, number: u32) -> Point {
    let look = Look::current(app.window);
    let plan = Plan::new(app.window, &look, true);
    let explorer = view(app);
    let (ties, _) = screens::copies::ties(app, explorer, &explorer.rings().slices);
    let tie = ties.iter().find(|tie| tie.number == number).unwrap();
    let line = ring::across(tie.ends[0], tie.ends[1]);
    let (x, y) = line[line.len() / 2];
    plan.circle + Vector::new(x * plan.unit, y * plan.unit)
}

fn line(app: &App) -> usize {
    match app.side {
        Side::Copies(line) => line,
        _ => panic!("the copies are on screen"),
    }
}

/// The names of the files of the open group, and which one stays.
fn group(app: &App) -> (Vec<PathBuf>, PathBuf) {
    match view(app).copies.page() {
        Page::Group(_, group) => (
            group.twins.iter().map(|twin| twin.path.clone()).collect(),
            group.kept().path.clone(),
        ),
        _ => panic!("a group is open"),
    }
}

fn leaving(app: &App) -> usize {
    view(app).copies.results().unwrap().leaving.len()
}

#[test]
fn the_folders_are_chosen_by_the_user_and_never_a_whole_disk() {
    with_globals(|| {
        let mut app = app_with(demo::report_with_copies());
        letter(&mut app, "d", Code::KeyD);
        let explorer = view(&app);
        assert_eq!(
            explorer.copies.folders,
            Vec::<PathBuf>::new(),
            "nothing is ticked"
        );
        let places = app.places_to_search(explorer);
        let names: Vec<_> = places.iter().map(|place| place.path.clone()).collect();
        assert_eq!(names[0], path("Documents"), "the folders of the user first");
        assert!(!names.contains(&PathBuf::from(HOME)));
        assert_eq!(
            names.iter().filter(|name| **name == path("Vidéos")).count(),
            1
        );
        let own = guard().places.personal;
        let sizes = |is_own: bool| {
            let tree = view(&app).tree();
            let places = places
                .iter()
                .filter(|one| own.contains(&one.path) == is_own);
            places
                .map(|one| tree.node(one.node).size)
                .collect::<Vec<_>>()
        };
        assert!(sizes(true).is_sorted_by(|a, b| a >= b), "largest first");
        assert!(sizes(false).is_sorted_by(|a, b| a >= b));
        // Enter searches, and nothing is chosen.
        named(&mut app, Named::Enter);
        assert!(view(&app).copies.search().is_none());

        // A folder takes in what it holds, and Space takes it out again.
        ask(&mut app, Ask::Folder(path("Documents/Archives")));
        named(&mut app, Named::Home);
        named(&mut app, Named::Space);
        assert_eq!(view(&app).copies.folders, [path("Documents")]);
        ask(&mut app, Ask::Folder(path("Documents/Archives")));
        assert_eq!(view(&app).copies.folders, [path("Documents")]);
        named(&mut app, Named::Space);
        assert!(view(&app).copies.folders.is_empty());

        // The circle leads to the line of a folder, wherever it is.
        let archives = node(&app, "Documents/Archives");
        send(&mut app, Message::Press(archives));
        let places = app.places_to_search(view(&app));
        assert_eq!(places[line(&app)].node, archives);
        // What nobody looks into has no box.
        let cache = node(&app, ".cache/uv");
        send(&mut app, Message::Press(cache));
        assert_eq!(app.places_to_search(view(&app))[line(&app)].node, cache);
        assert_eq!(
            view(&app).closed_to_search(cache),
            Some("copies_place_cache")
        );
        named(&mut app, Named::Space);
        assert!(view(&app).copies.folders.is_empty());

        // The menu offers it for a folder and not for that one.
        let offers = |app: &App, name: &str| {
            let choices = app.choices(view(app), node(app, name), &path(name));
            let mut messages = choices.iter().map(|(_, message)| message);
            messages.any(|message| matches!(message, Message::Copies(Ask::LookIn(_))))
        };
        assert!(offers(&app, "Documents") && !offers(&app, ".cache/uv"));
        ask(&mut app, Ask::LookIn(path("Vidéos")));
        assert_eq!(view(&app).copies.folders, [path("Vidéos")]);
    });
}

#[test]
fn a_disk_as_a_whole_is_not_offered() {
    with_globals(|| {
        let mut app = app_with(demo::report_with_copies());
        // The analysis is the one of a disk.
        app.places = None;
        let mut disks = demo::disks();
        disks[1].root = HOME.into();
        app.disks = Some(disks);
        let places = app.places_to_search(view(&app));
        assert!(places.iter().all(|place| place.path != Path::new(HOME)));
        // One of its folders is.
        app.disks = Some(Vec::new());
        assert_eq!(app.places_to_search(view(&app))[0].path, Path::new(HOME));
    });
}

#[test]
fn the_search_goes_on_behind_another_view_and_says_when_it_is_done() {
    with_globals(|| {
        let mut app = app_with(demo::report_with_copies());
        ask(&mut app, Ask::Open);
        ask(&mut app, Ask::Folder(path("Documents")));
        ask(&mut app, Ask::Search);
        let number = app.number;
        assert!(matches!(view(&app).copies.page(), Page::Searching(_)));
        let progress = Read {
            step: Part::Contents,
            done: 5 * GIB,
            total: 10 * GIB,
        };
        let event = |event| Message::CopiesSearched(number, Some(event));
        send(&mut app, event(Search::Progress(progress)));
        assert!(screens::copies::link_text(view(&app)).contains("55"));
        named(&mut app, Named::Escape);
        assert!(matches!(app.side, Side::About));
        assert!(view(&app).copies.search().is_some());

        send(&mut app, event(Search::Found(demo::copies("btrfs"))));
        let told = app.notice.take().unwrap().text;
        assert!(told.contains('7'), "{told}");
        send(&mut app, Message::CopiesSearched(number, None));
        assert!(app.notice.is_none(), "the end of the thread is no news");
        letter(&mut app, "d", Code::KeyD);
        assert!(matches!(view(&app).copies.page(), Page::Groups(results)
            if results.found.groups.len() == 7 && results.ticked.is_empty()));

        // Another search that gives nothing leaves these.
        ask(&mut app, Ask::ChooseAgain);
        assert!(matches!(view(&app).copies.page(), Page::Folders));
        ask(&mut app, Ask::Search);
        let number = app.number;
        ask(&mut app, Ask::StopSearch);
        send(&mut app, Message::CopiesSearched(number, None));
        assert!(matches!(view(&app).copies.page(), Page::Groups(_)));
        assert!(app.notice.is_some());
    });
}

#[test]
fn one_copy_always_stays() {
    with_globals(|| {
        let mut app = found("btrfs");
        named(&mut app, Named::Enter);
        let (files, kept) = group(&app);
        assert_eq!(files.len(), 3);
        assert_eq!(kept, path("Documents/Photos de famille/mariage.mkv"));
        assert_eq!(leaving(&app), 0, "nothing is ticked");
        for file in &files {
            ask(&mut app, Ask::Tick(file.clone()));
        }
        assert_eq!(leaving(&app), 2, "the kept one has no box");

        // Another one stays: its tick goes, and the first one is free.
        let film = path("Vidéos/mariage.mkv");
        ask(&mut app, Ask::Keep(film.clone()));
        assert_eq!((leaving(&app), group(&app).1), (1, film.clone()));
        ask(&mut app, Ask::Tick(kept.clone()));
        ask(&mut app, Ask::Tick(film.clone()));
        assert_eq!(leaving(&app), 2);
        named(&mut app, Named::Delete);
        let items = app.waiting.items();
        assert_eq!(items.len(), 2);
        for item in items {
            assert_eq!(item.candidate.copy_of.as_ref().unwrap().path, film);
        }

        // The one that stays cannot join them, nor the folder around it.
        for name in ["Vidéos/mariage.mkv", "Vidéos"] {
            let node = node(&app, name);
            send(&mut app, Message::SetAside(vec![node]));
            assert_eq!(app.waiting.items().len(), 2, "{name}");
        }
        // It is about the next analysis too.
        app.rebind_waiting();
        let mut items = app.waiting.items().iter();
        assert!(items.all(|item| item.candidate.copy_of.is_some()));
        send(&mut app, Message::TakeAllOut);
        let node = node(&app, "Vidéos/mariage.mkv");
        send(&mut app, Message::SetAside(vec![node]));
        assert_eq!(app.waiting.items().len(), 1);

        // The other way around: it waits already.
        ask(&mut app, Ask::Open);
        ask(&mut app, Ask::OpenGroup(0));
        ask(&mut app, Ask::Tick(kept));
        ask(&mut app, Ask::SetAside);
        assert_eq!(app.waiting.items().len(), 1);
        assert!(app.notice.is_some(), "it says why");
    });
}

#[test]
fn what_programs_need_cannot_be_ticked() {
    with_globals(|| {
        let mut app = found("ext4");
        let rushes = path("Documents/Repositories/film/rushes.mov");
        ask(&mut app, Ask::OpenGroup(3));
        ask(&mut app, Ask::Keep(path("Vidéos/À trier/rushes.mov")));
        ask(&mut app, Ask::Tick(rushes));
        assert_eq!(leaving(&app), 0);
        ask(&mut app, Ask::SetAside);
        assert!(app.waiting.items().is_empty());
        // This disk cannot share: no box, and no job.
        ask(&mut app, Ask::CloseGroup);
        ask(&mut app, Ask::TickAllGroups);
        ask(&mut app, Ask::TickGroup(0));
        assert!(view(&app).copies.results().unwrap().ticked.is_empty());
        ask(&mut app, Ask::Share);
        assert!(view(&app).copies.results().unwrap().sharing.is_none());
    });
}

#[test]
fn escape_goes_back_one_step_at_a_time() {
    with_globals(|| {
        let mut app = found("btrfs");
        named(&mut app, Named::ArrowDown);
        named(&mut app, Named::Space);
        let ticked = &view(&app).copies.results().unwrap().ticked;
        assert_eq!(ticked.len(), 1);
        named(&mut app, Named::Enter);
        assert!(matches!(view(&app).copies.page(), Page::Group(_, group) if group.number == 1));
        named(&mut app, Named::ArrowDown);
        named(&mut app, Named::Space);
        assert_eq!(leaving(&app), 1);
        named(&mut app, Named::Escape);
        assert!(matches!(view(&app).copies.page(), Page::Groups(_)));
        assert_eq!((line(&app), leaving(&app)), (1, 0));
        named(&mut app, Named::Escape);
        assert!(matches!(app.side, Side::About));
        // What was found is still there.
        letter(&mut app, "d", Code::KeyD);
        assert!(matches!(view(&app).copies.page(), Page::Groups(_)));
    });
}

#[test]
fn a_line_of_the_circle_leads_to_its_group() {
    with_globals(|| {
        let mut live = Live::new(found("btrfs"));
        let at = on_the_line_of(&live.app, 3);
        live.click(at);
        assert_eq!(line(&live.app), 3);
        // The same line again opens it.
        let at = on_the_line_of(&live.app, 3);
        live.click(at);
        assert!(
            matches!(view(&live.app).copies.page(), Page::Group(_, group)
            if group.number == 3)
        );
        // The middle of the centre still goes up.
        named(&mut live.app, Named::Escape);
        let plan = Plan::new(live.app.window, &Look::current(live.app.window), true);
        live.click(plan.circle);
        assert!(matches!(live.app.screen, Screen::Start));

        // A part leads to what it holds.
        let mut app = found("btrfs");
        let music = node(&app, "Musique");
        send(&mut app, Message::Press(music));
        assert_eq!(line(&app), 2, "2019.zip, the next largest");
        send(&mut app, Message::Press(music));
        assert_eq!(view(&app).folder(), music, "the second click goes in");
        // A group that is elsewhere brings the circle back to a folder that has it.
        ask(&mut app, Ask::OpenGroup(1));
        assert_eq!(view(&app).folder(), view(&app).tree().root());
    });
}

#[test]
fn sharing_says_what_came_back_and_what_did_not() {
    with_globals(|| {
        let mut app = found("btrfs");
        ask(&mut app, Ask::TickGroup(0));
        ask(&mut app, Ask::TickGroup(1));
        ask(&mut app, Ask::TickGroup(6));
        assert_eq!(view(&app).copies.results().unwrap().ticked.len(), 2);
        ask(&mut app, Ask::Share);
        let number = app.number;
        ask(&mut app, Ask::Share);
        let results = |app: &App| {
            let results = view(app).copies.results().unwrap();
            (
                results.returned,
                results.ticked.len(),
                results.troubles.len(),
            )
        };
        let files = |app: &App, number: u32| {
            let group = view(app).copies.results().unwrap().group(number).unwrap();
            let twins = group.twins.iter();
            twins.map(|twin| twin.path.clone()).collect::<Vec<_>>()
        };
        let all = files(&app, 0).into_iter().map(|path| (path, 0)).collect();
        let event = |event| Message::CopiesShared(number, Some(event));
        let shared = Shared {
            group: 0,
            troubles: Vec::new(),
            blocks: all,
        };
        send(&mut app, event(Share::Group(shared)));
        let length = view(&app)
            .copies
            .results()
            .unwrap()
            .group(0)
            .unwrap()
            .length;
        assert_eq!(results(&app), (2 * length, 1, 0));

        let two = files(&app, 1);
        let blocks = vec![(two[0].clone(), 0), (two[1].clone(), 1)];
        let refused = Shared {
            group: 1,
            troubles: vec![(two[1].clone(), Trouble::Changed)],
            blocks,
        };
        send(&mut app, event(Share::Group(refused)));
        send(&mut app, Message::CopiesShared(number, None));
        assert_eq!(results(&app), (2 * length, 0, 1));
        assert!(view(&app).copies.results().unwrap().sharing.is_none());
        assert!(app.notice.take().is_some(), "something did not work");
        // Its line is still the first one, and gives nothing more.
        ask(&mut app, Ask::TickGroup(0));
        assert_eq!(results(&app).1, 0);
    });
}

/// The whole way on real files: search, a choice, the question, and a file that changes
/// at the last moment.
#[test]
fn a_real_copy_waits_with_the_file_that_stays() {
    with_globals(|| {
        let folder = Folder::new("app-copies");
        let mut app = real_app(&folder);
        let home = folder.0.canonicalize().unwrap().join("home");
        let film = content(1, 3 << 20);
        for place in ["project/deep/film", "other/film (1)"] {
            fs::write(home.join(place), &film).unwrap();
        }
        run(&mut app, Message::AnalyseAgain);
        run(&mut app, Message::Copies(Ask::Open));
        for place in ["project", "other"] {
            run(&mut app, Message::Copies(Ask::Folder(home.join(place))));
        }
        run(&mut app, Message::Copies(Ask::Search));
        run(&mut app, Message::Copies(Ask::OpenGroup(0)));
        let (files, kept) = group(&app);
        assert_eq!(files.len(), 2);
        let copy = files.iter().find(|file| **file != kept).unwrap().clone();
        run(&mut app, Message::Copies(Ask::Tick(copy.clone())));
        run(&mut app, Message::Copies(Ask::SetAside));
        run(&mut app, Message::AskToMove);
        assert_eq!(accepted(&app), 1);
        send(&mut app, Message::CloseSide);

        // Reading a folder again keeps the results, and what waits is still a copy.
        run(&mut app, Message::ReadAgain(vec![home.join("project")]));
        assert_eq!(view(&app).copies.results().unwrap().found.groups.len(), 1);
        fs::write(&kept, content(2, 5 << 20)).unwrap();
        run(&mut app, Message::AskToMove);
        assert_eq!(accepted(&app), 0, "the other file is not the same any more");
        send(&mut app, Message::CloseSide);

        // A new analysis sees it too: nothing is double any more.
        run(&mut app, Message::AnalyseAgain);
        let results = view(&app).copies.results().unwrap();
        assert!(results.found.groups.is_empty());
        assert_eq!(results.weight, Default::default());
    });
}

/// Of three files, one is written again and one goes. The file that nobody read again
/// since the search stays what the search saw, though the analysis is older.
#[test]
fn a_reading_keeps_only_the_files_that_were_compared() {
    with_globals(|| {
        let folder = Folder::new("app-copies-changed");
        let mut app = real_app(&folder);
        let home = folder.0.canonicalize().unwrap().join("home");
        let film = content(1, 3 << 20);
        let places = ["project/film", "project/deep/film", "other/film"];
        for place in places {
            fs::write(home.join(place), content(3, 3 << 20)).unwrap();
        }
        run(&mut app, Message::AnalyseAgain);
        for place in places {
            fs::write(home.join(place), &film).unwrap();
        }
        run(&mut app, Message::Copies(Ask::Open));
        for place in ["project", "other"] {
            run(&mut app, Message::Copies(Ask::Folder(home.join(place))));
        }
        run(&mut app, Message::Copies(Ask::Search));
        let twins = |app: &App| {
            let groups = &view(app).copies.results().unwrap().found.groups;
            groups.iter().map(|group| group.twins.len()).sum::<usize>()
        };
        assert_eq!(twins(&app), 3);
        // The date alone, as after a save of the same text.
        let file = fs::File::options().write(true).open(home.join(places[1]));
        file.unwrap().set_modified(std::time::UNIX_EPOCH).unwrap();
        run(&mut app, Message::ReadAgain(vec![home.join("project")]));
        assert_eq!(twins(&app), 2);
        fs::remove_file(home.join(places[0])).unwrap();
        run(&mut app, Message::ReadAgain(vec![home.join("project")]));
        assert_eq!(twins(&app), 0);
    });
}

/// 300 copies are one click, and the next group follows.
#[test]
fn the_others_are_ticked_together_and_the_next_group_comes() {
    with_globals(|| {
        let mut app = found("btrfs");
        ask(&mut app, Ask::OpenGroup(0));
        let kept = group(&app).1;
        let files = group(&app).0;
        assert_eq!(files[line(&app)], kept, "Enter changes nothing here");
        named(&mut app, Named::Enter);
        assert_eq!(group(&app).1, kept);

        ask(&mut app, Ask::TickOthers);
        assert_eq!(leaving(&app), 2);
        ask(&mut app, Ask::TickOthers);
        assert_eq!(leaving(&app), 0);
        ask(&mut app, Ask::Tick(files[1].clone()));
        ask(&mut app, Ask::TickOthers);
        assert_eq!(leaving(&app), 2);
        ask(&mut app, Ask::SetAside);
        assert_eq!(app.waiting.items().len(), 2);
        assert!(matches!(view(&app).copies.page(), Page::Group(_, group) if group.number == 1));
        assert_eq!(leaving(&app), 0, "nothing is ticked there");

        // The last one with something to choose leads back to the list. The one after it
        // shares its space already.
        ask(&mut app, Ask::OpenGroup(5));
        ask(&mut app, Ask::TickOthers);
        ask(&mut app, Ask::SetAside);
        assert!(matches!(view(&app).copies.page(), Page::Groups(_)));
        // What waits is not ticked again.
        ask(&mut app, Ask::OpenGroup(0));
        ask(&mut app, Ask::TickOthers);
        assert_eq!(leaving(&app), 0);
    });
}

/// One file for each of `count` names, in four folders.
pub fn one_large_group(count: usize) -> App {
    let sides = ["Documents", "Vidéos", "Musique", "Jeux"];
    let names: Vec<&'static str> = (0..count)
        .map(|index| &*Box::leak(format!("{index}.jpg").into_boxed_str()))
        .collect();
    let of = |side: usize| names.iter().skip(side).step_by(sides.len());
    let items = sides.iter().enumerate().map(|(side, name)| {
        let files: Vec<_> = of(side).map(|name| demo::Item::of(name, 1)).collect();
        demo::Item::with(name, files.len() as u64, files)
    });
    let mut report = demo::report(false);
    report.scan.tree = demo::tree_of(HOME.as_ref(), &items.collect::<Vec<_>>());
    report.caches.clear();
    let mut found = demo::copies("btrfs");
    let mut group = found.groups.remove(0);
    let model = group.twins[0].clone();
    let twins = names.iter().enumerate().map(|(index, name)| {
        let mut twin = model.clone();
        twin.path = path(sides[index % sides.len()]).join(name);
        (twin.blocks, twin.seal) = (index, GIB / 10);
        twin
    });
    group = crate::engine::copies::Group::new(0, group.length, twins.collect());
    found.groups = vec![group];
    let mut app = app_with(report);
    if let Screen::Ready(explorer) = &mut app.screen {
        explorer.copies = Copies::with(found, explorer.tree());
    }
    ask(&mut app, Ask::Open);
    ask(&mut app, Ask::OpenGroup(0));
    app
}

#[test]
fn a_large_group_draws_one_line_for_two_parts() {
    with_globals(|| {
        let lines = |app: &App| {
            let explorer = view(app);
            let (ties, _) = screens::copies::ties(app, explorer, &explorer.rings().slices);
            ties.len()
        };
        let app = one_large_group(4);
        assert_eq!(lines(&app), 3);
        let app = one_large_group(300);
        assert!((4..=40).contains(&lines(&app)), "{}", lines(&app));
        let mut live = Live::new(one_large_group(5000));
        live.draw();
        let start = std::time::Instant::now();
        (0..3).for_each(|_| live.draw());
        let took = start.elapsed() / 3;
        println!("a frame with 5000 files in a group: {took:?}");
        assert!(took < Duration::from_millis(300), "{took:?}");
        let start = std::time::Instant::now();
        ask(&mut live.app, Ask::TickOthers);
        ask(&mut live.app, Ask::SetAside);
        let took = start.elapsed();
        assert_eq!(live.app.waiting.items().len(), 4999);
        println!("4999 copies set aside: {took:?}");
        assert!(took < Duration::from_secs(4), "{took:?}");
    });
}

/// Two films are 25 GiB to read before the first one moves.
#[test]
fn the_window_says_how_far_the_comparison_is() {
    with_globals(|| {
        let mut app = found("btrfs");
        ask(&mut app, Ask::OpenGroup(0));
        let length = view(&app).copies.results().unwrap().found.groups[0].length;
        ask(&mut app, Ask::TickOthers);
        ask(&mut app, Ask::SetAside);
        drop(app.ask_to_move());
        let Side::Basket(basket) = &mut app.side else {
            panic!("the question is asked");
        };
        for position in 0..2 {
            basket.reviewed(position, Ok(Default::default()));
        }
        let number = basket.number;
        assert_eq!(basket.compared, None);
        basket.send();
        assert_eq!(basket.compared, Some((0, 4 * length)));
        send(&mut app, Message::Compared(number, length, 4 * length));
        // An answer for a question that was closed.
        send(&mut app, Message::Compared(number + 1, 0, 1));
        assert!(matches!(&app.side, Side::Basket(basket)
            if basket.compared == Some((length, 4 * length))));
    });
}

/// Thousands of groups: the window waits for none of this.
#[test]
fn a_large_result_does_not_stop_the_window() {
    with_globals(|| {
        let mut items = Vec::new();
        for side in ["a", "b"] {
            let names = (0..20_000).map(|index| {
                let name: &'static str = Box::leak(format!("{index}.jpg").into_boxed_str());
                demo::Item::of(name, 1)
            });
            items.push(demo::Item::with(side, 2000, names.collect()));
        }
        let mut report = demo::report(false);
        report.scan.tree = demo::tree_of(HOME.as_ref(), &items);
        let mut found = demo::copies("btrfs");
        let model = found.groups.remove(1);
        found.groups = (0..20_000)
            .map(|index| {
                let mut group = model.clone();
                group.number = index;
                for (twin, side) in group.twins.iter_mut().zip(["a", "b"]) {
                    twin.path = path(side).join(format!("{index}.jpg"));
                    twin.seal = GIB / 10;
                }
                group
            })
            .collect();
        report.caches.clear();
        let mut app = app_with(report);
        let start = std::time::Instant::now();
        if let Screen::Ready(explorer) = &mut app.screen {
            explorer.copies = Copies::with(found, explorer.tree());
        }
        ask(&mut app, Ask::Open);
        ask(&mut app, Ask::TickAllGroups);
        ask(&mut app, Ask::OpenGroup(19_999));
        ask(&mut app, Ask::CloseGroup);
        assert_eq!(line(&app), 19_999);
        let part = node(&app, "a/7.jpg");
        if let Screen::Ready(explorer) = &mut app.screen {
            explorer.remove(part);
        }
        assert_eq!(view(&app).copies.results().unwrap().ticked.len(), 19_999);
        let took = start.elapsed();
        assert!(took < Duration::from_secs(6), "{took:?}");
        // One frame, and one with the thousands of files as folders to choose from.
        for ask_for in [Ask::BackToResults, Ask::ChooseAgain] {
            ask(&mut app, ask_for);
            let mut live = Live::new(app);
            let start = std::time::Instant::now();
            live.draw();
            let took = start.elapsed();
            println!("a frame: {took:?}");
            assert!(took < Duration::from_millis(500), "{took:?}");
            app = live.app;
        }
    });
}
