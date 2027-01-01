//! The dial in the window, with the numbers of the cadran's mock-ups: its names, its
//! "+62", its band and its line to the page, at every size and in both languages.

use super::demo::{self, with_globals};
use super::layout_tests::{HEIGHTS, WIDTHS, texts};
use super::live::Live;
use super::tests::{node, send, view};
use super::*;
use crate::i18n::Locale;
use crate::screens::circle;
use crate::ui::dial::{Mark, names};
use crate::ui::{Look, Plan, ring};
use colony_ui::preferences::Change as Preference;
use colony_ui::{FontSize, TextSize};
use iced::Point;

/// The window of the mock-ups, `.cache` chosen.
fn cadran() -> App {
    let mut app = demo::cadran();
    let cache = node(&app, ".cache");
    if view(&app).chosen() != Some(cache) {
        send(&mut app, Message::Press(cache));
    }
    app
}

fn plan_of(app: &App) -> (Look, Plan) {
    let look = Look::current(app.window);
    let plan = Plan::new(app.window, &look);
    (look, plan)
}

#[test]
fn the_names_stay_inside_their_part_and_never_meet() {
    let large = [
        Preference::FontSize(FontSize::Large),
        Preference::TextSize(TextSize::XLarge),
    ];
    with_globals(|| {
        for (changes, locale) in [
            (&[][..], Locale::Fr),
            (&[][..], Locale::En),
            (&large[..], Locale::Fr),
        ] {
            Prefs::default().standard.apply();
            i18n::set_locale(locale);
            let mut app = cadran();
            for change in changes {
                send(&mut app, Message::Preference(*change));
            }
            let mut seen = 0;
            for width in WIDTHS {
                for height in HEIGHTS {
                    send(&mut app, Message::Resized(Size::new(width, height)));
                    let (look, plan) = plan_of(&app);
                    if plan.narrow || !plan.circle_fits {
                        continue;
                    }
                    seen += 1;
                    let name = format!("{width}x{height} {locale:?} {changes:?}");
                    let dial = circle::dial(&app, view(&app), &look, &plan);
                    let labels = dial.labels();
                    // Large text drops names first: the pointer still shows them.
                    let least = if changes.is_empty() { 6 } else { 2 };
                    assert!(labels.len() >= least, "{name}: {} names", labels.len());
                    let mut boxes = Vec::new();
                    for label in &labels {
                        let (cx, cy) = (label.centre.x, label.centre.y);
                        for line in &label.lines {
                            for corner in line.corners() {
                                let inside = label.shape.distance(cx, cy, corner.x, corner.y);
                                assert!(
                                    inside <= 0.5,
                                    "{name}: {} leaves its part by {inside}",
                                    line.text
                                );
                            }
                            boxes.push((line.text.clone(), label.piece, line.corners()));
                        }
                    }
                    let plus = dial.plus();
                    let told = labels
                        .iter()
                        .flat_map(|label| &label.lines)
                        .filter(|line| line.text.starts_with('+'))
                        .count();
                    assert_eq!(told, 0, "{name}: the names never say the growth");
                    let (_, plus) = plus.unwrap_or_else(|| panic!("{name}: +62 is written"));
                    assert_eq!(plus.text, "+62");
                    boxes.push((plus.text.clone(), usize::MAX, plus.corners()));
                    for (index, (one, piece, corners)) in boxes.iter().enumerate() {
                        for (other, other_piece, others) in &boxes[index + 1..] {
                            // The two lines of one name are apart by their own gap.
                            if piece == other_piece && *piece != usize::MAX {
                                continue;
                            }
                            assert!(!names::meet(corners, others), "{name}: {one} meets {other}");
                        }
                    }
                }
            }
            let least = if changes.is_empty() { 30 } else { 10 };
            assert!(seen >= least, "{changes:?}: {seen} windows have a dial");
        }
    });
}

