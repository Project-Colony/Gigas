//! Why the files of a whole disk do not add up to what it uses, one cause after the
//! other, each with what can be done about it.

use super::page::{self, Type};
use super::wording;
use crate::app::explorer::Explorer;
use crate::app::{Message, SIDE};
use crate::engine::btrfs::Allocation;
use crate::engine::rest::Rest;
use crate::i18n::{t, t_with};
use crate::ui::Look;
use crate::ui::controls::{beside_links, bold, command, link, links, scroll, words};
use iced::widget::{Column, column, container, row, space};
use iced::{Element, Length, Padding};

pub fn view<'a>(
    explorer: &Explorer,
    rest: &Rest,
    look: &Look,
    kind: &Type,
    width: f32,
) -> Element<'a, Message> {
    let tree = explorer.tree();
    let found = tree.node(tree.root()).size;
    let used = rest.space.used;
    let sum = |key, size: u64, is_total: bool| {
        let size = words(look, wording::size(size), kind.body, look.tones.ink);
        let color = if is_total {
            look.tones.ink
        } else {
            look.tones.soft
        };
        let line = row![
            words(look, t(key), kind.body, color).width(Length::Fill),
            if is_total {
                size.font(look.typo.bold)
            } else {
                size
            },
        ];
        Element::from(line)
    };
    let difference = if used >= found {
        sum("rest_hidden", used - found, true)
    } else {
        sum("rest_more", found - used, true)
    };
    let sums = column![
        sum("rest_used", used, false),
        sum("rest_found", found, false),
        super::rule(look),
        difference,
    ]
    .spacing(look.px(6.0));

    let causes = causes(explorer, rest, found, look);
    let causes = Column::with_children(causes).spacing(look.px(16.0));
    let content = column![sums, causes].spacing(look.px(20.0));
    let content = container(content).padding(Padding::ZERO.right(look.px(8.0)));
    let used = wording::size(rest.space.used);
    column![
        page::closing(look, kind, t("rest_where"), width),
        page::title_line(look, kind, t("rest_title"), Some(&used), width),
        scroll(look, content).id(SIDE).height(Length::Fill),
    ]
    .spacing(look.px(10.0))
    .into()
}

fn causes<'a>(
    explorer: &Explorer,
    rest: &Rest,
    found: u64,
    look: &Look,
) -> Vec<Element<'a, Message>> {
    let cause = |title: &str, text: String, more: Option<Element<'a, Message>>| {
        let texts = column![
            bold(look, title, 13.0, look.heading),
            words(look, text, 13.0, look.muted)
                .line_height(iced::widget::text::LineHeight::Relative(1.45)),
        ]
        .spacing(look.px(3.0));
        column![beside_links(look, texts)].push(more).into()
    };
    let mut causes = Vec::new();
    let left = rest.found.saturating_sub(found);
    if left > 0 {
        let title = t_with("rest_left", &[("size", &wording::size(left))]);
        let see = link(look, t("see_the_bin"), Some(Message::ShowContents));
        causes.push(cause(&title, t("rest_left_text").into(), Some(see.into())));
    }
    if rest.compressed {
        causes.push(cause(
            t("rest_compressed"),
            t("rest_compressed_text").into(),
            None,
        ));
    }
    let apart = explorer.not_entered().len() + explorer.left_out().len();
    if apart > 0 {
        let see = see_them(look, apart);
        let text = wording::count("rest_apart_text", apart as u64);
        let title = wording::count("rest_apart", apart as u64);
        causes.push(cause(&title, text, Some(see)));
    }
    let closed = explorer.report().scan.unreadable.len();
    if closed > 0 {
        let ways = [
            see_them(look, closed),
            link(look, t("copy_list"), Some(Message::CopyNotRead)).into(),
        ];
        let title = wording::count("closed_folders", closed as u64);
        let text = wording::count("rest_closed_text", closed as u64);
        causes.push(cause(&title, text, Some(links(look, ways))));
    }
    if !rest.held.is_empty() {
        const NAMED: usize = 4;
        let total = rest.held.iter().map(|held| held.size).sum();
        let named = rest.held.iter().take(NAMED);
        let named: Vec<_> = named
            .map(|held| {
                format!(
                    "{} ({})",
                    wording::visible(&held.program),
                    wording::size(held.size)
                )
            })
            .collect();
        let mut named = named.join(", ");
        if rest.held.len() > NAMED {
            let more = (rest.held.len() - NAMED) as u64;
            named = format!("{named} {}", wording::count("and_more", more));
        }
        let title = t_with("rest_held", &[("size", &wording::size(total))]);
        let text = t_with("rest_held_text", &[("programs", &named)]);
        causes.push(cause(&title, text, None));
    }
    if let Some(btrfs) = &rest.btrfs {
        let (text, balance) = blocks(rest, btrfs, look);
        causes.push(cause(t("rest_btrfs"), text, balance));
        if rest.space.used > found {
            let list = format!(
                "sudo btrfs subvolume list {}",
                wording::in_a_command(&rest.root)
            );
            let text = t("rest_snapshots_text").to_string();
            let list = to_copy(look, list);
            causes.push(cause(t("rest_snapshots"), text, Some(list)));
        }
    }
    let text = t(if causes.is_empty() {
        "rest_unknown_alone"
    } else {
        "rest_unknown_text"
    });
    causes.push(cause(t("rest_unknown"), text.to_string(), None));
    causes
}

fn see_them<'a>(look: &Look, count: usize) -> Element<'a, Message> {
    let label = wording::count("rest_see", count as u64);
    link(look, label, Some(Message::ShowNotRead)).into()
}

/// A command under a cause.
fn to_copy<'a>(look: &Look, text: String) -> Element<'a, Message> {
    let line = command(
        look,
        &text,
        t("copy_command"),
        Message::CopyCommand(text.clone()),
    );
    column![space().height(look.px(6.0)), line].into()
}

/// Whether btrfs has room left to give to its blocks, and what to do when it has not.
fn blocks<'a>(
    rest: &Rest,
    btrfs: &Allocation,
    look: &Look,
) -> (String, Option<Element<'a, Message>>) {
    let percent = btrfs.metadata_used * 100 / btrfs.metadata.max(1);
    let (left, percent) = (wording::size(btrfs.left()), percent.to_string());
    let free = wording::size(rest.space.free);
    if !btrfs.is_tight() {
        let numbers = [("left", left.as_str()), ("percent", &percent)];
        return (t_with("rest_btrfs_fine", &numbers), None);
    }
    let numbers = [
        ("left", left.as_str()),
        ("percent", &percent),
        ("free", &free),
    ];
    let why = t_with("rest_btrfs_tight", &numbers);
    // It moves what is in half empty blocks into others.
    let balance = format!(
        "sudo btrfs balance start -dusage=50 {}",
        wording::in_a_command(&rest.root)
    );
    (why, Some(to_copy(look, balance)))
}
