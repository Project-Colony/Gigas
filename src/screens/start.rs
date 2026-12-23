//! Before an analysis: the disks of this computer, and what to read. Then the
//! counts while it runs, and what went wrong when it stops.

use super::{folder_name, list_line, short_path, start_name};
use crate::app::{App, Message, Reading, Screen};
use crate::engine::disks::{Disk, Space};
use crate::engine::scan::Request;
use crate::i18n::{t, t_with};
use crate::ui::circle::{Arc, Centre, Circle, Target};
use crate::ui::controls::{
    self, beside_links, bold, link, links, one_line, outline, pill, scroll, words,
};
use crate::ui::ring::{self, Part};
use crate::ui::{Look, Plan};
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::canvas::{Canvas, Frame, Geometry, Program};
use iced::widget::{column, row, space};
use iced::{Element, Length, Point, Rectangle, Renderer, Theme, mouse};
use std::path::Path;

/// The disks as a circle: how large they are, and how full.
pub fn circle<'a>(app: &'a App, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let mut circle = Circle {
        look: *look,
        at: plan.circle,
        unit: plan.unit,
        arcs: Vec::new(),
        chosen: None,
        popped: None,
        centre: Centre::default(),
        rest: Centre::default(),
        is_rest_unknown: false,
        leader: None,
        motion: None,
        searching: false,
        on_press: Box::new(|_: Target<usize>| None),
        hand: None,
        held: None,
    };
    match &app.screen {
        Screen::Reading(reading) => {
            circle.searching = true;
            circle.centre = Centre {
                label: folder_name(app, &reading.request.root),
                size: wording::amount(reading.progress.size),
                hint: t("hint_cancel").to_string(),
                ..Centre::default()
            };
            circle.on_press =
                Box::new(|target| (target == Target::Centre).then_some(Message::CancelAnalysis));
        }
        _ => {
            let disks = app.disks.as_deref().unwrap_or_default();
            circle.arcs = arcs(disks);
            let used = disks.iter().filter_map(|disk| Some(disk.space?.used));
            circle.centre = Centre {
                label: t("this_computer").to_string(),
                size: if disks.is_empty() {
                    ("…".to_string(), "")
                } else {
                    wording::amount(used.sum())
                },
                hint: t("used").to_string(),
                ..Centre::default()
            };
            circle.on_press = Box::new(move |target| match target {
                Target::Part(index) => Some(Message::Analyse(Request::disk(disks.get(index)?))),
                Target::Centre | Target::Rest => None,
            });
        }
    }
    circle.into()
}

/// Nearly full is the only case that calls for the colour of growth.
fn is_nearly_full(space: Space) -> bool {
    space.used as f64 > 0.9 * space.total as f64
}

/// One arc for each disk, and above it what is used of it.
fn arcs(disks: &[Disk]) -> Vec<Arc<usize>> {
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
    let (slices, _) = ring::lay_out(parts, total);
    slices
        .into_iter()
        .map(|slice| {
            let disk = &disks[slice.what];
            let size = |space: Space| match slice.ring {
                0 => space.total,
                _ => space.used,
            };
            Arc {
                name: folder_label(&disk.root),
                size: wording::amount(disk.space.map_or(0, size)),
                hint: t("hint_analyse"),
                grown: disk.space.is_some_and(is_nearly_full),
                shade: slice.rank,
                dimmed: false,
                locked: false,
                waits: false,
                hatched: false,
                slice,
            }
        })
        .collect()
}

fn folder_label(path: &Path) -> String {
    wording::visible(path.file_name().unwrap_or(path.as_os_str()))
}

pub fn view<'a>(app: &'a App, look: &Look, width: f32, circle: bool) -> Element<'a, Message> {
    let content = match &app.screen {
        Screen::Reading(reading) => reading_view(app, reading, look, width),
        Screen::Failed { request, reason } => {
            let path = start_name(app, &request.root);
            failed(&path, reason, look, width)
        }
        Screen::Start | Screen::Ready(_) => choose(app, look, width, circle),
    };
    scroll(look, content).height(Length::Fill).into()
}

