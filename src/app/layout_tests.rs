//! Nothing is written over something else, in windows of every size.

use super::demo::{self, app_with, with_globals};
use super::live::Live;
use super::tests::{node, send, view};
use super::*;
use crate::i18n::Locale;
use colony_ui::preferences::Change as Preference;
use colony_ui::{FontSize, TextSize};
use iced::advanced::widget::{Id, Operation};
use iced::{Rectangle, Vector};
use std::sync::Mutex;

type Text = (String, Rectangle);

/// Every text of the window, where it is drawn.
pub(super) fn texts(live: &mut Live) -> Vec<Text> {
    #[derive(Clone)]
    struct Texts {
        all: Arc<Mutex<Vec<Text>>>,
        /// What is seen of the lists around, and how far they are scrolled.
        seen: Rectangle,
        moved: Vector,
        entered: Option<(Rectangle, Vector)>,
    }
    impl Operation<()> for Texts {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
            let (seen, moved) = (self.seen, self.moved);
            if let Some((bounds, vector)) = self.entered.take() {
                let bounds = bounds - moved;
                self.seen = seen.intersection(&bounds).unwrap_or_default();
                self.moved = moved + vector;
            }
            operate(self);
            (self.seen, self.moved) = (seen, moved);
        }
        fn scrollable(
            &mut self,
            _: Option<&Id>,
            bounds: Rectangle,
            _: Rectangle,
            translation: Vector,
            _: &mut dyn iced::advanced::widget::operation::Scrollable,
        ) {
            self.entered = Some((bounds, translation));
        }
        fn text(&mut self, _: Option<&Id>, bounds: Rectangle, text: &str) {
            if let Some(bounds) = self.seen.intersection(&(bounds - self.moved)) {
                self.all.lock().unwrap().push((text.to_string(), bounds));
            }
        }
    }
    let all = Texts {
        all: Arc::default(),
        seen: Rectangle::with_size(live.app.window),
        moved: Vector::ZERO,
        entered: None,
    };
    live.operate(Box::new(all.clone()));
    let all = all.all.lock().unwrap();
    all.iter()
        .filter(|(text, _)| !text.trim().is_empty())
        .cloned()
        .collect()
}

/// Two texts that share more than the empty line around their letters.
fn overlap(texts: &[Text]) -> Option<(&Text, &Text)> {
    texts.iter().enumerate().find_map(|(index, one)| {
        let mut others = texts[index + 1..].iter();
        let other = others.find(|other| {
            let both = one.1.intersection(&other.1);
            both.is_some_and(|both| both.width > 1.0 && both.height > 3.0)
        })?;
        Some((one, other))
    })
}

/// A folder whose links are many: one that cannot be read, another analysis at hand,
/// changes, and its path.
fn deep_folder() -> App {
    let mut app = app_with(demo::report_after_cleaning());
    let folder = node(&app, ".local/share/Trash/files");
    send(&mut app, Message::Enter(folder));
    app.other = Some(Box::new(demo::explorer(demo::partial_report())));
    app
}

/// With the three windows of the mock-ups: 2540 by 1400, 1270 by 1400, 1270 by 700.
pub(super) const WIDTHS: [f32; 14] = [
    806.0, 850.0, 950.0, 1000.0, 1100.0, 1160.0, 1266.0, 1270.0, 1400.0, 1700.0, 1900.0, 2540.0,
    2560.0, 3440.0,
];
pub(super) const HEIGHTS: [f32; 8] = [340.0, 420.0, 525.0, 560.0, 700.0, 1050.0, 1400.0, 1440.0];

fn in_every_window(check: impl FnMut(&str, &mut Live)) {
    in_windows(&WIDTHS, &HEIGHTS, check);
}

