//! The dial on its own: what is under the pointer, what its picture is kept by, how
//! fast it is painted.

use super::*;
use crate::ui::ring::{LANE, Part, lay_out};

const GIB: u64 = 1 << 30;

/// The folders of the mock-up: .cache with three parts, Documents with two, .local
/// with two, Jeux with one, then Vidéos and Musique with nothing drawn inside.
fn parts() -> Vec<Part<u32>> {
    let part = |what: u32, size: u64, inside: &[(u32, u64)]| Part {
        what,
        size: size * GIB / 10,
        inside: inside
            .iter()
            .map(|(what, size)| (*what, size * GIB / 10))
            .collect(),
    };
    vec![
        part(1, 1870, &[(11, 1160), (12, 370)]),
        part(2, 960, &[(21, 580), (22, 260)]),
        part(3, 710, &[(31, 600), (32, 110)]),
        part(4, 440, &[(41, 370)]),
        part(5, 150, &[]),
        part(6, 95, &[]),
    ]
}

fn dial(radius: f32) -> Dial<'static, u32, u32> {
    let look = Look::current(Size::new(2540.0, 1400.0));
    let (slices, _) = lay_out(parts(), 4270 * GIB / 10, ring::thinnest(radius / CASE));
    let pieces = slices
        .into_iter()
        .map(|slice| {
            let name = format!("part {}", slice.what);
            Piece::new(slice, name, ("12".to_string(), "Gio"))
        })
        .collect();
    let told = |words: &str| Told {
        words: words.to_string(),
        ..Told::default()
    };
    Dial {
        look,
        at: Point::new(852.0, 740.0),
        radius,
        pieces,
        chosen: Some(0),
        popped: Some(6),
        centre: Centre::default(),
        rest: Centre::default(),
        rest_name: "Autres".to_string(),
        hidden: None,
        is_hidden_chosen: false,
        band: Some(Band {
            total: 930 * GIB,
            here: 427 * GIB,
            used: Some(654 * GIB),
            soon: 0,
            parts: [told("ce dossier"), told("le reste"), told("libres")],
        }),
        mode: Mode::Today,
        leader: None,
        to_bin: None,
        motion: None,
        searching: false,
        growing: false,
        on_press: Box::new(|_| None),
        hand: None,
        held: None,
        ties: vec![Tie {
            ends: [0.4, 2.0],
            number: 7,
            chosen: true,
            centre: Centre::default(),
        }],
    }
}

fn resting<What>(dial: &Dial<'_, What, u32>) -> State<What> {
    State {
        from: dial.at,
        at: dial.at,
        ..State::default()
    }
}

/// A point of the window at `distance` pixels of the mock-up and `angle` from the
/// centre.
fn at(dial: &Dial<'_, u32, u32>, distance: f32, angle: f32) -> Point {
    lane::on(dial.at, distance * dial.unit(), angle)
}

