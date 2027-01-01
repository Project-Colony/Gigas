//! The lines of the dial. They run in the lane, the empty ring between the folders
//! and the band: the line from the part that grew to its sentence on the page, the
//! lines between places that hold the same files, the way of what is ticked to the
//! open bin.

use super::Tie;
use crate::ui::look::mix;
use crate::ui::ring::{self, LANE, OUTERMOST};
use crate::ui::tones::Tones;
use iced::Point;
use iced::widget::canvas::{Frame, LineCap, LineJoin, Path, Stroke};
use std::f32::consts::TAU;

/// Where the line from the chosen part goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leader {
    /// Its end: the edge of the page at the sentence about growth, or the top of the
    /// page when the page is under the dial.
    pub to: Point,
    pub under: bool,
    pub grown: bool,
}

/// A point at `distance` pixels and `angle` from `at`.
pub fn on(at: Point, distance: f32, angle: f32) -> Point {
    Point::new(at.x + distance * angle.sin(), at.y - distance * angle.cos())
}

fn round(color: iced::Color, width: f32) -> Stroke<'static> {
    Stroke {
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default().with_color(color).with_width(width)
    }
}

fn polyline(points: &[Point]) -> Path {
    Path::new(|path| {
        if let Some((first, rest)) = points.split_first() {
            path.move_to(*first);
            for point in rest {
                path.line_to(*point);
            }
        }
    })
}

/// A line over a wider one in the colour of the plate, half seen, so that it stands
/// apart from what it crosses.
fn line(frame: &mut Frame, points: &[Point], color: iced::Color, tones: &Tones, width: f32) {
    let path = polyline(points);
    frame.stroke(
        &path,
        round(tones.plate.scale_alpha(0.55), width * 8.0 / 3.0),
    );
    frame.stroke(&path, round(color, width));
}

fn dot(
    frame: &mut Frame,
    at: Point,
    radius: f32,
    fill: iced::Color,
    ring: iced::Color,
    width: f32,
) {
    let circle = Path::circle(at, radius);
    frame.fill(&circle, fill);
    frame.stroke(
        &circle,
        Stroke::default().with_color(ring).with_width(width),
    );
}

/// The way of the leader: the dot on the part, the points of the line. `part` is the
/// part's place: outer distance in pixels, and the angles it may start from.
pub fn leader_way(
    at: Point,
    unit: f32,
    scale: f32,
    outer: f32,
    (from, to): (f32, f32),
    leader: &Leader,
    keep_off: &[iced::Rectangle],
) -> Vec<Point> {
    let radius = outer - 40.0 * unit;
    let elbow = if leader.under {
        None
    } else {
        Some(Point::new(leader.to.x - 75.0 * scale, leader.to.y))
    };
    // Under the dial, the line leaves level towards the side of the page's end.
    let aim_at = elbow.unwrap_or(Point::new(leader.to.x, at.y));
    let aim = ring::angle_of(aim_at.x - at.x, aim_at.y - at.y);
    let margin = ((to - from) * 0.2).min(0.12);
    let middle = f32::midpoint(from, to);
    let reach = ((to - from) / 2.0 - margin).max(0.0);
    let clamped = middle + ring::turn(middle, aim).clamp(-reach, reach);
    // Nearest to the aim, away from the words written on the part.
    let room = 11.0 * scale;
    let is_clear = |angle: f32| {
        let dot = on(at, radius, angle);
        keep_off.iter().all(|place| {
            let qx = (dot.x - place.center_x()).abs() - place.width / 2.0;
            let qy = (dot.y - place.center_y()).abs() - place.height / 2.0;
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) > room
        })
    };
    let mut angles: Vec<f32> = (0..=24)
        .map(|step| middle - reach + 2.0 * reach * step as f32 / 24.0)
        .collect();
    angles.sort_by(|a, b| {
        ring::turn(*a, aim)
            .abs()
            .total_cmp(&ring::turn(*b, aim).abs())
    });
    let angle = angles
        .into_iter()
        .find(|angle| is_clear(*angle))
        .unwrap_or(clamped);
    let start = on(at, radius, angle);
    let mut points = vec![start];
    // Straight while the way out is ahead; otherwise along the lane first.
    let out = start - at;
    let ahead = aim_at - start;
    let is_ahead =
        out.x * ahead.x + out.y * ahead.y > 0.3 * out.x.hypot(out.y) * ahead.x.hypot(ahead.y);
    if !is_ahead && !leader.under {
        let lane = LANE * unit;
        let turn = ring::turn(angle, aim);
        let steps = (turn.abs() / 0.03).ceil().max(1.0) as u16;
        for step in 0..=steps {
            points.push(on(
                at,
                lane,
                angle + turn * f32::from(step) / f32::from(steps),
            ));
        }
    }
    match elbow {
        Some(elbow) => {
            points.push(elbow);
            points.push(leader.to);
        }
        None => {
            points.push(Point::new(leader.to.x, start.y + 60.0 * scale));
            points.push(leader.to);
        }
    }
    points
}

pub fn draw_leader(frame: &mut Frame, way: &[Point], leader: &Leader, tones: &Tones, scale: f32) {
    let color = if leader.grown {
        tones.growth
    } else {
        mix(tones.soft, tones.plate, 0.2)
    };
    let width = 2.4 * scale;
    line(frame, way, color, tones, width);
    if let Some(start) = way.first() {
        let ring = if tones.dark { tones.lit } else { tones.surface };
        let fill = tones.on(tones.lit);
        dot(frame, *start, 6.4 * scale, fill, ring, width);
    }
}

/// The ways of the lines between places that hold the same files, in pixels.
pub fn tie_way(at: Point, unit: f32, tie: &Tie) -> Vec<Point> {
    ring::lane_way(tie.ends[0], tie.ends[1])
        .into_iter()
        .map(|(x, y)| Point::new(at.x + x * unit, at.y + y * unit))
        .collect()
}

