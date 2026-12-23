//! Finds the files and folders that have a name. Capitals and accents do not
//! matter; `*` and `?` stand for letters. Only what the analysis named is there:
//! small files are counted without a name.

use super::analysis::Report;
use super::background;
use super::tree::{Kind, NodeId, Tree};
use crate::wording;
use iced::futures::Stream;
use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::HashSet;
use std::ffi::OsStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What is looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    letters: Vec<char>,
    /// With a star or a question mark, it is about the whole name.
    is_whole: bool,
}

impl Pattern {
    /// `None` when there is nothing to look for.
    pub fn new(typed: &str) -> Option<Self> {
        let typed = typed.trim();
        if typed.is_empty() {
            return None;
        }
        Some(Self {
            letters: fold(typed).chars().collect(),
            is_whole: typed.contains(['*', '?']),
        })
    }

    pub fn fits(&self, name: &str) -> bool {
        let name: Vec<char> = fold(name).chars().collect();
        if self.is_whole {
            fits_whole(&self.letters, &name)
        } else {
            name.windows(self.letters.len())
                .any(|part| part == self.letters)
        }
    }
}

/// Without capitals and accents.
fn fold(name: &str) -> Cow<'_, str> {
    if name.is_ascii() {
        if name.bytes().any(|letter| letter.is_ascii_uppercase()) {
            Cow::Owned(name.to_ascii_lowercase())
        } else {
            Cow::Borrowed(name)
        }
    } else {
        Cow::Owned(wording::without_accents(name))
    }
}

/// Goes back to the last star when a letter does not fit: each pair is looked at
/// a limited number of times, whatever the pattern.
fn fits_whole(pattern: &[char], name: &[char]) -> bool {
    let (mut at, mut read) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while read < name.len() {
        match pattern.get(at) {
            Some('*') => {
                star = Some((at, read));
                at += 1;
            }
            Some(letter) if *letter == '?' || *letter == name[read] => {
                at += 1;
                read += 1;
            }
            _ => match &mut star {
                Some((place, taken)) => {
                    *taken += 1;
                    at = *place + 1;
                    read = *taken;
                }
                None => return false,
            },
        }
    }
    pattern[at..].iter().all(|letter| *letter == '*')
}

/// What has the name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// Largest first.
    pub nodes: Vec<NodeId>,
    /// They, and the folders around them.
    pub around: HashSet<NodeId>,
    /// Their size, what is in another one counted once.
    pub size: u64,
}

/// Looks through `tree`, without what is no longer on the disk. `None` when it was
/// stopped: each letter that is typed stops the search before.
pub fn search(tree: &Tree, pattern: &Pattern, cancelled: &AtomicBool) -> Option<Found> {
    let is_stopped = |index: usize| index.is_multiple_of(4096) && cancelled.load(Ordering::Relaxed);
    let mut nodes = Vec::new();
    for (index, node) in tree.below(tree.root()).skip(1).enumerate() {
        if is_stopped(index) {
            return None;
        }
        if tree.node(node).kind != Kind::Gone && pattern.fits(&text(tree.name(node))) {
            nodes.push(node);
        }
    }
    let matches: HashSet<_> = nodes.iter().copied().collect();
    let size = |node: &NodeId| tree.node(*node).size;
    let mut found = Found::default();
    for (index, node) in nodes.iter().enumerate() {
        if is_stopped(index) {
            return None;
        }
        if !tree.ancestors(*node).any(|above| matches.contains(&above)) {
            found.size += size(node);
        }
        found.around.insert(*node);
        for above in tree.ancestors(*node) {
            if !found.around.insert(above) {
                break;
            }
        }
    }
    if is_stopped(0) {
        return None;
    }
    // Those of one size stay in the order of the tree.
    nodes.sort_by_key(|node| Reverse(size(node)));
    found.nodes = nodes;
    Some(found)
}

fn text(name: &OsStr) -> Cow<'_, str> {
    name.to_string_lossy()
}

/// The same away from the window.
pub fn start(
    report: Arc<Report>,
    pattern: Pattern,
    cancelled: Arc<AtomicBool>,
) -> impl Stream<Item = Found> {
    background::run(move |send| {
        let found = search(&report.scan.tree, &pattern, &cancelled);
        // The window changes the analysis in place when nobody else holds it.
        drop(report);
        if let Some(found) = found {
            send(found);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::demo::{HOME, Item, tree_of};
    use std::path::Path;

    fn fits(typed: &str, name: &str) -> bool {
        Pattern::new(typed).unwrap().fits(name)
    }

    #[test]
    fn names_are_found_without_capitals_or_accents() {
        assert!(fits("reunion", "Notes de Réunion.odt"));
        assert!(fits("RÉUN", "notes de reunion.odt"));
        // An accent as a letter of its own, as macOS writes it.
        assert!(fits("été", "e\u{301}te\u{301}.jpg"));
        assert!(!fits("reunions", "Réunion"));
        assert!(fits(".odt", "a.odt") && !fits(".odt", "a-odt"));
        assert_eq!(Pattern::new("  "), None);
    }

    #[test]
    fn a_star_and_a_question_mark_are_about_the_whole_name() {
        assert!(fits("*.mkv", "Vacances 2024.MKV"));
        assert!(!fits("*.mkv", "film.mkv.part"));
        assert!(fits("photo-?.jpg", "photo-1.jpg"));
        assert!(!fits("photo-?.jpg", "photo-12.jpg"));
        assert!(fits("*a*b*", "xxaxxbxx") && fits("**", "x") && fits("a*", "a"));
        assert!(!fits("?", "ab") && !fits("a?", "a"));
        // One that takes for ever when each star is tried again.
        let long = "a".repeat(200);
        let pattern = "*a".repeat(60) + "*b";
        assert!(!fits(&pattern, &long));
    }

    #[test]
    fn what_is_inside_another_match_counts_once() {
        const GIB: u64 = 1 << 30;
        let folder = Item::with("target", 100, vec![Item::of("target-old", 40)]);
        let tree = tree_of(
            HOME.as_ref(),
            &[folder, Item::of("Film", 200), Item::of("Targets", 50)],
        );
        let go = AtomicBool::new(false);
        let found = search(&tree, &Pattern::new("target").unwrap(), &go).unwrap();
        let names: Vec<_> = found.nodes.iter().map(|node| tree.name(*node)).collect();
        assert_eq!(names, ["target", "Targets", "target-old"]);
        assert_eq!(found.size / GIB, 15);
        assert!(found.around.contains(&tree.root()));
        let film = tree.find(&Path::new(HOME).join("Film")).unwrap();
        assert!(!found.around.contains(&film));

        go.store(true, Ordering::Relaxed);
        assert_eq!(search(&tree, &Pattern::new("target").unwrap(), &go), None);
    }
}