#[test]
fn the_pointer_finds_the_band_the_lane_the_parts_and_the_centre() {
    let dial = dial(624.0);
    let state = resting(&dial);
    let target = |point: Point| dial.target(&state, Some(point));
    assert_eq!(target(dial.at), Some(Target::Centre));
    assert_eq!(target(at(&dial, CENTRE - 2.0, 1.0)), Some(Target::Centre));
    // Every part in the middle of what is drawn of it, in both rings.
    for piece in &dial.pieces {
        let (inner, outer) = ring::band(&piece.slice);
        let point = at(&dial, f32::midpoint(inner, outer), piece.slice.middle());
        assert_eq!(target(point), Some(Target::Part(piece.slice.what)));
    }
    // A part with nothing inside answers in the outer ring too.
    let alone = dial
        .pieces
        .iter()
        .find(|piece| piece.slice.what == 5)
        .unwrap();
    assert!(alone.slice.alone);
    let point = at(&dial, 500.0, alone.slice.middle());
    assert_eq!(target(point), Some(Target::Part(5)));
    // The line in the lane, near it only.
    let middle = f32::midpoint(0.4, 2.0);
    assert_eq!(target(at(&dial, LANE, middle)), Some(Target::Tie(7)));
    assert_eq!(target(at(&dial, LANE + 3.0, middle)), Some(Target::Tie(7)));
    assert_eq!(
        target(at(&dial, LANE, 4.0)),
        None,
        "the lane is empty elsewhere"
    );
    // The band: this folder, the rest of the disk, what is free.
    let band = f32::midpoint(ring::BAND.0, ring::BAND.1);
    let degrees = |value: f32| value.to_radians();
    assert_eq!(
        target(at(&dial, band, degrees(90.0))),
        Some(Target::Band(BandPart::Here))
    );
    assert_eq!(
        target(at(&dial, band, degrees(200.0))),
        Some(Target::Band(BandPart::Rest))
    );
    assert_eq!(
        target(at(&dial, band, degrees(300.0))),
        Some(Target::Band(BandPart::Free))
    );
    assert_eq!(target(at(&dial, CASE - 4.0, 1.0)), None, "the rim");
    // What .cache holds that is too thin to be drawn.
    let (parent, start, sweep) = dial.inside_rests()[0];
    assert_eq!(parent, 0);
    let point = at(&dial, 460.0, start + sweep / 2.0);
    assert_eq!(target(point), Some(Target::Inside(1)));
    // The thin parts of the first ring, together, cross both rings.
    let (small, _) = dial.rests();
    let (start, sweep) = small.expect("the rest of the folder");
    assert_eq!(
        target(at(&dial, 300.0, start + sweep / 2.0)),
        Some(Target::Rest)
    );
    assert_eq!(
        target(at(&dial, 500.0, start + sweep / 2.0)),
        Some(Target::Rest)
    );
}

#[test]
fn the_pieces_start_at_the_top_and_the_radii_follow_the_rim() {
    for radius in [624.0, 430.0, 286.0] {
        let dial = dial(radius);
        let k = radius / 624.0;
        assert!((dial.unit() - k).abs() < 1e-6);
        let first = &dial.pieces[0].slice;
        assert_eq!(first.start, 0.0, "the first part starts at the top");
        let parts = dial.parts(None);
        // The rim, the free hollow, the plate, then the band.
        // The rim and the plate are rings whose inside is under the next shape.
        assert!(matches!(parts[0].0, Shape::Sector { r1, .. } if r1 == radius));
        assert!(
            matches!(parts[1].0, Shape::Sector { r0, r1, .. } if (r0 - 570.0 * k).abs() < 1e-3 && (r1 - 610.0 * k).abs() < 1e-3)
        );
        assert!(matches!(parts[2].0, Shape::Sector { r1, .. } if (r1 - 569.0 * k).abs() < 1e-3));
        assert!(
            matches!(parts[3].0, Shape::Sector { r0, r1, a0, .. } if (r0 - 573.0 * k).abs() < 1e-3 && (r1 - 607.0 * k).abs() < 1e-3 && a0 == 0.0)
        );
        let well = parts.last().unwrap();
        assert_eq!(well.0, Shape::Disc { radius: 188.0 * k });
    }
}

