//! Files with the same content: where to look, how far the search is, the groups that
//! it found, and the files of one group. In the circle, a line ties the parts that hold
//! the same file.

use super::{list_line, short_path, side_line_height, side_title};
use crate::app::copies::{Ask, Copies, Page, Place, Results, Searching, Sharing};
use crate::app::explorer::Explorer;
use crate::app::{App, Message, SIDE};
use crate::engine::copies::search::Step;
use crate::engine::copies::share::{IS_KNOWN, Trouble};
use crate::engine::copies::{Group, Stays, Twin};
use crate::engine::tree::NodeId;
use crate::i18n::{t, t_with};
use crate::ui::Look;
use crate::ui::circle::{Centre, Tie};
use crate::ui::controls::{
    self, Tick, choice, detail, link, links, lock, one_line, outline, pill, tick, waits,
    whole_detail, words,
};
use crate::ui::fit::{fit_in, measure};
use crate::ui::ring::Slice;
use crate::ui::rows::{Heights, Rows};
use crate::wording;
use iced::alignment::Vertical;
use iced::keyboard::key::Named;
use iced::widget::canvas::{self, Canvas, Frame};
use iced::widget::{Row, column, container, row, space};
use iced::{Element, Length, Padding, Rectangle, Size};
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;

/// How many lines are drawn: one for each group, or for the parts that hold the open one.
/// More of them would be a ball of wool.
const MOST_TIES: usize = 40;

fn ask(ask: Ask) -> Message {
    Message::Copies(ask)
}

/// The words of the way here, with how far the search is or what it gave.
pub fn link_text(explorer: &Explorer) -> String {
    if let Some(search) = explorer.copies.search() {
        return match part_done(search) {
            Some(part) => t_with("copies_at", &[("n", &format!("{:.0}", part * 100.0))]),
            None => t("copies_running").to_string(),
        };
    }
    match explorer.copies.results() {
        Some(results) if !results.found.groups.is_empty() => {
            let count = wording::number(results.found.groups.len() as u64);
            t_with("copies_found", &[("n", &count)])
        }
        _ => t("copies").to_string(),
    }
}

/// The height of the lines of the list on screen.
pub fn heights(app: &App, explorer: &Explorer) -> Heights {
    let look = Look::current(app.window);
    let count = app.copy_lines(explorer);
    match explorer.copies.page() {
        Page::Folders | Page::Searching(_) => Heights::Same(count, side_line_height(&look)),
        Page::Groups(_) => Heights::Same(count, group_height(&look)),
        Page::Group(results, group) => {
            let twins = 0..count;
            let heights = twins.map(|index| twin_height(app, results, group, index, &look));
            Heights::Each(heights.collect())
        }
    }
}

/// A name, and the two places of a pair.
fn group_height(look: &Look) -> f32 {
    look.px(33.0 + 2.0 * 15.0).round()
}

/// A path, its date, and what there is to know about it.
fn twin_height(app: &App, results: &Results, group: &Group, index: usize, look: &Look) -> f32 {
    let details = 1 + u8::from(known(app, results, group, index).is_some());
    let line = 15.0 * f32::from(look.detail_lines);
    look.px(33.0 + line * f32::from(details)).round()
}

/// What the keys do on a line of the list.
pub fn on_key(app: &App, explorer: &Explorer, line: usize, key: Named) -> Option<Ask> {
    match (explorer.copies.page(), key) {
        (Page::Folders, Named::Space) => {
            let places = app.places_to_search(explorer);
            let place = places.get(line)?;
            if explorer.closed_to_search(place.node).is_some() {
                return None;
            }
            Some(Ask::Folder(place.path.clone()))
        }
        (Page::Folders, Named::Enter) => Some(Ask::Search),
        (Page::Groups(results), Named::Space) => {
            Some(Ask::TickGroup(results.found.groups.get(line)?.number))
        }
        (Page::Groups(results), Named::Enter | Named::ArrowRight) => {
            Some(Ask::OpenGroup(results.found.groups.get(line)?.number))
        }
        (Page::Group(_, group), Named::Space) => {
            Some(Ask::Tick(group.twins.get(line)?.path.clone()))
        }
        (Page::Group(_, group), Named::Enter) => {
            Some(Ask::Keep(group.twins.get(line)?.path.clone()))
        }
        (Page::Group(..), Named::Delete) => Some(Ask::SetAside),
        (Page::Group(..), Named::Backspace | Named::ArrowLeft) => Some(Ask::CloseGroup),
        _ => None,
    }
}

