//! The days of the past, the comparison, what no longer counts and the daily
//! measure, from the window.

use super::demo::{self, HOME, NOW, app_with, report, with_globals};
use super::live::Live;
use super::tests::for_real::{real_app, run};
use super::tests::{chosen_name, demo, letter, named, node, send, view};
use super::*;
use crate::engine::culprit::Culprit;
use crate::engine::history::{Author, Change, History, Missing, Why};
use crate::engine::schedule::TimerState;
use crate::engine::tree::Kind;
use crate::preferences::tests::Folder;
use crate::ui::chart::HANDLE_ID;
use crate::ui::ring;
use iced::advanced::widget::{Id, Operation, operation::Focusable};
use iced::keyboard::Modifiers;
use iced::keyboard::key::{Code, Named};
use iced::mouse::Button;
use iced::{Rectangle, Vector};
use std::sync::Mutex;

/// Where the chart is in the window.
fn chart(live: &mut Live) -> Rectangle {
    #[derive(Clone, Default)]
    struct Where(Arc<Mutex<Option<Rectangle>>>);
    impl Operation<()> for Where {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
            operate(self);
        }
        fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _: &mut dyn Focusable) {
            if id == Some(&Id::new(HANDLE_ID)) {
                *self.0.lock().unwrap() = Some(bounds);
            }
        }
    }
    let place = Where::default();
    live.operate(Box::new(place.clone()));
    let bounds = *place.0.lock().unwrap();
    bounds.expect("the chart is on screen")
}

fn column(app: &App) -> Option<usize> {
    view(app).travel().map(|travel| travel.column)
}

#[test]
fn the_handle_goes_back_in_time_and_escape_returns() {
    with_globals(|| {
        let mut live = Live::new(demo());
        let bounds = chart(&mut live);
        let at = |part: f32| bounds.position() + Vector::new(bounds.width * part, 20.0);
        let today = view(&live.app).tree().node(node(&live.app, "")).size;

        live.drag(at(0.97), at(0.4));
        let middle = column(&live.app).expect("a day of the past");
        // The hand can leave the chart.
        live.point_at(Point::new(bounds.x - 40.0, 500.0));
        assert_eq!(column(&live.app), Some(0));
        live.release(Button::Left);
        live.point_at(at(0.4));
        assert_eq!(column(&live.app), Some(0), "it was let go");
        assert!(middle > 0);

        let past = view(&live.app).travel().unwrap().past.as_ref().unwrap();
        assert_eq!(past.date, NOW - 75 * 86_400);
        assert_eq!(today - past.size, (187 - 118) * demo::GIB);

        // Nothing can be chosen there, whatever is pressed.
        let chosen = view(&live.app).chosen();
        live.click(Point::new(300.0, 350.0));
        live.key(Named::Delete, Modifiers::empty());
        live.key(Named::Enter, Modifiers::empty());
        letter(&mut live.app, "3", Code::Digit3);
        live.app.menu = None;
        live.press(Button::Right);
        assert_eq!(view(&live.app).chosen(), chosen);
        assert!(live.app.waiting.items().is_empty() && live.app.menu.is_none());
        assert_eq!(column(&live.app), Some(0));

        live.key(Named::Escape, Modifiers::empty());
        assert_eq!(column(&live.app), None);
        // A press on the last day is today.
        live.click(at(0.1));
        assert!(column(&live.app).is_some());
        live.click(at(0.99));
        assert_eq!(column(&live.app), None);
        // The centre goes back too.
        live.click(at(0.1));
        live.click(Point::new(430.0, 290.0));
        assert_eq!(column(&live.app), None);
        assert!(matches!(live.app.screen, Screen::Ready(_)));
    });
}

#[test]
fn the_arrows_move_the_handle_when_they_are_on_it() {
    with_globals(|| {
        let mut live = Live::new(demo());
        chart(&mut live);
        let first = view(&live.app).chosen();
        live.operate(Box::new(
            iced::advanced::widget::operation::focusable::focus(Id::new(HANDLE_ID)),
        ));
        live.key(Named::ArrowLeft, Modifiers::empty());
        assert_eq!(column(&live.app), Some(7));
        live.key(Named::ArrowLeft, Modifiers::empty());
        assert_eq!(column(&live.app), Some(6));
        live.key(Named::Home, Modifiers::empty());
        assert_eq!(column(&live.app), Some(0));
        live.key(Named::ArrowLeft, Modifiers::empty());
        assert_eq!(column(&live.app), Some(0), "nothing before the first");
        live.key(Named::End, Modifiers::empty());
        assert_eq!(column(&live.app), None);
        assert_eq!(view(&live.app).chosen(), first, "the circle did not turn");

        // Away from it, they still move in the past, and in the circle today.
        let mut app = demo();
        send(&mut app, Message::TravelTo(3));
        named(&mut app, Named::ArrowRight);
        assert_eq!(column(&app), Some(4));
        named(&mut app, Named::ArrowLeft);
        assert_eq!(column(&app), Some(3));
        named(&mut app, Named::End);
        named(&mut app, Named::ArrowRight);
        assert_eq!(chosen_name(view(&app)), "Documents");
    });
}

