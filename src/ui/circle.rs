//! The circle of the design: the folder in the centre, two rings around it,
//! and the line that ties the chosen part to its explanation.
//!
//! It knows how to draw and what is under the pointer. What the parts are is
//! the business of the screens.

use super::fit::{fit, measure};
use super::look::{Look, mix};
use super::press::{DRAG_FROM, cover, paint};
use super::ring::{self, Move, Slice};
use colony_ui::{contrast_ratio, effects_enabled};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, renderer};
use iced::time::{Duration, Instant};
use iced::widget::canvas::{self, Frame, LineCap, Path, Stroke};
use iced::{Color, Element, Event, Font, Length, Point, Rectangle, Renderer, Size, Theme, touch};
use iced::{alignment, window};
use std::f32::consts::TAU;

const MOVE: Duration = Duration::from_millis(280);
const CHOOSE: Duration = Duration::from_millis(160);
const SLIDE: Duration = Duration::from_millis(220);
/// Less than the time between two circles of an analysis.
const GROW: Duration = Duration::from_millis(420);
/// One beat of a part that is read again.
const BEAT: Duration = Duration::from_millis(1400);
/// One turn of the light during an analysis.
const TURN: Duration = Duration::from_millis(2600);

/// How strong the parts are, by rank, as in the design.
const FIRST_RING: [f32; 5] = [0.53, 0.41, 0.31, 0.235, 0.17];
/// The second ring is a part of the colour of the first.
const SECOND_RING: [f32; 3] = [0.72, 0.56, 0.40];

/// A slice with what is written on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Arc<What> {
    pub slice: Slice<What>,
    pub name: String,
    /// The amount and its unit.
    pub size: (String, &'static str),
    pub grown: bool,
    /// How dark it is among those that did not grow, the first being 0.
    pub shade: usize,
    /// Out of the subject for now.
    pub dimmed: bool,
    /// What there is to know at a glance.
    pub signs: Vec<Sign>,
    /// It waits next to the bin or is on its way there, alone or with what holds
    /// it.
    pub waits: bool,
    /// It does not count: its size is the one of before.
    pub hatched: bool,
    /// It is no longer there: its name is struck through.
    pub gone: bool,
    /// It is made of what can go.
    pub striped: bool,
    /// It is being read again.
    pub reading: bool,
    /// The chosen line is about what it holds.
    pub tied: bool,
    /// What a click on it does.
    pub hint: &'static str,
}

impl<What> Arc<What> {
    /// A slice with nothing particular about it.
    pub fn new(slice: Slice<What>, name: String, size: (String, &'static str)) -> Self {
        Self {
            shade: slice.rank,
            slice,
            name,
            size,
            grown: false,
            dimmed: false,
            signs: Vec::new(),
            waits: false,
            hatched: false,
            gone: false,
            striped: false,
            reading: false,
            tied: false,
            hint: "",
        }
    }
}

/// A small sign on a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// It stays where it is, whatever the user does.
    Lock,
    /// It is not what the analysis saw any more.
    Changed,
}

/// What is written on a part.
struct Label<'a> {
    name: &'a str,
    size: &'a (String, &'static str),
    signs: &'a [Sign],
    is_gone: bool,
    /// The part has lines, which stop around the letters.
    has_plate: bool,
}

/// The texts in the centre.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Centre {
    pub label: String,
    pub size: (String, &'static str),
    /// Under the unit. Empty when there is nothing to add.
    pub note: String,
    pub hint: String,
}

/// A line from one part to another, across the centre: they hold the same.
#[derive(Debug, Clone, PartialEq)]
pub struct Tie {
    /// The angle of each end.
    pub ends: [f32; 2],
    /// What a click is about.
    pub number: u32,
    /// The one that is told about on the right.
    pub chosen: bool,
    /// What the centre says while the pointer is on it.
    pub centre: Centre,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target<What> {
    Centre,
    Part(What),
    /// Lines with this number.
    Tie(u32),
    /// What is too thin to be drawn, all together.
    Rest,
    /// What the disk uses and no file explains.
    Hidden,
}

/// Where the line goes, and which slice it starts from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leader {
    pub to: Point,
    pub grown: bool,
}

type OnPress<'a, What, Message> = Box<dyn Fn(Target<What>) -> Option<Message> + 'a>;

/// What the pointer does with a part, besides a click.
pub struct Hand<'a, What, Message> {
    /// It carries the part away.
    pub on_drag: Box<dyn Fn(What) -> Message + 'a>,
    /// It let go, and nothing else took the part.
    pub on_let_go: Message,
    pub on_menu: Box<dyn Fn(What, Point) -> Message + 'a>,
}

pub struct Circle<'a, What, Message> {
    pub look: Look,
    pub at: Point,
    /// The size of the design's pixel.
    pub unit: f32,
    pub arcs: Vec<Arc<What>>,
    /// The chosen slice.
    pub chosen: Option<usize>,
    /// The slice that comes out: the chosen one, or what explains it.
    pub popped: Option<usize>,
    pub centre: Centre,
    /// What the centre shows while the pointer is on the rest.
    pub rest: Centre,
    /// The angle of what no file explains, its short name, and what the centre says
    /// about it.
    pub hidden: Option<(f32, &'static str, Centre)>,
    /// The explanation of it is on screen.
    pub is_hidden_chosen: bool,
    /// Nobody knows what the rest was: it has no tint.
    pub is_rest_unknown: bool,
    pub leader: Option<Leader>,
    /// A change of folder, with a number that tells it from the one before.
    pub motion: Option<(u64, Move)>,
    pub searching: bool,
    /// The sizes change while the user looks: the parts slide to their new place.
    pub growing: bool,
    pub on_press: OnPress<'a, What, Message>,
    /// `None` when the parts have to stay where they are.
    pub hand: Option<Hand<'a, What, Message>>,
    /// The part whose menu is open: it stays lit under it.
    pub held: Option<What>,
    /// The chosen ones last: they are drawn over the others.
    pub ties: Vec<Tie>,
}

