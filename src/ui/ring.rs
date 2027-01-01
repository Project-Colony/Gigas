//! The geometry of the dial: which part goes where, and what is under a point.
//! Angles are in radians, clockwise from the top, where the first part starts.

use std::f32::consts::{PI, TAU};

/// Distances from the centre in pixels of the cadran's mock-up, whose rim is 624 from
/// the centre: the sunk well in the middle, the two rings of folders, the empty lane
/// where lines run, the plate, the band of the disk in its hollow, and the rim.
pub const CENTRE: f32 = 188.0;
pub const RINGS: [(f32, f32); 2] = [(202.0, 378.0), (384.0, 540.0)];
/// Where the folders end.
pub const OUTERMOST: f32 = 540.0;
pub const LANE: f32 = 556.0;
pub const PLATE: f32 = 569.0;
pub const BAND: (f32, f32) = (573.0, 607.0);
pub const FREE: (f32, f32) = (570.0, 610.0);
pub const CASE: f32 = 624.0;

/// Thinner parts are hard to point at: they go together. `unit` is the size of the
/// design's pixel: a small dial has fewer parts.
pub fn thinnest(unit: f32) -> f32 {
    const ANGLE: f32 = 1.5 * PI / 180.0;
    /// Of the screen, on the outer edge of the second ring.
    const PIXELS: f32 = 6.0;
    ANGLE.max(PIXELS / (RINGS[1].1 * unit.max(0.1)))
}

/// A part of the circle.
#[derive(Debug, Clone, PartialEq)]
pub struct Slice<What> {
    pub what: What,
    /// 0 for the folders of the centre, 1 for what they hold.
    pub ring: usize,
    /// The slice of the first ring that this one belongs to.
    pub parent: Option<usize>,
    pub start: f32,
    pub sweep: f32,
    /// Its place among its neighbours, the largest being 0.
    pub rank: usize,
    /// A part of the first ring with nothing drawn inside: it crosses both rings.
    pub alone: bool,
}

impl<What> Slice<What> {
    pub fn middle(&self) -> f32 {
        self.start + self.sweep / 2.0
    }
}

/// What a ring is made of.
pub struct Part<What> {
    pub what: What,
    pub size: u64,
    /// Its own parts, largest first.
    pub inside: Vec<(What, u64)>,
}

/// Lays out `parts`, in their order, over a circle worth `total`, without those
/// that are thinner than `thinnest`. Returns the slices, the first ring first, and
/// what the thin parts are worth together.
pub fn lay_out<What>(
    parts: impl IntoIterator<Item = Part<What>>,
    total: u64,
    thinnest: f32,
) -> (Vec<Slice<What>>, u64) {
    let angle = |size: u64| {
        if total == 0 {
            0.0
        } else {
            (size as f64 / total as f64) as f32 * TAU
        }
    };
    let mut first = Vec::new();
    let mut second = Vec::new();
    let mut start = 0.0;
    let mut left = total;
    for (rank, part) in parts.into_iter().enumerate() {
        let sweep = angle(part.size);
        if sweep < thinnest {
            continue;
        }
        let mut inner = start;
        for (inner_rank, (what, size)) in part.inside.into_iter().enumerate() {
            let sweep = angle(size);
            if sweep < thinnest {
                continue;
            }
            second.push(Slice {
                what,
                ring: 1,
                parent: Some(first.len()),
                start: inner,
                sweep,
                rank: inner_rank,
                alone: false,
            });
            inner += sweep;
        }
        first.push(Slice {
            what: part.what,
            ring: 0,
            parent: None,
            start,
            sweep,
            rank,
            alone: inner == start,
        });
        start += sweep;
        left = left.saturating_sub(part.size);
    }
    first.append(&mut second);
    (first, left)
}

/// Where a part of the circle that is not a slice starts, and how far it goes.
pub type Arc = (f32, f32);

