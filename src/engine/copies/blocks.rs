//! Which files of a group already use the same blocks of the disk.

use std::path::Path;

/// A number for each path: files with the same number use the same blocks from the
/// first byte to the last. Where the system does not tell, all of them differ.
pub fn numbers<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Vec<usize> {
    let mut known: Vec<Option<Vec<Piece>>> = Vec::new();
    let paths = paths.into_iter();
    paths
        .map(|path| {
            let pieces = pieces(path);
            let same = pieces.as_ref().and_then(|own| {
                let mut known = known.iter();
                known.position(|other| other.as_ref().is_some_and(|other| are_same(own, other)))
            });
            same.unwrap_or_else(|| {
                known.push(pieces);
                known.len() - 1
            })
        })
        .collect()
}

/// A part of a file in one piece on the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    /// Where it is in the file.
    start: u64,
    length: u64,
    /// Where it is on the disk. For a compressed piece, where the whole of it starts.
    place: u64,
    compressed: bool,
}

impl Piece {
    /// What is left of it after `length` bytes.
    fn after(self, length: u64) -> Option<Self> {
        let left = self.length.checked_sub(length).filter(|left| *left > 0)?;
        Some(Self {
            start: self.start + length,
            length: left,
            place: self.place + if self.compressed { 0 } else { length },
            ..self
        })
    }
}

/// Whether two files are the same pieces of the disk. One can have them cut in more
/// parts than the other.
fn are_same(one: &[Piece], other: &[Piece]) -> bool {
    let (mut one, mut other) = (one.iter().copied(), other.iter().copied());
    let (mut left, mut right) = (one.next(), other.next());
    while let (Some(a), Some(b)) = (left, right) {
        if (a.start, a.place, a.compressed) != (b.start, b.place, b.compressed) {
            return false;
        }
        let both = a.length.min(b.length);
        left = a.after(both).or_else(|| one.next());
        right = b.after(both).or_else(|| other.next());
    }
    left.is_none() && right.is_none()
}

#[cfg(not(target_os = "linux"))]
fn pieces(_: &Path) -> Option<Vec<Piece>> {
    None
}

/// The kernel gives them without reading the file. `None` when one has no place of
/// its own: a tiny file, or a disk that does not say.
#[cfg(target_os = "linux")]
fn pieces(path: &Path) -> Option<Vec<Piece>> {
    use fiemap::{Fiemap, FiemapExtentFlags as Is, FiemapFlags};
    let file = crate::engine::storage::open_normal(path).ok()?;
    // What was just written has no place yet: it gets one first.
    let pieces: Vec<_> = Fiemap::with_flags(file, FiemapFlags::SYNC)
        .map(|piece| {
            let piece = piece.ok()?;
            let nowhere = Is::UNKNOWN | Is::DELALLOC | Is::DATA_INLINE;
            (!piece.fe_flags.intersects(nowhere)).then_some(Piece {
                start: piece.fe_logical,
                length: piece.fe_length,
                place: piece.fe_physical,
                compressed: piece.fe_flags.contains(Is::ENCODED),
            })
        })
        .collect::<Option<_>>()?;
    (!pieces.is_empty()).then_some(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(start: u64, length: u64, place: u64) -> Piece {
        Piece {
            start,
            length,
            place,
            compressed: false,
        }
    }

    #[test]
    fn the_same_blocks_are_known_however_they_are_cut() {
        let whole = [piece(0, 100, 5000), piece(100, 50, 9000)];
        let cut = [
            piece(0, 30, 5000),
            piece(30, 70, 5030),
            piece(100, 50, 9000),
        ];
        assert!(are_same(&whole, &cut) && are_same(&cut, &whole));
        // The end is elsewhere, missing, or after a hole.
        let moved = [piece(0, 100, 5000), piece(100, 50, 9001)];
        let hole = [piece(0, 100, 5000), piece(120, 30, 9020)];
        for other in [&whole[..1], &moved, &hole] {
            assert!(!are_same(&whole, other) && !are_same(other, &whole));
        }
    }

    #[test]
    fn a_compressed_piece_has_one_place_for_all_of_it() {
        let pressed = |start, length, place| Piece {
            compressed: true,
            ..piece(start, length, place)
        };
        let whole = [pressed(0, 128, 700), pressed(128, 128, 740)];
        let cut = [
            pressed(0, 64, 700),
            pressed(64, 64, 700),
            pressed(128, 128, 740),
        ];
        assert!(are_same(&whole, &cut));
        assert!(!are_same(
            &whole,
            &[piece(0, 128, 700), piece(128, 128, 740)]
        ));
    }
}
