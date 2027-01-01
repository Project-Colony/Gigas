//! The names written on the parts of the dial, placed as the mock-up's painter places
//! them (kit.py `settle`): two lines where the part has room, smaller ones, then the
//! name and its size along the radius, then the name alone, then nothing (the pointer
//! shows it in the centre).

use crate::ui::fit::measure;
use crate::ui::metal::Shape;
use iced::widget::canvas::{self, Frame};
use iced::{Color, Font, Point, Rectangle, Vector, alignment};

/// How a line is held at its point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    Middle,
    /// Its start is at the point.
    Start,
    /// Its end is at the point.
    End,
}

/// One line of words, or one letter of words that follow a circle.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub at: Point,
    pub size: f32,
    pub font: Font,
    pub color: Color,
    /// Clockwise, in radians.
    pub turn: f32,
    pub hold: Hold,
    /// Struck through: the part is gone.
    pub struck: bool,
    /// Its width, measured.
    pub width: f32,
}

impl Line {
    /// The four corners of what it covers, without the empty line around its letters.
    pub fn corners(&self) -> [Point; 4] {
        let half = self.size * 0.42;
        let (from, to) = match self.hold {
            Hold::Middle => (-self.width / 2.0, self.width / 2.0),
            Hold::Start => (0.0, self.width),
            Hold::End => (-self.width, 0.0),
        };
        let (sin, cos) = self.turn.sin_cos();
        let place = |x: f32, y: f32| {
            Point::new(self.at.x + x * cos - y * sin, self.at.y + x * sin + y * cos)
        };
        [
            place(from, -half),
            place(to, -half),
            place(to, half),
            place(from, half),
        ]
    }

    pub fn draw(&self, frame: &mut Frame) {
        let align = match self.hold {
            Hold::Middle => iced::advanced::text::Alignment::Center,
            Hold::Start => iced::advanced::text::Alignment::Left,
            Hold::End => iced::advanced::text::Alignment::Right,
        };
        let text = canvas::Text {
            content: self.text.clone(),
            position: Point::ORIGIN,
            // iced puts a line that is read from the right at the end of its room: its
            // own width keeps it in place.
            max_width: self.width.ceil() + 1.0,
            color: self.color,
            size: self.size.into(),
            font: self.font,
            align_x: align,
            align_y: alignment::Vertical::Center,
            shaping: iced::advanced::text::Shaping::Advanced,
            ..canvas::Text::default()
        };
        frame.with_save(|frame| {
            frame.translate(Vector::new(self.at.x, self.at.y));
            if self.turn != 0.0 {
                frame.rotate(self.turn);
            }
            frame.fill_text(text);
            if self.struck {
                let (from, to) = match self.hold {
                    Hold::Middle => (-self.width / 2.0, self.width / 2.0),
                    Hold::Start => (0.0, self.width),
                    Hold::End => (-self.width, 0.0),
                };
                let line =
                    canvas::Path::line(Point::new(from - 2.0, 0.0), Point::new(to + 2.0, 0.0));
                let stroke = canvas::Stroke::default()
                    .with_color(self.color)
                    .with_width((self.size * 0.09).max(1.2));
                frame.stroke(&line, stroke);
            }
        });
    }
}

/// What is written on one part.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub piece: usize,
    pub lines: Vec<Line>,
    /// The part it is written on, around `centre`.
    pub shape: Shape,
    pub centre: Point,
}

/// A part that may get its name.
pub struct Spot<'a> {
    /// In pixels of the window, around `centre`.
    pub shape: Shape,
    pub centre: Point,
    /// Radians, clockwise from the top.
    pub start: f32,
    pub sweep: f32,
    /// Pixels of the window.
    pub inner: f32,
    pub outer: f32,
    /// In the first ring.
    pub first: bool,
    /// In the first ring with nothing drawn inside.
    pub alone: bool,
    pub name: &'a str,
    pub size: String,
    pub ink: Color,
    /// It steps back: lighter words.
    pub quiet: bool,
    pub struck: bool,
    /// A place of the part that holds something else, such as "+62".
    pub keep_off: Option<Rectangle>,
    /// A shorter name, along the radius only, when the name does not fit there.
    pub short: Option<&'a str>,
}