#[derive(Debug)]
struct State<What> {
    /// Nothing moves the first time the circle is drawn.
    drawn: bool,
    now: Instant,
    hover: Option<Target<What>>,
    pressed: Option<Target<What>>,
    pressed_at: Option<Point>,
    dragged: bool,
    chosen: Option<What>,
    chosen_at: Option<Instant>,
    motion: Option<u64>,
    moved_at: Option<Instant>,
    /// Where the circle slides from.
    from: Point,
    at: Point,
    slid_at: Option<Instant>,
    size: Size,
    started: Instant,
    /// Where each part is, and where it was, while the circle grows.
    places: Vec<(What, f32, f32)>,
    places_before: Vec<(What, f32, f32)>,
    grew_at: Option<Instant>,
}

impl<What> Default for State<What> {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            drawn: false,
            now,
            hover: None,
            pressed: None,
            pressed_at: None,
            dragged: false,
            chosen: None,
            chosen_at: None,
            motion: None,
            moved_at: None,
            from: Point::ORIGIN,
            at: Point::ORIGIN,
            slid_at: None,
            size: Size::ZERO,
            started: now,
            places: Vec::new(),
            places_before: Vec::new(),
            grew_at: None,
        }
    }
}

impl<What> State<What> {
    /// How far a movement is, from 0 to 1, slowing down at the end.
    fn done(&self, since: Option<Instant>, lasts: Duration) -> f32 {
        let Some(since) = since.filter(|_| effects_enabled()) else {
            return 1.0;
        };
        let part = self.now.saturating_duration_since(since).as_secs_f32() / lasts.as_secs_f32();
        1.0 - (1.0 - part.min(1.0)).powi(3)
    }

    fn centre(&self) -> Point {
        let done = self.done(self.slid_at, SLIDE);
        self.from + (self.at - self.from) * done
    }
}

impl<What: Copy + PartialEq> State<What> {
    /// Where a part is on its way to its place. A new one opens where it will be.
    fn grown_place(&self, what: What, start: f32, sweep: f32) -> (f32, f32) {
        let done = self.done(self.grew_at, GROW);
        if done >= 1.0 {
            return (start, sweep);
        }
        let mut before = self.places_before.iter();
        let before = before.find(|(other, ..)| *other == what);
        let (from, had) = before.map_or((start, 0.0), |(_, start, sweep)| (*start, *sweep));
        (from + (start - from) * done, had + (sweep - had) * done)
    }
}

impl<What: Copy + PartialEq + 'static, Message> Circle<'_, What, Message> {
    /// Takes note of what changed since the last frame. Returns whether
    /// something still moves.
    fn follow(&self, state: &mut State<What>, size: Size, now: Instant) -> bool {
        state.now = now;
        let chosen = self.chosen.map(|index| self.arcs[index].slice.what);
        let motion = self.motion.map(|(number, _)| number);
        let moves = state.drawn && effects_enabled();
        if state.chosen != chosen {
            state.chosen = chosen;
            state.chosen_at = moves.then_some(now);
        }
        if state.motion != motion {
            state.motion = motion;
            state.moved_at = moves.then_some(now);
        }
        if state.at != self.at {
            // A window that changes size takes the circle along at once.
            let slides = moves && state.size == size;
            state.from = if slides { state.centre() } else { self.at };
            state.at = self.at;
            state.slid_at = slides.then_some(now);
        }
        if self.growing {
            let slices = self.slices();
            let places: Vec<_> = slices.map(|one| (one.what, one.start, one.sweep)).collect();
            if places != state.places {
                let before = state.places.iter().map(|(what, start, sweep)| {
                    let (start, sweep) = state.grown_place(*what, *start, *sweep);
                    (*what, start, sweep)
                });
                state.places_before = before.collect();
                state.places = places;
                state.grew_at = effects_enabled().then_some(now);
            }
        }
        state.size = size;
        state.drawn = true;
        state.done(state.chosen_at, CHOOSE) < 1.0
            || state.done(state.moved_at, MOVE) < 1.0
            || state.done(state.slid_at, SLIDE) < 1.0
            || state.done(state.grew_at, GROW) < 1.0
            || (self.is_at_work() && effects_enabled())
    }

    /// Whether something is read right now.
    fn is_at_work(&self) -> bool {
        self.searching || self.arcs.iter().any(|arc| arc.reading)
    }

    fn slices(&self) -> impl Iterator<Item = &Slice<What>> {
        self.arcs.iter().map(|arc| &arc.slice)
    }

    fn target(&self, state: &State<What>, at: Option<Point>) -> Option<Target<What>> {
        let offset = at? - state.centre();
        let distance = offset.x.hypot(offset.y) / self.unit;
        if distance <= ring::CENTRE {
            if let Some(number) = self.tie_at((offset.x / self.unit, offset.y / self.unit)) {
                return Some(Target::Tie(number));
            }
            return Some(Target::Centre);
        }
        let angle = ring::angle_of(offset.x, offset.y);
        if let Some(index) = ring::hit(self.slices(), distance, angle) {
            return Some(Target::Part(self.arcs[index].slice.what));
        }
        let (inner, outer) = ring::sliding_band(0.0);
        let (small, hidden) = self.rests();
        let is_in = |arc: Option<ring::Arc>| {
            arc.is_some_and(|(start, sweep)| (start..start + sweep).contains(&angle))
        };
        match (inner..=outer).contains(&distance) {
            true if is_in(small) => Some(Target::Rest),
            true if is_in(hidden) => Some(Target::Hidden),
            _ => None,
        }
    }

