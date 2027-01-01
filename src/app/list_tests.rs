//! The list and the large files of the cadran (list.png, large.png): the motion from
//! the circle, the commands of a line under the pointer, the boxes to tick.

use super::demo::{self, with_globals};
use super::live::Live;
use super::tests::{node, send, view};
use super::*;
use iced::time::Instant;

/// The computer of list.png, in the list.
fn listed(width: f32, height: f32) -> App {
    let mut app = demo::cadran_lists();
    app.window = Size::new(width, height);
    let cache = node(&app, ".cache");
    // A press on the part that is chosen goes into it.
    if view(&app).chosen() != Some(cache) {
        send(&mut app, Message::Press(cache));
    }
    send(&mut app, Message::Show(Stage::List));
    app
}

/// The middle of line `index` of the table, `x` pixels from the left of its lines.
fn on_line(app: &App, index: usize, x: f32) -> Point {
    let look = Look::current(app.window);
    let explorer = view(app);
    let height = screens::list::line_height(app, &look, explorer.stage);
    Point::new(
        screens::table_left(app, &look) + x,
        screens::table_top(app, &look) + (index as f32 + 0.5) * height,
    )
}

/// What a click at `at` says.
fn clicked(live: &mut Live, at: Point) -> Vec<Message> {
    live.point_at(at);
    let button = mouse::Button::Left;
    let mut all = live.heard(Event::Mouse(mouse::Event::ButtonPressed(button)));
    live.press(button);
    all.extend(live.heard(Event::Mouse(mouse::Event::ButtonReleased(button))));
    live.release(button);
    all
}

/// Going from the circle to a list rolls the crown out into a rail, and back; not
/// between two lists, not in one column, not with reduced motion, where the list is
/// there at once.
#[test]
fn the_crown_unrolls_between_the_circle_and_a_list() {
    with_globals(|| {
        let mut app = demo::cadran();
        send(&mut app, Message::Show(Stage::List));
        let first = Unrolling {
            number: 1,
            to_list: true,
        };
        assert_eq!(app.unrolling, Some(first));
        send(&mut app, Message::Show(Stage::LargeFiles));
        assert_eq!(app.unrolling, Some(first));
        send(&mut app, Message::Show(Stage::Circle));
        let back = Unrolling {
            number: 2,
            to_list: false,
        };
        assert_eq!(app.unrolling, Some(back));
        // The window draws it for a quarter of a second, then stops.
        send(&mut app, Message::Show(Stage::List));
        let mut live = Live::new(app);
        let start = Instant::now();
        assert!(live.wants_more(start), "it moves");
        let done = (1..6).map(|tenth| live.wants_more(start + Duration::from_millis(100 * tenth)));
        assert_eq!(done.last(), Some(false), "it stops after 250 ms");

        let mut calm = demo::cadran();
        send(&mut calm, Message::Preference(Change::ReduceMotion(true)));
        send(&mut calm, Message::Show(Stage::List));
        send(&mut calm, Message::Show(Stage::Circle));
        assert_eq!(calm.unrolling, None, "reduced motion");
        Prefs::default().standard.apply();

        let mut narrow = demo::cadran();
        narrow.window = Size::new(900.0, 700.0);
        send(&mut narrow, Message::Show(Stage::List));
        assert_eq!(narrow.unrolling, None, "one column");
    });
}

/// Under the pointer a line shows its commands in the place of its bar: Entrer goes
/// into the folder, the last button opens its menu.
#[test]
fn a_line_under_the_pointer_shows_its_commands() {
    with_globals(|| {
        for (width, height) in [(2540.0, 1400.0), (1270.0, 1400.0), (1270.0, 700.0)] {
            let app = listed(width, height);
            let jeux = node(&app, "Jeux");
            let index = app.listed(view(&app)).iter().position(|one| *one == jeux);
            let index = index.expect("Jeux is listed");
            let look = Look::current(app.window);
            // Entrer is the first command (list.png: 424 pixels from the left).
            let from = screens::list::commands_from_the_left(&app, view(&app), &look, jeux);
            let enter = on_line(&app, index, from + look.px(20.0));
            let mut live = Live::new(app);
            let messages = clicked(&mut live, enter);
            let name = format!("{width}x{height}: {messages:?}");
            assert!(
                messages
                    .iter()
                    .any(|message| matches!(message, Message::Enter(node) if *node == jeux)),
                "{name}"
            );
            assert!(
                !messages
                    .iter()
                    .any(|message| matches!(message, Message::Press(_))),
                "the line is not pressed under its command, {name}"
            );
        }
    });
}

