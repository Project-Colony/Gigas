//! The band of the dial unrolled under a list (list.png "the ruler"), and the motion
//! between the circle and a list: the crown and the band share one curvature, from
//! one over their radius to nothing, in 250 milliseconds. The rail and the ruler are
//! the same parts at curvature nought.
//!
//! The motion is drawn flat, as everything that moves (the plan's rule): the painted
//! metal comes once it stands still.

use super::crown::Places;
use super::dial::rim::{self, Band};
use super::icons;
use super::look::{Look, mix};
use super::metal::{self, Paint, Shape, Sheet};
use super::press::{Press, Status};
use super::ring::BAND;
use super::tones::Tones;
use colony_ui::effects_enabled;
use iced::advanced::image::Handle;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::{Duration, Instant};
use iced::widget::canvas::{self, Frame, Path, Stroke};
use iced::widget::{Space, pin};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, window};
use std::f32::consts::TAU;

/// How long the crown takes to become a rail, and back.
pub const LASTS: Duration = Duration::from_millis(250);

/// The ruler at `at`: its case, the hollow of what is free, this folder and the rest
/// of the disk, the graduation under them, the cut where what is used ends and the
/// words. `at` holds the case, 70 pixels of list.png high.
pub fn ruler<'a, Message: Clone + 'a>(
    look: &Look,
    at: Rectangle,
    band: Band,
    rest_words: String,
) -> Element<'a, Message> {
    let look = *look;
    let k = at.height / 70.0;
    let strip = strip_of(at);
    let total = band.total.max(1) as f32;
    let here = strip.width * (band.here as f32 / total).clamp(0.0, 1.0);
    let used = band
        .used
        .map(|used| strip.width * (used.max(band.here) as f32 / total).clamp(0.0, 1.0));
    let tones = look.tones;
    let flat = look.strong;
    let area = at.expand(40.0);
    let key = (
        metal::Kind::Ruler,
        tones.key(),
        flat,
        [at.x, at.y, at.width, at.height, here, used.unwrap_or(-1.0)].map(metal::quarter),
    );
    let words = [
        band.parts[0].words.clone(),
        rest_words,
        band.parts[2].words.clone(),
    ];
    let shorts = [
        band.parts[0].centre.label.clone(),
        band.parts[1].centre.label.clone(),
        band.parts[2].centre.label.clone(),
    ];
    let gib = f64::from(1u32 << 30);
    let total_gib = band.total as f64 / gib;
    let press = Press::new(Space::new(), move |frame: &mut Frame, _status: Status| {
        let t = &look.tones;
        let origin = Point::new(strip.x - at.x, strip.y - at.y);
        // The graduation: 1, 2 or 5 times a power of ten, at least 6 pixels apart.
        let step = rim::step(total_gib, strip.width / TAU);
        let (mut small, mut large) = (Vec::new(), Vec::new());
        let mut count = 0_u32;
        while f64::from(count) * step <= total_gib + 1e-9 {
            let x = origin.x + (f64::from(count) * step / total_gib) as f32 * strip.width;
            let is_large = count.is_multiple_of(10);
            let length = if is_large { 12.0 } else { 7.0 } * k;
            let line = (
                Point::new(x, origin.y + 42.0 * k),
                Point::new(x, origin.y + 42.0 * k + length),
            );
            if is_large {
                large.push(line);
            } else {
                small.push(line);
            }
            count += 1;
        }
        for (lines, color, width) in [
            (small, mix(t.case, t.ink, 0.42), 1.4),
            (large, mix(t.case, t.ink, 0.80), 2.2),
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
                    .with_width(width * k.max(0.6)),
            );
        }
        if let Some(used) = used {
            let x = origin.x + used;
            for (color, width, over) in [(t.free, 10.0, 0.0), (t.ink, 4.0, 1.0)] {
                let line = Path::line(
                    Point::new(x, origin.y - over),
                    Point::new(x, origin.y + 36.0 * k + over),
                );
                frame.stroke(
                    &line,
                    Stroke::default()
                        .with_color(color)
                        .with_width(width * k.max(0.6)),
                );
            }
        }
        // The words in the middle of their part, shorter or none where they do not fit.
        let size = (18.0 * k).round();
        let spans = [
            (0.0, here, t.on(t.here), look.typo.bold),
            (here, used.unwrap_or(here), t.on(t.rest), look.typo.medium),
            (
                used.unwrap_or(strip.width),
                strip.width,
                t.ink,
                look.typo.medium,
            ),
        ];
        for (((from, to, color, font), words), short) in spans.into_iter().zip(&words).zip(&shorts)
        {
            let room = to - from - 16.0 * k;
            let fits = |text: &str| {
                !text.is_empty() && super::fit::measure(text, font, size, f32::MAX).width <= room
            };
            let text = if fits(words) {
                words.clone()
            } else if fits(short) {
                short.clone()
            } else {
                continue;
            };
            frame.fill_text(canvas::Text {
                content: text,
                position: Point::new(origin.x + (from + to) / 2.0, origin.y + 18.0 * k),
                color,
                size: iced::Pixels(size),
                font,
                align_x: iced::widget::text::Alignment::Center,
                align_y: iced::alignment::Vertical::Center,
                ..canvas::Text::default()
            });
        }
    })
    .under(move |renderer: &mut Renderer, shown, _status| {
        let handle = metal::picture(key, || {
            let mut sheet = Sheet::new(
                tones,
                flat,
                area,
                Point::new(at.x + 6000.0, at.y + 20.0 * k),
                metal::scale(),
            );
            let case = Paint {
                brush: 0.6,
                shadow: 0.6,
                reach: 12.0 * k,
                drop: 5.0 * k,
                ..Paint::default()
            };
            sheet.paint(&Shape::rounded(at, 12.0 * k), tones.case, case);
            let hollow = Paint {
                brush: 0.0,
                sunk: true,
                reach: 5.0 * k,
                drop: 2.0 * k,
                ..Paint::default()
            };
            sheet.paint(
                &Shape::rounded(strip.expand(k), 6.0 * k),
                tones.free,
                hollow,
            );
            let part = Paint {
                brush: 0.5,
                ..Paint::default()
            };
            if here > 1.5 * k {
                let box_ =
                    Rectangle::new(strip.position(), Size::new(here - 1.5 * k, strip.height));
                sheet.paint(&Shape::rounded(box_, 5.0 * k), tones.here, part);
            }
            if let Some(used) = used.filter(|used| *used - here > 3.0 * k) {
                let box_ = Rectangle::new(
                    Point::new(strip.x + here + 1.5 * k, strip.y),
                    Size::new(used - here - 3.0 * k, strip.height),
                );
                sheet.paint(&Shape::rounded(box_, 5.0 * k), tones.rest, part);
            }
            sheet
        });
        // Painted in the plan's place: the window may have moved the ruler.
        metal::show(
            renderer,
            &handle,
            area + (shown.position() - at.position()),
            1.0,
        );
    })
    .width(at.width)
    .height(at.height);
    press.into()
}

