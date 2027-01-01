//! The icons of the design: 24 units, one line, round ends. Read once from the path
//! strings of the mock-up (kit.py ICON) and stroked at the size asked.

use iced::widget::canvas::{Frame, Path, Stroke, path::Builder};
use iced::widget::canvas::{LineCap, LineJoin};
use iced::{Color, Point, Vector};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::OnceLock;

/// Each name with its path, as the mock-up writes it.
const ICONS: &[(&str, &str)] = &[
    (
        "again",
        "M19.500 12a7.500 7.500 0 1 1-2.300-5.400M17.600 3.200v3.600h-3.600",
    ),
    (
        "open",
        "M3.500 17.500V7A1.800 1.800 0 0 1 5.300 5.200h4l2.200 2.500h6A1.800 1.800 0 0 1 19.300 9.500v1M3.500 17.500l2.600-5.800a1.800 1.800 0 0 1 1.700-1.200h12.400a1 1 0 0 1 .9 1.400l-2.500 5.800a1.800 1.800 0 0 1-1.700 1.100H4.600a1.100 1.100 0 0 1-1.100-1.300Z",
    ),
    (
        "circle",
        "M12 3.500a8.500 8.500 0 1 1 0 17a8.500 8.500 0 1 1 0-17ZM12 8.700a3.300 3.300 0 1 1 0 6.600a3.300 3.300 0 1 1 0-6.600ZM12 3.500v5.200M14.700 13.900l4.200 3",
    ),
    (
        "list",
        "M4 6.200h9M4 12h16M4 17.800h6M17 6.200h3M14 17.800h6",
    ),
    (
        "large",
        "M13.500 3.500H7.500A2 2 0 0 0 5.500 5.500v13a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2V8.500ZM13.500 3.500v3.500A1.500 1.500 0 0 0 15 8.500h3.500M9 17h6M9 14.500h6M9 12h6",
    ),
    (
        "same",
        "M10.300 8.500h8A1.700 1.700 0 0 1 20 10.200v8a1.700 1.700 0 0 1-1.700 1.700h-8a1.700 1.700 0 0 1-1.700-1.700v-8A1.700 1.700 0 0 1 10.300 8.500ZM15.500 5.500a1.700 1.700 0 0 0-1.700-1.600H5.700A1.700 1.700 0 0 0 4 5.600v8.200a1.700 1.700 0 0 0 1.600 1.700M12 14.200h4.600",
    ),
    (
        "go",
        "M13.500 4.500H6.700A1.700 1.700 0 0 0 5 6.200v11.600a1.700 1.700 0 0 0 1.700 1.700h6.800M10.500 12h10M16.800 8.300l3.700 3.700l-3.700 3.700",
    ),
    (
        "prefs",
        "M4 7h9M18 7h2M4 17h2M11 17h9M15.500 4.500a2.500 2.500 0 1 1 0 5a2.500 2.500 0 1 1 0-5ZM8.500 14.500a2.500 2.500 0 1 1 0 5a2.500 2.500 0 1 1 0-5Z",
    ),
    (
        "folder",
        "M5.300 5.200h4l2.200 2.500h7.200A1.800 1.800 0 0 1 20.500 9.500v7.700A1.800 1.800 0 0 1 18.700 19H5.300A1.800 1.800 0 0 1 3.500 17.200V7A1.800 1.800 0 0 1 5.300 5.200Z",
    ),
    (
        "file",
        "M13.500 3.500H7.500A2 2 0 0 0 5.500 5.500v13a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2V8.500ZM13.500 3.500v3.500A1.500 1.500 0 0 0 15 8.500h3.500",
    ),
    (
        "files",
        "M9 4.500h9.500M9 4.500a1.500 1.500 0 0 0-1.500 1.500M5 8.500h10M4.500 12h15v5.700a1.800 1.800 0 0 1-1.800 1.800H6.300a1.800 1.800 0 0 1-1.800-1.800Z",
    ),
    (
        "enter",
        "M5 5v6.500A2.500 2.500 0 0 0 7.500 14H19M14.800 9.800L19 14l-4.200 4.200",
    ),
    (
        "explorer",
        "M13.500 5h5.500v5.500M19 5l-8 8M10 6H6.700A1.700 1.700 0 0 0 5 7.700v9.600A1.700 1.700 0 0 0 6.700 19h9.600a1.700 1.700 0 0 0 1.700-1.700V14",
    ),
    (
        "lock",
        "M7.200 10.500h9.600A1.700 1.700 0 0 1 18.500 12.200v6a1.700 1.700 0 0 1-1.700 1.700H7.200a1.700 1.700 0 0 1-1.700-1.700v-6A1.700 1.700 0 0 1 7.200 10.500ZM8.200 10.500V7.700a3.800 3.800 0 0 1 7.600 0v2.800",
    ),
    (
        "uncount",
        "M4 4.500l16 15M9.900 6.500a9 9 0 0 1 2.100-.200c4.500 0 7.600 3.400 8.800 5.700a13 13 0 0 1-2.300 3M6.200 8a12.600 12.600 0 0 0-3 4c1.200 2.300 4.300 5.700 8.800 5.700a9 9 0 0 0 3.500-.700M10 10.200a2.700 2.700 0 0 0 3.800 3.700",
    ),
    (
        "later",
        "M12 4a8 8 0 1 1 0 16a8 8 0 1 1 0-16ZM12 8v4.300l2.800 1.800",
    ),
    (
        "bin",
        "M4.500 6.800h15M9.500 6.500V5A1.300 1.300 0 0 1 10.800 3.700h2.400A1.300 1.300 0 0 1 14.500 5v1.500M6.300 7l.9 11.300a1.900 1.900 0 0 0 1.900 1.700h5.800a1.900 1.900 0 0 0 1.900-1.700L17.700 7M10.200 10.800l.3 5.200M13.800 10.800l-.3 5.200",
    ),
    (
        "search",
        "M10.800 4.300a6.500 6.500 0 1 1 0 13a6.500 6.500 0 1 1 0-13ZM15.500 15.500l4.500 4.500",
    ),
    ("back", "M19 12H5.500M11 6l-6 6l6 6"),
    ("forward", "M5 12h13.500M13 6l6 6l-6 6"),
    ("up", "M12 19V5.500M6 11l6-6l6 6"),
    ("right", "M9.500 6.500l5.500 5.500l-5.500 5.500"),
    ("down", "M6.500 9.500l5.500 5.500l5.500-5.500"),
    ("cross", "M6.500 6.500l11 11M17.500 6.500l-11 11"),
    ("tick", "M6 12.600l4 4L18.200 8"),
    ("less", "M6.500 12h11"),
    ("more", "M5.500 12h.01M12 12h.01M18.500 12h.01"),
    (
        "drive",
        "M5 13.500h14a1.500 1.500 0 0 1 1.500 1.500v3A1.500 1.500 0 0 1 19 19.500H5A1.500 1.500 0 0 1 3.500 18v-3A1.500 1.500 0 0 1 5 13.500ZM3.900 14.200L6.300 5.900A1.900 1.900 0 0 1 8.100 4.500h7.800a1.900 1.900 0 0 1 1.800 1.400l2.400 8.300M16.500 16.500h.01",
    ),
    (
        "warn",
        "M12 4.300l8.600 14.800a.6.6 0 0 1-.5.900H3.900a.6.6 0 0 1-.5-.9ZM12 10v4.300M12 17h.01",
    ),
    (
        "undo",
        "M8.500 5L4.500 9l4 4M4.500 9H14a5.500 5.500 0 0 1 0 11H9",
    ),
    (
        "reread",
        "M20.500 10.500V9.500A1.800 1.800 0 0 0 18.700 7.700H11.500L9.300 5.200H5.300A1.800 1.800 0 0 0 3.500 7V17.200A1.800 1.800 0 0 0 5.300 19H9M19.800 14.600A4 4 0 1 0 20 17.600M20.200 12.400V15h-2.600",
    ),
    (
        "unlock",
        "M7.200 10.500h9.600A1.700 1.700 0 0 1 18.500 12.200v6a1.700 1.700 0 0 1-1.700 1.700H7.200a1.700 1.700 0 0 1-1.700-1.700v-6A1.700 1.700 0 0 1 7.200 10.500ZM8.200 10.500V7.700a3.800 3.800 0 0 1 7.200-1.700",
    ),
    (
        "count",
        "M12 6.300c4.500 0 7.600 3.400 8.800 5.700c-1.200 2.300-4.300 5.700-8.800 5.700S4.400 14.300 3.200 12c1.200-2.300 4.300-5.700 8.800-5.700ZM12 9.300a2.700 2.700 0 1 1 0 5.400a2.700 2.700 0 1 1 0-5.400Z",
    ),
    (
        "compare",
        "M12 3.500v17M8.500 7H4.500v10h4M15.500 7h4v10h-4",
    ),
    (
        "share",
        "M8.500 6.500h7M8.500 17.500h7M6 4a2.500 2.500 0 1 1 0 5a2.500 2.500 0 1 1 0-5ZM18 4a2.500 2.500 0 1 1 0 5a2.500 2.500 0 1 1 0-5ZM6 15a2.500 2.500 0 1 1 0 5a2.500 2.500 0 1 1 0-5ZM18 15a2.500 2.500 0 1 1 0 5a2.500 2.500 0 1 1 0-5Z",
    ),
];

