//! Where everything goes in a window of a given size. The numbers are those of
//! the design, a window of 1160 by 560.

use super::look::Look;
use super::ring;
use iced::{Point, Rectangle, Size};

/// The empty border of the window.
pub const MARGIN: f32 = 34.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub window: Size,
    /// One column: the list, and the explanation under it.
    pub narrow: bool,
    /// Whether the circle has enough room to be read.
    pub circle_fits: bool,
    pub circle: Point,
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
        let narrow = window.width < least_side * 1.35 + 400.0 || window.height < 330.0;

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
        let unit = width.min(height) / (2.0 * ring::OUTERMOST);
        let half = ring::OUTERMOST * unit;
        let x = if wide_side {
            side_x - gap - half
        } else {
            (side_x * 430.0 / 784.0).clamp(half + 12.0, (side_x - gap - half).max(half + 12.0))
        };
        let circle = Point::new(x, above + height / 2.0);

        let table_y = 96.0 * zoom.min(1.5) + (text - zoom.min(1.5)).max(0.0) * 60.0;
        Self {
            window,
            narrow,
            circle_fits: !narrow && unit >= 0.62,
            circle,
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

    /// The width that is free between the border and the circle, above `y`.
    pub fn left_of_circle(&self, y: f32) -> f32 {
        let radius = ring::OUTERMOST * self.unit;
        let below = (self.circle.y - y).clamp(0.0, radius);
        let half = (radius * radius - below * below).sqrt();
        (self.circle.x - half - self.actions.x - 10.0).max(60.0)
    }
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
