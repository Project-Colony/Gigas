//! The colours and the sizes of one frame, worked out from the active palette,
//! the text size and the size of the window.

use super::tones::Tones;
use colony_ui::theme::{ColorExt, active_palette, contrast_on, contrast_ratio, is_high_contrast};
use colony_ui::{Typography, is_dyslexia_font};
use iced::{Color, Size};

/// The window of the tests, and the smallest that the old sizes were written for.
pub const DRAWN_FOR: Size = Size::new(1160.0, 560.0);
/// The window the program opens with: a quarter of a wide monitor, the short form
/// of the design.
pub const OPENS_AT: Size = Size::new(1270.0, 700.0);
/// The window of the mock-up, where the texts are 1.25 times their size.
pub const DESIGN: Size = Size::new(2540.0, 1400.0);
/// How much a larger window enlarges the texts.
const LARGEST_TEXT: f32 = 1.25;

#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub typo: Typography,
    /// The enlargement that comes from the window alone.
    pub zoom: f32,
    /// High contrast.
    pub strong: bool,
    /// How many lines the small text of a list may take: two when letters are
    /// large or the window is narrow.
    pub detail_lines: u8,

    pub ground: Color,
    /// The centre of the circle, and what is under a control.
    pub surface: Color,
    pub line: Color,
    /// The names and the figures.
    pub heading: Color,
    pub muted: Color,
    /// The quietest text: dates and key hints.
    pub faint: Color,
    /// What cannot be pressed now.
    pub disabled: Color,
    pub accent: Color,
    /// What the circle is tinted with: the accent, unless it looks like the
    /// colour of growth.
    tint: Color,
    /// What has grown.
    pub grown: Color,
    pub grown_light: Color,
    pub error: Color,
    /// The ten colours of the cadran and what comes from them.
    pub tones: Tones,
}

impl Look {
    pub fn current(window: Size) -> Self {
        let palette = active_palette();
        let tones = Tones::current();
        let ground = tones.ground;
        let light = !tones.dark;
        let strong = is_high_contrast();
        // The rule of the mock-up: 1.25 in its window, never less than 1.
        let zoom = ((window.width / DESIGN.width).min(window.height / DESIGN.height)
            * LARGEST_TEXT)
            .clamp(1.0, LARGEST_TEXT);
        let mut typo = typography();
        let is_large = typo.scale > 1.3 || is_dyslexia_font() || window.width < 500.0;
        typo.scale *= zoom;

        let heading = tones.ink;
        let floor = |normal: f32, high: f32| if strong { high } else { normal };
        let accent = tones.accent;
        let grown = tones.growth;
        let lighter = if light {
            grown
        } else {
            vivid(palette.warning)
        };
        let tint = if far_apart(accent, grown) {
            accent
        } else {
            // A theme in amber tints its greys too.
            let grey = palette.text_muted.luma();
            Color::from_rgb(grey, grey, grey)
        };
        Self {
            typo,
            zoom,
            strong,
            detail_lines: if is_large { 2 } else { 1 },
            ground,
            surface: tones.surface,
            line: tones.line,
            heading,
            muted: tones.soft,
            faint: readable(palette.text_dim, ground, heading, floor(4.5, 7.0)),
            disabled: readable(palette.text_dim, ground, heading, floor(3.0, 4.5)),
            accent,
            tint,
            grown,
            grown_light: mix(lighter, Color::WHITE, if light { 0.35 } else { 0.15 }),
            error: palette.error,
            tones,
        }
    }

    /// The same colours with texts of another size.
    pub fn with_text(self, typo: Typography) -> Self {
        Self { typo, ..self }
    }

    /// A length that follows the text: whatever holds words.
    pub fn px(&self, length: f32) -> f32 {
        length * self.typo.scale
    }

    /// The colour of a part of the circle, from 0 (the ground) to 1.
    pub fn part(&self, grown: bool, strength: f32) -> Color {
        let color = if grown { self.grown } else { self.tint };
        mix(self.ground, color, strength)
    }

    /// The tint at the strength of a chosen part.
    pub fn tint_strong(&self) -> Color {
        self.part(false, 0.92)
    }

    /// The colour of a text over `fill`: the one of the names as long as it can
    /// be read, otherwise the better of black and white.
    pub fn on(&self, fill: Color) -> Color {
        let needed = if self.strong { 7.0 } else { 3.6 };
        if contrast_ratio(self.heading, fill) >= needed {
            self.heading
        } else {
            contrast_on(fill)
        }
    }

