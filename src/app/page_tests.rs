//! Every page of the cadran reached by the keyboard and by the pointer, in the wide,
//! stacked and short forms, with the commands it holds.

use super::cadran_tests::{name_of, what_tab_and_enter_do};
use super::copies::Ask;
use super::demo::{self, app_with, with_globals};
use super::layout_tests::texts;
use super::live::Live;
use super::tests::{node, send, view};
use super::*;
use crate::i18n::Locale;
use colony_ui::preferences::Change as Preference;
use colony_ui::{FontSize, TextSize};

/// The three windows of the mock-ups.
const FORMS: [(f32, f32); 3] = [(2540.0, 1400.0), (1270.0, 1400.0), (1270.0, 700.0)];

/// The computer of the mock-ups, `.cache` chosen.
fn cadran(width: f32, height: f32) -> App {
    let mut app = demo::cadran();
    app.window = Size::new(width, height);
    let cache = node(&app, ".cache");
    send(&mut app, Message::Press(cache));
    app.notice = None;
    app
}

/// What Tab and Enter press, once around.
fn round(app: &App, setup: &[Message]) -> Vec<String> {
    let mut app = clone_of(app);
    for message in setup {
        send(&mut app, message.clone());
    }
    let pressed = what_tab_and_enter_do(app);
    let period = (1..pressed.len() / 2)
        .find(|length| (0..pressed.len() - length).all(|i| pressed[i] == pressed[i + length]))
        .unwrap_or(pressed.len());
    pressed[..period].to_vec()
}

/// The same window again: the tests change it.
fn clone_of(app: &App) -> App {
    let mut again = demo::cadran();
    again.window = app.window;
    let cache = node(&again, ".cache");
    send(&mut again, Message::Press(cache));
    again.notice = None;
    again
}

/// What a click on the words `label` does, if they are on screen.
fn click_on(live: &mut Live, label: &str) -> Option<Vec<String>> {
    let (_, bounds) = texts(live).into_iter().find(|(text, _)| text == label)?;
    live.point_at(bounds.center());
    let pressed = live.heard(iced::Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    )));
    let released = live.heard(iced::Event::Mouse(mouse::Event::ButtonReleased(
        mouse::Button::Left,
    )));
    Some(pressed.iter().chain(&released).map(name_of).collect())
}

