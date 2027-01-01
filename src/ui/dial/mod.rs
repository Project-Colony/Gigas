//! The dial of the cadran: the folder in the centre, its folders in two rings, the
//! lane where lines run, the band of the disk in its hollow, and the rim.
//!
//! Its matter is painted once as a picture by the mock-up's formulas (`matter`). The
//! same shapes are drawn flat while something moves, before the picture is ready,
//! during an analysis and in high contrast (`flat`). What follows the pointer, the
//! choice and the ticks is drawn above, so the picture is never painted again for
//! them. The dial knows how to draw and what is under the pointer; what the parts
//! are is the business of the screens.

mod flat;
pub mod lane;
mod matter;
pub mod names;
pub mod rim;

pub use lane::Leader;
pub use rim::{Band, BandPart, Told};

use super::icons;
use super::look::{Look, mix};
use super::metal::{self, Paint, Shape};
use super::press::{DRAG_FROM, paint};
use super::ring::{self, CASE, CENTRE, FREE, Move, OUTERMOST, PLATE, RINGS, Slice};
use super::tones::{Face, Tones};
use colony_ui::effects_enabled;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, renderer};
use iced::time::{Duration, Instant};
use iced::widget::canvas::{Frame, Path, Stroke};
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, touch, window};
use names::{Hold, Label, Line, Spot, Type};
use std::cell::RefCell;
use std::f32::consts::TAU;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

const MOVE: Duration = Duration::from_millis(280);
const CHOOSE: Duration = Duration::from_millis(160);
const SLIDE: Duration = Duration::from_millis(220);
/// Less than the time between two circles of an analysis.
const GROW: Duration = Duration::from_millis(420);
/// One beat of a part that is read again.
const BEAT: Duration = Duration::from_millis(1400);
/// One turn of the light during an analysis.
const TURN: Duration = Duration::from_millis(2600);
/// The matter comes after this much stillness, and fades in over as long.
const STILL: Duration = Duration::from_millis(120);
const FADE: Duration = Duration::from_millis(120);

/// The colours of the first ring by size, as in the mock-up (kit.py `RANK`). After the
/// sixth, two of them take turns; what is too thin to be drawn is the last.
const RANK: [f32; 6] = [1.0, 0.90, 0.56, 0.37, 0.21, 0.09];

/// A slice with what is written on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece<What> {
    pub slice: Slice<What>,
    pub name: String,
    /// The amount and its unit.
    pub size: (String, &'static str),
    /// What a click on it does.
    pub hint: &'static str,
    /// It has grown: its colour says so.
    pub grown: bool,
    /// The share of it that is new, lit at its end.
    pub new: f32,
    /// Written once on the dial: "+62" on the part that grew the most.
    pub plus: Option<String>,
    pub mark: Mark,
    /// The share of it that is ticked to go.
    pub ticked: f32,
    /// Out of the subject for now.
    pub dimmed: bool,
    /// It does not count: its size is the one of before.
    pub hatched: bool,
    /// It is no longer there: its name is struck through.
    pub gone: bool,
    /// It is being read again.
    pub reading: bool,
    /// The chosen line is about what it holds.
    pub tied: bool,
    /// What it holds that is too thin to be drawn, as "le reste" in the second ring.
    pub rest: Option<(String, &'static str)>,
    /// A shorter name, for a part too thin for its own: "Steam" for the shaders of
    /// go.png.
    pub short: Option<String>,
}

impl<What> Piece<What> {
    /// A slice with nothing particular about it.
    pub fn new(slice: Slice<What>, name: String, size: (String, &'static str)) -> Self {
        Self {
            slice,
            name,
            size,
            hint: "",
            grown: false,
            new: 0.0,
            plus: None,
            mark: Mark::None,
            ticked: 0.0,
            dimmed: false,
            hatched: false,
            gone: false,
            reading: false,
            tied: false,
            rest: None,
            short: None,
        }
    }
}

/// What a part is in the mode of the dial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    None,
    /// Something in it can go.
    CanGo,
    /// It waits next to the bin.
    Waits,
    /// It holds a copy of a file that is elsewhere too.
    Copy,
    /// What is free on a disk.
    Free,
}

/// What the dial is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Today,
    /// A day of the past: no growth, the band of that day.
    Past,
    /// What can go: the rest steps back.
    Go,
    Waiting,
    Copies,
    /// An analysis that runs.
    Live,
    /// The disks of this computer.
    Start,
    /// A disk around an analysis.
    Disk,
}