/// A box to tick stands only where the line can go: a click there ticks it. Where the
/// line stays, the same click chooses it.
#[test]
fn a_box_to_tick_is_only_where_the_line_can_go() {
    with_globals(|| {
        let app = listed(2540.0, 1400.0);
        let lines = app.listed(view(&app)).to_vec();
        let look = Look::current(app.window);
        let u = look.px(screens::page_type(&app, &look).item.0 / 20.0);
        let (mut can, mut cannot) = (0, 0);
        let mut live = Live::new(app);
        for (index, node) in lines.iter().enumerate().take(9) {
            let explorer = view(&live.app);
            let goes = explorer.locked(*node).is_none();
            let at = on_line(&live.app, index, 32.0 * u);
            let messages = clicked(&mut live, at);
            let ticked = messages
                .iter()
                .any(|message| matches!(message, Message::Tick(one) if one == node));
            assert_eq!(ticked, goes, "line {index}: {messages:?}");
            if goes {
                can += 1;
                // Untick it again.
                send(&mut live.app, Message::Tick(*node));
            } else {
                cannot += 1;
                let pressed = messages
                    .iter()
                    .any(|message| matches!(message, Message::Press(one) if one == node));
                assert!(pressed, "line {index}: {messages:?}");
            }
        }
        assert!(can > 0 && cannot > 0, "{can} and {cannot}");
    });
}

/// The large files count what they show: eight from 1 GiB in the mock-up's computer,
/// the video first.
#[test]
fn the_large_files_are_those_of_the_mock_up() {
    with_globals(|| {
        let mut app = listed(2540.0, 1400.0);
        send(
            &mut app,
            Message::Filter(explorer::Filter {
                minimum: explorer::Filter::SIZES[2],
                days: None,
            }),
        );
        send(&mut app, Message::Show(Stage::LargeFiles));
        let explorer = view(&app);
        let names: Vec<String> = app
            .listed(explorer)
            .iter()
            .map(|node| explorer.name_of(*node))
            .collect();
        assert_eq!(names.len(), 8, "{names:?}");
        assert_eq!(names[0], "vacances 2024.mkv");
        // 32,6 GiB, which the program writes "33 Gio" as every size from 10 GiB.
        let tree = explorer.tree();
        let total: u64 = app
            .listed(explorer)
            .iter()
            .map(|node| tree.node(*node).size)
            .sum();
        assert!(total.abs_diff(326 * demo::GIB / 10) < 16, "{total}");
    });
}

/// In the smallest windows with the largest text, each line still shows the start of
/// its name: the icon goes, then the size column gets narrower (at 400 by 640 the names
/// had no room at all).
#[test]
fn the_names_keep_their_room_in_the_smallest_windows() {
    with_globals(|| {
        use colony_ui::preferences::Change as Preference;
        use colony_ui::{FontSize, TextSize};
        let large = [
            Preference::FontSize(FontSize::Large),
            Preference::TextSize(TextSize::XLarge),
        ];
        for (width, height) in [(400.0, 640.0), (600.0, 900.0)] {
            let mut app = listed(width, height);
            for change in large {
                send(&mut app, Message::Preference(change));
            }
            let mut live = Live::new(app);
            let texts = super::layout_tests::texts(&mut live);
            let name = texts.iter().find(|(text, _)| text.starts_with(".c"));
            let Some((text, bounds)) = name else {
                panic!("{width}x{height}: {texts:?}");
            };
            let look = Look::current(live.app.window);
            let letter = look.px(screens::page_type(&live.app, &look).item.0) * 0.6;
            assert!(
                bounds.width >= 4.0 * letter,
                "{width}x{height}: {text} in {bounds:?}"
            );
        }
        Prefs::default().standard.apply();
    });
}