/// The sizes and fonts of a dial.
#[derive(Debug, Clone, Copy)]
pub struct Type {
    pub bold: Font,
    pub medium: Font,
    /// The text scale: 1.25 in the window of main.png, 1 in those of half.png and
    /// short.png.
    pub scale: f32,
    /// The dial of a half or a quarter of a screen: the small sizes of the mock-up.
    pub small: bool,
    /// The size of the mock-up's pixel in this dial.
    pub unit: f32,
    /// Half of a joint between two parts.
    pub gap: f32,
    /// The least size of a text.
    pub least: f32,
}

impl Type {
    /// A size of the mock-up, in pixels of this window: `wide` in the window of
    /// main.png, `small` in those of half.png and short.png.
    pub fn px(&self, wide: f32, small: f32) -> f32 {
        if self.small {
            small * self.scale
        } else {
            wide * self.scale / 1.25
        }
    }
}

/// The widths of texts, measured once.
pub fn width(text: &str, font: Font, size: f32) -> f32 {
    measure(text, font, size, f32::MAX).width
}

/// One vertical axis for a block of words inside a shape: the place near `middle`
/// with the most air to its edge, and that air. `lines` are the middle of each line
/// from the axis, its half width and its half height. As kit.py `settle`.
pub fn settle(
    distance: impl Fn(f32, f32) -> f32,
    middle: Point,
    lines: &[(f32, f32, f32)],
    (dx, dy): (i32, i32),
    want: f32,
) -> (Point, f32) {
    let air_at = |x: f32, y: f32| {
        let mut least = f32::MAX;
        for (down, half_w, half_h) in lines {
            for sx in [-1.0, 0.0, 1.0] {
                for sy in [-1.0, 1.0] {
                    least = least.min(-distance(x + sx * half_w, y + down + sy * half_h));
                }
            }
        }
        least
    };
    let mut best = (middle, air_at(middle.x, middle.y), f32::MIN);
    for j in (-dy..=dy).step_by(2) {
        for i in -dx..=dx {
            let (x, y) = (middle.x + i as f32, middle.y + j as f32);
            let air = air_at(x, y);
            let score = air.min(want) - 0.06 * (i as f32).abs() - 0.10 * (j as f32).abs();
            if score > best.2 {
                best = (Point::new(x, y), air, score);
            }
        }
    }
    (best.0, best.1)
}