pub fn view<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    size: Size,
    line: usize,
) -> Element<'a, Message> {
    let copies = &explorer.copies;
    match copies.page() {
        Page::Folders => folders(app, explorer, look, size, line),
        Page::Searching(search) => searching(copies, search, look, size.width),
        Page::Groups(results) => groups(app, explorer, results, look, size, line),
        Page::Group(results, group) => one_group(app, results, group, look, size, line),
    }
}

/// Whether the list would lose its place to the sentences around it. They come after its
/// last line then, and scroll with it.
fn is_low(look: &Look, size: Size) -> bool {
    size.height / look.typo.scale < 420.0
}

/// Sentences after the last line of a list.
fn after_the_list<'a>(
    look: &Look,
    texts: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    iced::widget::Column::with_children(texts)
        .spacing(look.px(8.0))
        .padding(Padding::ZERO.top(look.px(10.0)))
        .into()
}

/// The list of the page, scrolled where the user left it.
fn rows<'a>(
    app: &App,
    explorer: &Explorer,
    look: &Look,
    line: impl Fn(usize) -> Element<'a, Message>,
    after: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let rows = Rows {
        id: SIDE,
        heights: heights(app, explorer),
        offset: app.side_offset,
        view: app.window.height,
        has_head: false,
    };
    rows.view_with(look, line, Message::SideScrolled, after)
}

/// Where to look. Nothing is ticked before the user does.
fn folders<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    size: Size,
    line: usize,
) -> Element<'a, Message> {
    let copies = &explorer.copies;
    let look = *look;
    let width = size.width;
    let is_low = is_low(&look, size);
    let places = app.places_to_search(explorer);
    let chosen = copies.folders.iter();
    let tree = explorer.tree();
    let size: u64 = chosen
        .filter_map(|folder| tree.find(folder))
        .map(|node| tree.node(node).size)
        .sum();
    let count = copies.folders.len() as u64;
    let how = || words(&look, t("copies_how"), 13.0, look.muted);
    let limits = || words(&look, t("copies_not_there"), 12.0, look.faint);
    let after = is_low.then(|| after_the_list(&look, [how().into(), limits().into()]));
    let line_of =
        move |index: usize| place(app, explorer, &look, &places[index], width, index, line);
    let list = rows(app, explorer, &look, line_of, after);
    let minima = Copies::MINIMA.map(|minimum| {
        let text = t_with("at_least", &[("size", &wording::size(minimum))]);
        let message = ask(Ask::Minimum(minimum));
        choice(&look, &text, copies.minimum == minimum, message).into()
    });
    let minima = Row::with_children(minima).spacing(look.px(4.0)).wrap();
    let told = if count == 0 {
        t("copies_no_folder").to_string()
    } else {
        t_with(
            "count_and_size",
            &[
                ("count", &wording::count("folders", count)),
                ("size", &wording::size(size)),
            ],
        )
    };
    let search = pill(
        &look,
        t("copies_search"),
        (count > 0).then(|| ask(Ask::Search)),
    );
    let foot = row![
        words(&look, told, 13.0, look.heading).width(Length::Fill),
        search
    ]
    .spacing(look.px(12.0))
    .align_y(Vertical::Center);
    let back = copies
        .results()
        .map(|_| link(&look, t("copies_back"), Some(ask(Ask::BackToResults))));
    column![side_title(&look, t("copies_title"), width)]
        .push((!is_low).then(how))
        .push(list)
        .push(minima)
        .push(foot)
        .push((!is_low).then(limits))
        .push(back)
        .spacing(look.px(10.0))
        .into()
}

fn place<'a>(
    app: &App,
    explorer: &Explorer,
    look: &Look,
    place: &Place,
    width: f32,
    index: usize,
    line: usize,
) -> Element<'a, Message> {
    let tree = explorer.tree();
    let copies = &explorer.copies;
    let size = words(
        look,
        wording::size(tree.node(place.node).size),
        13.0,
        look.heading,
    );
    let room = width - look.px(32.0 + 26.0);
    let is_chosen = copies.looks_in(&place.path);
    let is_own = copies.folders.contains(&place.path);
    let closed = explorer.closed_to_search(place.node);
    let (sign, message): (Element<'a, Message>, _) = if closed.is_some() {
        (lock(look), Message::SideLine(index))
    } else if is_chosen && !is_own {
        // It goes with the folder around it.
        let message = Message::SideLine(index);
        (tick(look, Tick::Yes, message.clone()).into(), message)
    } else {
        let message = ask(Ask::Folder(place.path.clone()));
        let state = if is_chosen { Tick::Yes } else { Tick::No };
        (tick(look, state, message.clone()).into(), message)
    };
    let path = short_path(app, &place.path);
    let about = match closed {
        Some(reason) => t(reason).to_string(),
        None if is_chosen && !is_own => t("copies_place_inside").to_string(),
        None => path,
    };
    let name = explorer.name_of(place.node);
    let content = row![
        sign,
        column![
            row![
                one_line(look, &name, 13.0, look.heading, room - look.px(90.0), true)
                    .width(Length::Fill),
                size,
            ]
            .spacing(look.px(10.0)),
            detail(look, &about, room),
        ]
        .spacing(look.px(1.0))
        .width(Length::Fill),
        space().width(look.px(14.0)),
    ]
    .align_y(Vertical::Center);
    let height = side_line_height(look);
    list_line(look, content, height, index == line, message).into()
}

