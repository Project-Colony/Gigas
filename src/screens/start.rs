//! Before an analysis: the disks of this computer, and what to read. Then the
//! counts while it runs, and what went wrong when it stops.

use super::page::{self, Command, Foot, Type};
use super::{folder_name, short_path, start_name};
use crate::app::explorer::Explorer;
use crate::app::{App, Message, Reading, Screen};
use crate::engine::disks::{Disk, Space};
use crate::engine::scan::Request;
use crate::i18n::{t, t_with};
use crate::ui::controls::{self, one_line, scroll, words};
use crate::ui::dial::{Band, Centre, Dial, Mark, Mode, Piece, Target, Told};
use crate::ui::ring::{self, Part};
use crate::ui::{Look, Plan};
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::canvas::{Canvas, Frame, Geometry, Program};
use iced::widget::{column, row, space};
use iced::{Element, Length, Point, Rectangle, Renderer, Theme, mouse};
use std::collections::HashSet;
use std::path::Path;

/// The disks as a dial, or the analysis that runs, or the disk around the
/// analysis that the user went up from.
pub fn circle<'a>(app: &'a App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let mut dial = Dial {
        look: *look,
        at: plan.circle,
        radius: plan.radius,
        pieces: Vec::new(),
        chosen: None,
        popped: None,
        centre: Centre::default(),
        rest: Centre::default(),
        rest_name: String::new(),
        hidden: None,
        is_hidden_chosen: false,
        is_rest_unknown: false,
        band: None,
        mode: Mode::Start,
        leader: None,
        to_bin: None,
        motion: None,
        searching: false,
        growing: false,
        on_press: Box::new(|_: Target<usize>| None),
        hand: None,
        held: None,
        ties: Vec::new(),
    };
    let thinnest = ring::thinnest(plan.unit);
    let around = app.disk_above().zip(app.analysis_at_hand());
    match (&app.screen, around) {
        (Screen::Reading(reading), _) => {
            dial.mode = Mode::Live;
            dial.searching = true;
            dial.growing = true;
            dial.pieces = growing(reading, thinnest);
            dial.centre = Centre {
                label: folder_name(app, &reading.request.root),
                size: wording::amount(reading.progress.size),
                note: wording::count("files", reading.progress.files),
                pill: Some(("cross", t("stop").to_string())),
                ..Centre::default()
            };
            dial.rest = Centre {
                label: t("rest_of_reading").to_string(),
                ..Centre::default()
            };
            dial.band = live_band(app, reading);
            dial.on_press =
                Box::new(|target| (target == Target::Centre).then_some(Message::CancelAnalysis));
        }
        (Screen::Start, Some((disk, explorer))) => {
            around_an_analysis(app, disk, explorer, &mut dial, thinnest);
        }
        _ => {
            let disks = app.disks.as_deref().unwrap_or_default();
            let below = app
                .analysis_at_hand()
                .map(|explorer| &explorer.report().request);
            dial.pieces = arcs(disks, thinnest);
            // Two parts of one disk without a folder around both are two lines, and
            // each has the space of the whole.
            let mut seen = HashSet::new();
            let used = disks.iter().filter_map(|disk| {
                let Space { total, used, .. } = disk.space?;
                seen.insert((&disk.name, total, used)).then_some(used)
            });
            dial.centre = Centre {
                label: t("this_computer").to_string(),
                size: if disks.is_empty() {
                    ("…".to_string(), "")
                } else {
                    wording::amount(used.sum())
                },
                hint: t("used").to_string(),
                ..Centre::default()
            };
            dial.on_press = Box::new(move |target| match target {
                Target::Part(index) => {
                    let disk = disks.get(index)?;
                    // The one that was analysed opens as it is.
                    let is_known = below.is_some_and(|request| request.root == disk.root);
                    Some(if is_known {
                        Message::GoDown
                    } else {
                        Message::Analyse(Request::disk(disk))
                    })
                }
                _ => None,
            });
        }
    }
    dial.into()
}