/// The name of a part, or `None` when nothing fits.
pub fn place(index: usize, spot: &Spot, kind: &Type) -> Option<Label> {
    let (cx, cy) = (spot.centre.x, spot.centre.y);
    let keep_off = spot.keep_off;
    let distance = |x: f32, y: f32| {
        let inside = spot.shape.distance(cx, cy, x, y);
        match keep_off {
            // Outside of the words that are already there.
            Some(off) => {
                let qx = (x - off.center_x()).abs() - off.width / 2.0;
                let qy = (y - off.center_y()).abs() - off.height / 2.0;
                let to_box = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0);
                inside.max(-to_box)
            }
            None => inside,
        }
    };
    // Whether lines keep off what is already written on the part.
    let is_free = |lines: &[Line]| {
        keep_off.is_none_or(|off| {
            let (left, top, right, bottom) = (off.x, off.y, off.x + off.width, off.y + off.height);
            let corners = [
                Point::new(left, top),
                Point::new(right, top),
                Point::new(right, bottom),
                Point::new(left, bottom),
            ];
            lines.iter().all(|line| !meet(&line.corners(), &corners))
        })
    };
    let middle_angle = spot.start + spot.sweep / 2.0;
    let middle_radius = f32::midpoint(spot.inner, spot.outer);
    let on =
        |radius: f32, angle: f32| Point::new(cx + radius * angle.sin(), cy - radius * angle.cos());
    let middle = on(middle_radius, middle_angle);
    let name_font = if spot.quiet { kind.medium } else { kind.bold };
    let line = |text: &str, at: Point, size: f32, font: Font, turn: f32, hold: Hold| Line {
        text: text.to_string(),
        at,
        size,
        font,
        color: spot.ink,
        turn,
        hold,
        struck: spot.struck,
        width: width(text, font, size),
    };

    // Two lines, from the largest size.
    let sizes: &[f32] = match (spot.first, kind.small) {
        (true, false) => &[30.0, 26.0, 22.0, 20.0],
        (false, false) => &[22.0, 20.0, 18.0, 17.0],
        (true, true) => &[21.0, 19.0, 17.0],
        (false, true) => &[17.0, 16.0, 15.0],
    };
    let wanted = if kind.small { 6.0 } else { 9.0 };
    for big in sizes {
        let big = kind.px(*big, *big);
        let part = if spot.first { 0.80 } else { 0.86 };
        let sub = (big * part).round().max(kind.least);
        let name_width = width(spot.name, name_font, big);
        let size_width = width(&spot.size, kind.medium, sub);
        let lines = [
            (-big * 0.52, name_width / 2.0, big * 0.42),
            (sub * 0.72, size_width / 2.0, sub * 0.42),
        ];
        let (at, air) = settle(distance, middle, &lines, (10, 8), 12.0);
        if air >= wanted {
            let name = line(
                spot.name,
                Point::new(at.x, at.y - big * 0.52),
                big,
                name_font,
                0.0,
                Hold::Middle,
            );
            let mut size = line(
                &spot.size,
                Point::new(at.x, at.y + sub * 0.72),
                sub,
                kind.medium,
                0.0,
                Hold::Middle,
            );
            size.struck = false;
            return Some(Label {
                piece: index,
                lines: vec![name, size],
                shape: spot.shape.clone(),
                centre: spot.centre,
            });
        }
    }

    let both = format!("{} {}", spot.name, spot.size);
    // A small dial writes the outer ring along its arc.
    if kind.small && !spot.first && spot.outer - spot.inner > 26.0 * kind.unit.max(0.6) {
        let size = kind.px(15.0, 15.0);
        for words in [&both, &spot.name.to_string()] {
            let letters = around(
                words,
                spot.centre,
                middle_radius,
                middle_angle,
                size,
                kind.medium,
            );
            let used: f32 = letters.iter().map(|one| one.1).sum();
            let room = spot.sweep * middle_radius - 18.0 * kind.unit.max(0.6);
            let lines: Vec<Line> = letters
                .into_iter()
                .filter(|(letter, ..)| !letter.trim().is_empty())
                .map(|(letter, advance, at, turn)| Line {
                    width: advance,
                    ..line(&letter, at, size, kind.medium, turn, Hold::Middle)
                })
                .collect();
            if used <= room && is_free(&lines) {
                return Some(Label {
                    piece: index,
                    lines,
                    shape: spot.shape.clone(),
                    centre: spot.centre,
                });
            }
        }
    }

    // Along the radius, the size first to go.
    let sizes: &[f32] = if kind.small {
        &[16.0, 15.0]
    } else {
        &[20.0, 19.0, 18.0, 17.0, 16.0]
    };
    let end = spot.outer - if spot.alone { 14.0 } else { 11.0 } * kind.unit;
    let mut all = vec![both.clone(), spot.name.to_string()];
    if let Some(short) = spot.short {
        all.extend([format!("{short} {}", spot.size), short.to_string()]);
    }
    for words in &all {
        for size in sizes {
            let size = kind.px(*size, *size).max(kind.least);
            let long = width(words, kind.medium, size);
            let chord = 2.0 * (end - long) * (spot.sweep / 2.0).min(1.5).sin() - 2.0 * kind.gap;
            let need = size
                * if *words == both || !kind.small {
                    1.12
                } else {
                    1.0
                };
            if long <= end - spot.inner - 8.0 * kind.unit && chord >= need {
                let at = on(end, middle_angle);
                let degrees = middle_angle.to_degrees();
                // It reads from the outside in on the left, from the inside out on
                // the right.
                let (turn, hold) = if degrees > 180.0 {
                    ((degrees + 90.0 - 360.0).to_radians(), Hold::Start)
                } else {
                    ((degrees - 90.0).to_radians(), Hold::End)
                };
                let one = line(words, at, size, kind.medium, turn, hold);
                if !is_free(std::slice::from_ref(&one)) {
                    continue;
                }
                return Some(Label {
                    piece: index,
                    lines: vec![one],
                    shape: spot.shape.clone(),
                    centre: spot.centre,
                });
            }
        }
    }
    None
}

