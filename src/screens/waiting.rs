//! What waits next to the bin and what the bin holds, on one page: the list to look at
//! before anything moves, then what can come back.

use super::bin::{about, way_back};
use super::page::{self, Command, Foot, Type};
use super::{bin_size, short_path};
use crate::app::waiting::Item;
use crate::app::{App, Message, SIDE, Screen, Side};
use crate::desktop::EMPTYING_COMMAND;
use crate::engine::bin::contents::SEES_ALL;
use crate::engine::bin::{self as engine_bin, Binned, Naming};
use crate::i18n::{t, t_with};
use crate::ui::controls::{command, one_line, words};
use crate::ui::fit::{fit_in, measure};
use crate::ui::rows::{Heights, Rows};
use crate::ui::{Look, icons};
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::{Column, column, container, row, space};
use iced::{Element, Length, Padding};
use std::path::PathBuf;

/// What each line of the one list of the page is: the waiting rows, their buttons, the
/// head of the bin, its rows, and what is said under them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Waits(usize),
    Buttons,
    BinHead,
    Binned(usize),
    BinEmpty,
    Under,
}

fn parts(app: &App) -> Vec<Part> {
    let waiting = app.waiting.items().len();
    let mut all: Vec<Part> = (0..waiting).map(Part::Waits).collect();
    if waiting > 0 {
        all.push(Part::Buttons);
        all.push(Part::BinHead);
    }
    if app.bin.items.is_empty() {
        all.push(Part::BinEmpty);
    } else {
        all.extend((0..app.bin.items.len()).map(Part::Binned));
    }
    all.push(Part::Under);
    all
}

/// The place in the list of the line the arrows are on.
pub fn index_of(app: &App) -> usize {
    let all = parts(app);
    let wanted = match app.side {
        Side::Waiting(line) => Part::Waits(line),
        Side::Bin(line) => Part::Binned(line),
        _ => return 0,
    };
    all.iter().position(|part| *part == wanted).unwrap_or(0)
}

/// The heights of the lines of the list.
pub fn heights(app: &App, look: &Look, width: f32) -> Heights {
    let kind = super::page_type(app, look);
    Heights::Each(
        parts(app)
            .into_iter()
            .map(|part| height_of(app, look, &kind, width, part))
            .collect(),
    )
}

fn height_of(app: &App, look: &Look, kind: &Type, width: f32, part: Part) -> f32 {
    let high = |text: &str, size: f32| {
        measure(text, look.typo.regular, look.px(size).round(), width).height
    };
    match part {
        Part::Waits(_) | Part::Binned(_) => look.px(kind.item.2).round(),
        Part::Buttons => (look.px(kind.main.1 + 28.0)).round(),
        Part::BinHead => {
            (look.px(kind.title * 1.3 + 52.0) + high(t(bin_desc()), kind.body)).round()
        }
        Part::BinEmpty => (look.px(kind.item.2)).round(),
        Part::Under => {
            let told = under_texts(app);
            let lines: f32 = told
                .iter()
                .map(|text| high(text, kind.note) + look.px(8.0))
                .sum();
            let command = if app.needs_command && SEES_ALL {
                look.px(40.0) + high(EMPTYING_COMMAND, 12.0)
            } else {
                0.0
            };
            (look.px(24.0) + lines + command).round()
        }
    }
}

fn bin_desc() -> &'static str {
    if SEES_ALL { "bin_desc" } else { "bin_desc_own" }
}

/// What waits, and the bin. `side` says which line the arrows are on.
pub fn view<'a>(
    app: &'a App,
    look: &Look,
    kind: &Type,
    width: f32,
) -> (Element<'a, Message>, Foot) {
    let look = *look;
    let kind = *kind;
    let items = app.waiting.items();
    let waits = !items.is_empty();
    let head = if waits {
        let gain = wording::size(app.waiting.gain);
        column![
            page::closing(&look, &kind, t("set_aside_by_you"), width),
            space().height(look.px(kind.title * 0.2)),
            page::title_line(&look, &kind, t("waiting_title"), Some(&gain), width),
            space().height(look.px(6.0)),
            page::said(&look, kind.body, t("waiting_desc"), true),
            space().height(look.px(10.0)),
        ]
    } else {
        column![
            page::closing(&look, &kind, t("what_can_come_back"), width),
            space().height(look.px(kind.title * 0.2)),
        ]
        .push(bin_title(app, &look, &kind, width))
        .push(space().height(look.px(10.0)))
    };
    let all = parts(app);
    let chosen = index_of(app);
    let rows = Rows {
        id: SIDE,
        heights: heights(app, &look, width),
        offset: app.side_offset,
        view: app.window.height,
        has_head: false,
    };
    let list = rows.view(
        &look,
        |index| {
            let height = {
                let (top, bottom) = rows.heights.place(index);
                bottom - top
            };
            let is_chosen = index == chosen && matches!(app.side, Side::Waiting(_) | Side::Bin(_));
            match all[index] {
                Part::Waits(line) => waiting_row(
                    app,
                    &look,
                    &kind,
                    &items[line],
                    width,
                    height,
                    line,
                    is_chosen,
                ),
                Part::Buttons => buttons(app, &look, &kind, width, height),
                Part::BinHead => container(column![
                    space().height(look.px(18.0)),
                    page::rule(&look),
                    space().height(look.px(22.0)),
                    bin_title(app, &look, &kind, width),
                ])
                .height(height)
                .into(),
                Part::Binned(line) => bin_row(
                    app,
                    &look,
                    &kind,
                    &app.bin.items[line],
                    width,
                    height,
                    line,
                    is_chosen,
                ),
                Part::BinEmpty => container(page::said(&look, kind.body, t("bin_nothing"), true))
                    .center_y(height)
                    .into(),
                Part::Under => under(app, &look, &kind, height),
            }
        },
        Message::SideScrolled,
    );
    let own = app.bin.own();
    let mut commands = vec![Command::second(
        t("open_bin"),
        Some("explorer"),
        Message::OpenBin,
    )];
    if engine_bin::CAN_PUT_BACK && own.len() > 1 {
        let text = wording::count("put_own_back", own.len() as u64);
        commands.push(Command::second(
            text,
            Some("undo"),
            Message::PutBack(own, Naming::Same),
        ));
    }
    let content = column![head, list].width(width);
    (content.into(), Foot::of(commands))
}