pub fn draw_ties(
    frame: &mut Frame,
    at: Point,
    unit: f32,
    ties: &[Tie],
    hovered: Option<u32>,
    tones: &Tones,
) {
    let has_chosen = ties.iter().any(|tie| tie.chosen);
    let width = 2.4 * unit.max(0.75);
    for tie in ties {
        let is_strong = tie.chosen || hovered == Some(tie.number);
        let way = tie_way(at, unit, tie);
        let color = if is_strong {
            tones.accent
        } else {
            let strength = if has_chosen { 0.3 } else { 0.55 };
            mix(tones.plate, tones.soft, strength)
        };
        if is_strong {
            line(frame, &way, color, tones, width);
        } else {
            frame.stroke(&polyline(&way), round(color, width * 0.5));
        }
        let radius = if is_strong { 7.0 } else { 3.5 } * unit.max(0.6);
        for end in [way[0], way[way.len() - 1]] {
            dot(frame, end, radius, color, tones.plate, width);
        }
    }
}

/// The line under `at`, in pixels of the mock-up from the centre, within 4 of them.
pub fn tie_at(ties: &[Tie], at: (f32, f32)) -> Option<u32> {
    const NEAR: f32 = 4.0;
    let near = ties.iter().map(|tie| {
        let way = ring::lane_way(tie.ends[0], tie.ends[1]);
        (ring::distance_to(&way, at), tie.number)
    });
    near.filter(|(distance, _)| *distance <= NEAR)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, number)| number)
}

/// The way of what is ticked: from each ticked part into the lane, along it to where
/// the bin is, out of the dial and into the open bin. `ticked` are the start and the
/// sweep of the ticked parts. When the bin is in front of one of them, the way leaves
/// from that part, as in go.png.
pub fn bin_way(
    at: Point,
    unit: f32,
    ticked: &[(f32, f32)],
    mouth: Point,
) -> Option<(Vec<Point>, Vec<Point>)> {
    let towards = ring::angle_of(mouth.x - at.x, mouth.y - at.y);
    let exit = ticked
        .iter()
        .find(|(start, sweep)| (towards - start).rem_euclid(TAU) <= *sweep)
        .map_or(towards, |(start, sweep)| start + sweep / 2.0);
    let middles = ticked.iter().map(|(start, sweep)| start + sweep / 2.0);
    let farthest = middles.max_by(|a, b| {
        ring::turn(exit, *a)
            .abs()
            .total_cmp(&ring::turn(exit, *b).abs())
    })?;
    let lane = LANE * unit;
    let end = (OUTERMOST - 14.0) * unit;
    let mut along = vec![on(at, end, farthest)];
    let turn = ring::turn(farthest, exit);
    let steps = (turn.abs() / 0.02).ceil().max(1.0) as u16;
    for step in 0..=steps {
        along.push(on(
            at,
            lane,
            farthest + turn * f32::from(step) / f32::from(steps),
        ));
    }
    // It leaves the dial straight, then falls into the bin.
    let rim = on(at, (crate::ui::ring::BAND.1 + 6.0) * unit, exit);
    let far = on(at, (crate::ui::ring::BAND.1 + 34.0) * unit, exit);
    let mut fall = vec![on(at, end, exit), rim];
    let control = Point::new(mouth.x - 5.0, mouth.y - 48.0 * unit.max(0.6));
    for step in 1..=16 {
        let t = step as f32 / 16.0;
        let u = 1.0 - t;
        let x = u * u * u * rim.x
            + 3.0 * u * u * t * far.x
            + 3.0 * u * t * t * control.x
            + t * t * t * mouth.x;
        let y = u * u * u * rim.y
            + 3.0 * u * u * t * far.y
            + 3.0 * u * t * t * control.y
            + t * t * t * mouth.y;
        fall.push(Point::new(x, y));
    }
    Some((along, fall))
}

pub fn draw_bin_way(
    frame: &mut Frame,
    at: Point,
    unit: f32,
    ticked: &[(f32, f32)],
    mouth: Point,
    tones: &Tones,
) {
    let Some((along, fall)) = bin_way(at, unit, ticked, mouth) else {
        return;
    };
    let middles: Vec<f32> = ticked
        .iter()
        .map(|(start, sweep)| start + sweep / 2.0)
        .collect();
    let color = mix(tones.accent, tones.ground, 0.12);
    let width = 2.4 * unit.max(0.75);
    frame.stroke(
        &polyline(&fall),
        round(tones.ground.scale_alpha(0.55), width * 3.0),
    );
    let end = (OUTERMOST - 14.0) * unit;
    // Each ticked part joins the lane.
    for angle in &middles {
        let spoke = [on(at, end, *angle), on(at, LANE * unit, *angle)];
        frame.stroke(&polyline(&spoke), round(color, width));
    }
    frame.stroke(&polyline(&along), round(color, width));
    frame.stroke(&polyline(&fall), round(color, width));
    let radius = 7.0 * unit.max(0.6);
    for angle in &middles {
        dot(
            frame,
            on(at, end, *angle),
            radius,
            tones.accent,
            tones.plate,
            width,
        );
    }
    // Where the way leaves the dial: a ticked part's own dot when the bin faces it.
    dot(frame, fall[0], radius, tones.accent, tones.plate, width);
    // The head of the arrow, in the bin.
    let head = [
        Point::new(mouth.x - 13.0 * unit, mouth.y - 12.0 * unit),
        mouth,
        Point::new(mouth.x + 9.0 * unit, mouth.y - 16.0 * unit),
    ];
    frame.stroke(&polyline(&head), round(color, width));
}
