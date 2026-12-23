//! The disks of this computer, and where they are mounted.

use std::path::PathBuf;

/// A disk that can be analysed.
#[derive(Debug, Clone, PartialEq)]
pub struct Disk {
    /// The device, such as `/dev/nvme0n1p2`, or the volume's name.
    pub name: String,
    /// The file system, such as `btrfs`.
    pub format: String,
    /// The folder to analyse.
    pub root: PathBuf,
    /// The other parts of the same disk (btrfs subvolumes with a mount point
    /// of their own) below `root`, to enter during the analysis.
    pub parts: Vec<PathBuf>,
    /// The disk compresses files, so their total is more than it uses.
    pub compressed: bool,
    pub space: Option<Space>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    pub total: u64,
    pub used: u64,
    /// What the user can still write, which is less than `total - used` when
    /// the disk keeps a reserve.
    pub free: u64,
}

/// A folder of a disk that is shown a second time at another place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound {
    /// Where it is shown.
    pub at: PathBuf,
    /// Where the item that was asked about really is, when that place is
    /// mounted too.
    pub real: Option<PathBuf>,
}

#[cfg(target_os = "linux")]
pub use linux::{Mounts, bound, disk_of, disks, local_tops, mount_points, space};
#[cfg(not(target_os = "linux"))]
pub use other::{bound, disks, mount_points, space};