/// How much of the reading is done, once it is known how much there is.
fn part_done(search: &Searching) -> Option<f32> {
    let progress = search.progress;
    let part = |weight: f32, before: f32| {
        let done = progress.done as f32 / progress.total.max(1) as f32;
        Some(before + weight * done.min(1.0))
    };
    match progress.step {
        Step::Lengths => None,
        // Few bytes each, and the head of a disk has to move for all of them.
        Step::Edges => part(0.1, 0.0),
        Step::Contents => part(0.9, 0.1),
    }
}

fn searching<'a>(
    copies: &Copies,
    search: &Searching,
    look: &Look,
    width: f32,
) -> Element<'a, Message> {
    let progress = search.progress;
    let count = |value| wording::number(value);
    let (step, told) = match progress.step {
        Step::Lengths => (
            t("copies_lengths"),
            wording::count("files_seen", progress.done),
        ),
        Step::Edges => (
            t("copies_edges"),
            t_with(
                "copies_edges_done",
                &[
                    ("done", &count(progress.done)),
                    ("total", &count(progress.total)),
                ],
            ),
        ),
        Step::Contents => (
            t("copies_contents"),
            t_with(
                "copies_contents_done",
                &[
                    ("done", &wording::size(progress.done)),
                    ("total", &wording::size(progress.total)),
                ],
            ),
        ),
    };
    let folders = wording::count("folders", copies.folders.len() as u64);
    let minimum = wording::size(copies.minimum);
    let about = t_with("copies_among", &[("folders", &folders), ("size", &minimum)]);
    column![
        side_title(look, t("copies_title"), width),
        words(look, about, 13.0, look.muted),
        space().height(look.px(14.0)),
        words(look, step, 16.0, look.heading),
        bar(look, part_done(search).unwrap_or(0.0)),
        words(look, told, 13.0, look.muted),
        space().height(look.px(10.0)),
        outline(look, t("stop"), Some(ask(Ask::StopSearch))),
        words(look, t("copies_goes_on"), 12.0, look.faint),
    ]
    .spacing(look.px(10.0))
    .into()
}

/// How far something is.
pub(super) fn bar<'a>(look: &Look, part: f32) -> Element<'a, Message> {
    struct Bar {
        look: Look,
        part: f32,
    }
    impl canvas::Program<Message> for Bar {
        type State = ();

        fn draw(
            &self,
            _state: &(),
            renderer: &iced::Renderer,
            _theme: &iced::Theme,
            bounds: Rectangle,
            _cursor: iced::mouse::Cursor,
        ) -> Vec<canvas::Geometry> {
            let mut frame = Frame::new(renderer, bounds.size());
            let at = Rectangle::with_size(bounds.size());
            controls::bar(&mut frame, &self.look, at, self.part, self.look.accent);
            vec![frame.into_geometry()]
        }
    }
    Canvas::new(Bar { look: *look, part })
        .width(Length::Fill)
        .height(look.px(6.0))
        .into()
}

