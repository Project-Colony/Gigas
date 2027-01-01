//! The frame of the cadran: the bar at the top, the keys, the corners and the choice
//! of what to look at, by keyboard and by pointer.

use super::demo::{self, HOME, app_with, report, with_globals};
use super::live::Live;
use super::tests::{node, send, view};
use super::*;
use crate::ui::crown::{self, GROUPS};
use crate::ui::plan::Keys;
use iced::keyboard::Modifiers;
use iced::keyboard::key::Named;

/// The name of a message, without what it carries.
pub(super) fn name_of(message: &Message) -> String {
    let all = format!("{message:?}");
    all.split(['(', ' ', '{'])
        .next()
        .unwrap_or_default()
        .to_string()
}

/// An analysis with something waiting, a place to go back to, folders that could not
/// be read and another analysis at hand: every corner has something to say.
fn busy(width: f32, height: f32) -> App {
    let mut app = app_with(demo::report_after_cleaning());
    app.window = Size::new(width, height);
    let folder = node(&app, ".local/share/Trash/files");
    send(&mut app, Message::Enter(folder));
    send(&mut app, Message::Up);
    let paru = node(&app, ".cache/paru");
    send(&mut app, Message::SetAside(vec![paru]));
    send(&mut app, Message::CloseSide);
    app.other = Some(Box::new(demo::explorer(demo::partial_report())));
    app
}

/// What Enter does on each control that Tab stops at, in their order, once around. A
/// message that carries a stage keeps it: the three views are told apart.
pub(super) fn what_tab_and_enter_do(app: App) -> Vec<String> {
    let mut live = Live::new(app);
    let mut all = Vec::new();
    for _ in 0..130 {
        live.tab(1);
        let enter = iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key: iced::keyboard::Key::Named(Named::Enter),
            modified_key: iced::keyboard::Key::Named(Named::Enter),
            physical_key: iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::Enter),
            location: iced::keyboard::Location::Standard,
            modifiers: Modifiers::empty(),
            text: None,
            repeat: false,
        });
        let heard = live.heard(enter);
        // Enter also reaches the window when no control takes it.
        let pressed = heard
            .iter()
            .find(|message| !matches!(message, Message::Key(_)));
        all.push(match pressed {
            Some(Message::Show(stage)) => format!("Show({stage:?})"),
            Some(message) => name_of(message),
            None => String::new(),
        });
    }
    all
}

/// Tab reaches every control of the bar, every key, the corners, the disk, the bin and
/// what waits, in the four forms, and Enter presses each of them.
#[test]
fn every_control_of_the_cadran_is_reached_by_tab_and_pressed_by_enter() {
    with_globals(|| {
        for (width, height) in [
            (2540.0, 1400.0),
            (1270.0, 1400.0),
            (1270.0, 700.0),
            (900.0, 700.0),
        ] {
            let app = busy(width, height);
            let plan = Plan::new(app.window, &Look::current(app.window));
            let pressed = what_tab_and_enter_do(app);
            // Once around: the shortest length after which Tab says the same again.
            let period = (1..pressed.len() / 2)
                .find(|length| {
                    (0..pressed.len() - length).all(|i| pressed[i] == pressed[i + length])
                })
                .expect("Tab goes around");
            let round = &pressed[..period];
            let count = |name: &str| round.iter().filter(|seen| *seen == name).count();
            let name = format!("{width}x{height}: {round:?}");
            let mut wanted = vec![
                "Back",
                "Up",
                "FindNext", // the search field
                "AnalyseAgain",
                "Show(List)",
                "Show(LargeFiles)",
                "Copies",
                "ShowAllCaches",
                "Enter", // a crumb, and the foot of the page
            ];
            if plan.circle_fits {
                wanted.push("Show(Circle)");
            }
            if !plan.narrow {
                wanted.extend(["EditPath", "ShowNotRead", "GoToOther"]);
                // The key Ouvrir and the key of the disk.
                assert!(count("ChooseWhere") >= 2, "{name}: ChooseWhere");
                // The bin, and the key of what waits or its button in the foot.
                assert!(count("ShowBin") >= 2, "{name}: ShowBin");
            } else {
                wanted.push("ChooseWhere");
            }
            for message in wanted {
                assert!(count(message) >= 1, "{name}: {message}");
            }
            // The name of the program first, the key Préférences among the keys.
            assert_eq!(round[0], "TogglePreferences", "{name}");
            let preferences = if plan.top.name_size > 0.0 { 2 } else { 1 };
            assert!(count("TogglePreferences") >= preferences, "{name}");
        }
    });
}

