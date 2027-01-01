//! The commands of the cadran: eight keys in four groups, in a housing that wraps
//! the dial on its left (the crown), or on a straight rail beside a list or in a short
//! window, or in a row at the bottom of a narrow one. One part, drawn with the
//! painter: rest, hover, pressed, keyboard, the view on screen, the page that is
//! open, and off.

use super::controls::plate_ring;
use super::icons;
use super::look::Look;
use super::metal::{self, Paint, Shape, Sheet, relief};
use super::plan::Keys;
use super::press::{Press, Status, Tip};
use super::tones::Face;
use iced::widget::canvas::{self, Frame, Path, Stroke};
use iced::widget::{Space, pin, stack};
use iced::{Element, Point, Rectangle, Size, alignment};

/// How many keys each group holds, from the top.
pub const GROUPS: [usize; 4] = [2, 3, 2, 1];

/// One key: its icon, its word and second line, how it stands, and what it does.
#[derive(Debug, Clone)]
pub struct Key<Message> {
    pub icon: &'static str,
    pub word: String,
    /// A second, smaller line. Empty for none.
    pub more: String,
    /// Rest, View (the view on screen), Page (the page that is open) or Off.
    pub face: Face,
    pub message: Option<Message>,
}

/// The keys in `keys`'s place, around a dial at `centre` of radius `radius`.
pub fn view<'a, Message: Clone + 'a>(
    look: &Look,
    centre: Point,
    radius: f32,
    keys: Keys,
    list: Vec<Key<Message>>,
) -> Element<'a, Message> {
    match keys {
        Keys::Crown {
            inner,
            outer,
            from,
            edge,
            key,
            gap,
            small,
        } => crown(
            look,
            Ring {
                centre,
                inner,
                outer,
                from: from.min(radius - 1.0),
                edge,
                key,
                gap,
                small,
            },
            list,
        ),
        Keys::Rail { at, words } => rail(look, at, words, list, true),
        Keys::Row { at } => rail(look, at, false, list, false),
    }
}

/// The geometry of the crown.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ring {
    centre: Point,
    inner: f32,
    outer: f32,
    from: f32,
    edge: f32,
    key: f32,
    gap: f32,
    small: bool,
}

impl Ring {
    /// The angles of the ends of the crown, centred on the left.
    fn ends(&self) -> (f32, f32) {
        let half = (8.0 * self.key + 3.0 * self.gap) / 2.0;
        (270.0 - half, 270.0 + half)
    }

    /// The start and end angles of each key, from the top.
    fn keys(&self) -> Vec<(f32, f32)> {
        let (_, mut a) = self.ends();
        let mut all = Vec::new();
        for count in GROUPS {
            for _ in 0..count {
                all.push((a - self.key, a));
                a -= self.key;
            }
            a -= self.gap;
        }
        all
    }

    /// The space between the walls of the housing and its keys.
    fn wall(&self) -> f32 {
        (self.edge - self.outer) / 2.0
    }

    fn corner(&self) -> f32 {
        if self.small { 24.0 } else { 32.0 }
    }

    /// The shape of key `index`: its sector, cut by the rounded ends of the crown.
    fn shape(&self, index: usize, (a0, a1): (f32, f32)) -> Shape {
        // The views (circle, list, large files) touch each other.
        let joint = if (2..5).contains(&index) { 1.2 } else { 2.6 };
        let (start, end) = self.ends();
        let ends = Shape::sector(self.inner, self.outer, start, end, 0.0, self.corner());
        Shape::sector(self.inner, self.outer, a0, a1, joint, 7.0).meet(ends)
    }
}

/// A point at `radius` and `angle` (degrees, clockwise from the top) from `centre`.
pub fn polar(centre: Point, radius: f32, angle: f32) -> Point {
    let (sin, cos) = angle.to_radians().sin_cos();
    Point::new(centre.x + radius * sin, centre.y - radius * cos)
}

