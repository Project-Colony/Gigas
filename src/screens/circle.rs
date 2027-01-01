//! The dial of a folder: its parts, the band of its disk, the lines of the lane.

use super::{copies, find, folder_name, past};
use crate::app::copies::Ask;
use crate::app::explorer::{Explorer, Stage};
use crate::app::{App, Message, Screen, Side};
use crate::engine::culprit;
use crate::engine::tree::{Kind, NodeId};
use crate::i18n::{t, t_with};
use crate::ui::dial::{Band, Centre, Dial, Hand, Leader, Mark, Mode, Piece, Target, Told};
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
    dial(app, explorer, look, plan).into()
}

/// The dial of today, as a value: the tests read its names and its lines.
pub fn dial<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    plan: &Plan,
) -> Dial<'a, NodeId, Message> {
    let tree = explorer.tree();
    let folder = explorer.folder();
    let rings = explorer.rings();
    let hidden = rings.hidden as f64 / rings.total.max(1) as f64;
    let is_go = matches!(app.side, Side::Caches(_));
    let can_go = is_go.then(|| explorer.what_can_go());
    let slices = match &can_go {
        Some(lit) => explorer.with_what_can_go(rings.slices, lit),
        None => rings.slices,
    };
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
    let is_asked = matches!(&app.side, Side::Basket(_));
    let mut waiting = app.waiting.nodes();
    // What the pointer carries leaves the same empty place.
    waiting.extend(app.carried.iter().flat_map(|carried| &carried.nodes));
    let waits = |node| {
        waiting.contains(&node) || tree.ancestors(node).any(|above| waiting.contains(&above))
    };
    let is_waiting_page =
        matches!(app.side, Side::Waiting(_) | Side::Bin(_)) && !app.waiting.items().is_empty();
    let read_now = app.read_now(explorer);
    let is_partial = explorer.is_partial();
    let is_read = |node| {
        read_now.contains(&node) || tree.ancestors(node).any(|above| read_now.contains(&above))
    };
    // Files with the same content take the lane while they are told about.
    let is_about_copies = matches!(app.side, Side::Copies(_));
    let (ties, tied) = if is_about_copies {
        copies::ties(app, explorer, &slices)
    } else {
        Default::default()
    };
    let mode = if is_go {
        Mode::Go
    } else if is_about_copies {
        Mode::Copies
    } else if is_waiting_page {
        Mode::Waiting
    } else {
        Mode::Today
    };
    let ticked = explorer.ticked();
    let ticked_in = |node: NodeId| {
        if explorer.is_ticked(node) {
            return tree.node(node).size;
        }
        let inside = ticked
            .iter()
            .filter(|one| tree.ancestors(**one).any(|above| above == node));
        inside.map(|one| tree.node(*one).size).sum()
    };
    // "+62" goes on the part that grew the most, once.
    let gain = |node: NodeId| culprit::gain(explorer.change(node));
    let most = slices
        .iter()
        .enumerate()
        .filter(|(_, slice)| explorer.has_grown(slice.what))
        .filter(|(index, slice)| {
            // A part of the first ring whose growth is written inside it, on what grew.
            slice.ring == 1
                || !slices
                    .iter()
                    .any(|other| other.parent == Some(*index) && explorer.has_grown(other.what))
        })
        .max_by_key(|(_, slice)| gain(slice.what))
        .map(|(index, _)| index);
    // What each part of the second ring gave of its place to what can go in it.
    let given: Vec<Vec<NodeId>> = slices
        .iter()
        .map(|slice| {
            if !is_go || slice.ring != 1 {
                return Vec::new();
            }
            let brothers = slices
                .iter()
                .filter(|other| other.ring == 1 && other.parent == slice.parent);
            brothers
                .map(|other| other.what)
                .filter(|node| tree.ancestors(*node).any(|above| above == slice.what))
                .collect()
        })
        .collect();
    let sum_of = |nodes: &[NodeId], of: &dyn Fn(NodeId) -> u64| -> u64 {
        nodes.iter().map(|node| of(*node)).sum()
    };
    let size_of = |node: NodeId| tree.node(node).size;
    let shown_room = |index: usize| {
        let node = slices[index].what;
        explorer
            .room_of(node)
            .saturating_sub(sum_of(&given[index], &size_of))
    };
    let pieces: Vec<_> = slices
        .iter()
        .enumerate()
        .map(|(index, slice)| {
            let node = slice.what;
            let grown = explorer.has_grown(node);
            let is_chosen = explorer.chosen() == Some(node);
            let hint = match (is_chosen, tree.node(node).is_folder()) {
                (false, _) => t("hint_choose"),
                (true, true) => t("hint_enter"),
                (true, false) => "",
            };
            let apart = explorer.left_out().get(&node);
            let apart = apart.or_else(|| explorer.gone().get(&node));
            let is_gone = tree.node(node).kind == Kind::Gone;
            let given = &given[index];
            let room = apart
                .copied()
                .unwrap_or(tree.node(node).size)
                .saturating_sub(sum_of(given, &size_of));
            let size = wording::amount(room);
            // Marked where it is drawn deepest: not a part whose own parts say it.
            let inside = |holds: &dyn Fn(NodeId) -> bool| {
                slices
                    .iter()
                    .any(|other| other.parent == Some(index) && holds(other.what))
            };
            let can = |node: NodeId| can_go.as_ref().is_some_and(|lit| lit.is_about(tree, node));
            // A part that gave its place keeps the mark only for what it still holds.
            let can_here = can(node)
                && can_go.as_ref().is_none_or(|lit| {
                    given.is_empty()
                        || lit.in_folder(node) > sum_of(given, &|one| lit.in_folder(one))
                });
            let copy = |node: NodeId| {
                if tied.is_empty() {
                    !copies::is_dimmed(explorer, node)
                } else {
                    tied.contains(&node)
                }
            };
            let mark = match mode {
                Mode::Go if can_here && !inside(&can) => Mark::CanGo,
                Mode::Copies if copy(node) && !inside(&copy) => Mark::Copy,
                _ if !waiting.is_empty() && waits(node) => Mark::Waits,
                _ => Mark::None,
            };
            let inside: u64 = slices
                .iter()
                .enumerate()
                .filter(|(_, other)| other.parent == Some(index))
                .map(|(other, _)| shown_room(other))
                .sum();
            let rest = (slice.ring == 0 && !slice.alone)
                .then(|| explorer.room_of(node).saturating_sub(inside))
                .filter(|rest| *rest > 0)
                .map(wording::amount);
            let is_a_unit = slice.ring == 1 && can_go.as_ref().is_some_and(|lit| lit.holds(node));
            let name = if is_a_unit {
                explorer.name_in_what_can_go(node)
            } else {
                explorer.name_of(node)
            };
            // The folder under the part it took the place of: go.png writes the
            // shaders of Steam "Steam", where their kind has no room.
            let top = slice.parent.map(|parent| slices[parent].what);
            let way: Vec<NodeId> = std::iter::once(node)
                .chain(tree.ancestors(node))
                .take_while(|above| is_a_unit && Some(*above) != top)
                .collect();
            // A file without what follows its last dot: "vacances 2024" (bin.png).
            let stem = || {
                let stem = std::path::Path::new(&name).file_stem()?;
                (!tree.node(node).is_folder()).then(|| stem.to_string_lossy().into_owned())
            };
            let short = (way.len().checked_sub(2))
                .map(|below| explorer.name_of(way[below]))
                .or_else(stem)
                .filter(|short| short.chars().count() < name.chars().count());
            let new = if grown {
                (gain(node) as f64 / room.max(1) as f64) as f32
            } else {
                0.0
            };
            Piece {
                hint: match hint {
                    _ if is_asked => "",
                    _ if is_gone => t("hint_gone"),
                    hint => hint,
                },
                grown,
                new,
                plus: (Some(index) == most).then(|| format!("+{}", wording::amount(gain(node)).0)),
                mark,
                ticked: if is_go {
                    let ticked = ticked_in(node).saturating_sub(sum_of(given, &ticked_in));
                    (ticked as f64 / room.max(1) as f64) as f32
                } else {
                    0.0
                },
                hatched: apart.is_some(),
                gone: is_gone,
                dimmed: find::is_dimmed(app, explorer, node),
                reading: is_read(node),
                tied: tied.contains(&node),
                rest,
                short,
                ..Piece::new(slice.clone(), name, size)
            }
        })
        .collect();

    let without = explorer.left_out_in(folder) as u64;
    let has_name = app.finder.as_ref().is_none_or(|finder| {
        let found = finder.found.as_ref();
        found.map_or(!finder.is_empty(), |found| !found.nodes.is_empty())
    });
    let has_leader = popped.is_some() && matches!(app.side, Side::About) && has_name;
    let leader = has_leader
        .then(|| the_leader(app, explorer, look, plan))
        .flatten();
    let up = Some(("up", t("way_up").to_string()));
    let centre = if let Some(finder) = &app.finder {
        find::centre(finder)
    } else if let Some(centre) = copies::centre(explorer).filter(|_| is_about_copies) {
        Centre {
            pill: up.clone(),
            ..centre
        }
    } else if is_go {
        let total = can_go
            .as_ref()
            .map_or(0, |lit| lit.in_folder(explorer.caches_below()));
        let gain = explorer.ticked_gain();
        let (of, of_unit) = wording::amount(total);
        // "0, Gio sur 159" with nothing ticked, not "0, o sur 159"; the unit of the
        // total is said again when the two differ.
        let (amount, unit) = if gain == 0 {
            ("0".to_string(), of_unit)
        } else {
            wording::amount(gain)
        };
        let of = if unit == of_unit {
            of
        } else {
            format!("{of}\u{a0}{of_unit}")
        };
        Centre {
            label: t("dial_ticked").to_string(),
            size: (amount, unit),
            unit: Some(t_with("dial_of", &[("unit", unit), ("total", &of)])),
            pill: up.clone(),
            ..Centre::default()
        }
    } else if is_waiting_page {
        let (amount, unit) = wording::amount(app.waiting.gain);
        let count = wording::count("dial_items", app.waiting.items().len() as u64);
        Centre {
            label: t("dial_waiting").to_string(),
            size: (amount, unit),
            unit: Some(t_with("dial_unit_and", &[("unit", unit), ("more", &count)])),
            pill: up.clone(),
            ..Centre::default()
        }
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
            pill: up,
            ..Centre::default()
        }
    };
    let soon = if is_go { explorer.ticked_gain() } else { 0 };
    Dial {
        look: *look,
        at: plan.circle,
        radius: plan.radius,
        pieces,
        chosen,
        popped,
        centre,
        rest,
        rest_name: t("others").to_string(),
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
        band: band(app, explorer, tree.node(folder).size, soon),
        mode,
        leader,
        to_bin: is_go.then(|| bin_mouth(plan)),
        motion: explorer.motion(),
        searching: false,
        growing: false,
        on_press: Box::new(move |target| match target {
            _ if is_asked => None,
            Target::Centre => Some(Message::Up),
            Target::Part(node) | Target::Inside(node) => Some(Message::Press(node)),
            Target::Rest => Some(Message::ShowSmall),
            Target::Tie(number) => Some(Message::Copies(Ask::Point(number))),
            Target::Hidden => Some(Message::ShowRest),
            Target::Band(_) => None,
        }),
        hand: (!is_asked && !is_partial).then(|| Hand {
            on_drag: Box::new(|node| Message::Carry(vec![node])),
            on_let_go: Message::Drop(false),
            on_menu: Box::new(Message::OpenMenu),
        }),
        held: app.menu.as_ref().map(|menu| menu.node),
        ties,
    }
}

