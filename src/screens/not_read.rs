//! What is missing from the total: other disks and subvolumes, which are read
//! only when asked, the folders that the user left out, and those that could not
//! be opened.

use super::page::{self, Command, Foot, Type};
use super::short_path;
use crate::app::explorer::Explorer;
use crate::app::{App, Message, SIDE};
use crate::engine::tree::{Kind, NodeId};
use crate::i18n::t;
use crate::ui::controls::one_line;
use crate::ui::rows::{Heights, Rows};
use crate::ui::{Look, icons};
use crate::wording;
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
    kind: &Type,
    width: f32,
    line: usize,
) -> (Element<'a, Message>, Foot) {
    let others = others(explorer);
    let closed: Vec<_> = explorer.report().scan.unreadable.iter().collect();
    let height = look.px(kind.item.2).round();
    let rows = Rows {
        id: SIDE,
        heights: Heights::Same(others.len() + closed.len(), height),
        offset: app.side_offset,
        view: app.window.height,
        has_head: false,
    };
    let look = *look;
    let kind = *kind;
    let (name_size, detail_size, _) = kind.item;
    let text = |path: &std::path::Path, why: &str, room: f32| {
        let path = short_path(app, path);
        column![
            one_line(&look, &path, name_size, look.tones.ink, room, true),
            one_line(&look, why, detail_size, look.tones.soft, room, false),
        ]
        .spacing(look.px(2.0))
        .width(Length::Fill)
    };
    let list = rows.view(
        &look,
        |index| {
            let icon = look.px(name_size * 1.35).round();
            let content = if let Some(node) = others.get(index) {
                let why = match explorer.tree().node(*node).kind {
                    Kind::Subvolume => t("subvolume"),
                    Kind::LeftOut => t("left_out_fact"),
                    _ => t("other_disk"),
                };
                let is_own = explorer.left_out().contains_key(node);
                let (label, icon_of) = if is_own {
                    (t("count_again"), "count")
                } else {
                    (t("read_too"), "open")
                };
                let read_too = page::small_button(
                    &look,
                    &kind,
                    Some(icon_of),
                    label,
                    way_back(explorer, index),
                );
                let room = width - look.px(190.0) - icon;
                row![
                    icons::view("folder", icon, look.px(1.6), look.tones.soft),
                    space().width(look.px(14.0)),
                    text(&explorer.tree().path(*node), why, room),
                    read_too,
                ]
            } else {
                let (path, why) = closed[index - others.len()];
                row![
                    icons::view("warn", icon, look.px(1.6), look.tones.growth),
                    space().width(look.px(14.0)),
                    text(path, &why.message(), width - look.px(30.0) - icon),
                ]
            };
            let content = column![
                page::rule(&look),
                iced::widget::container(content.align_y(Vertical::Center)).center_y(Length::Fill)
            ];
            page::line(
                &look,
                content,
                height,
                index == line,
                false,
                0.0,
                Message::SideLine(index),
            )
            .into()
        },
        Message::SideScrolled,
    );
    let count = (others.len() + closed.len()) as u64;
    let head = column![
        page::closing(
            &look,
            &kind,
            &super::in_place(app, &explorer.report().request.root),
            width
        ),
        space().height(look.px(kind.title * 0.2)),
        page::title_line(
            &look,
            &kind,
            t("not_read_title"),
            Some(&wording::number(count)),
            width
        ),
        space().height(look.px(6.0)),
        page::said(&look, kind.body, t("not_read_desc"), true),
        space().height(look.px(10.0)),
    ];
    let foot = if closed.is_empty() {
        Foot::default()
    } else {
        Foot::of(vec![Command::second(
            t("copy_list"),
            Some("files"),
            Message::CopyNotRead,
        )])
    };
    (column![head, list].into(), foot)
}
