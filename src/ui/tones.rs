//! The ten colours of the cadran and what is made from them, taken from the active
//! palette. Each has one job: ochre and bronze for folders, orange for growth only,
//! the accent for commands and what is chosen, ink for text, sand for the rest of the
//! text. Another theme is another set of ten.

use super::look::mix;
use colony_ui::theme::{
    ColorExt, ThemePalette, active_palette, contrast_ratio, effective_accent, is_high_contrast,
};
use iced::Color;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tones {
    pub dark: bool,
    /// The folders have a hue far from orange: none is added to them.
    pub cold: bool,
    /// High contrast: flat drawing, ink edges, larger steps.
    pub strong: bool,

    pub ground: Color,
    /// The page.
    pub surface: Color,
    /// What stands out of a surface: keys, buttons.
    pub raised: Color,
    pub line: Color,
    pub ink: Color,
    pub soft: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub growth: Color,
    /// The metal of the folders.
    pub matter: Color,

    pub warm: Color,
    /// The smallest folder.
    pub low: Color,
    /// A folder that has grown.
    pub fed: Color,
    /// The part of it that is new.
    pub lit: Color,
    /// The band of the disk: this folder, the rest of the disk.
    pub here: Color,
    pub rest: Color,
    /// Growth as text on the page.
    pub grown_text: Color,
    /// Hollows: what is typed in, what holds keys.
    pub well: Color,
    /// What stays free on the disk.
    pub free: Color,
    /// The body of the dial.
    pub plate: Color,
    /// The rim of the dial and the housing of the keys.
    pub case: Color,
    pub field: Color,
    /// What shadows are made of.
    pub shade: Color,
}

const BLACK: Color = Color::BLACK;
const WHITE: Color = Color::WHITE;

impl Tones {
    pub fn current() -> Self {
        Self::of(&active_palette(), effective_accent(), is_high_contrast())
    }

    pub fn of(palette: &ThemePalette, accent: Color, strong: bool) -> Self {
        let dark = !palette.bg_primary.is_light();
        let text_floor = if strong { 7.0 } else { 4.5 };
        let muted = palette.text_muted;
        // The metal of a light theme is its muted text a quarter of the way to its
        // ground: Parchment's #6e5a3e gives the design's #8c7f63.
        let matter = if dark {
            muted
        } else {
            mix(muted, palette.bg_primary, 0.25)
        };
        // A light ground is a little darker, so that the page stands above it.
        let ground = if dark {
            palette.bg_primary
        } else {
            mix(palette.bg_primary, muted, 0.12)
        };
        let ink = if dark {
            mix(palette.text_primary, WHITE, 0.75)
        } else {
            readable(palette.text_primary, ground, BLACK, 7.0)
        };
        let (surface, raised, line) = if dark {
            let towards = mix(matter, ink, 0.3);
            (
                mix(ground, towards, 0.14),
                mix(ground, towards, 0.31),
                mix(ground, towards, 0.36),
            )
        } else {
            (
                mix(palette.bg_primary, WHITE, 0.5),
                mix(palette.bg_primary, WHITE, 0.75),
                mix(ground, muted, 0.27),
            )
        };
        // Readable on the page and on the ground, whichever is harder.
        let floor = if strong { 7.0 } else { 4.6 };
        let soft = readable(mix(ink, ground, 0.25), surface, ink, floor);
        let soft = readable(soft, ground, ink, floor);
        // High contrast: the words of the main button at 7 to 1, the accent moving
        // away from the middle when it has to.
        let accent = if strong {
            let towards = if contrast_ratio(accent, WHITE) >= contrast_ratio(accent, BLACK) {
                BLACK
            } else {
                WHITE
            };
            let words = if towards == BLACK { WHITE } else { BLACK };
            for_text(accent, towards, words)
        } else {
            accent
        };
        let near_black = mix(accent, BLACK, 0.88);
        let near_white = mix(accent, WHITE, 0.94);
        // Tinted when that reads well, plain black or white for an accent in the middle.
        let tinted = better(accent, &[near_black, near_white]);
        let on_accent = if contrast_ratio(tinted, accent) >= text_floor {
            tinted
        } else {
            better(accent, &[tinted, BLACK, WHITE])
        };
        let growth = growth(palette, dark);
        let cold = hue_distance(matter, growth).is_none_or(|distance| distance > 45.0);
        let (k, w) = (BLACK, WHITE);

        let warm = if cold {
            matter
        } else {
            mix(matter, growth, if dark { 0.20 } else { 0.06 })
        };
        // High contrast doubles the steps between ranks.
        let low = if strong {
            mix(ground, warm, if dark { 0.10 } else { 0.05 })
        } else {
            mix(ground, warm, if dark { 0.30 } else { 0.20 })
        };
        let fed = if dark {
            mix(growth, ground, 0.25)
        } else {
            mix(growth, surface, 0.60)
        };
        let lit = if dark && !cold {
            mix(growth, accent, 0.18)
        } else {
            growth
        };
        let brass = if dark {
            mix(
                mix(matter, ink, 0.42),
                growth,
                if cold { 0.0 } else { 0.10 },
            )
        } else {
            mix(matter, ink, 0.30)
        };
        let (here, rest) = if dark {
            (mix(brass, ground, 0.26), mix(ground, brass, 0.30))
        } else {
            (mix(brass, surface, 0.22), mix(ground, brass, 0.46))
        };
        let grown_text = if contrast_ratio(growth, surface) >= text_floor + 0.1 {
            growth
        } else {
            readable(growth, surface, ink, text_floor + 0.3)
        };
        // High contrast: every piece keeps ink at 7 to 1 on it.
        let (warm, low, fed, lit, here, rest) = if strong {
            let calm =
                |color: Color| for_text(color, if dark { ground } else { w }, extreme(dark, ink));
            (
                calm(warm),
                calm(low),
                calm(fed),
                calm(lit),
                calm(here),
                calm(rest),
            )
        } else {
            (warm, low, fed, lit, here, rest)
        };
        let well = if dark {
            mix(ground, k, 0.45)
        } else {
            mix(ground, matter, 0.30)
        };
        Self {
            dark,
            cold,
            strong,
            ground,
            surface,
            raised,
            line: if strong { soft } else { line },
            ink,
            soft,
            accent,
            on_accent,
            growth,
            matter,
            warm,
            low,
            fed,
            lit,
            here,
            rest,
            grown_text,
            well,
            free: if dark { well } else { mix(ground, w, 0.38) },
            plate: if dark {
                mix(ground, surface, 0.55)
            } else {
                mix(ground, w, 0.45)
            },
            case: if dark {
                mix(surface, raised, 0.30)
            } else {
                mix(ground, w, 0.62)
            },
            field: if dark {
                mix(ground, k, 0.30)
            } else {
                mix(surface, w, 0.5)
            },
            shade: if dark { k } else { mix(ink, matter, 0.4) },
        }
    }

