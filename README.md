<div align="center">

<img src="assets/icons/icon.png" alt="" width="128">

# Gigas

**Disk usage analyser that shows what fills a disk.**

</div>

[![License: GPL-3.0-or-later](https://img.shields.io/badge/License-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Colony app](https://img.shields.io/badge/Colony-System-purple)](https://github.com/Project-Colony/Colony)
[![Platforms](https://img.shields.io/badge/platforms-linux%20%7C%20windows%20%7C%20macOS-lightgrey)](#installation)

Gigas reads a folder or a whole disk and draws it as a dial. The centre is the
folder on screen with its size, the first ring its folders, the second ring what
they hold. A band around the rings measures the disk: this folder, the rest of
the disk, then the free space. A folder that has grown since the last analysis is
orange, its new part lit. The page beside the dial says by how much, shows its
past on a chart and tells what can go. What you choose goes to the system's bin.
On Linux and macOS, Gigas can put it back.

> **Status:** the tests read folders and move them to the system's bin. They run
> on Linux and Windows at each change, then on macOS once it is merged. On Linux
> and macOS they also put them back. On Linux the program has been run whole in a
> sandbox, on an invented home folder of 6 GB: the analysis, a drag to the bin,
> the question, the move and putting back, items that another program had thrown
> away, finding a name, reading a folder again. Three copies of a 200 MB file
> shared their space on btrfs there, with the same checksums afterwards. The
> processor drew the window in that sandbox; pictures of the screens were also
> drawn on an NVIDIA card. Not tried yet: a home folder in daily use, the daily
> timer and its notification on a real session, the window that picks a folder,
> opening the file manager or Steam, emptying the bin in the file manager, a
> removable disk, moving items on NTFS or exFAT disks, sharing the space on XFS.

![The dial of a home folder, with the .cache folder in orange and its page on the right](assets/screenshots/circle.png)

## The window

- Eight keys stand around the left of the dial. They analyse again, open another
  folder or disk, show the dial, the list, the large files, identical files or
  what can go. The last one opens Preferences.
- The bar at the top goes back, forward and up. It shows the path, which you can
  type after `Ctrl+L`. The field beside it finds a name (`Ctrl+F`).
- The page on the right is about the part you chose: how it grew, its chart with
  a handle to go back in time, what it holds and what can go from it. The same
  page shows what can go, what waits with the bin, identical files and the file
  chosen in the list of large files.
- The list takes the place of the dial, with a bar per line and a ruler of the
  disk under it.
- The bin in the bottom corner shows what it holds. A key under it counts what
  waits for it.
- In half a screen the dial goes on top and the page under it. In a low window
  the keys become a rail of icons. Their names show when the pointer stays on one,
  or when the keyboard is on it. Below about 1000 by 520 pixels the window has one
  column: the dial when it has room, or the list, then the page, with the keys in
  a row at the bottom.
- The 59 themes of Colony draw the same window, 23 of them light. High contrast
  draws the dial flat with ink edges. At the largest text the keys keep their
  icons only, the dial gets smaller and the page wider.

## Why Gigas

[GNOME's Disk Usage Analyzer](https://apps.gnome.org/Baobab/) and
[Filelight](https://apps.kde.org/filelight/) show what is large. They do not
compare with the time before, so a folder that filled up last week looks like one
that has been large for years.

- Gigas keeps the sizes of each analysis, opens on the folder that grew and names
  the folder further down that explains it.
- It names the caches it finds and says what each one costs to lose.
- Before a move it looks for work that exists nowhere else, such as commits that
  were never pushed. That work stays in place.

## What it does

- Reads your home folder, a disk or a folder of your choice on several cores. The
  dial grows meanwhile. `Esc` stops: you can look at what was read so far, which
  is marked as incomplete, cannot go to the bin and is not kept. Symbolic links are
  never followed. Other disks and btrfs subvolumes inside the folder are listed and
  read only when you ask. A file with several names (hard links) counts once.
- Reads one folder again with `Ctrl+R` and leaves the rest of the analysis as it
  was. When you come back to the window, it looks at the folders on screen: one that
  is gone is struck through and leaves the totals. The folders that changed are
  counted in a line at the top left, which reads them again. One that came back
  is read. This look sees what
  came, went or got another name right in these folders, not further down. When a
  disk was unmounted, Gigas says so and keeps its analysis as it was.
- Finds a name with `/` or `Ctrl+F`. The parts that hold it stay lit, the centre
  tells how many there are and their size, the page lists them. `Enter` goes from
  one to the next.
  `*` and `?` work; capitals and accents do not matter. Files under 64 KiB are only
  counted, so they have no name to find.
- Goes up from an analysis to its disk, with the part that was not analysed, then to
  all disks. `Alt+Left` and `Alt+Right`, or the side buttons of a mouse, go through
  the places you have been. When you analyse another place, the analysis before it
  stays in memory and a link leads back to it.
- Says for a whole disk why the files do not add up to the space that is used:
  compression, folders that were not read, deleted files that a program keeps open,
  with its name, or snapshots, with the command that lists them. For btrfs it gives
  the space that is not set aside in blocks yet. When less than 2% is left and the
  metadata blocks are more than 80% full, it explains why the disk may say too early
  that it is full and shows a balance command.
- Keeps the size of every folder of 100 MiB or more after each analysis and goes
  on keeping it when the folder gets smaller: one analysis a day for 60 days, one
  a week for a year, then one a month.
- Compares today with the last analysis you looked at on an earlier day. A folder
  is orange when it gained at least 512 MiB and 2% of its size; both limits are in
  Preferences, Over time. A folder that was under 100 MiB is called new. What is in
  a bin does not count as growth: after a cleaning, the dial shows the bin under
  its own name, with the size that waits to be emptied.
- Names what is behind a growth: the deepest folder that explains 70% of it, or
  the three that gained the most. A click goes there. When another folder lost as
  much, within 2%, Gigas says that it may have moved.
- Goes back in time. The chart has a handle: drag it, or press `T` then the arrows.
  The dial shows the folders as they were at that analysis, with a grey part
  for what was too small to be kept. "Compare with this day" measures the growth
  from there. A ring on the curve marks the day that today is compared with. Where
  a small window has no room for the chart, a link and `T` go back one analysis.
- Measures every day, if you say yes when it asks. On Linux, a systemd user timer
  starts `gigas measure` once a day, not on battery and at the lowest priority. It
  reads the places you chose with two threads and adds one point to their history.
  It skips a place that was analysed less than 20 hours before. It waits for the
  next day when a window is analysing. A daily measure is never what the orange
  is compared with. At most once a day, a notification tells about little free
  space (50 GiB, or a fifth of a small disk; you can change it) or a folder that
  took more than 20 GiB since the measure before. The free space is looked at even
  when the place is skipped. If nothing can show the notification for five
  minutes, the warning is in Preferences, Over time, for a week.
- Leaves a folder out when you choose "Leave out of the count" in its menu. It
  keeps its place in the dial, with stripes and its last size. The centre
  says how many folders are missing. The folders around it are not compared with
  a day when it counted, if it held 100 MiB or more then. The same goes for a
  folder that could not be read on one of the two days.
- Shows the same folder as a sorted list, then the large files by size and age.
- Knows 16 kinds of caches: cargo builds and registry, `node_modules`, npm, pnpm,
  pip, uv, Go, ccache, sccache, paru, yay, thumbnails and the shaders of Mesa,
  NVIDIA and Steam. Each one comes with its size, its last change, what happens when
  it goes and how it was recognised. Nothing is ticked in advance. In the dial each
  cache takes the place of the folder that holds it: what can go is outlined in
  yellow, what you tick is filled in gold. A cache you want to keep goes in your own
  list, below.
- Offers a cargo build folder as a whole, by profile (`debug`, `release`) or its
  `incremental` folders alone. In a Git repository, a build folder or a
  `node_modules` is only offered when Git ignores it and follows no file in it.
- Shows a command to copy where another program knows better: `uv cache prune`,
  `pnpm store prune`, the Rust versions of rustup except the default one. On the
  disk of the system the pacman cache, the journal and the crash reports. Gigas runs
  none of them. The caches of uv and pnpm have a box to tick only when that program
  is not installed. A pnpm store never has one when it has a `links` folder: since
  pnpm 11, what `pnpm add -g` installs runs from there.
- Gives the folders that Steam numbers the names of their games. A Windows prefix is
  not in the list of what can go, since it can hold saves: you can still choose it
  yourself. Gigas then asks you to write the name of its folder. An installed game
  has a button that opens Steam's own removal.
- Finds files with the same content, in the folders you tick (`D`). It never takes
  the whole home folder or a whole disk, where programs keep thousands of files that
  are the same. It compares the length of the files of 1 MiB and more (you can raise
  this), then their first and last 64 KiB, then every byte through a BLAKE3 hash.
  Protected folders, known caches, `.git`, `node_modules` and Windows prefixes are not
  read. The search goes on when you look at something else. Lines in the empty ring
  around the folders tie the parts that hold the same file.
- Shares the space of identical files on btrfs and XFS under Linux. The kernel compares
  the bytes itself and makes the files use the same blocks: each file stays in its
  place, with its content and its date. Files that already share their blocks are shown
  as such. On ext4 and other formats this cannot be done. Gigas says so.
- Can also send copies to the bin. One file of the group always stays: Gigas proposes one
  that cannot go anyway, else the oldest one that is not in your downloads. You can
  choose another. The copies wait next to the bin like everything else. The next group
  opens. Right before the move, each copy is compared again byte by byte with the file
  that stays, with a bar for large files. If that file is gone after the move, the copy
  comes back (on Windows it stays in the Recycle Bin and Gigas says so). The files of
  Steam, of a program or of a Git repository cannot be chosen.
- Forgets a file of a group when a later analysis, or a folder that you read again, shows
  it with another length or date.
- Sets things aside before anything moves. Drag a part of the dial or a line of
  the list to the bin, press `Delete` or choose "Set aside". A key under the bin
  then shows how many items wait and how much they take. A click on it opens the
  page of what waits and of the bin, where "Take out" takes an item out. The list
  is forgotten when the window closes.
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
- Lists the bins of all your disks on Linux, whoever filled them. It puts items
  back. When the old place is taken, it offers a second name. `Ctrl+Z` puts back
  the last move of this window. Gigas reads the bin and the old place again
  after a move, after an item is put back and after an emptying. On Windows and macOS the list has what Gigas
  moved.
- Never deletes anything for good. "Open the system's bin" shows the bin in
  Nautilus, Nemo, Caja, Thunar or Dolphin, where you empty it. For the next ten
  minutes Gigas looks at the bins, then for one minute at the free space. It says
  how much came back. The next question repeats this figure and the size that was
  announced, unless an item left before its size was known. Without one of these
  programs, Gigas opens the folder and shows the command that empties the bins.

![The same folder seven weeks before, with the handle of the chart on that day](assets/screenshots/past.png)

![What can go in a home folder: Rust builds, AUR packages and the shaders of Steam, with their sizes and what happens when they go. Two are ticked, in gold on the dial. A line leads them into the bin](assets/screenshots/what-can-go.png)

![Files that are there several times: lines in the ring around the folders tie the parts that hold them. The page on the right offers to share the space or to set the copies aside](assets/screenshots/copies.png)

A small lock marks what never goes to the bin. In the list it takes the place of
the box under the pointer. The page says why.

Some folders are locked with everything in them: the Colony folders,
`~/.ssh`, `~/.gnupg`, the keyrings, the saved games of Steam and the browser profiles
of your home folder, plus the notes, settings and keys of Claude Code and Codex.
Others are locked themselves, but what they hold can go: your home folder,
`~/.config`, `~/.cache`, `~/.cargo`, `~/.claude`, `~/.codex`, `~/.local` with its
`share` and `state` folders, plus your own folders such as Documents, under the
names that your desktop gives them.

"Protect" adds a part to your own list, which is in Preferences, Protection. A
line there can end with `*`, as in `~/.cache/keep-*`. If the preferences file gets
damaged, nothing goes to the bin until you confirm that list.

### Limits

- Sizes are those before btrfs compression. Blocks shared between files
  count for each of them. The total can be more than the space used on the disk.
  The space freed is given as "at most".
- The window needs Vulkan, Metal or DirectX 12. Without one of them the processor
  draws it, never OpenGL, where iced cannot draw the dial. `WGPU_BACKEND`
  replaces this choice. Preferences, General, Drawing always uses the processor,
  for a graphics card that leaves the window empty.
- On Windows, put items back from the Recycle Bin. Gigas can do it on Linux and
  macOS.
- An item in a folder that is mounted at a second place (a bind mount) does not
  go: its bin would be made inside your own files. Gigas gives the real place.
- Only Linux can tell which program uses a folder. It does so only for your own
  programs: those of root or of another user, such as Docker, are not seen.
  Elsewhere Gigas checks the locks of cargo.
- Only the administrator can read the compressed size of a file on btrfs, or list
  its snapshots. Gigas never asks for that password, so it names these causes
  without their size.
- The search for identical files looks at the files that the analysis saw. Read a
  folder again (`Ctrl+R`) when something new came into it.
- A copy stays, as the file of a program, when a library (`.dll`, `.so`, `.dylib`) or
  something that starts (`.exe`, `.x86_64`, an AppImage, a program of Linux or macOS) is
  in its folder, in a folder around it, or up to three folders below one of these. So one
  program locks what is next to it: `Things/film.mkv` stays when there is a
  `Things/Game/game.exe`. Your home folder, your own folders such as Documents, the top of
  a disk and a folder that you tick are not judged by what is somewhere below, so ticking
  `Things` frees the film. A ticked folder still counts when it holds libraries or folders
  such as `bin`, `lib` or `Binaries` with a program in them. Python and conda environments
  and `.app` folders are always the ones of a program. Libraries and programs under 64 KiB
  are not seen.
- Blocks that a snapshot also uses stay taken after sharing.
- What is below a path of more than 4,096 characters on Linux cannot be read. It
  is listed as unreadable and does not count.

### Keyboard

| Key | What it does |
|---|---|
| Arrows, `Page up`, `Page down`, `Home`, `End` | move in the dial or the list |
| `Tab` | go from button to button |
| `Enter`, `Backspace` | open the chosen folder, go up |
| `1` to `9` | choose by size, the largest first |
| `Space` | tick a line |
| `Delete` | put the chosen part, or the ticked lines, with what waits for the bin |
| `Menu`, `Shift+F10` | what can be done with the chosen part, as a right click |
| `Ctrl+Z` | put back what moved last, or take back "Protect" |
| `L`, `F`, `C`, `B` | list or dial, large files, what can go, the bin |
| `D` | files with the same content: the folders to look into, then what was found |
| `T`, then the arrows | the handle of the chart: go back in time |
| `F5` | analyse again |
| `Ctrl+R` | read the chosen folder again, or the one on screen |
| `/`, `Ctrl+F`, then `Enter`, `Down`, `Up` | find a name, then go from one to the next |
| `Ctrl+L`, then `Enter` | type a path, then go there: inside the analysis, or analyse it |
| `Alt+Left`, `Alt+Right` | the place before, the place after |
| `Right`, `Left` in the list of what can go | show or hide the parts of a cargo build |
| `Ctrl+O` | open the chosen folder in the file manager |
| `Ctrl+,` | Preferences |
| `Esc` | close or cancel |

Preferences also holds the Colony themes and accent colours, text size, high
contrast, a dyslexia-friendly font, reduced motion and the language (English,
French or the system's). Click the program's name to open it.

### Command line

| Command | What it does |
|---|---|
| `gigas FOLDER` | opens the window and analyses this folder; `--show OTHER` goes to a folder inside it |
| `gigas scan FOLDER` | reads the folder and prints what it holds, without adding to the history |
| `gigas growth [FOLDER] --since 7d` | prints what took space, from the analyses that were kept; `2w`, `3m`, `1y` and `2026-12-01` work too. A folder inside an analysed place works as well |
| `gigas status` | prints the places that were analysed and how the last daily measure went |
| `gigas measure` | what the timer starts |

`scan`, `growth` and `status` take `--json`. The object has a `version`, now 1; a
name that is not valid text also comes as `path_bytes`. In the text output, a
line feed or another control character in a name is written as its number.

`growth` prints a gain once, for the folder that explains 70% of it. It gives the
size of the bin on a line of its own. With `--json` it lists every folder, without
what is in its bins. Their size is given as `in_the_bin`.

No command moves or deletes a file. The exit code is 0 when it is done, 1 when it
failed, 2 for a wrong use and 3 when some folders could not be read.

## Installation

### Via Colony (recommended)

Install [Colony](https://github.com/Project-Colony/Colony), open the **System**
category and install Gigas. Colony checks the signature of the file before it
installs it. It offers the updates later.

### Direct binary download

Each file of the [latest release](https://github.com/Project-Colony/Gigas/releases/latest)
is the whole program. There is no installer.

| Platform | File |
|---|---|
| Linux (x86_64) | `gigas-linux` |
| Windows (x86_64) | `gigas-windows.exe` |
| macOS (Apple Silicon) | `gigas-macos` |
| macOS (Intel) | `gigas-macos-x86` |

- On Linux, run `chmod +x gigas-linux && ./gigas-linux`. It needs glibc 2.39 or
  newer, as in Ubuntu 24.04, Debian 13 and Fedora 40.
- On macOS, make the file executable and take the download mark off before you
  start it. On an Intel Mac, use `gigas-macos-x86`.

  ```bash
  chmod +x gigas-macos
  xattr -d com.apple.quarantine gigas-macos
  ./gigas-macos
  ```

- On Windows, start `gigas-windows.exe`. If SmartScreen shows "Windows protected
  your PC", click **More info**, then **Run anyway**.

The files have the signatures of Colony, described below. Apple and Microsoft have
not signed them, which is why macOS and Windows warn at the first start.

### Build from source

```bash
git clone https://github.com/Project-Colony/Gigas
cd Gigas
cargo build --release
```

Requires Rust 1.100 or newer. The binary is `target/release/gigas`
(`gigas.exe` on Windows).

On Linux you also need a C compiler (gcc or clang) but no development package:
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

Every file of a release is signed by the Project Colony organisation in CI, never
on a developer machine. It comes with three more files:

| File | What it is |
|---|---|
| `<asset>.sig` | an ed25519 signature over the asset, made with the organisation's release key |
| `<asset>.meta` | three lines binding the asset to its file name, its sha256 and the release version |
| `<asset>.meta.sig` | an ed25519 signature over the `.meta` |

The private key is an organisation secret, used only by the shared
[sign-and-publish workflow](https://github.com/Project-Colony/Project-Colony-Resources/blob/main/.github/workflows/sign-and-publish.yml)
in a job that builds nothing; the jobs that compile Gigas never see it.
Colony checks all three files before it installs or updates Gigas. It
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
the repositories you want to move and about those with a build folder, with every
download turned off. The names of games come from Steam's own files on your disk.

| Data | Stored or sent | Where and why |
|---|---|---|
| Your preferences | stored on this computer | `preferences/preferences.json` in the config folder, written when you change one and read at launch |
| Sizes of large folders | stored on this computer | `history/` in the data folder: the path and size of each folder of 100 MiB or more at each analysis, with the folders that were left out or could not be read. A file that is damaged is renamed and a new one starts |
| How the last daily measure went | stored on this computer | `measure.json` in the data folder: its date, how long it took and what failed |
| The daily measure, if you accept it | stored on this computer | `gigas-measure.service` and `gigas-measure.timer` in `~/.config/systemd/user`, removed when you switch it off |
| What the last emptying gave back | stored on this computer | `returned.json` in the data folder: two sizes, the one that left the bins and the one the disks gave back |
| What Gigas moved to the bin | stored on this computer | `bin.json` in the data folder: old path, place in the bin, size and date, to put it back |
| The icon of Gigas | stored on this computer | `icon.png` in the data folder, written when the daily measure shows a notification |
| Log | stored on this computer | `gigas.log` in the data folder: the version, then warnings and errors from the program and its graphics libraries. Each launch starts the file over |

| Platform | Config folder | Data folder |
|---|---|---|
| Linux | `~/.config/Colony/Gigas/` | `~/.local/share/Colony/Gigas/` |
| Windows | `%LOCALAPPDATA%\Colony\Gigas\` | the same |
| macOS | `~/Library/Application Support/Colony/Gigas/` | the same |

The About category of Preferences shows the paths. Delete the preferences file
to go back to the defaults. This also empties your list of protected folders.
Empty `.lock` files next to these keep two programs from writing at once. On Linux
and macOS, only you can read these files. The two systemd files are an exception:
they hold the path of the program and nothing about your folders.

This program will not transfer any information to other networked systems
unless specifically requested by the user or the person installing or operating
it.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
