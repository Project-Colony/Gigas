//! The Preferences about time: when a folder is orange, the daily measure, its
//! warnings, and the folders that do not count.

use super::{short_path, start_name};
use crate::app::{App, Message};
use crate::cli::{daily_state, last_run};
use crate::engine::measure::Place;
use crate::engine::schedule::TimerState;
use crate::i18n::{t, t_with};
use crate::preferences::{Daily, Growth};
use crate::ui::Look;
use crate::ui::controls::{bold, link, words};
use crate::wording;
use colony_ui::Typography;
use colony_ui::widgets;
use iced::alignment::Vertical;
use iced::widget::{Column, column, row, space};
use iced::{Element, Length};

pub fn view<'a>(app: &'a App, typo: &Typography, look: &Look) -> Element<'a, Message> {
    widgets::category_heading(typo, t("preferences_cat_time"), t("time_desc"))
        .push(growth(app, typo, look))
        .push(daily(app, typo, look))
        .push(left_out(app, look))
        .spacing(26)
        .into()
}

fn title<'a>(look: &Look, key: &str) -> Element<'a, Message> {
    bold(look, t(key), 14.0, look.heading).into()
}

fn growth<'a>(app: &App, typo: &Typography, look: &Look) -> Element<'a, Message> {
    let growth = app.prefs.growth;
    let sizes = with_own(&Growth::SIZES, growth.minimum).map(|size| (size, wording::size(size)));
    let size = widgets::dropdown(typo, sizes, &growth.minimum, move |minimum| {
        Message::Growth(Growth { minimum, ..growth })
    });
    let percents = with_own(&Growth::PERCENTS, growth.percent);
    let percents =
        percents.map(|percent| (percent, t_with("percent", &[("n", &percent.to_string())])));
    let percent = widgets::dropdown(typo, percents, &growth.percent, move |percent| {
        Message::Growth(Growth { percent, ..growth })
    });
    column![
        title(look, "growth_title"),
        widgets::setting_row(typo, t("growth_size"), t("growth_size_desc"), size),
        widgets::setting_row(typo, t("growth_percent"), t("growth_percent_desc"), percent),
    ]
    .spacing(4)
    .into()
}

/// The usual choices, with the one of the user when it is another.
fn with_own(usual: &[u64], own: u64) -> impl Iterator<Item = u64> + use<> {
    let mut all = usual.to_vec();
    if !all.contains(&own) {
        all.push(own);
        all.sort_unstable();
    }
    all.into_iter()
}

fn daily<'a>(app: &App, typo: &Typography, look: &Look) -> Element<'a, Message> {
    let daily = &app.prefs.daily;
    let is_on = !daily.places.is_empty();
    let toggle = switch(typo, "daily_switch", is_on, Message::SwitchDaily);
    let timer = app.daily.timer.unwrap_or(TimerState::Unsupported);
    if app.daily.timer.is_some() && timer == TimerState::Unsupported {
        let why = words(look, t("daily_unsupported"), 12.0, look.muted);
        return column![title(look, "daily_title"), why].spacing(8).into();
    }
    let mut content = column![title(look, "daily_title"), toggle].spacing(4);
    if !is_on {
        return content.into();
    }

    // Until the system has answered, nothing is known to be wrong.
    let is_broken = app.daily.timer.is_some() && timer != TimerState::Active;
    if is_broken {
        let state = words(
            look,
            daily_state(&app.prefs, timer),
            12.0,
            look.text_in(look.error),
        );
        let repair = link(look, t("daily_repair"), Some(Message::RepairTimer));
        content = content.push(inset(
            row![state, repair].spacing(12).align_y(Vertical::Center),
        ));
    }
    let past = last_run(&app.daily.log, app.now);
    let past = if past.is_empty() {
        vec![t("daily_not_yet").to_string()]
    } else {
        past
    };
    for line in past {
        content = content.push(inset(words(look, line, 12.0, look.muted)));
    }
    content = content.push(space().height(6));
    let remove = |place: &Place| Message::MeasureNoMore(place.clone());
    for place in &daily.places {
        let path = start_name(app, &place.root);
        content = content.push(inset(entry(look, path, "stop", remove(place))));
    }
    let mut others: Vec<_> = [app.place_to_measure(), app.home()]
        .into_iter()
        .flatten()
        .filter(|place| !daily.places.contains(place))
        .collect();
    others.dedup();
    for place in others {
        let label = t_with("daily_also", &[("path", &start_name(app, &place.root))]);
        let add = link(look, label, Some(Message::MeasureToo(place)));
        content = content.push(add);
    }
    content = content.push(space().height(6));
    content = content.push(switch(
        typo,
        "warn_switch",
        daily.warns,
        Message::SwitchWarnings,
    ));
    if daily.warns {
        let sizes = with_own(&Daily::FREE, daily.least_free);
        let sizes = sizes.map(|size| (size, wording::size(size)));
        let limit = widgets::dropdown(typo, sizes, &daily.least_free, Message::LeastFree);
        content = content.push(widgets::setting_row(
            typo,
            t("warn_free"),
            t("warn_free_desc"),
            limit,
        ));
    }
    content.into()
}

/// The switch of the kit on a line of its settings: with a long description, its
/// own line leaves no width for the switch in a narrow window.
fn switch<'a>(typo: &Typography, key: &str, is_on: bool, message: Message) -> Element<'a, Message> {
    let switch = widgets::functional_toggle(typo, "", "", is_on, message);
    let switch = iced::widget::container(switch).width(62);
    widgets::setting_row(typo, t(key), t(&format!("{key}_desc")), switch)
}

/// Aligned with the words of the kit's settings.
fn inset<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    iced::widget::container(content).padding([0, 4]).into()
}

fn entry<'a>(look: &Look, text: String, key: &str, message: Message) -> Element<'a, Message> {
    row![
        words(look, text, 13.0, look.heading).width(Length::Fill),
        link(look, t(key), Some(message)),
    ]
    .align_y(Vertical::Center)
    .into()
}

fn left_out<'a>(app: &App, look: &Look) -> Element<'a, Message> {
    let list = &app.prefs.left_out;
    let lines: Element<'a, Message> = if list.is_empty() {
        words(look, t("left_out_none"), 13.0, look.faint).into()
    } else {
        let lines = list.iter().map(|left_out| {
            let path = short_path(app, &left_out.path);
            let size = wording::size(left_out.size);
            let text = t_with("left_out_entry", &[("path", &path), ("size", &size)]);
            let forget = Message::ForgetLeftOut(left_out.path.clone());
            entry(look, text, "count_again", forget)
        });
        Column::with_children(lines).spacing(6).into()
    };
    column![
        title(look, "left_out_title"),
        words(look, t("left_out_desc"), 12.0, look.muted),
        inset(lines),
    ]
    .spacing(8)
    .into()
}