/// "Corbeille 4 Gio" and what the bin is.
fn bin_title<'a>(app: &App, look: &Look, kind: &Type, width: f32) -> Element<'a, Message> {
    let size = (!app.bin.items.is_empty()).then(|| {
        let size = wording::size(bin_size(app));
        if app.bin.is_measuring() {
            t_with("size_at_least", &[("size", &size)])
        } else {
            size
        }
    });
    column![
        page::title_line(look, kind, t("bin"), size.as_deref(), width),
        space().height(look.px(6.0)),
        page::said(look, kind.body, t(bin_desc()), true),
    ]
    .into()
}

/// Under the waiting rows: everything to the bin, or everything out of the list.
fn buttons<'a>(
    app: &App,
    look: &Look,
    kind: &Type,
    width: f32,
    height: f32,
) -> Element<'a, Message> {
    let count = app.waiting.items().len() as u64;
    let ask = page::main_button(
        look,
        kind,
        Some("bin"),
        wording::count("ask_to_move", count),
        Some(Message::AskToMove),
    )
    .width(Length::FillPortion(55));
    let out = page::second_button(
        look,
        kind,
        Some("undo"),
        t("take_all_out"),
        Some(Message::TakeAllOut),
    )
    .width(Length::FillPortion(45));
    container(row![ask, out].spacing(look.px(12.8)).width(width))
        .padding(Padding::ZERO.top(look.px(14.0)))
        .height(height)
        .into()
}

/// An icon, a name and the line under it, a size, a button: a row of the page.
#[expect(clippy::too_many_arguments, reason = "the parts of one row")]
fn item_row<'a>(
    look: &Look,
    kind: &Type,
    icon: &'static str,
    is_folder: bool,
    name: &str,
    under: String,
    size: Option<String>,
    button: Option<(&'static str, String, Message)>,
    width: f32,
) -> Element<'a, Message> {
    let tones = look.tones;
    let (name_size, under_size, _) = kind.item;
    let button_width = button.as_ref().map_or(0.0, |(_, label, _)| {
        measure(
            label,
            look.typo.medium,
            look.px(kind.small.0).round(),
            f32::MAX,
        )
        .width
            + look.px(kind.small.0 * 3.9)
    });
    let size_width = size.as_ref().map_or(0.0, |size| {
        measure(size, look.typo.bold, look.px(name_size).round(), f32::MAX).width + look.px(20.0)
    });
    let icon_size = look.px(name_size * 1.35).round();
    let room = (width - icon_size - look.px(18.0) - button_width - size_width - look.px(8.0))
        .max(look.px(40.0));
    let font = if is_folder {
        look.typo.bold
    } else {
        look.typo.medium
    };
    let texts = column![
        one_line(look, name, name_size, tones.ink, room, is_folder).font(font),
        words(look, under, under_size, tones.soft).wrapping(iced::widget::text::Wrapping::None),
    ]
    .spacing(look.px(2.0))
    .width(room);
    row![
        icons::view(
            icon,
            icon_size,
            look.px(1.6),
            iced::Color {
                a: 1.0,
                ..crate::ui::look::mix(tones.warm, tones.ink, 0.30)
            }
        ),
        space().width(look.px(14.0)),
        texts,
        space().width(Length::Fill),
    ]
    .push(size.map(|size| {
        container(words(look, size, name_size, tones.ink).font(look.typo.bold))
            .padding(Padding::ZERO.right(look.px(18.0)))
    }))
    .push(button.map(|(icon, label, message)| {
        page::small_button(look, kind, Some(icon), label, Some(message))
    }))
    .align_y(Vertical::Center)
    .width(width)
    .into()
}