/// The picture is kept by what is drawn, never by what the parts stand for: after a
/// new reading, the numbers of the nodes change and the dial does not.
#[test]
fn the_matter_is_painted_again_only_when_its_key_changes() {
    let one = dial(624.0);
    let key = one.matter_key();
    let mut other = dial(624.0);
    for piece in &mut other.pieces {
        piece.slice.what += 1000;
        piece.name = format!("renamed {}", piece.slice.what);
    }
    assert_eq!(other.matter_key(), key, "other numbers, the same picture");
    // What follows the pointer, the choice and the ticks is drawn above it.
    other.chosen = Some(3);
    other.pieces[2].ticked = 0.5;
    other.pieces[4].dimmed = true;
    other.held = Some(1003);
    assert_eq!(other.matter_key(), key);
    let mut grown = dial(624.0);
    grown.pieces[7].grown = true;
    grown.pieces[7].new = 0.5;
    assert_ne!(grown.matter_key(), key, "growth is painted");
    let mut moved = dial(624.0);
    moved.radius = 600.0;
    assert_ne!(moved.matter_key(), key);
    let mut band = dial(624.0);
    band.band.as_mut().unwrap().used = Some(700 * GIB);
    assert_ne!(band.matter_key(), key);

    // In the widget: the stillness that lets the matter come only starts again when
    // the key changes.
    let mut state = resting(&one);
    let start = Instant::now();
    one.follow(&mut state, Size::new(2540.0, 1400.0), start);
    let since = state.still_since;
    let mut chosen = dial(624.0);
    chosen.chosen = Some(2);
    chosen.follow(
        &mut state,
        Size::new(2540.0, 1400.0),
        start + Duration::from_millis(500),
    );
    assert_eq!(state.still_since, since);
    assert_eq!(state.matter_shown(), 0.0, "not painted yet");
    // The picture is painted away from the window, then comes.
    let mut messages: Vec<u32> = Vec::new();
    let mut shell = Shell::new(&mut messages);
    for step in 0..200 {
        chosen.bring_matter(
            &mut state,
            start + Duration::from_millis(500 + step),
            &mut shell,
        );
        if state.shown_at.is_some() {
            break;
        }
        metal::wait_for_painting();
    }
    state.now = start + Duration::from_millis(900);
    assert_eq!(state.matter_shown(), 1.0);
    grown.follow(
        &mut state,
        Size::new(2540.0, 1400.0),
        start + Duration::from_millis(600),
    );
    assert!(state.still_since > since);
    assert_eq!(state.matter_shown(), 0.0, "flat until it is still again");
}

#[test]
fn a_kept_picture_is_not_painted_twice() {
    let dial = dial(200.0);
    let parts = dial.parts(None);
    let tones = dial.look.tones;
    let first = loop {
        if let Some(first) = matter::picture_later(tones, Point::new(3.0, 7.0), 200.0, 1.0, &parts)
        {
            break first;
        }
        metal::wait_for_painting();
    };
    let key = matter::key(&tones, Point::new(3.0, 7.0), 200.0, 1.0, &parts);
    let again = metal::picture(key, || panic!("painted again"));
    assert_eq!(first.0, again);
}

/// Run with `cargo test --release -- --ignored --nocapture the_dial_is_painted`.
#[test]
#[ignore = "measures the time of a painting, which says something in release only"]
fn the_dial_is_painted_in_time() {
    let dial = dial(624.0);
    let parts = dial.parts(None);
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let mut late = Vec::new();
    for (scale, most) in [(1.0, 40), (2.0, 120)] {
        let mut times: Vec<_> = (0..5)
            .map(|_| {
                let start = Instant::now();
                let sheet = matter::paint(dial.look.tones, dial.at, dial.radius, scale, &parts);
                assert_eq!(sheet.size().0, (1380.0 * scale) as usize);
                start.elapsed()
            })
            .collect();
        times.sort();
        println!(
            "scale {scale}, {threads} threads: {:?} at best, {:?} in the middle, {:?} at worst",
            times[0], times[2], times[4]
        );
        if times[2] >= Duration::from_millis(most) {
            late.push(format!(
                "scale {scale}: {:?}, more than {most} ms",
                times[2]
            ));
        }
    }
    assert!(late.is_empty(), "{late:?}");
}