    /// Folders, from the smallest (0) to the largest (1).
    pub fn rank(&self, k: f32) -> Color {
        mix(self.low, self.warm, k)
    }

    /// The other contents of a folder that has grown.
    pub fn kin(&self, k: f32) -> Color {
        let (from, part) = if self.dark {
            (self.ground, 0.44)
        } else {
            (self.surface, 0.26)
        };
        let kin = mix(from, self.growth, part - 0.13 * k);
        if self.strong {
            for_text(
                kin,
                if self.dark { self.ground } else { WHITE },
                extreme(self.dark, self.ink),
            )
        } else {
            kin
        }
    }

    /// The colour of a text over `fill`: the most readable of ink, the colour on the
    /// accent and two near blacks or whites.
    pub fn on(&self, fill: Color) -> Color {
        let third = if self.dark {
            mix(self.on_accent, BLACK, 0.4)
        } else {
            mix(self.raised, WHITE, 0.5)
        };
        let deepest = extreme(false, self.ink);
        let palest = extreme(true, self.ink);
        better(fill, &[self.ink, self.on_accent, third, deepest, palest])
    }

    /// The face of a key or a button in a state.
    pub fn face(&self, state: Face) -> Color {
        let hover = if self.dark { self.ink } else { self.matter };
        let face = match state {
            Face::Rest | Face::Focus => self.raised,
            Face::Hover => mix(self.raised, hover, 0.13),
            Face::Pressed => mix(self.raised, self.well, 0.55),
            Face::View => mix(
                self.well,
                mix(self.accent, self.growth, 0.55),
                if self.dark { 0.27 } else { 0.20 },
            ),
            Face::Page => mix(
                self.raised,
                mix(self.accent, self.growth, 0.4),
                if self.dark { 0.16 } else { 0.10 },
            ),
            Face::Off => mix(self.raised, self.well, 0.62),
        };
        if self.strong && state != Face::Off {
            for_text(
                face,
                if self.dark { self.ground } else { WHITE },
                extreme(self.dark, self.ink),
            )
        } else {
            face
        }
    }

