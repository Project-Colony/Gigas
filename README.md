<div align="center">

# Gigas

**Disk usage analyser that shows what fills a disk.**

</div>

[![License: GPL-3.0-or-later](https://img.shields.io/badge/License-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Platforms](https://img.shields.io/badge/platforms-linux%20%7C%20windows%20%7C%20macOS-lightgrey)](#installation)

Gigas reads a folder or a whole disk and draws it as a circle. The centre is the
current folder, the first ring its folders, the second ring what they hold. A
folder that has grown since the last analysis is orange, and the text next to
the circle says by how much and what can go. What you choose goes to the
system's bin, and Gigas can put it back.

> **Status:** 0.1.0 is not released yet, and nobody has used it on a real
> desktop so far. At each change, the tests read folders and move them to the
> system's bin on Linux and Windows, and put them back on Linux. On macOS the
> tests are started by hand. On Linux the program has also been run whole in a
> sandbox, on a small invented home folder: the analysis, a drag to the bin, the
> question, the move, and putting back, also what another program had thrown
> away. There the processor drew the window; pictures of the screens were also
> drawn on an NVIDIA card. Not tried yet: a home folder in daily use, the window
> that picks a folder, opening the file manager or the system's bin, a removable
> disk, moving items on NTFS or exFAT disks.

![The circle of a home folder, with the .cache folder in orange](assets/screenshots/circle.png)

## Why Gigas

[GNOME's Disk Usage Analyzer](https://apps.gnome.org/Baobab/) and
[Filelight](https://apps.kde.org/filelight/) show what is large. They do not
compare with the time before, so a folder that filled up last week looks like one
that has been large for years.

- Gigas keeps the sizes of each analysis and opens on the folder that grew.
- It names the caches it finds and says what each one costs to lose.
- Before a move it looks for work that exists nowhere else, such as commits that
  were never pushed, and leaves it in place.

## What it does

- Reads your home folder, a disk or a folder of your choice on several cores,
  with live counts and a Cancel button. Symbolic links are never followed. Other
  disks and btrfs subvolumes inside the folder are listed and read only when you
  ask. A file with several names (hard links) counts once.
- Keeps the size of every folder of 100 MiB or more after each analysis. This
  gives the growth and the small chart. A folder is orange when it gained at
  least 100 MiB and 2% of its size. An analysis made within an hour of the one
  before is compared with an older one, so analysing again does not hide the
  growth.
- Shows the same folder as a sorted list, and the large files by size and age.
- Knows 14 kinds of caches: cargo builds and registry, `node_modules`, npm, uv,
  Go, ccache, sccache, paru, yay, thumbnails, and the shaders of Mesa, NVIDIA and
  Steam. Each one comes with what happens when it goes. Nothing is ticked in
  advance. A cache you want to keep goes in your own list, below.
- Sets things aside before anything moves. Drag a part of the circle or a line of
  the list to the bin, or press `Delete`: the bin then shows how many items wait
  and how much they take. A click on it opens that list, where a cross takes an
  item out. The list is forgotten when the window closes.
- Asks before the move, with every path, its size and its number of files. Each
  item is read again first. It stays in place when it changed, when a program
  uses it, or when it holds a Lilypad vault, a restic backup, the profile of your
  browser or Git work that is only on this computer. Commits that only a tag
  holds count as such work: Git does not note whether a tag came from a server. A
  repository that a worktree elsewhere works with stays too.
- Asks you to write the name of what no program can make again: a folder right in
  your home folder, the whole folder of a program in `~/.config` or
  `~/.local/share`, a Wine prefix, the disk of a virtual machine, or more than
  50 GiB or 100,000 files that are not a known cache. An `.img` or `.raw` file
  counts as such a disk from 4 GiB, or in the images folder of libvirt. The
  question names the first places it found and how many others there are. Accents
  and capitals do not matter.
- Names the files that Git ignores in a repository, such as `.env`, because no
  server has them.
- On Linux, counts what the chosen files share with others (copies made by btrfs
  or XFS), since that part may stay taken.
- Lists the bins of all your disks on Linux, whoever filled them, and puts items
  back. When the old place is taken, it offers a second name. `Ctrl+Z` puts back
  the last move of this window. On Windows and macOS the list has what Gigas
  moved.
- Never deletes anything for good. "Open the system's bin" shows the bin in
  Nautilus, Nemo, Caja, Thunar or Dolphin, where you empty it. For the next ten
  minutes Gigas looks at the bins, then for one minute at the free space, and says
  how much came back. The next question repeats this figure and the size that was
  announced, unless an item left before its size was known. Without one of these
  programs, Gigas opens the folder and shows the command that empties the bins.

![What can go from .cache: Rust builds, AUR packages and Python packages, with their sizes and what happens when they go](assets/screenshots/what-can-go.png)

A small lock marks what never goes to the bin, and the text next to the circle
says why. Some folders are locked with everything in them: the Colony folders,
`~/.ssh`, `~/.gnupg`, the keyrings, the saved games of Steam and the browser profiles
of your home folder, and the notes, settings and keys of Claude Code and Codex.
Others are locked themselves, and what they hold can go: your home folder,
`~/.config`, `~/.cache`, `~/.cargo`, `~/.claude`, `~/.codex`, `~/.local` with its
`share` and `state` folders, and your own folders such as Documents, under the
names that your desktop gives them.

"Protect" adds a part to your own list, which is in Preferences, Protection. A
line there can end with `*`, as in `~/.cache/keep-*`. If the preferences file gets
damaged, nothing goes to the bin until you confirm that list.

### Limits

- Sizes are those before btrfs compression, and blocks shared between files
  count for each of them. The total can be more than the space used on the disk,
  and the space freed is given as "at most".
- The window needs Vulkan, Metal or DirectX 12. Without one of them the processor
  draws it, never OpenGL, where iced cannot draw the circle. `WGPU_BACKEND`
  replaces this choice.
- On Windows, put items back from the Recycle Bin. Gigas can do it on Linux and
  macOS.
- An item in a folder that is mounted at a second place (a bind mount) does not
  go: its bin would be made inside your own files. Gigas gives the real place.
- Only Linux can tell which program uses a folder, and only for your own
  programs: those of root or of another user, such as Docker, are not seen.
  Elsewhere Gigas checks the locks of cargo.
- What is below a path of more than 4,096 characters on Linux cannot be read. It
  is listed as left out and does not count.

### Keyboard

| Key | What it does |
|---|---|
| Arrows, `Page up`, `Page down`, `Home`, `End` | move in the circle or the list |
| `Tab` | go from button to button |
| `Enter`, `Backspace` | open the chosen folder, go up |
| `1` to `9` | choose by size, the largest first |
| `Space` | tick a line |
| `Delete` | put the chosen part, or the ticked lines, with what waits for the bin |
| `Menu`, `Shift+F10` | what can be done with the chosen part, as a right click |
| `Ctrl+Z` | put back what moved last, or take back "Protect" |
| `L`, `F`, `C`, `B` | list or circle, large files, what can go, the bin |
| `F5` | analyse again |
| `Ctrl+O` | open the chosen folder in the file manager |
| `Ctrl+,` | Preferences |
| `Esc` | close or cancel |

Preferences also holds the Colony themes and accent colours, text size, high
contrast, a dyslexia-friendly font, reduced motion and the language (English,
French or the system's). Click the program's name to open it.

`gigas --version` and `gigas --help` print and exit without opening a window. Any
other argument is an error and exits with code 2.

## Installation

There is nothing to install yet, neither in
[Colony](https://github.com/Project-Colony/Colony) nor on the releases page.

### Build from source

```bash
git clone https://github.com/Project-Colony/Gigas
cd Gigas
cargo build --release
```

Requires Rust 1.100 or newer. The binary is `target/release/gigas`
(`gigas.exe` on Windows).

On Linux you also need a C compiler (gcc or clang), and no development package:
Wayland, X11 and the graphics drivers are loaded when the program starts.

Before you open a pull request, run what CI runs:

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

The tests draw the window without a display. To look at the pictures:

```bash
mkdir -p /tmp/gigas && GIGAS_SHOTS=/tmp/gigas cargo test shots
```

The rest is in the
[contributing guide](https://github.com/Project-Colony/.github/blob/main/CONTRIBUTING.md)
that every Project Colony repository shares.

## Code signing policy

No release exists yet. When one does, every asset on its page is signed by the
Project Colony organisation in CI, never on a developer machine, and comes with
three more files:

| File | What it is |
|---|---|
| `<asset>.sig` | an ed25519 signature over the asset, made with the organisation's release key |
| `<asset>.meta` | three lines binding the asset to its file name, its sha256 and the release version |
| `<asset>.meta.sig` | an ed25519 signature over the `.meta` |

The private key is an organisation secret, used only by the shared
[sign-and-publish workflow](https://github.com/Project-Colony/Project-Colony-Resources/blob/main/.github/workflows/sign-and-publish.yml)
in a job that builds nothing; the jobs that compile Gigas never see it.
Colony checks all three files before it installs or updates Gigas, and
refuses a release older than the one installed. To check a download yourself
with OpenSSL 3 (the same commands work for every asset):

```bash
cat > colony-release.pub <<'EOF'
-----BEGIN PUBLIC KEY-----
MCowBQYDK2VwAyEARNjg3Nn8H6/aBg1unwGjkUTcrdTxERNefVaqU8cFu0s=
-----END PUBLIC KEY-----
EOF
a=gigas-linux
openssl pkeyutl -verify -pubin -inkey colony-release.pub -rawin -in "$a" -sigfile "$a.sig"
openssl pkeyutl -verify -pubin -inkey colony-release.pub -rawin -in "$a.meta" -sigfile "$a.meta.sig"
cat "$a.meta"     # version=<tag>, asset=<file name>, sha256=<digest>
sha256sum "$a"    # the digest must equal the sha256 line
```

How releases are built, signed and published:
[design/releases.md](https://github.com/Project-Colony/Project-Colony-Resources/blob/main/design/releases.md#5-signing).

## Privacy

Gigas sends no telemetry, no analytics and no crash reports. It has no
network code and connects to no server. It asks the `git` of your computer about
the repositories you want to move, with every download turned off.

| Data | Stored or sent | Where, and why |
|---|---|---|
| Your preferences | stored on this computer | `preferences/preferences.json` in the config folder, written when you change one and read at launch |
| Sizes of large folders | stored on this computer | `history/` in the data folder: the path and size of each folder of 100 MiB or more at each analysis, 90 analyses at most for one place |
| What the last emptying gave back | stored on this computer | `returned.json` in the data folder: two sizes, the one that left the bins and the one the disks gave back |
| What Gigas moved to the bin | stored on this computer | `bin.json` in the data folder: old path, place in the bin, size and date, to put it back |
| Log | stored on this computer | `gigas.log` in the data folder: the version, then warnings and errors from the program and its graphics libraries. Each launch starts the file over |

| Platform | Config folder | Data folder |
|---|---|---|
| Linux | `~/.config/Colony/Gigas/` | `~/.local/share/Colony/Gigas/` |
| Windows | `%LOCALAPPDATA%\Colony\Gigas\` | the same |
| macOS | `~/Library/Application Support/Colony/Gigas/` | the same |

The About category of Preferences shows the paths. Delete the preferences file
to go back to the defaults. This also empties your list of protected folders.
Empty `.lock` files next to these keep two windows from writing at once.

This program will not transfer any information to other networked systems
unless specifically requested by the user or the person installing or operating
it.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
