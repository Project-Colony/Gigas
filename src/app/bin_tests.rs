//! What went to the bin, or left it, in the circle and in the numbers next to it.

use super::demo::{self, NOW, app_with, with_globals};
use super::tests::for_real::{real_app, run};
use super::tests::{demo as home, node, press, send, view};
use super::*;
use crate::engine::bin::{Binned, Refusal};
use crate::engine::history::{Author, Change, Missing};
use crate::engine::scan::tests::write;
use crate::preferences::tests::Folder;
use iced::keyboard::Modifiers;
use iced::keyboard::key::{Code, Key, Named};
use std::fs;

fn total(app: &App) -> u64 {
    let tree = view(app).tree();
    tree.node(tree.root()).size
}

/// Folders analysed while a build is in the bin of their home folder.
fn with_a_full_bin(folder: &Folder) -> (App, Entry) {
    let home = folder.0.canonicalize().unwrap().join("home");
    let bin = home.join(".local/share/Trash");
    write(&bin.join("files/target/lib"), 400_000);
    write(&bin.join("info/target.trashinfo"), 60);
    let app = real_app(folder);
    let mut entry = demo::entries().remove(0);
    entry.original = home.join("project/target");
    entry.trashed = bin.join("files/target");
    (app, entry)
}

#[test]
fn what_comes_back_is_counted_once() {
    with_globals(|| {
        let folder = Folder::new("bin-back");
        let (mut app, entry) = with_a_full_bin(&folder);
        let before = total(&app);
        fs::rename(&entry.trashed, &entry.original).unwrap();
        let place = entry.original.clone();
        run(
            &mut app,
            Message::WasPutBack(vec![(entry.clone(), Ok(place))]),
        );
        let tree = view(&app).tree();
        assert!(tree.find(&entry.original).is_some());
        assert_eq!(tree.find(&entry.trashed), None, "it is not in both");
        // The folders themselves can take more or less.
        assert!(total(&app).abs_diff(before) < 100_000);
    });
}

#[test]
fn an_emptied_bin_leaves_the_circle() {
    if !contents::SEES_ALL {
        return;
    }
    with_globals(|| {
        let folder = Folder::new("bin-emptied");
        let (mut app, entry) = with_a_full_bin(&folder);
        app.bin.items = vec![Binned {
            entry: entry.clone(),
            measured: true,
            by_gigas: true,
        }];
        let before = total(&app);
        send(&mut app, Message::BinOpened(Ok(desktop::Shown::Bin)));
        let number = app.number;
        // Seen for the first time while the file manager still works at it.
        fs::remove_file(
            entry
                .trashed
                .parent()
                .unwrap()
                .with_file_name("info/target.trashinfo"),
        )
        .unwrap();
        let returning = emptying::Event::Returning(1);
        run(&mut app, Message::Emptying(number, returning));
        assert!(view(&app).tree().find(&entry.trashed).is_some());
        fs::remove_dir_all(&entry.trashed).unwrap();
        let over = emptying::Event::Over {
            announced: None,
            returned: 400_000,
        };
        run(&mut app, Message::Emptying(number, over));
        assert_eq!(view(&app).tree().find(&entry.trashed), None);
        assert!(before - total(&app) >= 400_000);
    });
}

#[test]
fn what_moved_is_in_the_bin_until_it_is_emptied() {
    with_globals(|| {
        let folder = Folder::new("bin-moved");
        let mut app = real_app(&folder);
        let home = folder.0.canonicalize().unwrap().join("home");
        fs::create_dir_all(home.join(".local/share/Trash/files")).unwrap();
        run(&mut app, Message::AnalyseAgain);
        let before = total(&app);
        let deep = view(&app).tree().find(&home.join("project/deep")).unwrap();
        run(&mut app, Message::SetAside(vec![deep]));
        run(&mut app, Message::AskToMove);
        let Side::Basket(basket) = &mut app.side else {
            panic!("the question is asked");
        };
        let number = basket.number;
        assert_eq!(basket.send().len(), 1);
        let mut entry = demo::entries().remove(0);
        entry.original = home.join("project/deep");
        entry.trashed = home.join(".local/share/Trash/files/deep");
        fs::rename(&entry.original, &entry.trashed).unwrap();
        run(&mut app, Message::Moved(number, 0, Ok(entry.clone())));
        assert!(app.again.is_none(), "the answer is on screen");
        run(&mut app, Message::CloseSide);
        let tree = view(&app).tree();
        assert_eq!(tree.find(&entry.original), None);
        assert!(tree.find(&entry.trashed).is_some());
        assert!(total(&app).abs_diff(before) < 100_000);
    });
}

