//! The band of the disk around the folders: this folder from the top, the rest of
//! what the disk uses, then what is free in the hollow. Its graduation, the cut at
//! what is used and the words written along it.

use super::Centre;
use super::flat::{self, sector};
use super::names::{self, Line, Type};
use crate::ui::look::mix;
use crate::ui::metal::{Paint, Shape};
use crate::ui::ring::{BAND, FREE};
use crate::ui::tones::Tones;
use iced::widget::canvas::{Frame, LineCap, Path, Stroke};
use iced::{Color, Font, Point};
use std::f32::consts::TAU;

/// What the band says about one of its parts: the words along it, and what the
/// centre says while the pointer is on it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Told {
    pub words: String,
    pub centre: Centre,
}

/// The disk, as the band shows it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Band {
    pub total: u64,
    /// The folder on screen, or on a past day the size it had then.
    pub here: u64,
    /// What the disk uses. `None` when nobody knows, on a past day.
    pub used: Option<u64>,
    /// What is ticked to go: it leaves the used part.
    pub soon: u64,
    /// This folder, the rest of the disk, what is free (or, on a past day, that free
    /// space is not known).
    pub parts: [Told; 3],
}

/// A part of the band.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandPart {
    Here,
    Rest,
    Free,
}

impl BandPart {
    pub fn index(self) -> usize {
        match self {
            Self::Here => 0,
            Self::Rest => 1,
            Self::Free => 2,
        }
    }
}

/// Where each part of the band ends, in radians from the top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spans {
    pub here: f32,
    pub used: Option<f32>,
    /// Where what is ticked starts, before the end of what is used.
    pub soon: Option<f32>,
}

impl Band {
    pub fn spans(&self) -> Spans {
        let total = self.total.max(1) as f64;
        let angle = |bytes: u64| ((bytes as f64 / total).clamp(0.0, 1.0) as f32) * TAU;
        let used = self.used.map(|used| used.max(self.here));
        let soon = used
            .filter(|_| self.soon > 0)
            .map(|used| angle(used.saturating_sub(self.soon).max(self.here)));
        Spans {
            here: angle(self.here),
            used: used.map(angle),
            soon,
        }
    }

    /// The part at an angle.
    pub fn part_at(&self, angle: f32) -> Option<BandPart> {
        let spans = self.spans();
        if angle < spans.here {
            return Some(BandPart::Here);
        }
        match spans.used {
            Some(used) if angle < used => Some(BandPart::Rest),
            Some(_) => Some(BandPart::Free),
            None => None,
        }
    }
}

/// Distances of the band in pixels of the window.
fn radii(unit: f32) -> (f32, f32) {
    (BAND.0 * unit, BAND.1 * unit)
}

/// The matter of the band: this folder and the rest of the disk. What is free is the
/// hollow under them.
pub fn shapes(band: &Band, tones: &Tones, unit: f32) -> Vec<(Shape, Color, Paint)> {
    let spans = band.spans();
    let (inner, outer) = radii(unit);
    let mut all = Vec::new();
    let sector = |from: f32, to: f32| {
        Shape::sector(
            inner,
            outer,
            from.to_degrees(),
            to.to_degrees(),
            1.0,
            4.0 * unit,
        )
    };
    if spans.here > 0.0 {
        let paint = Paint {
            brush: 0.8,
            ..Paint::default()
        };
        all.push((sector(0.0, spans.here), tones.here, paint));
    }
    if let Some(used) = spans.used.filter(|used| *used > spans.here) {
        let paint = Paint {
            brush: 0.7,
            ..Paint::default()
        };
        all.push((sector(spans.here, used), tones.rest, paint));
    }
    all
}

/// What is ticked, hatched on the band: the place it will leave. Drawn over the
/// matter, since ticks change without painting it again.
pub fn draw_soon(frame: &mut Frame, at: Point, band: &Band, tones: &Tones, unit: f32) {
    let spans = band.spans();
    let (Some(from), Some(to)) = (spans.soon, spans.used) else {
        return;
    };
    let (inner, outer) = radii(unit);
    let Some(path) = sector(at, (inner, outer), from, to - from, 1.0) else {
        return;
    };
    let face = if tones.dark {
        mix(tones.accent, tones.ground, 0.62)
    } else {
        mix(tones.accent, tones.surface, 0.6)
    };
    flat::fill(frame, &path, face);
    flat::hatch(
        frame,
        at,
        (inner, outer),
        (from, to - from),
        mix(face, tones.well, 0.75),
        9.0 * unit.max(0.6),
    );
    let edge = mix(tones.accent, tones.ground, 0.25);
    frame.stroke(&path, Stroke::default().with_color(edge).with_width(2.0));
}

