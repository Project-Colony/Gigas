//! How a btrfs disk shares out its room, which anybody can read on Linux. It gives
//! each kind of data whole blocks of a gigabyte or so. Once all of them are given,
//! programs get "no space left" with hundreds of gigabytes free.

use std::fs;
use std::path::Path;

/// In bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Allocation {
    /// The whole disk.
    pub size: u64,
    /// What is given to files or to the lists that the disk keeps about them.
    pub given: u64,
    pub metadata: u64,
    pub metadata_used: u64,
}

impl Allocation {
    /// What is left to give.
    pub fn left(&self) -> u64 {
        self.size.saturating_sub(self.given)
    }

    /// Whether the lists of the disk may soon need a block that is not there.
    pub fn is_tight(&self) -> bool {
        u128::from(self.left()) * 50 < u128::from(self.size)
            && u128::from(self.metadata_used) * 100 > u128::from(self.metadata) * 80
    }
}

/// Where Linux tells it.
pub const SYSTEM: &str = "/sys/fs/btrfs";

/// The numbers of the disk that is on `device`, such as `/dev/nvme0n1p2`.
pub fn allocation(system: &Path, device: &Path) -> Option<Allocation> {
    // An encrypted disk has a name of its own, which is a link.
    let device = device.canonicalize().unwrap_or_else(|_| device.into());
    let device = device.file_name()?;
    let disks = fs::read_dir(system).ok()?.flatten();
    let disk = disks
        .map(|disk| disk.path())
        .find(|disk| disk.join("devices").join(device).exists())?;
    let number = |path: &Path| fs::read_to_string(path).ok()?.trim().parse::<u64>().ok();

    // Linux counts the size of a device in blocks of 512 bytes.
    let devices = fs::read_dir(disk.join("devices")).ok()?.flatten();
    let size = devices
        .map(|device| number(&device.path().join("size")))
        .sum::<Option<u64>>()?
        * 512;
    let kinds = disk.join("allocation");
    let of = |kind: &str, what: &str| number(&kinds.join(kind).join(what));
    // One without a folder for `metadata` keeps both together, in `mixed`.
    let kind = |name: &str| of(name, "disk_total");
    let given = ["data", "metadata", "system", "mixed"].map(kind);
    if given.iter().all(Option::is_none) {
        return None;
    }
    Some(Allocation {
        size,
        given: given.into_iter().flatten().sum(),
        metadata: of("metadata", "total_bytes").unwrap_or(0),
        metadata_used: of("metadata", "bytes_used").unwrap_or(0),
    })
}

#[cfg(all(test, unix))]
pub mod tests {
    use super::*;
    use crate::preferences::tests::Folder;

    const GIB: u64 = 1 << 30;

    /// The files of a disk of 930 GiB, as Linux writes them.
    fn system(folder: &Path, data: u64, metadata: (u64, u64)) {
        let disk = folder.join("5d3c1f3a-0000-4000-8000-000000000001");
        let write = |path: &str, value: u64| {
            let path = disk.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!("{value}\n")).unwrap();
        };
        write("devices/nvme1n1p2/size", 930 * GIB / 512);
        write("allocation/data/disk_total", data * GIB);
        // Two copies on the disk for each block.
        write("allocation/metadata/disk_total", 2 * metadata.0 * GIB);
        write("allocation/metadata/total_bytes", metadata.0 * GIB);
        write("allocation/metadata/bytes_used", metadata.1 * GIB);
        write("allocation/system/disk_total", GIB);
        fs::create_dir_all(folder.join("features")).unwrap();
    }

    #[test]
    fn the_room_that_is_left_is_told_and_the_early_end_is_seen() {
        let folder = Folder::new("btrfs");
        let read = |device: &str| allocation(&folder.0, Path::new(device));
        system(&folder.0, 900, (13, 7));
        let found = read("/dev/nvme1n1p2").unwrap();
        assert_eq!((found.size, found.given), (930 * GIB, 927 * GIB));
        assert_eq!(found.left(), 3 * GIB);
        assert!(!found.is_tight(), "the lists have room in their own blocks");
        system(&folder.0, 900, (13, 11));
        assert!(read("/dev/nvme1n1p2").unwrap().is_tight());
        system(&folder.0, 700, (13, 11));
        assert!(!read("/dev/nvme1n1p2").unwrap().is_tight());
        assert_eq!(read("/dev/sda1"), None);
        assert_eq!(
            allocation(Path::new("/nowhere"), Path::new("/dev/sda1")),
            None
        );
    }
}