/// The space that the slices of the first ring leave: what is too thin, then what is
/// `hidden`, an angle. Each only when it can be seen, and nothing without a slice.
pub fn rest<'a, What: 'a>(
    slices: impl Iterator<Item = &'a Slice<What>>,
    hidden: f32,
) -> (Option<Arc>, Option<Arc>) {
    let end = slices
        .filter(|slice| slice.ring == 0)
        .map(|slice| slice.start + slice.sweep)
        .reduce(f32::max);
    let Some(end) = end else {
        return (None, None);
    };
    let is_seen = |(_, sweep): &Arc| *sweep >= LEAST_REST;
    let small = (end, (TAU - end - hidden).max(0.0));
    let hidden = (end + small.1, TAU - end - small.1);
    (
        Some(small).filter(is_seen),
        Some(hidden).filter(|arc| is_seen(arc) && arc.1 > 0.0),
    )
}

/// The rest is one arc, whatever the size of the circle.
const LEAST_REST: f32 = 1.5 * PI / 180.0;

/// The inner and outer distance of a slice.
pub fn band<What>(slice: &Slice<What>) -> (f32, f32) {
    if slice.alone {
        (RINGS[0].0, RINGS[1].1)
    } else {
        RINGS[slice.ring.min(1)]
    }
}

/// The band of a ring that slides: 1 is the second ring, 0 the first, and
/// what is beyond each side is thin.
pub fn sliding_band(ring: f32) -> (f32, f32) {
    const STEPS: [(f32, f32); 4] = [
        (CENTRE, CENTRE),
        RINGS[0],
        RINGS[1],
        (OUTERMOST, OUTERMOST + 6.0),
    ];
    let place = (ring + 1.0).clamp(0.0, 3.0);
    let below = place.floor() as usize;
    let above = (below + 1).min(3);
    let part = place - below as f32;
    let blend = |a: f32, b: f32| a + (b - a) * part;
    (
        blend(STEPS[below].0, STEPS[above].0),
        blend(STEPS[below].1, STEPS[above].1),
    )
}

/// The direction of `angle` on the screen, as (x, y).
pub fn direction(angle: f32) -> (f32, f32) {
    let (sin, cos) = angle.sin_cos();
    (sin, -cos)
}

/// The angle of a point from the centre, between 0 and a whole turn.
pub fn angle_of(x: f32, y: f32) -> f32 {
    x.atan2(-y).rem_euclid(TAU)
}

/// The shortest way from one angle to another, negative when it goes back.
pub fn turn(from: f32, to: f32) -> f32 {
    let turn = (to - from).rem_euclid(TAU);
    if turn > PI { turn - TAU } else { turn }
}

/// The slice at a distance and an angle from the centre. The gaps belong to
/// the slice before them, so that a thin one is easier to point at.
pub fn hit<'a, What: 'a>(
    mut slices: impl Iterator<Item = &'a Slice<What>>,
    distance: f32,
    angle: f32,
) -> Option<usize> {
    if !(CENTRE..=OUTERMOST).contains(&distance) {
        return None;
    }
    let middle = f32::midpoint(RINGS[0].1, RINGS[1].0);
    slices.position(|slice| {
        let is_in = match (slice.alone, slice.ring) {
            (true, _) => true,
            (false, 0) => distance <= middle,
            _ => distance > middle,
        };
        is_in && (slice.start..slice.start + slice.sweep).contains(&angle)
    })
}

/// The way of a line in the lane, from a part at one angle to a part at another, as
/// points from the centre: out of the first part, along the lane the short way, and
/// into the other.
pub fn lane_way(from: f32, to: f32) -> Vec<(f32, f32)> {
    /// Where the line leaves a part, inside its outer edge.
    const END: f32 = OUTERMOST - 12.0;
    let turn = turn(from, to);
    let steps = (turn.abs() / 0.02).ceil().max(1.0) as u16;
    let at = |distance: f32, angle: f32| {
        let (x, y) = direction(angle);
        (x * distance, y * distance)
    };
    let mut points = vec![at(END, from)];
    for step in 0..=steps {
        points.push(at(LANE, from + turn * f32::from(step) / f32::from(steps)));
    }
    points.push(at(END, to));
    points
}