    /// The line under the pointer, or close to it.
    fn tie_at(&self, at: (f32, f32)) -> Option<u32> {
        /// In pixels of the design.
        const NEAR: f32 = 4.0;
        let distance = |tie: &Tie| ring::distance_to(&ring::across(tie.ends[0], tie.ends[1]), at);
        let near = self.ties.iter().map(|tie| (distance(tie), tie.number));
        let near = near.filter(|(distance, _)| *distance <= NEAR);
        near.min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, number)| number)
    }

    fn rests(&self) -> (Option<ring::Arc>, Option<ring::Arc>) {
        let hidden = self.hidden.as_ref().map_or(0.0, |(sweep, ..)| *sweep);
        ring::rest(self.slices(), hidden)
    }

    fn fill_of(&self, state: &State<What>, index: usize) -> Color {
        let look = &self.look;
        let arc = &self.arcs[index];
        let slice = &arc.slice;
        let is_chosen = self.chosen == Some(index);
        // After the last one, two shades take turns: neighbours stay apart.
        let shade = |arc: &Arc<What>| match arc.shade {
            known @ 0..5 => FIRST_RING[known],
            more => FIRST_RING[if more % 2 == 0 { 4 } else { 2 }],
        };
        let strength = if is_chosen {
            1.0
        } else if arc.grown {
            0.8
        } else {
            shade(arc)
        };
        let mut fill = match slice.parent {
            None if is_chosen && !arc.grown => look.part(false, 0.8),
            None => look.part(arc.grown, strength),
            Some(_) if self.popped == Some(index) => {
                if arc.grown {
                    look.grown_light
                } else {
                    mix(look.tint_strong(), look.heading, 0.35)
                }
            }
            Some(parent) => {
                let parent = &self.arcs[parent];
                let above = if arc.grown {
                    look.part(true, 1.0)
                } else {
                    look.part(false, shade(parent))
                };
                let part = SECOND_RING[slice.rank.min(SECOND_RING.len() - 1)];
                mix(look.ground, above, part)
            }
        };
        if arc.hatched {
            fill = look.part(false, 0.07);
        }
        if arc.reading {
            let since = state.now.saturating_duration_since(state.started);
            let beat = since.as_secs_f32() / BEAT.as_secs_f32() * TAU;
            let part = if effects_enabled() { beat.cos() } else { 0.0 };
            fill = mix(fill, look.ground, 0.45 - 0.25 * part);
        }
        if arc.dimmed {
            fill = mix(fill, look.ground, 0.72);
        } else if arc.waits {
            fill = mix(fill, look.ground, 0.8);
        }
        let target = Some(Target::Part(slice.what));
        if state.pressed == target && state.hover == target {
            fill = mix(fill, look.heading, 0.28);
        } else if state.hover == target || self.held == Some(slice.what) {
            fill = mix(fill, look.heading, 0.14);
        }
        fill
    }

    fn draw_slices(&self, state: &State<What>, frame: &mut Frame, at: Point) {
        let moving = self.motion.map(|(_, motion)| motion);
        let done = state.done(state.moved_at, MOVE);
        let place = |start: f32, sweep: f32| match moving {
            Some(motion) if done < 1.0 => motion.place(start, sweep, done),
            _ => (start, sweep),
        };
        let slid = moving.map_or(0.0, |motion| motion.rings() * (1.0 - done));
        let out = state.done(state.chosen_at, CHOOSE);

        // The chosen one last, above the edges of its neighbours.
        let mut order: Vec<_> = (0..self.arcs.len()).collect();
        order.sort_by_key(|index| Some(*index) == self.popped);
        for index in order {
            let slice = &self.arcs[index].slice;
            let resting = ring::sliding_band(slice.ring as f32 + slid);
            let has_outer = self.popped.is_some() && self.popped != self.chosen;
            let is_out = self.popped == Some(index);
            let (inner, outer) = if done < 1.0 {
                resting
            } else {
                let (inner, outer) = ring::band(slice, is_out, has_outer);
                (inner, resting.1 + (outer - resting.1) * out)
            };
            let (start, sweep) = if self.growing {
                state.grown_place(slice.what, slice.start, slice.sweep)
            } else {
                place(slice.start, slice.sweep)
            };
            let Some(path) = sector(at, self.unit, (inner, outer), start, sweep) else {
                continue;
            };
            fill(frame, &path, self.fill_of(state, index));
            if self.arcs[index].hatched {
                let color = self.look.part(false, 0.24);
                self.draw_hatching(frame, at, (inner, outer), (start, sweep), color);
                let edge = if self.chosen == Some(index) {
                    0.85
                } else {
                    0.35
                };
                let line = Stroke::default()
                    .with_color(self.look.part(false, edge))
                    .with_width(1.5 * self.look.zoom.min(1.5));
                frame.stroke(&path, line);
            }
            if self.arcs[index].striped && !self.arcs[index].waits {
                // Over the colour that says whether it grew.
                let fill = self.fill_of(state, index);
                let color = mix(fill, self.look.ground, 0.34);
                self.draw_hatching(frame, at, (inner, outer), (start, sweep), color);
            }
            // As empty as its place will be, or lit by the line that ends below it.
            let is_empty = self.arcs[index].waits && !self.arcs[index].dimmed;
            if is_empty || self.arcs[index].tied {
                frame.stroke(
                    &path,
                    Stroke::default()
                        .with_color(self.look.accent)
                        .with_width(1.5 * self.look.zoom.min(1.5)),
                );
            }
        }

        let (small, hidden) = self.rests();
        let band = ring::sliding_band(slid);
        let look = &self.look;
        if let Some((start, sweep)) = small {
            let strength = match state.hover {
                Some(Target::Rest) => 0.26,
                _ => 0.09,
            };
            let (start, sweep) = place(start, sweep);
            if let Some(path) = sector(at, self.unit, band, start, sweep) {
                let color = if self.is_rest_unknown {
                    mix(look.ground, look.heading, strength)
                } else {
                    look.part(false, strength)
                };
                fill(frame, &path, color);
            }
        }
        if let Some((start, sweep)) = hidden {
            let (start, sweep) = place(start, sweep);
            if let Some(path) = sector(at, self.unit, band, start, sweep) {
                // Nobody knows what it is: it has no tint.
                let strength = if state.hover == Some(Target::Hidden) || self.is_hidden_chosen {
                    0.2
                } else {
                    0.07
                };
                fill(frame, &path, mix(look.ground, look.heading, strength));
                let lines = mix(look.ground, look.heading, 0.3);
                self.draw_hatching(frame, at, band, (start, sweep), lines);
            }
        }
        if done > 0.6 {
            for index in 0..self.arcs.len() {
                self.draw_name(state, frame, at, index);
            }
            if let Some(((_, name, centre), arc)) = self.hidden.as_ref().zip(hidden) {
                let label = Label {
                    name,
                    size: &centre.size,
                    signs: &[],
                    is_gone: false,
                    has_plate: true,
                };
                self.draw_label(frame, at, &label, arc, mix(look.ground, look.heading, 0.07));
            }
        }
    }

    /// Slanted lines from one edge of a slice to the other.
    fn draw_hatching(
        &self,
        frame: &mut Frame,
        at: Point,
        (inner, outer): (f32, f32),
        (start, sweep): (f32, f32),
        color: Color,
    ) {
        /// Between two lines, in pixels of the design.
        const STEP: f32 = 9.0;
        let middle = f32::midpoint(inner, outer);
        let (step, slant) = (STEP / middle, (outer - inner) / middle);
        let edge = 2.0 / middle;
        let (first, last) = (start + edge, start + sweep - edge);
        let lines = Path::new(|path| {
            let mut angle = first - slant;
            while angle < last {
                // The part of the line that is inside of the slice.
                let from = ((first - angle) / slant).clamp(0.0, 1.0);
                let to = ((last - angle) / slant).clamp(0.0, 1.0);
                if to > from {
                    let point = |part: f32| {
                        let distance = inner + (outer - inner) * part;
                        on_circle(at, self.unit, distance, angle + slant * part)
                    };
                    path.move_to(point(from));
                    path.line_to(point(to));
                }
                angle += step;
            }
        });
        let line = Stroke::default()
            .with_color(color)
            .with_width(1.3 * self.unit.max(0.7));
        frame.stroke(&lines, line);
    }

    /// The name and the size of a part of the first ring, or the name alone, if
    /// they fit in it. A lock tells what stays.
    fn draw_name(&self, state: &State<What>, frame: &mut Frame, at: Point, index: usize) {
        let arc = &self.arcs[index];
        if arc.dimmed {
            return;
        }
        let label = Label {
            name: &arc.name,
            size: &arc.size,
            signs: &arc.signs,
            is_gone: arc.gone,
            // The stripes would run through the letters.
            has_plate: arc.striped,
        };
        let place = (arc.slice.start, arc.slice.sweep);
        let fill = self.fill_of(state, index);
        if arc.slice.ring != 0 || !self.draw_label(frame, at, &label, place, fill) {
            self.draw_signs_alone(state, frame, at, index);
        }
    }

    /// Returns whether it had room, in a part of the first ring.
    fn draw_label(
        &self,
        frame: &mut Frame,
        at: Point,
        label: &Label,
        arc: ring::Arc,
        fill: Color,
    ) -> bool {
        let scale = self.text_scale();
        let (big, small) = (14.0 * scale, 12.0 * scale);
        let (bold, regular) = (self.look.typo.bold, self.look.typo.regular);
        let size = format!("{}\u{a0}{}", label.size.0, label.size.1);
        let width = |text: &str, font: Font, size: f32| measure(text, font, size, f32::MAX).width;
        let whole = width(label.name, bold, big);
        let sign = LOCK * scale;
        let signs = 1.6 * sign * label.signs.len() as f32;
        let size_room = Size::new(width(&size, regular, small) + signs, small * 1.15);

        // A short name is written whole or not at all. Seven letters of a long
        // one say something, fewer do not.
        let shortest = if label.name.chars().count() <= 8 {
            whole
        } else {
            (big * 0.6 * 7.0).min(whole)
        };
        let found = std::iter::successors(Some(whole), |width| Some(width * 0.85))
            .take_while(|width| *width >= shortest)
            .find_map(|width| {
                let room = Size::new(width, big * 1.15);
                let both = self.place(arc, room, size_room);
                let place = both.or_else(|| self.place(arc, room, Size::ZERO));
                place.map(|(x, y)| (room.width, x, y, both.is_some()))
            });
        let Some((room, x, y, with_size)) = found else {
            return false;
        };

        let ink = self.look.on(fill);
        let name = fit(label.name, bold, big, room + 1.0, 1);
        let down = |down: f32| Point::new(at.x + x, at.y + y + down * scale);
        if label.has_plate {
            let half = width(&name, bold, big).max(size_room.width) / 2.0 + 5.0 * scale;
            let top = down(-17.0);
            let height = if with_size { 36.0 } else { 19.0 };
            let plate = Path::rounded_rectangle(
                Point::new(top.x - half, top.y),
                Size::new(2.0 * half, height * scale),
                iced::border::radius(5.0 * scale),
            );
            frame.fill(&plate, fill);
        }
        if label.is_gone {
            let half = width(&name, bold, big) / 2.0 + 2.0;
            let line = Path::line(
                Point::new(at.x + x - half, down(-7.0).y),
                Point::new(at.x + x + half, down(-7.0).y),
            );
            let stroke = Stroke::default().with_color(ink).with_width(1.5 * scale);
            frame.stroke(&line, stroke);
        }
        write(frame, name, down(-7.5), (big, bold, ink));
        if with_size {
            let quiet = self.look.readable_on(mix(ink, fill, 0.2), fill);
            let mut place = down(10.0);
            for (index, one) in label.signs.iter().enumerate() {
                let left = place.x - size_room.width / 2.0 + sign * (0.5 + 1.6 * index as f32);
                draw_sign(frame, *one, Point::new(left, place.y), sign, quiet, fill);
            }
            place.x += signs / 2.0;
            write(frame, size, place, (small, regular, quiet));
        }
        true
    }

    /// In the middle of a part that has no text, when it has room.
    fn draw_signs_alone(&self, state: &State<What>, frame: &mut Frame, at: Point, index: usize) {
        let arc = &self.arcs[index];
        let slice = &arc.slice;
        let is_out = self.popped == Some(index);
        let (inner, outer) = ring::band(slice, is_out, self.popped != self.chosen);
        let middle = f32::midpoint(inner, outer);
        let size = LOCK * self.text_scale();
        /// From the middle of one to the next.
        const STEP: f32 = 1.5;
        let more = arc.signs.len().saturating_sub(1) as f32 * STEP * size;
        if slice.sweep * middle * self.unit < size * 2.4 + more {
            return;
        }
        let fill = self.fill_of(state, index);
        let ink = self.look.on(fill);
        let place = on_circle(at, self.unit, middle, slice.middle());
        let quiet = self.look.readable_on(mix(ink, fill, 0.25), fill);
        for (index, sign) in arc.signs.iter().enumerate() {
            let x = place.x - more / 2.0 + index as f32 * STEP * size;
            draw_sign(frame, *sign, Point::new(x, place.y), size, quiet, fill);
        }
    }

    /// Where a text of the size `above` and one of the size `below` under it
    /// stay inside a slice, from the centre of the circle: in the middle of its
    /// arc, or further along.
    fn place(&self, (start, sweep): ring::Arc, above: Size, below: Size) -> Option<(f32, f32)> {
        /// Free space around the texts, in pixels of the design.
        const MARGIN: f32 = 3.0;
        let (inner, outer) = ring::sliding_band(0.0);
        let centre = start + sweep / 2.0;
        let fits = |x: f32, y: f32| {
            let half = above.width / 2.0;
            let half_below = below.width / 2.0;
            [
                (-half, -above.height),
                (0.0, -above.height),
                (half, -above.height),
                (-half, 0.0),
                (half, 0.0),
                (-half_below, below.height),
                (0.0, below.height),
                (half_below, below.height),
            ]
            .iter()
            .all(|(dx, dy)| {
                let (x, y) = (x + dx, y + dy);
                let far = x.hypot(y) / self.unit;
                let turn = ring::turn(centre, ring::angle_of(x, y));
                (inner + MARGIN..=outer - MARGIN).contains(&far)
                    && turn.abs() <= sweep / 2.0 - MARGIN / inner
            })
        };
        // Alone, a name goes to the middle.
        let lower = if below.height > 0.0 {
            0.0
        } else {
            above.height / 2.0
        };
        let distance = f32::midpoint(inner, outer) * self.unit;
        [0.0, 0.12, -0.12, 0.24, -0.24, 0.36, -0.36]
            .into_iter()
            .map(|along| ring::direction(centre + along * sweep))
            .map(|(x, y)| (x * distance, y * distance + lower))
            .find(|(x, y)| fits(*x, *y))
    }

    /// The texts of the circle follow its size too.
    fn text_scale(&self) -> f32 {
        self.look.typo.scale.min(self.unit * 1.3)
    }

    fn draw_centre(&self, state: &State<What>, frame: &mut Frame, at: Point) {
        let look = &self.look;
        let hovered = state.hover == Some(Target::Centre);
        let can_press = (self.on_press)(Target::Centre).is_some();
        let fill = match (hovered && can_press, state.pressed) {
            (true, Some(Target::Centre)) => mix(look.surface, look.tint_strong(), 0.2),
            (true, _) => mix(look.surface, look.tint_strong(), 0.1),
            _ => look.surface,
        };
        let disk = Path::circle(at, ring::CENTRE * self.unit);
        frame.fill(&disk, fill);
        if look.strong {
            frame.stroke(
                &disk,
                Stroke::default().with_color(look.line).with_width(2.0),
            );
        }

        self.draw_ties(state, frame, at);

        // Under the pointer, a part says its name here: nothing hides the
        // circle.
        let hovered = match state.hover {
            Some(Target::Part(what)) => {
                self.arcs
                    .iter()
                    .find(|arc| arc.slice.what == what)
                    .map(|arc| Centre {
                        label: arc.name.clone(),
                        size: arc.size.clone(),
                        note: String::new(),
                        hint: arc.hint.to_string(),
                    })
            }
            Some(Target::Rest) => Some(self.rest.clone()),
            Some(Target::Tie(number)) => {
                let mut ties = self.ties.iter();
                let tie = ties.find(|tie| tie.number == number);
                tie.map(|tie| tie.centre.clone())
            }
            Some(Target::Hidden) => self.hidden.as_ref().map(|(.., centre)| centre.clone()),
            _ => None,
        };
        let shown = hovered.as_ref().unwrap_or(&self.centre);
        let scale = self.text_scale();
        let typo = &look.typo;
        let radius = ring::CENTRE * self.unit;
        // The width of the circle at a height.
        let room = |y: f32| 2.0 * (radius * radius - y * y).max(0.0).sqrt() - 14.0 * self.unit;

        // A long name is written smaller before it loses letters.
        let label_room = room(52.0 * scale);
        let size_for = |text: &str, sizes: &[f32], room: f32, otherwise: f32| {
            let mut sizes = sizes.iter().map(|size| size * scale);
            sizes
                .find(|size| measure(text, typo.regular, *size, f32::MAX).width <= room)
                .unwrap_or(otherwise * scale)
        };
        let sizes = [13.0, 12.0, 11.0, 10.0, 9.0];
        let label_size = size_for(&shown.label, &sizes, label_room, 11.0);
        let label = fit(&shown.label, typo.regular, label_size, label_room, 1);
        let over = |color| look.readable_on(color, fill);
        let down = |down: f32| Point::new(at.x, at.y + down * scale);
        let quiet = over(look.muted);
        // The lines go around, but for a long name: they would cut its letters.
        if !self.ties.is_empty() {
            let wide = |text: &str, font, size| measure(text, font, size, f32::MAX).width;
            let (label, amount) = (
                wide(&label, typo.regular, label_size),
                wide(&shown.size.0, typo.bold, 46.0 * scale),
            );
            let size = Size::new(label.max(amount) + 16.0 * scale, 100.0 * scale);
            let corner = Point::new(at.x - size.width / 2.0, at.y - 57.0 * scale);
            let round = iced::border::radius(12.0 * scale);
            frame.fill(&Path::rounded_rectangle(corner, size, round), fill);
        }
        write(frame, label, down(-44.5), (label_size, typo.regular, quiet));
        // "1 023,4" is the longest: it shrinks rather than touch the ring.
        let big = 46.0 * scale;
        let taken = measure(&shown.size.0, typo.bold, big, f32::MAX).width;
        let big = big * (room(24.0 * scale) / taken).min(1.0);
        let amount = shown.size.0.clone();
        write(frame, amount, down(-6.0), (big, typo.bold, look.on(fill)));
        let unit = shown.size.1.to_string();
        // A note takes its place between the unit and the hint.
        let raised = if shown.note.is_empty() { 0.0 } else { 3.0 };
        let unit_font = (15.0 * scale, typo.regular, quiet);
        write(frame, unit, down(29.0 - raised), unit_font);
        if !shown.note.is_empty() {
            let room = room(49.0 * scale);
            let size = size_for(&shown.note, &sizes[2..], room, 10.0);
            let note = fit(&shown.note, typo.regular, size, room, 1);
            write(frame, note, down(43.5), (size, typo.regular, quiet));
        }
        let low = 60.0 * scale;
        let small = 11.0 * scale;
        let hint = measure(&shown.hint, typo.regular, small, f32::MAX).width;
        // Where lines cross, it waits for the pointer.
        let is_wanted = self.ties.is_empty() || state.hover == Some(Target::Centre);
        if is_wanted && hint <= room(low + small * 0.6) {
            if !self.ties.is_empty() {
                let size = Size::new(hint + 10.0 * scale, small * 1.5);
                let corner = down(60.0) - iced::Vector::new(size.width / 2.0, size.height / 2.0);
                let round = iced::border::radius(4.0 * scale);
                frame.fill(&Path::rounded_rectangle(corner, size, round), fill);
            }
            let faint = over(look.faint);
            write(
                frame,
                shown.hint.clone(),
                down(60.0),
                (small, typo.regular, faint),
            );
        }
    }

    /// From the parts that hold a file to those that hold the same.
    fn draw_ties(&self, state: &State<What>, frame: &mut Frame, at: Point) {
        if state.done(state.moved_at, MOVE) < 1.0 {
            return;
        }
        let look = &self.look;
        let has_chosen = self.ties.iter().any(|tie| tie.chosen);
        for tie in &self.ties {
            let is_strong = tie.chosen || state.hover == Some(Target::Tie(tie.number));
            let points = ring::across(tie.ends[0], tie.ends[1]);
            let place = |(x, y): (f32, f32)| Point::new(at.x + x * self.unit, at.y + y * self.unit);
            let line = Path::new(|path| {
                path.move_to(place(points[0]));
                points[1..]
                    .iter()
                    .for_each(|point| path.line_to(place(*point)));
            });
            let color = if is_strong {
                look.accent
            } else {
                // Behind the chosen one, they only say that there are others.
                let strength = if has_chosen { 0.3 } else { 0.55 };
                mix(look.surface, look.tint_strong(), strength)
            };
            let width = if is_strong { 2.6 } else { 1.2 } * self.unit.max(0.7);
            let line_of = |color, width| Stroke {
                line_cap: LineCap::Round,
                line_join: canvas::LineJoin::Round,
                ..Stroke::default().with_color(color).with_width(width)
            };
            if is_strong {
                // Apart from the parts and the lines that it crosses.
                frame.stroke(&line, line_of(look.surface, width * 2.4));
            }
            frame.stroke(&line, line_of(color, width));
            for end in [points[0], points[points.len() - 1]].map(place) {
                let radius = if is_strong { 4.6 } else { 2.0 } * self.unit.max(0.7);
                frame.fill(&Path::circle(end, radius * 1.6), look.surface);
                frame.fill(&Path::circle(end, radius), color);
            }
        }
    }

    /// From the chosen part to its name. On the far side, the line goes around
    /// the circle instead of across it.
    fn draw_leader(&self, state: &State<What>, frame: &mut Frame, at: Point) {
        let (Some(leader), Some(index)) = (self.leader, self.popped) else {
            return;
        };
        let done = state.done(state.moved_at, MOVE);
        let shown = state.done(state.chosen_at, CHOOSE);
        if done < 1.0 || shown < 0.5 {
            return;
        }
        let look = &self.look;
        let color = if leader.grown {
            look.grown
        } else {
            look.tint_strong()
        };
        let unit = self.unit;
        let slice = &self.arcs[index].slice;
        let elbow = Point::new(leader.to.x - 28.0 * look.zoom, leader.to.y);
        let to_elbow = ring::angle_of(elbow.x - at.x, elbow.y - at.y);
        // The design leaves the circle a little above the straight way.
        let aim = to_elbow - 0.13;
        let margin = (slice.sweep / 2.0).min(0.12);
        let from_middle = ring::turn(slice.middle(), aim);
        let reach = slice.sweep / 2.0 - margin;
        let angle = slice.middle() + from_middle.clamp(-reach, reach);
        let (_, outer) = ring::band(slice, true, false);
        let point = |angle: f32, distance: f32| {
            let (x, y) = ring::direction(angle);
            Point::new(at.x + x * distance * unit, at.y + y * distance * unit)
        };
        // On a part of its own colour, as the first ring is, the dot sits on the edge, with a gap around it.
        let is_lost = slice.ring == 0 || contrast_ratio(color, self.fill_of(state, index)) < 1.25;
        let inside = if is_lost { 0.0 } else { 17.0 };
        let dot = point(angle, outer - inside);
        // Straight, as long as the way out of the circle is ahead.
        let out = dot - at;
        let ahead = elbow - dot;
        let is_straight =
            out.x * ahead.x + out.y * ahead.y > 0.3 * out.x.hypot(out.y) * ahead.x.hypot(ahead.y);
        let line = Path::new(|path| {
            path.move_to(dot);
            if !is_straight {
                let around = ring::OUTERMOST + 9.0;
                let far = ring::turn(angle, aim);
                // It leaves the circle along a tangent.
                let leave = aim - 0.45 * far.signum();
                let turn = ring::turn(angle, leave);
                let turn = if turn.signum() == far.signum() {
                    turn
                } else {
                    0.0
                };
                let steps = (turn.abs() / 0.03).ceil().max(1.0) as u16;
                for step in 0..=steps {
                    let part = f32::from(step) / f32::from(steps);
                    path.line_to(point(angle + turn * part, around));
                }
            }
            path.line_to(elbow);
            path.line_to(leader.to);
        });
        let width = 2.0 * look.zoom.min(1.5);
        frame.stroke(
            &line,
            Stroke::default()
                .with_color(color)
                .with_width(width)
                .with_line_join(canvas::LineJoin::Round),
        );
        let radius = 5.0 * unit.max(0.7);
        if is_lost {
            frame.fill(&Path::circle(dot, radius * 1.7), look.ground);
        }
        frame.fill(&Path::circle(dot, radius), color);
    }

    /// The empty rings of an analysis, with a light that goes around them.
    fn draw_search(&self, state: &State<What>, frame: &mut Frame, at: Point) {
        let look = &self.look;
        let has_parts = !self.arcs.is_empty();
        for ring in 0..2_u8 {
            if has_parts {
                break;
            }
            let (inner, outer) = ring::sliding_band(f32::from(ring));
            let strength = if ring == 0 { 0.09 } else { 0.05 };
            if let Some(path) = sector(at, self.unit, (inner, outer), 0.0, TAU) {
                fill(frame, &path, look.part(false, strength));
            }
        }
        if !effects_enabled() {
            return;
        }
        let elapsed = state.now.saturating_duration_since(state.started);
        let turn = (elapsed.as_secs_f32() / TURN.as_secs_f32()).fract() * TAU;
        const TAIL: u8 = 24;
        let band = ring::sliding_band(0.0);
        if has_parts {
            // Thin veils that all end at the head: the parts stay in sight, and no
            // edge shows.
            for step in 0..TAIL {
                let part = f32::from(step) / f32::from(TAIL);
                let (start, sweep) = (turn + part * 1.5, (1.0 - part) * 1.5);
                if let Some(path) = sector(at, self.unit, band, start, sweep) {
                    fill(frame, &path, look.heading.scale_alpha(0.013));
                }
            }
            return;
        }
        for step in 0..TAIL {
            let part = f32::from(step) / f32::from(TAIL);
            let start = turn + part * 1.5;
            if let Some(path) = sector(at, self.unit, band, start, 1.5 / f32::from(TAIL) + 0.06) {
                fill(frame, &path, look.part(false, 0.09 + 0.5 * part * part));
            }
        }
    }
}

