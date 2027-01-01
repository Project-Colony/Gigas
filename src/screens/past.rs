//! A day of the past in the place of today: the circle, the list and what is
//! said next to them. Nothing can be chosen in it: what it shows may be gone.

use super::folder_name;
use crate::app::explorer::{About, Explorer, Stage};
use crate::app::{App, Message, TABLE};
use crate::engine::history::{Past, PastPart};
use crate::engine::tree::NodeId;
use crate::i18n::{t, t_with};
use crate::ui::controls::{link, one_line, words};
use crate::ui::dial::{Band, Centre, Dial, Mode, Piece, Target, Told};
use crate::ui::ring::{self, Part};
use crate::ui::rows::{Heights, Rows, SCROLLBAR};
use crate::ui::{Look, Plan};
use crate::wording;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::{Text, column, container, row, space};
use iced::{Element, Length, Padding};

/// The folder on screen as it was, while a day of the past is shown.
pub fn of(explorer: &Explorer) -> Option<&Past> {
    explorer.travel()?.past.as_ref()
}

pub fn circle<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    past: &'a Past,
    look: &Look,
    plan: &Plan,
) -> Element<'a, Message> {
    // The parts of the two rings, by their number.
    let mut all: Vec<&PastPart> = Vec::new();
    let mut parts = Vec::new();
    for part in &past.parts {
        let what = all.len();
        all.push(part);
        let inside = part.inside.iter().map(|inner| {
            all.push(inner);
            (all.len() - 1, inner.size)
        });
        parts.push(Part {
            what,
            size: part.size,
            inside: inside.collect(),
        });
    }
    let (slices, unknown) = ring::lay_out(parts, past.size, ring::thinnest(plan.unit));
    let chosen = slices.iter().position(|slice| {
        all[slice.what].node.is_some() && all[slice.what].node == explorer.chosen()
    });
    // The largest part of the chosen one comes out, as today.
    let popped = chosen.map(|chosen| {
        let inside = slices.iter().position(|slice| slice.parent == Some(chosen));
        inside.unwrap_or(chosen)
    });
    let pieces: Vec<_> = slices
        .iter()
        .enumerate()
        .map(|(index, slice)| {
            let part = all[slice.what];
            let name = folder_name(app, &part.path);
            // What it held that is too thin to be drawn: "le reste".
            let drawn: u64 = slices
                .iter()
                .filter(|other| other.parent == Some(index))
                .map(|other| all[other.what].size)
                .sum();
            let rest = (slice.ring == 0 && !slice.alone)
                .then_some(part.size.saturating_sub(drawn))
                .filter(|rest| *rest > 0)
                .map(wording::amount);
            Piece {
                hint: if part.node.is_some() {
                    ""
                } else {
                    t("gone_since")
                },
                rest,
                ..Piece::new(slice.clone(), name, wording::amount(part.size))
            }
        })
        .collect();
    // The band of that day: what the folder took then. Nobody knows what was free.
    let total = app
        .disk_holding(&explorer.report().request.root)
        .and_then(|disk| disk.space)
        .map(|space| space.total);
    let band = total.map(|total| {
        let day = wording::on_day(past.date, app.now);
        let words = t_with(
            "band_past",
            &[("day", &day), ("size", &wording::size(past.size))],
        );
        Band {
            total,
            here: past.size,
            used: None,
            soon: 0,
            parts: [
                Told {
                    words,
                    centre: Centre {
                        label: wording::moment(past.date, app.now),
                        size: wording::amount(past.size),
                        ..Centre::default()
                    },
                },
                Told::default(),
                Told {
                    words: t("band_past_unknown").to_string(),
                    ..Told::default()
                },
            ],
        }
    });
    Dial {
        look: *look,
        at: plan.circle,
        radius: plan.radius,
        pieces,
        chosen,
        popped,
        centre: Centre {
            label: wording::moment(past.date, app.now),
            size: wording::amount(past.size),
            hint: t("hint_today").to_string(),
            pill: Some(("undo", t("pill_today").to_string())),
            ..Centre::default()
        },
        rest: Centre {
            label: t("not_recorded").to_string(),
            size: wording::amount(unknown),
            ..Centre::default()
        },
        // As on the mock-up of a past day: what was not kept is named as today.
        rest_name: t("others").to_string(),
        hidden: None,
        is_hidden_chosen: false,
        band,
        mode: Mode::Past,
        // The mock-up of a past day has no line to the page.
        leader: None,
        to_bin: None,
        motion: None,
        searching: false,
        growing: false,
        on_press: Box::new(|target: Target<usize>| {
            (target == Target::Centre).then_some(Message::BackToToday)
        }),
        hand: None,
        held: None,
        ties: Vec::new(),
    }
    .into()
}

