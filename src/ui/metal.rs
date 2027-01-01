//! The matter of the cadran, painted on the processor: the formulas of the mock-up's
//! painter (kit.py `Metal` and `bin_`), so that the light is the same. A shape is a
//! distance, negative inside. Each pixel gets a shadow from the same distance shifted
//! down, turned-metal light in two opposite fans, a fine grain, a bevel from the slope
//! of the distance, and a coverage from the distance itself.
//!
//! The same picture is shown by the graphics card and by the software renderer, and
//! the tests see it. Pictures are kept by what they depend on (size, colours, state,
//! scale of the screen) and painted again only when one of them changes.

use super::look::mix;
use super::tones::Tones;
use iced::advanced::image::{self as raster, Renderer as _};
use iced::{Color, Point, Rectangle, Renderer, Size};
use std::collections::HashMap;
use std::f32::consts::PI;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Mutex, OnceLock};

/// How many pictures are kept at most.
const KEPT: usize = 160;
/// And at most this many bytes: a dial of a large window is 8 MB, 30 at twice the
/// pixels.
const KEPT_BYTES: usize = 160 << 20;
/// Painting uses at most this many threads.
const THREADS: usize = 8;

/// A shape of the cadran. Angles are in degrees, clockwise from the top.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A ring sector whose joints have parallel sides `gap` away from its angles,
    /// with corners rounded by `corner`.
    Sector {
        r0: f32,
        r1: f32,
        a0: f32,
        a1: f32,
        gap: f32,
        corner: f32,
    },
    Box {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        corner: f32,
    },
    Disc {
        radius: f32,
    },
    /// The inside of both. Its bounds are those of the second.
    Meet(std::boxed::Box<Shape>, std::boxed::Box<Shape>),
}

impl Shape {
    pub fn sector(r0: f32, r1: f32, a0: f32, a1: f32, gap: f32, corner: f32) -> Self {
        Self::Sector {
            r0,
            r1,
            a0,
            a1,
            gap,
            corner,
        }
    }

    pub fn rounded(at: Rectangle, corner: f32) -> Self {
        Self::Box {
            x: at.x,
            y: at.y,
            width: at.width,
            height: at.height,
            corner,
        }
    }

    pub fn meet(self, other: Shape) -> Self {
        Self::Meet(std::boxed::Box::new(self), std::boxed::Box::new(other))
    }

    /// The distance from `(x, y)` to the edge, negative inside. `(cx, cy)` is the
    /// centre of the sectors and discs.
    pub fn distance(&self, cx: f32, cy: f32, x: f32, y: f32) -> f32 {
        self.distance_at(cx, cy, x, y, (x - cx).atan2(cy - y))
    }

    /// The same, with the angle of the point from the centre, clockwise from the top,
    /// already known.
    pub fn distance_at(&self, cx: f32, cy: f32, x: f32, y: f32, th: f32) -> f32 {
        match *self {
            Self::Sector {
                r0,
                r1,
                a0,
                a1,
                gap,
                corner,
            } => {
                let (a0, a1) = (a0.to_radians(), a1.to_radians());
                let (dx, dy) = (x - cx, y - cy);
                let r = dx.hypot(dy);
                let side = |d: f32| {
                    if d.abs() < PI / 2.0 {
                        r * d.sin()
                    } else {
                        d.signum() * r
                    }
                };
                let wrap = |d: f32| (d + PI).rem_euclid(2.0 * PI) - PI;
                let da = if a1 - a0 >= 2.0 * PI - 1e-6 {
                    1e4
                } else {
                    let (one, two) = (side(wrap(th - a0)), side(wrap(a1 - th)));
                    let joint = if a1 - a0 > PI {
                        one.max(two)
                    } else {
                        one.min(two)
                    };
                    joint - gap
                };
                let dr = (r - r0).min(r1 - r);
                let k = corner.min((r1 - r0) / 2.0);
                rounded_corner(k - da, k - dr, k)
            }
            Self::Box {
                x: left,
                y: top,
                width,
                height,
                corner,
            } => {
                let qx = (x - left - width / 2.0).abs() - width / 2.0 + corner;
                let qy = (y - top - height / 2.0).abs() - height / 2.0 + corner;
                qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner
            }
            Self::Disc { radius } => (x - cx).hypot(y - cy) - radius,
            Self::Meet(ref one, ref two) => one
                .distance_at(cx, cy, x, y, th)
                .max(two.distance_at(cx, cy, x, y, th)),
        }
    }

    /// The box around it: left, top, right, bottom.
    pub fn bounds(&self, cx: f32, cy: f32) -> [f32; 4] {
        match *self {
            // Tight around the sector: a piece is painted over its own place only.
            Self::Sector { r0, r1, a0, a1, .. } => {
                if a1 - a0 >= 359.99 {
                    return [cx - r1, cy - r1, cx + r1, cy + r1];
                }
                let point = |r: f32, a: f32| {
                    let a = a.to_radians();
                    (cx + r * a.sin(), cy - r * a.cos())
                };
                let mut points = vec![point(r0, a0), point(r0, a1), point(r1, a0), point(r1, a1)];
                let first = (a0 / 90.0).ceil() as i32;
                let last = (a1 / 90.0).floor() as i32;
                for quarter in first..=last {
                    points.push(point(r1, quarter as f32 * 90.0));
                }
                let xs = points.iter().map(|point| point.0);
                let ys = points.iter().map(|point| point.1);
                [
                    xs.clone().fold(f32::MAX, f32::min),
                    ys.clone().fold(f32::MAX, f32::min),
                    xs.fold(f32::MIN, f32::max),
                    ys.fold(f32::MIN, f32::max),
                ]
            }
            Self::Box {
                x,
                y,
                width,
                height,
                ..
            } => [x, y, x + width, y + height],
            Self::Disc { radius } => [cx - radius, cy - radius, cx + radius, cy + radius],
            Self::Meet(_, ref two) => two.bounds(cx, cy),
        }
    }
}

/// The distance of a rounded corner, from how far inside each edge a point is.
fn rounded_corner(qx: f32, qy: f32, k: f32) -> f32 {
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - k
}

/// How a shape is painted. The defaults are those of the mock-up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paint {
    /// Turned metal: the two fans of light and the grain.
    pub brush: f32,
    pub bevel: f32,
    pub shadow: f32,
    /// How far the shadow and the hollow reach, and how far down they fall.
    pub reach: f32,
    pub drop: f32,
    /// A lighter face.
    pub light: f32,
    /// An edge line, and its width.
    pub line: Option<Color>,
    pub line_width: f32,
    /// A light around it: colour, strength, reach.
    pub glow: Option<(Color, f32, f32)>,
    /// A hollow instead of a raised shape.
    pub sunk: bool,
    /// Light inside the shape between two angles: start, end, colour, softness.
    pub second: Option<(f32, f32, Color, f32)>,
    pub alpha: f32,
    /// Stripes: colour, period, strength.
    pub hatch: Option<(Color, f32, f32)>,
}

impl Default for Paint {
    fn default() -> Self {
        Self {
            brush: 1.0,
            bevel: 1.0,
            shadow: 0.0,
            reach: 12.0,
            drop: 5.0,
            light: 0.0,
            line: None,
            line_width: 2.0,
            glow: None,
            sunk: false,
            second: None,
            alpha: 1.0,
            hatch: None,
        }
    }
}

/// A picture being painted, in straight RGBA from 0 to 1. Shapes are given in
/// pixels of the window; `scale` pixels of the picture make one of them.
pub struct Sheet {
    pub tones: Tones,
    /// Flat: no light, no shadow, an edge line instead.
    pub flat: bool,
    width: usize,
    height: usize,
    /// The corner of the picture in the window.
    origin: Point,
    centre: Point,
    scale: f32,
    pixels: Vec<[f32; 4]>,
}