/// What was found. Nothing is ticked before the user does.
fn groups<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    results: &'a Results,
    look: &Look,
    size: Size,
    line: usize,
) -> Element<'a, Message> {
    let look = *look;
    let width = size.width;
    let is_low = is_low(&look, size);
    let found = &results.found;
    let compared = wording::count("files_compared", found.files);
    let again = link(
        &look,
        t("copies_again"),
        results.sharing.is_none().then(|| ask(Ask::ChooseAgain)),
    );
    let mut notes = Vec::new();
    if found.is_partial {
        notes.push(t("copies_partial").to_string());
    }
    if found.unreadable > 0 {
        notes.push(wording::count("copies_unreadable", found.unreadable));
    }
    let notes =
        (!notes.is_empty()).then(|| words(&look, notes.join(" "), 12.0, look.text_in(look.grown)));
    if found.groups.is_empty() {
        let minimum = wording::size(explorer.copies.minimum);
        let nothing = t_with("copies_nothing", &[("size", &minimum)]);
        return column![
            side_title(&look, t("copies_none"), width),
            words(&look, format!("{nothing} {compared}"), 13.0, look.muted),
        ]
        .push(notes)
        .push(again)
        .spacing(look.px(10.0))
        .into();
    }
    let total = wording::size(results.weight.doubled);
    let told = t_with("copies_take", &[("size", &total)]);
    let about = || words(&look, about_sharing(app, results), 12.0, look.muted);
    let told = || words(&look, format!("{told} {compared}"), 13.0, look.muted);
    let after = is_low.then(|| after_the_list(&look, [told().into(), about().into()]));
    let line_of = move |index: usize| {
        let group = &found.groups[index];
        group_line(app, results, group, &look, width, index == line)
    };
    let list = rows(app, explorer, &look, line_of, after);
    let title = wording::count("copies_groups", found.groups.len() as u64);
    column![side_title(&look, &title, width)]
        .push((!is_low).then(told))
        .push(notes)
        .push(list)
        .push(main_of_groups(results, &look))
        .push((!is_low).then(about))
        .push(ways_of_groups(app, results, &look, again.into()))
        .spacing(look.px(10.0))
        .into()
}

/// Sharing the space of the ticked groups, or how to go on where this cannot be done.
fn main_of_groups<'a>(results: &Results, look: &Look) -> Element<'a, Message> {
    if let Some(sharing) = &results.sharing {
        return progress_of(sharing, look);
    }
    if results.weight.to_share == 0 {
        return words(look, t("copies_open_one"), 13.0, look.heading).into();
    }
    let count = results.ticked.len();
    let told = if count == 0 {
        t("nothing_ticked").to_string()
    } else {
        let count = wording::count("ticked", count as u64);
        let size = wording::size(results.weight.ticked);
        t_with("ticked_at_most", &[("count", &count), ("size", &size)])
    };
    row![
        words(look, told, 13.0, look.heading).width(Length::Fill),
        pill(look, t("share"), (count > 0).then(|| ask(Ask::Share))),
    ]
    .spacing(look.px(12.0))
    .align_y(Vertical::Center)
    .into()
}

/// What sharing is, what it gave, or why it cannot be done.
fn about_sharing(app: &App, results: &Results) -> String {
    let waiting = app.copies_that_wait();
    if waiting > 0 {
        wording::count("copies_wait", waiting)
    } else if results.returned > 0 {
        let size = wording::size(results.returned);
        t_with("share_returned", &[("size", &size)])
    } else if results.weight.to_share > 0 {
        t("share_how").to_string()
    } else {
        why_not_shared(results.found.groups.iter())
    }
}

fn ways_of_groups<'a>(
    app: &App,
    results: &Results,
    look: &Look,
    again: Element<'a, Message>,
) -> Element<'a, Message> {
    let can_tick = results.sharing.is_none() && results.weight.to_share > 0;
    let all = can_tick.then(|| {
        let all = link(look, t("tick_all"), Some(ask(Ask::TickAllGroups)));
        all.into()
    });
    links(
        look,
        all.into_iter()
            .chain([again])
            .chain(waiting_link(app, look)),
    )
}

/// The way to what waits next to the bin.
fn waiting_link<'a>(app: &App, look: &Look) -> Option<Element<'a, Message>> {
    let count = app.waiting.items().len() as u64;
    (count > 0).then(|| {
        let text = wording::count("waiting", count);
        let color = look.text_in(look.accent);
        controls::link_in(look, text, color, Some(Message::ShowBin)).into()
    })
}

fn progress_of<'a>(sharing: &Sharing, look: &Look) -> Element<'a, Message> {
    let part = sharing.done as f32 / sharing.total.max(1) as f32;
    let told = t_with(
        "share_at",
        &[
            ("done", &wording::size(sharing.done)),
            ("total", &wording::size(sharing.total)),
        ],
    );
    row![
        column![words(look, told, 13.0, look.heading), bar(look, part)]
            .spacing(look.px(8.0))
            .width(Length::Fill),
        outline(look, t("stop"), Some(ask(Ask::StopSharing))),
    ]
    .spacing(look.px(14.0))
    .align_y(Vertical::Center)
    .into()
}

