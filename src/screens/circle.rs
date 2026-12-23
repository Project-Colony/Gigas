//! The circle of a folder.

use super::folder_name;
use crate::app::explorer::Explorer;
use crate::app::{App, Message, Side};
use crate::i18n::t;
use crate::ui::circle::{Arc, Centre, Circle, Hand, Leader, Target};
use crate::ui::{Look, Plan};
use crate::wording;
use iced::{Element, Point};

pub fn of_folder<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    plan: &Plan,
) -> Element<'a, Message> {
    let tree = explorer.tree();
    let folder = explorer.folder();
    let (slices, rest_size) = explorer.slices();
    let chosen = slices
        .iter()
        .position(|slice| Some(slice.what) == explorer.chosen());
    let popped = explorer.popped(&slices);
    let rest = Centre {
        label: wording::count("small_parts", explorer.rest(&slices) as u64),
        size: wording::amount(rest_size),
        hint: t("hint_list").to_string(),
    };
    // What can go is lit, the rest of the circle steps back.
    let lit = matches!(app.side, Side::Caches(_)).then(|| explorer.holds_caches());
    let is_asked = matches!(&app.side, Side::Basket(_));
    let mut waiting = app.waiting.nodes();
    // What the pointer carries leaves the same empty place.
    waiting.extend(app.carried.iter().flat_map(|carried| &carried.nodes));
    let waits = |node| {
        waiting.contains(&node) || tree.ancestors(node).any(|above| waiting.contains(&above))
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
            Arc {
                hint: if is_asked { "" } else { hint },
                name: wording::visible(tree.name(slice.what)),
                size: wording::amount(tree.node(slice.what).size),
                grown,
                shade,
                locked: explorer.locked(slice.what).is_some(),
                waits: !waiting.is_empty() && waits(slice.what),
                dimmed: lit.as_ref().is_some_and(|lit| !lit.contains(&slice.what)),
                slice,
            }
        })
        .collect();

    let has_leader = popped.is_some() && matches!(app.side, Side::About) && !plan.narrow;
    let leader = has_leader.then(|| Leader {
        // To the middle of the title and the sentence under it.
        to: Point::new(
            plan.side.x - 14.0 * look.zoom.min(1.5),
            plan.side.y + look.px(42.0),
        ),
        grown: explorer
            .chosen()
            .is_some_and(|chosen| explorer.has_grown(chosen)),
    });
    Circle {
        look: *look,
        at: plan.circle,
        unit: plan.unit,
        arcs,
        chosen,
        popped,
        centre: Centre {
            label: folder_name(app, &tree.path(folder)),
            size: wording::amount(tree.node(folder).size),
            hint: t("hint_up").to_string(),
        },
        rest,
        leader,
        motion: explorer.motion(),
        searching: false,
        on_press: Box::new(move |target| match target {
            _ if is_asked => None,
            Target::Centre => Some(Message::Up),
            Target::Part(node) => Some(Message::Press(node)),
            Target::Rest => Some(Message::Show(crate::app::explorer::Stage::List)),
        }),
        hand: (!is_asked).then(|| Hand {
            on_drag: Box::new(|node| Message::Carry(vec![node])),
            on_let_go: Message::Drop(false),
            on_menu: Box::new(Message::OpenMenu),
        }),
        held: app.menu.as_ref().map(|menu| menu.node),
    }
    .into()
}