impl Sheet {
    pub fn new(tones: Tones, flat: bool, area: Rectangle, centre: Point, scale: f32) -> Self {
        let width = (area.width * scale).round().max(1.0) as usize;
        let height = (area.height * scale).round().max(1.0) as usize;
        Self {
            tones,
            flat,
            width,
            height,
            origin: area.position(),
            centre,
            scale,
            pixels: vec![[0.0; 4]; width * height],
        }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// The colour at a pixel of the picture.
    #[cfg(test)]
    pub fn at(&self, x: usize, y: usize) -> [f32; 4] {
        self.pixels[y * self.width + x]
    }

    /// Puts a shape on the picture.
    pub fn paint(&mut self, shape: &Shape, colour: Color, paint: Paint) {
        self.paint_all(std::slice::from_ref(&(shape.clone(), colour, paint)));
    }

    /// Puts shapes on the picture, in their order. Each thread paints all of them on
    /// its own rows.
    pub fn paint_all(&mut self, parts: &[(Shape, Color, Paint)]) {
        let prepared: Vec<Prepared> = parts
            .iter()
            .filter_map(|(shape, colour, paint)| self.prepare(shape, *colour, *paint))
            .collect();
        if prepared.is_empty() {
            return;
        }
        let (width, height) = (self.width, self.height);
        let threads = std::thread::available_parallelism()
            .map_or(1, std::num::NonZero::get)
            .clamp(1, THREADS);
        let work: usize = prepared
            .iter()
            .map(|part| (part.right - part.left) * (part.bottom - part.top))
            .sum();
        let place = Place {
            origin: self.origin,
            centre: self.centre,
            scale: self.scale,
            dark: self.tones.dark,
            shade: self.tones.shade,
        };
        // Small pictures are painted at once.
        if threads == 1 || work < 40_000 {
            for part in &prepared {
                paint_rows(&place, part, &mut self.pixels, 0, width);
            }
            return;
        }
        // The middle rows of a disc hold most of the work: many small bands, taken in
        // turn by each thread, keep the threads equally busy.
        let band = (height / (threads * 6)).max(8);
        let mut bands: Vec<Bands> = (0..threads).map(|_| Vec::new()).collect();
        for (index, chunk) in self.pixels.chunks_mut(band * width).enumerate() {
            bands[index % threads].push((index * band, chunk));
        }
        std::thread::scope(|scope| {
            for chunks in bands {
                let (prepared, place) = (&prepared, &place);
                scope.spawn(move || {
                    for (first, chunk) in chunks {
                        for part in prepared {
                            paint_rows(place, part, chunk, first, width);
                        }
                    }
                });
            }
        });
    }

    /// What painting a shape needs: its paint, its box on the picture and, in each row
    /// of the box, where it can change something.
    fn prepare<'a>(&self, shape: &'a Shape, colour: Color, paint: Paint) -> Option<Prepared<'a>> {
        let t = self.tones;
        let mut p = paint;
        if self.flat {
            p.brush = 0.0;
            p.shadow = 0.0;
            p.light = 0.0;
            p.bevel = 0.0;
            p.glow = None;
            p.sunk = false;
            p.line = Some(p.line.unwrap_or(mix(colour, t.ink, 0.16)));
            if p.line_width == 2.0 {
                p.line_width = 1.2;
            }
        }
        let (cx, cy, s) = (self.centre.x, self.centre.y, self.scale);
        let [x0, y0, x1, y1] = shape.bounds(cx, cy);
        let margin = p.reach * 2.0 + 14.0;
        // Nothing is painted further than the glow, the shadow or the edge reach.
        let border = if p.glow.is_some() {
            margin
        } else if p.shadow > 0.0 {
            p.reach * 1.1 + p.drop + 2.0
        } else {
            3.0
        };
        let to_px = |v: f32, o: f32| (v - o) * s;
        let left = (to_px(x0 - border, self.origin.x).floor().max(0.0) as usize).min(self.width);
        let top = (to_px(y0 - border, self.origin.y).floor().max(0.0) as usize).min(self.height);
        let right = (to_px(x1 + border, self.origin.x).ceil().max(0.0) as usize).min(self.width);
        let bottom = (to_px(y1 + border, self.origin.y).ceil().max(0.0) as usize).min(self.height);
        if left >= right || top >= bottom {
            return None;
        }
        let w = right - left;
        let (ox, oy) = (self.origin.x, self.origin.y);
        // A disc or a whole ring touches only a band of each row: the rest of its box
        // is left alone. Each row keeps two pixels more on each side, so that the slope
        // of every pixel that is painted is measured between computed neighbours.
        let annulus = match *shape {
            Shape::Disc { radius } => Some((0.0, radius)),
            Shape::Sector { r0, r1, a0, a1, .. } if a1 - a0 >= 359.99 => Some((r0, r1)),
            _ => None,
        };
        let column = |x: f32| (x - ox) * s - left as f32 - 0.5;
        let spans = (top..bottom)
            .map(|row| {
                let Some((r0, r1)) = annulus else {
                    return [(0, w), (0, 0)];
                };
                let (inner, outer) = ((r0 - border - 2.0 / s).max(0.0), r1 + border + 2.0 / s);
                let dy = (oy + row as f32 / s + 0.5 / s - cy).abs();
                if dy > outer {
                    return [(0, 0), (0, 0)];
                }
                let reach = (outer * outer - dy * dy).sqrt();
                let clamp = |v: f32| (v.max(0.0) as usize).min(w);
                let from = clamp(column(cx - reach).floor());
                let to = clamp(column(cx + reach).ceil() + 1.0);
                if dy < inner {
                    let hole = (inner * inner - dy * dy).sqrt();
                    let (a, b) = (
                        clamp(column(cx - hole).ceil()),
                        clamp(column(cx + hole).floor()),
                    );
                    if from < a && a < b && b < to {
                        return [(from, a), (b, to)];
                    }
                }
                [(from, to), (0, 0)]
            })
            .collect();
        Some(Prepared {
            shape,
            colour,
            p,
            margin,
            left,
            right,
            top,
            bottom,
            spans,
        })
    }

    /// The picture in straight RGBA bytes, as iced takes it.
    pub fn bytes(&self) -> Vec<u8> {
        self.pixels
            .iter()
            .flat_map(|p| p.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8))
            .collect()
    }
}

fn rgb(color: Color) -> [f32; 3] {
    [color.r, color.g, color.b]
}

fn blend(a: [f32; 3], b: [f32; 3], part: f32) -> [f32; 3] {
    [0, 1, 2].map(|k| a[k] * (1.0 - part) + b[k] * part)
}

/// Puts `color` at `alpha` over a pixel.
fn over(pixel: &mut [f32; 4], alpha: f32, color: [f32; 3]) {
    let under = pixel[3];
    let out = alpha + under * (1.0 - alpha);
    for k in 0..3 {
        pixel[k] = if out > 1e-5 {
            (color[k] * alpha + pixel[k] * under * (1.0 - alpha)) / out.max(1e-5)
        } else {
            0.0
        };
    }
    pixel[3] = out;
}

/// The rows a thread paints: where each band starts, and its pixels.
type Bands<'a> = Vec<(usize, &'a mut [[f32; 4]])>;

/// A shape ready to be painted: see [`Sheet::prepare`].
struct Prepared<'a> {
    shape: &'a Shape,
    colour: Color,
    p: Paint,
    margin: f32,
    left: usize,
    right: usize,
    top: usize,
    bottom: usize,
    /// For each row of the box, the columns where something can change.
    spans: Vec<[(usize, usize); 2]>,
}

/// Where a picture is, for the painters.
struct Place {
    origin: Point,
    centre: Point,
    scale: f32,
    dark: bool,
    shade: Color,
}