/// The band while a folder is read: what is read so far, on its disk.
fn live_band(app: &App, reading: &Reading) -> Option<Band> {
    let space = app.disk_holding(&reading.request.root)?.space?;
    let here = reading.progress.size.min(space.used);
    let told = |words: String| Told {
        words,
        ..Told::default()
    };
    Some(Band {
        total: space.total,
        here,
        used: Some(space.used),
        soon: 0,
        parts: [
            told(t_with("band_here", &[("size", &wording::size(here))])),
            told(String::new()),
            told(String::new()),
        ],
    })
}

/// The two rings as far as the analysis knows them.
fn growing(reading: &Reading, thinnest: f32) -> Vec<Piece<usize>> {
    let mut all = Vec::new();
    let mut parts = Vec::new();
    for part in &reading.circle {
        all.push(part);
        let inside = part.inside.iter().map(|inner| {
            all.push(inner);
            (inner.what as usize, inner.size)
        });
        parts.push(Part {
            what: part.what as usize,
            size: part.size,
            inside: inside.collect(),
        });
    }
    let total = reading.progress.size;
    let known: u64 = parts.iter().map(|part| part.size).sum();
    let (slices, _) = ring::lay_out(parts, total.max(known), thinnest);
    slices
        .into_iter()
        .filter_map(|slice| {
            let part = all.iter().find(|part| part.what as usize == slice.what)?;
            let name = wording::visible(&part.name);
            Some(Piece::new(slice, name, wording::amount(part.size)))
        })
        .collect()
}

/// The numbers of the parts of [`around_an_analysis`], before those of the folders.
const ANALYSED: usize = 0;
const NOT_ANALYSED: usize = 1;
const FREE: usize = 2;
const FOLDERS: usize = 3;

/// A disk that was not analysed as a whole: the folder that was, what is used
/// besides it, and what is free.
fn around_an_analysis<'a>(
    app: &'a App,
    disk: &'a Disk,
    explorer: &'a Explorer,
    dial: &mut Dial<'a, usize, Message>,
    thinnest: f32,
) {
    let Some(space) = disk.space else {
        return;
    };
    dial.mode = Mode::Disk;
    let tree = explorer.tree();
    let root = tree.root();
    let size = tree.node(root).size;
    // Compression, and files that share their blocks, can make it larger than what
    // the disk uses.
    let known = size.min(space.used);
    let scale = |part: u64| (part as f64 * known as f64 / size.max(1) as f64) as u64;
    let folders = tree.children(root).iter().take(40).enumerate();
    let folders = folders.map(|(rank, node)| (FOLDERS + rank, scale(tree.node(*node).size)));
    let parts = [
        (ANALYSED, known, folders.collect()),
        (NOT_ANALYSED, space.used - known, Vec::new()),
        (FREE, space.free, Vec::new()),
    ];
    let parts = parts.map(|(what, size, inside)| Part { what, size, inside });
    let (slices, _) = ring::lay_out(parts, space.used + space.free, thinnest);
    dial.pieces = slices
        .into_iter()
        .map(|slice| {
            let what = slice.what;
            let name = match what {
                ANALYSED => folder_name(app, &explorer.report().request.root),
                NOT_ANALYSED => t("not_analysed").to_string(),
                FREE => t("free_space").to_string(),
                folder => {
                    let node = tree.children(root)[folder - FOLDERS];
                    wording::visible(tree.name(node))
                }
            };
            let amount = match what {
                ANALYSED => size,
                NOT_ANALYSED => space.used - known,
                FREE => space.free,
                folder => tree.node(tree.children(root)[folder - FOLDERS]).size,
            };
            Piece {
                hatched: what == NOT_ANALYSED,
                mark: if what == FREE { Mark::Free } else { Mark::None },
                hint: match what {
                    NOT_ANALYSED => t("hint_analyse"),
                    FREE => "",
                    _ => t("hint_enter"),
                },
                ..Piece::new(slice, name, wording::amount(amount))
            }
        })
        .collect();
    dial.centre = Centre {
        label: folder_label(&disk.root),
        size: wording::amount(space.used),
        note: t("used").to_string(),
        hint: t("hint_up").to_string(),
        pill: Some(("up", t("way_up").to_string())),
        ..Centre::default()
    };
    let name = folder_name(app, &explorer.report().request.root);
    let told = |words: String, label: String, bytes: u64| Told {
        words,
        centre: Centre {
            label,
            size: wording::amount(bytes),
            ..Centre::default()
        },
    };
    let (free, unit) = wording::amount(space.free);
    let (total, total_unit) = wording::amount(space.total);
    let total = if unit == total_unit {
        total
    } else {
        format!("{total}\u{a0}{total_unit}")
    };
    dial.band = Some(Band {
        total: space.total,
        here: known,
        used: Some(space.used),
        soon: 0,
        parts: [
            told(
                t_with(
                    "band_named",
                    &[("name", &name), ("size", &wording::size(known))],
                ),
                name.clone(),
                known,
            ),
            told(
                t_with("band_rest", &[("size", &wording::size(space.used - known))]),
                t("band_rest_alone").to_string(),
                space.used - known,
            ),
            told(
                t_with(
                    "band_free",
                    &[("free", &format!("{free}\u{a0}{unit}")), ("total", &total)],
                ),
                t("band_free_label").to_string(),
                space.free,
            ),
        ],
    });
    dial.on_press = Box::new(move |target| match target {
        Target::Centre => Some(Message::Up),
        Target::Part(NOT_ANALYSED) => Some(Message::Analyse(Request::disk(disk))),
        Target::Part(FREE)
        | Target::Rest
        | Target::Hidden
        | Target::Tie(_)
        | Target::Band(_)
        | Target::Inside(_) => None,
        Target::Part(_) => Some(Message::GoDown),
    });
}

