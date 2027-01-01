//! The name that the user looks for, written in the bar at the top: how many there are
//! and what they take together, in the centre of the circle or above the list.

use crate::app::explorer::{Explorer, Stage};
use crate::app::finder::Finder;
use crate::app::{App, Message, SIDE};
use crate::i18n::{t, t_with};
use crate::screens::page::{self, Type};
use crate::screens::short_path;
use crate::ui::Look;
use crate::ui::controls::{link, one_line, words};
use crate::ui::dial::Centre;
use crate::ui::rows::{Heights, Rows};
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::{column, container, row, space};
use iced::{Element, Length};

/// The centre of the circle meanwhile. The name is written over its first line.
pub fn centre(finder: &Finder) -> Centre {
    let (size, note, hint) = match &finder.found {
        _ if finder.is_empty() => ((String::new(), ""), String::new(), t("hint_close")),
        None => (("…".to_string(), ""), String::new(), ""),
        Some(found) if found.nodes.is_empty() => {
            (("0".to_string(), ""), String::new(), t("hint_close"))
        }
        Some(found) => {
            let count = wording::count("found", found.nodes.len() as u64);
            (wording::amount(found.size), count, t("hint_next"))
        }
    };
    Centre {
        label: String::new(),
        size,
        note,
        hint: hint.to_string(),
        ..Centre::default()
    }
}

/// Above the list, in the place of the name of the folder: what was found. The name
/// is written in the field of the bar at the top.
pub fn above_the_list<'a>(finder: &'a Finder, look: &Look) -> Element<'a, Message> {
    let typed = wording::visible(finder.typed.trim());
    let told = match &finder.found {
        _ if finder.is_empty() => String::new(),
        None => "…".to_string(),
        Some(found) => {
            let count = wording::count("found", found.nodes.len() as u64);
            t_with(
                "found_size",
                &[("count", &count), ("size", &wording::size(found.size))],
            )
        }
    };
    row![
        words(look, typed, 13.0, look.heading).width(Length::FillPortion(2)),
        words(look, told, 12.0, look.muted).width(Length::FillPortion(3)),
        link(look, t("close"), Some(Message::CloseFinder)),
    ]
    .spacing(look.px(12.0))
    .align_y(Vertical::Center)
    .into()
}

/// In the circle, what has the name: a list on the page, each line going to its part.
pub fn results<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    kind: &Type,
    width: f32,
) -> Option<Element<'a, Message>> {
    let finder = app.finder.as_ref()?;
    let found = finder.found.as_ref()?;
    if found.nodes.is_empty() || explorer.stage != Stage::Circle {
        return None;
    }
    let look = *look;
    let kind = *kind;
    let tree = explorer.tree();
    let typed = wording::visible(finder.typed.trim());
    let close = page::small_button(
        &look,
        &kind,
        Some("cross"),
        t("close"),
        Some(Message::CloseFinder),
    );
    let head = row![
        container(page::said(
            &look,
            kind.head,
            t_with("found_for", &[("name", &typed)]),
            true
        ))
        .width(Length::Fill),
        close,
    ]
    .align_y(Vertical::Center)
    .width(width);
    let count = wording::count("found", found.nodes.len() as u64);
    let size = wording::size(found.size);
    let height = look.px(kind.item.2).round();
    let nodes = &found.nodes;
    let rows = Rows {
        id: SIDE,
        heights: Heights::Same(nodes.len(), height),
        offset: app.side_offset,
        view: app.window.height,
        has_head: false,
    };
    let chosen = explorer.chosen();
    let (name_size, detail_size, _) = kind.item;
    let list = rows.view(
        &look,
        |index| {
            let node = nodes[index];
            let path = tree.path(node);
            let place = path
                .parent()
                .map_or_else(String::new, |parent| short_path(app, parent));
            let room = width - look.px(120.0);
            let content = row![
                column![
                    one_line(
                        &look,
                        &explorer.name_of(node),
                        name_size,
                        look.tones.ink,
                        room,
                        true
                    ),
                    one_line(&look, &place, detail_size, look.tones.soft, room, false),
                ]
                .spacing(look.px(2.0))
                .width(Length::Fill),
                words(
                    &look,
                    wording::size(tree.node(node).size),
                    name_size,
                    look.tones.ink
                )
                .font(look.typo.bold),
                space().width(look.px(10.0)),
            ]
            .align_y(Vertical::Center);
            let content = column![page::rule(&look), container(content).center_y(Length::Fill)];
            let is_chosen = chosen == Some(node);
            page::line(
                &look,
                content,
                height,
                is_chosen,
                false,
                0.0,
                Message::GoTo(node),
            )
            .into()
        },
        Message::SideScrolled,
    );
    Some(
        column![
            head,
            space().height(look.px(kind.title * 0.2)),
            page::title_line(&look, &kind, &count, Some(&size), width),
            space().height(look.px(10.0)),
            list,
        ]
        .into(),
    )
}

/// In the place of the explanation, before a name is written and when nothing has it:
/// how to write one, and what is never found.
pub fn instead<'a>(
    app: &App,
    look: &Look,
    kind: &crate::screens::page::Type,
) -> Option<Element<'a, Message>> {
    let finder = app.finder.as_ref()?;
    let (title, text) = if finder.is_empty() {
        (t("find"), t("find_how").to_string())
    } else {
        let found = finder.found.as_ref()?;
        if !found.nodes.is_empty() {
            return None;
        }
        let typed = wording::visible(finder.typed.trim());
        let text = t_with("found_nothing", &[("name", &typed)]);
        (t("found_nothing_title"), text)
    };
    let content = column![
        crate::screens::page::heading(look, kind, title),
        crate::screens::page::said(look, kind.body, text, true),
        crate::screens::page::said(look, kind.note, t("find_limit"), true),
        space().height(look.px(4.0)),
    ]
    .spacing(look.px(10.0));
    Some(content.into())
}

/// Whether a part steps back because it has nothing to do with the name.
pub fn is_dimmed(app: &App, explorer: &Explorer, node: crate::engine::tree::NodeId) -> bool {
    let finder = app.finder.as_ref().filter(|finder| !finder.is_empty());
    finder.is_some_and(|finder| !finder.is_about(explorer, node))
}