/// The arcs and the grey one are the whole circle, and what is shown adds up.
#[test]
fn the_circle_of_the_past_is_whole() {
    let mut app = demo();
    for column in 0..8 {
        send(&mut app, Message::TravelTo(column));
        let past = view(&app).travel().unwrap().past.as_ref().unwrap();
        let known = view(&app).report().history.size_at(HOME.as_ref(), column);
        assert_eq!(Some(past.size), known);
        let parts = past.parts.iter().map(|part| ring::Part {
            what: (),
            size: part.size,
            inside: Vec::new(),
        });
        let (slices, rest) = ring::lay_out(parts, past.size);
        let drawn: f32 = slices.iter().map(|slice| slice.sweep).sum();
        let grey = rest as f64 / past.size as f64 * std::f64::consts::TAU;
        assert!((f64::from(drawn) + grey - std::f64::consts::TAU).abs() < 1e-4);
        // In the order of today.
        let names: Vec<_> = past.parts.iter().take(4).map(|part| part.name()).collect();
        assert_eq!(names, [".cache", "Documents", ".local", "Jeux"]);
    }
}

#[test]
fn today_can_be_compared_with_another_day() {
    with_globals(|| {
        let mut app = demo();
        let cache = node(&app, ".cache");
        assert_eq!(
            view(&app).change(cache),
            Some(Change::Grown(62 * demo::GIB))
        );
        send(&mut app, Message::TravelTo(0));
        send(&mut app, Message::CompareWith(Some(0)));
        assert_eq!(column(&app), None, "back to today");
        assert_eq!(
            view(&app).change(cache),
            Some(Change::Grown(69 * demo::GIB))
        );

        // The next analysis goes on with that day.
        let mut next = report(true);
        let (tree, date) = (next.scan.tree.clone(), NOW + 3600);
        next.history
            .record(&tree, date, Author::Window, Missing::default());
        let before = std::mem::replace(&mut app.screen, Screen::Start);
        let Screen::Ready(before) = before else {
            panic!("an analysis is on screen");
        };
        app.screen = Screen::Reading(Reading {
            number: 9,
            request: Request::folder(HOME),
            progress: Progress::default(),
            cancelled: Arc::default(),
            before: Some(before),
        });
        let finished = analysis::Event::Finished(Arc::new(next));
        send(&mut app, Message::Analysis(9, finished));
        assert!(view(&app).is_chosen_day());
        assert_eq!(
            view(&app).change(cache),
            Some(Change::Grown(69 * demo::GIB))
        );

        send(&mut app, Message::CompareWith(None));
        assert!(!view(&app).is_chosen_day());
        // The last one of an earlier day, and not the one of an hour ago.
        assert_eq!(
            view(&app).change(cache),
            Some(Change::Grown(62 * demo::GIB))
        );
    });
}

#[test]
fn the_limits_of_the_user_decide_what_is_orange() {
    let mut app = demo();
    let cache = node(&app, ".cache");
    assert!(view(&app).has_grown(cache));
    let growth = Growth {
        minimum: Growth::SIZES[0],
        percent: 50,
    };
    send(&mut app, Message::Growth(growth));
    assert!(!view(&app).has_grown(cache), "62 of 187 GiB is a third");
    let growth = Growth {
        minimum: 100 * demo::GIB,
        percent: 1,
    };
    send(&mut app, Message::Growth(growth));
    assert!(!view(&app).has_grown(cache));
    assert_eq!(app.prefs.growth, growth);
    assert!(
        !view(&app).about().unwrap().grown,
        "the call-out says the same"
    );
}