/// A page: its name, how to open it, what Tab and Enter reach, words to click with what
/// they send.
type Page = (
    &'static str,
    Vec<Message>,
    Vec<&'static str>,
    Vec<(String, &'static str)>,
);

/// For each page: how to open it, what Tab and Enter must reach on it, and words to
/// click with what they must send.
fn pages(app: &App) -> Vec<Page> {
    let gigas = node(app, ".cache/colony-builds/Gigas-target");
    let skyrim = node(app, "Jeux/Skyrim");
    vec![
        (
            "about",
            vec![],
            vec![
                "Enter",
                "OpenFolder",
                "ReadAgain",
                "DoNotCount",
                "ShowCaches",
            ],
            vec![
                (t("see_what_can_go").to_string(), "ShowCaches"),
                (t("enter").to_string(), "Enter"),
            ],
        ),
        (
            "what can go",
            vec![Message::ShowCaches, Message::Tick(gigas)],
            vec![
                "CloseSide",
                "ShowAllCaches",
                "ShowProtection",
                "TickedToTheBin",
                "SetTickedAside",
            ],
            vec![
                (t("which_ones").to_string(), "ShowProtection"),
                (t("put_in_the_bin").to_string(), "TickedToTheBin"),
                (t("close").to_string(), "CloseSide"),
            ],
        ),
        (
            "waiting and bin",
            vec![Message::SetAside(vec![skyrim]), Message::ShowBin],
            vec!["CloseSide", "TakeOut", "AskToMove", "TakeAllOut", "OpenBin"],
            vec![
                (t("take_all_out").to_string(), "TakeAllOut"),
                (t("open_bin").to_string(), "OpenBin"),
                (t("take_out_short").to_string(), "TakeOut"),
            ],
        ),
        (
            "bin",
            vec![Message::ShowContents],
            vec!["CloseSide", "OpenBin"],
            vec![(t("open_bin").to_string(), "OpenBin")],
        ),
        (
            "past",
            vec![Message::TravelTo(3)],
            vec!["CompareWith", "BackToToday"],
            vec![(t("back_to_today").to_string(), "BackToToday")],
        ),
        (
            "copies",
            vec![Message::Copies(Ask::Open)],
            vec!["CloseSide", "Copies"],
            vec![(t("close").to_string(), "CloseSide")],
        ),
        (
            "unreadable",
            vec![Message::ShowNotRead],
            vec!["CloseSide", "CopyNotRead"],
            vec![(t("copy_list").to_string(), "CopyNotRead")],
        ),
        (
            "the question before the bin",
            vec![Message::SetAside(vec![skyrim]), Message::AskToMove],
            vec!["CloseSide"],
            vec![],
        ),
        (
            "search results",
            vec![Message::OpenFinder, Message::TypeToFind("target".into())],
            vec!["CloseFinder"],
            vec![],
        ),
    ]
}

/// Each page opens, and what it offers is reached by Tab and Enter and by a click, in
/// the three forms of the mock-ups.
#[test]
fn every_page_is_reached_by_the_keyboard_and_the_pointer() {
    with_globals(|| {
        for (width, height) in FORMS {
            let app = cadran(width, height);
            for (page, setup, wanted, clicks) in pages(&app) {
                let name = format!("{width}x{height}, {page}");
                let round = round(&app, &setup);
                for message in &wanted {
                    assert!(
                        round.iter().any(|seen| seen == message),
                        "{name}: Tab reaches {message}: {round:?}"
                    );
                }
                for (label, message) in clicks {
                    let mut again = clone_of(&app);
                    for one in &setup {
                        send(&mut again, one.clone());
                    }
                    let mut live = Live::new(again);
                    let heard = click_on(&mut live, &label)
                        .unwrap_or_else(|| panic!("{name}: «{label}» is on screen"));
                    assert!(
                        heard.iter().any(|seen| seen == message),
                        "{name}: «{label}» sends {message}: {heard:?}"
                    );
                }
            }
        }
    });
}

/// The ways to each page: the keys of the crown, the bin, the corner of what could not
/// be read, the button of the page and the keyboard's own keys.
#[test]
fn every_page_has_a_way_in_from_the_window() {
    with_globals(|| {
        for (width, height) in FORMS {
            let app = cadran(width, height);
            let round = round(&app, &[]);
            let name = format!("{width}x{height}: {round:?}");
            for message in [
                "ShowAllCaches",
                "Copies",
                "ShowBin",
                "ShowCaches",
                "TogglePreferences",
                "ChooseWhere",
            ] {
                assert!(
                    round.iter().any(|seen| seen == message),
                    "{name}: {message}"
                );
            }
            let shown = round.iter().any(|seen| seen == "ShowNotRead");
            assert!(shown || height < 800.0, "{name}: the unreadable folders");
        }
    });
}

/// No text of a page is written over another, at the largest text, in both languages.
#[test]
fn the_pages_are_never_written_over_at_168() {
    with_globals(|| {
        let large = [
            Preference::FontSize(FontSize::Large),
            Preference::TextSize(TextSize::XLarge),
        ];
        for locale in [Locale::Fr, Locale::En] {
            i18n::set_locale(locale);
            for (width, height) in FORMS {
                let base = cadran(width, height);
                for (page, setup, ..) in pages(&base) {
                    let mut app = clone_of(&base);
                    for change in large {
                        send(&mut app, Message::Preference(change));
                    }
                    for message in &setup {
                        send(&mut app, message.clone());
                    }
                    app.notice = None;
                    let mut live = Live::new(app);
                    let texts = texts(&mut live);
                    let overlap = texts.iter().enumerate().find_map(|(index, one)| {
                        let other = texts[index + 1..].iter().find(|other| {
                            let both = one.1.intersection(&other.1);
                            both.is_some_and(|both| both.width > 1.0 && both.height > 3.0)
                        })?;
                        Some((one.clone(), other.clone()))
                    });
                    assert_eq!(overlap, None, "{width}x{height} {locale:?}, {page}");
                }
            }
        }
        Prefs::default().standard.apply();
        i18n::set_locale(Locale::Fr);
    });
}

/// The hour of the analysis as each mock-up writes it, on a line of its own:
/// "Analysé aujourd'hui / à 13 h 00" in main.png, "Analysé / à 13 h 00" in half.png,
/// "à 13 h 00" in short.png.
#[test]
fn the_hour_of_the_analysis_is_said_as_in_each_mock_up() {
    with_globals(|| {
        for locale in [Locale::Fr, Locale::En] {
            i18n::set_locale(locale);
            let keys = ["analysed_today", "analysed_at", "at_time"];
            for ((width, height), key) in FORMS.into_iter().zip(keys) {
                let app = cadran(width, height);
                let time = wording::clock(view(&app).report().date);
                let said = i18n::t_with(key, &[("time", &time)]);
                let hour = i18n::t_with("at_time", &[("time", &time)]);
                let head = said.strip_suffix(hour.as_str()).unwrap().trim_end();
                let texts = texts(&mut Live::new(app));
                let shown = |words: &str| texts.iter().any(|(text, _)| text == words);
                assert!(shown(&hour), "{width}x{height} {locale:?}: no {hour:?}");
                assert!(
                    head.is_empty() || shown(head),
                    "{width}x{height} {locale:?}: no {head:?}"
                );
            }
        }
        i18n::set_locale(Locale::Fr);
    });
}

/// A file has its own page: its place among its neighbours and three ways, then the
/// way to wait or to the bin.
#[test]
fn a_file_has_a_page_of_its_own() {
    with_globals(|| {
        let _ = app_with;
        let mut app = cadran(2540.0, 1400.0);
        let clip = node(&app, "Vidéos/clip 0.mkv");
        send(&mut app, Message::Press(clip));
        let mut live = Live::new(clone_with(&app, clip));
        let all: Vec<String> = texts(&mut live).into_iter().map(|(text, _)| text).collect();
        for key in [
            "find_its_copies",
            "open_its_folder",
            "protect",
            "it_can_wait",
            "to_the_bin",
        ] {
            assert!(all.iter().any(|text| text == t(key)), "{key}: {all:?}");
        }
        let heard = click_on(&mut live, t("find_its_copies")).expect("on screen");
        assert_eq!(heard, ["Copies"]);
    });
}

fn clone_with(app: &App, chosen: crate::engine::tree::NodeId) -> App {
    let mut again = clone_of(app);
    send(&mut again, Message::Press(chosen));
    again
}