/// The strip of the ruler in its case: 7 pixels of list.png in, 36 high.
fn strip_of(at: Rectangle) -> Rectangle {
    let k = at.height / 70.0;
    Rectangle::new(
        Point::new(at.x + 7.0 * k, at.y + 7.0 * k),
        Size::new((at.width - 14.0 * k).max(1.0), 36.0 * k),
    )
}

/// What the motion goes between, in the window.
#[derive(Debug, Clone)]
pub struct Ends {
    /// The keys around the dial, and on the rail beside the list.
    pub crown: Places,
    pub rail: Places,
    /// The key of the view on screen at the end, lit.
    pub view: usize,
    pub icons: [&'static str; 8],
    /// The middle of the dial and the size of the mock-up's pixel in it.
    pub centre: Point,
    pub unit: f32,
    /// The case of the ruler.
    pub ruler: Option<Rectangle>,
    /// This folder and what is used, as parts of the disk.
    pub here: f32,
    pub used: f32,
    /// What is covered while it moves: the dial or the list and what stands around.
    pub cover: Rectangle,
    pub ground: Handle,
    pub window: Rectangle,
}

/// The motion. `number` tells one from the next; `to_list` its direction.
pub struct Unroll {
    pub number: u64,
    pub to_list: bool,
    pub ends: Option<Ends>,
    pub tones: Tones,
    pub look: Look,
}

#[derive(Debug, Default)]
struct State {
    /// The motion being drawn, when it started, and the last frame.
    number: u64,
    start: Option<Instant>,
    now: Option<Instant>,
}

impl State {
    /// How far the motion is, from 0 to 1, while it runs.
    fn progress(&self) -> Option<f32> {
        let (start, now) = (self.start?, self.now?);
        let gone = now.saturating_duration_since(start);
        (gone < LASTS).then_some(gone.as_secs_f32() / LASTS.as_secs_f32())
    }
}

/// Slow at both ends.
fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn lerp(a: f32, b: f32, p: f32) -> f32 {
    a + (b - a) * p
}

/// A point of a strip that bends: `anchor` is where its length is counted from,
/// `bend` one over its radius, `towards` the side its centre is on (a unit vector),
/// `along` the way it goes at the anchor. `s` along it, `d` away from its centre.
#[derive(Debug, Clone, Copy)]
struct Bent {
    anchor: Point,
    bend: f32,
    towards: (f32, f32),
    along: (f32, f32),
}

impl Bent {
    fn at(&self, s: f32, d: f32) -> Point {
        let (tx, ty) = self.along;
        let (nx, ny) = self.towards;
        if self.bend.abs() < 1e-6 {
            return Point::new(
                self.anchor.x + tx * s - nx * d,
                self.anchor.y + ty * s - ny * d,
            );
        }
        let radius = 1.0 / self.bend;
        let centre = (self.anchor.x + nx * radius, self.anchor.y + ny * radius);
        let angle = s / radius;
        let (sin, cos) = angle.sin_cos();
        // From the centre to the anchor, turned by the angle.
        let (ox, oy) = (-nx, -ny);
        let (dx, dy) = (ox * cos + tx * sin, oy * cos + ty * sin);
        Point::new(centre.0 + (radius + d) * dx, centre.1 + (radius + d) * dy)
    }