/// The box around a ring sector.
fn sector_box(centre: Point, r0: f32, r1: f32, a0: f32, a1: f32) -> Rectangle {
    let mut points = Vec::new();
    for step in 0..=16 {
        let angle = a0 + (a1 - a0) * step as f32 / 16.0;
        points.push(polar(centre, r0, angle));
        points.push(polar(centre, r1, angle));
    }
    let left = points.iter().map(|p| p.x).fold(f32::MAX, f32::min);
    let right = points.iter().map(|p| p.x).fold(f32::MIN, f32::max);
    let top = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let bottom = points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    Rectangle::new(
        Point::new(left.floor(), top.floor()),
        Size::new((right - left).ceil() + 1.0, (bottom - top).ceil() + 1.0),
    )
}

fn crown<'a, Message: Clone + 'a>(
    look: &Look,
    ring: Ring,
    list: Vec<Key<Message>>,
) -> Element<'a, Message> {
    let tones = look.tones;
    let flat = look.strong;
    let scale = metal::scale();
    let (start, end) = ring.ends();
    let e = if ring.small { 1.3 } else { 1.1 };
    let housing = sector_box(
        ring.centre,
        ring.from,
        ring.edge,
        start - 2.0 * e,
        end + 2.0 * e,
    );
    let margin = 62.0;
    let area = housing.expand(margin);
    let key = (
        metal::Kind::Housing,
        tones.key(),
        flat,
        [
            ring.centre.x,
            ring.centre.y,
            ring.inner,
            ring.outer,
            ring.from,
            ring.edge,
            ring.key,
        ]
        .map(metal::quarter),
        metal::quarter(scale),
    );
    let handle = metal::picture(key, || {
        let mut sheet = Sheet::new(tones, flat, area, ring.centre, scale);
        let corner = ring.corner();
        let case = Shape::sector(
            ring.from,
            ring.edge,
            start - 2.0 * e,
            end + 2.0 * e,
            0.0,
            corner + 12.0,
        );
        let case_paint = Paint {
            brush: 0.9,
            bevel: 1.2,
            shadow: 0.8,
            reach: 24.0,
            drop: 10.0,
            ..Paint::default()
        };
        sheet.paint(&case, tones.case, case_paint);
        let hollow = Shape::sector(
            ring.from,
            ring.outer + ring.wall(),
            start - e,
            end + e,
            0.0,
            corner + 6.0,
        );
        let hollow_paint = Paint {
            brush: 0.0,
            sunk: true,
            reach: 8.0,
            drop: 3.0,
            ..Paint::default()
        };
        sheet.paint(&hollow, tones.well, hollow_paint);
        sheet
    });
    let mut layers = stack![metal::Shown {
        handle,
        at: area,
        opacity: 1.0,
    }];
    let angles = ring.keys();
    // The eight keys say the same amount: the second lines go first, then the words,
    // for all of them at once.
    let fits = |said: Said| {
        let small = ring.small || said == Said::Small;
        let air = look.px(if small { 4.8 } else { 7.2 });
        angles
            .iter()
            .zip(&list)
            .enumerate()
            .all(|(index, (a, key))| {
                let more = if said == Said::All {
                    key.more.as_str()
                } else {
                    ""
                };
                settled(look, ring, index, *a, &key.word, more, small).1 >= air
            })
    };
    let said = [Said::All, Said::Word, Said::Small]
        .into_iter()
        .find(|said| fits(*said))
        .unwrap_or(Said::Icon);
    for (index, (angles, key)) in angles.into_iter().zip(list).enumerate() {
        layers = layers.push(crown_key(look, ring, index, angles, key, said));
    }
    layers.into()
}

/// What the keys of a crown say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Said {
    /// The word and its second line.
    All,
    Word,
    /// The word in the smaller size of half a monitor.
    Small,
    /// The icon only, and the words in a tip.
    Icon,
}