fn draw_sign(frame: &mut Frame, sign: Sign, at: Point, width: f32, color: Color, hole: Color) {
    match sign {
        Sign::Lock => draw_lock(frame, at, width, color, hole),
        Sign::Changed => {
            // An arrow that goes around.
            let radius = width * 0.46;
            let line = Stroke::default().with_color(color).with_width(width * 0.17);
            let turn = Path::new(|path| {
                path.arc(canvas::path::Arc {
                    center: at,
                    radius,
                    start_angle: iced::Radians(-0.2 * TAU),
                    end_angle: iced::Radians(0.6 * TAU),
                });
            });
            frame.stroke(&turn, line);
            let (sin, cos) = (-0.2 * TAU).sin_cos();
            let tip = Point::new(at.x + cos * radius, at.y + sin * radius);
            let head = Path::new(|path| {
                path.move_to(Point::new(tip.x + width * 0.3, tip.y - width * 0.16));
                path.line_to(Point::new(tip.x - width * 0.26, tip.y - width * 0.3));
                path.line_to(Point::new(tip.x - width * 0.02, tip.y + width * 0.26));
                path.close();
            });
            frame.fill(&head, color);
        }
    }
}

/// The width of a lock, in pixels of the design.
const LOCK: f32 = 8.0;

/// A small closed lock in the middle of `at`. `hole` is what is behind it.
pub fn draw_lock(frame: &mut Frame, at: Point, width: f32, color: Color, hole: Color) {
    let body = Size::new(width, width * 0.75);
    let top = Point::new(at.x - width / 2.0, at.y - width * 0.15);
    let radius = width * 0.29;
    let shackle = Path::new(|path| {
        path.move_to(Point::new(at.x - radius, top.y));
        path.line_to(Point::new(at.x - radius, top.y - width * 0.16));
        path.arc(canvas::path::Arc {
            center: Point::new(at.x, top.y - width * 0.16),
            radius,
            start_angle: iced::Radians(std::f32::consts::PI),
            end_angle: iced::Radians(TAU),
        });
        path.line_to(Point::new(at.x + radius, top.y));
    });
    let line = Stroke::default().with_color(color).with_width(width * 0.17);
    frame.stroke(&shackle, line);
    let corners = iced::border::radius(width * 0.14);
    frame.fill(&Path::rounded_rectangle(top, body, corners), color);
    let middle = Point::new(at.x, top.y + body.height / 2.0);
    frame.fill(&Path::circle(middle, width * 0.11), hole);
}

