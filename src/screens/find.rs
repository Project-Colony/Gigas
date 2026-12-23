//! The name that the user looks for: written in the centre of the circle, or above
//! the list, with how many there are and what they take together.

use crate::app::explorer::{Explorer, Step};
use crate::app::finder::{FIELD, Finder};
use crate::app::{App, Message};
use crate::i18n::{t, t_with};
use crate::ui::circle::Centre;
use crate::ui::controls::{field, link, words};
use crate::ui::look::mix;
use crate::ui::{Look, Plan, ring};
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::{column, container, pin, row, space, text_input};
use iced::{Element, Length, border};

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
    }
}

/// The field, over the first line of the centre. The circle is drawn below it.
pub fn in_the_centre<'a>(finder: &'a Finder, look: &Look, plan: &Plan) -> Element<'a, Message> {
    let unit = plan.unit;
    let radius = ring::CENTRE * unit;
    let scale = look.typo.scale.min(unit * 1.3);
    let height = 28.0 * scale;
    // Where the name of the folder is, a little lower than in the design.
    let down = 45.0 * scale;
    let half = (radius * radius - (down + height / 2.0).powi(2))
        .max(0.0)
        .sqrt();
    let width = (2.0 * half - 6.0 * unit).max(80.0 * unit);
    let look = *look;
    let field = text_input(t("find_name"), &finder.typed)
        .id(FIELD)
        .on_input(Message::TypeToFind)
        .on_submit(Message::FindNext(Step::Next))
        .size((13.0 * scale).round())
        .font(look.typo.regular)
        .align_x(iced::alignment::Horizontal::Center)
        .padding([4.0 * scale, 6.0 * scale])
        .style(move |_theme, status| {
            let is_focused = matches!(status, text_input::Status::Focused { .. });
            text_input::Style {
                background: mix(look.surface, look.accent, 0.1).into(),
                border: border::rounded(7.0 * scale)
                    .color(if is_focused { look.accent } else { look.line })
                    .width(if is_focused { 1.5 } else { 1.0 }),
                icon: look.muted,
                placeholder: look.on_card(look.faint),
                value: look.on(look.surface),
                selection: mix(look.surface, look.accent, 0.4),
            }
        });
    let field = container(field).width(width).center_y(height);
    pin(field)
        .x(plan.circle.x - width / 2.0)
        .y(plan.circle.y - down - height / 2.0)
        .into()
}

/// Above the list, in the place of the name of the folder.
pub fn above_the_list<'a>(finder: &'a Finder, look: &Look) -> Element<'a, Message> {
    let field = field(look, t("find_name"), &finder.typed, Message::TypeToFind)
        .id(FIELD)
        .on_submit(Message::FindNext(Step::Next));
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
        container(field).width(Length::FillPortion(3)),
        words(look, told, 12.0, look.muted).width(Length::FillPortion(2)),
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