/// The words of a key, from its middle: the icon, the word on one or two lines, the
/// second line. Gives the size of the block too.
struct Words {
    icon: f32,
    word: f32,
    more: f32,
    lines: Vec<String>,
    /// The middle of each part, from the middle of the block.
    middles: Vec<f32>,
    /// Half the width and half the height of each part, for the room it needs.
    halves: Vec<(f32, f32)>,
    width: f32,
    height: f32,
}

fn words_of(look: &Look, word: &str, more: &str, small: bool) -> Words {
    let (icon, size, second) = if small {
        (27.0, 15.0, 12.0)
    } else {
        (28.8, 16.0, 12.0)
    };
    let (icon, size, second) = (
        look.px(icon),
        look.px(size).round(),
        look.px(second).round(),
    );
    let lines: Vec<String> = if word.chars().count() > 11 {
        word.split_whitespace().map(str::to_string).collect()
    } else {
        vec![word.to_string()]
    };
    let has_more = !more.is_empty() && !small;
    let mut heights = vec![icon];
    heights.extend(lines.iter().map(|_| size * 0.84));
    let mut gaps = vec![size * 0.6];
    gaps.extend(lines.iter().skip(1).map(|_| size * 0.42));
    if has_more {
        heights.push(second * 0.84);
        gaps.push(second * 0.56);
    }
    let total: f32 = heights.iter().sum::<f32>() + gaps.iter().take(heights.len() - 1).sum::<f32>();
    let mut middles = Vec::new();
    let mut y = -total / 2.0;
    for (index, height) in heights.iter().enumerate() {
        middles.push(y + height / 2.0);
        y += height + gaps.get(index).copied().unwrap_or(0.0);
    }
    let measure =
        |text: &str, size: f32| super::fit::measure(text, look.typo.bold, size, f32::MAX).width;
    let mut halves = vec![(icon / 2.0, icon / 2.0)];
    halves.extend(
        lines
            .iter()
            .map(|line| (measure(line, size) / 2.0, size * 0.42)),
    );
    if has_more {
        halves.push((measure(more, second) / 2.0, second * 0.42));
    }
    let width = halves
        .iter()
        .map(|(half, _)| 2.0 * half)
        .fold(0.0, f32::max);
    Words {
        icon,
        word: size,
        more: if has_more { second } else { 0.0 },
        lines,
        middles,
        halves,
        width,
        height: total,
    }
}

/// Draws the icon and the words of a key with their middle at `at`. `icon_only`:
/// the words are in the tip.
#[expect(clippy::too_many_arguments, reason = "the parts of one key")]
fn draw_words(
    frame: &mut Frame,
    look: &Look,
    words: &Words,
    at: Point,
    face: Face,
    more: &str,
    icon: &str,
    icon_only: bool,
) {
    let t = &look.tones;
    let ink = t.words_on(face);
    let icon_color = t.icon_on(face);
    if icon_only {
        icons::draw(frame, icon, at, words.icon, look.px(1.9), icon_color);
        return;
    }
    icons::draw(
        frame,
        icon,
        Point::new(at.x, at.y + words.middles[0]),
        words.icon,
        look.px(1.9),
        icon_color,
    );
    let font = if matches!(face, Face::View | Face::Page) {
        look.typo.bold
    } else {
        look.typo.medium
    };
    for (line, middle) in words.lines.iter().zip(&words.middles[1..]) {
        frame.fill_text(canvas::Text {
            content: line.clone(),
            position: Point::new(at.x, at.y + middle),
            color: ink,
            size: iced::Pixels(words.word),
            font,
            align_x: iced::widget::text::Alignment::Center,
            align_y: alignment::Vertical::Center,
            ..canvas::Text::default()
        });
    }
    if words.more > 0.0
        && let Some(middle) = words.middles.last()
    {
        let soft = t.soft_on(t.face(face));
        frame.fill_text(canvas::Text {
            content: more.to_string(),
            position: Point::new(at.x, at.y + middle),
            color: if face == Face::Off { ink } else { soft },
            size: iced::Pixels(words.more),
            font: look.typo.regular,
            align_x: iced::widget::text::Alignment::Center,
            align_y: alignment::Vertical::Center,
            ..canvas::Text::default()
        });
    }
}

