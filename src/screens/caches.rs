//! What can go below the chosen part: the known caches, grouped by kind, with
//! what happens once they are gone. Nothing is ticked in advance.

use super::list::foot;
use super::{list_line, short_path, side_line_height, side_title};
use crate::app::explorer::{CacheLine, Explorer};
use crate::app::{App, Message, SIDE};
use crate::engine::caches::Rule;
use crate::engine::tree::NodeId;
use crate::i18n::{t, t_with};
use crate::ui::Look;
use crate::ui::controls::{Tick, detail, one_line, tick, words};
use crate::ui::rows::Rows;
use crate::wording;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::{column, row, space};
use iced::{Element, Length};

pub fn view<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    width: f32,
    line: usize,
) -> Element<'a, Message> {
    let lines = explorer.cache_lines();
    let ticked = explorer.ticked();
    let gain = explorer.ticked_gain();
    let rows = Rows {
        id: SIDE,
        count: lines.len(),
        height: side_line_height(look),
        offset: app.side_offset,
        view: app.window.height,
    };
    let look = *look;
    let list: Element<'a, Message> = if lines.is_empty() {
        iced::widget::container(words(&look, t("no_cache"), 15.0, look.muted))
            .height(Length::Fill)
            .into()
    } else {
        rows.view(
            &look,
            |index| match &lines[index] {
                CacheLine::Group { rule, size, nodes } => {
                    group(explorer, &look, *rule, *size, nodes, width, (index, line))
                }
                CacheLine::Folder(node) => {
                    folder(app, explorer, &look, *node, width, (index, line))
                }
            },
            Message::SideScrolled,
        )
    };
    let (kept, kept_size) = explorer.protected_caches();
    let kept = (kept > 0).then(|| {
        let count = wording::count("caches_kept", kept as u64);
        let size = wording::size(kept_size);
        let text = t_with("caches_kept_size", &[("count", &count), ("size", &size)]);
        words(&look, text, 12.0, look.faint)
    });
    column![
        side_title(&look, t("what_can_go"), width),
        words(&look, t("nothing_ticked_first"), 13.0, look.muted),
        list,
    ]
    .push(kept)
    .push(foot(&look, ticked.len(), gain))
    .spacing(look.px(10.0))
    .into()
}

/// The room of the name: the tick, the size and the margins are taken off.
fn room(look: &Look, width: f32) -> f32 {
    (width - look.px(32.0 + 84.0 + 26.0)).max(look.px(60.0))
}

fn group<'a>(
    explorer: &Explorer,
    look: &Look,
    rule: Rule,
    size: u64,
    nodes: &[NodeId],
    width: f32,
    (index, chosen): (usize, usize),
) -> Element<'a, Message> {
    let count = nodes
        .iter()
        .filter(|node| explorer.ticked().contains(node))
        .count();
    let state = match count {
        0 => Tick::No,
        all if all == nodes.len() => Tick::Yes,
        _ => Tick::Some,
    };
    let message = Message::TickAll(nodes.to_vec());
    let room = width - look.px(32.0 + 26.0);
    let line = row![
        tick(look, state, message.clone()),
        column![
            row![
                one_line(
                    look,
                    t(rule.name_key()),
                    14.0,
                    look.heading,
                    room - look.px(84.0),
                    true
                )
                .width(Length::Fill),
                words(look, wording::size(size), 14.0, look.heading).font(look.typo.bold),
            ],
            detail(look, t(rule.consequence_key()), room),
        ]
        .spacing(look.px(1.0))
        .width(Length::Fill),
        space().width(look.px(14.0)),
    ]
    .align_y(Vertical::Center);
    list_line(look, line, side_line_height(look), index == chosen, message).into()
}

fn folder<'a>(
    app: &App,
    explorer: &Explorer,
    look: &Look,
    node: NodeId,
    width: f32,
    (index, chosen): (usize, usize),
) -> Element<'a, Message> {
    let tree = explorer.tree();
    let is_ticked = explorer.ticked().contains(&node);
    let state = if is_ticked { Tick::Yes } else { Tick::No };
    let indent = look.px(18.0);
    let room = room(look, width) - indent;
    let path = short_path(app, &tree.path(node));
    let ago = wording::ago(explorer.modified(node), app.now);
    let line = row![
        space().width(indent),
        tick(look, state, Message::Tick(node)),
        column![
            one_line(look, &path, 13.0, look.heading, room, false),
            detail(look, &t_with("changed_short", &[("ago", &ago)]), room),
        ]
        .spacing(look.px(1.0))
        .width(Length::Fill),
        words(
            look,
            wording::size(tree.node(node).size),
            13.0,
            look.heading
        )
        .width(look.px(84.0))
        .align_x(Horizontal::Right),
        space().width(look.px(14.0)),
    ]
    .align_y(Vertical::Center);
    let message = Message::Tick(node);
    list_line(look, line, side_line_height(look), index == chosen, message).into()
}
