//! Shortening a text that does not fit, in the middle: the start of a name and
//! its extension both matter.

use iced::advanced::graphics::text::Paragraph;
use iced::advanced::text::{self, Paragraph as _};
use iced::{Font, Pixels, Size, alignment};

/// The size `content` takes when it wraps at `width`.
pub fn measure(content: &str, font: Font, size: f32, width: f32) -> Size {
    Paragraph::with_text(text::Text {
        content,
        bounds: Size::new(width, f32::INFINITY),
        size: Pixels(size),
        line_height: text::LineHeight::default(),
        font,
        align_x: text::Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::WordOrGlyph,
    })
    .min_bounds()
}

/// `content` on at most `lines` lines of `width`, with an ellipsis where
/// letters were taken out.
pub fn fit(content: &str, font: Font, size: f32, width: f32, lines: u8) -> String {
    fit_in(content, font, size, width, lines, str::to_string)
}

/// The same for a part of a sentence, which keeps its other words: `sentence`
/// writes it around `content`.
pub fn fit_in(
    content: &str,
    font: Font,
    size: f32,
    width: f32,
    lines: u8,
    sentence: impl Fn(&str) -> String,
) -> String {
    let height = size * 1.3 * f32::from(lines) + 1.0;
    let fits = |text: &str| {
        let taken = measure(text, font, size, width);
        taken.height <= height && taken.width <= width + 0.5
    };
    let whole = sentence(content);
    if fits(&whole) {
        return whole;
    }

    let letters: Vec<char> = content.chars().collect();
    let shortened = |kept: usize| {
        let end = kept / 3;
        let short: String = letters[..kept - end]
            .iter()
            .chain(&['…'])
            .chain(&letters[letters.len() - end..])
            .collect();
        sentence(&short)
    };
    // The longest one that fits, found by halving.
    let (mut good, mut bad) = (0, letters.len());
    while bad - good > 1 {
        let middle = (good + bad) / 2;
        if fits(&shortened(middle)) {
            good = middle;
        } else {
            bad = middle;
        }
    }
    shortened(good)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_keeps_its_start_and_its_extension() {
        let fit = |name, width| fit(name, Font::DEFAULT, 13.0, width, 1);

        assert_eq!(fit("a.txt", 400.0), "a.txt");
        let long = format!("{}.tar.gz", "holiday-".repeat(20));
        let short = fit(&long, 200.0);
        assert!(short.starts_with("holi") && short.contains('…') && short.ends_with(".gz"));
        assert_eq!(fit("anything", 0.0), "…");

        let path = format!("~/{}/end", "folder/".repeat(20));
        let from = |path: &str| format!("3 days ago, from {path}");
        let short = fit_in(&path, Font::DEFAULT, 13.0, 260.0, 1, from);
        assert!(short.starts_with("3 days ago, from ~/"), "{short}");
        assert!(short.contains('…') && short.ends_with("end"), "{short}");
    }
}