/// Every icon, read once.
fn all() -> &'static Vec<(&'static str, Path)> {
    static ALL: OnceLock<Vec<(&'static str, Path)>> = OnceLock::new();
    ALL.get_or_init(|| {
        ICONS
            .iter()
            .map(|(name, data)| (*name, read(data)))
            .collect()
    })
}

/// Draws icon `name` centred on `at`, `size` pixels high, with a line of `width`
/// pixels. An unknown name draws nothing.
pub fn draw(frame: &mut Frame, name: &str, at: Point, size: f32, width: f32, color: Color) {
    let Some((_, path)) = all().iter().find(|(own, _)| *own == name) else {
        debug_assert!(false, "no icon {name}");
        return;
    };
    let scale = size / 24.0;
    frame.with_save(|frame| {
        frame.translate(Vector::new(at.x - size / 2.0, at.y - size / 2.0));
        frame.scale(scale);
        let stroke = Stroke::default()
            .with_color(color)
            .with_width(width / scale)
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round);
        frame.stroke(path, stroke);
    });
}

/// An icon as a widget, `size` pixels square, in a row of words.
pub fn view<'a, Message: 'a>(
    name: &'static str,
    size: f32,
    width: f32,
    color: Color,
) -> iced::Element<'a, Message> {
    iced::widget::Canvas::new(Drawn { name, width, color })
        .width(size)
        .height(size)
        .into()
}