/// Why no group can share its space.
fn why_not_shared<'a>(groups: impl Iterator<Item = &'a Group>) -> String {
    if !IS_KNOWN {
        return t("share_not_here").to_string();
    }
    let mut open = groups.filter(|group| !group.is_shared()).peekable();
    if open.peek().is_none() {
        return t("share_all_done").to_string();
    }
    let formats = open
        .map(|group| &group.kept().disk)
        .filter(|disk| !disk.can_share());
    let mut formats: Vec<_> = formats.map(|disk| disk.format.as_str()).collect();
    formats.sort_unstable();
    formats.dedup();
    if formats.is_empty() {
        t("share_other_disk").to_string()
    } else {
        t_with("share_no_format", &[("format", &formats.join(", "))])
    }
}

fn name_of(group: &Group) -> String {
    let path = &group.kept().path;
    wording::visible(path.file_name().unwrap_or(path.as_os_str()))
}

/// The folder of a file, as people write it.
fn folder_of(app: &App, twin: &Twin) -> String {
    let folder = twin.path.parent().unwrap_or(&twin.path);
    short_path(app, folder)
}

fn group_line<'a>(
    app: &App,
    results: &Results,
    group: &Group,
    look: &Look,
    width: f32,
    is_pointed: bool,
) -> Element<'a, Message> {
    let number = group.number;
    let can_share = group.gain_of_sharing() > 0;
    let waiting = group.twins.iter();
    let waiting = waiting.filter(|twin| app.waiting.holding(&twin.path).is_some());
    let sign: Element<'a, Message> = if waiting.count() > 0 {
        waits(look)
    } else if can_share && results.sharing.is_none() {
        let is_ticked = results.ticked.contains(&number);
        let state = if is_ticked { Tick::Yes } else { Tick::No };
        tick(look, state, ask(Ask::TickGroup(number))).into()
    } else {
        space().width(look.px(32.0)).into()
    };
    let room = width - look.px(32.0 + 26.0);
    // What the files take for nothing, or that they do not.
    let (size, color) = if group.is_shared() {
        (t("copies_shared").to_string(), look.muted)
    } else {
        (wording::size(group.doubled()), look.heading)
    };
    let mut twins = group.others();
    let first = folder_of(app, group.kept());
    let second = twins.next().map(|twin| folder_of(app, twin));
    let more = twins.count();
    let second = second.map(|second| {
        if more == 0 {
            return second;
        }
        let more = wording::count("and_more", more as u64);
        let size = look.px(11.0).round();
        fit_in(&second, look.typo.regular, size, room, 1, |second| {
            format!("{second} {more}")
        })
    });
    let place = |text: &str| one_line(look, text, 11.0, look.muted, room, false);
    let content = row![
        sign,
        column![
            row![
                one_line(
                    look,
                    &name_of(group),
                    13.0,
                    look.heading,
                    room - look.px(100.0),
                    true
                )
                .width(Length::Fill),
                words(look, size, 13.0, color),
            ]
            .spacing(look.px(10.0)),
            place(&first),
        ]
        .push(second.map(|second| place(&second)))
        .spacing(look.px(1.0))
        .width(Length::Fill),
        space().width(look.px(14.0)),
    ]
    .align_y(Vertical::Center);
    let message = if is_pointed {
        ask(Ask::OpenGroup(number))
    } else {
        ask(Ask::Point(number))
    };
    list_line(look, content, group_height(look), is_pointed, message).into()
}

