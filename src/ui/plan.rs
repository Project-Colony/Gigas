//! Where everything goes in a window of a given size: the four forms of the cadran.
//!
//! - Wide (main.png): the page beside the dial, the keys in a crown around it.
//! - Stacked (half.png): the dial on top, the page under it, a smaller crown.
//! - Short (short.png): the page beside the dial, the keys on a straight rail of icons.
//! - Narrow: one column, the eight keys as a row of icons at the bottom.
//!
//! The numbers are those of the mock-ups, at the text scale they were drawn with: the
//! wide form at 1.25 in a window of 2540 by 1400, the two others at 1.0.

use super::look::Look;
use super::ring;
use iced::{Point, Rectangle, Size};

/// The same as the old one column: the margin of the window.
pub const NARROW_MARGIN: f32 = 16.0;

/// Below this radius, at text scale 1, the dial cannot be read.
const LEAST_RADIUS: f32 = 155.0;
/// The crown holds eight keys with words from this radius on, at text scale 1.
const CROWN_RADIUS: f32 = 340.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Wide,
    Stacked,
    Short,
    Narrow,
}

/// The keys around the dial, or on a straight rail.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Keys {
    /// Around the dial, on its left. Radii from the centre of the dial.
    Crown {
        inner: f32,
        outer: f32,
        /// The housing: from this radius to `edge`, a hollow inside it.
        from: f32,
        edge: f32,
        /// The angle of one key, and the space between two groups, in degrees.
        key: f32,
        gap: f32,
        /// Smaller words and no second lines.
        small: bool,
    },
    /// A straight rail. `words`: with words under the icons.
    Rail { at: Rectangle, words: bool },
    /// A row of icons at the bottom of a narrow window.
    Row { at: Rectangle },
}

/// The bar at the top: the name, the way back and forth, the path, the search.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Top {
    pub name: Point,
    /// The size of the name.
    pub name_size: f32,
    /// The three buttons back, forward and up, as one plate.
    pub ways: Rectangle,
    /// `None` in a narrow window, where the path takes the place of the search.
    pub path: Option<Rectangle>,
    pub search: Rectangle,
    /// Smaller words, as in half a monitor.
    pub small: bool,
}

/// What stands around the dial.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corners {
    /// From the top left corner to the bottom right one, where the corners are.
    pub zone: Rectangle,
    pub disk_key: Rectangle,
    /// The middle of the bin and the top of its lid, and its size (1 for 150 by
    /// 170 pixels).
    pub bin: Point,
    pub bin_size: f32,
    /// What waits, under the bin. `None`: it goes to the foot of the page.
    pub waiting_key: Option<Rectangle>,
    pub small: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub window: Size,
    pub form: Form,
    /// The text scale the plan was made for.
    pub scale: f32,
    /// One column: the list, and the explanation under it.
    pub narrow: bool,
    /// Whether the dial has enough room to be read.
    pub circle_fits: bool,
    /// The centre of the dial: in the window, or in the box above the explanation
    /// when there is one column.
    pub circle: Point,
    /// The outer radius of the dial, its rim.
    pub radius: f32,
    /// The size of the mock-up's pixel in this dial: its rim over 624.
    pub unit: f32,
    /// The height of the box of the dial in one column.
    pub box_height: f32,
    /// The page: the explanation of the chosen part and the other pages.
    pub side: Rectangle,
    /// What takes the place of the dial: the list, the large files.
    pub table: Rectangle,
    pub top: Top,
    /// The keys around the dial.
    pub keys: Keys,
    /// The keys beside a list.
    pub list_keys: Keys,
    pub corners: Corners,
}

impl Plan {
    pub fn new(window: Size, look: &Look) -> Self {
        let s = look.typo.scale;
        if window.width < 1000.0 * s || window.height < 520.0 * s {
            return Self::one_column(window, look);
        }
        let beside = Self::wide(window, s).or_else(|| Some(Self::short(window, s)));
        let under = Self::stacked(window, s);
        let best = match (beside, under) {
            (Some(beside), Some(under)) if under.radius > beside.radius => under,
            (Some(beside), _) => beside,
            (None, Some(under)) => under,
            (None, None) => return Self::one_column(window, look),
        };
        if best.radius < LEAST_RADIUS * s {
            return Self::one_column(window, look);
        }
        best
    }