/// The same day as a list, with what each folder took then.
pub fn list<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    past: &'a Past,
    look: &Look,
    width: f32,
) -> Element<'a, Message> {
    let look = *look;
    let height = super::list::line_height(app, &look, Stage::List);
    let known: u64 = past.parts.iter().map(|part| part.size).sum();
    let unknown = past.size.saturating_sub(known);
    let columns = move |name: Element<'a, Message>, change: String, size: Text<'a>| {
        let change = words(&look, change, 12.0, look.muted).width(look.px(120.0));
        row![
            container(name).width(Length::Fill),
            change.align_x(Horizontal::Right),
            size.width(look.px(80.0)).align_x(Horizontal::Right),
            space().width(look.px(14.0)),
        ]
        .align_y(Vertical::Center)
    };
    let line =
        move |name: Element<'a, Message>, change: String, size: u64| -> Element<'a, Message> {
            let size = words(&look, wording::size(size), 13.0, look.heading);
            let line = row![space().width(look.px(14.0)), columns(name, change, size)];
            container(line.align_y(Vertical::Center))
                .center_y(height)
                .into()
        };
    let room = (width - look.px(250.0)).max(look.px(60.0));
    let rows = Rows {
        id: TABLE,
        heights: Heights::Same(past.parts.len() + usize::from(unknown > 0), height),
        offset: app.table_offset,
        view: app.window.height,
        has_head: true,
    };
    let lines = rows.view(
        &look,
        move |index| match past.parts.get(index) {
            Some(part) => {
                let name = folder_name(app, &part.path);
                let color = if part.node.is_some() {
                    look.heading
                } else {
                    look.muted
                };
                let name = one_line(&look, &name, 14.0, color, room, true);
                let since = since_then(explorer, part.node, part.size);
                line(name.into(), since, part.size)
            }
            None => {
                let name = words(&look, t("not_recorded"), 13.0, look.muted);
                line(name.into(), String::new(), unknown)
            }
        },
        Message::TableScrolled,
    );
    let day = wording::moment(past.date, app.now);
    let day = words(&look, day, 13.0, look.heading).font(look.typo.bold);
    let back = row![
        link(&look, t("back_to_today"), Some(Message::BackToToday)),
        space().width(look.px(14.0)),
        day,
    ];
    let back = back.align_y(Vertical::Center);
    let total = words(&look, wording::size(past.size), 13.0, look.heading).font(look.typo.bold);
    // The columns have a line of their own where the date leaves them no room.
    let is_narrow = width < look.px(480.0);
    let (above, first): (_, Element<'a, Message>) = if is_narrow {
        (Some(back), space().into())
    } else {
        (None, back.into())
    };
    let head = columns(first, t("since_then").to_string(), total);
    let head = container(head).padding(Padding::ZERO.right(SCROLLBAR));
    column![]
        .push(above)
        .push(head)
        .push(container(lines).height(Length::Fill))
        .spacing(look.px(6.0))
        .into()
}

/// What happened to a part after that day, in a few words.
fn since_then(explorer: &Explorer, node: Option<NodeId>, then: u64) -> String {
    let Some(node) = node else {
        return t("gone_since").to_string();
    };
    if explorer.left_out().contains_key(&node) {
        return t("not_counted").to_string();
    }
    let now = explorer.tree().node(node).size;
    let sign = match now.cmp(&then) {
        std::cmp::Ordering::Greater => '+',
        std::cmp::Ordering::Less => '-',
        std::cmp::Ordering::Equal => return String::new(),
    };
    format!("{sign}{}", wording::size(now.abs_diff(then)))
}

/// What the chosen folder took at the analysis `column`, and how that compares with
/// today.
pub fn sentences(
    app: &App,
    explorer: &Explorer,
    about: &About,
    column: usize,
) -> (String, Option<String>) {
    let point = about.points.iter().find(|point| point.column == column);
    let Some(point) = point else {
        let date = explorer.report().history.columns()[column].date;
        let day = wording::on_day(date, app.now);
        return (t_with("past_unknown", &[("day", &day)]), None);
    };
    let size = wording::size(point.size);
    let day = wording::on_day(point.date, app.now);
    let took = t_with("past_took", &[("size", &size), ("day", &day)]);
    let now = explorer.tree().node(about.node).size;
    let difference = wording::size(now.abs_diff(point.size));
    let key = match now.cmp(&point.size) {
        std::cmp::Ordering::Greater => "past_less",
        std::cmp::Ordering::Less => "past_more",
        std::cmp::Ordering::Equal => "past_same",
    };
    (took, Some(t_with(key, &[("size", &difference)])))
}