/// The band of the disk that holds the analysis, with `here` for the folder on
/// screen. `None` when the disk or its space is not known.
pub fn band(app: &App, explorer: &Explorer, here: u64, soon: u64) -> Option<Band> {
    let disk = app.disk_holding(&explorer.report().request.root)?;
    let space = disk.space?;
    let size = |bytes: u64| wording::size(bytes);
    let used = space.used.max(here);
    let rest = used - here;
    let (free, unit) = wording::amount(space.free);
    let (total, total_unit) = wording::amount(space.total);
    // "276 Gio libres sur 930": the unit once when both have it.
    let free_words = |free: &str| {
        let total = if unit == total_unit {
            total.clone()
        } else {
            format!("{total}\u{a0}{total_unit}")
        };
        t_with("band_free", &[("free", free), ("total", &total)])
    };
    let free_words = if soon > 0 {
        // "276 Gio libres, bientôt 371": the unit once when both have it.
        let (after, after_unit) = wording::amount(space.free + soon);
        let after = if after_unit == unit {
            after
        } else {
            format!("{after}\u{a0}{after_unit}")
        };
        let free = format!("{free}\u{a0}{unit}");
        t_with("band_soon", &[("free", &free), ("after", &after)])
    } else {
        free_words(&format!("{free}\u{a0}{unit}"))
    };
    let told = |words: String, label: &str, bytes: u64| Told {
        words,
        centre: Centre {
            label: label.to_string(),
            size: wording::amount(bytes),
            ..Centre::default()
        },
    };
    let rest_words = if soon > 0 {
        t("band_rest_alone").to_string()
    } else {
        t_with("band_rest", &[("size", &size(rest))])
    };
    Some(Band {
        total: space.total,
        here,
        used: Some(used),
        soon,
        parts: [
            told(
                t_with("band_here", &[("size", &size(here))]),
                t("band_here_label"),
                here,
            ),
            told(rest_words, t("band_rest_alone"), rest),
            told(free_words, t("band_free_label"), space.free),
        ],
    })
}