/// The place of a block of words inside a key with the most air around it, near its
/// middle (kit.py `settle`), and that air.
/// Where the words of key `index` sit in it and the air they keep, as `settle` finds
/// them. Kept for the next frames: it measures the key at 400 places, and the crown
/// asks for the eight keys up to four times in each view (8.7 ms a view, in release).
fn settled(
    look: &Look,
    ring: Ring,
    index: usize,
    (a0, a1): (f32, f32),
    word: &str,
    more: &str,
    small: bool,
) -> (Point, f32) {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::hash::{Hash, Hasher};
    thread_local! {
        static KEPT: RefCell<HashMap<u64, (Point, f32)>> = RefCell::new(HashMap::new());
    }
    let mut hasher = std::hash::DefaultHasher::new();
    let Ring {
        centre,
        inner,
        outer,
        from,
        edge,
        key,
        gap,
        small: small_ring,
    } = ring;
    [
        centre.x,
        centre.y,
        inner,
        outer,
        from,
        edge,
        key,
        gap,
        a0,
        a1,
        look.typo.scale,
    ]
    .map(f32::to_bits)
    .hash(&mut hasher);
    (small_ring, index, word, more, small, look.typo.bold).hash(&mut hasher);
    let known = hasher.finish();
    if let Some(found) = KEPT.with_borrow(|kept| kept.get(&known).copied()) {
        return found;
    }
    let words = words_of(look, word, more, small);
    let middle = polar(centre, (inner + outer) / 2.0, (a0 + a1) / 2.0);
    let found = settle(
        &ring.shape(index, (a0, a1)),
        centre,
        middle,
        &words,
        look.typo.scale,
    );
    KEPT.with_borrow_mut(|kept| {
        // Windows of many sizes, one after the other: the oldest go at once.
        if kept.len() >= 4096 {
            kept.clear();
        }
        kept.insert(known, found);
    });
    found
}

fn settle(shape: &Shape, centre: Point, middle: Point, words: &Words, scale: f32) -> (Point, f32) {
    let air_at = |at: Point| {
        let mut least = f32::MAX;
        for (middle, (half_w, half_h)) in words.middles.iter().zip(&words.halves) {
            for sx in [-1.0, 0.0, 1.0] {
                for sy in [-1.0, 1.0] {
                    let (x, y) = (at.x + sx * half_w, at.y + middle + sy * half_h);
                    least = least.min(-shape.distance(centre.x, centre.y, x, y));
                }
            }
        }
        least
    };
    let step = 2.0 * scale.max(0.5);
    let mut best = (middle, air_at(middle), f32::MIN);
    for j in -6..=6 {
        for i in -15..=15 {
            let at = Point::new(middle.x + i as f32 * step, middle.y + j as f32 * step);
            let air = air_at(at);
            let score = air.min(26.0 * scale)
                - 0.06 * (i as f32 * step).abs()
                - 0.10 * (j as f32 * step).abs();
            if score > best.2 {
                best = (at, air, score);
            }
        }
    }
    (best.0, best.1)
}

/// The tip of a key whose words are not shown.
fn tip_of(look: &Look, word: &str, more: &str) -> Tip {
    let text = if more.is_empty() {
        word.to_string()
    } else {
        format!("{word}, {more}")
    };
    Tip {
        text,
        font: look.typo.medium,
        size: look.px(13.0).round(),
        ink: look.tones.ink,
        card: look.tones.raised,
        edge: look.tones.line,
    }
}

