//! What an analysis shows to be locked by its content, before anybody asks. The
//! check before a move looks again.

use super::check::{is_browser_profile, is_restic, is_steam_saves};
use super::refusal::Refusal;
use crate::engine::places::Places;
use crate::engine::protection::Reason;
use crate::engine::scan::{Mark, Scan};
use crate::engine::tree::{NodeId, Tree};
use std::collections::HashMap;

/// The folders that hold a vault, a backup, a browser profile or saved games.
#[derive(Debug, Clone, Default)]
pub struct Kept {
    /// With everything in them.
    whole: HashMap<NodeId, Refusal>,
    /// Because of something below.
    above: HashMap<NodeId, Refusal>,
}

impl Kept {
    pub fn new(scan: &Scan, places: &Places) -> Self {
        let tree = &scan.tree;
        let mut kept = Self::default();
        for (mark, node) in &scan.marks {
            let path = tree.path(*node);
            let (refusal, is_whole) = match mark {
                // Next to a vault, the rest of the folder is free.
                Mark::LilypadVault => (Refusal::Vault(path), false),
                Mark::Snapshots if is_restic(&path) => (Refusal::Backup(path), true),
                Mark::BrowserProfile
                    if path.starts_with(&places.home) && is_browser_profile(&path) =>
                {
                    (Refusal::Browser(path), true)
                }
                Mark::SteamSaves if path.starts_with(&places.home) && is_steam_saves(&path) => {
                    (Refusal::Protected(Reason::Saves), true)
                }
                _ => continue,
            };
            for above in tree.ancestors(*node).chain((!is_whole).then_some(*node)) {
                kept.above.entry(above).or_insert_with(|| refusal.clone());
            }
            if is_whole {
                kept.whole.insert(*node, refusal);
            }
        }
        kept
    }

    /// The folders of which nothing can go.
    pub fn whole(&self) -> impl Iterator<Item = NodeId> {
        self.whole.keys().copied()
    }

    /// Why `node` cannot go.
    pub fn refusal(&self, tree: &Tree, node: NodeId) -> Option<&Refusal> {
        self.above.get(&node).or_else(|| {
            std::iter::once(node)
                .chain(tree.ancestors(node))
                .find_map(|one| self.whole.get(&one))
        })
    }
}