    /// The words on a face: dim when it cannot be pressed.
    pub fn words_on(&self, state: Face) -> Color {
        let face = self.face(state);
        if state == Face::Off {
            readable(mix(self.ink, face, 0.55), face, self.ink, 3.0)
        } else {
            readable(
                self.ink,
                face,
                self.on(face),
                if self.strong { 7.0 } else { 4.5 },
            )
        }
    }

    /// The colour of an icon on a face.
    pub fn icon_on(&self, state: Face) -> Color {
        let face = self.face(state);
        if state == Face::Off {
            readable(mix(self.accent, face, 0.55), face, self.ink, 2.0)
        } else {
            readable(self.accent, face, self.ink, 3.0)
        }
    }

    /// Sand on a fill other than the page.
    pub fn soft_on(&self, fill: Color) -> Color {
        readable(
            self.soft,
            fill,
            self.on(fill),
            if self.strong { 7.0 } else { 4.5 },
        )
    }

    /// A number that changes when any colour changes: the key of what is painted.
    pub fn key(&self) -> u64 {
        let all = [
            self.ground,
            self.surface,
            self.raised,
            self.line,
            self.ink,
            self.accent,
            self.growth,
            self.matter,
        ];
        let mut key = u64::from(self.strong) | u64::from(self.dark) << 1;
        for color in all {
            for part in [color.r, color.g, color.b] {
                key = key.wrapping_mul(0x100_0000_01b3) ^ u64::from((part * 255.0).round() as u8);
            }
        }
        key
    }
}

/// The states of a key, a button or a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Rest,
    Hover,
    Pressed,
    /// The keyboard is on it.
    Focus,
    /// The view on screen: sunk, amber.
    View,
    /// The page that is open: raised, an accent edge.
    Page,
    Off,
}

/// Growth: between the warning and the error of the theme, at full strength on a dark
/// ground and a little deeper on a light one. It is orange on every theme: a pale one
/// (Nord, Tokyo Night) is made as vivid as the design's, and a theme whose warning is
/// not warm (Oxocarbon's is teal) takes the design's own orange.
fn growth(palette: &ThemePalette, dark: bool) -> Color {
    let orange = mix(palette.warning, palette.error, 0.3);
    let vivid = if hue(orange).is_some_and(is_orange) {
        let most = orange.r.max(orange.g).max(orange.b).max(0.01);
        let [r, g, b] = [orange.r, orange.g, orange.b].map(|part| part / most);
        // The same hue, at least as saturated as the design's (#ff8a2b is 0.83).
        let saturation = 1.0 - r.min(g).min(b);
        let more = (LEAST_SATURATION / saturation.max(0.01)).max(1.0);
        let [r, g, b] = [r, g, b].map(|part| (1.0 - more * (1.0 - part)).clamp(0.0, 1.0));
        Color::from_rgb(r, g, b)
    } else {
        Color::from_rgb8(0xff, 0x8a, 0x2b)
    };
    if dark { vivid } else { mix(vivid, BLACK, 0.1) }
}

/// How saturated growth is at least.
const LEAST_SATURATION: f32 = 0.8;

/// Hues from red to orange, in degrees.
fn is_orange(hue: f32) -> bool {
    hue <= 50.0 || hue >= 345.0
}

/// The text that reads best on what `calm` moves towards: almost white on a dark
/// theme, almost black on a light one. [`Tones::on`] offers both.
fn extreme(dark: bool, ink: Color) -> Color {
    if dark {
        mix(WHITE, ink, 0.08)
    } else {
        mix(BLACK, ink, 0.02)
    }
}

/// `color` moved towards `calm` until `ink` reads on it at 7 to 1.
fn for_text(color: Color, calm: Color, ink: Color) -> Color {
    (0u8..=20)
        .map(|step| mix(color, calm, f32::from(step) / 20.0))
        .find(|color| contrast_ratio(ink, *color) >= 7.0)
        .unwrap_or(calm)
}

/// The most readable of `choices` on `fill`.
fn better(fill: Color, choices: &[Color]) -> Color {
    choices
        .iter()
        .copied()
        .max_by(|a, b| contrast_ratio(*a, fill).total_cmp(&contrast_ratio(*b, fill)))
        .unwrap_or(BLACK)
}

