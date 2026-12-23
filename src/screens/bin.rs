//! What the bins hold, how to get it back, and what happens when they are
//! emptied in the file manager.

use super::{bin_size, list_line, short_path, side_line_height, side_title};
use crate::app::{App, Message, SIDE};
use crate::desktop::EMPTYING_COMMAND;
use crate::engine::bin::contents::SEES_ALL;
use crate::engine::bin::{self, Binned, Naming};
use crate::i18n::{t, t_with};
use crate::ui::Look;
use crate::ui::controls::{link, one_line, outline, whole_detail, words};
use crate::ui::fit::fit_in;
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
            has_head: false,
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
            let size = wording::size(returned);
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

/// The line under the name, `room` wide. Only a path loses letters in it.
fn about(app: &App, look: &Look, item: &Binned, room: f32) -> String {
    let entry = &item.entry;
    if app.bin.taken.contains(&entry.trashed) {
        let sentences = [t("place_is_taken"), t("place_is_taken_short")];
        return whole_detail(look, sentences, room);
    }
    let size = if item.measured {
        wording::size(entry.size)
    } else {
        "…".to_string()
    };
    let ago = wording::ago(entry.date, app.now);
    let when = [("size", size.as_str()), ("ago", &ago)];
    let Some(folder) = entry.original.parent() else {
        let long = t_with("bin_entry_no_place", &when);
        let short = t("bin_entry_no_place_short");
        return whole_detail(look, [&long, short], room);
    };
    let small = look.px(11.0).round();
    let lines = look.detail_lines;
    let sentence = |folder: &str| t_with("bin_entry", &[when[0], when[1], ("folder", folder)]);
    let folder = short_path(app, folder);
    fit_in(&folder, look.typo.regular, small, room, lines, sentence)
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
    let label = if is_taken {
        t("put_back_beside")
    } else {
        t("put_back")
    };
    let put_back = way_back(app, item).map(|message| link(look, label, Some(message)));
    let button = if put_back.is_some() { 130.0 } else { 0.0 };
    let room = width - look.px(12.0 + 14.0 + button);
    let about = about(app, look, item, room);
    let content = row![
        space().width(look.px(12.0)),
        column![
            one_line(look, &name, 13.0, look.heading, room, true),
            words(look, about, 11.0, look.muted),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::demo;
    use crate::i18n::{Locale, set_locale};
    use iced::Size;

    /// These two say why an item cannot simply come back.
    #[test]
    fn the_sentences_of_the_list_are_never_cut() {
        demo::with_globals(|| {
            let mut app = demo::app();
            let items = demo::binned_by_others();
            let (taken, mut nowhere) = (&items[0], items[3].clone());
            nowhere.entry.size = 1_023 << 20;
            app.bin.taken.insert(taken.entry.trashed.clone());
            for locale in [Locale::Fr, Locale::En] {
                set_locale(locale);
                for window in [Size::new(1160.0, 560.0), Size::new(400.0, 640.0)] {
                    let look = Look::current(window);
                    let width = crate::ui::Plan::new(window, &look, true).side.width;
                    let line = |item, button: f32| {
                        about(&app, &look, item, width - look.px(12.0 + 14.0 + button))
                    };
                    for text in [line(taken, 130.0), line(&nowhere, 0.0)] {
                        let small = look.px(11.0).round();
                        let font = look.typo.regular;
                        let room = width - look.px(26.0);
                        assert_eq!(
                            crate::ui::fit::fit(&text, font, small, room, look.detail_lines),
                            text,
                            "in {window:?}"
                        );
                        assert!(!text.contains('…'), "{text} in {window:?}");
                    }
                }
            }
        });
    }
}
