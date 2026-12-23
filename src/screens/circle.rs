//! The circle of a folder.

use super::{copies, find, folder_name, past};
use crate::app::copies::Ask;
use crate::app::explorer::Explorer;
use crate::app::{App, Message, Side};
use crate::engine::bin::Refusal;
use crate::engine::tree::Kind;
use crate::i18n::t;
use crate::ui::circle::{Arc, Centre, Circle, Hand, Leader, Sign, Target};
use crate::ui::{Look, Plan};
use crate::wording;
use iced::{Element, Point};

pub fn of_folder<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    plan: &Plan,
) -> Element<'a, Message> {
    if let Some(past) = past::of(explorer) {
        return past::circle(app, explorer, past, look, plan);
    }
    let tree = explorer.tree();
    let folder = explorer.folder();
    let rings = explorer.rings();
    let hidden = rings.hidden as f64 / rings.total.max(1) as f64;
    let slices = rings.slices;
    let chosen = slices
        .iter()
        .position(|slice| Some(slice.what) == explorer.chosen());
    let popped = explorer.popped(&slices);
    let rest = Centre {
        label: wording::count("small_parts", explorer.small_count(&slices) as u64),
        size: wording::amount(rings.small),
        hint: t("hint_list").to_string(),
        ..Centre::default()
    };
    // What can go is lit, the rest of the circle steps back.
    let lit = matches!(app.side, Side::Caches(_)).then(|| explorer.what_can_go());
    let is_asked = matches!(&app.side, Side::Basket(_));
    let mut waiting = app.waiting.nodes();
    // What the pointer carries leaves the same empty place.
    waiting.extend(app.carried.iter().flat_map(|carried| &carried.nodes));
    let waits = |node| {
        waiting.contains(&node) || tree.ancestors(node).any(|above| waiting.contains(&above))
    };
    let read_now = app.read_now(explorer);
    let is_partial = explorer.is_partial();
    let is_read = |node| {
        read_now.contains(&node) || tree.ancestors(node).any(|above| read_now.contains(&above))
    };
    // Files with the same content take the circle while they are told about.
    let is_about_copies = matches!(app.side, Side::Copies(_));
    let (ties, tied) = if is_about_copies {
        copies::ties(app, explorer, &slices)
    } else {
        Default::default()
    };
    let mut calm = 0;
    let arcs: Vec<_> = slices
        .into_iter()
        .map(|slice| {
            let grown = explorer.has_grown(slice.what);
            let shade = calm;
            calm += usize::from(slice.ring == 0 && !grown);
            let is_chosen = explorer.chosen() == Some(slice.what);
            let hint = match (is_chosen, tree.node(slice.what).is_folder()) {
                (false, _) => t("hint_choose"),
                (true, true) => t("hint_enter"),
                (true, false) => "",
            };
            let node = slice.what;
            let apart = explorer.left_out().get(&node);
            let apart = apart.or_else(|| explorer.gone().get(&node));
            let is_gone = tree.node(node).kind == Kind::Gone;
            let size = wording::amount(apart.copied().unwrap_or(tree.node(node).size));
            // A folder whose content can go only says so when it is the one in question.
            let is_meant = is_chosen
                || app
                    .carried
                    .iter()
                    .any(|carried| carried.nodes.contains(&node));
            let is_locked = || {
                let refusal = explorer.locked(node);
                let shows = |refusal: Refusal| is_meant || !refusal.spares_the_content();
                apart.is_none() && !is_partial && refusal.is_some_and(shows)
            };
            let is_out = lit.as_ref().is_some_and(|lit| !lit.is_about(tree, node));
            Arc {
                hint: match hint {
                    _ if is_asked => "",
                    _ if is_gone => t("hint_gone"),
                    hint => hint,
                },
                grown,
                shade,
                hatched: apart.is_some(),
                gone: is_gone,
                signs: [
                    is_locked().then_some(Sign::Lock),
                    explorer.has_changed(node).then_some(Sign::Changed),
                ]
                .into_iter()
                .flatten()
                .collect(),
                waits: !waiting.is_empty() && waits(node),
                dimmed: is_out
                    || find::is_dimmed(app, explorer, node)
                    || is_about_copies && copies::is_dimmed(explorer, node),
                striped: lit.as_ref().is_some_and(|lit| lit.is_most_of(tree, node)),
                reading: is_read(node),
                tied: tied.contains(&node),
                ..Arc::new(slice, explorer.name_of(node), size)
            }
        })
        .collect();

    let without = explorer.left_out_in(folder) as u64;
    let has_name = app.finder.as_ref().is_none_or(|finder| {
        let found = finder.found.as_ref();
        found.map_or(!finder.is_empty(), |found| !found.nodes.is_empty())
    });
    let has_leader =
        popped.is_some() && matches!(app.side, Side::About) && !plan.narrow && has_name;
    let grown = explorer
        .chosen()
        .is_some_and(|chosen| explorer.has_grown(chosen));
    let leader = has_leader.then(|| leader(look, plan, grown));
    Circle {
        look: *look,
        at: plan.circle,
        unit: plan.unit,
        arcs,
        chosen,
        popped,
        centre: if let Some(finder) = &app.finder {
            find::centre(finder)
        } else if let Some(centre) = copies::centre(explorer).filter(|_| is_about_copies) {
            centre
        } else {
            Centre {
                label: folder_name(app, &tree.path(folder)),
                size: wording::amount(tree.node(folder).size),
                note: match without {
                    _ if is_partial => t("incomplete").to_string(),
                    0 => String::new(),
                    count => wording::count("without_folders", count),
                },
                hint: t("hint_up").to_string(),
            }
        },
        rest,
        hidden: (hidden > 0.0).then(|| {
            let centre = Centre {
                label: t("rest_hidden").to_string(),
                size: wording::amount(rings.hidden),
                hint: t("hint_why").to_string(),
                ..Centre::default()
            };
            let angle = hidden as f32 * std::f32::consts::TAU;
            (angle, t("rest_name"), centre)
        }),
        is_hidden_chosen: matches!(app.side, Side::Rest),
        is_rest_unknown: false,
        leader,
        motion: explorer.motion(),
        searching: false,
        growing: false,
        on_press: Box::new(move |target| match target {
            _ if is_asked => None,
            Target::Centre => Some(Message::Up),
            Target::Part(node) => Some(Message::Press(node)),
            Target::Rest => Some(Message::ShowSmall),
            Target::Tie(number) => Some(Message::Copies(Ask::Point(number))),
            Target::Hidden => Some(Message::ShowRest),
        }),
        hand: (!is_asked && !is_partial).then(|| Hand {
            on_drag: Box::new(|node| Message::Carry(vec![node])),
            on_let_go: Message::Drop(false),
            on_menu: Box::new(Message::OpenMenu),
        }),
        held: app.menu.as_ref().map(|menu| menu.node),
        ties,
    }
    .into()
}

/// The line to the middle of the title and the sentence under it.
pub fn leader(look: &Look, plan: &Plan, grown: bool) -> Leader {
    Leader {
        to: Point::new(
            plan.side.x - 14.0 * look.zoom.min(1.5),
            plan.side.y + look.px(42.0),
        ),
        grown,
    }
}