/// Fills a shape of [`sector`]. What is inside both circles of a whole ring is
/// left out.
fn fill(frame: &mut Frame, path: &Path, color: Color) {
    let fill = canvas::Fill {
        rule: canvas::fill::Rule::EvenOdd,
        ..canvas::Fill::from(color)
    };
    frame.fill(path, fill);
}

/// Writes one line centred on `at`.
fn write(frame: &mut Frame, content: String, at: Point, (size, font, color): (f32, Font, Color)) {
    // iced puts a line that is read from the right at the end of its room, even when
    // there is none: Arabic and Hebrew names would be out of the window.
    let room = measure(&content, font, size, f32::MAX).width.ceil();
    frame.fill_text(canvas::Text {
        content,
        position: at,
        max_width: room,
        color,
        size: size.into(),
        font,
        align_x: iced::advanced::text::Alignment::Center,
        align_y: alignment::Vertical::Center,
        shaping: iced::advanced::text::Shaping::Advanced,
        ..canvas::Text::default()
    });
}

/// A slice as a shape, with a gap of the same width along both sides. `None`
/// when nothing is left between the gaps.
fn sector(
    at: Point,
    unit: f32,
    (inner, outer): (f32, f32),
    start: f32,
    sweep: f32,
) -> Option<Path> {
    /// Half of the gap, in pixels of the design.
    const GAP: f32 = 2.0;
    const STEP: f32 = 0.025;
    if outer - inner < 0.5 {
        return None;
    }
    if sweep >= TAU - 0.001 {
        // Two circles: a line would show where the ends of an arc touch.
        return Some(Path::new(|path| {
            path.circle(at, outer * unit);
            path.circle(at, inner * unit);
        }));
    }
    let edge = |distance: f32| GAP / distance.max(1.0);
    if sweep <= 2.0 * edge(inner) {
        // Too thin for a gap: a line of the right height.
        let point = |distance: f32, angle: f32| on_circle(at, unit, distance, angle);
        let half = (sweep * 0.3).min(edge(outer));
        let middle = start + sweep / 2.0;
        return Some(Path::new(|path| {
            path.move_to(point(inner, middle - half));
            path.line_to(point(outer, middle - half));
            path.line_to(point(outer, middle + half));
            path.line_to(point(inner, middle + half));
            path.close();
        }));
    }
    let along = |distance: f32| {
        let (from, to) = (start + edge(distance), start + sweep - edge(distance));
        let steps = ((to - from) / STEP).ceil().max(1.0) as u16;
        (0..=steps)
            .map(move |step| from + (to - from) * f32::from(step) / f32::from(steps))
            .map(move |angle| on_circle(at, unit, distance, angle))
            .collect::<Vec<_>>()
    };
    Some(Path::new(|path| {
        for (index, point) in along(outer)
            .into_iter()
            .chain(along(inner).into_iter().rev())
            .enumerate()
        {
            if index == 0 {
                path.move_to(point);
            } else {
                path.line_to(point);
            }
        }
        path.close();
    }))
}

