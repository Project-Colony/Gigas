//! What waits next to the bin: the list to look at before anything moves.

use super::{bin_size, list_line, short_path, side_line_height, side_title};
use crate::app::waiting::Item;
use crate::app::{App, Message, SIDE};
use crate::i18n::{t, t_with};
use crate::ui::Look;
use crate::ui::controls::{cross, detail, link, links, one_line, pill, words};
use crate::ui::fit::fit_in;
use crate::ui::rows::{Heights, Rows};
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::{column, row, space};
use iced::{Element, Length};

pub fn view<'a>(app: &'a App, look: &Look, width: f32, line: usize) -> Element<'a, Message> {
    let look = *look;
    let items = app.waiting.items();
    let list = Rows {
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
    );
    let count = items.len() as u64;
    let gain = t_with(
        "waiting_gain",
        &[
            ("count", &wording::count("items", count)),
            ("size", &wording::size(app.waiting.gain)),
        ],
    );
    let ask = pill(
        &look,
        &wording::count("ask_to_move", count),
        Some(Message::AskToMove),
    );
    let see = if app.bin.items.is_empty() {
        t("see_the_bin").to_string()
    } else {
        t_with("see_bin", &[("size", &wording::size(bin_size(app)))])
    };
    let others = [
        link(&look, t("take_all_out"), Some(Message::TakeAllOut)).into(),
        link(&look, see, Some(Message::ShowContents)).into(),
    ];
    column![
        side_title(&look, t("waiting_title"), width),
        words(&look, t("waiting_desc"), 13.0, look.muted),
        list,
        words(&look, gain, 13.0, look.heading),
        ask,
        links(&look, others),
    ]
    .spacing(look.px(10.0))
    .into()
}

fn entry<'a>(
    app: &App,
    look: &Look,
    item: &Item,
    width: f32,
    index: usize,
    is_chosen: bool,
) -> Element<'a, Message> {
    let path = &item.candidate.path;
    let about = t_with(
        "size_and_files",
        &[
            ("size", &wording::size(item.candidate.size)),
            (
                "files",
                &wording::count("files", u64::from(item.candidate.files)),
            ),
        ],
    );
    let room = width - look.px(12.0 + 14.0 + 40.0);
    let about = match &item.candidate.copy_of {
        Some(original) => {
            let size = wording::size(item.candidate.size);
            let path = short_path(app, &original.path);
            let letters = look.px(11.0).round();
            let lines = look.detail_lines;
            fit_in(&path, look.typo.regular, letters, room, lines, |path| {
                t_with("size_and_original", &[("size", &size), ("path", path)])
            })
        }
        None => about,
    };
    let content = row![
        space().width(look.px(12.0)),
        column![
            one_line(look, &short_path(app, path), 13.0, look.heading, room, true),
            detail(look, &about, room),
        ]
        .spacing(look.px(1.0))
        .width(Length::Fill),
        cross(look, Message::TakeOut(path.clone())),
        space().width(look.px(8.0)),
    ]
    .align_y(Vertical::Center);
    let height = side_line_height(look);
    list_line(look, content, height, is_chosen, Message::SideLine(index)).into()
}