/// The same in windows of these widths and heights.
fn in_windows(widths: &[f32], heights: &[f32], mut check: impl FnMut(&str, &mut Live)) {
    let large = [
        Preference::FontSize(FontSize::Large),
        Preference::TextSize(TextSize::XLarge),
    ];
    with_globals(|| {
        let dyslexia = [Preference::DyslexiaFont(true)];
        for (changes, locale) in [
            (&[][..], Locale::Fr),
            (&[][..], Locale::En),
            (&large[..], Locale::Fr),
            (&dyslexia[..], Locale::Fr),
        ] {
            Prefs::default().standard.apply();
            i18n::set_locale(locale);
            let mut app = deep_folder();
            for change in changes {
                send(&mut app, Message::Preference(*change));
            }
            app.notice = None;
            let mut live = Live::new(app);
            for &width in widths {
                for &height in heights {
                    send(&mut live.app, Message::Resized(Size::new(width, height)));
                    check(
                        &format!("{width}x{height} {locale:?} {changes:?}"),
                        &mut live,
                    );
                }
            }
        }
    });
}

#[test]
fn nothing_is_written_on_the_circle() {
    in_every_window(|name, live| {
        send(&mut live.app, Message::Show(Stage::Circle));
        let look = Look::current(live.app.window);
        let plan = Plan::new(live.app.window, &look);
        if plan.narrow || !plan.circle_fits {
            return;
        }
        let texts = texts(live);
        // In full, or short on the button of a short window.
        let long = wording::count("closed_folders", 1);
        let short = wording::count("unreadable_short", 1);
        let warning = texts
            .iter()
            .any(|(text, _)| *text == long || *text == short);
        assert!(warning, "{name}: the folder that was not read is told");
        assert_eq!(overlap(&texts), None, "{name}");
        let radius = ring::PLATE * plan.unit;
        for (text, bounds) in &texts {
            let corner = |x: f32, y: f32| Point::new(bounds.x + x, bounds.y + y);
            // Without the empty line around the letters.
            let empty = bounds.height * 0.15;
            let corners = [
                corner(bounds.width, empty),
                corner(bounds.width, bounds.height - empty),
            ];
            let is_left = bounds.center_x() < plan.circle.x;
            let is_on_it = corners.iter().any(|at| at.distance(plan.circle) < radius);
            assert!(!is_left || !is_on_it, "{name}: {text} at {bounds:?}");
        }
    });
}

#[test]
fn nothing_is_written_over_the_list() {
    in_every_window(|name, live| {
        send(&mut live.app, Message::Show(Stage::List));
        for side in [
            None,
            Some(Message::ShowContents),
            Some(Message::ShowNotRead),
        ] {
            let name = format!("{name} {side:?}");
            send(&mut live.app, Message::CloseSide);
            if let Some(side) = side {
                send(&mut live.app, side);
            }
            let texts = texts(live);
            assert_eq!(overlap(&texts), None, "{name}");
            let plan = Plan::new(live.app.window, &Look::current(live.app.window));
            if !plan.narrow {
                let head = texts.iter().any(|(text, _)| text == t("list_name"));
                assert!(head, "{name}: the list is there");
            }
        }
        assert!(
            view(&live.app)
                .tree()
                .parent(view(&live.app).folder())
                .is_some()
        );
    });
}

/// A key hint at the end of a field stays on one line, or goes: "Ctrl F" took two
/// lines at 400 pixels and 168 %.
#[test]
fn the_key_hints_stay_on_one_line() {
    in_windows(&[360.0, 400.0, 600.0, 1270.0], &[640.0], |name, live| {
        let look = Look::current(live.app.window);
        for (text, bounds) in texts(live) {
            if text.starts_with("Ctrl") {
                assert!(
                    bounds.height < 1.6 * 1.3 * look.px(12.0),
                    "{name}: {text} in {bounds:?}"
                );
            }
        }
    });
}

/// The smallest windows: one column, the list and the row of keys at the bottom.
#[test]
fn nothing_is_written_over_the_list_in_small_windows() {
    in_windows(
        &[360.0, 400.0, 600.0],
        &[320.0, 640.0, 900.0],
        |name, live| {
            for stage in [Stage::List, Stage::LargeFiles] {
                send(&mut live.app, Message::Show(stage));
                let texts = texts(live);
                assert_eq!(overlap(&texts), None, "{name} {stage:?}");
            }
            send(&mut live.app, Message::Show(Stage::List));
        },
    );
}
