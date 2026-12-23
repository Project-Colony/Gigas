//! Where everything goes in a window of a given size. The numbers are those of
//! the design, a window of 1160 by 560.

use super::look::Look;
use super::ring;
use crate::i18n::t;
use crate::ui::controls::{LINK_GAP, link_height, links_width};
use crate::wording;
use iced::{Point, Rectangle, Size};
use std::ops::RangeInclusive;

/// The empty border of the window.
pub const MARGIN: f32 = 34.0;

/// The same in one column.
pub const NARROW_MARGIN: f32 = 16.0;
/// The room of the line to the explanation, where it goes around the circle.
const LEADER_GAP: f32 = 12.0;

/// Below this size of the design's pixel, the circle cannot be read.
const LEAST_UNIT: f32 = 0.62;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub window: Size,
    /// One column: the list, and the explanation under it.
    pub narrow: bool,
    /// Whether the circle has enough room to be read.
    pub circle_fits: bool,
    /// The centre of the circle: in the window, or in the box above the
    /// explanation when there is one column.
    pub circle: Point,
    /// The height of that box.
    pub box_height: f32,
    /// The size of the design's pixel in the circle.
    pub unit: f32,
    /// The explanation of the chosen part, on the right.
    pub side: Rectangle,
    /// What takes the place of the circle: the list, the large files.
    pub table: Rectangle,
    /// The line of actions at the bottom left.
    pub actions: Point,
}

impl Plan {
    /// `wide_side`: the right side holds a list, and the circle makes room.
    pub fn new(window: Size, look: &Look, wide_side: bool) -> Self {
        let zoom = look.zoom;
        let text = look.typo.scale;
        let margin = MARGIN * zoom.min(1.5);
        // Large text needs more room than the enlargement of the window gives.
        let extra = (text / zoom.min(1.5)).max(1.0);

        let least_side = 300.0 * text;
        let narrow = window.width < least_side * 1.35 + 400.0;
        if narrow {
            return Self::one_column(window, look);
        }

        let side_width = if wide_side {
            (506.0 * text).min(window.width * 0.5)
        } else {
            (342.0 * text).min(window.width * 0.4)
        };
        let side_x = window.width - margin - side_width;
        let top = 76.0 * zoom.min(1.5);
        let side = Rectangle {
            x: side_x,
            y: if wide_side { 44.0 * zoom.min(1.5) } else { top },
            width: side_width,
            height: 0.0,
        };
        let actions = Point::new(margin, window.height - margin - 9.0 * text);

        // The circle, between the left border and the start of the line.
        let (above, below) = (40.0 * zoom, 20.0 * zoom * (1.0 + (extra - 1.0) * 2.5));
        let gap = if wide_side { 26.0 } else { 58.0 } * zoom.min(1.5);
        let width = side_x - gap - 12.0;
        let height = window.height - above - below;
        let circle = |unit: f32| {
            let half = ring::OUTERMOST * unit;
            let x = if wide_side {
                side_x - gap - half
            } else {
                (side_x * 430.0 / 784.0).clamp(half + 12.0, (side_x - gap - half).max(half + 12.0))
            };
            Point::new(x, above + height / 2.0)
        };
        let views = views_width(look);
        let lines = link_line(look, actions);
        // A warning about the analysis goes after them, or on a line above. Next to a
        // list, there is none.
        let warning = links_width(look, &[&wording::count("closed_folders", 1)]);
        let up = link_height(look);
        let above_them = lines.start() - up..=lines.end() - up;
        let has_room = |unit: f32| {
            let radius = (ring::OUTERMOST + LEADER_GAP) * unit;
            let room =
                |lines: &RangeInclusive<f32>| left_of(circle(unit), radius, side_x, lines) - margin;
            let both = views + look.px(LINK_GAP) + warning;
            room(&lines) >= views
                && (wide_side || room(&lines) >= both || room(&above_them) >= warning)
        };
        let mut unit = width.min(height) / (2.0 * ring::OUTERMOST);
        while unit >= LEAST_UNIT && !has_room(unit) {
            unit *= 0.98;
        }
        let circle = circle(unit);

        let table_y = 96.0 * zoom.min(1.5) + (text - zoom.min(1.5)).max(0.0) * 60.0;
        Self {
            window,
            narrow,
            circle_fits: unit >= LEAST_UNIT,
            circle,
            box_height: 0.0,
            unit,
            side: Rectangle {
                height: window.height - side.y - margin * 0.7,
                ..side
            },
            table: Rectangle {
                x: margin,
                y: table_y,
                width: side_x - margin - 44.0 * zoom.min(1.5),
                height: (actions.y - 18.0 * text - table_y).max(60.0),
            },
            actions,
        }
    }

