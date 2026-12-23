//! Which folder is behind a growth.

use super::history::Change;
use super::tree::{NodeId, Tree};

/// How many folders are named when no single one explains the growth.
const NAMED: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Culprit {
    /// The deepest folder that took at least 70% of it, and how much it took.
    One(NodeId, u64),
    /// The largest gains, the first being the most.
    Several(Vec<(NodeId, u64)>),
    /// The folder itself: files in it, or folders that are too small to have
    /// been kept.
    NoDetail,
}

/// What a folder took. All of it for a new one: it was not there, or under
/// 100 MiB.
fn gain(tree: &Tree, node: NodeId, change: Option<Change>) -> u64 {
    match change {
        Some(Change::Grown(gain)) => gain,
        Some(Change::Appeared) => tree.node(node).size,
        _ => 0,
    }
}

/// Looks for what made `node` grow. `None` when it did not.
pub fn find(
    tree: &Tree,
    node: NodeId,
    change: impl Fn(NodeId) -> Option<Change>,
) -> Option<Culprit> {
    let whole = gain(tree, node, change(node));
    if whole == 0 {
        return None;
    }
    // A new folder may have held a little less than 100 MiB before: it did not
    // take more than what is around it, as far as anybody knows.
    let gain = |node| match change(node) {
        Some(Change::Appeared) => tree.node(node).size.min(whole),
        change => gain(tree, node, change),
    };
    let gains_in = |folder: NodeId| {
        let folders = tree.children(folder).iter().copied();
        let folders = folders.filter(|child| tree.node(*child).is_folder());
        let mut gains: Vec<_> = folders
            .map(|child| (child, gain(child)))
            .filter(|(_, gain)| *gain > 0)
            .collect();
        gains.sort_by_key(|(_, gain)| std::cmp::Reverse(*gain));
        gains
    };
    let explains = |gain: u64| u128::from(gain) * 10 >= u128::from(whole) * 7;

    let mut deepest = None;
    let mut inside = gains_in(node);
    while let Some((child, gain)) = inside.first().copied().filter(|(_, gain)| explains(*gain)) {
        deepest = Some((child, gain));
        inside = gains_in(child);
    }
    Some(match deepest {
        Some((folder, gain)) => Culprit::One(folder, gain),
        None if inside.is_empty() => Culprit::NoDetail,
        None => {
            inside.truncate(NAMED);
            Culprit::Several(inside)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::history::tests::{MIB, nested};
    use std::collections::HashMap;
    use std::path::Path;

    /// The culprit of `/home/ada` when these folders gained this many MiB.
    fn culprit(gains: &[(&str, u64)]) -> Option<(String, Vec<u64>)> {
        let sizes: Vec<_> = gains.iter().map(|(path, _)| (*path, 1)).collect();
        let tree = nested(&sizes);
        let gains: HashMap<_, _> = gains
            .iter()
            .map(|(path, gain)| {
                let node = tree.find(&Path::new("/home/ada").join(path)).unwrap();
                (node, gain * MIB)
            })
            .collect();
        let found = find(&tree, tree.root(), |node| {
            gains.get(&node).map(|gain| Change::Grown(*gain))
        });
        let name = |node: &NodeId| tree.name(*node).to_string_lossy().into_owned();
        Some(match found? {
            Culprit::One(node, gain) => (name(&node), vec![gain / MIB]),
            Culprit::Several(all) => {
                let names: Vec<_> = all.iter().map(|(node, _)| name(node)).collect();
                (names.join(" "), all.iter().map(|(_, g)| g / MIB).collect())
            }
            Culprit::NoDetail => (String::new(), Vec::new()),
        })
    }

    #[test]
    fn the_deepest_folder_that_explains_most_of_it_is_named() {
        let deep = [
            ("", 100),
            ("a", 95),
            ("a/b", 90),
            ("a/b/c", 71),
            ("a/b/c/d", 69),
            ("e", 5),
        ];
        assert_eq!(culprit(&deep), Some(("c".into(), vec![71])));
    }

    #[test]
    fn without_one_the_three_largest_are_named() {
        let many = [("", 100), ("a", 10), ("b", 40), ("c", 30), ("d", 20)];
        assert_eq!(culprit(&many), Some(("b c d".into(), vec![40, 30, 20])));
        assert_eq!(culprit(&[("", 100)]), Some((String::new(), Vec::new())));
        assert_eq!(culprit(&[("", 0), ("a", 10)]), None);
    }

    #[test]
    fn a_new_folder_did_not_take_more_than_the_one_it_is_in() {
        let tree = nested(&[("a", 660 * MIB)]);
        let a = tree.children(tree.root())[0];
        let found = find(&tree, tree.root(), |node| {
            Some(if node == a {
                Change::Appeared
            } else {
                Change::Grown(550 * MIB)
            })
        });
        assert_eq!(found, Some(Culprit::One(a, 550 * MIB)));
    }

    /// Something was thrown away next to it: it gained more than the whole.
    #[test]
    fn a_loss_beside_it_does_not_hide_the_culprit() {
        let mixed = [("", 10), ("a", 400), ("a/b", 390), ("c", 0)];
        assert_eq!(culprit(&mixed), Some(("b".into(), vec![390])));
    }
}