/// The files of a group: which one stays, and what to do with the others.
fn one_group<'a>(
    app: &'a App,
    results: &'a Results,
    group: &'a Group,
    look: &Look,
    size: Size,
    line: usize,
) -> Element<'a, Message> {
    let look = *look;
    let width = size.width;
    let explorer = match &app.screen {
        crate::app::Screen::Ready(explorer) => explorer,
        _ => return space().into(),
    };
    let count = wording::count("same_files", group.twins.len() as u64);
    let told = t_with(
        "copies_each",
        &[("count", &count), ("size", &wording::size(group.length))],
    );
    let back = link(&look, t("copies_to_list"), Some(ask(Ask::CloseGroup)));
    let room = width - look.px(150.0);
    let name = one_line(&look, &name_of(group), 20.0, look.heading, room, true);
    let title = row![name.width(Length::Fill), back].align_y(Vertical::Center);

    let gain = group.gain_of_sharing();
    let leaving = results.leaving.len();
    let free = group.gain_of_removing(|twin| results.leaving.contains(&twin.path));
    let labels = |share: &'static str, bin: &str| {
        let bin = match leaving {
            0 => t(bin).to_string(),
            _ => t_with(
                &format!("{bin}_n"),
                &[("n", &wording::number(leaving as u64))],
            ),
        };
        (t(share), bin)
    };
    let whole = labels("share", "copies_to_bin");
    let letters = look.px(15.0).round();
    let taken = |label: &str, font| measure(label, font, letters, f32::MAX).width;
    let both = taken(whole.0, look.typo.bold) + taken(&whole.1, look.typo.regular);
    // Side by side, the buttons leave more room to the list.
    let (share, bin) = if gain > 0 && both + look.px(2.0 * (19.0 + 21.5) + 12.0) > width {
        labels("share_short", "copies_bin_short")
    } else {
        whole
    };
    let to_bin = outline(&look, &bin, (leaving > 0).then(|| ask(Ask::SetAside)));
    let main: Element<'a, Message> = if let Some(sharing) = &results.sharing {
        progress_of(sharing, &look)
    } else if gain > 0 {
        // The first offer: nothing goes away.
        Row::with_children([
            pill(&look, share, Some(ask(Ask::Share))).into(),
            to_bin.into(),
        ])
        .spacing(look.px(12.0))
        .wrap()
        .into()
    } else {
        to_bin.into()
    };
    let shared = if gain > 0 {
        t_with("share_gives", &[("size", &wording::size(gain))])
    } else if group.is_shared() {
        t("share_is_done").to_string()
    } else {
        why_not_shared(std::iter::once(group))
    };
    let removed = if leaving > 0 {
        let waits = wording::count("copies_go", leaving as u64);
        let gives = match free {
            0 => t("copies_free_nothing").to_string(),
            _ => t_with("copies_free", &[("size", &wording::size(free))]),
        };
        format!("{waits} {gives}")
    } else if group.others().any(|twin| twin.stays.is_none()) {
        t("copies_tick").to_string()
    } else if group.kept().stays.is_none() {
        t("copies_none_goes_yet").to_string()
    } else {
        t("copies_none_goes").to_string()
    };
    let removed = (leaving > 0 || !group.is_shared()).then_some(removed);
    let about = std::iter::once(shared).chain(removed);
    let about = about.map(|text| words(&look, text, 12.0, look.muted).into());
    let told = words(&look, told, 13.0, look.muted);
    // Where one click for each of them would be tedious.
    let several = app.free_to_go(group).nth(1).is_some() && results.sharing.is_none();
    let all = several.then(|| {
        let are_ticked = app
            .free_to_go(group)
            .all(|twin| results.leaving.contains(&twin.path));
        let text = t(if are_ticked {
            "copies_untick"
        } else {
            "copies_tick_others"
        });
        link(&look, text, Some(ask(Ask::TickOthers))).into()
    });
    let ways: Vec<_> = all.into_iter().chain(waiting_link(app, &look)).collect();
    let ways = (!ways.is_empty()).then(|| links(&look, ways));
    let line_of = |index: usize| twin_line(app, results, group, &look, width, index, index == line);
    if is_low(&look, size) {
        let after = std::iter::once(told.into()).chain(about);
        let list = rows(
            app,
            explorer,
            &look,
            line_of,
            Some(after_the_list(&look, after)),
        );
        return column![title, list]
            .push(ways)
            .push(main)
            .spacing(look.px(10.0))
            .into();
    }
    let list = rows(app, explorer, &look, line_of, None);
    let about = iced::widget::Column::with_children(about).spacing(look.px(4.0));
    column![title, told, list]
        .push(ways)
        .push(main)
        .push(about)
        .spacing(look.px(10.0))
        .into()
}