    /// One column. The circle comes back in a high window, as on a third of a
    /// wide screen, above an explanation that keeps its place.
    fn one_column(window: Size, look: &Look) -> Self {
        let width = window.width - 2.0 * NARROW_MARGIN;
        let others = 2.0 * NARROW_MARGIN + look.px(135.0 + 250.0);
        let box_height = width.min(window.height - others).max(0.0);
        let unit = (box_height - 8.0).max(0.0) / (2.0 * ring::OUTERMOST);
        Self {
            window,
            narrow: true,
            circle_fits: unit >= LEAST_UNIT,
            circle: Point::new(width / 2.0, box_height / 2.0),
            box_height,
            unit,
            side: Rectangle::with_size(Size::new(width, window.height)),
            table: Rectangle::with_size(Size::new(width, window.height)),
            actions: Point::ORIGIN,
        }
    }

    /// The width that is free between the border and the circle, in the whole height
    /// of `lines`, or up to the right side below the circle. `has_leader`: the line to
    /// the explanation can go around the circle there.
    pub fn left_of_circle(&self, lines: RangeInclusive<f32>, has_leader: bool) -> f32 {
        let around = if has_leader { LEADER_GAP } else { 0.0 };
        let radius = (ring::OUTERMOST + around) * self.unit;
        (left_of(self.circle, radius, self.side.x, &lines) - self.actions.x).max(0.0)
    }
}

/// Where the circle begins, less a gap, in the whole height of `lines`. Below it, that
/// is where the right side begins.
fn left_of(circle: Point, radius: f32, side_x: f32, lines: &RangeInclusive<f32>) -> f32 {
    if *lines.start() >= circle.y + radius {
        return side_x - 10.0;
    }
    let far = circle.y.clamp(*lines.start(), *lines.end()) - circle.y;
    let half = (radius * radius - far * far).max(0.0).sqrt();
    circle.x - half - 10.0
}

/// The heights that the words of the links at `actions` take.
pub fn link_line(look: &Look, actions: Point) -> RangeInclusive<f32> {
    let top = actions.y - look.px(5.0);
    top..=top + look.px(16.0)
}

/// The width of the ways to the circle, the list and the large files, side by side.
pub fn views_width(look: &Look) -> f32 {
    let labels = ["show_circle", "show_list", "show_large"].map(t);
    links_width(look, &labels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::demo::with_globals;
    use colony_ui::{FontSize, TextSize, set_font_size, set_text_size};

    fn plan(width: f32, height: f32, wide_side: bool) -> Plan {
        let window = Size::new(width, height);
        Plan::new(window, &Look::current(window), wide_side)
    }

    #[test]
    fn the_window_of_the_design_gives_the_design() {
        with_globals(|| {
            let plan = plan(1160.0, 560.0, false);
            assert_eq!(plan.circle, Point::new(430.0, 290.0));
            assert_eq!(plan.unit, 1.0);
            assert_eq!(plan.side.x, 784.0);
        });
    }

    /// The links below it take their room from the circle, and never all of it.
    #[test]
    fn the_circle_stays_with_the_largest_text() {
        with_globals(|| {
            set_font_size(FontSize::Large);
            set_text_size(TextSize::XLarge);
            for locale in [crate::i18n::Locale::Fr, crate::i18n::Locale::En] {
                crate::i18n::set_locale(locale);
                for wide_side in [false, true] {
                    let plan = plan(1160.0, 560.0, wide_side);
                    assert!(plan.unit > 0.8, "{locale:?} {wide_side}: {}", plan.unit);
                }
            }
        });
    }

    /// At every size and with every text size, the circle stays in the window
    /// and does not touch the side.
    #[test]
    fn nothing_overlaps() {
        with_globals(|| {
            for text in [TextSize::Small, TextSize::Default, TextSize::XLarge] {
                set_font_size(FontSize::Large);
                set_text_size(text);
                for width in (360..3840).step_by(97) {
                    for height in (320..2160).step_by(113) {
                        for wide_side in [false, true] {
                            let plan = plan(width as f32, height as f32, wide_side);
                            let half = ring::OUTERMOST * plan.unit;
                            if !plan.circle_fits {
                                continue;
                            }
                            let name = format!("{width}x{height} {text:?} {wide_side}");
                            if plan.narrow {
                                assert!(plan.circle.x - half >= 0.0, "{name}: left");
                                assert!(2.0 * half <= plan.box_height, "{name}: box");
                                assert!(plan.box_height < height as f32 * 0.8, "{name}");
                                continue;
                            }
                            assert!(plan.circle.x - half >= 0.0, "{name}: left");
                            assert!(plan.circle.x + half < plan.side.x, "{name}: right");
                            assert!(plan.circle.y - half >= 0.0, "{name}: top");
                            assert!(plan.circle.y + half <= height as f32, "{name}: bottom");
                            assert!(plan.side.x + plan.side.width < width as f32, "{name}");
                        }
                    }
                }
            }
        });
    }
}
