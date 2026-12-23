//! The geometry of the circle: which part goes where, and what is under a
//! point. Angles are in radians, clockwise, from where the first part starts.

use std::f32::consts::{PI, TAU};

/// Distances from the centre in the design, in pixels for a window of 1160 by
/// 560. The space between two of them is the gap that the design shows.
pub const CENTRE: f32 = 98.0;
const RINGS: [(f32, f32); 2] = [(104.0, 176.0), (181.0, 222.0)];
/// How far the chosen part goes.
pub const OUTERMOST: f32 = 250.0;
/// A part of the first ring that holds nothing in the second one.
const CHOSEN_ALONE: f32 = 196.0;

/// The first part starts a little before the top.
const FIRST: f32 = -20.0 * PI / 180.0;
/// Thinner parts are hard to point at: they go together.
const THINNEST: f32 = 1.5 * PI / 180.0;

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

/// Lays out `parts`, in their order, over a circle worth `total`. Returns the
/// slices, the first ring first, and what the thin parts are worth together.
pub fn lay_out<What>(
    parts: impl IntoIterator<Item = Part<What>>,
    total: u64,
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
        if sweep < THINNEST {
            continue;
        }
        let mut inner = start;
        for (inner_rank, (what, size)) in part.inside.into_iter().enumerate() {
            let sweep = angle(size);
            if sweep < THINNEST {
                continue;
            }
            second.push(Slice {
                what,
                ring: 1,
                parent: Some(first.len()),
                start: inner,
                sweep,
                rank: inner_rank,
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
        });
        start += sweep;
        left = left.saturating_sub(part.size);
    }
    first.append(&mut second);
    (first, left)
}

/// The space that the slices of the first ring leave, when it can be seen.
/// `None` without any slice.
pub fn rest<'a, What: 'a>(slices: impl Iterator<Item = &'a Slice<What>>) -> Option<(f32, f32)> {
    let end = slices
        .filter(|slice| slice.ring == 0)
        .map(|slice| slice.start + slice.sweep)
        .reduce(f32::max)?;
    (TAU - end >= THINNEST).then_some((end, TAU - end))
}

/// The inner and outer distance of a slice.
pub fn band<What>(slice: &Slice<What>, chosen: bool, has_outer: bool) -> (f32, f32) {
    let (inner, outer) = RINGS[slice.ring];
    match (chosen, slice.ring, has_outer) {
        (true, 1, _) => (inner, OUTERMOST),
        (true, _, false) => (inner, CHOSEN_ALONE),
        _ => (inner, outer),
    }
}

/// The band of a ring that slides: 1 is the second ring, 0 the first, and
/// what is beyond each side is thin.
pub fn sliding_band(ring: f32) -> (f32, f32) {
    const STEPS: [(f32, f32); 4] = [(CENTRE, CENTRE), RINGS[0], RINGS[1], (222.0, 226.0)];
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
    let (sin, cos) = (angle + FIRST).sin_cos();
    (sin, -cos)
}

/// The angle of a point from the centre, between 0 and a whole turn.
pub fn angle_of(x: f32, y: f32) -> f32 {
    (x.atan2(-y) - FIRST).rem_euclid(TAU)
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
    let middle = f32::midpoint(RINGS[0].1, RINGS[1].0);
    let ring = if distance < CENTRE || distance > OUTERMOST {
        return None;
    } else {
        usize::from(distance > middle)
    };
    slices.position(|slice| {
        slice.ring == ring && (slice.start..slice.start + slice.sweep).contains(&angle)
    })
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
        let (slices, left) = lay_out(parts, 1000);

        assert_eq!(
            slices.iter().map(|slice| slice.what).collect::<Vec<_>>(),
            [1, 2, 11, 12],
            "the thin ones are left out"
        );
        assert_eq!(left, 200);
        let (start, sweep) = rest(slices.iter()).unwrap();
        let first: f32 = slices[..2].iter().map(|slice| slice.sweep).sum();
        assert!((first - start).abs() < 1e-5 && (start + sweep - TAU).abs() < 1e-5);
        assert_eq!((slices[2].parent, slices[2].start), (Some(0), 0.0));
        assert!((slices[3].start - slices[2].sweep).abs() < 1e-5);
    }

    /// The past is drawn in the order of today, where a thin part can come first.
    #[test]
    fn parts_in_another_order_keep_their_own_second_ring() {
        let parts = [
            part(1, 1, &[(11, 1)]),
            part(2, 300, &[(21, 1), (22, 200)]),
            part(3, 600, &[(31, 600)]),
        ];
        let (slices, left) = lay_out(parts, 1000);
        let told: Vec<_> = slices.iter().map(|one| (one.what, one.parent)).collect();
        assert_eq!(told, [(2, None), (3, None), (22, Some(0)), (31, Some(1))]);
        assert_eq!((left, slices[3].start), (100, slices[1].start));
    }

    #[test]
    fn an_empty_folder_and_a_single_child_are_laid_out() {
        assert_eq!(lay_out::<u32>([], 0), (Vec::new(), 0));
        let (slices, left) = lay_out([part(1, 10, &[(2, 10)])], 10);
        assert_eq!((slices.len(), left), (2, 0));
        assert_eq!(rest(slices.iter()), None);
    }

    /// Every slice is found in the middle of what is drawn of it.
    #[test]
    fn what_is_under_the_pointer_is_what_is_drawn_there() {
        let parts = [
            part(1, 400, &[(11, 200), (12, 200)]),
            part(2, 350, &[(21, 100)]),
            part(3, 200, &[]),
        ];
        let (slices, _) = lay_out(parts, 1000);
        for (index, slice) in slices.iter().enumerate() {
            let (inner, outer) = band(slice, false, true);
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
        assert_eq!(hit(slices.iter(), 300.0, 1.0), None);
        let (x, y) = direction(0.0);
        assert!(x < 0.0 && y < 0.0, "the first one starts left of the top");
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
}