/// The plates of a key in a state: its face, then the hover face over it. `placed`
/// is where the plan puts the key: the window may have moved it (an error takes a
/// band at the top), and the pictures, painted in the plan's places, move with it.
fn key_plates(
    look: &Look,
    shape: Shape,
    centre: Point,
    area: Rectangle,
    placed: Rectangle,
    face: Face,
) -> impl Fn(&mut iced::Renderer, Rectangle, Status) + use<> {
    let look = *look;
    move |renderer, bounds, status| {
        let shown = area + (bounds.position() - placed.position());
        let tones = look.tones;
        let flat = look.strong;
        let scale = metal::scale();
        let draw = |renderer: &mut iced::Renderer, state: Face, opacity: f32| {
            let key = (
                metal::Kind::Key,
                tones.key(),
                flat,
                format!("{shape:?}"),
                [centre.x, centre.y, area.x, area.y].map(metal::quarter),
                state,
                metal::quarter(scale),
            );
            let handle = metal::picture(key, || {
                let mut sheet = Sheet::new(tones, flat, area, centre, scale);
                let paint: Paint = relief(&tones, state);
                sheet.paint(&shape, tones.face(state), paint);
                sheet
            });
            metal::show(renderer, &handle, shown, opacity);
        };
        let state = match face {
            Face::Off => Face::Off,
            _ if status.pressed => Face::Pressed,
            other => other,
        };
        draw(renderer, state, 1.0);
        if matches!(state, Face::Rest | Face::Page) && status.hover > 0.0 {
            draw(
                renderer,
                Face::Hover,
                status.hover * if state == Face::Page { 0.5 } else { 1.0 },
            );
        }
    }
}

fn crown_key<'a, Message: Clone + 'a>(
    look: &Look,
    ring: Ring,
    index: usize,
    (a0, a1): (f32, f32),
    key: Key<Message>,
    said: Said,
) -> Element<'a, Message> {
    let look = *look;
    let shape = ring.shape(index, (a0, a1));
    let bounds = sector_box(ring.centre, ring.inner, ring.outer, a0, a1);
    let area = bounds.expand(34.0);
    let second = if said == Said::All {
        key.more.as_str()
    } else {
        ""
    };
    let small = ring.small || said == Said::Small;
    let words = words_of(&look, &key.word, second, small);
    // At least 9 pixels of air to the edge (6 in a small crown), or only the icon:
    // `crown` measured it for all the keys.
    let (middle, _) = settled(&look, ring, index, (a0, a1), &key.word, second, small);
    let icon_only = said == Said::Icon;
    let at = Point::new(middle.x - bounds.x, middle.y - bounds.y);
    let face = key.face;
    let outline = sector_outline(
        ring.centre,
        ring.inner + 1.5,
        ring.outer - 1.5,
        a0,
        a1,
        Point::new(bounds.x, bounds.y),
    );
    let lamp = (face == Face::View).then(|| {
        let radius = ring.inner
            + if ring.small { 8.0 } else { 11.0 } * look.typo.scale
                / if ring.small { 1.0 } else { 1.25 };
        let from = a1 - (a1 - a0) * 0.78;
        let to = a1 - (a1 - a0) * 0.22;
        arc_path(
            ring.centre,
            radius,
            from,
            to,
            Point::new(bounds.x, bounds.y),
        )
    });
    let (word, more, icon) = (key.word.clone(), key.more.clone(), key.icon);
    let centre = ring.centre;
    let hit = shape.clone();
    let mut press = Press::new(Space::new(), move |frame: &mut Frame, status: Status| {
        draw_words(frame, &look, &words, at, face, &more, icon, icon_only);
        if let Some(lamp) = &lamp {
            let width = look.px(if ring.small { 3.2 } else { 4.0 });
            frame.stroke(
                lamp,
                Stroke::default()
                    .with_color(look.tones.accent)
                    .with_width(width),
            );
        }
        if status.focused {
            let width = if look.strong { 3.5 } else { 3.0 };
            frame.stroke(
                &outline,
                Stroke::default()
                    .with_color(look.tones.ink)
                    .with_width(width),
            );
        }
    })
    .shape(move |point| {
        hit.distance(centre.x, centre.y, point.x + bounds.x, point.y + bounds.y) <= 0.0
    })
    .under(key_plates(&look, shape, ring.centre, area, bounds, face))
    .on_press_maybe(key.message)
    .width(bounds.width)
    .height(bounds.height);
    if icon_only {
        press = press.tip(tip_of(&look, &word, &key.more));
    }
    pin(press).x(bounds.x).y(bounds.y).into()
}