/// The texts in the centre.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Centre {
    pub label: String,
    pub size: (String, &'static str),
    /// In place of the unit alone, as "Gio sur 159".
    pub unit: Option<String>,
    /// Under the rest. Empty when there is nothing to add.
    pub note: String,
    /// What a click does, when there is no button.
    pub hint: String,
    /// The button of the centre: its icon and its word.
    pub pill: Option<(&'static str, String)>,
}

/// A line from one part to another, in the lane: they hold the same.
#[derive(Debug, Clone, PartialEq)]
pub struct Tie {
    /// The angle of each end.
    pub ends: [f32; 2],
    /// What a click is about.
    pub number: u32,
    /// The one that is told about on the page.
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
    /// What is too thin to be drawn in this part.
    Inside(What),
    Band(BandPart),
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

pub struct Dial<'a, What, Message> {
    pub look: Look,
    /// The centre, from the corner of the widget.
    pub at: Point,
    /// The rim.
    pub radius: f32,
    pub pieces: Vec<Piece<What>>,
    pub chosen: Option<usize>,
    /// The part that explains the chosen one: where the leader starts.
    pub popped: Option<usize>,
    pub centre: Centre,
    /// What the centre shows while the pointer is on the rest.
    pub rest: Centre,
    /// The name written on the rest, as "Autres".
    pub rest_name: String,
    /// The angle of what no file explains, its short name, and what the centre says
    /// about it.
    pub hidden: Option<(f32, &'static str, Centre)>,
    /// The explanation of it is on screen.
    pub is_hidden_chosen: bool,
    pub band: Option<Band>,
    pub mode: Mode,
    pub leader: Option<Leader>,
    /// The mouth of the open bin, where what is ticked falls.
    pub to_bin: Option<Point>,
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

struct State<What> {
    /// Nothing moves the first time the dial is drawn.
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
    /// Where the dial slides from.
    from: Point,
    at: Point,
    slid_at: Option<Instant>,
    size: Size,
    started: Instant,
    /// Where each part is, and where it was, while the dial grows.
    places: Vec<(What, f32, f32)>,
    places_before: Vec<(What, f32, f32)>,
    grew_at: Option<Instant>,
    /// What the matter is painted from, since when nothing moved, and since when its
    /// picture is there.
    matter: u64,
    still_since: Instant,
    shown_at: Option<Instant>,
    /// The names, kept with what they were placed from.
    labels: RefCell<Option<(u64, Rc<Vec<Label>>)>>,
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
            matter: 0,
            still_since: now,
            shown_at: None,
            labels: RefCell::new(None),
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

    /// How much of the matter is seen, from 0 to 1.
    /// The matter came a moment ago. On the graphics card a large picture reaches
    /// the screen a frame or two after it is first drawn: the flat drawing stays
    /// under it meanwhile, with reduced motion too, so the dial is never empty.
    fn matter_is_new(&self) -> bool {
        self.shown_at
            .is_some_and(|shown_at| self.now < shown_at + FADE)
    }

    fn matter_shown(&self) -> f32 {
        let Some(shown_at) = self.shown_at else {
            return 0.0;
        };
        if !effects_enabled() {
            return 1.0;
        }
        let since = self.now.saturating_duration_since(shown_at);
        (since.as_secs_f32() / FADE.as_secs_f32()).min(1.0)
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

/// The place of a part: inner and outer distance in pixels of the mock-up, start
/// and sweep in radians.
type Place = (f32, f32, f32, f32);

impl<What: Copy + PartialEq + 'static, Message> Dial<'_, What, Message> {
    /// The size of the mock-up's pixel.
    pub fn unit(&self) -> f32 {
        self.radius / CASE
    }

    fn gap(&self) -> f32 {
        (2.75 * self.unit()).max(1.9)
    }

    /// The sizes of the texts of this dial.
    pub fn kind(&self) -> Type {
        let scale = self.look.typo.scale;
        let small = self.unit() < 0.8;
        let kind = Type {
            bold: self.look.typo.bold,
            medium: self.look.typo.medium,
            scale,
            small,
            unit: self.unit(),
            gap: self.gap(),
            least: 0.0,
        };
        Type {
            least: kind.px(15.0, 15.0),
            ..kind
        }
    }

    /// Flat for good: high contrast, or an analysis that runs.
    fn is_flat(&self) -> bool {
        self.look.strong || self.mode == Mode::Live
    }

    fn slices(&self) -> impl Iterator<Item = &Slice<What>> {
        self.pieces.iter().map(|piece| &piece.slice)
    }

    /// The colour rank of a part of the first ring, by its place.
    fn rank_of(&self, index: usize) -> f32 {
        let place = self.pieces[..index]
            .iter()
            .filter(|piece| piece.slice.ring == 0)
            .count();
        match place {
            known @ 0..6 => RANK[known],
            more => {
                if (more - 6).is_multiple_of(2) {
                    RANK[4]
                } else {
                    RANK[5]
                }
            }
        }
    }

    /// The colour of a part, and whether it steps back.
    fn colour_of(&self, index: usize) -> (Color, bool) {
        let tones = &self.look.tones;
        let piece = &self.pieces[index];
        let slice = &piece.slice;
        let top = slice.parent.unwrap_or(index);
        let rank = self.rank_of(top);
        let base = tones.rank(rank);
        let brothers = (0.33 + 0.15 * slice.rank as f32).min(0.9);
        if piece.mark == Mark::Free {
            return (mix(tones.plate, tones.free, 0.55), true);
        }
        if matches!(self.mode, Mode::Go | Mode::Waiting | Mode::Copies) {
            let quiet = mix(
                tones.plate,
                tones.rank(rank * 0.55),
                if tones.dark { 0.62 } else { 0.70 },
            );
            let towards = match (self.mode, piece.mark) {
                (Mode::Go, Mark::CanGo) => Some(0.13),
                (Mode::Waiting, Mark::Waits) => Some(0.16),
                (Mode::Copies, Mark::Copy) => Some(0.20),
                _ => None,
            };
            if let Some(part) = towards {
                return (mix(quiet, tones.accent, part), false);
            }
            let quiet = if slice.ring == 0 {
                quiet
            } else {
                mix(
                    quiet,
                    tones.plate,
                    (0.20 + 0.14 * slice.rank as f32).min(0.9),
                )
            };
            return (quiet, true);
        }
        // A disk that is nearly full is told in the colour of growth too.
        let growth = matches!(self.mode, Mode::Today | Mode::Start);
        let colour = if growth && piece.grown {
            tones.fed
        } else if slice.ring == 0 {
            base
        } else if growth && self.pieces[top].grown {
            // Its brothers that did not grow, in their order.
            let before = self.pieces.iter().filter(|other| {
                other.slice.parent == Some(top) && other.slice.rank < slice.rank && !other.grown
            });
            tones.kin(before.count() as f32)
        } else {
            mix(base, tones.plate, brothers)
        };
        let colour = if piece.hatched {
            mix(colour, tones.plate, 0.6)
        } else {
            colour
        };
        (colour, false)
    }

    /// The angles of what is new in a part, and whether the light goes on past its
    /// end. A part of the first ring is lit where the part inside it that grew is.
    /// Whether a part of the first ring has ticked parts drawn inside it: they carry
    /// the gold, not it.
    fn holds_ticked_inside(&self, index: usize) -> bool {
        self.pieces
            .iter()
            .any(|other| other.slice.parent == Some(index) && other.ticked > 0.0)
    }

    fn lit_of(&self, index: usize) -> Option<(f32, f32, bool)> {
        if self.mode != Mode::Today {
            return None;
        }
        let own = |piece: &Piece<What>| {
            let slice = &piece.slice;
            (piece.grown && piece.new > 0.0).then(|| {
                let new = piece.new.min(1.0);
                (
                    slice.start + slice.sweep * (1.0 - new),
                    slice.start + slice.sweep,
                )
            })
        };
        let piece = &self.pieces[index];
        if piece.slice.ring == 0 {
            let inside = self
                .pieces
                .iter()
                .filter(|one| one.slice.parent == Some(index));
            let joined = inside
                .filter_map(own)
                .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
            if let Some((from, to)) = joined {
                return Some((from, to, false));
            }
        }
        own(piece).map(|(from, to)| (from, to, true))
    }

    /// What each part of the first ring holds that is too thin to be drawn: its
    /// parent, start and sweep.
    fn inside_rests(&self) -> Vec<(usize, f32, f32)> {
        let least = (6.0 / (OUTERMOST * self.unit()).max(1.0)).max(0.5f32.to_radians());
        let mut all = Vec::new();
        for (index, piece) in self.pieces.iter().enumerate() {
            let slice = &piece.slice;
            if slice.ring != 0 || slice.alone {
                continue;
            }
            let inside = self.slices().filter(|one| one.parent == Some(index));
            let end = inside
                .map(|one| one.start + one.sweep)
                .fold(slice.start, f32::max);
            let left = slice.start + slice.sweep - end;
            if left >= least {
                all.push((index, end, left));
            }
        }
        all
    }

    fn rests(&self) -> (Option<ring::Arc>, Option<ring::Arc>) {
        let hidden = self.hidden.as_ref().map_or(0.0, |(sweep, ..)| *sweep);
        ring::rest(self.slices(), hidden)
    }

    /// Where a part is, on its way when the dial moves.
    fn place_of(&self, state: Option<&State<What>>, index: usize) -> Place {
        let slice = &self.pieces[index].slice;
        let (inner, outer) = ring::band(slice);
        let Some(state) = state else {
            return (inner, outer, slice.start, slice.sweep);
        };
        let done = state.done(state.moved_at, MOVE);
        let moving = self.motion.map(|(_, motion)| motion).filter(|_| done < 1.0);
        let (start, sweep) = if self.growing {
            state.grown_place(slice.what, slice.start, slice.sweep)
        } else if let Some(motion) = moving {
            motion.place(slice.start, slice.sweep, done)
        } else {
            (slice.start, slice.sweep)
        };
        match moving {
            Some(motion) => {
                let slid = motion.rings() * (1.0 - done);
                let (inner, outer) = ring::sliding_band(slice.ring as f32 + slid);
                let outer = if slice.alone {
                    ring::sliding_band(1.0 + slid).1
                } else {
                    outer
                };
                (inner, outer, start, sweep)
            }
            None => (inner, outer, start, sweep),
        }
    }

    /// Where the thin parts go, on their way when the dial moves.
    fn arc_place(&self, state: Option<&State<What>>, (start, sweep): ring::Arc) -> ring::Arc {
        let Some(state) = state else {
            return (start, sweep);
        };
        let done = state.done(state.moved_at, MOVE);
        match self.motion {
            Some((_, motion)) if done < 1.0 => motion.place(start, sweep, done),
            _ => (start, sweep),
        }
    }

    fn well_colour(&self) -> Color {
        let tones = &self.look.tones;
        if tones.dark {
            mix(tones.plate, tones.ground, 0.6)
        } else {
            mix(tones.plate, Color::WHITE, 0.4)
        }
    }

    fn sector(&self, (inner, outer, start, sweep): Place) -> Shape {
        let k = self.unit();
        Shape::sector(
            inner * k,
            outer * k,
            start.to_degrees(),
            (start + sweep).to_degrees(),
            self.gap(),
            8.0 * k,
        )
    }

    /// Every shape of the dial with its colour and its paint, in the order they are
    /// painted: the rim, the hollow of the free space, the plate, the band, the parts,
    /// the well in the middle.
    fn parts(&self, state: Option<&State<What>>) -> Vec<matter::Part> {
        let tones = self.look.tones;
        let k = self.unit();
        let near = k.max(0.6);
        // The rim and the plate are rings: the inside of each is under the next shape,
        // and painting it would only cost time.
        let mut all = vec![
            (
                Shape::sector((FREE.0 - 10.0) * k, self.radius, 0.0, 360.0, 0.0, 1.0),
                tones.case,
                Paint {
                    brush: 0.9,
                    shadow: 0.8,
                    reach: 26.0 * near,
                    drop: 12.0 * near,
                    bevel: 1.2,
                    ..Paint::default()
                },
            ),
            (
                Shape::sector(FREE.0 * k, FREE.1 * k, 0.0, 360.0, 0.0, 1.0),
                tones.free,
                Paint {
                    brush: 0.0,
                    sunk: true,
                    reach: 5.0,
                    drop: 2.0,
                    ..Paint::default()
                },
            ),
            (
                Shape::sector((CENTRE - 14.0) * k, PLATE * k, 0.0, 360.0, 0.0, 1.0),
                tones.plate,
                Paint {
                    brush: 0.7,
                    bevel: 0.8,
                    ..Paint::default()
                },
            ),
        ];
        if let Some(band) = &self.band {
            all.extend(rim::shapes(band, &tones, k));
        }
        let mut late = Vec::new();
        for index in 0..self.pieces.len() {
            let place = self.place_of(state, index);
            let (colour, _) = self.colour_of(index);
            let piece = &self.pieces[index];
            let is_up = matches!(
                (self.mode, piece.mark),
                (Mode::Waiting, Mark::Waits) | (Mode::Copies, Mark::Copy)
            );
            let second = self.lit_of(index).map(|(from, to, goes_on)| {
                let to = to.to_degrees() + if goes_on { 30.0 } else { 0.0 };
                (from.to_degrees(), to, tones.lit, 150.0 * k)
            });
            let line = (self.mode == Mode::Go && piece.mark == Mark::CanGo)
                .then(|| mix(tones.accent, colour, 0.52));
            let paint = Paint {
                shadow: if is_up { 0.85 } else { 0.55 },
                reach: if is_up { 20.0 } else { 14.0 } * k,
                drop: 7.0 * k,
                second,
                line,
                line_width: 2.0 * k.max(0.8),
                hatch: piece.hatched.then_some((tones.well, 9.0 * near, 0.5)),
                ..Paint::default()
            };
            let one = (self.sector(place), colour, paint);
            if is_up { late.push(one) } else { all.push(one) }
        }
        let quiet = Paint {
            shadow: 0.55,
            reach: 14.0 * k,
            drop: 7.0 * k,
            ..Paint::default()
        };
        for (parent, start, sweep) in self.inside_rests() {
            let (start, sweep) = self.arc_place(state, (start, sweep));
            let inside = self
                .pieces
                .iter()
                .filter(|one| one.slice.parent == Some(parent));
            let count = inside.count();
            let tones = &self.look.tones;
            let base = tones.rank(self.rank_of(parent));
            let colour = match self.mode {
                Mode::Today if self.pieces[parent].grown => {
                    let calm = self
                        .pieces
                        .iter()
                        .filter(|one| one.slice.parent == Some(parent) && !one.grown);
                    tones.kin(calm.count() as f32)
                }
                Mode::Go | Mode::Waiting | Mode::Copies => {
                    let quiet = mix(tones.plate, tones.rank(self.rank_of(parent) * 0.55), 0.62);
                    mix(quiet, tones.plate, (0.20 + 0.14 * count as f32).min(0.9))
                }
                _ => mix(base, tones.plate, (0.33 + 0.15 * count as f32).min(0.9)),
            };
            let place = (RINGS[1].0, RINGS[1].1, start, sweep);
            all.push((self.sector(place), colour, quiet));
        }
        let (small, hidden) = self.rests();
        if let Some(arc) = small {
            let (start, sweep) = self.arc_place(state, arc);
            let colour = tones.rank(0.0);
            let place = (RINGS[0].0, OUTERMOST, start, sweep);
            all.push((self.sector(place), colour, quiet));
        }
        if let Some(arc) = hidden {
            let (start, sweep) = self.arc_place(state, arc);
            let colour = mix(tones.plate, tones.ink, 0.07);
            let paint = Paint {
                hatch: Some((mix(tones.plate, tones.ink, 0.3), 9.0 * near, 0.75)),
                ..quiet
            };
            let place = (RINGS[0].0, OUTERMOST, start, sweep);
            all.push((self.sector(place), colour, paint));
        }
        all.extend(late);
        all.push(self.well());
        all
    }

    /// The well in the middle, painted last.
    fn well(&self) -> matter::Part {
        (
            Shape::Disc {
                radius: CENTRE * self.unit(),
            },
            self.well_colour(),
            Paint {
                brush: 0.55,
                shadow: 0.7,
                reach: 14.0 * self.unit(),
                sunk: true,
                bevel: 0.9,
                ..Paint::default()
            },
        )
    }

    /// The chosen part, painted on its own over the matter as the mock-up paints it
    /// after the others: a lighter face, a deeper shadow, its edge and, on a dark
    /// theme, its glow. `None` where the choice does not show. A choice never paints
    /// the whole dial again.
    fn rise(&self) -> Option<Vec<matter::Part>> {
        let shows_choice = matches!(
            self.mode,
            Mode::Today | Mode::Past | Mode::Start | Mode::Disk
        );
        let index = self.chosen.filter(|_| shows_choice)?;
        let tones = self.look.tones;
        let k = self.unit();
        let near = k.max(0.6);
        let piece = &self.pieces[index];
        let (colour, _) = self.colour_of(index);
        let (inner, outer, start, sweep) = self.place_of(None, index);
        let shape = Shape::sector(
            inner * k,
            outer * k,
            start.to_degrees(),
            (start + sweep).to_degrees(),
            self.gap() + 1.2 * k,
            8.0 * k,
        );
        let second = self.lit_of(index).map(|(from, to, goes_on)| {
            let to = to.to_degrees() + if goes_on { 30.0 } else { 0.0 };
            (from.to_degrees(), to, tones.lit, 150.0 * k)
        });
        let glow = if self.mode == Mode::Today && piece.grown {
            tones.lit
        } else {
            tones.accent
        };
        let edge = if tones.dark {
            mix(tones.accent, Color::WHITE, 0.25)
        } else {
            tones.accent
        };
        let paint = Paint {
            shadow: 1.0,
            reach: 30.0 * k,
            drop: 10.0 * k,
            light: 0.07,
            line: Some(edge),
            line_width: (3.2 * k).max(2.0),
            glow: tones.dark.then_some((glow, 0.26, 15.0 * k)),
            second,
            hatch: piece.hatched.then_some((tones.well, 9.0 * near, 0.5)),
            ..Paint::default()
        };
        // The well in the middle comes after it, as in the mock-up: the shadow of a
        // part of the first ring does not fall into it.
        Some(vec![(shape, colour, paint), self.well()])
    }

    /// What the painted picture depends on.
    fn matter_key(&self) -> u64 {
        matter::key(
            &self.look.tones,
            self.at,
            self.radius,
            metal::scale(),
            &self.parts(None),
        )
    }

    /// Takes note of what changed since the last frame. Returns whether
    /// something still moves.
    fn follow(&self, state: &mut State<What>, size: Size, now: Instant) -> bool {
        state.now = now;
        let chosen = self.chosen.map(|index| self.pieces[index].slice.what);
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
            // A window that changes size takes the dial along at once.
            let slides = moves && state.size == size;
            state.from = if slides { state.centre() } else { self.at };
            state.at = self.at;
            state.slid_at = slides.then_some(now);
        }
        if self.growing {
            let places: Vec<_> = self
                .slices()
                .map(|one| (one.what, one.start, one.sweep))
                .collect();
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
        let moving = state.done(state.moved_at, MOVE) < 1.0
            || state.done(state.slid_at, SLIDE) < 1.0
            || state.done(state.grew_at, GROW) < 1.0;
        let matter = self.matter_key();
        if matter != state.matter || moving {
            state.matter = matter;
            state.still_since = now;
            state.shown_at = None;
        }
        moving
            || state.done(state.chosen_at, CHOOSE) < 1.0
            || (self.is_at_work() && effects_enabled())
    }

    /// The matter comes when nothing has moved for a while: its picture is painted
    /// away from the window, then fades in.
    fn bring_matter<Out>(&self, state: &mut State<What>, now: Instant, shell: &mut Shell<'_, Out>) {
        let ready = state.still_since + STILL;
        if now < ready {
            shell.request_redraw_at(ready);
            return;
        }
        if state.shown_at.is_none() {
            let parts = self.parts(None);
            let tones = self.look.tones;
            let scale = metal::scale();
            let painted = matter::picture_later(tones, self.at, self.radius, scale, &parts);
            let waited = now.saturating_duration_since(state.still_since) > Duration::from_secs(1);
            if painted.is_some() {
                // In the tests, whose time jumps, a picture painted before came in time:
                // a fade that starts at the last frame would leave the flat drawing.
                state.shown_at = Some(if cfg!(test) && waited { ready } else { now });
            } else if cfg!(test) && waited {
                // The time of the tests jumps ahead of the painting: they wait for it,
                // and the picture is there as if it had come in time. Other tests may
                // paint meanwhile: one picture is painted at a time.
                for _ in 0..200 {
                    metal::wait_for_painting();
                    if matter::picture_later(tones, self.at, self.radius, scale, &parts).is_some() {
                        state.shown_at = Some(ready);
                        break;
                    }
                }
            } else if metal::is_painting() {
                shell.request_redraw_at(now + Duration::from_millis(16));
                return;
            }
        }
        if state.shown_at.is_some()
            && let Some(rise) = self.rise()
        {
            let (tones, scale) = (self.look.tones, metal::scale());
            if matter::rise_later(tones, self.at, scale, &rise).is_none() {
                if cfg!(test) {
                    // As for the matter: the tests wait for it.
                    for _ in 0..200 {
                        metal::wait_for_painting();
                        if matter::rise_later(tones, self.at, scale, &rise).is_some() {
                            break;
                        }
                    }
                } else {
                    shell.request_redraw_at(now + Duration::from_millis(16));
                }
            }
        }
        let fade = if effects_enabled() {
            FADE
        } else {
            Duration::ZERO
        };
        if state.shown_at.is_some_and(|shown_at| now < shown_at + fade) {
            shell.request_redraw();
        }
    }

    /// Whether something is read right now.
    fn is_at_work(&self) -> bool {
        self.searching || self.pieces.iter().any(|piece| piece.reading)
    }

    fn target(&self, state: &State<What>, at: Option<Point>) -> Option<Target<What>> {
        let offset = at? - state.centre();
        let k = self.unit();
        let distance = offset.x.hypot(offset.y) / k;
        let angle = ring::angle_of(offset.x, offset.y);
        if distance <= CENTRE {
            return Some(Target::Centre);
        }
        // The lines are thin: they come first.
        if let Some(number) = lane::tie_at(&self.ties, (offset.x / k, offset.y / k)) {
            return Some(Target::Tie(number));
        }
        if let Some(index) = ring::hit(self.slices(), distance, angle) {
            return Some(Target::Part(self.pieces[index].slice.what));
        }
        let is_in = |(start, sweep): ring::Arc| (start..start + sweep).contains(&angle);
        if (RINGS[1].0 - 3.0..=OUTERMOST).contains(&distance) {
            let inside = self.inside_rests().into_iter();
            if let Some((parent, ..)) = inside
                .into_iter()
                .find(|(_, start, sweep)| is_in((*start, *sweep)))
            {
                return Some(Target::Inside(self.pieces[parent].slice.what));
            }
        }
        if (CENTRE..=OUTERMOST).contains(&distance) {
            let (small, hidden) = self.rests();
            if small.is_some_and(is_in) {
                return Some(Target::Rest);
            }
            if hidden.is_some_and(is_in) {
                return Some(Target::Hidden);
            }
        }
        if (FREE.0..=FREE.1).contains(&distance) {
            return self.band.as_ref()?.part_at(angle).map(Target::Band);
        }
        None
    }

    /// The names of the parts, where they are written at rest.
    pub fn labels(&self) -> Vec<Label> {
        let kind = self.kind();
        let k = self.unit();
        let tones = &self.look.tones;
        let mut all = Vec::new();
        let plus = self.plus();
        let mut spot = |index: usize,
                        place: Place,
                        name: &str,
                        size: String,
                        colour: Color,
                        quiet: bool,
                        lit: bool,
                        struck: bool,
                        keep_off,
                        short: Option<&str>| {
            let (inner, outer, start, sweep) = place;
            let ink = if quiet {
                // Lighter words as long as they read.
                let soft = mix(tones.ink, colour, 0.30);
                (0..8)
                    .map(|step| mix(soft, tones.ink, step as f32 / 7.0))
                    .find(|ink| colony_ui::contrast_ratio(*ink, colour) >= 4.9)
                    .unwrap_or(tones.ink)
            } else if lit {
                let (one, two) = (tones.on(colour), tones.on(tones.lit));
                let worst = |ink: Color| {
                    colony_ui::contrast_ratio(ink, colour)
                        .min(colony_ui::contrast_ratio(ink, tones.lit))
                };
                if worst(one) >= worst(two) { one } else { two }
            } else {
                tones.on(colour)
            };
            let spot = Spot {
                shape: self.sector(place),
                centre: self.at,
                start,
                sweep,
                inner: inner * k,
                outer: outer * k,
                first: inner < RINGS[1].0 - 1.0,
                alone: inner < RINGS[1].0 - 1.0 && outer > RINGS[0].1 + 1.0,
                name,
                size,
                ink,
                quiet,
                struck,
                keep_off,
                short,
            };
            if let Some(label) = names::place(index, &spot, &kind) {
                all.push(label);
            }
        };
        for index in 0..self.pieces.len() {
            let piece = &self.pieces[index];
            if piece.dimmed {
                continue;
            }
            let (colour, quiet) = self.colour_of(index);
            // Words on the gold of what is ticked read on that gold (go.png).
            let colour =
                if self.mode == Mode::Go && piece.ticked >= 0.5 && !self.holds_ticked_inside(index)
                {
                    mix(colour, ticked_face(tones), TICKED_ALPHA)
                } else {
                    colour
                };
            let size = format!("{}\u{a0}{}", piece.size.0, piece.size.1);
            let keep_off = plus
                .as_ref()
                .filter(|(owner, ..)| *owner == index)
                .map(|(_, line)| bounds_of(line));
            let lit = self.lit_of(index).is_some();
            spot(
                index,
                self.place_of(None, index),
                &piece.name,
                size,
                colour,
                quiet,
                lit,
                piece.gone,
                keep_off,
                piece.short.as_deref(),
            );
        }
        let count = self.pieces.len();
        for (number, (parent, start, sweep)) in self.inside_rests().into_iter().enumerate() {
            let Some(size) = &self.pieces[parent]
                .rest
                .as_ref()
                .filter(|_| !self.pieces[parent].dimmed)
            else {
                continue;
            };
            let size = format!("{}\u{a0}{}", size.0, size.1);
            let colour = self.look.tones.rank(self.rank_of(parent));
            let quiet = matches!(self.mode, Mode::Go | Mode::Waiting | Mode::Copies);
            let place = (RINGS[1].0, RINGS[1].1, start, sweep);
            let name = crate::i18n::t("the_rest");
            spot(
                count + number,
                place,
                name,
                size,
                mix(colour, tones.plate, 0.5),
                quiet,
                false,
                false,
                None,
                None,
            );
        }
        let (small, hidden) = self.rests();
        if let Some((start, sweep)) = small.filter(|_| !self.rest_name.is_empty()) {
            let size = format!("{}\u{a0}{}", self.rest.size.0, self.rest.size.1);
            let place = (RINGS[0].0, OUTERMOST, start, sweep);
            spot(
                usize::MAX - 1,
                place,
                &self.rest_name.clone(),
                size,
                tones.rank(0.0),
                false,
                false,
                false,
                None,
                None,
            );
        }
        if let (Some((start, sweep)), Some((_, name, centre))) = (hidden, &self.hidden) {
            let size = format!("{}\u{a0}{}", centre.size.0, centre.size.1);
            let place = (RINGS[0].0, OUTERMOST, start, sweep);
            spot(
                usize::MAX,
                place,
                name,
                size,
                mix(tones.plate, tones.ink, 0.07),
                false,
                false,
                false,
                None,
                None,
            );
        }
        all
    }

    /// "+62" on the part that grew the most, once: its part and its line.
    pub fn plus(&self) -> Option<(usize, Line)> {
        let index = self.pieces.iter().position(|piece| piece.plus.is_some())?;
        if self.mode != Mode::Today {
            return None;
        }
        let piece = &self.pieces[index];
        let text = piece.plus.clone()?;
        let kind = self.kind();
        let k = self.unit();
        let size = kind.px(38.0, 24.0);
        let font = kind.bold;
        let width = names::width(&text, font, size);
        let (inner, outer, start, sweep) = self.place_of(None, index);
        let radius = if outer > RINGS[1].0 {
            f32::midpoint(RINGS[1].0, RINGS[1].1)
        } else {
            f32::midpoint(inner, outer)
        } * k;
        let (from, to) = self
            .lit_of(index)
            .map_or((start, start + sweep), |(from, to, _)| (from, to));
        let half = (width / 2.0 + 14.0 * k) / radius;
        // Where the mock-up writes it: two thirds along what is new.
        let angle = (from + (to - from) * 0.64).min(to - half).max(start + half);
        if angle + half > start + sweep + 1e-3 {
            return None;
        }
        let at = lane::on(self.at, radius, angle);
        let color = self.look.tones.on(self.look.tones.lit);
        Some((
            index,
            Line {
                text,
                at,
                size,
                font,
                color,
                turn: 0.0,
                hold: Hold::Middle,
                struck: false,
                width,
            },
        ))
    }

    /// The names, placed again only when what they depend on changes.
    fn kept_labels(&self, state: &State<What>) -> Rc<Vec<Label>> {
        let mut hasher = std::hash::DefaultHasher::new();
        state.matter.hash(&mut hasher);
        self.look.typo.scale.to_bits().hash(&mut hasher);
        for piece in &self.pieces {
            (
                &piece.name,
                &piece.size,
                piece.gone,
                piece.dimmed,
                &piece.plus,
                &piece.rest,
                &piece.short,
                // The words on the gold of what is ticked take another ink.
                piece.ticked.to_bits(),
            )
                .hash(&mut hasher);
        }
        (
            &self.rest_name,
            &self.rest.size,
            self.hidden.as_ref().map(|h| &h.2.size),
        )
            .hash(&mut hasher);
        crate::i18n::t("the_rest").hash(&mut hasher);
        let key = hasher.finish();
        let mut kept = state.labels.borrow_mut();
        if let Some((known, labels)) = kept.as_ref()
            && *known == key
        {
            return labels.clone();
        }
        let labels = Rc::new(self.labels());
        *kept = Some((key, labels.clone()));
        labels
    }

    /// What the centre shows: what the pointer is on, or the folder.
    fn shown_centre(&self, state: &State<What>) -> (Centre, bool) {
        let hovered = match state.hover {
            Some(Target::Part(what)) => self
                .pieces
                .iter()
                .find(|piece| piece.slice.what == what)
                .map(|piece| Centre {
                    label: piece.name.clone(),
                    size: piece.size.clone(),
                    hint: piece.hint.to_string(),
                    ..Centre::default()
                }),
            Some(Target::Inside(what)) => self
                .pieces
                .iter()
                .find(|piece| piece.slice.what == what)
                .and_then(|piece| piece.rest.clone())
                .map(|size| Centre {
                    label: crate::i18n::t("the_rest").to_string(),
                    size,
                    ..Centre::default()
                }),
            Some(Target::Rest) => Some(self.rest.clone()),
            Some(Target::Tie(number)) => {
                let mut ties = self.ties.iter();
                let tie = ties.find(|tie| tie.number == number);
                tie.map(|tie| tie.centre.clone())
            }
            Some(Target::Hidden) => self.hidden.as_ref().map(|(.., centre)| centre.clone()),
            Some(Target::Band(part)) => self
                .band
                .as_ref()
                .map(|band| band.parts[part.index()].centre.clone()),
            _ => None,
        };
        match hovered {
            Some(centre) => (centre, true),
            None => (self.centre.clone(), false),
        }
    }

    /// The place of the button of the centre, from the corner of the widget.
    fn pill_at(&self, centre: &Centre) -> Option<Rectangle> {
        let (_, word) = centre.pill.as_ref()?;
        let k = self.unit();
        let kind = self.kind();
        let at = self.at;
        if k < 0.5 {
            let size = Size::new(54.0, 30.0) * kind.scale.max(1.0);
            return Some(Rectangle::new(
                Point::new(at.x - size.width / 2.0, at.y + 38.0 * kind.scale.max(1.0)),
                size,
            ));
        }
        let height = kind.px(42.0, 32.0);
        let words = kind.px(17.0, 15.0);
        let width = names::width(word, kind.medium, words) + kind.px(70.0, 54.0);
        Some(Rectangle::new(
            Point::new(at.x - width / 2.0, at.y + 92.0 * k),
            Size::new(width, height),
        ))
    }

    fn draw_pill_plate(&self, renderer: &mut Renderer, origin: Point, rect: Rectangle, lit: f32) {
        let tones = self.look.tones;
        let scale = metal::scale();
        let mut paint = metal::relief(&tones, Face::Rest);
        paint.drop = 3.0;
        paint.shadow = 0.6;
        let face = tones.face(Face::Rest);
        paint.line = Some(mix(
            face,
            if tones.dark { tones.ink } else { tones.matter },
            if tones.dark { 0.16 } else { 0.45 },
        ));
        paint.line_width = 1.5;
        let corner = rect.height / 2.0;
        let place = |handle: &iced::advanced::image::Handle,
                     margin: f32,
                     opacity: f32,
                     renderer: &mut Renderer| {
            let at = Rectangle::new(
                Point::new(origin.x + rect.x - margin, origin.y + rect.y - margin),
                Size::new(rect.width + 2.0 * margin, rect.height + 2.0 * margin),
            );
            metal::show(renderer, handle, at, opacity);
        };
        let (rest, margin) = metal::plate(
            tones,
            self.look.strong,
            rect.size(),
            corner,
            face,
            paint,
            scale,
        );
        place(&rest, margin, 1.0, renderer);
        if lit > 0.0 {
            let hover = tones.face(Face::Hover);
            let mut over = paint;
            over.line = Some(tones.accent);
            let (hovered, margin) = metal::plate(
                tones,
                self.look.strong,
                rect.size(),
                corner,
                hover,
                over,
                scale,
            );
            place(&hovered, margin, lit, renderer);
        }
    }

    fn draw_flat(&self, state: &State<What>, frame: &mut Frame) {
        let at = state.centre();
        let tones = self.look.tones;
        // Sectors and discs are drawn around the centre, which may slide.
        for part in &self.parts(Some(state)) {
            flat::draw(frame, at, &tones, part);
        }
    }

    /// `risen`: the chosen part is painted already, with its light, edge and glow.
    fn draw_overlays(&self, state: &State<What>, frame: &mut Frame, risen: bool) {
        let at = state.centre();
        let k = self.unit();
        let tones = self.look.tones;
        let gap = self.gap();
        let done = state.done(state.moved_at, MOVE);
        let kind = self.kind();
        let path_of = |place: Place| {
            let (inner, outer, start, sweep) = place;
            flat::sector(at, (inner * k, outer * k), start, sweep, gap)
        };
        let glass = |color: Color, alpha: f32| Color { a: alpha, ..color };
        let edge = (3.2 * k).max(2.0);
        let mut order: Vec<_> = (0..self.pieces.len()).collect();
        order.sort_by_key(|index| Some(*index) == self.chosen);
        for index in order {
            let piece = &self.pieces[index];
            let place = self.place_of(Some(state), index);
            let Some(path) = path_of(place) else {
                continue;
            };
            let (_, _, start, sweep) = place;
            if piece.dimmed {
                flat::fill(frame, &path, glass(tones.ground, 0.62));
            }
            if piece.reading {
                let since = state.now.saturating_duration_since(state.started);
                let beat = since.as_secs_f32() / BEAT.as_secs_f32() * TAU;
                let part = if effects_enabled() { beat.cos() } else { 0.0 };
                flat::fill(frame, &path, glass(tones.ground, 0.35 - 0.2 * part));
            }
            if piece.ticked > 0.0 && !self.holds_ticked_inside(index) {
                let share = (start, sweep * piece.ticked.min(1.0));
                let (inner, outer, ..) = place;
                if let Some(gold) = path_of((inner, outer, share.0, share.1)) {
                    flat::fill(frame, &gold, glass(ticked_face(&tones), TICKED_ALPHA));
                }
                frame.stroke(
                    &path,
                    Stroke::default().with_color(tones.accent).with_width(edge),
                );
            } else if (piece.mark == Mark::Waits && self.mode == Mode::Waiting)
                || (piece.mark == Mark::Copy && self.mode == Mode::Copies)
                || piece.tied
                || (piece.mark == Mark::Waits && matches!(self.mode, Mode::Today | Mode::Go))
            {
                let width = if piece.tied { edge * 0.6 } else { edge };
                frame.stroke(
                    &path,
                    Stroke::default().with_color(tones.accent).with_width(width),
                );
            }
            let target = Some(Target::Part(piece.slice.what));
            let strength = if state.pressed == target && state.hover == target {
                0.22
            } else if state.hover == target || self.held == Some(piece.slice.what) {
                0.11
            } else {
                0.0
            };
            if strength > 0.0 {
                flat::fill(frame, &path, glass(tones.ink, strength));
            }
        }
        // The chosen one rises: a glow, a lighter face, a lit edge.
        let shows_choice = matches!(
            self.mode,
            Mode::Today | Mode::Past | Mode::Start | Mode::Disk
        );
        if let Some(index) = self
            .chosen
            .filter(|_| done >= 1.0 && shows_choice && !risen)
        {
            let out = state.done(state.chosen_at, CHOOSE);
            if let Some(path) = path_of(self.place_of(Some(state), index)) {
                let glow = if self.mode == Mode::Today && self.pieces[index].grown {
                    tones.lit
                } else {
                    tones.accent
                };
                if tones.dark && !self.look.strong {
                    for (width, alpha) in [(22.0, 0.05), (14.0, 0.08), (8.0, 0.12)] {
                        let stroke = Stroke::default()
                            .with_color(glass(glow, alpha * out))
                            .with_width(width * k.max(0.6));
                        frame.stroke(&path, stroke);
                    }
                }
                flat::fill(frame, &path, glass(Color::WHITE, 0.05 * out));
                let color = if self.look.strong {
                    tones.ink
                } else if tones.dark {
                    mix(tones.accent, Color::WHITE, 0.25)
                } else {
                    tones.accent
                };
                frame.stroke(
                    &path,
                    Stroke::default()
                        .with_color(glass(color, out))
                        .with_width(edge),
                );
            }
        }
        // The thin parts, and what no file explains, under the pointer.
        let (small, hidden) = self.rests();
        for (arc, target, chosen) in [
            (small, Target::Rest, false),
            (hidden, Target::Hidden, self.is_hidden_chosen),
        ] {
            let Some(arc) = arc else {
                continue;
            };
            let (start, sweep) = self.arc_place(Some(state), arc);
            let lit = state.hover == Some(target) || chosen;
            if lit && let Some(path) = path_of((RINGS[0].0, OUTERMOST, start, sweep)) {
                flat::fill(frame, &path, glass(tones.ink, 0.11));
            }
        }
        for (parent, start, sweep) in self.inside_rests() {
            if self.pieces[parent].dimmed
                && let Some(path) = path_of((RINGS[1].0, RINGS[1].1, start, sweep))
            {
                flat::fill(frame, &path, glass(tones.ground, 0.62));
            }
            let target = Some(Target::Inside(self.pieces[parent].slice.what));
            if state.hover == target
                && let Some(path) = path_of((RINGS[1].0, RINGS[1].1, start, sweep))
            {
                flat::fill(frame, &path, glass(tones.ink, 0.11));
            }
        }
        // The band: what is ticked, the graduation, the cut at what is used.
        if let Some(band) = &self.band {
            if let Some(Target::Band(part)) = state.hover {
                let spans = band.spans();
                let (from, to) = match part {
                    BandPart::Here => (0.0, spans.here),
                    BandPart::Rest => (spans.here, spans.used.unwrap_or(spans.here)),
                    BandPart::Free => (spans.used.unwrap_or(TAU), TAU),
                };
                let band_at = (ring::BAND.0 * k, ring::BAND.1 * k);
                if let Some(path) = flat::sector(at, band_at, from, to - from, 1.0) {
                    flat::fill(frame, &path, glass(tones.ink, 0.12));
                }
            }
            if self.mode == Mode::Go {
                rim::draw_soon(frame, at, band, &tones, k);
            }
            rim::draw_marks(frame, at, band, &tones, k);
        }
        if done >= 1.0 {
            // The lines of the lane.
            let hovered = match state.hover {
                Some(Target::Tie(number)) => Some(number),
                _ => None,
            };
            lane::draw_ties(frame, at, k, &self.ties, hovered, &tones);
            if let Some(mouth) = self.to_bin.filter(|_| self.mode == Mode::Go) {
                let ticked: Vec<(f32, f32)> = self
                    .pieces
                    .iter()
                    .enumerate()
                    .filter(|(index, piece)| {
                        piece.ticked > 0.0 && !self.holds_ticked_inside(*index)
                    })
                    .map(|(_, piece)| piece)
                    .map(|piece| (piece.slice.start, piece.slice.sweep * piece.ticked.min(1.0)))
                    .collect();
                lane::draw_bin_way(frame, at, k, &ticked, mouth, &tones);
            }
            if let Some(way) = self.leader_way(state, &self.kept_labels(state)) {
                let leader = self.leader.as_ref().expect("a way has a leader");
                let shown = state.done(state.chosen_at, CHOOSE);
                if shown >= 0.5 {
                    lane::draw_leader(frame, &way, leader, &tones, kind.px(1.25, 1.0));
                }
            }
        }
        if done > 0.6 {
            let labels = self.kept_labels(state);
            let shift = at - self.at;
            for label in labels.iter() {
                for line in &label.lines {
                    let moved = Line {
                        at: line.at + shift,
                        ..line.clone()
                    };
                    moved.draw(frame);
                }
            }
            if let Some((_, line)) = self.plus() {
                Line {
                    at: line.at + shift,
                    ..line
                }
                .draw(frame);
            }
            if let Some(band) = &self.band {
                for line in rim::words(band, &tones, at, k, &kind, self.mode == Mode::Past) {
                    line.draw(frame);
                }
            }
        }
        self.draw_centre(state, frame, at);
        if self.searching {
            self.draw_search(state, frame, at);
        }
    }

    /// The way of the leader, when there is one.
    fn leader_way(&self, state: &State<What>, labels: &[Label]) -> Option<Vec<Point>> {
        let leader = self.leader.as_ref()?;
        let index = self.popped?;
        let (_, outer, start, sweep) = self.place_of(Some(state), index);
        let (from, to) = self
            .lit_of(index)
            .map_or((start, start + sweep), |(from, to, _)| (from, to));
        let k = self.unit();
        let scale = self.look.typo.scale / 1.25;
        let at = state.centre();
        let shift = at - self.at;
        let mut keep_off: Vec<Rectangle> = labels
            .iter()
            .filter(|label| label.piece == index)
            .flat_map(|label| label.lines.iter().map(bounds_of))
            .map(|place| Rectangle::new(place.position() + shift, place.size()))
            .collect();
        if let Some((owner, line)) = self.plus()
            && owner == index
        {
            let place = bounds_of(&line);
            keep_off.push(Rectangle::new(place.position() + shift, place.size()));
        }
        Some(lane::leader_way(
            at,
            k,
            scale,
            outer * k,
            (from, to),
            leader,
            &keep_off,
        ))
    }

    /// Where the leader ends, in the widget, for the tests.
    pub fn leader_end(&self) -> Option<Point> {
        let state = State::default();
        let state = State {
            from: self.at,
            at: self.at,
            ..state
        };
        self.leader_way(&state, &self.labels())
            .and_then(|way| way.last().copied())
    }

    fn draw_centre(&self, state: &State<What>, frame: &mut Frame, at: Point) {
        let tones = &self.look.tones;
        let k = self.unit();
        let kind = self.kind();
        let (shown, is_hovered) = self.shown_centre(state);
        let well = self.well_colour();
        let ink = self.look.readable_on(tones.ink, well);
        let soft = tones.soft_on(well);
        let radius = CENTRE * k;
        let room = |dy: f32| 2.0 * (radius * radius - dy * dy).max(0.0).sqrt() - 24.0 * k;
        // Each text by its base line, as the mock-up places them.
        let middle = |base: f32, size: f32| base - 0.36 * size;
        let write = |frame: &mut Frame, text: &str, base: f32, size: f32, font, color| {
            let size = {
                let wide = names::width(text, font, size);
                let room = room(middle(base, size) - at.y + size * 0.4).max(1.0);
                if wide > room {
                    (size * room / wide).max(size * 0.55)
                } else {
                    size
                }
            };
            let width = names::width(text, font, size);
            let text = if width > room(middle(base, size) - at.y).max(1.0) * 1.05 {
                crate::ui::fit::fit(
                    text,
                    font,
                    size,
                    room(middle(base, size) - at.y).max(1.0),
                    1,
                )
            } else {
                text.to_string()
            };
            Line {
                width: names::width(&text, font, size),
                text,
                at: Point::new(at.x, middle(base, size)),
                size,
                font,
                color,
                turn: 0.0,
                hold: Hold::Middle,
                struck: false,
            }
            .draw(frame);
        };
        let unit = shown
            .unit
            .clone()
            .unwrap_or_else(|| shown.size.1.to_string());
        let pill = if is_hovered {
            None
        } else {
            self.pill_at(&shown)
        };
        if k < 0.5 {
            let big = kind.px(58.0, 58.0);
            write(
                frame,
                &shown.size.0,
                at.y + 4.0 * kind.scale,
                big,
                kind.bold,
                ink,
            );
            write(
                frame,
                &unit,
                at.y + 28.0 * kind.scale,
                kind.px(16.0, 16.0),
                kind.medium,
                soft,
            );
        } else {
            write(
                frame,
                &shown.label,
                at.y - 84.0 * k,
                kind.px(20.0, 15.0),
                kind.medium,
                soft,
            );
            let big = (120.0 * k).round();
            write(frame, &shown.size.0, at.y + 27.0 * k, big, kind.bold, ink);
            write(
                frame,
                &unit,
                at.y + 69.0 * k,
                kind.px(23.0, 17.0),
                kind.medium,
                soft,
            );
        }
        let below = match pill {
            Some(rect) => {
                let rect = Rectangle::new(rect.position() + (at - self.at), rect.size());
                let lit = state.hover == Some(Target::Centre)
                    && (self.on_press)(Target::Centre).is_some();
                let pressed = lit && state.pressed == Some(Target::Centre);
                if lit {
                    let face = Path::rounded_rectangle(
                        rect.position(),
                        rect.size(),
                        iced::border::radius(rect.height / 2.0),
                    );
                    // Pressed, the button sinks.
                    let (color, alpha) = if pressed {
                        (tones.well, 0.45)
                    } else {
                        (tones.ink, 0.08)
                    };
                    frame.fill(&face, Color { a: alpha, ..color });
                }
                if let Some((icon, word)) = &shown.pill {
                    let words = kind.px(17.0, 15.0);
                    let icon_size = (words * 1.3).round();
                    let gap = (words * 0.55).round();
                    let word_width = if k < 0.5 {
                        0.0
                    } else {
                        names::width(word, kind.medium, words)
                    };
                    let total = icon_size + if k < 0.5 { 0.0 } else { gap + word_width };
                    let left = rect.center_x() - total / 2.0;
                    let middle_y = rect.center_y();
                    let face = tones.face(Face::Rest);
                    icons::draw(
                        frame,
                        icon,
                        Point::new(left + icon_size / 2.0, middle_y),
                        icon_size,
                        2.1,
                        tones.icon_on(Face::Rest),
                    );
                    if k >= 0.5 {
                        Line {
                            text: word.clone(),
                            at: Point::new(left + icon_size + gap, middle_y),
                            size: words,
                            font: kind.medium,
                            color: self.look.readable_on(tones.ink, face),
                            turn: 0.0,
                            hold: Hold::Start,
                            struck: false,
                            width: word_width,
                        }
                        .draw(frame);
                    }
                }
                rect.y + rect.height
            }
            None => at.y + if k < 0.5 { 38.0 * kind.scale } else { 92.0 * k },
        };
        let mut lines = Vec::new();
        if !shown.note.is_empty() {
            lines.push(&shown.note);
        }
        if (is_hovered || shown.pill.is_none()) && !shown.hint.is_empty() {
            lines.push(&shown.hint);
        }
        let size = kind.px(15.0, 13.0);
        let faint = self.look.readable_on(self.look.faint, well);
        for (index, line) in lines.into_iter().enumerate() {
            let base = below + size * (1.3 + 1.25 * index as f32);
            if base - at.y < radius - size * 0.6 {
                write(frame, line, base, size, kind.medium, faint);
            }
        }
    }

    /// The empty rings of an analysis, with a light that goes around them.
    fn draw_search(&self, state: &State<What>, frame: &mut Frame, at: Point) {
        let tones = &self.look.tones;
        let k = self.unit();
        let has_parts = !self.pieces.is_empty();
        if !has_parts {
            for (index, (inner, outer)) in RINGS.into_iter().enumerate() {
                let strength = if index == 0 { 0.09 } else { 0.05 };
                if let Some(path) = flat::sector(at, (inner * k, outer * k), 0.0, TAU, 0.0) {
                    flat::fill(frame, &path, mix(tones.plate, tones.warm, strength * 2.0));
                }
            }
        }
        if !effects_enabled() {
            return;
        }
        let elapsed = state.now.saturating_duration_since(state.started);
        let turn = (elapsed.as_secs_f32() / TURN.as_secs_f32()).fract() * TAU;
        const TAIL: u8 = 24;
        let band = (RINGS[0].0 * k, OUTERMOST * k);
        for step in 0..TAIL {
            let part = f32::from(step) / f32::from(TAIL);
            let (start, sweep) = if has_parts {
                (turn + part * 1.5, (1.0 - part) * 1.5)
            } else {
                (turn + part * 1.5, 1.5 / f32::from(TAIL) + 0.06)
            };
            if let Some(path) = flat::sector(at, band, start, sweep, 0.0) {
                let color = if has_parts {
                    Color {
                        a: 0.013,
                        ..tones.ink
                    }
                } else {
                    mix(tones.plate, tones.warm, 0.09 + 0.5 * part * part)
                };
                flat::fill(frame, &path, color);
            }
        }
    }
}

/// How much the gold of what is ticked covers the part under it.
const TICKED_ALPHA: f32 = 0.86;

/// The gold of what is ticked to go.
fn ticked_face(tones: &Tones) -> Color {
    if tones.dark {
        mix(mix(tones.accent, tones.growth, 0.15), tones.ground, 0.37)
    } else {
        mix(tones.accent, tones.surface, 0.55)
    }
}

/// The box of a line that is not turned.
fn bounds_of(line: &Line) -> Rectangle {
    let corners = line.corners();
    let xs = corners.iter().map(|corner| corner.x);
    let ys = corners.iter().map(|corner| corner.y);
    let (left, right) = (
        xs.clone().fold(f32::MAX, f32::min),
        xs.fold(f32::MIN, f32::max),
    );
    let (top, bottom) = (
        ys.clone().fold(f32::MAX, f32::min),
        ys.fold(f32::MIN, f32::max),
    );
    Rectangle::new(Point::new(left, top), Size::new(right - left, bottom - top)).expand(4.0)
}

impl<What, Message> Widget<Message, Theme, Renderer> for Dial<'_, What, Message>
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
                } else if !self.is_flat() {
                    self.bring_matter(state, *now, shell);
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
        let bounds = layout.bounds();
        let shown = if self.is_flat() {
            0.0
        } else {
            state.matter_shown()
        };
        if shown < 1.0 || state.matter_is_new() {
            paint(renderer, bounds, |frame| self.draw_flat(state, frame));
        }
        if shown > 0.0 {
            let parts = self.parts(None);
            let tones = self.look.tones;
            // Painted already: the window only shows it once it is.
            if let Some((handle, area)) =
                matter::picture_later(tones, self.at, self.radius, metal::scale(), &parts)
            {
                let area = Rectangle::new(
                    area.position() + (bounds.position() - Point::ORIGIN),
                    area.size(),
                );
                metal::show(renderer, &handle, area, shown);
            }
        }
        let offset = bounds.position() - Point::ORIGIN;
        let risen = (shown > 0.0 && state.done(state.moved_at, MOVE) >= 1.0)
            .then(|| self.rise())
            .flatten()
            .and_then(|rise| {
                matter::rise_painted(&self.look.tones, self.at, metal::scale(), &rise)
            });
        if let Some((handle, area)) = &risen {
            let out = state.done(state.chosen_at, CHOOSE);
            let area = Rectangle::new(area.position() + offset, area.size());
            metal::show(renderer, handle, area, shown * out);
        }
        let risen = risen.is_some();
        let (centre, is_hovered) = self.shown_centre(state);
        if !is_hovered && let Some(rect) = self.pill_at(&centre) {
            let lit = f32::from(u8::from(
                state.hover == Some(Target::Centre) && (self.on_press)(Target::Centre).is_some(),
            ));
            let origin = bounds.position() + (state.centre() - self.at);
            self.draw_pill_plate(renderer, origin, rect, lit);
        }
        renderer.with_layer(bounds, |renderer| {
            paint(renderer, bounds, |frame| {
                self.draw_overlays(state, frame, risen);
            });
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

impl<'a, What, Message> From<Dial<'a, What, Message>> for Element<'a, Message>
where
    What: Copy + PartialEq + 'static,
    Message: Clone + 'a,
{
    fn from(dial: Dial<'a, What, Message>) -> Self {
        Self::new(dial)
    }
}

#[cfg(test)]
mod tests;