/// Nearly full is the only case that calls for the colour of growth.
fn is_nearly_full(space: Space) -> bool {
    space.used as f64 > 0.9 * space.total as f64
}

/// One arc for each disk, and above it what is used of it.
fn arcs(disks: &[Disk], thinnest: f32) -> Vec<Piece<usize>> {
    let mut known: Vec<_> = disks
        .iter()
        .enumerate()
        .filter_map(|(index, disk)| Some((index, disk.space?)))
        .collect();
    known.sort_by_key(|(_, space)| std::cmp::Reverse(space.total));
    let total = known.iter().map(|(_, space)| space.total).sum();
    let parts = known.iter().map(|(index, space)| Part {
        what: *index,
        size: space.total,
        inside: vec![(*index, space.used.min(space.total))],
    });
    let (slices, _) = ring::lay_out(parts, total, thinnest);
    slices
        .into_iter()
        .map(|slice| {
            let disk = &disks[slice.what];
            let size = |space: Space| match slice.ring {
                0 => space.total,
                _ => space.used,
            };
            let amount = wording::amount(disk.space.map_or(0, size));
            Piece {
                hint: t("hint_analyse"),
                grown: disk.space.is_some_and(is_nearly_full),
                ..Piece::new(slice, folder_label(&disk.root), amount)
            }
        })
        .collect()
}

fn folder_label(path: &Path) -> String {
    wording::visible(path.file_name().unwrap_or(path.as_os_str()))
}

pub fn view<'a>(
    app: &'a App,
    look: &Look,
    kind: &Type,
    width: f32,
    circle: bool,
) -> (Element<'a, Message>, Foot) {
    let (content, foot) = match &app.screen {
        Screen::Reading(reading) => reading_view(app, reading, look, kind, width),
        Screen::Failed { request, reason } => {
            let path = start_name(app, &request.root);
            failed(&path, reason, look, kind, width)
        }
        Screen::Start | Screen::Ready(_) => match app.disk_above().zip(app.analysis_at_hand()) {
            Some((disk, explorer)) => disk_view(app, disk, explorer, look, kind, width),
            None => choose(app, look, kind, width, circle),
        },
    };
    (scroll(look, content).height(Length::Fill).into(), foot)
}