/// The graduation outside the band, and the cut where what is used ends.
pub fn draw_marks(frame: &mut Frame, at: Point, band: &Band, tones: &Tones, unit: f32) {
    let (_, outer) = (BAND.0 * unit, BAND.1 * unit);
    let gib = (1u64 << 30) as f64;
    let total = band.total as f64 / gib;
    let step = step(total, (BAND.1 + 4.0) * unit);
    let point = |distance: f32, angle: f32| {
        Point::new(at.x + distance * angle.sin(), at.y - distance * angle.cos())
    };
    let width = unit.max(0.6);
    let (mut small, mut large) = (Vec::new(), Vec::new());
    let mut count = 0_u32;
    while f64::from(count) * step < total {
        let angle = (f64::from(count) * step / total) as f32 * TAU;
        let is_large = count.is_multiple_of(10);
        let length = if is_large { 14.0 } else { 9.0 };
        let line = (
            point(outer + 4.0 * unit, angle),
            point(outer + length * unit, angle),
        );
        if is_large {
            large.push(line);
        } else {
            small.push(line);
        }
        count += 1;
    }
    for (lines, color, line_width) in [
        (small, mix(tones.case, tones.ink, 0.42), 1.4),
        (large, mix(tones.case, tones.ink, 0.80), 2.2),
    ] {
        let path = Path::new(|path| {
            for (from, to) in lines {
                path.move_to(from);
                path.line_to(to);
            }
        });
        frame.stroke(
            &path,
            Stroke::default()
                .with_color(color)
                .with_width(line_width * width),
        );
    }
    if let Some(used) = band.spans().used {
        let line = Path::line(point((FREE.0) * unit, used), point((FREE.1) * unit, used));
        let wide = width.max(0.75);
        for (color, line_width) in [(tones.free, 10.0), (tones.ink, 4.0)] {
            let stroke = Stroke {
                line_cap: LineCap::Butt,
                ..Stroke::default()
                    .with_color(color)
                    .with_width(line_width * wide)
            };
            frame.stroke(&line, stroke);
        }
    }
}

/// The step of the graduation, in GiB: 1, 2 or 5 times a power of ten, at most 120
/// strokes a turn and at least 6 pixels apart on a circle of `radius`.
pub fn step(total: f64, radius: f32) -> f64 {
    let least_gap = 6.0 * total / (f64::from(radius) * std::f64::consts::TAU).max(1.0);
    let least = (total / 120.0).max(least_gap).max(1e-6);
    let mut power = 10f64.powi(least.log10().floor() as i32);
    loop {
        for times in [1.0, 2.0, 5.0] {
            let step = times * power;
            if step >= least * 0.999_999 {
                return step;
            }
        }
        power *= 10.0;
    }
}

/// The words along the band.
pub fn words(
    band: &Band,
    tones: &Tones,
    at: Point,
    unit: f32,
    kind: &Type,
    past: bool,
) -> Vec<Line> {
    let spans = band.spans();
    let radius = f32::midpoint(BAND.0, BAND.1) * unit;
    let size = kind.px(18.0, 15.0);
    let margin = 2f32.to_radians();
    let mut all = Vec::new();
    let mut write = |words: &str, middle: f32, from: f32, to: f32, color: Color, font: Font| {
        if words.is_empty() {
            return;
        }
        let letters = names::around(words, at, radius, middle, size, font);
        let angle: f32 = letters.iter().map(|one| one.1).sum::<f32>() / radius;
        if angle + 2.0 * margin > to - from {
            return;
        }
        let middle = middle.clamp(from + angle / 2.0 + margin, to - angle / 2.0 - margin);
        for (letter, advance, at, turn) in names::around(words, at, radius, middle, size, font) {
            if letter.trim().is_empty() {
                continue;
            }
            all.push(Line {
                text: letter,
                at,
                size,
                font,
                color,
                turn,
                hold: names::Hold::Middle,
                struck: false,
                width: advance,
            });
        }
    };
    // "ce dossier" near the top, where the band starts.
    let near_top = if kind.small { 28f32 } else { 27f32 }.to_radians();
    write(
        &band.parts[0].words,
        near_top,
        0.0,
        spans.here,
        tones.on(tones.here),
        kind.bold,
    );
    match spans.used {
        Some(used) => {
            let cut = spans.soon.unwrap_or(used);
            write(
                &band.parts[1].words,
                f32::midpoint(spans.here, cut),
                spans.here,
                cut,
                tones.on(tones.rest),
                kind.medium,
            );
            write(
                &band.parts[2].words,
                f32::midpoint(used, TAU),
                used,
                TAU,
                tones.ink,
                kind.bold,
            );
        }
        None => {
            let color = if past { tones.soft } else { tones.ink };
            // Low on the left, as the mock-up writes it.
            write(
                &band.parts[2].words,
                205f32.to_radians().max(spans.here),
                spans.here,
                TAU,
                color,
                kind.medium,
            );
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;

    #[test]
    fn the_graduation_of_the_mock_up_has_a_stroke_every_ten() {
        assert_eq!(step(930.0, 611.0), 10.0);
        assert_eq!(step(2000.0, 611.0), 20.0);
        assert_eq!(step(465.0, 611.0), 5.0);
        assert!((step(16.0, 611.0) - 0.2).abs() < 1e-9);
        // A small dial holds fewer strokes.
        let small = step(930.0, 120.0);
        assert!(small * 120.0 * std::f64::consts::TAU / 930.0 >= 6.0);
    }

    #[test]
    fn the_band_follows_the_numbers_of_the_disk() {
        let band = Band {
            total: 930 * GIB,
            here: 427 * GIB,
            used: Some(654 * GIB),
            soon: 95 * GIB,
            ..Band::default()
        };
        let spans = band.spans();
        let degrees = |angle: f32| angle.to_degrees();
        assert!((degrees(spans.here) - 427.0 / 930.0 * 360.0).abs() < 0.01);
        assert!((degrees(spans.used.unwrap()) - 654.0 / 930.0 * 360.0).abs() < 0.01);
        assert!((degrees(spans.soon.unwrap()) - 559.0 / 930.0 * 360.0).abs() < 0.01);
        assert_eq!(band.part_at(0.1), Some(BandPart::Here));
        assert_eq!(band.part_at(spans.here + 0.01), Some(BandPart::Rest));
        assert_eq!(
            band.part_at(spans.used.unwrap() + 0.01),
            Some(BandPart::Free)
        );
        let past = Band { used: None, ..band };
        assert_eq!(past.part_at(spans.here + 0.01), None);
        assert_eq!(past.spans().soon, None);
    }
}