fn twin_line<'a>(
    app: &App,
    results: &Results,
    group: &Group,
    look: &Look,
    width: f32,
    index: usize,
    is_pointed: bool,
) -> Element<'a, Message> {
    let twin = &group.twins[index];
    let is_kept = index == group.kept;
    let is_waiting = app.waiting.holding(&twin.path).is_some();
    let point = Message::SideLine(index);
    let (sign, message): (Element<'a, Message>, _) = if is_kept {
        (kept_sign(look), point)
    } else if is_waiting {
        (waits(look), point)
    } else if twin.stays.is_some() {
        (lock(look), point)
    } else {
        let is_ticked = results.leaving.contains(&twin.path);
        let state = if is_ticked { Tick::Yes } else { Tick::No };
        let message = ask(Ask::Tick(twin.path.clone()));
        (tick(look, state, message.clone()).into(), message)
    };
    let room = width - look.px(32.0 + 26.0);
    let modified = twin.stamp.modified.map(wording::seconds);
    let day = modified.map_or(t("unknown_date").to_string(), |date| {
        wording::whole_day(date)
    });
    let is_oldest = || {
        let mut others = group.twins.iter().enumerate();
        others.all(|(other, one)| other == index || one.stamp.modified > twin.stamp.modified)
    };
    let short = t_with("modified_on", &[("day", &day)]);
    let long = if is_oldest() {
        format!("{short} {}", t("copies_oldest"))
    } else {
        short.clone()
    };
    let side = look.px(112.0);
    let role: Element<'a, Message> = if is_kept {
        words(look, t("copies_kept"), 12.0, look.text_in(look.accent)).into()
    } else if is_waiting {
        space().into()
    } else {
        let message = ask(Ask::Keep(twin.path.clone()));
        let keep = link(look, t("copies_keep"), Some(message)).tab_stop(false);
        keep.padding(0.0).into()
    };
    let date = whole_detail(look, [&long, &short], room - side);
    let about = known(app, results, group, index).map(|known| {
        let color = match known {
            Known::Trouble(_) => look.text_in(look.grown),
            _ => look.muted,
        };
        detail(look, &known.message(), room).color(color)
    });
    let path = short_path(app, &twin.path);
    let content = row![
        sign,
        column![
            one_line(look, &path, 13.0, look.heading, room, true),
            row![
                detail(look, &date, room - side).width(room - side),
                space().width(Length::Fill),
                role,
            ],
        ]
        .push(about)
        .spacing(look.px(1.0))
        .width(Length::Fill),
        space().width(look.px(14.0)),
    ]
    .align_y(Vertical::Center);
    let height = twin_height(app, results, group, index, look);
    list_line(look, content, height, is_pointed, message).into()
}

/// What there is to know about a file of the group.
enum Known<'a> {
    /// It could not share its space.
    Trouble(&'a Trouble),
    Waits,
    Stays(Stays),
    SharesItsBlocks,
}

impl Known<'_> {
    fn message(&self) -> String {
        match self {
            Self::Trouble(trouble) => trouble.message(),
            Self::Waits => t("waits_here").to_string(),
            Self::Stays(stays) => stays.message().to_string(),
            Self::SharesItsBlocks => t("copies_shares_it").to_string(),
        }
    }
}

/// Asked for every file of the group and each frame, to know the heights: no text here.
fn known<'a>(app: &App, results: &'a Results, group: &Group, index: usize) -> Option<Known<'a>> {
    let twin = &group.twins[index];
    if let Some(trouble) = results.troubles.get(&twin.path) {
        Some(Known::Trouble(trouble))
    } else if app.waiting.holding(&twin.path).is_some() {
        Some(Known::Waits)
    } else if index == group.kept {
        None
    } else if let Some(stays) = twin.stays {
        Some(Known::Stays(stays))
    } else {
        let shares = twin.blocks == group.kept().blocks;
        shares.then_some(Known::SharesItsBlocks)
    }
}

/// In the place of a box: this file stays.
fn kept_sign<'a>(look: &Look) -> Element<'a, Message> {
    let sign = words(look, "\u{f005}", 13.0, look.text_in(look.accent))
        .font(colony_ui::fonts::glyph_font())
        .align_x(iced::alignment::Horizontal::Center)
        .width(look.px(32.0));
    container(sign).padding(Padding::ZERO).into()
}

/// The centre while the groups are on screen: what they take for nothing.
pub fn centre(explorer: &Explorer) -> Option<Centre> {
    let size = match explorer.copies.page() {
        Page::Folders | Page::Searching(_) => return None,
        Page::Groups(results) => results.weight.doubled,
        Page::Group(_, group) => group.doubled(),
    };
    Some(Centre {
        label: t("copies_double").to_string(),
        size: wording::amount(size),
        hint: t("hint_up").to_string(),
        ..Centre::default()
    })
}

/// Whether a part has nothing to do with what is on the right.
pub fn is_dimmed(explorer: &Explorer, node: NodeId) -> bool {
    let tree = explorer.tree();
    let is_in =
        |node: NodeId, above: NodeId| node == above || tree.ancestors(node).any(|one| one == above);
    match explorer.copies.page() {
        Page::Folders | Page::Searching(_) => {
            let folders = &explorer.copies.folders;
            let mut chosen = folders.iter().filter_map(|folder| tree.find(folder));
            !folders.is_empty() && !chosen.any(|one| is_in(node, one) || is_in(one, node))
        }
        Page::Groups(results) => !results.found.groups.is_empty() && !results.is_about(node),
        Page::Group(results, _) => !results.is_about(node),
    }
}

/// An end of a line, before its place in its part is known.
struct End {
    slice: usize,
    /// The part at the other end.
    other: usize,
}