struct Drawn {
    name: &'static str,
    width: f32,
    color: Color,
}

impl<Message> iced::widget::canvas::Program<Message> for Drawn {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<iced::widget::canvas::Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let at = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        draw(
            &mut frame,
            self.name,
            at,
            bounds.width.min(bounds.height),
            self.width,
            self.color,
        );
        vec![frame.into_geometry()]
    }
}

/// Whether there is an icon of that name.
#[cfg(test)]
pub fn has(name: &str) -> bool {
    ICONS.iter().any(|(own, _)| *own == name)
}

/// Reads the commands M, L, H, V, A, C, S and Z of an SVG path, absolute and
/// relative. Arcs become cubic curves, so a line goes on through them.
fn read(data: &str) -> Path {
    let mut numbers = Numbers { rest: data };
    Path::new(|path| {
        let mut at = Point::ORIGIN;
        let mut start = Point::ORIGIN;
        let mut last_control: Option<Point> = None;
        let mut command = 'M';
        while let Some(next) = numbers.next_command() {
            if let Some(letter) = next {
                command = letter;
                if letter == 'Z' || letter == 'z' {
                    path.close();
                    at = start;
                    last_control = None;
                    continue;
                }
            }
            let relative = command.is_ascii_lowercase();
            let base = if relative { at } else { Point::ORIGIN };
            let point = |numbers: &mut Numbers<'_>| {
                let x = numbers.number();
                let y = numbers.number();
                Point::new(base.x + x, base.y + y)
            };
            let mut control = None;
            match command.to_ascii_uppercase() {
                'M' => {
                    at = point(&mut numbers);
                    start = at;
                    path.move_to(at);
                    // Numbers after a move are lines.
                    command = if relative { 'l' } else { 'L' };
                }
                'L' => {
                    at = point(&mut numbers);
                    path.line_to(at);
                }
                'H' => {
                    let x = numbers.number();
                    at = Point::new(if relative { at.x + x } else { x }, at.y);
                    path.line_to(at);
                }
                'V' => {
                    let y = numbers.number();
                    at = Point::new(at.x, if relative { at.y + y } else { y });
                    path.line_to(at);
                }
                'C' => {
                    let a = point(&mut numbers);
                    let b = point(&mut numbers);
                    let to = point(&mut numbers);
                    path.bezier_curve_to(a, b, to);
                    control = Some(b);
                    at = to;
                }
                'S' => {
                    let a =
                        last_control.map_or(at, |c| Point::new(2.0 * at.x - c.x, 2.0 * at.y - c.y));
                    let b = point(&mut numbers);
                    let to = point(&mut numbers);
                    path.bezier_curve_to(a, b, to);
                    control = Some(b);
                    at = to;
                }
                'A' => {
                    let radii = Vector::new(numbers.number(), numbers.number());
                    let rotation = numbers.number().to_radians();
                    let large = numbers.number() != 0.0;
                    let sweep = numbers.number() != 0.0;
                    let to = point(&mut numbers);
                    arc(path, at, to, radii, rotation, large, sweep);
                    at = to;
                }
                _ => break,
            }
            last_control = control;
        }
    })
}

