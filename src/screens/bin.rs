//! What the bins hold, how to get it back, and what happens when they are
//! emptied in the file manager.

use super::{bin_size, list_line, short_path, side_line_height, side_title};
use crate::app::{App, Message, SIDE};
use crate::desktop::EMPTYING_COMMAND;
use crate::engine::bin::contents::SEES_ALL;
use crate::engine::bin::{self, Binned, Naming};
use crate::i18n::{t, t_with};
use crate::ui::Look;
use crate::ui::controls::{detail, link, one_line, outline, words};
use crate::ui::rows::{Heights, Rows};
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::{Column, column, container, row, space};
use iced::{Element, Length};
use std::path::PathBuf;

/// What puts `item` back, if anything does.
pub fn way_back(app: &App, item: &Binned) -> Option<Message> {
    let has_place = item.entry.original != PathBuf::new();
    let naming = if app.bin.taken.contains(&item.entry.trashed) {
        Naming::Second
    } else {
        Naming::Same
    };
    (bin::CAN_PUT_BACK && has_place).then(|| Message::PutBack(vec![item.entry.clone()], naming))
}

pub fn view<'a>(app: &'a App, look: &Look, width: f32, line: usize) -> Element<'a, Message> {
    let look = *look;
    let items = &app.bin.items;
    let list: Element<'a, Message> = if items.is_empty() {
        container(words(&look, t("bin_nothing"), 15.0, look.muted))
            .height(Length::Fill)
            .into()
    } else {
        Rows {
            id: SIDE,
            heights: Heights::Same(items.len(), side_line_height(&look)),
            offset: app.side_offset,
            view: app.window.height,
        }
        .view(
            &look,
            |index| entry(app, &look, &items[index], width, index, index == line),
            Message::SideScrolled,
        )
    };
    let desc = if SEES_ALL { "bin_desc" } else { "bin_desc_own" };
    column![
        side_title(&look, t("bin"), width),
        words(&look, t(desc), 13.0, look.muted),
        list,
        foot(app, &look),
    ]
    .spacing(look.px(10.0))
    .into()
}

/// The way to empty the bins, and what it gave back.
fn foot<'a>(app: &App, look: &Look) -> Element<'a, Message> {
    let told = match app.emptying.as_ref().map(|emptying| emptying.returned) {
        Some(Some(returned)) => {
            let size = wording::size(returned.returned);
            Some(t_with("coming_back", &[("size", &size)]))
        }
        Some(None) => Some(t("empty_there").to_string()),
        None if app.bin.items.is_empty() => None,
        None => {
            let key = if app.bin.is_measuring() {
                "bin_at_least"
            } else {
                "bin_total"
            };
            Some(t_with(key, &[("size", &wording::size(bin_size(app)))]))
        }
    };
    let told = told.map(|text| words(look, text, 13.0, look.heading));
    let open = outline(look, t("open_bin"), Some(Message::OpenBin));
    let command: Option<Element<'a, Message>> = (app.needs_command && SEES_ALL).then(|| {
        let copy = link(look, t("copy_command"), Some(Message::CopyCommand));
        let command = words(look, EMPTYING_COMMAND, 13.0, look.heading).font(look.typo.bold);
        column![
            words(look, t("no_bin_program"), 12.0, look.muted),
            row![command, copy]
                .spacing(look.px(10.0))
                .align_y(Vertical::Center),
        ]
        .spacing(look.px(2.0))
        .into()
    });
    let own = app.bin.own();
    let all = (bin::CAN_PUT_BACK && own.len() > 1).then(|| {
        let text = wording::count("put_own_back", own.len() as u64);
        link(look, text, Some(Message::PutBack(own, Naming::Same)))
    });
    let buttons = row![open]
        .push(all)
        .spacing(look.px(14.0))
        .align_y(Vertical::Center)
        .wrap();
    Column::new()
        .push(told)
        .push(command)
        .push(buttons)
        .spacing(look.px(10.0))
        .into()
}

fn entry<'a>(
    app: &App,
    look: &Look,
    item: &Binned,
    width: f32,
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
    let size = if item.measured {
        wording::size(entry.size)
    } else {
        "…".to_string()
    };
    let ago = wording::ago(entry.date, app.now);
    let about = if is_taken {
        t("place_is_taken").to_string()
    } else if has_place {
        let folder = path
            .parent()
            .map_or_else(String::new, |folder| short_path(app, folder));
        t_with(
            "bin_entry",
            &[("size", &size), ("ago", &ago), ("folder", &folder)],
        )
    } else {
        t_with("bin_entry_no_place", &[("size", &size), ("ago", &ago)])
    };
    let label = if is_taken {
        t("put_back_beside")
    } else {
        t("put_back")
    };
    let put_back = way_back(app, item).map(|message| link(look, label, Some(message)));
    let room = width - look.px(12.0 + 14.0 + 130.0);
    let content = row![
        space().width(look.px(12.0)),
        column![
            one_line(look, &name, 13.0, look.heading, room, true),
            detail(look, &about, room),
        ]
        .spacing(look.px(1.0))
        .width(Length::Fill),
    ]
    .push(put_back)
    .push(space().width(look.px(14.0)))
    .align_y(Vertical::Center);
    let height = side_line_height(look);
    list_line(look, content, height, is_chosen, Message::SideLine(index)).into()
}