/// Paints `part` on the rows of `chunk`, whose first row is `first` of the picture.
fn paint_rows(place: &Place, part: &Prepared, chunk: &mut [[f32; 4]], first: usize, width: usize) {
    let rows = chunk.len() / width.max(1);
    let (from, to) = (part.top.max(first), part.bottom.min(first + rows));
    if from >= to {
        return;
    }
    let (shape, p, dark, margin) = (part.shape, part.p, place.dark, part.margin);
    let (cx, cy, s) = (place.centre.x, place.centre.y, place.scale);
    let (ox, oy) = (place.origin.x, place.origin.y);
    let w = part.right - part.left;
    let point = |i: usize, row: usize| {
        (
            ox + (part.left + i) as f32 / s + 0.5 / s,
            oy + row as f32 / s + 0.5 / s,
        )
    };
    // The distance first, with a row more on each side: the bevel needs the slope
    // between neighbours.
    let (d_from, d_to) = (
        from.saturating_sub(1).max(part.top),
        (to + 1).min(part.bottom),
    );
    let mut distances = vec![1e9f32; w * (d_to - d_from)];
    // The angle of each pixel from the centre, taken once for the distance and the
    // light.
    let mut angles = vec![0f32; w * (to - from)];
    for row in d_from..d_to {
        let line = &mut distances[(row - d_from) * w..(row - d_from + 1) * w];
        let inside = (from..to).contains(&row);
        for &(a, b) in &part.spans[row - part.top] {
            for (i, d) in line.iter_mut().enumerate().take(b).skip(a) {
                let (x, y) = point(i, row);
                let th = (x - cx).atan2(cy - y);
                *d = shape.distance_at(cx, cy, x, y, th);
                if inside {
                    angles[(row - from) * w + i] = th;
                }
            }
        }
    }
    let at = |row: usize, i: usize| distances[(row - d_from) * w + i];
    let shade = place.shade;
    let base = part.colour;
    let grain = grain();
    for row in from..to {
        let line =
            &mut chunk[(row - first) * width + part.left..(row - first) * width + part.right];
        let columns = part.spans[row - part.top].iter().flat_map(|&(a, b)| a..b);
        for i in columns {
            let out = &mut line[i];
            let (x, y) = point(i, row);
            let d = at(row, i);
            let cover = (0.5 - d * s).clamp(0.0, 1.0);
            // The shadow reaches 1.1 times its reach beyond the shape moved down, and
            // no distance changes faster than the point that it is taken from. Deep
            // inside, the shadow is whole: no distance to take.
            if p.shadow > 0.0 && d - p.drop <= p.reach * 1.1 + 1.0 {
                let deep_inside = d + p.drop < -p.reach * 0.5 - 0.5;
                let ds = if deep_inside {
                    -p.reach
                } else {
                    shape.distance(cx, cy, x, y - p.drop)
                };
                let fall = 1.0 - ((ds + p.reach * 0.5) / (p.reach * 1.6)).clamp(0.0, 1.0);
                let alpha = p.shadow * fall * fall * if dark { 1.0 } else { 0.55 };
                over(out, alpha, rgb(shade));
            }
            if let Some((glow, strength, reach)) = p.glow {
                let alpha = strength
                    * (-d.max(0.0) / reach).exp()
                    * (1.0 - d / (margin - 6.0)).clamp(0.0, 1.0)
                    * (1.0 - cover);
                over(out, alpha, rgb(glow));
            }
            if cover <= 0.0 {
                continue;
            }
            let (dx, dy) = (x - cx, y - cy);
            let r = dx.hypot(dy);
            let th = angles[(row - from) * w + i];
            let mut c = rgb(base);
            if let Some((g0, g1, lit, soft)) = p.second {
                let turn = |v: f32| ((v + PI).rem_euclid(2.0 * PI) - PI).clamp(-1.5, 1.5);
                let (a0, a1) = (g0.to_radians(), g1.to_radians());
                let q = (r * turn(th - a0).sin()).min(r * turn(a1 - th).sin());
                let q = (q / soft + 0.5).clamp(0.0, 1.0);
                let q = q * q * (3.0 - 2.0 * q);
                c = blend(c, rgb(lit), q);
            }
            if let Some((stripe, period, strength)) = p.hatch {
                let b = ((x + y) * 2.0 * PI / period).sin() * period / 6.0 + 0.5;
                c = blend(c, rgb(stripe), b.clamp(0.0, 1.0) * strength);
            }
            if p.brush != 0.0 || p.light != 0.0 {
                let lobes = 0.62 * (2.0 * (th + 38f32.to_radians())).cos()
                    + 0.38 * (4.0 * (th + 20f32.to_radians())).cos().powi(3);
                let g = sample(grain, (r * 1.7) % 11990.0);
                let (fan, fine) = if dark { (0.085, 0.016) } else { (0.030, 0.007) };
                let factor = 1.0 + p.brush * (fan * lobes + fine * g) + p.light;
                c = c.map(|v| v * factor);
            }
            if p.bevel != 0.0 {
                let slope = |a: usize, b: usize, step: f32| step / ((b - a) as f32 / s);
                let gx = {
                    let (a, b) = (i.saturating_sub(1), (i + 1).min(w - 1));
                    slope(a, b, at(row, b) - at(row, a))
                };
                let gy = {
                    let (a, b) = (
                        row.saturating_sub(1).max(part.top),
                        (row + 1).min(part.bottom - 1),
                    );
                    slope(a, b, at(b, i) - at(a, i))
                };
                let n = (gx * -0.50 + gy * -0.86) * if p.sunk { -1.0 } else { 1.0 };
                let e = ((d + 2.6) / 2.1).clamp(0.0, 1.0) * p.bevel;
                if n > 0.0 {
                    let up = n * e * if dark { 0.20 } else { 0.30 };
                    c = c.map(|v| v + up * (1.0 - v) * 1.2);
                } else if n < 0.0 {
                    let down = -n * e * if dark { 0.45 } else { 0.20 };
                    c = c.map(|v| v * (1.0 - down));
                }
            }
            if p.sunk && d + p.drop >= -p.reach - 0.5 {
                let di = shape.distance(cx, cy, x, y - p.drop);
                let deep = ((di + p.reach) / p.reach).clamp(0.0, 1.0);
                let factor = 1.0 - if dark { 0.5 } else { 0.16 } * deep * deep;
                c = c.map(|v| v * factor);
            }
            if let Some(line) = p.line {
                let lw = p.line_width * s;
                let q = (lw / 2.0 + 0.5 - (d * s + lw / 2.0).abs()).clamp(0.0, 1.0);
                c = blend(c, rgb(line), q);
            }
            over(out, cover * p.alpha, c.map(|v| v.clamp(0.0, 1.0)));
        }
    }
}

/// Runs `work` on each row of `rows` (`width` long), on several threads.
fn in_bands<T: Send>(rows: &mut [T], width: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let height = rows.len() / width.max(1);
    let threads = std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .clamp(1, THREADS);
    // Small pictures are painted at once.
    if threads == 1 || rows.len() < 40_000 {
        for (j, row) in rows.chunks_mut(width).enumerate() {
            work(j, row);
        }
        return;
    }
    let band = height.div_ceil(threads);
    std::thread::scope(|scope| {
        for (index, chunk) in rows.chunks_mut(band * width).enumerate() {
            let work = &work;
            scope.spawn(move || {
                for (j, row) in chunk.chunks_mut(width).enumerate() {
                    work(index * band + j, row);
                }
            });
        }
    });
}

/// The grain of the metal: 12,000 numbers of a normal law, always the same. The
/// mock-up drew its own with numpy; the test of the painter gives it these.
pub fn grain() -> &'static [f32] {
    static GRAIN: OnceLock<Vec<f32>> = OnceLock::new();
    GRAIN.get_or_init(|| normal(7, 12_000))
}

/// The grain of the bin, as `grain`.
fn bin_grain() -> &'static [f32] {
    static GRAIN: OnceLock<Vec<f32>> = OnceLock::new();
    GRAIN.get_or_init(|| normal(5, 4000))
}