/// The lines between the parts that hold the same file: from the one that stays to each
/// of the others. Then the parts that the chosen ones are about.
pub fn ties(
    app: &App,
    explorer: &Explorer,
    slices: &[Slice<NodeId>],
) -> (Vec<Tie>, HashSet<NodeId>) {
    let (groups, pointed): (Vec<&Group>, Option<u32>) = match explorer.copies.page() {
        Page::Folders | Page::Searching(_) => return (Vec::new(), HashSet::new()),
        Page::Group(_, group) => (vec![group], Some(group.number)),
        Page::Groups(results) => {
            let all = &results.found.groups;
            let line = match app.side {
                crate::app::Side::Copies(line) => all.get(line),
                _ => None,
            };
            let first = all.iter().take(MOST_TIES);
            let others = first.filter(|group| line.is_none_or(|line| line.number != group.number));
            // The chosen one last, over the others.
            (others.chain(line).collect(), line.map(|line| line.number))
        }
    };
    let tree = explorer.tree();
    let places: HashMap<NodeId, usize> = slices
        .iter()
        .enumerate()
        .map(|(index, slice)| (slice.what, index))
        .collect();
    let place = |twin: &Twin| {
        let file = twin.node?;
        let mut around = std::iter::once(file).chain(tree.ancestors(file));
        around.find_map(|node| places.get(&node).copied())
    };
    let mut ends = Vec::new();
    let mut about = Vec::new();
    for group in groups {
        let is_pointed = pointed == Some(group.number);
        let Some(kept) = place(group.kept()) else {
            continue;
        };
        // One line for all the files that two parts share.
        let mut parts = HashSet::new();
        for twin in group.others() {
            let drawn = if is_pointed { parts.len() } else { about.len() };
            if drawn >= MOST_TIES {
                break;
            }
            let Some(other) = place(twin).filter(|other| parts.insert(*other)) else {
                continue;
            };
            ends.push(End { slice: kept, other });
            ends.push(End {
                slice: other,
                other: kept,
            });
            about.push(group);
        }
    }
    let angles = spread(slices, &ends);
    let mut tied = HashSet::new();
    let ties = about
        .into_iter()
        .enumerate()
        .map(|(index, group)| {
            let own = 2 * index..2 * index + 2;
            let chosen = pointed == Some(group.number);
            if chosen {
                tied.extend(ends[own.clone()].iter().map(|end| slices[end.slice].what));
            }
            Tie {
                ends: [angles[own.start], angles[own.start + 1]],
                number: group.number,
                chosen,
                centre: Centre {
                    label: name_of(group),
                    size: wording::amount(group.length),
                    ..Centre::default()
                },
            }
        })
        .collect();
    (ties, tied)
}

/// Gives each end a place of its own along its part, in an order where few lines cross:
/// the first ones go to the parts that are the furthest clockwise.
fn spread(slices: &[Slice<NodeId>], ends: &[End]) -> Vec<f32> {
    let mut angles = vec![0.0; ends.len()];
    let mut by_slice: HashMap<usize, Vec<usize>> = HashMap::new();
    for (index, end) in ends.iter().enumerate() {
        by_slice.entry(end.slice).or_default().push(index);
    }
    for (slice, mut own) in by_slice {
        let slice = &slices[slice];
        let turn = |end: &usize| {
            let other = &slices[ends[*end].other];
            (other.middle() - slice.middle()).rem_euclid(TAU)
        };
        own.sort_by(|a, b| turn(b).total_cmp(&turn(a)));
        let count = own.len() as f32;
        for (place, end) in own.into_iter().enumerate() {
            let part = (place as f32 + 0.5) / count;
            angles[end] = slice.start + slice.sweep * (0.08 + 0.84 * part);
        }
    }
    angles
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::demo;

    #[test]
    fn each_line_has_its_own_place_on_a_part() {
        let explorer = demo::explorer(demo::report(true));
        let slices = explorer.rings().slices;
        // Three lines from the first part: two to the second one, one to the third.
        let end = |slice, other| End { slice, other };
        let ends = [
            end(0, 1),
            end(1, 0),
            end(0, 1),
            end(1, 0),
            end(0, 2),
            end(2, 0),
        ];
        let angles = spread(&slices, &ends);
        for (end, angle) in ends.iter().zip(&angles) {
            let slice = &slices[end.slice];
            assert!((slice.start..slice.start + slice.sweep).contains(angle));
        }
        let [one, _, two, _, three, _] = angles[..] else {
            panic!("six ends");
        };
        assert!(one != two && two != three);
        // Clockwise, the third part comes after the second: its line starts first.
        assert!(three < one.min(two));
        // Alone, it is in the middle.
        assert!((angles[5] - slices[2].middle()).abs() < 1e-4);
    }
}