    /// The page beside, the crown around the dial. `None` when the dial is too
    /// small for the crown.
    fn wide(window: Size, s: f32) -> Option<Self> {
        let q = s / 1.25;
        let (w, h) = (window.width, window.height);
        let margin = 36.0 * q;
        let top = 116.0 * q;
        let bottom = h - margin;
        let gap = 32.0 * q;
        let least_page = 720.0 * s;
        // The housing of the crown and its rim go 198 beyond the dial, and 6 of it
        // may stand in the margin.
        let (reach, over) = (198.0 * q, 6.0 * q);
        let right = 96.0 * q;
        let zone_right = w - margin - least_page - gap;
        let wide_radius = (zone_right - right - (margin - over) - reach) / 2.0;
        let high_radius = (bottom - top) / 2.0;
        let radius = wide_radius.min(high_radius).floor();
        if radius < CROWN_RADIUS * s {
            return None;
        }
        // Room left in width: some for the page, the rest around the dial.
        let spare = 2.0 * (wide_radius - radius).max(0.0);
        let more_page = spare.min(180.0 * s);
        let page_width = least_page + more_page;
        let shift = (spare - more_page) / 2.0;
        let centre = Point::new(margin - over + reach + radius + shift, (top + bottom) / 2.0);
        let page = Rectangle::new(
            Point::new(w - margin - page_width, top),
            Size::new(page_width, bottom - top),
        );
        let inner = radius + 16.0 * q;
        let outer = inner + 166.0 * q;
        let keys = Keys::Crown {
            inner,
            outer,
            from: radius - 60.0,
            edge: outer + 16.0 * q,
            key: 10.35,
            gap: 1.5,
            small: false,
        };
        let corner_right = centre.x + radius + right;
        let zone = Rectangle::new(
            Point::new(margin, top),
            Size::new(corner_right - margin, bottom - top),
        );
        let rail = Rectangle::new(Point::new(margin, top), Size::new(190.0 * q, bottom - top));
        let list_keys = Self::rail_keys(rail, s, q * 1.25);
        Some(Self {
            window,
            form: Form::Wide,
            scale: s,
            narrow: false,
            circle_fits: true,
            circle: centre,
            radius,
            unit: unit_of(radius),
            box_height: 0.0,
            side: page,
            table: between(
                rail_end(&list_keys) + 24.0 * q,
                top,
                page.x - gap,
                bottom - 308.0 * q,
            ),
            top: Self::bar(
                window,
                q,
                28.0 * q,
                56.0 * q,
                margin,
                page.x - gap,
                page,
                false,
            ),
            keys,
            list_keys,
            corners: Corners {
                zone,
                disk_key: Rectangle::new(
                    Point::new(corner_right - 240.0 * q, top),
                    Size::new(240.0 * q, 64.0 * q),
                ),
                bin: Point::new(corner_right - 120.0 * q, bottom - 290.0 * q),
                bin_size: 0.97 * q,
                waiting_key: Some(Rectangle::new(
                    Point::new(corner_right - 240.0 * q, bottom - 56.0 * q),
                    Size::new(240.0 * q, 56.0 * q),
                )),
                small: false,
            },
        })
    }

