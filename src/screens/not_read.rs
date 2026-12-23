//! What is missing from the total: other disks and subvolumes, which are read
//! only when asked, the folders that the user left out, and those that could not
//! be opened.

use super::{list_line, short_path, side_line_height, side_title};
use crate::app::explorer::Explorer;
use crate::app::{App, Message, SIDE};
use crate::engine::tree::{Kind, NodeId};
use crate::i18n::t;
use crate::ui::Look;
use crate::ui::controls::{detail, link, one_line, words};
use crate::ui::rows::{Heights, Rows};
use iced::alignment::Vertical;
use iced::widget::{column, row, space};
use iced::{Element, Length};

pub fn count(explorer: &Explorer) -> usize {
    can_count(explorer) + explorer.report().scan.unreadable.len()
}

fn can_count(explorer: &Explorer) -> usize {
    explorer.not_entered().len() + explorer.left_out().len()
}

/// Those that one press reads: the other disks, then what was left out.
fn others(explorer: &Explorer) -> Vec<NodeId> {
    let mut left_out: Vec<_> = explorer.left_out().keys().copied().collect();
    left_out.sort_by_key(|node| explorer.tree().path(*node));
    let others = explorer.not_entered().iter().copied();
    others.chain(left_out).collect()
}

/// What counts the line `index` again, when it can.
pub fn way_back(explorer: &Explorer, index: usize) -> Option<Message> {
    let node = others(explorer).get(index).copied()?;
    Some(if explorer.left_out().contains_key(&node) {
        Message::CountAgain(explorer.tree().path(node))
    } else {
        Message::ReadToo(node)
    })
}

pub fn view<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    width: f32,
    line: usize,
) -> Element<'a, Message> {
    let others = others(explorer);
    let closed: Vec<_> = explorer.report().scan.unreadable.iter().collect();
    let height = side_line_height(look);
    let rows = Rows {
        id: SIDE,
        heights: Heights::Same(others.len() + closed.len(), height),
        offset: app.side_offset,
        view: app.window.height,
        has_head: false,
    };
    let look = *look;
    let text = |path: &std::path::Path, why: &str, room: f32| {
        let path = short_path(app, path);
        column![
            one_line(&look, &path, 13.0, look.heading, room, false),
            detail(&look, why, room),
        ]
        .spacing(look.px(1.0))
        .width(Length::Fill)
    };
    let list = rows.view(
        &look,
        |index| {
            let margin = space().width(look.px(12.0));
            let content = if let Some(node) = others.get(index) {
                let why = match explorer.tree().node(*node).kind {
                    Kind::Subvolume => t("subvolume"),
                    Kind::LeftOut => t("left_out_fact"),
                    _ => t("other_disk"),
                };
                let is_own = explorer.left_out().contains_key(node);
                let label = t(if is_own { "count_again" } else { "read_too" });
                let read_too = link(&look, label, way_back(explorer, index));
                let room = width - look.px(150.0);
                row![
                    margin,
                    text(&explorer.tree().path(*node), why, room),
                    read_too,
                    space().width(look.px(14.0)),
                ]
            } else {
                let (path, why) = closed[index - others.len()];
                row![margin, text(path, &why.message(), width - look.px(30.0))]
            };
            let content = content.align_y(Vertical::Center);
            list_line(
                &look,
                content,
                height,
                index == line,
                Message::SideLine(index),
            )
            .into()
        },
        Message::SideScrolled,
    );
    let copy = (!closed.is_empty()).then(|| {
        let copy = link(&look, t("copy_list"), Some(Message::CopyNotRead));
        iced::widget::container(copy).padding(iced::Padding::ZERO.left(look.px(9.0)))
    });
    column![
        side_title(&look, t("not_read_title"), width),
        words(&look, t("not_read_desc"), 13.0, look.muted),
        list,
    ]
    .push(copy)
    .spacing(look.px(10.0))
    .into()
}