/// `count` numbers of a normal law from a seed: xorshift64*, then Box and Muller.
pub fn normal(seed: u64, count: usize) -> Vec<f32> {
    let mut state = seed;
    let mut uniform = move || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let value = state.wrapping_mul(0x2545_f491_4f6c_dd1d);
        (value >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..count)
        .map(|_| {
            let one = uniform().max(1e-12);
            let two = uniform();
            ((-2.0 * one.ln()).sqrt() * (2.0 * std::f64::consts::PI * two).cos()) as f32
        })
        .collect()
}

/// A value between two numbers of `table`, as numpy's `interp` on 0, 1, 2...
fn sample(table: &[f32], at: f32) -> f32 {
    let at = at.clamp(0.0, (table.len() - 1) as f32);
    let index = at.floor() as usize;
    let next = (index + 1).min(table.len() - 1);
    let part = at - index as f32;
    table[index] * (1.0 - part) + table[next] * part
}

/// What a picture is: everything it depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Ground,
    Plate,
    Key,
    Housing,
    Bin,
    Dial,
    /// The chosen part of the dial, painted on its own over the rest.
    Rise,
    Ruler,
}

/// Pictures already painted, by what they depend on.
struct Kept {
    /// Each picture, when it was last used, its size in bytes.
    pictures: HashMap<u64, (raster::Handle, u64, usize)>,
    tick: u64,
    bytes: usize,
}

fn kept() -> &'static Mutex<Kept> {
    static KEPT_PICTURES: OnceLock<Mutex<Kept>> = OnceLock::new();
    KEPT_PICTURES.get_or_init(|| {
        Mutex::new(Kept {
            pictures: HashMap::new(),
            tick: 0,
            bytes: 0,
        })
    })
}

/// The picture of `key`, painted by `paint` when it is not kept yet.
pub fn picture(key: impl Hash, paint: impl FnOnce() -> Sheet) -> raster::Handle {
    let key = hashed(key);
    if let Some(handle) = kept_picture(key) {
        return handle;
    }
    // Painted without the lock: another widget may paint meanwhile.
    keep(key, &paint())
}

fn hashed(key: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

/// The picture of `key` when it is already painted.
fn kept_picture(key: u64) -> Option<raster::Handle> {
    let mut kept = kept()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.tick += 1;
    let tick = kept.tick;
    let (handle, used, _) = kept.pictures.get_mut(&key)?;
    *used = tick;
    Some(handle.clone())
}

fn keep(key: u64, sheet: &Sheet) -> raster::Handle {
    let (width, height) = sheet.size();
    let handle = raster::Handle::from_rgba(width as u32, height as u32, sheet.bytes());
    let mut kept = kept()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let tick = kept.tick;
    let bytes = width * height * 4;
    // The oldest go first, until the new one has its room.
    while !kept.pictures.is_empty()
        && (kept.pictures.len() >= KEPT || kept.bytes + bytes > KEPT_BYTES)
    {
        let oldest = kept
            .pictures
            .iter()
            .min_by_key(|(_, (_, used, _))| *used)
            .map(|(key, _)| *key);
        let Some((_, _, size)) = oldest.and_then(|oldest| kept.pictures.remove(&oldest)) else {
            break;
        };
        kept.bytes = kept.bytes.saturating_sub(size);
    }
    if let Some((_, _, size)) = kept.pictures.insert(key, (handle.clone(), tick, bytes)) {
        kept.bytes = kept.bytes.saturating_sub(size);
    }
    kept.bytes += bytes;
    handle
}

/// The keys of the pictures that are being painted away from the window, and what
/// tells when one is done.
fn painting() -> &'static (Mutex<Vec<u64>>, std::sync::Condvar) {
    static PAINTING: OnceLock<(Mutex<Vec<u64>>, std::sync::Condvar)> = OnceLock::new();
    PAINTING.get_or_init(|| (Mutex::new(Vec::new()), std::sync::Condvar::new()))
}

/// The picture of `key` if it is painted. Otherwise it starts to be painted on
/// another thread, one picture at a time, and `None` says to look again later: the
/// window never waits for a large picture.
pub fn picture_later(
    key: impl Hash,
    paint: impl FnOnce() -> Sheet + Send + 'static,
) -> Option<raster::Handle> {
    let key = hashed(key);
    if let Some(handle) = kept_picture(key) {
        return Some(handle);
    }
    let (busy, done) = painting();
    let mut busy = busy
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !busy.is_empty() {
        return None;
    }
    busy.push(key);
    let started = std::thread::Builder::new()
        .name("gigas painter".into())
        .spawn(move || {
            let sheet = paint();
            keep(key, &sheet);
            let (busy, done) = painting();
            let mut busy = busy
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            busy.retain(|one| *one != key);
            done.notify_all();
        });
    if started.is_err() {
        // No thread could start: the flat drawing stays until the next frame tries
        // again.
        busy.retain(|one| *one != key);
        done.notify_all();
    }
    None
}

/// The picture of `key` if it is painted already; nothing starts.
pub fn painted(key: impl Hash) -> Option<raster::Handle> {
    kept_picture(hashed(key))
}

/// Whether a picture is being painted away from the window.
pub fn is_painting() -> bool {
    let (busy, _) = painting();
    !busy
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_empty()
}

/// Waits until no picture is being painted. Only the tests wait: their time jumps
/// ahead of the painting.
pub fn wait_for_painting() {
    let (busy, done) = painting();
    let mut busy = busy
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    while !busy.is_empty() {
        busy = done
            .wait(busy)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
    }
}

/// Draws a picture over `bounds`.
pub fn show(renderer: &mut Renderer, handle: &raster::Handle, bounds: Rectangle, opacity: f32) {
    if opacity <= 0.0 {
        return;
    }
    let image = raster::Image {
        handle: handle.clone(),
        filter_method: raster::FilterMethod::Linear,
        rotation: iced::Radians(0.0),
        border_radius: iced::border::Radius::default(),
        opacity,
        snap: true,
    };
    renderer.draw_image(image, bounds, bounds);
}

/// Pixels of the screen for one of the window, as the window last told it.
static SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