    /// The dial on top, the page under it.
    fn stacked(window: Size, s: f32) -> Option<Self> {
        let q = s;
        let (w, h) = (window.width, window.height);
        let margin = 24.0 * q;
        let top = 88.0 * q;
        let gap = 20.0 * q;
        let least_page = 404.0 * q;
        let reach = 153.0 * q;
        let inset = 1.0 * q;
        let right = 208.0 * q;
        let wide_radius = (w - margin - right - (margin + inset) - reach) / 2.0;
        let high = |page: f32| (h - margin - page - gap - top) / 2.0;
        let radius = wide_radius.min(high(least_page)).floor();
        if radius < CROWN_RADIUS * s * 0.8 {
            return None;
        }
        // Height left: the page takes it, beyond a little air.
        let spare = 2.0 * (high(least_page) - radius);
        let page_height = least_page + (spare - 40.0 * q).clamp(0.0, 240.0 * q);
        let bottom = h - margin - page_height - gap;
        let shift = (wide_radius - radius).max(0.0);
        let centre = Point::new(
            margin + inset + reach + radius + shift,
            (top + bottom) / 2.0,
        );
        let page = Rectangle::new(
            Point::new(margin, h - margin - page_height),
            Size::new(w - 2.0 * margin, page_height),
        );
        let inner = radius + 13.0 * q;
        let outer = inner + 130.0 * q;
        let corner_right = w - margin;
        let zone = Rectangle::new(
            Point::new(margin, top),
            Size::new(corner_right - margin, bottom + 2.0 * q - top),
        );
        let rail = Rectangle::new(Point::new(margin, top), Size::new(74.0 * q, bottom - top));
        let list_keys = Self::rail_keys(rail, s, q);
        Some(Self {
            window,
            form: Form::Stacked,
            scale: s,
            narrow: false,
            circle_fits: true,
            circle: centre,
            radius,
            unit: unit_of(radius),
            box_height: 0.0,
            side: page,
            table: between(
                rail_end(&list_keys) + 18.0 * q,
                top,
                corner_right - 208.0 * q,
                bottom - 190.0 * q,
            ),
            top: Self::bar(
                window,
                q,
                20.0 * q,
                48.0 * q,
                margin,
                w - margin - 392.0 * q - 16.0 * q,
                Rectangle::new(
                    Point::new(w - margin - 392.0 * q, 0.0),
                    Size::new(392.0 * q, 0.0),
                ),
                true,
            ),
            keys: Keys::Crown {
                inner,
                outer,
                from: radius - 60.0,
                edge: outer + 10.0 * q,
                key: 11.1,
                gap: 1.4,
                small: true,
            },
            list_keys,
            corners: Corners {
                zone,
                disk_key: Rectangle::new(
                    Point::new(corner_right - 218.0 * q, top),
                    Size::new(218.0 * q, 54.0 * q),
                ),
                bin: Point::new(corner_right - 85.0 * q, bottom - 260.0 * q),
                bin_size: 0.92 * q,
                waiting_key: Some(Rectangle::new(
                    Point::new(corner_right - 170.0 * q, bottom - 44.0 * q),
                    Size::new(170.0 * q, 44.0 * q),
                )),
                small: true,
            },
        })
    }

    /// The page beside, the keys on a straight rail of icons.
    fn short(window: Size, s: f32) -> Self {
        let q = s;
        let (w, h) = (window.width, window.height);
        let margin = 24.0 * q;
        let edge = 16.0 * q;
        let top = 80.0 * q;
        let bottom = h - edge;
        let least_page = 504.0 * q;
        let rail = Rectangle::new(Point::new(margin, top), Size::new(74.0 * q, bottom - top));
        let left = rail.x + rail.width + 18.0 * q;
        let right_gap = 54.0 * q;
        let wide_radius = (w - margin - least_page - right_gap - left) / 2.0;
        let high_radius = (bottom - (top + 16.0 * q)) / 2.0;
        // The room left in width goes to the page first, then around the dial.
        let radius = wide_radius.min(high_radius).floor().max(0.0);
        let spare = 2.0 * (wide_radius - radius).max(0.0);
        let more_page = spare.min(180.0 * q);
        let page_width = least_page + more_page;
        let shift = (spare - more_page) / 2.0;
        let centre = Point::new(left + radius + shift, (top + 16.0 * q + bottom) / 2.0);
        let page = Rectangle::new(
            Point::new(w - margin - page_width, top),
            Size::new(page_width, bottom - top),
        );
        let disk_key = Rectangle::new(
            Point::new(page.x - 16.0 * q - 206.0 * q, top),
            Size::new(206.0 * q, 46.0 * q),
        );
        // A low window would put the disk key over the rim: the dial is smaller then,
        // in the same place, and the page and the bar keep their room.
        let mut radius = radius;
        while radius > 0.0 && !beside(disk_key, centre, radius + 2.0 * q) {
            radius -= 1.0;
        }
        let corner_right = page.x - 16.0 * q;
        let zone = Rectangle::new(
            Point::new(left - 6.0 * q, top),
            Size::new(corner_right - left + 6.0 * q, bottom - top),
        );
        let keys = Keys::Rail {
            at: rail,
            words: false,
        };
        Self {
            window,
            form: Form::Short,
            scale: s,
            narrow: false,
            circle_fits: true,
            circle: centre,
            radius,
            unit: unit_of(radius),
            box_height: 0.0,
            side: page,
            table: between(
                rail.x + rail.width + 18.0 * q,
                top,
                page.x - 16.0 * q,
                bottom - 200.0 * q,
            ),
            top: Self::bar(
                window,
                q,
                edge,
                48.0 * q,
                margin,
                page.x - 16.0 * q,
                page,
                true,
            ),
            keys,
            list_keys: keys,
            corners: Corners {
                zone,
                disk_key,
                bin: Point::new(corner_right - 42.0 * q, bottom - 126.0 * q),
                bin_size: 0.56 * q,
                waiting_key: None,
                small: true,
            },
        }
    }