fn choose<'a>(app: &'a App, look: &Look, width: f32, circle: bool) -> Element<'a, Message> {
    let Some(places) = &app.places else {
        let texts = column![
            bold(look, t("no_home_title"), 26.0, look.heading),
            words(look, t("no_home"), 15.0, look.muted),
        ]
        .spacing(look.px(10.0));
        return beside_links(look, texts);
    };
    let last = app.prefs.last_folder.as_ref().map(|folder| {
        let path = t_with("last_folder", &[("path", &short_path(app, folder))]);
        let path = crate::ui::fit::fit(
            &path,
            look.typo.regular,
            look.px(12.0).round(),
            width - look.px(6.0),
            1,
        );
        link(look, path, Some(Message::Analyse(Request::folder(folder)))).into()
    });
    let pick = link(look, t("choose_folder"), Some(Message::PickFolder)).into();
    let home = Message::Analyse(Request::folder(&places.home));
    let start = column![
        bold(look, t("start_title"), 26.0, look.heading),
        words(look, t("start_desc"), 14.0, look.muted)
            .line_height(iced::widget::text::LineHeight::Relative(1.5)),
        space().height(look.px(4.0)),
        pill(look, t("analyse_home"), Some(home)),
    ]
    .spacing(look.px(10.0));

    let mut content = column![].spacing(look.px(10.0));
    let says = |key| words(look, t(key), 13.0, look.faint);
    match app.disks.as_deref() {
        None => content = content.push(says("listing_disks")),
        Some([]) => content = content.push(says("no_disk")),
        Some(disks) => {
            // The largest first, as everywhere.
            let mut disks: Vec<_> = disks.iter().collect();
            disks.sort_by_key(|disk| std::cmp::Reverse(disk.space.map_or(0, |space| space.total)));
            let is_compressed = disks.iter().any(|disk| disk.compressed);
            let lines = disks.into_iter().map(|disk| disk_line(disk, look, width));
            let key = if circle {
                "or_a_disk_of_the_circle"
            } else {
                "or_a_disk"
            };
            content = content.push(says(key));
            content = content.push(iced::widget::Column::with_children(lines));
            content = content
                .push(is_compressed.then(|| words(look, t("compressed_disk"), 11.0, look.faint)));
        }
    }
    column![
        beside_links(look, start),
        links(look, std::iter::once(pick).chain(last)),
        beside_links(look, content),
    ]
    .spacing(look.px(10.0))
    .into()
}

fn disk_line<'a>(disk: &Disk, look: &Look, width: f32) -> Element<'a, Message> {
    let detail = disk.space.map_or_else(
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
    );
    let part = disk
        .space
        .map_or(0.0, |space| space.used as f32 / space.total.max(1) as f32);
    let room = width - look.px(24.0);
    let name = wording::visible(&disk.root);
    let content = row![
        space().width(look.px(12.0)),
        column![
            one_line(look, &name, 14.0, look.heading, room, true),
            one_line(look, &detail, 11.0, look.muted, room, false),
            Canvas::new(Usage {
                look: *look,
                part,
                is_nearly_full: disk.space.is_some_and(is_nearly_full),
            })
            .width(Length::Fill)
            .height(look.px(4.0)),
        ]
        .spacing(look.px(3.0))
        .width(Length::Fill),
        space().width(look.px(12.0)),
    ]
    .align_y(Vertical::Center);
    let message = Message::Analyse(Request::disk(disk));
    list_line(look, content, look.px(58.0), false, message)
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

fn reading_view<'a>(app: &App, reading: &Reading, look: &Look, width: f32) -> Element<'a, Message> {
    let progress = &reading.progress;
    let path = start_name(app, &reading.request.root);
    let line = |key, value| words(look, wording::count(key, value), 15.0, look.heading);
    let mut content = column![
        bold(look, t("reading_title"), 26.0, look.heading),
        one_line(look, &path, 14.0, look.muted, width, false),
        space().height(look.px(8.0)),
        // The circle says it too, when there is room for one.
        words(look, wording::size(progress.size), 15.0, look.heading).font(look.typo.bold),
        line("files", progress.files),
        line("folders", progress.folders),
    ]
    .spacing(look.px(8.0));
    if progress.unreadable > 0 {
        let text = wording::count("closed_folders", progress.unreadable);
        content = content.push(words(look, text, 15.0, look.text_in(look.grown)));
    }
    let content = content.push(space().height(look.px(8.0))).push(outline(
        look,
        t("cancel"),
        Some(Message::CancelAnalysis),
    ));
    beside_links(look, content)
}

fn failed<'a>(path: &str, reason: &str, look: &Look, width: f32) -> Element<'a, Message> {
    let texts = column![
        bold(look, t("failed_title"), 26.0, look.heading),
        one_line(look, path, 14.0, look.muted, width, false),
        words(look, reason, 15.0, look.text_in(look.error))
            .line_height(iced::widget::text::LineHeight::Relative(1.5)),
        space().height(look.px(8.0)),
        pill(look, t("try_again"), Some(Message::AnalyseAgain)),
    ]
    .spacing(look.px(10.0));
    let other = link(look, t("choose_other"), Some(Message::Start));
    column![beside_links(look, texts), other]
        .spacing(look.px(10.0))
        .into()
}