/// The disk around the analysis: what is known of it, and the way to know the rest.
fn disk_view<'a>(
    app: &App,
    disk: &Disk,
    explorer: &Explorer,
    look: &Look,
    kind: &Type,
    width: f32,
) -> (Element<'a, Message>, Foot) {
    let tree = explorer.tree();
    let size = tree.node(tree.root()).size;
    let root = &explorer.report().request.root;
    let place = start_name(app, root);
    let known = t_with(
        "disk_known",
        &[("place", &place), ("size", &wording::size(size))],
    );
    let is_more = disk.space.is_some_and(|space| size > space.used);
    let name = wording::visible(&disk.root);
    let used = disk.space.map(|space| wording::size(space.used));
    let texts = column![
        page::head_line(
            look,
            kind,
            "drive",
            look.tones.soft,
            &disk.format,
            "",
            width
        ),
        space().height(look.px(4.0)),
        page::title_line(look, kind, &name, used.as_deref(), width),
        space().height(look.px(6.0)),
        page::said(look, kind.body, disk_detail(disk), true),
        space().height(look.px(14.0)),
        page::said(look, kind.body, known, false),
    ]
    .push(is_more.then(|| page::said(look, kind.note, t("compressed_disk"), true)));
    let down = t_with("back_to", &[("place", &place)]);
    let foot = Foot::of(vec![
        Command::main(
            t("analyse_disk"),
            Some("again"),
            Some(Message::Analyse(Request::disk(disk))),
        ),
        Command::second(down, Some("undo"), Message::GoDown),
        Command::second(t("all_disks"), Some("drive"), Message::Start),
    ]);
    (texts.into(), foot)
}

fn choose<'a>(
    app: &'a App,
    look: &Look,
    kind: &Type,
    width: f32,
    circle: bool,
) -> (Element<'a, Message>, Foot) {
    let Some(places) = &app.places else {
        let texts = column![
            page::title_line(look, kind, t("no_home_title"), None, width),
            space().height(look.px(6.0)),
            page::said(look, kind.body, t("no_home"), true),
        ];
        return (texts.into(), Foot::default());
    };
    let last = app.prefs.last_folder.as_ref().map(|folder| {
        let path = t_with("last_folder", &[("path", &short_path(app, folder))]);
        let path = crate::ui::fit::fit(
            &path,
            look.typo.regular,
            look.px(kind.small.0).round(),
            width - look.px(60.0),
            1,
        );
        Command::second(
            path,
            Some("open"),
            Message::Analyse(Request::folder(folder)),
        )
    });
    let pick = Command::second(t("choose_folder"), Some("open"), Message::PickFolder);
    let down = app.analysis_at_hand().map(|explorer| {
        let place = start_name(app, &explorer.report().request.root);
        let text = t_with("back_to", &[("place", &place)]);
        Command::second(text, Some("undo"), Message::GoDown)
    });
    let home = Message::Analyse(Request::folder(&places.home));
    let start = column![
        page::title_line(look, kind, t("start_title"), None, width),
        space().height(look.px(6.0)),
        page::said(look, kind.body, t("start_desc"), true),
        space().height(look.px(18.0)),
        page::main_button(look, kind, Some("again"), t("analyse_home"), Some(home)),
    ];

    let mut content = column![].spacing(look.px(10.0));
    let says = |key| page::said(look, kind.note, t(key), true);
    match app.disks.as_deref() {
        None => content = content.push(says("listing_disks")),
        Some([]) => content = content.push(says("no_disk")),
        Some(disks) => {
            // The largest first, as everywhere.
            let mut disks: Vec<_> = disks.iter().collect();
            disks.sort_by_key(|disk| std::cmp::Reverse(disk.space.map_or(0, |space| space.total)));
            let is_compressed = disks.iter().any(|disk| disk.compressed);
            let lines = disks
                .into_iter()
                .map(|disk| disk_line(disk, look, kind, width));
            let key = if circle {
                "or_a_disk_of_the_circle"
            } else {
                "or_a_disk"
            };
            content = content.push(page::rule(look));
            content = content.push(page::section(look, kind, t(key)));
            content = content.push(iced::widget::Column::with_children(lines));
            content = content.push(is_compressed.then(|| says("compressed_disk")));
        }
    }
    let foot = Foot::of(down.into_iter().chain([pick]).chain(last).collect());
    (
        column![start, space().height(look.px(24.0)), content].into(),
        foot,
    )
}