/// Where a click lands on the crown: the middle of each key, and close to the joint
/// with the next one, inside the box of both.
#[test]
fn a_tilted_key_never_takes_a_click_meant_for_its_neighbour() {
    with_globals(|| {
        let app = busy(2540.0, 1400.0);
        let plan = Plan::new(app.window, &Look::current(app.window));
        let Keys::Crown {
            inner,
            outer,
            key,
            gap,
            ..
        } = plan.keys
        else {
            panic!("a crown in the window of the design");
        };
        let expected = [
            "AnalyseAgain",
            "ChooseWhere",
            "Show",
            "Show",
            "Show",
            "Copies",
            "ShowAllCaches",
            "TogglePreferences",
        ];
        let half = (8.0 * key + 3.0 * gap) / 2.0;
        let mut top = 270.0 + half;
        let mut index = 0;
        let mut live = Live::new(app);
        for count in GROUPS {
            for _ in 0..count {
                let (a0, a1) = (top - key, top);
                for angle in [(a0 + a1) / 2.0, a0 + 0.9, a1 - 0.9] {
                    let at = crown::polar(plan.circle, (inner + outer) / 2.0, angle);
                    live.point_at(at);
                    let pressed = live.heard(iced::Event::Mouse(mouse::Event::ButtonPressed(
                        mouse::Button::Left,
                    )));
                    assert!(pressed.is_empty(), "nothing before the button goes up");
                    let heard = live.heard(iced::Event::Mouse(mouse::Event::ButtonReleased(
                        mouse::Button::Left,
                    )));
                    let heard: Vec<_> = heard.iter().map(name_of).collect();
                    assert_eq!(heard, vec![expected[index]], "key {index} at {angle}");
                }
                top -= key;
                index += 1;
            }
            top -= gap;
        }
    });
}

/// Ctrl+L writes the path: a folder of the analysis is gone to, a folder that does not
/// exist says so, Escape gives the crumbs back.
#[test]
fn the_path_is_written_and_gone_to() {
    with_globals(|| {
        let mut app = app_with(report(true));
        send(&mut app, Message::EditPath);
        assert_eq!(app.path_typed.as_deref(), Some(HOME));
        let paru = std::path::Path::new(HOME).join(".cache").join("paru");
        send(&mut app, Message::TypePath(paru.display().to_string()));
        send(&mut app, Message::GoToPath);
        assert!(app.path_typed.is_none());
        assert_eq!(view(&app).folder(), node(&app, ".cache/paru"));

        send(&mut app, Message::EditPath);
        send(
            &mut app,
            Message::TypePath("/nowhere/that/is/not/there".to_string()),
        );
        send(&mut app, Message::GoToPath);
        assert!(
            app.notice.as_ref().is_some_and(|notice| notice.is_error),
            "{:?}",
            app.notice
        );
        assert_eq!(
            view(&app).folder(),
            node(&app, ".cache/paru"),
            "it stays where it was"
        );

        send(&mut app, Message::EditPath);
        send(&mut app, Message::EscapeFromField);
        assert!(app.path_typed.is_none());
    });
}

/// The field of the search is always there: writing in it opens the search.
#[test]
fn writing_in_the_search_field_opens_the_search() {
    with_globals(|| {
        let mut app = app_with(report(true));
        assert!(app.finder.is_none());
        send(&mut app, Message::TypeToFind("paru".to_string()));
        assert_eq!(
            app.finder.as_ref().map(|finder| finder.typed.as_str()),
            Some("paru")
        );
        // Before an analysis there is nothing to look in.
        let mut start = demo::app();
        send(&mut start, Message::TypeToFind("paru".to_string()));
        assert!(start.finder.is_none());
    });
}

/// The key Ouvrir and the disk open the same choice; Escape and a choice close it.
#[test]
fn the_choice_of_what_to_look_at_opens_and_closes() {
    with_globals(|| {
        let mut app = app_with(report(true));
        send(&mut app, Message::ChooseWhere(true));
        assert!(app.choosing);
        super::tests::named(&mut app, Named::Escape);
        assert!(!app.choosing);
        // On macOS the dialog of rfd opens as soon as its task is made, and only on the
        // main thread, which a test is not.
        if cfg!(not(target_os = "macos")) {
            send(&mut app, Message::ChooseWhere(true));
            send(&mut app, Message::PickFolder);
            assert!(!app.choosing, "the folder picker takes its place");
        }
    });
}