/// Where what is ticked falls: the mouth of the bin in its corner.
pub fn bin_mouth(plan: &Plan) -> Point {
    let bin = plan.corners.bin;
    let size = plan.corners.bin_size;
    Point::new(bin.x - 14.0 * size, bin.y + 15.0 * size)
}

/// The leader of the chosen part, whether it grew or not.
fn the_leader(app: &App, explorer: &Explorer, look: &Look, plan: &Plan) -> Option<Leader> {
    let grown = explorer
        .chosen()
        .is_some_and(|chosen| explorer.has_grown(chosen));
    leader(app, explorer, look, plan, grown)
}

/// Where the leader meets the page, with its colour, when the dial draws one: the page
/// draws its mark there, over which the dial cannot draw.
pub fn leader_on_the_page(app: &App, look: &Look, plan: &Plan) -> Option<Leader> {
    let Screen::Ready(explorer) = &app.screen else {
        return None;
    };
    if !plan.circle_fits || explorer.stage != Stage::Circle || explorer.travel().is_some() {
        return None;
    }
    let popped = explorer.popped(&explorer.rings().slices);
    let has_name = app.finder.as_ref().is_none_or(|finder| {
        let found = finder.found.as_ref();
        found.map_or(!finder.is_empty(), |found| !found.nodes.is_empty())
    });
    let has_leader = popped.is_some() && matches!(app.side, Side::About) && has_name;
    has_leader
        .then(|| the_leader(app, explorer, look, plan))
        .flatten()
}

/// Where the leader ends: the edge of the page at the sentence about growth, or the
/// top of the page when it is under the dial. None in a short window, as in the
/// mock-up, and in one column.
pub fn leader(
    app: &App,
    explorer: &Explorer,
    look: &Look,
    plan: &Plan,
    grown: bool,
) -> Option<Leader> {
    use crate::ui::plan::Form;
    match plan.form {
        Form::Wide => {
            let y = super::about::growth_line(app, explorer, look, plan)?;
            Some(Leader {
                to: Point::new(plan.side.x, y),
                under: false,
                grown,
            })
        }
        Form::Stacked => Some(Leader {
            to: Point::new(plan.side.x + plan.side.width * 0.84, plan.side.y),
            under: true,
            grown,
        }),
        Form::Short | Form::Narrow => None,
    }
}