#[test]
fn the_curve_ends_at_the_size_on_screen() {
    let mut app = home();
    let (cache, build) = (node(&app, ".cache"), node(&app, ".cache/colony-builds"));
    let Screen::Ready(explorer) = &mut app.screen else {
        panic!("an analysis is on screen");
    };
    explorer.choose(Some(cache));
    let points = explorer.about().unwrap().points.clone();
    explorer.remove(build);
    let after = explorer.about().unwrap().points.clone();
    assert_eq!(points.len(), after.len());
    let size = explorer.tree().node(cache).size;
    assert_eq!(after.last().unwrap().size, size);
    assert!(size < points.last().unwrap().size);
}

#[test]
fn a_day_has_one_point_which_is_its_last() {
    let mut report = demo::report_after(&[(12, 100), (5, 110)]);
    let root = report.request.root.clone();
    for hours in [1, 2] {
        let (date, missing) = (NOW + hours * 3600, Missing::default());
        let history = &mut report.history;
        history.record(&report.scan.tree, date, Author::Window, missing);
    }
    let last = report.history.columns().len() - 1;
    assert!(report.history.points(&root).len() > 3);
    let explorer = demo::explorer(report);
    let points = &explorer.about().unwrap().points;
    let columns: Vec<_> = points.iter().map(|point| point.column).collect();
    assert_eq!(columns, [0, 1, last]);
}

/// 40 GiB of a build were thrown away and wait in the bin.
#[test]
fn the_bin_has_its_own_words_and_is_never_orange() {
    with_globals(|| {
        let mut app = app_with(demo::report_after_cleaning());
        let trash = node(&app, ".local/share/Trash");
        for path in [".local", ".local/share", ".local/share/Trash/files/target"] {
            assert!(!view(&app).has_grown(node(&app, path)), "{path}");
        }
        assert_eq!(view(&app).name_of(trash), t("bin"));
        let local = node(&app, ".local");
        send(&mut app, Message::GoTo(local));
        let about = view(&app).about().unwrap();
        assert_eq!(about.change, Some(Change::Same));
        assert_eq!(about.thrown_away, view(&app).tree().node(trash).size);
        let mut window = iced_test::simulator::Simulator::with_size(
            iced::Settings {
                fonts: colony_ui::fonts::BYTES
                    .into_iter()
                    .map(Into::into)
                    .collect(),
                default_font: colony_ui::ui_font(),
                ..iced::Settings::default()
            },
            app.window,
            app.view(),
        );
        let size = wording::size(about.thrown_away);
        window
            .click(&*t_with("holds_the_bin", &[("size", &size)]))
            .unwrap();
        let asked: Vec<_> = window.into_messages().collect();
        assert!(matches!(asked[..], [Message::ShowContents]));
        assert!(matches!(
            view(&app).locked(trash),
            Some(Refusal::Protected(_))
        ));
    });
}

#[test]
fn space_leaves_what_waits_already() {
    with_globals(|| {
        let mut app = home();
        let uv = node(&app, ".cache/uv");
        send(&mut app, Message::SetAside(vec![uv]));
        send(&mut app, Message::ShowAllCaches);
        let lines = view(&app).cache_lines().len();
        for _ in 0..lines {
            press(
                &mut app,
                Key::Named(Named::Space),
                Code::Space,
                Modifiers::empty(),
            );
            assert!(!view(&app).ticked().contains(&uv));
            press(
                &mut app,
                Key::Named(Named::ArrowDown),
                Code::ArrowDown,
                Modifiers::empty(),
            );
        }
        assert!(!view(&app).ticked().is_empty(), "the others can be ticked");
    });
}