/// How far a point is from a line made of points.
pub fn distance_to(line: &[(f32, f32)], (x, y): (f32, f32)) -> f32 {
    let to_part = |part: &[(f32, f32)]| {
        let ((ax, ay), (bx, by)) = (part[0], part[1]);
        let (dx, dy) = (bx - ax, by - ay);
        let length = dx * dx + dy * dy;
        let along = if length > 0.0 {
            (((x - ax) * dx + (y - ay) * dy) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (x - ax - along * dx).hypot(y - ay - along * dy)
    };
    line.windows(2).map(to_part).fold(f32::INFINITY, f32::min)
}

/// Where a slice comes from when the circle opens on one of its parts, or
/// closes on the folder above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Move {
    /// The part at this place fills the circle.
    Into { start: f32, sweep: f32 },
    /// The circle becomes the part at this place.
    OutOf { start: f32, sweep: f32 },
}

impl Move {
    /// The range of a slice before the move ended, `done` going from 0 to 1.
    pub fn place(self, start: f32, sweep: f32, done: f32) -> (f32, f32) {
        let end = start + sweep;
        let from = |angle: f32| match self {
            Self::Into { start, sweep } => start + angle / TAU * sweep,
            Self::OutOf { start, sweep } => {
                ((angle - start) / sweep.max(0.001)).clamp(0.0, 1.0) * TAU
            }
        };
        let blend = |angle: f32| from(angle) + (angle - from(angle)) * done;
        (blend(start), blend(end) - blend(start))
    }

    /// How many rings too far the slices are at the start.
    pub fn rings(self) -> f32 {
        match self {
            Self::Into { .. } => 1.0,
            Self::OutOf { .. } => -1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THIN: f32 = LEAST_REST;

    fn part(what: u32, size: u64, inside: &[(u32, u64)]) -> Part<u32> {
        Part {
            what,
            size,
            inside: inside.to_vec(),
        }
    }

    #[test]
    fn the_slices_and_the_rest_fill_the_circle() {
        let parts = [
            part(1, 500, &[(11, 300), (12, 150)]),
            part(2, 300, &[]),
            part(3, 3, &[]),
            part(4, 2, &[]),
        ];
        let (slices, left) = lay_out(parts, 1000, THIN);

        assert_eq!(
            slices.iter().map(|slice| slice.what).collect::<Vec<_>>(),
            [1, 2, 11, 12],
            "the thin ones are left out"
        );
        assert_eq!(left, 200);
        let (small, hidden) = rest(slices.iter(), 0.0);
        assert_eq!(hidden, None);
        let (start, sweep) = small.unwrap();
        let first: f32 = slices[..2].iter().map(|slice| slice.sweep).sum();
        assert!((first - start).abs() < 1e-5 && (start + sweep - TAU).abs() < 1e-5);
        assert_eq!((slices[2].parent, slices[2].start), (Some(0), 0.0));
        assert!((slices[3].start - slices[2].sweep).abs() < 1e-5);
    }

    #[test]
    fn a_line_goes_from_one_part_to_the_other_along_the_lane() {
        let far = |(x, y): &(f32, f32)| x.hypot(*y);
        let line = lane_way(0.5, 3.4);
        for (point, angle) in [(line[0], 0.5), (line[line.len() - 1], 3.4)] {
            assert!((angle_of(point.0, point.1) - angle).abs() < 0.001);
            // Inside the outer edge of the second ring.
            assert!((RINGS[1].0..RINGS[1].1).contains(&far(&point)));
        }
        // Between the ends, the line stays in the lane, where no part is drawn.
        for point in &line[1..line.len() - 1] {
            assert!((far(point) - LANE).abs() < 0.01);
            assert!(distance_to(&line, *point) < 0.01);
        }
        assert!(OUTERMOST < LANE && LANE < PLATE);
        // The short way round.
        let middle = |line: &[(f32, f32)]| {
            let (x, y) = line[line.len() / 2];
            angle_of(x, y)
        };
        assert!((0.5..3.4).contains(&middle(&line)));
        let across_the_top = middle(&lane_way(0.2, 5.9));
        assert!(!(0.2..5.9).contains(&across_the_top));
    }

    /// The radii of the mock-up, whose rim is at 624.
    #[test]
    fn the_rings_keep_the_proportions_of_the_mock_up() {
        let ratio = |value: f32| value / CASE;
        for (value, expected) in [
            (CENTRE, 188.0),
            (RINGS[0].0, 202.0),
            (RINGS[0].1, 378.0),
            (RINGS[1].0, 384.0),
            (RINGS[1].1, 540.0),
            (LANE, 556.0),
            (PLATE, 569.0),
            (BAND.0, 573.0),
            (BAND.1, 607.0),
            (FREE.0, 570.0),
            (FREE.1, 610.0),
        ] {
            assert!((ratio(value) - expected / 624.0).abs() < 1e-6, "{value}");
        }
        // Each one inside the next, with the gaps of the mock-up.
        let order = [
            CENTRE, RINGS[0].0, RINGS[0].1, RINGS[1].0, RINGS[1].1, LANE, PLATE, BAND.0,
        ];
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(FREE.0 < BAND.0 && BAND.1 < FREE.1 && FREE.1 < CASE);
        assert_eq!(RINGS[1].0 - RINGS[0].1, 6.0, "the joint between the rings");
    }

    /// The past is drawn in the order of today, where a thin part can come first.
    #[test]
    fn parts_in_another_order_keep_their_own_second_ring() {
        let parts = [
            part(1, 1, &[(11, 1)]),
            part(2, 300, &[(21, 1), (22, 200)]),
            part(3, 600, &[(31, 600)]),
        ];
        let (slices, left) = lay_out(parts, 1000, THIN);
        let told: Vec<_> = slices.iter().map(|one| (one.what, one.parent)).collect();
        assert_eq!(told, [(2, None), (3, None), (22, Some(0)), (31, Some(1))]);
        assert_eq!((left, slices[3].start), (100, slices[1].start));
    }

    #[test]
    fn an_empty_folder_and_a_single_child_are_laid_out() {
        assert_eq!(lay_out::<u32>([], 0, THIN), (Vec::new(), 0));
        let (slices, left) = lay_out([part(1, 10, &[(2, 10)])], 10, THIN);
        assert_eq!((slices.len(), left), (2, 0));
        assert_eq!(rest(slices.iter(), 0.0), (None, None));
    }

    /// Every slice is found in the middle of what is drawn of it.
    #[test]
    fn what_is_under_the_pointer_is_what_is_drawn_there() {
        let parts = [
            part(1, 400, &[(11, 200), (12, 200)]),
            part(2, 350, &[(21, 100)]),
            part(3, 200, &[]),
        ];
        let (slices, _) = lay_out(parts, 1000, THIN);
        for (index, slice) in slices.iter().enumerate() {
            let (inner, outer) = band(slice);
            let distance = f32::midpoint(inner, outer);
            let (x, y) = direction(slice.middle());
            let angle = angle_of(x * distance, y * distance);
            assert_eq!(hit(slices.iter(), distance, angle), Some(index));
        }
        assert_eq!(
            hit(slices.iter(), 20.0, 1.0),
            None,
            "the centre is not a slice"
        );
        assert_eq!(hit(slices.iter(), 600.0, 1.0), None);
        let (x, y) = direction(0.0);
        assert!(x.abs() < 1e-6 && y < 0.0, "the first one starts at the top");
        // A part with nothing inside crosses both rings.
        let alone = slices.iter().position(|slice| slice.what == 3).unwrap();
        assert!(slices[alone].alone && !slices[0].alone);
        let (x, y) = direction(slices[alone].middle());
        let outer = angle_of(x * 500.0, y * 500.0);
        assert_eq!(hit(slices.iter(), 500.0, outer), Some(alone));
        assert_eq!(band(&slices[alone]), (RINGS[0].0, RINGS[1].1));
    }

    #[test]
    fn a_move_starts_at_the_part_and_ends_in_place() {
        let into = Move::Into {
            start: 1.0,
            sweep: 0.5,
        };
        let (start, sweep) = into.place(0.0, TAU, 0.0);
        assert!((start - 1.0).abs() < 1e-5 && (sweep - 0.5).abs() < 1e-5);
        let out = Move::OutOf {
            start: 1.0,
            sweep: 0.5,
        };
        let (start, sweep) = out.place(1.0, 0.5, 0.0);
        assert!(start.abs() < 1e-5 && (sweep - TAU).abs() < 1e-5);
        for one in [into, out] {
            let (start, sweep) = one.place(2.0, 0.7, 1.0);
            assert!((start - 2.0).abs() < 1e-5 && (sweep - 0.7).abs() < 1e-5);
        }
        assert!((turn(0.1, TAU - 0.1) + 0.2).abs() < 1e-5);
    }

    #[test]
    fn a_small_circle_has_fewer_parts_and_a_hidden_part_comes_last() {
        assert!((thinnest(1.0).to_degrees() - 1.5).abs() < 0.1);
        assert!((thinnest(4.0).to_degrees() - 1.5).abs() < 1e-3);
        assert!(thinnest(0.3) * 540.0 * 0.3 >= 5.99, "six pixels");

        // 60% drawn, 10% too thin, 30% that nobody saw.
        let (slices, left) = lay_out([part(1, 600, &[])], 1000, THIN);
        assert_eq!(left, 400);
        let (small, hidden) = rest(slices.iter(), 0.3 * TAU);
        let (small, hidden) = (small.unwrap(), hidden.unwrap());
        assert!((small.0 - 0.6 * TAU).abs() < 1e-4 && (small.1 - 0.1 * TAU).abs() < 1e-4);
        assert!((hidden.0 - 0.7 * TAU).abs() < 1e-4 && (hidden.0 + hidden.1 - TAU).abs() < 1e-4);
        let (small, hidden) = rest(slices.iter(), 0.399 * TAU);
        assert_eq!(small, None, "too thin even together");
        assert!((hidden.unwrap().0 + hidden.unwrap().1 - TAU).abs() < 1e-4);
    }

    /// Whatever the sizes, the slices are in order, inside of the circle, and as
    /// thick as they have to be.
    #[test]
    fn any_folder_gives_a_circle_that_holds_together() {
        let mut dice = 88_172_645_463_325_252_u64;
        let mut roll = |sides: u64| {
            dice ^= dice << 13;
            dice ^= dice >> 7;
            dice ^= dice << 17;
            dice % sides
        };
        for round in 0..200 {
            let mut parts: Vec<_> = (0..roll(60))
                .map(|what| {
                    let most = 1 << (roll(40) + 1);
                    let size = roll(most);
                    let first = roll(size + 1);
                    part(
                        what as u32,
                        size,
                        &[(1000, first), (1001, (size - first) / 2)],
                    )
                })
                .collect();
            parts.sort_by_key(|part| std::cmp::Reverse(part.size));
            let total: u64 = parts.iter().map(|part| part.size).sum::<u64>() + roll(1000);
            let thin = thinnest(0.5 + roll(100) as f32 / 50.0);
            let (slices, left) = lay_out(parts, total, thin);
            let firsts: Vec<_> = slices.iter().filter(|slice| slice.ring == 0).collect();
            let mut end = 0.0;
            for slice in &firsts {
                assert!((slice.start - end).abs() < 1e-3, "round {round}: no hole");
                assert!(slice.sweep >= thin);
                end = slice.start + slice.sweep;
            }
            let left = (left as f64 / total.max(1) as f64) as f32 * TAU;
            assert!(
                total == 0 || (end + left - TAU).abs() < 1e-3,
                "round {round}"
            );
            for (index, slice) in slices.iter().enumerate() {
                if let Some(parent) = slice.parent {
                    let parent = &slices[parent];
                    let inside = parent.start - 1e-3..=parent.start + parent.sweep + 1e-3;
                    assert!(inside.contains(&slice.start));
                    assert!(
                        inside.contains(&(slice.start + slice.sweep)),
                        "round {round}"
                    );
                }
                let (inner, outer) = band(slice);
                let found = hit(slices.iter(), f32::midpoint(inner, outer), slice.middle());
                assert_eq!(found, Some(index), "round {round}");
            }
        }
    }
}
