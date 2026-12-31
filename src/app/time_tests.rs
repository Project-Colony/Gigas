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

/// A control, and its place in the window.
type Stop = (Option<Id>, Rectangle);

/// Everything that Tab stops at.
fn stops(live: &mut Live) -> Vec<Stop> {
    #[derive(Clone, Default)]
    struct Stops(Arc<Mutex<Vec<Stop>>>);
    impl Operation<()> for Stops {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
            operate(self);
        }
        fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _: &mut dyn Focusable) {
            self.0.lock().unwrap().push((id.cloned(), bounds));
        }
    }
    let all = Stops::default();
    live.operate(Box::new(all.clone()));
    let all = all.0.lock().unwrap();
    all.clone()
}

/// Where the chart is in the window.
fn chart_in(live: &mut Live) -> Option<Rectangle> {
    let mut stops = stops(live).into_iter();
    let chart = stops.find(|(id, _)| *id == Some(Id::new(HANDLE_ID)));
    chart.map(|(_, bounds)| bounds)
}

fn chart(live: &mut Live) -> Rectangle {
    chart_in(live).expect("the chart is on screen")
}

/// What a click on these words asks for.
fn messages_of_a_click(app: &App, words: &str) -> Vec<Message> {
    let fonts = colony_ui::fonts::BYTES.into_iter().map(Into::into);
    let mut window = iced_test::simulator::Simulator::with_size(
        iced::Settings {
            fonts: fonts.collect(),
            default_font: colony_ui::ui_font(),
            ..iced::Settings::default()
        },
        app.window,
        app.view(),
    );
    window.click(words).unwrap();
    window.into_messages().collect()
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
        let look = Look::current(live.app.window);
        let plan = Plan::new(live.app.window, &look);
        let on_a_part = Point::new(
            plan.circle.x - 0.5 * plan.radius,
            plan.circle.y + 0.2 * plan.radius,
        );
        live.click(on_a_part);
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
        live.click(plan.circle);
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

/// The past is behind the handle and nowhere else.
#[test]
fn the_handle_is_there_in_every_window() {
    use colony_ui::preferences::Change as Preference;
    use colony_ui::{FontSize, TextSize};
    let sizes = [
        (1160, 560),
        (1160, 520),
        (1160, 500),
        (1160, 480),
        (1160, 340),
        (1160, 320),
        (960, 540),
        (900, 560),
        (760, 1200),
        (640, 1040),
        (640, 700),
        (400, 640),
        (1920, 1080),
        (3440, 1440),
    ];
    let large = vec![
        Preference::FontSize(FontSize::Large),
        Preference::TextSize(TextSize::XLarge),
    ];
    with_globals(|| {
        for changes in [vec![], large, vec![Preference::DyslexiaFont(true)]] {
            crate::preferences::Prefs::default().apply();
            for (width, height) in sizes {
                for travels in [false, true] {
                    let mut app = demo();
                    for change in &changes {
                        send(&mut app, Message::Preference(*change));
                    }
                    app.window = Size::new(width as f32, height as f32);
                    // The notice of a change takes no room, an error does.
                    app.notice = None;
                    if travels {
                        send(&mut app, Message::TravelTo(3));
                    }
                    let explained = crate::screens::has_explanation(&app, view(&app));
                    let name = format!("{width}x{height} {changes:?} past: {travels}");
                    if !explained {
                        // One column, without room for the explanation: a link is there.
                        let look = Look::current(app.window);
                        assert!(Plan::new(app.window, &look).narrow, "{name}");
                        let label = if travels {
                            "compare_with_day"
                        } else {
                            "go_back"
                        };
                        let messages = messages_of_a_click(&app, t(label));
                        assert_eq!(messages.len(), 1, "{name}");
                    }
                    let is_there = chart_in(&mut Live::new(app)).is_some();
                    assert_eq!(is_there, explained, "{name}");
                }
            }
        }
    });
}

#[test]
fn t_leads_to_the_past_from_everywhere() {
    with_globals(|| {
        // Whatever list is in the place of the chart.
        for list in [
            Message::ShowCaches,
            Message::ShowContents,
            Message::ShowNotRead,
        ] {
            let mut app = demo();
            send(&mut app, list);
            letter(&mut app, "t", Code::KeyT);
            assert!(matches!(app.side, Side::About));
            assert_eq!(column(&app), None, "the arrows of the handle do the rest");
            chart(&mut Live::new(app));
        }

        // No chart: the day before, where the arrows and Escape work.
        let mut tiny = demo();
        tiny.window = Size::new(360.0, 320.0);
        let mut two = app_with(demo::report_after(&[(12, 100)]));
        letter(&mut two, "t", Code::KeyT);
        letter(&mut tiny, "t", Code::KeyT);
        assert_eq!((column(&two), column(&tiny)), (Some(0), Some(7)));
        letter(&mut two, "t", Code::KeyT);
        assert_eq!(column(&two), Some(0), "once is enough");
        named(&mut tiny, Named::ArrowLeft);
        assert_eq!(column(&tiny), Some(6));

        // Nothing to go back to: it says why.
        let mut first = app_with(report(false));
        letter(&mut first, "t", Code::KeyT);
        assert!(first.notice.take().unwrap().text.contains(".cache"));
        send(&mut first, Message::Show(Stage::LargeFiles));
        letter(&mut first, "t", Code::KeyT);
        assert_eq!(first.notice.unwrap().text, t("no_past_of_files"));
    });
}

/// What is under the hand does not move away from it.
#[test]
fn the_chart_stays_in_its_place_in_the_past() {
    with_globals(|| {
        let culprit = || app_with(demo::report_with_culprit());
        for (mut app, name) in [
            (demo(), ".cache"),
            (demo(), "Documents"),
            (culprit(), ".cache"),
        ] {
            let chosen = node(&app, name);
            send(&mut app, Message::Press(chosen));
            let mut live = Live::new(app);
            let today = chart(&mut live);
            for column in 0..2 {
                send(&mut live.app, Message::TravelTo(column));
                let then = chart(&mut live);
                let (moved, sized) = (then.position() - today.position(), then.size());
                assert!(moved.x.abs() + moved.y.abs() < 0.01, "{name}: {moved:?}");
                assert_eq!(sized, today.size(), "{name}, {column}");
            }
        }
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
        let (slices, rest) = ring::lay_out(parts, past.size, ring::thinnest(1.0));
        let drawn: f32 = slices.iter().map(|slice| slice.sweep).sum();
        let grey = rest as f64 / past.size as f64 * std::f64::consts::TAU;
        assert!((f64::from(drawn) + grey - std::f64::consts::TAU).abs() < 1e-4);
        // In the order of today.
        let names: Vec<_> = past
            .parts
            .iter()
            .take(4)
            .map(|part| part.path.file_name().unwrap())
            .collect();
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
            circle: Vec::new(),
            cancelled: Arc::default(),
            before: Some(before),
            done: super::again::ToRead::default(),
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

/// Takes back the last thing, which counts once the folder is read.
fn undo_and_read(app: &mut App) {
    let before = app.prefs.left_out.clone();
    send(app, Message::Undo);
    assert!(app.again.is_some());
    assert_eq!(app.prefs.left_out, before);
    let finished = crate::engine::again::Event::Finished(Arc::new(report(true)));
    let number = app.number;
    send(app, Message::Again(number, finished));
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
        let slices = view(&app).rings().slices;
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
        undo_and_read(&mut app);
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

/// The one that holds it takes its place on the list, and Ctrl+Z gives it back.
#[test]
fn a_folder_left_out_with_another_one_in_it_keeps_the_size_of_both() {
    with_globals(|| {
        let mut app = demo();
        let (cache, builds) = (node(&app, ".cache"), node(&app, ".cache/colony-builds"));
        let taken = view(&app).tree().node(cache).size;
        let sweep = |app: &App| {
            let slices = view(app).rings().slices;
            slices
                .iter()
                .find(|slice| slice.what == cache)
                .unwrap()
                .sweep
        };
        let before = sweep(&app);
        send(&mut app, Message::DoNotCount(builds));
        let inner = app.prefs.left_out.clone();
        send(&mut app, Message::DoNotCount(cache));
        assert_eq!(app.prefs.left_out.len(), 1);
        assert_eq!(app.prefs.left_out[0].size, taken);
        assert_eq!(view(&app).left_out()[&cache], taken);
        assert!((sweep(&app) - before).abs() < 1e-4);
        let both = app.prefs.left_out.clone();
        undo_and_read(&mut app);
        assert_ne!(both, inner);
        assert_eq!(app.prefs.left_out, inner);
    });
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

        // The switch turns it off, and on again for the same places.
        let films = Place::of(&Request::folder("/mnt/films"));
        send(&mut yes, Message::MeasureToo(films));
        let places = yes.prefs.daily.places.clone();
        assert_eq!(places.len(), 2);
        send(&mut yes, Message::SwitchDaily);
        assert!(!yes.prefs.daily.is_on() && !yes.asks_for_daily());
        assert!(yes.prefs.daily.measured().is_empty());
        send(&mut yes, Message::SwitchDaily);
        assert!(yes.prefs.daily.is_on());
        assert_eq!(yes.prefs.daily.measured(), places);
        send(&mut yes, Message::MeasureNoMore(places[1].clone()));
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

/// The page mixes the controls of the kit with those of the window.
#[test]
fn tab_stops_once_at_each_control_of_the_page() {
    with_globals(|| {
        for category in 3..=4 {
            let mut app = demo();
            app.window = Size::new(1160.0, 900.0);
            app.daily.timer = Some(TimerState::Active);
            app.prefs.daily.places = vec![Place::of(&Request::folder(HOME))];
            app.prefs.left_out_lost = true;
            send(&mut app, Message::TogglePreferences);
            send(&mut app, Message::Category(category));
            let stops = stops(&mut Live::new(app));
            for (index, (_, place)) in stops.iter().enumerate() {
                let same = |(_, other): &Stop| other.center() == place.center();
                assert!(!stops[..index].iter().any(same), "{category}: {place:?}");
            }
            assert!(stops.len() > 8, "{category}: {}", stops.len());
        }
        let mut app = demo();
        app.prefs.left_out_lost = true;
        send(&mut app, Message::LeftOutIsComplete);
        assert!(!app.prefs.left_out_lost);
    });
}

#[test]
fn the_question_is_answered_in_the_window() {
    with_globals(|| {
        let mut app = app_with(report(false));
        app.daily.timer = Some(TimerState::Missing);
        let messages = messages_of_a_click(&app, t("daily_yes"));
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