#[test]
fn the_culprit_is_named_and_a_click_goes_there() {
    let mut app = demo();
    let about = view(&app).about().unwrap();
    // The three builds share the growth: the folder they are in explains it.
    let Some(Culprit::One(first, gain)) = about.culprit else {
        panic!("{:?}", about.culprit);
    };
    assert_eq!(gain, 62 * demo::GIB);
    assert_eq!(view(&app).tree().name(first), "colony-builds");
    send(&mut app, Message::GoTo(first));
    assert_eq!(chosen_name(view(&app)), "colony-builds");
    assert_eq!(view(&app).folder(), node(&app, ".cache"));
    assert!(view(&app).is_picked());

    // One that is deep below opens the folder it is in.
    let deep = node(&app, ".cache/colony-builds/Gigas-target");
    send(&mut app, Message::GoTo(deep));
    assert_eq!(view(&app).folder(), node(&app, ".cache/colony-builds"));
}

#[test]
fn a_folder_left_out_leaves_the_totals_and_keeps_its_place() {
    with_globals(|| {
        let mut app = demo();
        let (root, cache) = (node(&app, ""), node(&app, ".cache"));
        let builds = node(&app, ".cache/colony-builds");
        let size = |app: &App, node| view(app).tree().node(node).size;
        let (whole, taken) = (size(&app, root), size(&app, builds));
        let below = node(&app, ".cache/colony-builds/Gigas-target");
        send(&mut app, Message::SetAside(vec![below]));
        assert_eq!(app.waiting.items().len(), 1);

        send(&mut app, Message::DoNotCount(builds));
        assert_eq!(size(&app, root), whole - taken);
        assert_eq!(view(&app).tree().node(builds).kind, Kind::LeftOut);
        assert_eq!(view(&app).left_out_in(root), 1);
        assert!(app.waiting.items().is_empty(), "it cannot be checked");
        assert_eq!(app.prefs.left_out.len(), 1);
        assert_eq!(app.prefs.left_out[0].size, taken);
        let caches = &view(&app).report().caches;
        assert!(
            caches
                .iter()
                .all(|cache| !cache.path.ends_with("Gigas-target"))
        );

        // Its place in the circle is the one it had.
        let (slices, _) = view(&app).slices();
        let part = |node| slices.iter().find(|slice| slice.what == node).unwrap();
        let sweep = taken as f64 / whole as f64 * std::f64::consts::TAU;
        assert!((f64::from(part(builds).sweep) - sweep).abs() < 1e-3);
        assert_eq!(part(builds).rank, 0);

        // What is around it is not compared, the rest is.
        let change = |node| view(&app).change(node);
        assert_eq!(change(cache), Some(Change::NotCompared));
        assert_eq!(change(root), Some(Change::NotCompared));
        assert_eq!(change(node(&app, "Documents")), Some(Change::Same));
        send(&mut app, Message::Press(cache));
        let about = view(&app).about().unwrap();
        let (path, why) = about.uneven.as_ref().unwrap();
        assert!(path.ends_with("colony-builds") && *why == Why::LeftOut);
        // Nobody knows what would go with it.
        let refusal = view(&app).locked(cache);
        assert!(refusal.is_some());
        assert!(matches!(
            view(&app).locked(builds),
            Some(Refusal::LeftOut(path)) if path.ends_with("colony-builds")
        ));

        // The menu offers the way back, and Ctrl+Z is one too.
        let choices = app.choices(view(&app), builds, &view(&app).tree().path(builds));
        assert!(matches!(choices[0].1, Message::CountAgain(_)));
        send(&mut app, Message::Undo);
        assert!(app.prefs.left_out.is_empty());
    });
}

#[test]
fn a_folder_left_out_is_not_read_until_it_counts_again() {
    let folder = Folder::new("app-left-out");
    let mut app = real_app(&folder);
    let project = view(&app).chosen().unwrap();
    let path = view(&app).tree().path(project);
    let size = view(&app).tree().node(project).size;
    let whole = view(&app).tree().node(view(&app).folder()).size;
    run(&mut app, Message::DoNotCount(project));
    run(&mut app, Message::AnalyseAgain);
    let kind = |app: &App| {
        let tree = view(app).tree();
        tree.node(tree.find(&path).unwrap()).kind
    };
    assert_eq!(kind(&app), Kind::LeftOut);
    assert_eq!(view(&app).left_out_in(view(&app).folder()), 1);
    let known: Vec<_> = view(&app).left_out().values().copied().collect();
    assert_eq!(known, [size]);
    let last = view(&app).report().history.columns().last().unwrap();
    assert_eq!(last.missing.as_ref().unwrap().left_out, [path.as_path()]);

    run(&mut app, Message::CountAgain(path.clone()));
    assert_eq!(kind(&app), Kind::Folder);
    assert_eq!(view(&app).tree().node(view(&app).folder()).size, whole);
    assert!(app.prefs.left_out.is_empty());
}