    /// A quiet text over another background than the ground.
    pub fn readable_on(&self, color: Color, fill: Color) -> Color {
        let floor = if self.strong { 7.0 } else { 4.5 };
        readable(color, fill, self.on(fill), floor)
    }

    /// The same on a card, such as a menu.
    pub fn on_card(&self, color: Color) -> Color {
        self.readable_on(color, self.surface)
    }

    /// Text in a signal colour on the ground, moved towards the colour of the
    /// names until it can be read.
    pub fn text_in(&self, color: Color) -> Color {
        let floor = if self.strong { 7.0 } else { 4.5 };
        readable(color, self.ground, self.heading, floor)
    }

    /// The ring around the control that the keyboard is on.
    pub fn ring(&self, background: Color) -> Color {
        if contrast_ratio(self.heading, background) >= 3.0 {
            self.heading
        } else {
            contrast_on(background)
        }
    }
}

/// The fonts and the size that the user chose.
pub fn typography() -> Typography {
    let mut typo = Typography::current();
    if is_dyslexia_font() {
        // OpenDyslexic has one weight. Asked for a bold one, the text engine
        // takes another font.
        typo.bold = typo.regular;
        typo.medium = typo.regular;
    }
    typo
}

/// `color` mixed with a part of `other`, from 0 to 1.
pub fn mix(color: Color, other: Color, part: f32) -> Color {
    let blend = |a: f32, b: f32| a + (b - a) * part;
    Color {
        r: blend(color.r, other.r),
        g: blend(color.g, other.g),
        b: blend(color.b, other.b),
        a: blend(color.a, other.a),
    }
}

/// The same hue as bright as a screen gives it.
fn vivid(color: Color) -> Color {
    let most = color.r.max(color.g).max(color.b).max(0.01);
    Color {
        r: color.r / most,
        g: color.g / most,
        b: color.b / most,
        a: color.a,
    }
}

/// Whether two colours have hues that people tell apart, a grey being far from
/// every hue.
fn far_apart(a: Color, b: Color) -> bool {
    let (Some(a), Some(b)) = (hue(a), hue(b)) else {
        return true;
    };
    let distance = (a - b).abs();
    distance.min(360.0 - distance) >= 15.0
}

fn hue(color: Color) -> Option<f32> {
    let Color { r, g, b, .. } = color;
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let range = most - least;
    if range < 0.1 {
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

/// Some palettes have pale secondary colours. They move towards `strong` until
/// their contrast with the background reaches `floor`.
fn readable(color: Color, background: Color, strong: Color, floor: f32) -> Color {
    (0u8..=20)
        .map(|step| mix(color, strong, f32::from(step) / 20.0))
        .find(|color| contrast_ratio(*color, background) >= floor)
        .unwrap_or(strong)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::demo::with_globals;
    use colony_ui::theme::{THEME_FAMILIES, set_active_theme};

    #[test]
    fn every_theme_stays_readable_and_growth_stands_out() {
        with_globals(|| {
            for (family, variant) in THEME_FAMILIES
                .iter()
                .flat_map(|family| family.variants.iter().map(move |v| (family.key, v.key)))
            {
                set_active_theme(family, variant);
                let look = Look::current(DRAWN_FOR);
                let name = format!("{family} {variant}");
                let on_ground = |color| contrast_ratio(color, look.ground);
                assert!(on_ground(look.heading) >= 4.5, "{name}: names");
                assert!(on_ground(look.muted) >= 4.5, "{name}: sentences");
                assert!(on_ground(look.faint) >= 4.5, "{name}: hints");
                assert!(on_ground(look.disabled) >= 3.0, "{name}: disabled");
                assert!(on_ground(look.text_in(look.grown)) >= 4.5, "{name}: growth");
                for strength in [0.17, 0.41, 0.53, 0.8, 1.0] {
                    for grown in [false, true] {
                        let fill = look.part(grown, strength);
                        let contrast = contrast_ratio(look.on(fill), fill);
                        assert!(contrast >= 3.6, "{name}: {contrast} on {fill:?}");
                    }
                }
                assert!(far_apart(look.tint, look.grown), "{name}: growth");
            }
        });
    }
}