fn disk_detail(disk: &Disk) -> String {
    disk.space.map_or_else(
        || disk.format.clone(),
        |space| {
            t_with(
                "disk_space",
                &[
                    ("used", &wording::size(space.used)),
                    ("free", &wording::size(space.free)),
                    ("format", &disk.format),
                ],
            )
        },
    )
}

fn disk_line<'a>(disk: &Disk, look: &Look, kind: &Type, width: f32) -> Element<'a, Message> {
    let part = disk
        .space
        .map_or(0.0, |space| space.used as f32 / space.total.max(1) as f32);
    let (name_size, detail_size, _) = kind.item;
    let room = width - look.px(24.0);
    let name = wording::visible(&disk.root);
    let content = row![
        space().width(look.px(12.0)),
        column![
            one_line(look, &name, name_size, look.tones.ink, room, true),
            one_line(
                look,
                &disk_detail(disk),
                detail_size,
                look.tones.soft,
                room,
                false
            ),
            Canvas::new(Usage {
                look: *look,
                part,
                is_nearly_full: disk.space.is_some_and(is_nearly_full),
            })
            .width(Length::Fill)
            .height(look.px(6.0)),
        ]
        .spacing(look.px(4.0))
        .width(Length::Fill),
        space().width(look.px(12.0)),
    ]
    .align_y(Vertical::Center);
    let message = Message::Analyse(Request::disk(disk));
    page::line(
        look,
        content,
        look.px(kind.item.2 + 6.0),
        false,
        false,
        0.0,
        message,
    )
    .tab_stop(true)
    .into()
}

/// How full a disk is.
struct Usage {
    look: Look,
    part: f32,
    is_nearly_full: bool,
}

impl Program<Message> for Usage {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let color = self.look.part(self.is_nearly_full, 0.85);
        let at = Rectangle::new(Point::ORIGIN, bounds.size());
        controls::bar(&mut frame, &self.look, at, self.part, color);
        vec![frame.into_geometry()]
    }
}

fn reading_view<'a>(
    app: &App,
    reading: &Reading,
    look: &Look,
    kind: &Type,
    width: f32,
) -> (Element<'a, Message>, Foot) {
    let progress = &reading.progress;
    let path = start_name(app, &reading.request.root);
    let line = |key, value| page::said(look, kind.body, wording::count(key, value), false);
    let size = wording::size(progress.size);
    let mut content = column![
        page::head_line(look, kind, "folder", look.tones.soft, &path, "", width),
        space().height(look.px(4.0)),
        page::title_line(look, kind, t("reading_title"), Some(&size), width),
        space().height(look.px(14.0)),
        // The circle says it too, when there is room for one.
        line("files", progress.files),
        line("folders", progress.folders),
    ]
    .spacing(look.px(6.0));
    if progress.unreadable > 0 {
        let text = wording::count("closed_folders", progress.unreadable);
        content = content.push(words(look, text, kind.body, look.tones.grown_text));
    }
    let after = if reading.is_known() {
        t("stop_keeps").to_string()
    } else if let Some(other) = reading.other() {
        let place = start_name(app, &other.report().request.root);
        t_with("stop_keeps_other", &[("place", &place)])
    } else {
        t("stop_shows").to_string()
    };
    let foot = Foot {
        title: None,
        sentence: Some(after),
        rows: vec![vec![Command::second(
            t("stop"),
            Some("cross"),
            Message::CancelAnalysis,
        )]],
    };
    (content.into(), foot)
}

fn failed<'a>(
    path: &str,
    reason: &str,
    look: &Look,
    kind: &Type,
    width: f32,
) -> (Element<'a, Message>, Foot) {
    let texts = column![
        page::head_line(look, kind, "warn", look.tones.growth, path, "", width),
        space().height(look.px(4.0)),
        page::title_line(look, kind, t("failed_title"), None, width),
        space().height(look.px(10.0)),
        words(look, reason, kind.body, look.text_in(look.error)).width(Length::Fill),
    ];
    let foot = Foot::of(vec![
        Command::main(t("try_again"), Some("again"), Some(Message::AnalyseAgain)),
        Command::second(t("choose_other"), Some("open"), Message::Start),
    ]);
    (texts.into(), foot)
}