/// The list has the real paths, and a link does not start like them.
#[test]
#[cfg(unix)]
fn a_folder_left_out_stays_out_behind_a_link() {
    let folder = Folder::new("app-left-out-link");
    let mut app = real_app(&folder);
    let home = view(&app).tree().path(view(&app).folder());
    let deep = home.join("project/deep");
    let node = view(&app).tree().find(&deep).unwrap();
    run(&mut app, Message::DoNotCount(node));

    let link = folder.0.join("link");
    std::os::unix::fs::symlink(home.join("project"), &link).unwrap();
    run(&mut app, Message::FolderPicked(Some(link)));
    let tree = view(&app).tree();
    assert_eq!(tree.path(tree.root()), home.join("project"));
    let node = tree.find(&deep).unwrap();
    assert_eq!(
        (tree.node(node).kind, tree.node(node).size),
        (Kind::LeftOut, 0)
    );
    let last = view(&app).report().history.columns().last().unwrap();
    assert_eq!(last.missing.as_ref().unwrap().left_out, [deep]);
}

#[test]
fn the_daily_measure_is_asked_once_and_off_without_a_yes() {
    with_globals(|| {
        let asked = |timer| {
            let mut app = app_with(report(false));
            app.daily.timer = timer;
            app
        };
        assert!(!asked(None).asks_for_daily(), "nothing is known yet");
        assert!(!asked(Some(TimerState::Unsupported)).asks_for_daily());

        let mut no = asked(Some(TimerState::Missing));
        assert!(no.asks_for_daily());
        assert!(
            no.prefs.daily.places.is_empty(),
            "off as long as nobody says yes"
        );
        send(&mut no, Message::AnswerDaily(false));
        assert!(!no.asks_for_daily() && no.prefs.daily.places.is_empty());
        assert!(no.prefs.daily.asked);

        let mut yes = asked(Some(TimerState::Missing));
        send(&mut yes, Message::AnswerDaily(true));
        assert!(!yes.asks_for_daily());
        assert_eq!(yes.prefs.daily.places.len(), 1);
        assert_eq!(yes.prefs.daily.places[0].root, Path::new(HOME));

        // The switch turns it off, and on again for the place on screen.
        send(&mut yes, Message::SwitchDaily);
        assert!(yes.prefs.daily.places.is_empty() && !yes.asks_for_daily());
        send(&mut yes, Message::SwitchDaily);
        assert_eq!(yes.prefs.daily.places[0].root, Path::new(HOME));
        let place = yes.prefs.daily.places[0].clone();
        send(&mut yes, Message::MeasureToo(place.clone()));
        assert_eq!(yes.prefs.daily.places.len(), 1, "not twice");
        send(&mut yes, Message::MeasureNoMore(place));
        assert!(yes.prefs.daily.places.is_empty());

        let refused = (TimerState::Missing, Some("no bus".to_string()));
        send(&mut yes, Message::TimerRead(refused));
        assert!(yes.notice.unwrap().text.contains("no bus"));
    });
}

#[test]
fn the_question_is_answered_in_the_window() {
    with_globals(|| {
        let mut app = app_with(report(false));
        app.daily.timer = Some(TimerState::Missing);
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
        window.click(t("daily_yes")).unwrap();
        let messages: Vec<_> = window.into_messages().collect();
        assert!(matches!(messages[..], [Message::AnswerDaily(true)]));
    });
}

/// What the notification opens.
#[test]
fn a_folder_of_the_command_line_is_shown_after_the_analysis() {
    let folder = Folder::new("app-opening");
    let mut app = real_app(&folder);
    let root = view(&app).tree().path(view(&app).folder());
    app.opening = Some(root.join("project/deep/gone"));
    run(&mut app, Message::AnalyseAgain);
    assert_eq!(chosen_name(view(&app)), "deep", "the nearest that is there");
    assert_eq!(app.opening, None);
}

/// A year of measures does not slow the window down.
#[test]
fn a_long_past_is_drawn_in_time() {
    with_globals(|| {
        let mut long = report(false);
        let mut history = History::new(&long.request);
        for day in (0..120).rev() {
            let missing = Missing::default();
            history.record(&long.scan.tree, NOW - day * 86_400, Author::Timer, missing);
        }
        long.history = history;
        let mut live = Live::new(app_with(long));
        let start = std::time::Instant::now();
        for column in (0..60).rev() {
            send(&mut live.app, Message::TravelTo(column));
            live.point_at(Point::new(800.0, 300.0));
        }
        let each = start.elapsed() / 60;
        assert!(
            each < Duration::from_millis(150),
            "{each:?} in a debug build"
        );
    });
}
