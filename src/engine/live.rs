//! The totals of the two rings of the circle while the disk is being read.

use super::tree::SMALL_FILE;
use std::cmp::Reverse;
use std::ffi::OsStr;

/// Most of the arcs that are drawn meanwhile, in each ring.
const FIRST_RING: usize = 16;
const SECOND_RING: usize = 48;

/// A part of the circle that is still growing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LivePart {
    /// Its number, the same from one circle to the next.
    pub what: u32,
    pub name: Box<OsStr>,
    pub size: u64,
    pub inside: Vec<Self>,
}

/// The part of the circle that a folder is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Branch(u32);

impl Branch {
    /// The folder in the centre.
    pub const WHOLE: Self = Self(u32::MAX);
}

#[derive(Debug)]
struct Entry {
    name: Box<OsStr>,
    size: u64,
    /// The one of the first ring, for one of the second.
    parent: Option<u32>,
}

#[derive(Debug, Default)]
pub struct Totals {
    entries: Vec<Entry>,
    /// Those that were drawn last, in their order.
    drawn: Vec<u32>,
}

impl Totals {
    /// A folder that is in `branch`. Gives the part that its content counts for.
    pub fn add_folder(&mut self, branch: Branch, name: &OsStr, size: u64) -> Branch {
        let own = self.join(branch, name).unwrap_or(branch);
        self.count(own, size);
        own
    }

    pub fn add_file(&mut self, branch: Branch, name: &OsStr, size: u64) {
        let own = (size >= SMALL_FILE).then(|| self.join(branch, name));
        self.count(own.flatten().unwrap_or(branch), size);
    }

    /// A new part in `branch`, unless that one is in the second ring.
    fn join(&mut self, branch: Branch, name: &OsStr) -> Option<Branch> {
        let parent = (branch != Branch::WHOLE).then_some(branch.0);
        if parent.is_some_and(|parent| self.entries[parent as usize].parent.is_some()) {
            return None;
        }
        self.entries.push(Entry {
            name: name.into(),
            size: 0,
            parent,
        });
        Some(Branch((self.entries.len() - 1) as u32))
    }

    fn count(&mut self, branch: Branch, size: u64) {
        let mut next = (branch != Branch::WHOLE).then_some(branch.0);
        while let Some(place) = next {
            let entry = &mut self.entries[place as usize];
            entry.size += size;
            next = entry.parent;
        }
    }

    /// The largest parts. One takes the place of the one before it only when it is
    /// clearly larger, so that nothing jumps under the pointer.
    pub fn circle(&mut self) -> Vec<LivePart> {
        let first = self.largest(FIRST_RING, |entry| entry.parent.is_none());
        let second = self.largest(SECOND_RING, |entry| {
            entry.parent.is_some_and(|parent| first.contains(&parent))
        });
        let part = |what: &u32, inside| {
            let entry = &self.entries[*what as usize];
            LivePart {
                what: *what,
                name: entry.name.clone(),
                size: entry.size,
                inside,
            }
        };
        let circle = first.iter().map(|what| {
            let parent = |inner: &&u32| self.entries[**inner as usize].parent == Some(*what);
            let inside = second.iter().filter(parent);
            part(what, inside.map(|inner| part(inner, Vec::new())).collect())
        });
        let circle = circle.collect();
        self.drawn = first.into_iter().chain(second).collect();
        circle
    }

    fn largest(&self, most: usize, fits: impl Fn(&Entry) -> bool) -> Vec<u32> {
        let size = |what: u32| self.entries[what as usize].size;
        let entries = self.entries.iter().enumerate();
        let mut all: Vec<_> = entries
            .filter(|(_, entry)| entry.size > 0 && fits(entry))
            .map(|(what, _)| what as u32)
            .collect();
        if all.len() > most {
            all.select_nth_unstable_by_key(most, |what| Reverse(size(*what)));
            all.truncate(most);
        }
        // Where they were, then the new ones.
        let place = |what: &u32| {
            let before = self.drawn.iter().position(|drawn| drawn == what);
            (before.unwrap_or(usize::MAX), Reverse(size(*what)))
        };
        all.sort_by_cached_key(place);
        for index in 1..all.len() {
            let mut place = index;
            while place > 0 && passes(size(all[place]), size(all[place - 1])) {
                all.swap(place, place - 1);
                place -= 1;
            }
        }
        all
    }
}

/// By 5% of the other one.
fn passes(size: u64, before: u64) -> bool {
    u128::from(size) * 20 > u128::from(before) * 21
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_passes_its_neighbour_by_five_percent_only() {
        let mut totals = Totals::default();
        let add =
            |totals: &mut Totals, name: &str| totals.add_folder(Branch::WHOLE, OsStr::new(name), 0);
        let (a, b) = (add(&mut totals, "a"), add(&mut totals, "b"));
        let names = |totals: &mut Totals| -> Vec<_> {
            let circle = totals.circle();
            circle.into_iter().map(|part| part.name).collect()
        };
        assert!(
            names(&mut totals).is_empty(),
            "nothing is known of them yet"
        );

        totals.count(a, 1000);
        totals.count(b, 990);
        assert_eq!(
            names(&mut totals),
            [OsStr::new("a").into(), OsStr::new("b").into()] as [Box<OsStr>; 2]
        );
        totals.count(b, 60);
        assert_eq!(&*names(&mut totals)[0], "a", "1050 to 1000 is not enough");
        totals.count(b, 1);
        assert_eq!(&*names(&mut totals)[0], "b");
        totals.count(a, 100);
        assert_eq!(&*names(&mut totals)[0], "b", "nor is it on the way back");
    }

    #[test]
    fn a_circle_has_sixty_four_parts_at_most_and_the_largest_ones() {
        let mut totals = Totals::default();
        for index in 0..100_u64 {
            let name = format!("{index}");
            let first = totals.add_folder(Branch::WHOLE, OsStr::new(&name), 0);
            for inner in 0..10 {
                let name = format!("{inner}");
                let second = totals.add_folder(first, OsStr::new(&name), 0);
                // Deeper than the circle shows.
                let deep = totals.add_folder(second, OsStr::new("deep"), 4096);
                assert_eq!(deep, second);
                totals.add_file(deep, OsStr::new("file"), SMALL_FILE * (index + 1));
            }
        }
        let circle = totals.circle();
        let inside: usize = circle.iter().map(|part| part.inside.len()).sum();
        assert!(circle.len() + inside <= 64 && circle.len() == FIRST_RING);
        assert_eq!(&*circle[0].name, "99");
        assert_eq!(circle[0].size, 10 * (SMALL_FILE * 100 + 4096));
        assert_eq!(circle[0].inside.len(), 10);
        assert_eq!(circle, totals.circle(), "the same when nothing was read");
    }
}