/// The outline of a sector, from `origin`.
fn sector_outline(centre: Point, r0: f32, r1: f32, a0: f32, a1: f32, origin: Point) -> Path {
    Path::new(|path| {
        let shift = |p: Point| Point::new(p.x - origin.x, p.y - origin.y);
        let steps = 16;
        let gap = 2.6;
        let (a0, a1) = (a0 + gap / r1.max(1.0) * 57.3, a1 - gap / r1.max(1.0) * 57.3);
        path.move_to(shift(polar(centre, r1, a0)));
        for step in 1..=steps {
            path.line_to(shift(polar(
                centre,
                r1,
                a0 + (a1 - a0) * step as f32 / steps as f32,
            )));
        }
        for step in (0..=steps).rev() {
            path.line_to(shift(polar(
                centre,
                r0,
                a0 + (a1 - a0) * step as f32 / steps as f32,
            )));
        }
        path.close();
    })
}

/// An arc from `a0` to `a1`, from `origin`.
fn arc_path(centre: Point, radius: f32, a0: f32, a1: f32, origin: Point) -> Path {
    Path::new(|path| {
        let steps = 12;
        for step in 0..=steps {
            let p = polar(centre, radius, a0 + (a1 - a0) * step as f32 / steps as f32);
            let p = Point::new(p.x - origin.x, p.y - origin.y);
            if step == 0 {
                path.move_to(p);
            } else {
                path.line_to(p);
            }
        }
    })
}

/// The housing unrolled: the same keys in the same order, on a rail (`upright`) or
/// in a row.
fn rail<'a, Message: Clone + 'a>(
    look: &Look,
    at: Rectangle,
    words: bool,
    list: Vec<Key<Message>>,
    upright: bool,
) -> Element<'a, Message> {
    let tones = look.tones;
    let flat = look.strong;
    let scale = metal::scale();
    let (wall, _) = rail_walls(look, at, words);
    let area = at.expand(48.0);
    let key = (
        metal::Kind::Housing,
        tones.key(),
        flat,
        upright,
        [at.x, at.y, at.width, at.height].map(metal::quarter),
        metal::quarter(scale),
    );
    let centre = Point::new(at.x - 6000.0, at.center_y());
    let handle = metal::picture(key, || {
        let mut sheet = Sheet::new(tones, flat, area, centre, scale);
        let case = Paint {
            brush: 0.9,
            bevel: 1.2,
            shadow: 0.8,
            reach: 20.0,
            drop: 8.0,
            ..Paint::default()
        };
        sheet.paint(&Shape::rounded(at, 20.0), tones.case, case);
        let hollow = Paint {
            brush: 0.0,
            sunk: true,
            reach: 8.0,
            drop: 3.0,
            ..Paint::default()
        };
        sheet.paint(&Shape::rounded(at.shrink(wall), 15.0), tones.well, hollow);
        sheet
    });
    let mut layers = stack![metal::Shown {
        handle,
        at: area,
        opacity: 1.0,
    }];
    let boxes = rail_boxes(look, at, words, upright);
    // Words on every key, or on none.
    let air = look.px(9.0) * 2.0;
    let words = words
        && boxes.iter().zip(&list).all(|(bounds, key)| {
            let words = words_of(look, &key.word, &key.more, false);
            words.width + air <= bounds.width && words.height + air <= bounds.height
        });
    for (bounds, key) in boxes.into_iter().zip(list) {
        layers = layers.push(box_key(look, bounds, centre, words, upright, key));
    }
    layers.into()
}