/// `color` moved towards `strong` until it reads at `floor` on `background`.
pub fn readable(color: Color, background: Color, strong: Color, floor: f32) -> Color {
    (0u8..=20)
        .map(|step| mix(color, strong, f32::from(step) / 20.0))
        .find(|color| contrast_ratio(*color, background) >= floor)
        .unwrap_or(strong)
}

/// The hue of a colour, in degrees. `None` for a grey.
fn hue(color: Color) -> Option<f32> {
    let Color { r, g, b, .. } = color;
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let range = most - least;
    if range < 0.08 {
        return None;
    }
    let sixth = if most == r {
        (g - b) / range
    } else if most == g {
        2.0 + (b - r) / range
    } else {
        4.0 + (r - g) / range
    };
    Some((sixth * 60.0).rem_euclid(360.0))
}

/// How far apart two hues are, in degrees. `None` when one is a grey.
fn hue_distance(a: Color, b: Color) -> Option<f32> {
    let distance = (hue(a)? - hue(b)?).abs();
    Some(distance.min(360.0 - distance))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::demo::with_globals;
    use crate::ui::metal::relief;
    use colony_ui::theme::{THEME_FAMILIES, set_active_theme, set_high_contrast};

    fn hex(value: u32) -> Color {
        Color::from_rgb8((value >> 16) as u8, (value >> 8) as u8, value as u8)
    }

    fn every_theme(mut check: impl FnMut(&str, Tones)) {
        with_globals(|| {
            for strong in [false, true] {
                set_high_contrast(strong);
                for family in THEME_FAMILIES {
                    for variant in family.variants {
                        set_active_theme(family.key, variant.key);
                        let name = format!("{} {} strong={strong}", family.key, variant.key);
                        check(&name, Tones::current());
                    }
                }
            }
            set_high_contrast(false);
        });
    }

    #[test]
    fn there_are_59_themes() {
        let count: usize = THEME_FAMILIES
            .iter()
            .map(|family| family.variants.len())
            .sum();
        assert_eq!(count, 59);
    }

    /// The rules of the design, on every theme, with and without high contrast.
    #[test]
    fn every_theme_keeps_the_rules() {
        every_theme(|name, t| {
            let text = if t.strong { 7.0 } else { 4.5 };
            let ratio = contrast_ratio;
            // Text on every piece of the dial.
            let pieces = [1.0, 0.9, 0.56, 0.37, 0.21, 0.09, 0.0].map(|k| t.rank(k));
            let others = [t.fed, t.lit, t.kin(0.0), t.kin(1.0), t.here, t.rest];
            for fill in pieces.iter().chain(&others) {
                let on = ratio(t.on(*fill), *fill);
                assert!(on >= text, "{name}: text {on} on {fill:?}");
            }
            for (fill, what) in [(t.surface, "page"), (t.ground, "ground")] {
                let soft = ratio(t.soft, fill);
                assert!(soft >= text, "{name}: soft {soft} on the {what}");
                let ink = ratio(t.ink, fill);
                assert!(ink >= text, "{name}: ink {ink} on the {what}");
            }
            // Neighbouring ranks are told apart. The mock-up's own small steps
            // (0.09 to 0) are 1.07 on Lily: the joints between pieces do the rest.
            for pair in [0.9, 0.56, 0.37, 0.21, 0.09, 0.0].windows(2) {
                let step = ratio(t.rank(pair[0]), t.rank(pair[1]));
                // High contrast keeps text at 7 to 1 on each piece, which leaves
                // less room between them: its 2 px ink edges tell them apart.
                let least = if t.strong { 1.0 } else { 1.03 };
                assert!(step >= least, "{name}: ranks {pair:?} {step}");
            }
            let biggest = ratio(t.rank(1.0), t.rank(0.0));
            let least = if t.strong { 1.1 } else { 1.5 };
            assert!(biggest >= least, "{name}: ranks {biggest}");
            let page = ratio(t.surface, t.ground);
            assert!(page >= 1.1, "{name}: page {page}");
            // The mock-up's own Parchment gives 1.38: on a light ground the shadow
            // and the bevel do the rest. High contrast adds an ink edge.
            let key = ratio(t.face(Face::Rest), t.ground);
            assert!(key >= if t.dark { 1.4 } else { 1.15 }, "{name}: key {key}");
            if t.strong {
                let edge = relief(&t, Face::Rest)
                    .line
                    .map(|line| ratio(line, t.ground));
                assert!(edge.is_some_and(|edge| edge >= 3.0), "{name}: key edge");
            }
            let button = ratio(t.on_accent, t.accent);
            assert!(button >= text, "{name}: main button {button}");
            let grown = ratio(t.grown_text, t.surface);
            assert!(grown >= text, "{name}: growth text {grown}");
            for state in [
                Face::Rest,
                Face::Hover,
                Face::Pressed,
                Face::View,
                Face::Page,
            ] {
                let words = ratio(t.words_on(state), t.face(state));
                assert!(words >= text, "{name}: words {words} on {state:?}");
            }
        });
    }

    /// The part that is new stands out of the folder that has grown, unless high
    /// contrast draws a line between them instead.
    #[test]
    fn the_new_part_stands_out() {
        every_theme(|name, t| {
            if t.strong {
                return;
            }
            let lit = contrast_ratio(t.lit, t.fed);
            assert!(lit >= 1.2, "{name}: {lit}");
        });
    }

    /// Lily and Parchment are the two themes the design was drawn with. Their roles are
    /// close to the hand-picked values of the mock-up (kit.py LILY and PARCHMENT).
    #[test]
    fn lily_and_parchment_are_close_to_the_design() {
        with_globals(|| {
            set_active_theme("stellar_blade", "lily");
            let lily = Tones::current();
            set_active_theme("parchment", "light");
            let parchment = Tones::current();
            let near = |name: &str, got: Color, want: u32, most: u8| {
                let want = hex(want);
                let gap = [got.r - want.r, got.g - want.g, got.b - want.b]
                    .map(|part| (part.abs() * 255.0).round() as u8)
                    .into_iter()
                    .max()
                    .unwrap_or(0);
                assert!(gap <= most, "{name}: {got:?} is {gap} from {want:?}");
            };
            near("lily ground", lily.ground, 0x111010, 12);
            near("lily surface", lily.surface, 0x2a241b, 12);
            near("lily raised", lily.raised, 0x483b2a, 12);
            near("lily line", lily.line, 0x504431, 12);
            near("lily ink", lily.ink, 0xfff1cc, 12);
            near("lily soft", lily.soft, 0xc8b994, 12);
            near("lily accent", lily.accent, 0xffd23c, 12);
            near("lily on accent", lily.on_accent, 0x1d1503, 12);
            near("lily growth", lily.growth, 0xff8a2b, 12);
            near("lily matter", lily.matter, 0xa8842c, 12);
            assert!(lily.dark && !lily.cold);

            near("parchment ground", parchment.ground, 0xe4d8b8, 12);
            near("parchment surface", parchment.surface, 0xfaf4e3, 12);
            near("parchment raised", parchment.raised, 0xfffaf0, 12);
            // The theme's ground is a little bluer than the drawn one.
            near("parchment line", parchment.line, 0xc9b78f, 14);
            // The theme's own ink is the one of the design.
            near("parchment ink", parchment.ink, 0x2b1d0e, 12);
            near("parchment soft", parchment.soft, 0x5f4d35, 12);
            near("parchment accent", parchment.accent, 0x801f2c, 12);
            near("parchment on accent", parchment.on_accent, 0xfff6e4, 16);
            // Gaps of the palette, kept on purpose. Growth: the theme's warning is a
            // brown (#b87333) and Gigas keeps its hue, deeper than the drawn #e2600c.
            near("parchment growth", parchment.growth, 0xe2600c, 72);
            // Matter: the theme's muted text (#6e5a3e) moved towards its ground.
            near("parchment matter", parchment.matter, 0x8c7f63, 6);
            assert!(!parchment.dark && !parchment.cold);
        });
    }

    /// What grew is orange, and vivid, on every theme: Oxocarbon's warning is teal,
    /// Nord's and Tokyo Night's are pale.
    #[test]
    fn growth_is_orange_on_every_theme() {
        every_theme(|name, t| {
            let hue = hue(t.growth);
            assert!(hue.is_some_and(is_orange), "{name}: {hue:?}");
            let Color { r, g, b, .. } = t.growth;
            let saturation = 1.0 - r.min(g).min(b) / r.max(g).max(b);
            assert!(
                saturation >= LEAST_SATURATION - 0.01,
                "{name}: {saturation}"
            );
        });
    }

    #[test]
    fn a_blue_theme_is_cold() {
        with_globals(|| {
            set_active_theme("nord", "dark");
            assert!(Tones::current().cold);
        });
    }
}