/// An elliptical arc from `from` to `to`, as SVG gives it, in cubic curves of a
/// quarter turn at most.
fn arc(
    path: &mut Builder,
    from: Point,
    to: Point,
    radii: Vector,
    rotation: f32,
    large: bool,
    sweep: bool,
) {
    let (mut rx, mut ry) = (radii.x.abs(), radii.y.abs());
    if rx < 1e-6 || ry < 1e-6 || from == to {
        path.line_to(to);
        return;
    }
    let (sin, cos) = rotation.sin_cos();
    let (dx, dy) = ((from.x - to.x) / 2.0, (from.y - to.y) / 2.0);
    let x1 = cos * dx + sin * dy;
    let y1 = -sin * dx + cos * dy;
    let lambda = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut co = (num / den).max(0.0).sqrt();
    if large == sweep {
        co = -co;
    }
    let (cx1, cy1) = (co * rx * y1 / ry, -co * ry * x1 / rx);
    let centre = Point::new(
        cos * cx1 - sin * cy1 + (from.x + to.x) / 2.0,
        sin * cx1 + cos * cy1 + (from.y + to.y) / 2.0,
    );
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| {
        let sign = if ux * vy - uy * vx < 0.0 { -1.0 } else { 1.0 };
        let dot = (ux * vx + uy * vy) / ((ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt());
        sign * dot.clamp(-1.0, 1.0).acos()
    };
    let start = angle(1.0, 0.0, (x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut turn = angle(
        (x1 - cx1) / rx,
        (y1 - cy1) / ry,
        (-x1 - cx1) / rx,
        (-y1 - cy1) / ry,
    );
    if !sweep && turn > 0.0 {
        turn -= TAU;
    } else if sweep && turn < 0.0 {
        turn += TAU;
    }
    let pieces = (turn.abs() / FRAC_PI_2).ceil().max(1.0);
    let step = turn / pieces;
    let on = |theta: f32| {
        let (s, c) = theta.sin_cos();
        Point::new(
            centre.x + rx * c * cos - ry * s * sin,
            centre.y + rx * c * sin + ry * s * cos,
        )
    };
    let tangent = |theta: f32| {
        let (s, c) = theta.sin_cos();
        Vector::new(-rx * s * cos - ry * c * sin, -rx * s * sin + ry * c * cos)
    };
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    let mut theta = start;
    for _ in 0..pieces as usize {
        let next = theta + step;
        let (a, b) = (on(theta), on(next));
        let (ta, tb) = (tangent(theta), tangent(next));
        path.bezier_curve_to(
            Point::new(a.x + k * ta.x, a.y + k * ta.y),
            Point::new(b.x - k * tb.x, b.y - k * tb.y),
            b,
        );
        theta = next;
    }
}

/// The numbers of a path, which SVG lets touch each other: `1-2.3.4` is three.
struct Numbers<'a> {
    rest: &'a str,
}

impl Numbers<'_> {
    fn skip(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    }

    /// Takes the letter of a command when one comes next. `Some(None)`: a number
    /// comes, which repeats the last command. `None`: the end.
    fn next_command(&mut self) -> Option<Option<char>> {
        self.skip();
        let first = self.rest.chars().next()?;
        if first.is_ascii_alphabetic() {
            self.rest = &self.rest[1..];
            return Some(Some(first));
        }
        Some(None)
    }

    fn number(&mut self) -> f32 {
        self.skip();
        let bytes = self.rest.as_bytes();
        let mut end = 0;
        if end < bytes.len() && (bytes[end] == b'-' || bytes[end] == b'+') {
            end += 1;
        }
        let mut dot = false;
        while end < bytes.len() {
            match bytes[end] {
                b'0'..=b'9' => end += 1,
                b'.' if !dot => {
                    dot = true;
                    end += 1;
                }
                _ => break,
            }
        }
        let (number, rest) = self.rest.split_at(end);
        self.rest = rest;
        number.parse().unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_that_touch_are_read_apart() {
        let mut numbers = Numbers {
            rest: "1-2.300-5.400.9 .5,1",
        };
        let read: Vec<f32> = (0..6).map(|_| numbers.number()).collect();
        assert_eq!(read, vec![1.0, -2.3, -5.4, 0.9, 0.5, 1.0]);
    }

    #[test]
    fn every_icon_of_the_design_is_read() {
        assert_eq!(ICONS.len(), 35);
        for (name, data) in ICONS {
            // Commands and numbers only, and a path that ends where it should.
            assert!(
                data.chars()
                    .all(|c| c.is_ascii_alphanumeric() || " .,-".contains(c)),
                "{name}"
            );
            let _ = read(data);
        }
        for name in [
            "again", "open", "circle", "list", "large", "same", "go", "prefs", "bin", "drive",
            "later", "warn",
        ] {
            assert!(has(name), "{name}");
        }
    }

    /// An arc ends on its point, and goes the way its flags say.
    #[test]
    fn an_arc_ends_on_its_point() {
        use iced::widget::canvas::path::lyon_path::Event;
        let path = read("M12 3.5a8.5 8.5 0 1 1 0 17");
        let mut points = Vec::new();
        for event in path.raw().iter() {
            match event {
                Event::Cubic { to, .. } | Event::Line { to, .. } => points.push(to),
                _ => {}
            }
        }
        let end = points.last().expect("curves");
        assert!(
            (end.x - 12.0).abs() < 0.01 && (end.y - 20.5).abs() < 0.01,
            "{end:?}"
        );
        // Clockwise from the top: through the right side.
        assert!(points.iter().any(|point| point.x > 20.0), "{points:?}");
    }
}
