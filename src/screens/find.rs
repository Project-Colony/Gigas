//! The name that the user looks for, written in the bar at the top: how many there are
//! and what they take together, in the centre of the circle or above the list.

use crate::app::explorer::Explorer;
use crate::app::finder::Finder;
use crate::app::{App, Message};
use crate::i18n::{t, t_with};
use crate::ui::Look;
use crate::ui::controls::{link, words};
use crate::ui::dial::Centre;
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::{column, row, space};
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

/// In the place of the explanation, before a name is written and when nothing has it:
/// how to write one, and what is never found.
pub fn instead<'a>(app: &App, look: &Look) -> Option<Element<'a, Message>> {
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
        crate::ui::controls::bold(look, title, 26.0, look.heading),
        words(look, text, 15.0, look.muted)
            .line_height(iced::widget::text::LineHeight::Relative(1.5)),
        words(look, t("find_limit"), 12.0, look.faint),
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