    /// The piece of the strip from `s0` to `s1`, `d0` to `d1` away from the middle.
    fn piece(&self, (s0, s1): (f32, f32), (d0, d1): (f32, f32)) -> Path {
        Path::new(|path| {
            let steps = 14;
            for step in 0..=steps {
                let s = s0 + (s1 - s0) * step as f32 / steps as f32;
                let p = self.at(s, d1);
                if step == 0 {
                    path.move_to(p);
                } else {
                    path.line_to(p);
                }
            }
            for step in (0..=steps).rev() {
                let s = s0 + (s1 - s0) * step as f32 / steps as f32;
                path.line_to(self.at(s, d0));
            }
            path.close();
        })
    }
}

impl Unroll {
    /// Draws the crown and the band at `p`, 0 for the circle and 1 for the list.
    fn draw_at(&self, frame: &mut Frame, ends: &Ends, p: f32) {
        let t = &self.tones;
        let well = t.well;
        // The keys.
        if let (
            Places::Crown {
                centre,
                inner,
                outer,
                keys,
            },
            Places::Rail(boxes),
        ) = (&ends.crown, &ends.rail)
            && let (Some(first), Some(last)) = (boxes.first(), boxes.last())
        {
            let middle = (inner + outer) / 2.0;
            let rail_x = first.center_x();
            let rail_middle = (first.y + last.y + last.height) / 2.0;
            let bent = Bent {
                anchor: Point::new(
                    lerp(centre.x - middle, rail_x, p),
                    lerp(centre.y, rail_middle, p),
                ),
                bend: (1.0 - p) / middle,
                // The centre of the crown is on the right of its middle line, which
                // goes up from the left of the dial.
                towards: (1.0, 0.0),
                along: (0.0, -1.0),
            };
            let thick = lerp(outer - inner, first.width, p);
            let rad = |a: f32| (a - 270.0).to_radians() * middle;
            let (top, bottom) = (
                keys.first().map_or(0.0, |k| rad(k.1)),
                keys.last().map_or(0.0, |k| rad(k.0)),
            );
            let (rail_top, rail_bottom) =
                (rail_middle - first.y, rail_middle - (last.y + last.height));
            let wall = 10.0 * ends.unit.max(0.6);
            let housing = bent.piece(
                (
                    lerp(bottom, rail_bottom, p) - wall,
                    lerp(top, rail_top, p) + wall,
                ),
                (-thick / 2.0 - wall, thick / 2.0 + wall),
            );
            frame.fill(&housing, t.case);
            let hollow = bent.piece(
                (
                    lerp(bottom, rail_bottom, p) - wall * 0.5,
                    lerp(top, rail_top, p) + wall * 0.5,
                ),
                (-thick / 2.0 - wall * 0.5, thick / 2.0 + wall * 0.5),
            );
            frame.fill(&hollow, well);
            for (index, ((a0, a1), rect)) in keys.iter().zip(boxes).enumerate() {
                let s0 = lerp(rad(*a0), rail_middle - (rect.y + rect.height), p);
                let s1 = lerp(rad(*a1), rail_middle - rect.y, p);
                let shape = bent.piece((s0 + 1.5, s1 - 1.5), (-thick / 2.0, thick / 2.0));
                let face = if index == ends.view {
                    t.face(super::tones::Face::View)
                } else {
                    t.face(super::tones::Face::Rest)
                };
                frame.fill(&shape, face);
                frame.stroke(
                    &shape,
                    Stroke::default()
                        .with_color(mix(face, t.ink, 0.18))
                        .with_width(1.2),
                );
                let at = bent.at((s0 + s1) / 2.0, 0.0);
                let size = lerp(28.8, 22.4, p) * self.look.typo.scale / 1.25;
                icons::draw(
                    frame,
                    ends.icons[index],
                    at,
                    size,
                    self.look.px(1.9),
                    t.icon_on(super::tones::Face::Rest),
                );
            }
        }
        // The band.
        if let Some(ruler) = ends.ruler {
            let strip = strip_of(ruler);
            let (r0, r1) = (BAND.0 * ends.unit, BAND.1 * ends.unit);
            let middle = (r0 + r1) / 2.0;
            let bent = Bent {
                anchor: Point::new(
                    lerp(ends.centre.x, strip.x, p),
                    lerp(ends.centre.y - middle, strip.center_y(), p),
                ),
                bend: (1.0 - p) / middle,
                towards: (0.0, 1.0),
                along: (1.0, 0.0),
            };
            let long = lerp(TAU * middle, strip.width, p);
            let thick = lerp(r1 - r0, strip.height, p);
            let half = thick / 2.0;
            let whole = bent.piece((0.0, long), (-half - 3.0, half + 3.0));
            frame.fill(&whole, t.free);
            let here = ends.here * long;
            let used = ends.used.max(ends.here) * long;
            if here > 0.0 {
                frame.fill(&bent.piece((0.0, here - 1.0), (-half, half)), t.here);
            }
            if used > here + 2.0 {
                frame.fill(&bent.piece((here + 1.0, used - 1.0), (-half, half)), t.rest);
            }
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Unroll {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else {
            return;
        };
        let state = tree.state.downcast_mut::<State>();
        if state.number != self.number {
            state.number = self.number;
            // Reduced motion: it is at its end at once.
            state.start = (self.ends.is_some() && effects_enabled()).then_some(*now);
        }
        state.now = Some(*now);
        if state.progress().is_some() {
            shell.request_redraw();
        } else if state.start.take().is_some() {
            // The last frame of the motion: the metal takes its place.
            shell.request_redraw();
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let (Some(progress), Some(ends)) = (state.progress(), &self.ends) else {
            return;
        };
        let p = if self.to_list {
            ease(progress)
        } else {
            1.0 - ease(progress)
        };
        renderer.with_layer(ends.cover, |renderer| {
            metal::show(renderer, &ends.ground, ends.window, 1.0);
            // Shapes go under pictures in one layer: the moving parts need their own.
            renderer.with_layer(ends.cover, |renderer| {
                super::press::paint(renderer, ends.window, |frame| {
                    self.draw_at(frame, ends, p);
                });
            });
        });
    }
}

impl<'a, Message: 'a> From<Unroll> for Element<'a, Message> {
    fn from(unroll: Unroll) -> Self {
        Self::new(unroll)
    }
}

/// Nothing: in the place of the motion when there is none, so that the layers after it
/// keep their rank.
pub fn none<'a, Message: 'a>() -> Element<'a, Message> {
    pin(Space::new()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bent at nought, the strip is straight from its anchor; bent as a circle, a
    /// quarter of its length is a quarter of a turn.
    #[test]
    fn a_strip_bends_from_straight_to_a_circle() {
        let straight = Bent {
            anchor: Point::new(10.0, 20.0),
            bend: 0.0,
            towards: (0.0, 1.0),
            along: (1.0, 0.0),
        };
        assert_eq!(straight.at(30.0, 0.0), Point::new(40.0, 20.0));
        assert_eq!(straight.at(30.0, 5.0), Point::new(40.0, 15.0));
        let radius = 100.0;
        let circle = Bent {
            bend: 1.0 / radius,
            ..straight
        };
        // The centre is under the anchor; a quarter turn ends on its right.
        let quarter = circle.at(TAU * radius / 4.0, 0.0);
        assert!(
            (quarter.x - 110.0).abs() < 1e-3 && (quarter.y - 120.0).abs() < 1e-3,
            "{quarter:?}"
        );
        // Nearly straight is nearly the same as straight.
        let almost = Bent {
            bend: 1e-5,
            ..straight
        };
        let (a, b) = (almost.at(30.0, 5.0), straight.at(30.0, 5.0));
        assert!(a.distance(b) < 0.05, "{a:?} {b:?}");
    }

    #[test]
    fn the_motion_eases_at_both_ends() {
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(1.0), 1.0);
        assert!((ease(0.5) - 0.5).abs() < 1e-6);
        assert!(ease(0.1) < 0.1 && ease(0.9) > 0.9);
    }
}