    /// A rail beside a list: with words when eight keys of 110 fit in its height.
    fn rail_keys(at: Rectangle, s: f32, q: f32) -> Keys {
        if at.height >= 8.0 * 110.0 * s + 60.0 * q && at.width >= 150.0 * q {
            Keys::Rail { at, words: true }
        } else {
            Keys::Rail {
                at: Rectangle {
                    width: 74.0 * s.min(q.max(1.0)),
                    ..at
                },
                words: false,
            }
        }
    }

    /// The bar at the top, `y` and `height` high, from `left` to the end of the
    /// path; the search goes over the page.
    #[expect(clippy::too_many_arguments, reason = "the numbers of one mock-up")]
    fn bar(
        window: Size,
        q: f32,
        y: f32,
        height: f32,
        left: f32,
        path_end: f32,
        page: Rectangle,
        small: bool,
    ) -> Top {
        let (name_size, way, name_room) = if small {
            (26.0, 46.0, 100.0)
        } else {
            (30.0, 58.0, 120.0)
        };
        let ways = Rectangle::new(
            Point::new(left + name_room * q, y),
            Size::new(3.0 * way * q, height),
        );
        let path_x = ways.x + ways.width + 16.0 * q;
        let search_right = window.width - left;
        Top {
            name: Point::new(left, y + height / 2.0),
            name_size: name_size * q,
            ways,
            path: Some(Rectangle::new(
                Point::new(path_x, y),
                Size::new((path_end - path_x).max(0.0), height),
            )),
            search: Rectangle::new(
                Point::new(page.x, y),
                Size::new((search_right - page.x).max(0.0), height),
            ),
            small,
        }
    }

    /// One column. The dial comes back in a high window, above an explanation that
    /// keeps its place; the keys are a row at the bottom.
    fn one_column(window: Size, look: &Look) -> Self {
        let s = look.typo.scale;
        let width = (window.width - 2.0 * NARROW_MARGIN).max(0.0);
        let bar = (40.0 * s).round();
        let row = (52.0 * s).round();
        let others = 2.0 * NARROW_MARGIN + bar + row + look.px(135.0 + 250.0);
        let box_height = width.min(window.height - others).max(0.0);
        let radius = (box_height - 8.0).max(0.0) / 2.0;
        let unit = unit_of(radius);
        let top_y = NARROW_MARGIN;
        // Without room for the name, it goes: the last key opens Preferences too.
        let has_name = width >= 420.0 * s;
        let way = if has_name { 40.0 } else { 32.0 } * s;
        let name_room = if has_name { 86.0 * s } else { 0.0 };
        let ways = Rectangle::new(
            Point::new(NARROW_MARGIN + name_room, top_y),
            Size::new(3.0 * way, bar),
        );
        let search_x = ways.x + ways.width + 10.0 * s;
        let search = Rectangle::new(
            Point::new(search_x, top_y),
            Size::new((window.width - NARROW_MARGIN - search_x).max(0.0), bar),
        );
        let keys_at = Rectangle::new(
            Point::new(NARROW_MARGIN, window.height - NARROW_MARGIN - row),
            Size::new(width, row),
        );
        let body_top = top_y + bar + 8.0 * s;
        let body = Rectangle::new(
            Point::new(NARROW_MARGIN, body_top),
            Size::new(width, (keys_at.y - 8.0 * s - body_top).max(0.0)),
        );
        Self {
            window,
            form: Form::Narrow,
            scale: s,
            narrow: true,
            circle_fits: radius >= LEAST_RADIUS * s,
            circle: Point::new(width / 2.0, box_height / 2.0),
            radius,
            unit,
            box_height,
            side: body,
            table: body,
            top: Top {
                name: Point::new(NARROW_MARGIN, top_y + bar / 2.0),
                name_size: if has_name { 22.0 * s } else { 0.0 },
                ways,
                path: None,
                search,
                small: true,
            },
            keys: Keys::Row { at: keys_at },
            list_keys: Keys::Row { at: keys_at },
            corners: Corners {
                zone: body,
                disk_key: Rectangle::default(),
                bin: Point::ORIGIN,
                bin_size: 0.0,
                waiting_key: None,
                small: true,
            },
        }
    }

