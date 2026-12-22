//! What Gigas put in the bin, and how to get it back.

use super::{list_line, short_path, side_line_height, side_title};
use crate::app::{App, Message, SIDE};
use crate::engine::bin::{self, Entry};
use crate::i18n::{t, t_with};
use crate::ui::Look;
use crate::ui::controls::{detail, link, one_line, outline, words};
use crate::ui::rows::Rows;
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::{column, container, row, space};
use iced::{Element, Length};

pub fn view<'a>(app: &'a App, look: &Look, width: f32, line: usize) -> Element<'a, Message> {
    let look = *look;
    let list: Element<'a, Message> = if app.bin.is_empty() {
        container(words(&look, t("bin_nothing"), 15.0, look.muted))
            .height(Length::Fill)
            .into()
    } else {
        Rows {
            id: SIDE,
            count: app.bin.len(),
            height: side_line_height(&look),
            offset: app.side_offset,
            view: app.window.height,
        }
        .view(
            &look,
            |index| entry(app, &look, &app.bin[index], width, index, index == line),
            Message::SideScrolled,
        )
    };
    column![
        side_title(&look, t("bin"), width),
        words(&look, t("bin_desc"), 13.0, look.muted),
        list,
        outline(&look, t("open_bin"), Some(Message::OpenBin)),
    ]
    .spacing(look.px(10.0))
    .into()
}

fn entry<'a>(
    app: &App,
    look: &Look,
    entry: &Entry,
    width: f32,
    index: usize,
    is_chosen: bool,
) -> Element<'a, Message> {
    let name = entry
        .original
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let folder = entry
        .original
        .parent()
        .map_or_else(String::new, |folder| short_path(app, folder));
    let about = t_with(
        "bin_entry",
        &[
            ("size", &wording::size(entry.size)),
            ("ago", &wording::ago(entry.date, app.now)),
            ("folder", &folder),
        ],
    );
    let put_back = bin::CAN_PUT_BACK.then(|| {
        link(
            look,
            t("put_back"),
            Some(Message::PutBack(vec![entry.clone()])),
        )
    });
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