#[expect(clippy::too_many_arguments, reason = "the parts of one row")]
fn waiting_row<'a>(
    app: &App,
    look: &Look,
    kind: &Type,
    item: &Item,
    width: f32,
    height: f32,
    index: usize,
    is_chosen: bool,
) -> Element<'a, Message> {
    let path = &item.candidate.path;
    let name = path
        .file_name()
        .map_or_else(|| short_path(app, path), wording::visible);
    let folder = path
        .parent()
        .map_or_else(String::new, |folder| short_path(app, folder));
    let is_folder = match (&app.screen, item.node) {
        (Screen::Ready(explorer), Some(node)) => explorer.tree().node(node).is_folder(),
        _ => item.candidate.files > 1,
    };
    let room = width * 0.5;
    let under = match &item.candidate.copy_of {
        Some(original) => {
            let size = wording::size(item.candidate.size);
            let original = short_path(app, &original.path);
            let letters = look.px(kind.item.1).round();
            fit_in(&original, look.typo.regular, letters, room, 1, |path| {
                t_with("size_and_original", &[("size", &size), ("path", path)])
            })
        }
        None => crate::ui::fit::fit(
            &folder,
            look.typo.regular,
            look.px(kind.item.1).round(),
            room,
            1,
        ),
    };
    let content = item_row(
        look,
        kind,
        if is_folder { "folder" } else { "file" },
        is_folder,
        &name,
        under,
        Some(wording::size(item.candidate.size)),
        Some((
            "cross",
            t("take_out_short").to_string(),
            Message::TakeOut(path.clone()),
        )),
        width - look.px(8.0),
    );
    let content = column![page::rule(look), container(content).center_y(Length::Fill)];
    page::line(
        look,
        content,
        height,
        is_chosen,
        false,
        0.0,
        Message::WaitingLine(index),
    )
    .into()
}

#[expect(clippy::too_many_arguments, reason = "the parts of one row")]
fn bin_row<'a>(
    app: &App,
    look: &Look,
    kind: &Type,
    item: &Binned,
    width: f32,
    height: f32,
    index: usize,
    is_chosen: bool,
) -> Element<'a, Message> {
    let entry = &item.entry;
    let has_place = entry.original != PathBuf::new();
    let is_taken = app.bin.taken.contains(&entry.trashed);
    let path = if has_place {
        &entry.original
    } else {
        &entry.trashed
    };
    let name = path.file_name().map_or_else(String::new, wording::visible);
    let label = if is_taken {
        t("put_back_beside")
    } else {
        t("put_back")
    };
    let back = way_back(app, item).map(|message| ("undo", label.to_string(), message));
    let room = width * 0.55;
    let under = about(app, look, item, room);
    let size = item.measured.then(|| wording::size(entry.size));
    // What the bin holds is not looked at while drawing: many files, a folder.
    let is_folder = entry.files != 1 || entry.rule.is_some();
    let content = item_row(
        look,
        kind,
        if is_folder { "folder" } else { "file" },
        is_folder,
        &name,
        under,
        size,
        back,
        width - look.px(8.0),
    );
    let content = column![page::rule(look), container(content).center_y(Length::Fill)];
    page::line(
        look,
        content,
        height,
        is_chosen,
        false,
        0.0,
        Message::BinLine(index),
    )
    .into()
}

/// What is said under the bin: what Gigas put there, what came back, and the command
/// when no file manager shows the bin.
fn under_texts(app: &App) -> Vec<String> {
    let mut all = Vec::new();
    let own = app.bin.own().len();
    let total = app.bin.items.len();
    if own > 0 && total > 0 {
        let key = if own == total {
            "gigas_put_all"
        } else {
            "gigas_put_some"
        };
        let own = wording::number(own as u64);
        let total = wording::number(total as u64);
        all.push(t_with(key, &[("own", &own), ("total", &total)]));
    }
    match app.emptying.as_ref().map(|emptying| emptying.returned) {
        Some(Some(returned)) => {
            let size = wording::size(returned);
            all.push(t_with("coming_back", &[("size", &size)]));
        }
        Some(None) => all.push(t("empty_there").to_string()),
        None => {}
    }
    all
}

fn under<'a>(app: &App, look: &Look, kind: &Type, height: f32) -> Element<'a, Message> {
    let texts = under_texts(app)
        .into_iter()
        .map(|text| page::said(look, kind.note, text, true));
    let by_hand: Option<Element<'a, Message>> = (app.needs_command && SEES_ALL).then(|| {
        let copy = Message::CopyCommand(EMPTYING_COMMAND.to_string());
        column![
            words(look, t("no_bin_program"), 12.0, look.tones.soft),
            command(look, EMPTYING_COMMAND, t("copy_command"), copy),
        ]
        .spacing(look.px(6.0))
        .into()
    });
    let column = Column::with_children(texts)
        .push(by_hand)
        .spacing(look.px(8.0));
    container(column![
        page::rule(look),
        space().height(look.px(16.0)),
        column
    ])
    .height(height)
    .into()
}