#[test]
fn the_band_tells_the_numbers_of_the_disk() {
    with_globals(|| {
        let mut app = cadran();
        let (look, plan) = plan_of(&app);
        let explorer = view(&app);
        let space = app
            .disk_holding(&explorer.report().request.root)
            .and_then(|disk| disk.space)
            .unwrap();
        let home = explorer.tree().node(explorer.folder()).size;
        let band = circle::dial(&app, explorer, &look, &plan).band.unwrap();
        assert_eq!(
            (band.total, band.used, band.here),
            (space.total, Some(space.used), home)
        );
        assert_eq!(band.parts[0].words, "ce dossier 427\u{a0}Gio");
        assert_eq!(band.parts[1].words, "le reste du disque 227\u{a0}Gio");
        assert_eq!(band.parts[2].words, "276\u{a0}Gio libres sur 930");
        let spans = band.spans();
        let angle = |bytes: u64| bytes as f32 / space.total as f32 * std::f32::consts::TAU;
        assert!((spans.here - angle(home)).abs() < 1e-4);
        assert!((spans.used.unwrap() - angle(space.used)).abs() < 1e-4);
        // The folder on screen, not the one that was analysed.
        let cache = node(&app, ".cache");
        send(&mut app, Message::Enter(cache));
        let band = circle::dial(&app, view(&app), &look, &plan).band.unwrap();
        assert_eq!(band.here, view(&app).tree().node(cache).size);
        assert_eq!(band.parts[0].words, "ce dossier 187\u{a0}Gio");
        assert_eq!(band.parts[1].words, "le reste du disque 467\u{a0}Gio");
        // What is ticked leaves what is used.
        send(&mut app, Message::Up);
        let gigas = node(&app, ".cache/colony-builds/Gigas-target");
        let paru = node(&app, ".cache/paru/clone");
        // Nothing ticked yet: the unit is the one of the total.
        send(&mut app, Message::ShowAllCaches);
        let centre = circle::dial(&app, view(&app), &look, &plan).centre;
        assert_eq!(centre.size, ("0".to_string(), "Gio"));
        assert_eq!(centre.unit.as_deref(), Some("Gio sur 159"));
        for message in [Message::Tick(gigas), Message::Tick(paru)] {
            send(&mut app, message);
        }
        let dial = circle::dial(&app, view(&app), &look, &plan);
        let band = dial.band.as_ref().unwrap();
        assert_eq!(band.soon, view(&app).ticked_gain());
        assert_eq!(band.parts[2].words, "276\u{a0}Gio libres, bientôt 371");
        assert_eq!(band.parts[1].words, "le reste du disque");
        assert_eq!(dial.centre.label, "Coché");
        assert_eq!(dial.centre.size.0, "95");
        assert_eq!(dial.centre.unit.as_deref(), Some("Gio sur 159"));
        // go.png: what can go takes the place of the folder that holds it in the second
        // ring, the folder keeps the rest.
        let named = |name: &str| {
            let piece = dial.pieces.iter().find(|piece| piece.name == name);
            piece.unwrap_or_else(|| panic!("{name} in the dial"))
        };
        assert!(
            dial.pieces
                .iter()
                .all(|piece| piece.name != "colony-builds")
        );
        for (name, ticked) in [
            ("Gigas", 1.0),
            ("Providence", 0.0),
            ("Levoire", 0.0),
            ("Paquets AUR", 1.0),
            ("Shaders de Steam", 0.0),
        ] {
            let piece = named(name);
            assert_eq!(piece.slice.ring, 1, "{name}");
            assert_eq!(piece.mark, Mark::CanGo, "{name}");
            assert!(
                (piece.ticked - ticked).abs() < 1e-4,
                "{name}: {}",
                piece.ticked
            );
        }
        let share = named("share");
        assert_eq!((share.size.0.as_str(), share.mark), ("54", Mark::None));
        let steam = named("Shaders de Steam");
        let ratio = steam.slice.sweep / share.slice.sweep;
        assert!((ratio - 6.0 / 54.0).abs() < 1e-3, "{ratio}");
        assert_eq!(steam.slice.start, share.slice.start + share.slice.sweep);
        // Elsewhere the dial draws the folders as they are.
        let in_go = dial.pieces.len();
        drop(dial);
        send(&mut app, Message::CloseSide);
        let today = circle::dial(&app, view(&app), &look, &plan);
        assert!(
            today
                .pieces
                .iter()
                .any(|piece| piece.name == "colony-builds")
        );
        assert_eq!(today.pieces.len() + 3, in_go);
    });
}

#[test]
fn the_leader_ends_on_the_sentence_about_growth() {
    with_globals(|| {
        let mut live = Live::new(cadran());
        let (look, plan) = plan_of(&live.app);
        let texts = texts(&mut live);
        let found = texts.iter().find(|(text, _)| text.starts_with("a pris 62"));
        let (_, bounds) = found.unwrap_or_else(|| panic!("the sentence about growth in {texts:?}"));
        let end = circle::dial(&live.app, view(&live.app), &look, &plan)
            .leader_end()
            .expect("a line to the page");
        assert!(
            (end.x - plan.side.x).abs() < 1.0,
            "{end:?} at the edge of the page"
        );
        assert!(
            (bounds.y..=bounds.y + bounds.height).contains(&end.y),
            "{end:?} not on {bounds:?}"
        );
        // Under the dial, the line goes to the top of the page; a short window has none.
        send(&mut live.app, Message::Resized(Size::new(1270.0, 1400.0)));
        let (look, plan) = plan_of(&live.app);
        let end = circle::dial(&live.app, view(&live.app), &look, &plan)
            .leader_end()
            .unwrap();
        assert_eq!(end.y, plan.side.y);
        assert!(plan.side.x < end.x && end.x < plan.side.x + plan.side.width);
        send(&mut live.app, Message::Resized(Size::new(1270.0, 700.0)));
        let (look, plan) = plan_of(&live.app);
        let dial = circle::dial(&live.app, view(&live.app), &look, &plan);
        assert_eq!(dial.leader_end(), None);
    });
}

/// A click on a part chooses it, on what its folder holds too thin to be drawn
/// chooses the folder, on the band does nothing.
#[test]
fn a_click_on_the_dial_does_what_is_under_it() {
    with_globals(|| {
        let mut live = Live::new(cadran());
        let (_, plan) = plan_of(&live.app);
        let explorer = view(&live.app);
        let rings = explorer.rings();
        let documents = node(&live.app, "Documents");
        let slice = rings
            .slices
            .iter()
            .find(|slice| slice.what == documents)
            .unwrap();
        let place = |distance: f32, angle: f32| {
            let (x, y) = ring::direction(angle);
            Point::new(
                plan.circle.x + x * distance * plan.unit,
                plan.circle.y + y * distance * plan.unit,
            )
        };
        live.click(place(290.0, slice.middle()));
        assert_eq!(view(&live.app).chosen(), Some(documents));
        // The band: nothing happens, the centre tells what it is.
        let before = view(&live.app).folder();
        live.click(place(590.0, 3.5));
        assert_eq!(view(&live.app).folder(), before);
        assert_eq!(view(&live.app).chosen(), Some(documents));
        // The centre goes up.
        live.click(plan.circle);
        assert!(matches!(live.app.screen, Screen::Start), "up to the disk");
    });
}