/// The window's scale factor: pictures are painted for it, the ground excepted.
pub fn set_scale(scale: f32) {
    let scale = if scale.is_finite() {
        scale.clamp(0.5, 4.0)
    } else {
        1.0
    };
    SCALE.store(scale.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

pub fn scale() -> f32 {
    f32::from_bits(SCALE.load(std::sync::atomic::Ordering::Relaxed))
}

/// A picture at a place of the window, as a widget that fills its parent.
pub struct Shown {
    pub handle: raster::Handle,
    /// From the corner of the parent.
    pub at: Rectangle,
    pub opacity: f32,
}

impl<Message> iced::advanced::Widget<Message, iced::Theme, Renderer> for Shown {
    fn size(&self) -> Size<iced::Length> {
        Size::new(iced::Length::Fill, iced::Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut iced::advanced::widget::Tree,
        _renderer: &Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        iced::advanced::layout::atomic(limits, iced::Length::Fill, iced::Length::Fill)
    }

    fn draw(
        &self,
        _tree: &iced::advanced::widget::Tree,
        renderer: &mut Renderer,
        _theme: &iced::Theme,
        _style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        _cursor: iced::advanced::mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let origin = layout.bounds().position();
        let at = Rectangle::new(
            Point::new(origin.x + self.at.x, origin.y + self.at.y),
            self.at.size(),
        );
        show(renderer, &self.handle, at, self.opacity);
    }
}

impl<'a, Message: 'a> From<Shown> for iced::Element<'a, Message> {
    fn from(shown: Shown) -> Self {
        Self::new(shown)
    }
}

/// Lengths are kept to the quarter of a pixel in the keys of pictures.
pub fn quarter(value: f32) -> i32 {
    (value * 4.0).round() as i32
}

/// The ground of every view: a faint light centred on the dial, and noise under one
/// level of grey so that no ring shows. Painted at the size of the window.
pub fn ground(tones: Tones, window: Size, centre: Point, radius: f32) -> raster::Handle {
    let key = (
        Kind::Ground,
        tones.key(),
        quarter(window.width),
        quarter(window.height),
        quarter(centre.x),
        quarter(centre.y),
        quarter(radius),
    );
    picture(key, || {
        let area = Rectangle::with_size(window);
        let mut sheet = Sheet::new(tones, false, area, centre, 1.0);
        let stops = [
            mix(
                tones.ground,
                tones.growth,
                if tones.strong { 0.0 } else { 0.035 },
            ),
            mix(
                tones.ground,
                tones.growth,
                if tones.strong { 0.0 } else { 0.022 },
            ),
            tones.ground,
        ];
        let width = sheet.width;
        in_bands(&mut sheet.pixels, width, |j, row| {
            for (i, pixel) in row.iter_mut().enumerate() {
                let (x, y) = (i as f32 + 0.5, j as f32 + 0.5);
                let d = (x - centre.x).hypot(y - centre.y) / radius.max(1.0);
                let (a, b, part) = if d < 0.6 {
                    (stops[0], stops[1], d / 0.6)
                } else {
                    (stops[1], stops[2], ((d - 0.6) / 0.4).min(1.0))
                };
                let noise = noise(i as u32, j as u32) - 0.5;
                let c = blend(rgb(a), rgb(b), part).map(|v| {
                    let level = (v * 255.0 + noise + 0.5).clamp(0.0, 255.0).floor();
                    level / 255.0
                });
                *pixel = [c[0], c[1], c[2], 1.0];
            }
        });
        sheet
    })
}

/// A number from 0 to 1 for a pixel, always the same.
fn noise(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77) ^ 0x27d4_eb2f;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// The room a plate needs around it for its shadow.
pub fn plate_margin(paint: &Paint) -> f32 {
    (paint.reach * 2.0 + 14.0).ceil()
}

/// A plate: a rounded box painted with `paint`, the light coming from far to its
/// left as in the mock-up. The picture covers the box and its margin.
pub fn plate(
    tones: Tones,
    flat: bool,
    size: Size,
    corner: f32,
    colour: Color,
    paint: Paint,
    scale: f32,
) -> (raster::Handle, f32) {
    let margin = plate_margin(&paint);
    let key = (
        Kind::Plate,
        tones.key(),
        flat,
        quarter(size.width),
        quarter(size.height),
        quarter(corner),
        quarter(scale),
        hashed_colour(colour),
        hashed_paint(&paint),
    );
    let handle = picture(key, || {
        let area = Rectangle::new(
            Point::new(-margin, -margin),
            Size::new(size.width + 2.0 * margin, size.height + 2.0 * margin),
        );
        let centre = Point::new(-5000.0, size.height / 2.0);
        let mut sheet = Sheet::new(tones, flat, area, centre, scale);
        let shape = Shape::rounded(Rectangle::with_size(size), corner);
        sheet.paint(&shape, colour, paint);
        sheet
    });
    (handle, margin)
}

/// A colour as whole numbers, for a key.
pub fn hashed_colour(color: Color) -> [u8; 4] {
    [color.r, color.g, color.b, color.a].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// The settings of a paint as whole numbers, for a key.
pub fn hashed_paint(paint: &Paint) -> Vec<i32> {
    let mut all = vec![
        quarter(paint.brush * 100.0),
        quarter(paint.bevel * 100.0),
        quarter(paint.shadow * 100.0),
        quarter(paint.reach),
        quarter(paint.drop),
        quarter(paint.light * 100.0),
        quarter(paint.line_width),
        i32::from(paint.sunk),
        quarter(paint.alpha * 100.0),
    ];
    if let Some(line) = paint.line {
        all.extend(hashed_colour(line).map(i32::from));
    }
    if let Some((color, strength, reach)) = paint.glow {
        all.extend(hashed_colour(color).map(i32::from));
        all.extend([quarter(strength * 100.0), quarter(reach)]);
    }
    if let Some((a, b, color, soft)) = paint.second {
        all.extend([quarter(a), quarter(b), quarter(soft)]);
        all.extend(hashed_colour(color).map(i32::from));
    }
    if let Some((color, period, strength)) = paint.hatch {
        all.extend(hashed_colour(color).map(i32::from));
        all.extend([quarter(period), quarter(strength * 100.0)]);
    }
    all
}

/// The relief of a key, a button or a field in a state: one rule for all of them.
pub fn relief(tones: &Tones, state: super::tones::Face) -> Paint {
    use super::tones::Face;
    let mut paint = Paint {
        brush: 0.45,
        bevel: 1.0,
        shadow: 0.75,
        reach: 9.0,
        drop: 4.0,
        ..Paint::default()
    };
    match state {
        Face::View | Face::Pressed => {
            paint = Paint {
                brush: 0.3,
                bevel: 0.7,
                sunk: true,
                reach: 10.0,
                drop: 4.0,
                ..Paint::default()
            };
        }
        Face::Page => {
            paint.line = Some(tones.accent);
            paint.line_width = 2.6;
        }
        Face::Focus => {
            paint.line = Some(tones.ink);
            paint.line_width = 3.5;
        }
        Face::Off => {
            paint = Paint {
                brush: 0.0,
                bevel: 0.25,
                ..Paint::default()
            };
        }
        Face::Rest | Face::Hover => {}
    }
    if tones.strong && paint.line.is_none() {
        paint.line = Some(tones.ink);
        paint.line_width = 2.0;
    }
    paint
}

/// The states of the bin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BinState {
    Rest,
    /// The pointer is over it.
    Hover,
    /// Something carried is over it: the lid is up.
    Open,
    /// It cannot take anything now.
    Off,
}

/// The bin of the mock-up: a turned vessel in the bronze of the dial, with two grooves
/// cut on the lathe, a rolled lip, a window in front and a lid with a button. Open, the
/// lid turns 58 degrees on the right end of the lip and the inside glows.
///
/// `k` is its size, 1 for 150 by 170 pixels. The picture is 210 by 300 times `k`;
/// the top of the closed lid is 118 `k` from its top and its middle 90 `k` from its
/// left. Painted three times larger, then brought down.
pub fn bin(
    tones: Tones,
    flat: bool,
    k: f32,
    state: BinState,
    empty: bool,
    scale: f32,
) -> raster::Handle {
    let key = (
        Kind::Bin,
        tones.key(),
        flat,
        quarter(k * 100.0),
        state,
        empty,
        quarter(scale),
    );
    picture(key, || {
        let fine = bin_pixels(&tones, flat, k * scale, state, empty, 3);
        let size = Size::new(210.0 * k, 300.0 * k);
        let mut sheet = Sheet::new(
            tones,
            flat,
            Rectangle::with_size(size),
            Point::ORIGIN,
            scale,
        );
        let (width, height) = sheet.size();
        let fine_width = (210.0 * k * scale * 3.0) as usize;
        let fine_height = fine.len() / fine_width.max(1);
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0.0f32; 4];
                for dy in 0..3 {
                    for dx in 0..3 {
                        let (fx, fy) = (x * 3 + dx, y * 3 + dy);
                        if fx < fine_width && fy < fine_height {
                            let p = fine[fy * fine_width + fx];
                            for c in 0..3 {
                                sum[c] += p[c] * p[3];
                            }
                            sum[3] += p[3];
                        }
                    }
                }
                let alpha = sum[3] / 9.0;
                let color = if sum[3] > 0.0 {
                    [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3]]
                } else {
                    [0.0; 3]
                };
                sheet.pixels[y * width + x] = [color[0], color[1], color[2], alpha];
            }
        }
        sheet
    })
}