/// The walls of a rail, and the room between them and its keys.
fn rail_walls(look: &Look, at: Rectangle, words: bool) -> (f32, f32) {
    let s = look.typo.scale;
    let wall = if words { 8.0 } else { 5.0 } * s.min(at.width / if words { 152.0 } else { 74.0 });
    (wall, wall + if words { 6.0 } else { 4.0 })
}

/// The places of the eight keys of a rail, from the top or from the left.
fn rail_boxes(look: &Look, at: Rectangle, words: bool, upright: bool) -> Vec<Rectangle> {
    let s = look.typo.scale;
    let (_, inset) = rail_walls(look, at, words);
    let group_gap = if words { 14.0 } else { 8.0 } * s.min(1.25);
    let long = if upright { at.height } else { at.width };
    let step = (long - 2.0 * inset - 3.0 * group_gap) / 8.0;
    let mut offset = inset;
    let mut index = 0;
    let mut all = Vec::new();
    for count in GROUPS {
        for _ in 0..count {
            let joint = if (2..5).contains(&index) { 1.2 } else { 2.6 };
            all.push(if upright {
                Rectangle::new(
                    Point::new(at.x + inset, at.y + offset + joint),
                    Size::new(at.width - 2.0 * inset, step - 2.0 * joint),
                )
            } else {
                Rectangle::new(
                    Point::new(at.x + offset + joint, at.y + inset),
                    Size::new(step - 2.0 * joint, at.height - 2.0 * inset),
                )
            });
            offset += step;
            index += 1;
        }
        offset += group_gap;
    }
    all
}

/// Where the keys stand: around the dial, or in a straight line. The motion from the
/// circle to a list goes from one to the other.
#[derive(Debug, Clone, PartialEq)]
pub enum Places {
    /// Radii from `centre`, and the angles of each key, clockwise from the top.
    Crown {
        centre: Point,
        inner: f32,
        outer: f32,
        keys: Vec<(f32, f32)>,
    },
    /// The boxes of the keys of a rail, from the top.
    Rail(Vec<Rectangle>),
    /// A row at the bottom of a narrow window: it does not move.
    Row,
}

pub fn places(look: &Look, centre: Point, radius: f32, keys: Keys) -> Places {
    match keys {
        Keys::Crown {
            inner,
            outer,
            from,
            edge,
            key,
            gap,
            small,
        } => {
            let ring = Ring {
                centre,
                inner,
                outer,
                from: from.min(radius - 1.0),
                edge,
                key,
                gap,
                small,
            };
            Places::Crown {
                centre,
                inner,
                outer,
                keys: ring.keys(),
            }
        }
        Keys::Rail { at, words } => Places::Rail(rail_boxes(look, at, words, true)),
        Keys::Row { .. } => Places::Row,
    }
}

