//! The matter of the dial, painted on the processor by the mock-up's formulas, and
//! what it is kept by.

use crate::ui::metal::{self, Paint, Shape, Sheet};
use crate::ui::tones::Tones;
use iced::advanced::image as raster;
use iced::{Color, Point, Rectangle, Size};
use std::hash::{DefaultHasher, Hash, Hasher};

/// One shape of the dial, with its colour and how it is painted.
pub type Part = (Shape, Color, Paint);

/// The shadow of the rim reaches this far beyond it, at most.
pub const MARGIN: f32 = 66.0;

/// The square the picture covers, in pixels of the window.
pub fn area(centre: Point, radius: f32) -> Rectangle {
    let side = radius + MARGIN;
    Rectangle::new(
        Point::new(centre.x - side, centre.y - side),
        Size::new(2.0 * side, 2.0 * side),
    )
}

/// What the picture depends on: every shape and colour, the place of the dial, the
/// scale of the screen. Never what the parts stand for: after a new reading the same
/// dial is the same picture.
pub fn key(tones: &Tones, centre: Point, radius: f32, scale: f32, parts: &[Part]) -> u64 {
    let mut hasher = DefaultHasher::new();
    (
        metal::Kind::Dial,
        tones.key(),
        [centre.x, centre.y, radius, scale].map(metal::quarter),
    )
        .hash(&mut hasher);
    for (shape, colour, paint) in parts {
        hash_shape(shape, &mut hasher);
        metal::hashed_colour(*colour).hash(&mut hasher);
        metal::hashed_paint(paint).hash(&mut hasher);
    }
    hasher.finish()
}

fn hash_shape(shape: &Shape, hasher: &mut DefaultHasher) {
    // A hundredth of a pixel or of a degree.
    let fine = |value: f32| (value * 100.0).round() as i32;
    match shape {
        Shape::Sector {
            r0,
            r1,
            a0,
            a1,
            gap,
            corner,
        } => (0_u8, [*r0, *r1, *a0, *a1, *gap, *corner].map(fine)).hash(hasher),
        Shape::Box {
            x,
            y,
            width,
            height,
            corner,
        } => (1_u8, [*x, *y, *width, *height, *corner].map(fine)).hash(hasher),
        Shape::Disc { radius } => (2_u8, fine(*radius)).hash(hasher),
        Shape::Meet(one, two) => {
            3_u8.hash(hasher);
            hash_shape(one, hasher);
            hash_shape(two, hasher);
        }
    }
}

/// The picture of `parts` when it is painted; otherwise it starts to be painted away
/// from the window and `None` says to draw flat meanwhile.
pub fn picture_later(
    tones: Tones,
    centre: Point,
    radius: f32,
    scale: f32,
    parts: &[Part],
) -> Option<(raster::Handle, Rectangle)> {
    let area = area(centre, radius);
    let key = key(&tones, centre, radius, scale, parts);
    let parts = parts.to_vec();
    let handle = metal::picture_later(key, move || paint(tones, centre, radius, scale, &parts))?;
    Some((handle, area))
}

pub fn paint(tones: Tones, centre: Point, radius: f32, scale: f32, parts: &[Part]) -> Sheet {
    let mut sheet = Sheet::new(tones, false, area(centre, radius), centre, scale);
    sheet.paint_all(parts);
    sheet
}