/// Whether words around the circle at `angle` are turned upside down to stay upright.
pub fn is_upside_down(angle: f32) -> bool {
    let degrees = angle.to_degrees().rem_euclid(360.0);
    (90.0..270.0).contains(&degrees)
}

/// Words along a circle of `radius`, centred on `angle`: each letter with its advance,
/// its place and its turn. Upright on both halves of the circle.
pub fn around(
    words: &str,
    centre: Point,
    radius: f32,
    angle: f32,
    size: f32,
    font: Font,
) -> Vec<(String, f32, Point, f32)> {
    let flip = is_upside_down(angle);
    let advances: Vec<(String, f32)> = words
        .chars()
        .map(|letter| {
            let letter = letter.to_string();
            let advance = advance(&letter, font, size);
            (letter, advance)
        })
        .collect();
    let total: f32 = advances.iter().map(|one| one.1).sum();
    let direction = if flip { -1.0 } else { 1.0 };
    let mut along = -total / 2.0;
    advances
        .into_iter()
        .map(|(letter, advance)| {
            let middle = along + advance / 2.0;
            along += advance;
            let at_angle = angle + direction * middle / radius;
            let at = Point::new(
                centre.x + radius * at_angle.sin(),
                centre.y - radius * at_angle.cos(),
            );
            let turn = at_angle + if flip { std::f32::consts::PI } else { 0.0 };
            (letter, advance, at, turn)
        })
        .collect()
}

/// The width of one letter, kept: words around the circle are written letter by letter
/// at every frame.
fn advance(letter: &str, font: Font, size: f32) -> f32 {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static KEPT: RefCell<HashMap<(String, u64, u32), f32>> = RefCell::new(HashMap::new());
    }
    let mut hasher = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(&font, &mut hasher);
    let key = (
        letter.to_string(),
        std::hash::Hasher::finish(&hasher),
        size.to_bits(),
    );
    KEPT.with(|kept| {
        if let Some(width) = kept.borrow().get(&key) {
            return *width;
        }
        // A space measures nothing alone: half of two letters around it.
        let width = if letter.trim().is_empty() {
            width("a a", font, size) - width("aa", font, size)
        } else {
            width(letter, font, size)
        };
        let mut kept = kept.borrow_mut();
        if kept.len() > 4096 {
            kept.clear();
        }
        kept.insert(key, width);
        width
    })
}

/// Whether two boxes share some of their inside (their corners in turn).
pub fn meet(one: &[Point; 4], two: &[Point; 4]) -> bool {
    let axes = |corners: &[Point; 4]| {
        [0, 1].map(|index| {
            let (a, b) = (corners[index], corners[index + 1]);
            (b.y - a.y, a.x - b.x)
        })
    };
    let spread = |corners: &[Point; 4], (ax, ay): (f32, f32)| {
        let values = corners.map(|corner| corner.x * ax + corner.y * ay);
        let low = values.iter().copied().fold(f32::MAX, f32::min);
        let high = values.iter().copied().fold(f32::MIN, f32::max);
        (low, high)
    };
    axes(one).into_iter().chain(axes(two)).all(|axis| {
        let (a0, a1) = spread(one, axis);
        let (b0, b1) = spread(two, axis);
        // A shared edge is not a meeting.
        let length = axis.0.hypot(axis.1).max(1e-6);
        (a1.min(b1) - a0.max(b0)) / length > 0.5
    })
}