fn box_key<'a, Message: Clone + 'a>(
    look: &Look,
    bounds: Rectangle,
    centre: Point,
    with_words: bool,
    upright: bool,
    key: Key<Message>,
) -> Element<'a, Message> {
    let look = *look;
    let bounds = Rectangle::new(
        Point::new(bounds.x.round(), bounds.y.round()),
        Size::new(
            bounds.width.round().max(1.0),
            bounds.height.round().max(1.0),
        ),
    );
    let shape = Shape::rounded(bounds, 7.0);
    let area = bounds.expand(34.0);
    let words = words_of(&look, &key.word, &key.more, false);
    let air = look.px(9.0) * 2.0;
    let icon_only =
        !with_words || words.width + air > bounds.width || words.height + air > bounds.height;
    let face = key.face;
    let (word, more, icon) = (key.word.clone(), key.more.clone(), key.icon);
    let icon_words = Words {
        icon: look.px(22.4),
        ..words_of(&look, "", "", false)
    };
    let at = Point::new(
        bounds.width / 2.0 - if face == Face::View { 2.0 } else { 0.0 },
        bounds.height / 2.0,
    );
    let mut press = Press::new(Space::new(), move |frame: &mut Frame, status: Status| {
        let shown = if icon_only { &icon_words } else { &words };
        draw_words(frame, &look, shown, at, face, &more, icon, icon_only);
        if face == Face::View {
            let thick = look.px(if icon_only { 3.2 } else { 4.0 });
            let line = if upright {
                let x = frame.width() - look.px(if icon_only { 7.0 } else { 9.0 });
                let half = frame.height() * 0.27;
                Path::line(
                    Point::new(x, frame.height() / 2.0 - half),
                    Point::new(x, frame.height() / 2.0 + half),
                )
            } else {
                let y = frame.height() - look.px(6.0);
                let half = frame.width() * 0.27;
                Path::line(
                    Point::new(frame.width() / 2.0 - half, y),
                    Point::new(frame.width() / 2.0 + half, y),
                )
            };
            frame.stroke(
                &line,
                Stroke::default()
                    .with_color(look.tones.accent)
                    .with_width(thick),
            );
        }
        if status.focused {
            plate_ring(frame, &look, 7.0);
        }
    })
    .under(key_plates(&look, shape, centre, area, bounds, face))
    .on_press_maybe(key.message)
    .width(bounds.width)
    .height(bounds.height);
    if icon_only {
        press = press.tip(tip_of(&look, &word, &key.more));
    }
    pin(press).x(bounds.x).y(bounds.y).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring() -> Ring {
        Ring {
            centre: Point::new(852.0, 740.0),
            inner: 640.0,
            outer: 806.0,
            from: 564.0,
            edge: 822.0,
            key: 10.35,
            gap: 1.5,
            small: false,
        }
    }

    /// Eight keys in four groups, centred on the left, from 313.65 down to 226.35.
    #[test]
    fn the_keys_follow_the_mock_up() {
        let keys = ring().keys();
        assert_eq!(keys.len(), 8);
        assert!((keys[0].1 - 313.65).abs() < 1e-3, "{keys:?}");
        assert!((keys[7].0 - 226.35).abs() < 1e-3, "{keys:?}");
        // The space between groups.
        assert!((keys[1].0 - keys[2].1 - 1.5).abs() < 1e-3);
        assert!((keys[4].0 - keys[5].1 - 1.5).abs() < 1e-3);
        assert!((keys[6].0 - keys[7].1 - 1.5).abs() < 1e-3);
    }

    /// Where two tilted keys share a box, a point belongs to one of them at most,
    /// and the middle of each belongs to it alone.
    #[test]
    fn a_tilted_key_never_takes_the_point_of_its_neighbour() {
        let ring = ring();
        let keys = ring.keys();
        let shapes: Vec<_> = keys
            .iter()
            .enumerate()
            .map(|(index, angles)| ring.shape(index, *angles))
            .collect();
        let on = |index: usize, point: Point| {
            shapes[index].distance(ring.centre.x, ring.centre.y, point.x, point.y) <= 0.0
        };
        for (index, (a0, a1)) in keys.iter().enumerate() {
            let middle = polar(
                ring.centre,
                (ring.inner + ring.outer) / 2.0,
                (a0 + a1) / 2.0,
            );
            assert!(on(index, middle), "key {index}");
            for other in (0..8).filter(|other| *other != index) {
                assert!(!on(other, middle), "{other} takes the middle of {index}");
            }
            // Next to the joint with the key below, on this side.
            if index < 7 {
                let near = polar(ring.centre, (ring.inner + ring.outer) / 2.0, a0 + 0.6);
                assert!(
                    !on(index + 1, near),
                    "{} takes a point of {index}",
                    index + 1
                );
            }
        }
        // The boxes of neighbours overlap: that is why the shape is asked.
        let first = sector_box(ring.centre, ring.inner, ring.outer, keys[0].0, keys[0].1);
        let second = sector_box(ring.centre, ring.inner, ring.outer, keys[1].0, keys[1].1);
        assert!(first.intersection(&second).is_some());
    }
}