/// The bin painted `fine` times larger than `k`, row by row, as kit.py paints it.
pub fn bin_pixels(
    t: &Tones,
    flat: bool,
    k: f32,
    state: BinState,
    empty: bool,
    fine: usize,
) -> Vec<[f32; 4]> {
    let u = k * fine as f32;
    let (width, height) = ((210.0 * u) as usize, (300.0 * u) as usize);
    let (ox, oy) = (90.0 * u, 118.0 * u);
    let g = bin_grain();
    let hot = state == BinState::Hover || state == BinState::Open;
    let open = state == BinState::Open;
    let base = rgb(if t.dark {
        mix(t.rank(0.95), t.raised, 0.30)
    } else {
        mix(t.here, Color::WHITE, 0.38)
    });
    let lift = if hot { 1.16 } else { 1.0 };
    let deep = if t.dark { 0.30 } else { 0.62 };
    let shade = rgb(t.shade);
    let ell = |x: f32, y: f32, x0: f32, y0: f32, rx: f32, ry: f32| {
        ((x - x0) / rx).powi(2) + ((y - y0) / ry).powi(2)
    };
    let turned = |q: f32, row: f32| {
        if flat {
            0.62
        } else {
            deep + 0.10
                + 0.78 * (-((q + 0.46) / 0.20).powi(2)).exp()
                + 0.26 * (-((q - 0.58) / 0.15).powi(2)).exp()
                + 0.16 * (1.0 - q * q)
                - 0.20 * ((q.abs() - 0.82).clamp(0.0, 1.0) / 0.18)
                + 0.022 * sample(g, (row * 9.0) % 3999.0)
        }
    };
    let inside = rgb(if t.dark {
        mix(t.well, Color::BLACK, 0.55)
    } else {
        mix(t.matter, t.ink, 0.75)
    });
    let warm_glow = rgb(mix(t.accent, t.growth, 0.5));
    let window_fill = rgb(if t.dark {
        mix(t.well, Color::BLACK, 0.5)
    } else {
        mix(t.surface, Color::WHITE, 0.4)
    });
    let (cos, sin) = ((-58f32).to_radians().cos(), (-58f32).to_radians().sin());
    let scaled = |c: [f32; 3], f: f32| c.map(|v| (v * f).clamp(0.0, 1.0));
    // The lid: a small dial seen from the side, with its button.
    let lid = |x: f32, y: f32| {
        let mut put = None;
        let q = (x / 70.0).clamp(-1.0, 1.0);
        if ell(x, y, 0.0, 25.0, 70.0, 15.0) <= 1.0 || (x.abs() <= 70.0 && (y - 22.0).abs() <= 3.0) {
            put = Some(scaled(base, turned(q, 7.0) * lift * 0.86));
        }
        let e = ell(x, y, 0.0, 18.5, 70.0, 15.0);
        if e <= 1.0 {
            let th = (x / 70.0).atan2(-(y - 18.5) / 15.0);
            let r = e.sqrt();
            let lobes = 0.62 * (2.0 * (th + 38f32.to_radians())).cos()
                + 0.38 * (4.0 * (th + 20f32.to_radians())).cos().powi(3);
            let turned_face = if flat {
                0.0
            } else {
                0.20 * lobes + 0.03 * sample(g, (r * 900.0) % 3999.0)
            };
            let mut face = if t.dark { 0.74 } else { 0.98 } + turned_face;
            if (r - 0.72).abs() < 0.018 {
                face *= 0.5;
            } else if (r - 0.75).abs() < 0.014 {
                face *= 1.3;
            } else if r > 0.955 {
                face *= 1.35;
            }
            put = Some(scaled(base, face * lift));
        }
        let q = (x / 15.0).clamp(-1.0, 1.0);
        if x.abs() <= 15.0 && y >= 5.0 && y - 3.6 * (1.0 - q * q).sqrt() <= 16.0 {
            put = Some(scaled(base, turned(q, y) * lift * 1.05));
        }
        let e = ell(x, y, 0.0, 5.0, 15.0, 3.8);
        if e <= 1.0 {
            put = Some(scaled(
                base,
                if t.dark { 1.18 } else { 1.15 } * lift - 0.25 * e,
            ));
        }
        put
    };
    let mut pixels = vec![[0.0f32; 4]; width * height];
    in_bands(&mut pixels, width, |j, row| {
        for (i, pixel) in row.iter_mut().enumerate() {
            let x = (i as f32 - ox) / u;
            let y = (j as f32 - oy) / u;
            // The lid first: what it covers is not seen.
            let (lx, ly) = if open {
                let (dx, dy) = (x - 67.0, y - 27.0);
                (67.0 + dx * cos - dy * sin, 27.0 + dx * sin + dy * cos)
            } else {
                (x, y)
            };
            if let Some(color) = lid(lx, ly) {
                *pixel = [color[0], color[1], color[2], 1.0];
                continue;
            }
            let mut put: Option<[f32; 3]> = None;
            // The vessel.
            let (y0, y1) = (30.0, 156.0);
            let w = 61.0 - 7.0 * (y - y0) / (y1 - y0);
            let q = (x / w).clamp(-1.0, 1.0);
            let sag = (1.0 - q * q).sqrt();
            let lathe = y - 12.0 * sag;
            if x.abs() <= w && lathe <= y1 - 10.0 && y >= y0 {
                let mut tone = turned(q, lathe);
                for groove in [46.0, 126.0] {
                    if (lathe - groove).abs() < 1.4 {
                        tone *= 0.42;
                    } else if (lathe - groove - 2.6).abs() < 1.1 {
                        tone *= 1.35;
                    }
                }
                if lathe > y1 - 15.0 {
                    tone *= 0.62;
                }
                put = Some(scaled(base, tone * lift));
            }
            // The mouth.
            let q = (x / 67.0).clamp(-1.0, 1.0);
            let top_ring = ell(x, y, 0.0, 26.0, 67.0, 14.0) <= 1.0;
            let lip = ell(x, y, 0.0, 34.0, 67.0, 14.0) <= 1.0
                || (x.abs() <= 67.0 && (y - 30.0).abs() <= 4.0)
                || top_ring;
            if lip {
                let tone = turned(q, 3.0) * 1.18;
                put = Some(scaled(
                    base,
                    tone * lift * if top_ring { 1.12 } else { 0.82 },
                ));
            }
            if open && ell(x, y, 0.0, 26.0, 59.0, 10.5) <= 1.0 {
                let glow = ((y - 24.0) / 14.0).clamp(0.0, 1.0) * if empty { 0.0 } else { 0.30 };
                put = Some(blend(inside, warm_glow, glow));
            }
            // The window.
            let (ww, wh, wy) = (47.0, 17.0, 91.0);
            let bx = (x.abs() - ww + 8.0)
                .max(0.0)
                .hypot(((y - wy).abs() - wh + 8.0).max(0.0))
                - 8.0;
            if bx <= 3.2 {
                let f = if y - wy + x * 0.3 < 0.0 {
                    if t.dark { 0.34 } else { 0.66 }
                } else if t.dark {
                    1.25
                } else {
                    1.3
                };
                put = Some(scaled(base, f));
            }
            if bx <= 0.0 {
                put = Some(window_fill);
            }
            *pixel = match put {
                Some(color) => [color[0], color[1], color[2], 1.0],
                None => {
                    let shadow = (1.0 - ell(x, y, 6.0, 164.0, 88.0, 15.0)).clamp(0.0, 1.0);
                    [
                        shade[0],
                        shade[1],
                        shade[2],
                        shadow * if t.dark { 0.75 } else { 0.30 },
                    ]
                }
            };
        }
    });
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;
    use colony_ui::theme::ThemePalette;

    fn hex(value: u32) -> Color {
        Color::from_rgb8((value >> 16) as u8, (value >> 8) as u8, value as u8)
    }

    /// The colours of kit.py, so that the painter is compared alone.
    fn lily() -> Tones {
        let base = Tones::of(&ThemePalette::STELLAR_LILY, hex(0xffd23c), false);
        Tones {
            shade: Color::BLACK,
            case: hex(0x332b20),
            fed: hex(0xc46c24),
            lit: hex(0xff972e),
            ground: hex(0x111010),
            surface: hex(0x2a241b),
            raised: hex(0x483b2a),
            line: hex(0x504431),
            ink: hex(0xfff1cc),
            soft: hex(0xc8b994),
            accent: hex(0xffd23c),
            on_accent: hex(0x1d1503),
            growth: hex(0xff8a2b),
            matter: hex(0xa8842c),
            warm: hex(0xb9852c),
            low: hex(0x433318),
            here: hex(0xa08551),
            well: hex(0x090909),
            ..base
        }
    }

    /// A long session visits many folders: their pictures stay under a weight.
    #[test]
    fn the_kept_pictures_stay_under_their_weight() {
        let area = Rectangle::new(Point::ORIGIN, Size::new(1024.0, 1024.0));
        let sheet = Sheet::new(lily(), false, area, Point::ORIGIN, 1.0);
        for key in 0..80_u64 {
            keep(0xD1A1_0000_0000 + key, &sheet);
        }
        let kept = kept()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert!(kept.bytes <= KEPT_BYTES, "{} bytes", kept.bytes);
        let counted: usize = kept.pictures.values().map(|(_, _, size)| size).sum();
        assert_eq!(kept.bytes, counted);
        assert!(
            kept.pictures.contains_key(&(0xD1A1_0000_0000 + 79)),
            "the last one stays"
        );
    }

    fn parchment() -> Tones {
        let base = Tones::of(&ThemePalette::PARCHMENT_LIGHT, hex(0x801f2c), false);
        Tones {
            shade: mix(hex(0x2b1d0e), hex(0x8c7f63), 0.4),
            case: hex(0xf5f0e4),
            fed: hex(0xf0b98d),
            lit: hex(0xe2600c),
            ground: hex(0xe4d8b8),
            surface: hex(0xfaf4e3),
            raised: hex(0xfffaf0),
            line: hex(0xc9b78f),
            ink: hex(0x2b1d0e),
            soft: hex(0x5f4d35),
            accent: hex(0x801f2c),
            on_accent: hex(0xfff6e4),
            growth: hex(0xe2600c),
            matter: hex(0x8c7f63),
            warm: hex(0x917d5e),
            low: hex(0xd3c6a6),
            here: hex(0x8e826c),
            well: hex(0xcabd9e),
            ..base
        }
    }

    // Pixels of kit.py's painter, given the grain of `normal`. Made by
    // painter_reference.py, kept with the project notes.
    const LILY_SHEET: [(usize, usize, [u8; 4]); 20] = [
        (40, 60, [15, 14, 12, 31]),
        (60, 120, [0, 0, 0, 82]),
        (5, 100, [72, 59, 42, 255]),
        (20, 90, [72, 59, 42, 255]),
        (50, 110, [72, 59, 42, 255]),
        (55, 150, [71, 59, 42, 255]),
        (30, 128, [72, 59, 42, 255]),
        (12, 60, [81, 69, 53, 255]),
        (64, 120, [0, 0, 0, 27]),
        (3, 175, [71, 58, 42, 255]),
        (40, 190, [9, 9, 9, 255]),
        (80, 200, [9, 9, 9, 255]),
        (130, 175, [7, 7, 7, 255]),
        (25, 215, [12, 12, 12, 255]),
        (200, 190, [255, 210, 60, 255]),
        (240, 175, [255, 210, 60, 255]),
        (175, 165, [255, 219, 102, 255]),
        (272, 215, [255, 210, 60, 255]),
        (225, 222, [0, 0, 0, 70]),
        (150, 150, [0, 0, 0, 0]),
    ];
    const PARCHMENT_SHEET: [(usize, usize, [u8; 4]); 20] = [
        (40, 60, [121, 110, 93, 19]),
        (60, 120, [82, 68, 48, 45]),
        (5, 100, [255, 250, 240, 255]),
        (20, 90, [255, 250, 240, 255]),
        (50, 110, [255, 251, 241, 255]),
        (55, 150, [254, 249, 239, 255]),
        (30, 128, [255, 250, 240, 255]),
        (12, 60, [255, 250, 241, 255]),
        (64, 120, [82, 68, 48, 15]),
        (3, 175, [254, 249, 239, 255]),
        (40, 190, [202, 189, 158, 255]),
        (80, 200, [202, 189, 158, 255]),
        (130, 175, [185, 173, 145, 255]),
        (25, 215, [196, 184, 155, 255]),
        (200, 190, [128, 31, 44, 255]),
        (240, 175, [128, 31, 44, 255]),
        (175, 165, [103, 30, 35, 255]),
        (272, 215, [128, 31, 44, 255]),
        (225, 222, [82, 68, 48, 38]),
        (150, 150, [0, 0, 0, 0]),
    ];
    const LILY_DIAL: [(usize, usize, [u8; 4]); 20] = [
        (150, 30, [52, 44, 32, 255]),
        (240, 120, [85, 56, 25, 255]),
        (150, 215, [51, 43, 32, 255]),
        (70, 70, [52, 44, 33, 255]),
        (230, 60, [74, 51, 27, 159]),
        (90, 200, [19, 16, 12, 203]),
        (215, 105, [255, 163, 50, 255]),
        (205, 150, [216, 120, 40, 255]),
        (195, 95, [237, 137, 43, 255]),
        (232, 150, [255, 221, 109, 255]),
        (85, 110, [106, 90, 33, 255]),
        (95, 80, [109, 91, 34, 255]),
        (110, 140, [106, 89, 33, 255]),
        (150, 236, [0, 0, 0, 68]),
        (150, 120, [56, 46, 34, 255]),
        (258, 120, [49, 29, 9, 73]),
        (240, 200, [31, 18, 6, 38]),
        (60, 20, [0, 0, 0, 0]),
        (52, 125, [54, 46, 35, 255]),
        (247, 125, [66, 47, 25, 255]),
    ];
    const PARCHMENT_DIAL: [(usize, usize, [u8; 4]); 20] = [
        (150, 30, [246, 240, 228, 255]),
        (240, 120, [210, 172, 141, 255]),
        (150, 215, [244, 239, 227, 255]),
        (70, 70, [247, 242, 230, 255]),
        (230, 60, [206, 174, 146, 142]),
        (90, 200, [170, 162, 148, 157]),
        (215, 105, [243, 103, 13, 255]),
        (205, 150, [255, 190, 140, 255]),
        (195, 95, [245, 141, 70, 255]),
        (232, 150, [160, 87, 97, 255]),
        (85, 110, [190, 146, 131, 255]),
        (95, 80, [191, 147, 132, 255]),
        (110, 140, [190, 146, 131, 255]),
        (150, 236, [82, 68, 48, 38]),
        (150, 120, [251, 245, 232, 255]),
        (258, 120, [124, 76, 37, 48]),
        (240, 200, [110, 74, 41, 23]),
        (60, 20, [0, 0, 0, 0]),
        (52, 125, [244, 239, 228, 255]),
        (247, 125, [218, 194, 171, 255]),
    ];
    const LILY_BIN: [(usize, usize, [u8; 4]); 14] = [
        (270, 450, [109, 80, 32, 255]),
        (330, 600, [4, 4, 4, 255]),
        (270, 700, [88, 65, 26, 255]),
        (150, 420, [104, 76, 30, 255]),
        (400, 380, [93, 68, 27, 255]),
        (270, 380, [139, 102, 41, 255]),
        (320, 400, [92, 68, 27, 255]),
        (270, 412, [83, 61, 24, 255]),
        (230, 505, [114, 84, 33, 255]),
        (270, 830, [0, 0, 0, 166]),
        (200, 540, [184, 135, 54, 255]),
        (380, 470, [106, 78, 31, 255]),
        (420, 300, [0, 0, 0, 0]),
        (450, 250, [0, 0, 0, 0]),
    ];
    const LILY_BIN_OPEN: [(usize, usize, [u8; 4]); 8] = [
        (270, 440, [29, 21, 9, 255]),
        (300, 430, [11, 9, 5, 255]),
        (330, 600, [4, 4, 4, 255]),
        (270, 700, [102, 75, 30, 255]),
        (270, 830, [0, 0, 0, 166]),
        (200, 540, [213, 157, 62, 255]),
        (230, 505, [132, 97, 39, 255]),
        (380, 520, [53, 39, 15, 255]),
    ];
    const PARCHMENT_BIN: [(usize, usize, [u8; 4]); 14] = [
        (270, 450, [181, 175, 161, 255]),
        (330, 600, [252, 248, 238, 255]),
        (270, 700, [170, 163, 151, 255]),
        (150, 420, [175, 168, 155, 255]),
        (400, 380, [161, 155, 143, 255]),
        (270, 380, [170, 163, 150, 255]),
        (320, 400, [160, 154, 142, 255]),
        (270, 412, [167, 161, 148, 255]),
        (230, 505, [203, 195, 180, 255]),
        (270, 830, [82, 68, 48, 66]),
        (200, 540, [255, 255, 255, 255]),
        (380, 470, [191, 183, 169, 255]),
        (420, 300, [82, 68, 48, 0]),
        (450, 250, [82, 68, 48, 0]),
    ];

    fn key_and_plates(tones: Tones) -> Sheet {
        let area = Rectangle::new(Point::ORIGIN, Size::new(300.0, 240.0));
        let mut sheet = Sheet::new(tones, false, area, Point::new(700.0, 120.0), 1.0);
        let key = Paint {
            brush: 0.45,
            shadow: 0.75,
            reach: 9.0,
            drop: 4.0,
            ..Paint::default()
        };
        sheet.paint(
            &Shape::sector(640.0, 806.0, 264.8, 275.2, 1.0, 7.0),
            tones.raised,
            key,
        );
        let hollow = Paint {
            brush: 0.0,
            sunk: true,
            reach: 8.0,
            drop: 3.0,
            ..Paint::default()
        };
        let at = Rectangle::new(Point::new(20.0, 170.0), Size::new(120.0, 50.0));
        sheet.paint(&Shape::rounded(at, 12.0), tones.well, hollow);
        let button = Paint {
            brush: 0.0,
            bevel: 0.9,
            shadow: 0.5,
            reach: 6.0,
            drop: 3.0,
            line: Some(tones.ink),
            line_width: 2.6,
            ..Paint::default()
        };
        let at = Rectangle::new(Point::new(170.0, 160.0), Size::new(110.0, 60.0));
        sheet.paint(&Shape::rounded(at, 12.0), tones.accent, button);
        sheet
    }

    fn dial(t: Tones) -> Sheet {
        let area = Rectangle::new(Point::ORIGIN, Size::new(300.0, 240.0));
        let mut sheet = Sheet::new(t, false, area, Point::new(150.0, 120.0), 1.0);
        let case = Paint {
            brush: 0.9,
            shadow: 0.8,
            reach: 26.0,
            drop: 12.0,
            bevel: 1.2,
            ..Paint::default()
        };
        sheet.paint(&Shape::Disc { radius: 100.0 }, t.case, case);
        let chosen = Paint {
            second: Some((60.0, 110.0, t.lit, 30.0)),
            shadow: 1.0,
            reach: 30.0,
            drop: 10.0,
            light: 0.07,
            line: Some(mix(t.accent, Color::WHITE, 0.25)),
            line_width: 3.2,
            glow: Some((t.lit, 0.26, 15.0)),
            ..Paint::default()
        };
        sheet.paint(
            &Shape::sector(40.0, 90.0, 30.0, 150.0, 2.75, 8.0),
            t.fed,
            chosen,
        );
        let hatched = Paint {
            brush: 0.3,
            hatch: Some((t.well, 9.0, 0.75)),
            line: Some(mix(t.accent, t.ground, 0.25)),
            line_width: 2.0,
            ..Paint::default()
        };
        let fill = mix(t.accent, t.ground, 0.62);
        sheet.paint(
            &Shape::sector(40.0, 90.0, 200.0, 330.0, 2.75, 8.0),
            fill,
            hatched,
        );
        sheet
    }

    fn compare(
        name: &str,
        got: impl Fn(usize, usize) -> [u8; 4],
        want: &[(usize, usize, [u8; 4])],
    ) {
        for (x, y, want) in want {
            let got = got(*x, *y);
            let gap = (0..4).map(|k| got[k].abs_diff(want[k])).max().unwrap_or(0);
            assert!(gap <= 2, "{name} at {x},{y}: {got:?}, the mock-up {want:?}");
        }
    }

    fn bytes(pixel: [f32; 4]) -> [u8; 4] {
        pixel.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
    }

    #[test]
    fn the_painter_paints_as_the_mock_up() {
        for (name, tones, sheet, dial_pixels) in [
            ("lily", lily(), &LILY_SHEET, &LILY_DIAL),
            ("parchment", parchment(), &PARCHMENT_SHEET, &PARCHMENT_DIAL),
        ] {
            let keys = key_and_plates(tones);
            compare(name, |x, y| bytes(keys.at(x, y)), sheet);
            let dial = dial(tones);
            compare(name, |x, y| bytes(dial.at(x, y)), dial_pixels);
        }
    }

    #[test]
    fn the_bin_is_painted_as_the_mock_up() {
        for (name, tones, state, want) in [
            ("lily", lily(), BinState::Rest, &LILY_BIN[..]),
            ("lily open", lily(), BinState::Open, &LILY_BIN_OPEN[..]),
            ("parchment", parchment(), BinState::Rest, &PARCHMENT_BIN[..]),
        ] {
            let pixels = bin_pixels(&tones, false, 1.0, state, false, 3);
            assert_eq!(pixels.len(), 630 * 900, "{name}");
            compare(name, |x, y| bytes(pixels[y * 630 + x]), want);
        }
    }

    /// The flat drawing: no light, no shadow, an edge.
    #[test]
    fn flat_has_no_shadow_and_an_edge() {
        let tones = lily();
        let area = Rectangle::new(Point::ORIGIN, Size::new(100.0, 100.0));
        let mut sheet = Sheet::new(tones, true, area, Point::new(50.0, 50.0), 1.0);
        let paint = Paint {
            shadow: 1.0,
            reach: 10.0,
            ..Paint::default()
        };
        sheet.paint(&Shape::Disc { radius: 30.0 }, tones.raised, paint);
        assert_eq!(sheet.at(50, 95)[3], 0.0, "no shadow under it");
        let middle = bytes(sheet.at(50, 50));
        let raised = hashed_colour(tones.raised);
        assert_eq!(middle, raised, "a flat face");
        let edge = bytes(sheet.at(50, 20));
        assert_ne!(edge, raised, "an edge line");
    }

    /// A picture is painted once for what it depends on, then kept.
    #[test]
    fn a_picture_is_painted_once() {
        let tones = lily();
        let mut painted = 0;
        for _ in 0..3 {
            let _ = picture(("test", 41), || {
                painted += 1;
                Sheet::new(
                    tones,
                    false,
                    Rectangle::with_size(Size::new(4.0, 4.0)),
                    Point::ORIGIN,
                    1.0,
                )
            });
        }
        assert_eq!(painted, 1);
        let _ = picture(("test", 42), || {
            painted += 1;
            Sheet::new(
                tones,
                false,
                Rectangle::with_size(Size::new(4.0, 4.0)),
                Point::ORIGIN,
                1.0,
            )
        });
        assert_eq!(painted, 2);
    }

    /// The grain of the painter is the one the mock-up was compared with.
    #[test]
    fn the_grain_is_always_the_same() {
        let grain = grain();
        assert_eq!(grain.len(), 12_000);
        assert!((grain[0] - 0.566_697_8).abs() < 1e-5 && (grain[1] - 1.714_142).abs() < 1e-5);
        let mean = grain.iter().sum::<f32>() / grain.len() as f32;
        assert!(mean.abs() < 0.05, "{mean}");
    }
}