    /// How far the housing of the crown goes to the left of the dial's centre, or
    /// where the rail ends.
    #[cfg(test)]
    pub fn keys_edge(&self) -> f32 {
        match self.keys {
            Keys::Crown { edge, .. } => self.circle.x - edge,
            Keys::Rail { at, .. } | Keys::Row { at } => at.x,
        }
    }
}

/// The size of the mock-up's pixel in a dial whose rim is at `radius`.
fn unit_of(radius: f32) -> f32 {
    radius / ring::CASE
}

/// Where a rail ends.
fn rail_end(keys: &Keys) -> f32 {
    match keys {
        Keys::Rail { at, .. } | Keys::Row { at } => at.x + at.width,
        Keys::Crown { .. } => 0.0,
    }
}

/// Whether `key` stays out of the circle of `radius` around `centre`.
pub fn beside(key: Rectangle, centre: Point, radius: f32) -> bool {
    let nearest = Point::new(
        centre.x.clamp(key.x, key.x + key.width),
        centre.y.clamp(key.y, key.y + key.height),
    );
    nearest.distance(centre) >= radius
}

/// The rectangle between two corners, never smaller than 60 by 60.
fn between(x: f32, y: f32, right: f32, bottom: f32) -> Rectangle {
    Rectangle::new(
        Point::new(x, y),
        Size::new((right - x).max(60.0), (bottom - y).max(60.0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::demo::with_globals;
    use colony_ui::{FontSize, TextSize, set_font_size, set_text_size};

    fn plan(width: f32, height: f32) -> Plan {
        let window = Size::new(width, height);
        Plan::new(window, &Look::current(window))
    }

    /// The three frames of the mock-up give its places to the pixel.
    #[test]
    fn the_mock_ups_give_their_places() {
        with_globals(|| {
            for (size, form, centre, radius, page) in [
                (
                    (2540.0, 1400.0),
                    Form::Wide,
                    (852.0, 740.0),
                    624.0,
                    (1604.0, 116.0, 900.0, 1248.0),
                ),
                (
                    (1270.0, 1400.0),
                    Form::Stacked,
                    (608.0, 520.0),
                    430.0,
                    (24.0, 972.0, 1222.0, 404.0),
                ),
                (
                    (1270.0, 700.0),
                    Form::Short,
                    (402.0, 390.0),
                    286.0,
                    (742.0, 80.0, 504.0, 604.0),
                ),
            ] {
                let plan = plan(size.0, size.1);
                let name = format!("{size:?}");
                assert_eq!(plan.form, form, "{name}");
                assert_eq!(plan.circle, Point::new(centre.0, centre.1), "{name}");
                assert_eq!(plan.radius, radius, "{name}");
                let (x, y, width, height) = page;
                assert_eq!(
                    plan.side,
                    Rectangle::new(Point::new(x, y), Size::new(width, height)),
                    "{name}"
                );
            }
        });
    }

    /// The bar, the corners and the crown of the main frame are where the mock-up
    /// puts them.
    #[test]
    fn the_main_frame_has_its_corners() {
        with_globals(|| {
            let plan = plan(2540.0, 1400.0);
            assert_eq!(plan.top.ways.x, 156.0);
            assert_eq!(
                plan.top.path.map(|path| (path.x, path.x + path.width)),
                Some((346.0, 1572.0))
            );
            assert_eq!(
                (plan.top.search.x, plan.top.search.x + plan.top.search.width),
                (1604.0, 2504.0)
            );
            assert_eq!(
                plan.corners.disk_key,
                Rectangle::new(Point::new(1332.0, 116.0), Size::new(240.0, 64.0))
            );
            assert_eq!(
                plan.corners.waiting_key,
                Some(Rectangle::new(
                    Point::new(1332.0, 1308.0),
                    Size::new(240.0, 56.0)
                ))
            );
            assert_eq!(plan.corners.bin, Point::new(1452.0, 1074.0));
            let Keys::Crown { inner, outer, .. } = plan.keys else {
                panic!("a crown");
            };
            assert_eq!((inner, outer), (640.0, 806.0));
        });
    }

    /// At every size and with every text size, nothing goes out of the window and
    /// the dial, its keys, the corners and the page do not cover each other.
    #[test]
    fn nothing_overlaps() {
        with_globals(|| {
            for text in [TextSize::Small, TextSize::Default, TextSize::XLarge] {
                set_font_size(FontSize::Large);
                set_text_size(text);
                for width in (360..3840).step_by(97) {
                    for height in (320..2160).step_by(113) {
                        let (w, h) = (width as f32, height as f32);
                        let plan = plan(w, h);
                        let name = format!("{width}x{height} {text:?} {:?}", plan.form);
                        let inside = |r: Rectangle, what: &str| {
                            assert!(r.x >= 0.0 && r.y >= 0.0, "{name}: {what} {r:?}");
                            assert!(
                                r.x + r.width <= w + 0.5 && r.y + r.height <= h + 0.5,
                                "{name}: {what} {r:?}"
                            );
                        };
                        inside(plan.top.search, "search");
                        if plan.narrow {
                            if plan.circle_fits {
                                assert!(plan.circle.x - plan.radius >= 0.0, "{name}: left");
                                assert!(2.0 * plan.radius <= plan.box_height, "{name}: box");
                            }
                            continue;
                        }
                        let r = plan.radius;
                        let dial = Rectangle::new(
                            Point::new(plan.circle.x - r, plan.circle.y - r),
                            Size::new(2.0 * r, 2.0 * r),
                        );
                        inside(dial, "dial");
                        inside(plan.side, "page");
                        assert!(
                            plan.keys_edge() >= -1.0,
                            "{name}: keys {}",
                            plan.keys_edge()
                        );
                        let page = plan.side;
                        if matches!(plan.form, Form::Wide | Form::Short) {
                            assert!(dial.x + dial.width < page.x, "{name}: dial and page");
                        } else {
                            assert!(dial.y + dial.height < page.y, "{name}: dial and page");
                        }
                        for (key, what) in [(plan.corners.disk_key, "disk")]
                            .into_iter()
                            .chain(plan.corners.waiting_key.map(|key| (key, "waiting")))
                        {
                            inside(key, what);
                            assert!(
                                key.intersection(&page).is_none(),
                                "{name}: {what} on the page"
                            );
                            assert!(
                                key.y >= plan.top.search.y + plan.top.search.height,
                                "{name}: {what} under the bar"
                            );
                            // Beside the rim, never over the words of the band.
                            assert!(beside(key, plan.circle, r), "{name}: {what} over the dial");
                        }
                        let bar = plan.top.search.y + plan.top.search.height;
                        assert!(dial.y >= bar, "{name}: dial under the bar");
                        assert!(page.y >= bar, "{name}: page under the bar");
                        if let Some(path) = plan.top.path {
                            assert!(
                                path.x + path.width <= plan.top.search.x,
                                "{name}: path and search"
                            );
                            assert!(
                                plan.top.ways.x + plan.top.ways.width <= path.x,
                                "{name}: ways and path"
                            );
                        }
                        inside(plan.table, "list");
                        assert!(
                            plan.table.intersection(&page).is_none(),
                            "{name}: list on the page"
                        );
                    }
                }
            }
        });
    }

    /// Large text keeps the dial, smaller, with a rail of icons.
    #[test]
    fn large_text_keeps_the_dial() {
        with_globals(|| {
            set_font_size(FontSize::Large);
            set_text_size(TextSize::XLarge);
            let plan = plan(2540.0, 1400.0);
            assert!(plan.circle_fits && !plan.narrow, "{plan:?}");
            assert!(plan.radius < 624.0 && plan.side.width > 900.0, "{plan:?}");
        });
    }
}