#[test]
fn the_grown_part_is_lit_and_told_once() {
    let mut dial = dial(624.0);
    // colony-builds took 62 of its 116.
    let builds = dial
        .pieces
        .iter()
        .position(|piece| piece.slice.what == 11)
        .unwrap();
    dial.pieces[0].grown = true;
    dial.pieces[0].new = 62.0 / 187.0;
    dial.pieces[builds].grown = true;
    dial.pieces[builds].new = 62.0 / 116.0;
    dial.pieces[builds].plus = Some("+62".to_string());
    let (from, to, goes_on) = dial.lit_of(builds).unwrap();
    let slice = &dial.pieces[builds].slice;
    assert!((to - (slice.start + slice.sweep)).abs() < 1e-5 && goes_on);
    assert!((from - (slice.start + slice.sweep * (1.0 - 62.0 / 116.0))).abs() < 1e-5);
    // The first ring is lit where the part inside grew, not at its own end.
    assert_eq!(dial.lit_of(0), Some((from, to, false)));
    let (owner, line) = dial.plus().unwrap();
    assert_eq!((owner, line.text.as_str()), (builds, "+62"));
    let labels = dial.labels();
    let told: Vec<_> = labels
        .iter()
        .flat_map(|label| &label.lines)
        .filter(|line| line.text.contains("+62"))
        .collect();
    assert!(told.is_empty(), "the names do not say it again");
    let plus = line.corners();
    for label in &labels {
        for line in &label.lines {
            assert!(!names::meet(&line.corners(), &plus), "{}", line.text);
        }
    }
    // On a past day, nothing is lit.
    dial.mode = Mode::Past;
    assert_eq!(dial.lit_of(builds), None);
    assert!(dial.plus().is_none());
}

#[test]
fn the_way_to_the_bin_leaves_from_the_ticked_part_it_faces() {
    let at = Point::new(0.0, 0.0);
    let end = (OUTERMOST - 14.0) * 1.0;
    let ticked = [(0.2, 0.1), (1.0, 0.4)];
    let angle_of = |point: Point| ring::angle_of(point.x - at.x, point.y - at.y);
    // The bin in front of the second part: one dot, in the middle of that part.
    let mouth = lane::on(at, 800.0, 1.1);
    let (_, fall) = lane::bin_way(at, 1.0, &ticked, mouth).expect("a way");
    assert!(
        (angle_of(fall[0]) - 1.2).abs() < 1e-4,
        "{}",
        angle_of(fall[0])
    );
    assert!((fall[0].distance(at) - end).abs() < 1e-3);
    // In front of nothing ticked: it leaves where the bin is.
    let mouth = lane::on(at, 800.0, 2.0);
    let (_, fall) = lane::bin_way(at, 1.0, &ticked, mouth).expect("a way");
    assert!(
        (angle_of(fall[0]) - 2.0).abs() < 1e-4,
        "{}",
        angle_of(fall[0])
    );
}

#[test]
fn the_words_on_the_gold_of_what_is_ticked_read_on_it() {
    // The look follows the preferences, which are global.
    crate::app::demo::with_globals(|| {
        let mut dial = dial(560.0);
        dial.mode = Mode::Go;
        // part 11, the largest of the second ring, ticked as a whole.
        let index = dial
            .pieces
            .iter()
            .position(|piece| piece.slice.what == 11)
            .unwrap();
        dial.pieces[index].mark = Mark::CanGo;
        dial.pieces[index].ticked = 1.0;
        let tones = dial.look.tones;
        let (under, _) = dial.colour_of(index);
        let gold = mix(under, ticked_face(&tones), TICKED_ALPHA);
        let labels = dial.labels();
        let label = labels
            .iter()
            .find(|label| label.piece == index)
            .expect("named");
        for line in &label.lines {
            let ratio = colony_ui::contrast_ratio(line.color, gold);
            assert!(ratio >= 4.5, "{} reads at {ratio} on the gold", line.text);
            assert_eq!(line.color, tones.on(gold), "{}", line.text);
        }
    });
}

#[test]
fn a_thin_part_takes_its_short_name_when_its_own_has_no_room() {
    // The look follows the preferences, which are global.
    crate::app::demo::with_globals(|| {
        let mut dial = dial(560.0);
        let index = dial
            .pieces
            .iter()
            .position(|piece| piece.slice.what == 32)
            .unwrap();
        dial.pieces[index].name = "un nom bien trop long pour cette part".to_string();
        let words = |dial: &Dial<'_, u32, u32>| {
            let labels = dial.labels();
            let label = labels.iter().find(|label| label.piece == index)?;
            Some(
                label
                    .lines
                    .iter()
                    .map(|line| line.text.clone())
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(words(&dial), None, "the long name has no room");
        dial.pieces[index].short = Some("Steam".to_string());
        assert_eq!(words(&dial), Some(vec!["Steam 12\u{a0}Gio".to_string()]));
    });
}