fn on_circle(at: Point, unit: f32, distance: f32, angle: f32) -> Point {
    let (x, y) = ring::direction(angle);
    Point::new(at.x + x * distance * unit, at.y + y * distance * unit)
}

impl<What, Message> Widget<Message, Theme, Renderer> for Circle<'_, What, Message>
where
    What: Copy + PartialEq + 'static,
    Message: Clone,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<What>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::<What>::default())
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
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State<What>>();
        let under = |state: &State<What>| self.target(state, cursor.position_in(layout.bounds()));
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                if self.follow(state, layout.bounds().size(), *now) {
                    shell.request_redraw();
                }
                state.hover = under(state);
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                state.pressed = under(state);
                state.pressed_at = cursor.position();
                if state.pressed.is_some() {
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                if std::mem::take(&mut state.dragged) {
                    if let Some(hand) = &self.hand {
                        shell.publish(hand.on_let_go.clone());
                    }
                    return;
                }
                let Some(pressed) = state.pressed.take() else {
                    return;
                };
                if under(state) == Some(pressed)
                    && let Some(message) = (self.on_press)(pressed)
                {
                    shell.publish(message);
                }
                shell.request_redraw();
                shell.capture_event();
            }
            Event::Touch(touch::Event::FingerLost { .. }) => state.pressed = None,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if let (Some(hand), Some(Target::Part(part)), Some(at)) =
                    (&self.hand, under(state), cursor.position())
                {
                    shell.publish((hand.on_menu)(part, at));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft)
            | Event::Touch(touch::Event::FingerMoved { .. }) => {
                // The centre is never carried away.
                let far = state.pressed_at.zip(cursor.land().position());
                if let (Some(hand), Some(Target::Part(part))) = (&self.hand, state.pressed)
                    && far.is_some_and(|(from, to)| from.distance(to) >= DRAG_FROM)
                {
                    state.pressed = None;
                    state.dragged = true;
                    shell.publish((hand.on_drag)(part));
                    shell.request_redraw();
                }
                let hover = under(state);
                if state.hover != hover {
                    state.hover = hover;
                    shell.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State<What>>();
        paint(renderer, layout.bounds(), |frame| {
            cover(frame);
            let at = state.centre();
            if self.searching && self.arcs.is_empty() {
                self.draw_search(state, frame, at);
            } else if self.arcs.is_empty() {
                // Nothing in it: the ring is there, and empty.
                let (inner, outer) = ring::sliding_band(0.0);
                let line = Stroke {
                    line_cap: LineCap::Round,
                    line_dash: canvas::LineDash {
                        segments: &[2.0, 9.0],
                        offset: 0,
                    },
                    ..Stroke::default()
                        .with_color(self.look.faint)
                        .with_width(2.0)
                };
                for distance in [inner + 4.0, outer] {
                    frame.stroke(&Path::circle(at, distance * self.unit), line);
                }
            }
            self.draw_slices(state, frame, at);
            if self.searching && !self.arcs.is_empty() {
                self.draw_search(state, frame, at);
            }
            self.draw_leader(state, frame, at);
            self.draw_centre(state, frame, at);
        });
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State<What>>();
        let target = self.target(state, cursor.position_in(layout.bounds()));
        if target.is_some_and(|target| (self.on_press)(target).is_some()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }
}

impl<'a, What, Message> From<Circle<'a, What, Message>> for Element<'a, Message>
where
    What: Copy + PartialEq + 'static,
    Message: Clone + 'a,
{
    fn from(circle: Circle<'a, What, Message>) -> Self {
        Self::new(circle)
    }
}