#[cfg(target_os = "linux")]
mod linux {
    use super::{Bound, Disk, Space};
    use crate::engine::storage::path_of;
    use std::collections::{BTreeMap, BTreeSet, HashSet};
    use std::fs;
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};

    const MOUNTS: &str = "/proc/self/mountinfo";

    #[derive(Debug, Clone, PartialEq)]
    struct Mount {
        /// The same for every subvolume of a btrfs disk.
        file_system: String,
        /// The folder of the disk that is shown at `at`.
        source: PathBuf,
        at: PathBuf,
        format: String,
        device: String,
        compressed: bool,
    }

    impl Mount {
        /// Local disks only. A network disk that does not answer would block
        /// the program, and the rest (proc, tmpfs, snaps) is not a disk.
        fn is_local_disk(&self) -> bool {
            (self.device.starts_with("/dev/") || self.format == "zfs")
                && !matches!(
                    self.format.as_str(),
                    "squashfs" | "erofs" | "iso9660" | "udf"
                )
                // What starts the computer: small, and nobody's files.
                && !["/boot", "/efi"].iter().any(|system| self.at.starts_with(system))
        }
    }

    /// Every mount point, in the order they were made.
    fn mounts() -> Vec<Mount> {
        fs::read(MOUNTS).map_or_else(
            |error| {
                tracing::warn!("cannot read {MOUNTS}: {error}");
                Vec::new()
            },
            |table| parse(&table),
        )
    }

    /// Reads the table described in proc_pid_mountinfo(5).
    fn parse(table: &[u8]) -> Vec<Mount> {
        table
            .split(|byte| *byte == b'\n')
            .filter_map(|line| {
                let mut fields = line.split(|byte| *byte == b' ').skip(2);
                let file_system = text(fields.next()?);
                let source = path(fields.next()?);
                let at = path(fields.next()?);
                // A varying number of optional fields ends with a dash.
                let mut fields = fields.skip_while(|field| *field != b"-").skip(1);
                let format = text(fields.next()?);
                let device = path(fields.next()?).to_string_lossy().into_owned();
                let options = text(fields.next()?);
                Some(Mount {
                    file_system,
                    source,
                    at,
                    format,
                    device,
                    compressed: options.split(',').any(|o| o.starts_with("compress")),
                })
            })
            .collect()
    }

    fn text(field: &[u8]) -> String {
        String::from_utf8_lossy(field).into_owned()
    }

    /// The table writes spaces, tabs, line feeds and backslashes as `\040`.
    fn path(field: &[u8]) -> PathBuf {
        let mut bytes = Vec::with_capacity(field.len());
        let mut rest = field;
        while let Some((&byte, after)) = rest.split_first() {
            let code = after
                .get(..3)
                .filter(|_| byte == b'\\')
                .and_then(|digits| std::str::from_utf8(digits).ok())
                .and_then(|digits| u8::from_str_radix(digits, 8).ok());
            bytes.push(code.unwrap_or(byte));
            rest = if code.is_some() { &after[3..] } else { after };
        }
        path_of(&bytes)
    }

    /// Every folder where something is mounted.
    pub fn mount_points() -> HashSet<PathBuf> {
        mounts().into_iter().map(|mount| mount.at).collect()
    }

    /// The places where a local disk, or a part of one, is mounted. Each may
    /// have a bin.
    pub fn local_tops() -> BTreeSet<PathBuf> {
        let local = mounts().into_iter().filter(Mount::is_local_disk);
        local.map(|mount| mount.at).collect()
    }

    /// The mount that `path` is on, and its rank: the deepest one, and the last of
    /// those at one place.
    fn around<'a>(mounts: &'a [Mount], path: &Path) -> Option<(usize, &'a Mount)> {
        mounts
            .iter()
            .enumerate()
            .filter(|(_, mount)| path.starts_with(&mount.at))
            .max_by_key(|(index, mount)| (mount.at.components().count(), *index))
    }

    /// What tells the disk of `path` from another one. The parts of a btrfs or
    /// ZFS disk have one free space together, and statvfs numbers them apart.
    pub fn disk_of(path: &Path) -> Option<String> {
        shared_disk(&mounts(), path)
    }

    fn shared_disk(mounts: &[Mount], path: &Path) -> Option<String> {
        name_of(around(mounts, path)?.1)
    }

    fn name_of(mount: &Mount) -> Option<String> {
        Some(if mount.format == "zfs" {
            // `pool/part`.
            mount.device.split('/').next()?.to_string()
        } else {
            mount.file_system.clone()
        })
    }

    /// What is mounted at one moment, to ask about many files.
    pub struct Mounts(Vec<Mount>);

    impl Mounts {
        pub fn now() -> Self {
            Self(mounts())
        }

        /// The name of the disk of `path`, as [`disk_of`] gives it, and its format.
        pub fn disk(&self, path: &Path) -> Option<(String, String)> {
            let (_, mount) = around(&self.0, path)?;
            Some((name_of(mount)?, mount.format.clone()))
        }

        /// Whether the disk of `path` turns: reading two files of it at once is slower
        /// than one after the other.
        pub fn turns(&self, path: &Path) -> bool {
            around(&self.0, path).is_some_and(|(_, mount)| is_turning(&mount.device))
        }
    }

    fn is_turning(device: &str) -> bool {
        // `/dev/mapper/home` is a link to `/dev/dm-0`.
        let device = fs::canonicalize(device).unwrap_or_else(|_| device.into());
        let Some(name) = device.file_name() else {
            return false;
        };
        let Ok(own) = fs::canonicalize(Path::new("/sys/class/block").join(name)) else {
            return false;
        };
        // A part of a disk is in the folder of the whole.
        let mut around = own.ancestors().take(2);
        around.any(|folder| {
            fs::read_to_string(folder.join("queue/rotational"))
                .is_ok_and(|answer| answer.trim() == "1")
        })
    }

    /// Whether `path` is in a folder that is shown a second time, away from the
    /// bin of `data`. The bin of such an item would be made inside that folder.
    pub fn bound(path: &Path, data: &Path) -> Option<Bound> {
        /// The number that btrfs gives to the top of every subvolume.
        const TOP_OF_A_SUBVOLUME: u64 = 256;
        let number = |path: &Path| {
            let data = fs::symlink_metadata(path).ok()?;
            Some((data.dev(), data.ino()))
        };
        let is_whole = |mount: &Mount| {
            if mount.format == "btrfs" {
                number(&mount.at).is_none_or(|(_, inode)| inode == TOP_OF_A_SUBVOLUME)
            } else {
                mount.source == Path::new("/")
            }
        };
        let is_same = |a: &Path, b: &Path| number(a).is_some() && number(a) == number(b);
        find_bound(&mounts(), path, data, is_whole, is_same)
    }

    fn find_bound(
        mounts: &[Mount],
        path: &Path,
        data: &Path,
        is_whole: impl Fn(&Mount) -> bool,
        is_same: impl Fn(&Path, &Path) -> bool,
    ) -> Option<Bound> {
        let (index, mount) = around(mounts, path)?;
        if around(mounts, data).is_some_and(|(bin, _)| bin == index) || is_whole(mount) {
            return None;
        }
        let inside = path.strip_prefix(&mount.at).ok()?;
        let real = mounts
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .filter(|(_, other)| other.file_system == mount.file_system)
            .filter_map(|(_, other)| {
                let below = mount.source.strip_prefix(&other.source).ok()?;
                // Joining an empty path would add a separator.
                let parts = below.components().chain(inside.components());
                Some(other.at.components().chain(parts).collect::<PathBuf>())
            })
            .find(|real| real != path && is_same(real, path));
        Some(Bound {
            at: mount.at.clone(),
            real,
        })
    }

    /// The local disks, each with its parts, in path order.
    pub fn disks() -> Vec<Disk> {
        let device_of = |path: &Path| fs::metadata(path).ok().map(|data| data.dev());
        let mut disks = group(mounts(), device_of);
        for disk in &mut disks {
            disk.space = space(&disk.root);
        }
        disks
    }

    /// Puts the mounts of one disk together. A folder shown at a second place
    /// has the device number of the first and is left out, so that nothing is
    /// counted twice.
    fn group(mounts: Vec<Mount>, device_of: impl Fn(&Path) -> Option<u64>) -> Vec<Disk> {
        // A later mount hides an earlier one at the same place.
        let visible: BTreeMap<_, _> = mounts
            .into_iter()
            .map(|mount| (mount.at.clone(), mount))
            .collect();
        let mut kept: BTreeMap<u64, Mount> = BTreeMap::new();
        for mount in visible.into_values().filter(Mount::is_local_disk) {
            let Some(device) = device_of(&mount.at) else {
                continue;
            };
            let depth = |mount: &Mount| mount.source.components().count();
            match kept.get(&device) {
                Some(known) if depth(known) <= depth(&mount) => {}
                _ => {
                    kept.insert(device, mount);
                }
            }
        }
        let mut kept: Vec<_> = kept.into_values().collect();
        kept.sort_by(|a, b| a.at.cmp(&b.at));

        let mut disks: Vec<(String, Disk)> = Vec::new();
        for mount in kept {
            let whole = disks.iter_mut().find(|(file_system, disk)| {
                *file_system == mount.file_system && mount.at.starts_with(&disk.root)
            });
            match whole {
                Some((_, disk)) => disk.parts.push(mount.at),
                None => disks.push((
                    mount.file_system,
                    Disk {
                        name: mount.device,
                        format: mount.format,
                        root: mount.at,
                        parts: Vec::new(),
                        compressed: mount.compressed,
                        space: None,
                    },
                )),
            }
        }
        disks.into_iter().map(|(_, disk)| disk).collect()
    }

    /// The space of the disk that `path` is on.
    pub fn space(path: &Path) -> Option<Space> {
        let data = rustix::fs::statvfs(path).ok()?;
        Some(Space {
            total: data.f_blocks * data.f_frsize,
            used: (data.f_blocks - data.f_bfree) * data.f_frsize,
            free: data.f_bavail * data.f_frsize,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// The shape of a real table: four subvolumes of one btrfs disk, an
        /// ext4 disk, a folder shown at a second place, and what is not a disk.
        const TABLE: &str = r"26 1 0:26 / /proc rw - proc proc rw
30 1 0:30 /@ / rw,relatime shared:1 - btrfs /dev/nvme1n1p2 rw,compress=zstd:3,subvol=/@
54 30 0:54 / /tmp rw shared:2 master:3 - tmpfs tmpfs rw
60 30 259:3 / /boot rw - vfat /dev/nvme1n1p1 rw
61 30 0:30 /@home /home rw - btrfs /dev/nvme1n1p2 rw,compress=zstd:3,subvol=/@home
62 30 0:30 /@log /var/log rw - btrfs /dev/nvme1n1p2 rw,compress=zstd:3,subvol=/@log
63 30 259:2 / /mnt/My\040Games rw - ext4 /dev/nvme0n1p1 rw
64 61 0:30 /@home/ada/.config/One /home/ada/.config/Two rw - btrfs /dev/nvme1n1p2 rw
65 30 0:80 / /mnt/nas rw - nfs4 nas:/share rw
66 30 7:1 / /snap/core rw - squashfs /dev/loop1 ro
";

        fn device(path: &Path) -> Option<u64> {
            Some(match path.to_str()? {
                "/" => 1,
                "/home" | "/home/ada/.config/Two" => 2,
                "/var/log" => 3,
                "/mnt/My Games" => 5,
                other => panic!("{other} is not a local disk and must not be read"),
            })
        }

        #[test]
        fn the_parts_of_a_disk_are_one_disk_and_a_second_view_is_left_out() {
            let disks = group(parse(TABLE.as_bytes()), device);

            let seen: Vec<_> = disks
                .iter()
                .map(|disk| {
                    (
                        disk.root.to_str().unwrap(),
                        disk.parts.len(),
                        disk.compressed,
                    )
                })
                .collect();
            assert_eq!(seen, [("/", 2, true), ("/mnt/My Games", 0, false)]);
            assert_eq!(
                disks[0].parts,
                [PathBuf::from("/home"), PathBuf::from("/var/log")]
            );
        }

        #[test]
        fn every_mount_point_is_known_even_when_it_is_not_a_disk() {
            let points: Vec<_> = parse(TABLE.as_bytes())
                .into_iter()
                .map(|mount| mount.at)
                .collect();

            assert_eq!(points.len(), 10);
            assert!(points.contains(&PathBuf::from("/home/ada/.config/Two")));
            assert!(points.contains(&PathBuf::from("/mnt/My Games")));
        }

        #[test]
        fn a_folder_shown_twice_is_told_from_a_disk() {
            let mounts = parse(TABLE.as_bytes());
            let bound = |path: &str, data: &str| {
                find_bound(
                    &mounts,
                    Path::new(path),
                    Path::new(data),
                    |mount| mount.at != Path::new("/home/ada/.config/Two"),
                    |_, _| true,
                )
            };
            let data = "/home/ada/.local/share";

            assert_eq!(bound("/home/ada/Work", data), None);
            assert_eq!(bound("/var/log/x", data), None, "another subvolume");
            assert_eq!(bound("/mnt/My Games/x", data), None, "another disk");
            assert_eq!(
                bound("/home/ada/.config/Two/a/b", data),
                Some(Bound {
                    at: "/home/ada/.config/Two".into(),
                    real: Some("/home/ada/.config/One/a/b".into()),
                })
            );
            // A home folder can be shown from elsewhere: its bin is there too.
            let here = "/home/ada/.config/Two/share";
            assert_eq!(bound("/home/ada/.config/Two/a", here), None);
        }

        /// Two bins on two subvolumes give their free space back once.
        #[test]
        fn the_parts_of_a_disk_have_one_free_space() {
            let zfs = "70 30 0:90 / /tank rw - zfs tank rw\n\
                       71 70 0:91 / /tank/films rw - zfs tank/films rw\n";
            let mounts = parse(format!("{TABLE}{zfs}").as_bytes());
            let disk = |path: &str| shared_disk(&mounts, Path::new(path)).unwrap();
            assert_eq!(disk("/home/ada/.local/share/Trash"), disk("/.Trash-1000"));
            assert_ne!(disk("/home/ada"), disk("/mnt/My Games/.Trash-1000"));
            assert_eq!(disk("/tank/.Trash-1000"), disk("/tank/films/.Trash-1000"));
            assert_ne!(disk("/tank"), disk("/home"));
        }

        #[test]
        fn a_damaged_line_is_skipped() {
            assert_eq!(parse(b"30 1 0:30 /@\n\nnonsense\n"), []);
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod other {
    use super::{Bound, Disk, Space};
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    /// Only Linux shows a folder at a second place.
    pub fn bound(_: &Path, _: &Path) -> Option<Bound> {
        None
    }

    /// Windows reports a folder where a disk is mounted as a link, which is
    /// never followed, and macOS gives the disk another device number. Neither
    /// needs a list.
    pub fn mount_points() -> HashSet<PathBuf> {
        HashSet::new()
    }

    /// The space of the disk that `path` is on.
    pub fn space(path: &Path) -> Option<Space> {
        disks()
            .into_iter()
            .filter(|disk| path.starts_with(&disk.root))
            .max_by_key(|disk| disk.root.components().count())?
            .space
    }

    pub fn disks() -> Vec<Disk> {
        let list = match sysinfo::Disks::new_with_refreshed_list() {
            Ok(list) => list,
            Err(error) => {
                tracing::warn!("cannot list the disks: {error}");
                return Vec::new();
            }
        };
        let mut disks: Vec<_> = list
            .iter()
            .map(|disk| {
                let (total, free) = (disk.total_space(), disk.available_space());
                Disk {
                    name: disk.name().to_string_lossy().into_owned(),
                    format: disk.file_system().to_string_lossy().into_owned(),
                    root: disk.mount_point().to_path_buf(),
                    parts: Vec::new(),
                    compressed: false,
                    space: Some(Space {
                        total,
                        used: total.saturating_sub(free),
                        free,
                    }),
                }
            })
            .collect();
        disks.sort_by(|a, b| a.root.cmp(&b.root));
        disks
    }
}
