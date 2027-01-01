//! The flat drawing of the dial: the same shapes as its matter, as paths with flat
//! fills and a thin light edge (kit.py `FLAT`). It is what shows while something
//! moves, before the matter is painted, and in high contrast with ink edges.

use crate::ui::look::mix;
use crate::ui::metal::{Paint, Shape};
use crate::ui::tones::Tones;
use iced::widget::canvas::{self, Frame, Path, Stroke};
use iced::{Color, Point, Size};
use std::f32::consts::TAU;

/// A ring sector as a path, `inner` and `outer` in pixels of the window, with joints
/// `gap` pixels from its angles on each side, parallel as in the matter. `None`
/// when nothing is left between the joints.
pub fn sector(
    at: Point,
    (inner, outer): (f32, f32),
    start: f32,
    sweep: f32,
    gap: f32,
) -> Option<Path> {
    const STEP: f32 = 0.02;
    if outer - inner < 0.5 || sweep <= 0.0 {
        return None;
    }
    let point = |distance: f32, angle: f32| {
        Point::new(at.x + distance * angle.sin(), at.y - distance * angle.cos())
    };
    if sweep >= TAU - 0.001 {
        // Two circles: a line would show where the ends of an arc touch.
        return Some(Path::new(|path| {
            path.circle(at, outer);
            path.circle(at, inner);
        }));
    }
    // Where the two joints meet, nothing is left.
    let meet = gap
        / (sweep / 2.0)
            .min(std::f32::consts::FRAC_PI_2)
            .sin()
            .max(1e-4);
    let inner = inner.max(meet + 0.5);
    if inner >= outer {
        return None;
    }
    let off = |distance: f32| (gap / distance).min(1.0).asin();
    let along = |distance: f32| {
        let (from, to) = (start + off(distance), start + sweep - off(distance));
        let steps = ((to - from).abs() / STEP).ceil().max(1.0) as u16;
        (0..=steps)
            .map(move |step| from + (to - from) * f32::from(step) / f32::from(steps))
            .map(move |angle| point(distance, angle))
    };
    let points: Vec<Point> = along(outer)
        .chain(along(inner).collect::<Vec<_>>().into_iter().rev())
        .collect();
    Some(Path::new(|path| {
        for (index, one) in points.iter().enumerate() {
            if index == 0 {
                path.move_to(*one);
            } else {
                path.line_to(*one);
            }
        }
        path.close();
    }))
}

/// Fills a shape of [`sector`]. What is inside both circles of a whole ring is left
/// out.
pub fn fill(frame: &mut Frame, path: &Path, color: Color) {
    let fill = canvas::Fill {
        rule: canvas::fill::Rule::EvenOdd,
        ..canvas::Fill::from(color)
    };
    frame.fill(path, fill);
}

/// Slanted lines from one edge of a sector to the other, `step` pixels apart.
pub fn hatch(
    frame: &mut Frame,
    at: Point,
    (inner, outer): (f32, f32),
    (start, sweep): (f32, f32),
    color: Color,
    step: f32,
) {
    let middle = f32::midpoint(inner, outer).max(1.0);
    let (step, slant) = (step / middle, (outer - inner) / middle);
    let edge = 2.0 / middle;
    let (first, last) = (start + edge, start + sweep - edge);
    let point = |distance: f32, angle: f32| {
        Point::new(at.x + distance * angle.sin(), at.y - distance * angle.cos())
    };
    let lines = Path::new(|path| {
        let mut angle = first - slant;
        while angle < last {
            let from = ((first - angle) / slant).clamp(0.0, 1.0);
            let to = ((last - angle) / slant).clamp(0.0, 1.0);
            if to > from {
                let at = |part: f32| point(inner + (outer - inner) * part, angle + slant * part);
                path.move_to(at(from));
                path.line_to(at(to));
            }
            angle += step;
        }
    });
    frame.stroke(
        &lines,
        Stroke::default()
            .with_color(color)
            .with_width((step * middle / 7.0).max(1.0)),
    );
}

/// The path of a shape of the matter, around `at`.
pub fn path_of(shape: &Shape, at: Point) -> Option<Path> {
    match *shape {
        Shape::Sector {
            r0,
            r1,
            a0,
            a1,
            gap,
            ..
        } => sector(at, (r0, r1), a0.to_radians(), (a1 - a0).to_radians(), gap),
        Shape::Disc { radius } => Some(Path::circle(at, radius)),
        Shape::Box {
            x,
            y,
            width,
            height,
            corner,
        } => Some(Path::rounded_rectangle(
            Point::new(x, y),
            Size::new(width, height),
            iced::border::radius(corner),
        )),
        Shape::Meet(_, ref two) => path_of(two, at),
    }
}

/// Draws a shape of the matter flat: its colour, the new part of what has grown, its
/// stripes and its edge.
pub fn draw(
    frame: &mut Frame,
    at: Point,
    tones: &Tones,
    (shape, colour, paint): &(Shape, Color, Paint),
) {
    let Some(path) = path_of(shape, at) else {
        return;
    };
    fill(frame, &path, *colour);
    if let (
        Some((g0, g1, lit, soft)),
        Shape::Sector {
            r0,
            r1,
            a0,
            a1,
            gap,
            ..
        },
    ) = (paint.second, shape)
    {
        let (g0, g1) = (g0.max(*a0), g1.min(*a1));
        if g1 > g0 {
            let middle = f32::midpoint(*r0, *r1).max(1.0);
            // The soft edge of the matter, in a few steps, or one hard edge.
            let steps = if tones.strong { 1 } else { 5 };
            let soft = (soft / middle).to_degrees();
            for step in 0..steps {
                let part = (step + 1) as f32 / steps as f32;
                let from = if steps == 1 {
                    g0
                } else {
                    g0 - soft / 2.0 + soft * step as f32 / steps as f32
                };
                let from = from.max(*a0);
                if let Some(lit_path) = sector(
                    at,
                    (*r0, *r1),
                    from.to_radians(),
                    (g1 - from).to_radians(),
                    *gap,
                ) {
                    let color = if steps == 1 {
                        lit
                    } else {
                        mix(*colour, lit, part)
                    };
                    fill(frame, &lit_path, color);
                }
            }
            if tones.strong {
                let (inner, outer) = (*r0, *r1);
                let angle = g0.to_radians();
                let point = |distance: f32| {
                    Point::new(at.x + distance * angle.sin(), at.y - distance * angle.cos())
                };
                let line = Path::line(point(inner), point(outer));
                frame.stroke(
                    &line,
                    Stroke::default().with_color(tones.ink).with_width(2.0),
                );
            }
        }
    }
    if let (Some((stripe, period, strength)), Shape::Sector { r0, r1, a0, a1, .. }) =
        (paint.hatch, shape)
    {
        hatch(
            frame,
            at,
            (*r0, *r1),
            (a0.to_radians(), (a1 - a0).to_radians()),
            mix(*colour, stripe, strength),
            period,
        );
    }
    let (edge, width) = match paint.line {
        Some(line) => (line, paint.line_width),
        None if tones.strong => (tones.ink, 2.0),
        None => (mix(*colour, tones.ink, 0.16), 1.2),
    };
    frame.stroke(&path, Stroke::default().with_color(edge).with_width(width));
}
