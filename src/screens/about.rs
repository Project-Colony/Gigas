//! The call-out: what the chosen part is, how it changed, and what can go.

use crate::app::explorer::{About, Explorer, Filter, Stage};
use crate::app::{App, Message};
use crate::engine::bin::Refusal;
use crate::engine::history::Change;
use crate::engine::tree::Kind;
use crate::i18n::{t, t_with};
use crate::screens::with_short_paths;
use crate::ui::controls::{
    beside_links, bold, lines_of_links, link, links, one_line, pill, scroll, words,
};
use crate::ui::fit::{fit, measure};
use crate::ui::{Look, chart};
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::{column, container, rich_text, row, space, span, text};
use iced::{Element, Length, Size};

pub fn view<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    size: Size,
) -> Element<'a, Message> {
    let content = match explorer.about() {
        Some(about) => chosen(app, explorer, about, look, size),
        None => empty(explorer, look),
    };
    scroll(look, content).height(Length::Fill).into()
}

/// Nothing to choose: an empty folder, or no file for the filters.
fn empty<'a>(explorer: &Explorer, look: &Look) -> Element<'a, Message> {
    let folder = explorer.tree().node(explorer.folder());
    let (sentence, way_out) = if explorer.stage == Stage::LargeFiles {
        let reset = link(
            look,
            t("reset_filters"),
            Some(Message::Filter(Filter::default())),
        );
        let is_filtered = explorer.filter() != Filter::default();
        (
            no_file_matches(explorer.filter()),
            is_filtered.then_some(reset),
        )
    } else {
        let sentence = if folder.small_files > 0 {
            let files = wording::count("small_files", u64::from(folder.small_files));
            let size = wording::size(folder.small_size);
            t_with("only_small_files", &[("files", &files), ("size", &size)])
        } else {
            t("folder_is_empty").to_string()
        };
        (sentence, Some(link(look, t("go_up"), Some(Message::Up))))
    };
    let texts = column![
        bold(look, t("nothing_here"), 26.0, look.heading),
        words(look, sentence, 15.0, look.muted),
        space().height(look.px(6.0)),
    ]
    .spacing(look.px(10.0));
    column![beside_links(look, texts)].push(way_out).into()
}

/// Why the list of large files is empty.
pub fn no_file_matches(filter: Filter) -> String {
    let size = wording::size(filter.minimum);
    let key = if filter.days.is_some() {
        "no_old_file"
    } else {
        "no_large_file"
    };
    t_with(key, &[("size", &size)])
}

fn chosen<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    about: &'a About,
    look: &Look,
    Size { width, height }: Size,
) -> Element<'a, Message> {
    let tree = explorer.tree();
    let node = tree.node(about.node);
    let grown = about.grown;
    let sentence = change_sentence(explorer, about);
    let (fact, follows) = explanation(app, explorer, about);

    let color = if grown {
        look.text_in(look.grown)
    } else {
        look.muted
    };
    // What the rest needs, in pixels of the design. The chart takes what is
    // left, so that a longer sentence does not push the actions out of sight.
    let lines = |text: &str, size: f32| {
        let size = look.px(size).round();
        let taken = measure(text, look.typo.regular, size, width).height;
        (taken / (size * 1.3)).round()
    };
    let paragraph = lines(&format!("{fact} {follows}"), 15.0);
    // The folder stays, and what it holds is free: the rest is as usual.
    let is_shell = about
        .locked
        .as_ref()
        .is_some_and(Refusal::spares_the_content);
    let note_room = width - look.px(18.0);
    let note = is_shell.then(|| t("only_its_content"));
    let note_height = note.map_or(0.0, |note| {
        let size = look.px(12.0).round();
        let taken = measure(note, look.typo.regular, size, note_room).height;
        taken / look.typo.scale + 9.0
    });
    let (title, title_height) = title(explorer, about, look, width);
    let rest = 19.0
        + title_height / look.typo.scale
        + 21.0 * lines(&sentence, 16.0)
        + chart::DATES
        + 24.0
        + 24.0 * paragraph
        + note_height;
    let actions = actions(app, explorer, about);
    let labels: Vec<_> = actions.iter().map(|(label, _)| *label).collect();
    let is_elsewhere = matches!(node.kind, Kind::Mount | Kind::Subvolume);
    let has_pill = !about.caches.is_empty() || is_elsewhere;
    let actions_height =
        if has_pill { 72.0 } else { 14.0 } + 27.0 * f32::from(lines_of_links(look, &labels, width));
    let room = height / look.typo.scale - rest - actions_height;
    let has_chart = about.points.len() > 1 && room >= *chart::HEIGHT.start();

    let mut content = column![title, space().height(look.px(6.0))];
    content = content.push(words(look, sentence, 16.0, color));
    if has_chart {
        let color = if grown {
            look.grown
        } else {
            look.tint_strong()
        };
        content = content.push(space().height(look.px(13.0)));
        content = content.push(chart::chart(
            look,
            about.points.clone(),
            color,
            room.min(*chart::HEIGHT.end()),
            app.now,
        ));
        content = content.push(space().height(look.px(24.0)));
    } else {
        content = content.push(space().height(look.px(16.0)));
    }

    // One paragraph in two colours: the fact, then what follows from it.
    let part = |text: String, color| {
        span(text)
            .size(look.px(15.0).round())
            .font(look.typo.regular)
            .color(color)
    };
    content = content.push(
        rich_text::<(), Message, _, _>([
            part(fact, look.heading),
            part(" ".to_string(), look.muted),
            part(follows, look.muted),
        ])
        .line_height(text::LineHeight::Relative(1.6))
        .width(Length::Fill),
    );
    if let Some(note) = note {
        let sign = words(look, "\u{f023}", 11.0, look.faint)
            .font(colony_ui::fonts::glyph_font())
            .width(look.px(18.0));
        let note = words(look, note, 12.0, look.faint).width(Length::Fill);
        content = content.push(space().height(look.px(9.0)));
        content = content.push(row![sign, note].align_y(Vertical::Top));
    }

    if !about.caches.is_empty() {
        content = content.push(space().height(look.px(17.0)));
        content = content.push(pill(look, t("see_what_can_go"), Some(Message::ShowCaches)));
        content = content.push(space().height(look.px(8.0)));
    } else {
        content = content.push(space().height(look.px(14.0)));
    }
    if is_elsewhere {
        let read_too = Message::ReadToo(about.node);
        content = content.push(pill(look, t("read_too"), Some(read_too)));
        content = content.push(space().height(look.px(8.0)));
    }

    let actions = actions
        .into_iter()
        .map(|(label, message)| link(look, label, Some(message)).into());
    column![beside_links(look, content), links(look, actions)].into()
}

/// What can be done with the chosen part, besides the main button. Where lines are
/// ticked, the button under them is the way to the bin.
fn actions(app: &App, explorer: &Explorer, about: &About) -> Vec<(&'static str, Message)> {
    let path = explorer.tree().path(about.node);
    let mut choices = app.choices(explorer, about.node, &path);
    if !explorer.ticked().is_empty() {
        choices.retain(|(_, message)| !matches!(message, Message::SetAside(_)));
    }
    choices
}

/// The name, and the folder it is in when that is not the one on screen, with
/// the height they take. A long name is written smaller, on two lines.
fn title<'a>(
    explorer: &Explorer,
    about: &About,
    look: &Look,
    width: f32,
) -> (Element<'a, Message>, f32) {
    const SMALL: f32 = 12.0;
    let tree = explorer.tree();
    let name = wording::visible(tree.name(about.node));
    let parent = tree
        .parent(about.node)
        .filter(|parent| *parent != explorer.folder())
        .map(|parent| {
            let folder = wording::visible(tree.name(parent));
            t_with("inside", &[("folder", &folder)])
        });
    let wide =
        |text: &str, font, size: f32| measure(text, font, look.px(size).round(), f32::MAX).width;
    let gap = look.px(10.0);
    let beside = parent
        .as_ref()
        .map_or(0.0, |parent| wide(parent, look.typo.regular, SMALL) + gap);
    let parent = parent.map(|parent| one_line(look, &parent, SMALL, look.muted, width, false));

    if wide(&name, look.typo.bold, 26.0) + beside <= width {
        let parent = parent
            .map(|parent| container(parent).padding(iced::Padding::ZERO.bottom(look.px(6.0))));
        let line = row![bold(look, name, 26.0, look.heading)]
            .push(parent)
            .spacing(gap)
            .align_y(Vertical::Bottom);
        return (line.into(), look.px(34.0));
    }
    let size = look.px(17.0).round();
    let name = fit(&name, look.typo.bold, size, width, 2);
    let lines = (measure(&name, look.typo.bold, size, width).height / (size * 1.3)).round();
    let height = look.px(22.0) * lines + parent.as_ref().map_or(0.0, |_| look.px(18.0));
    let name = bold(look, name, 17.0, look.heading).wrapping(text::Wrapping::WordOrGlyph);
    let lines = column![name].push(parent).spacing(look.px(2.0));
    (lines.into(), height)
}

/// What happened since the analysis before.
fn change_sentence(explorer: &Explorer, about: &About) -> String {
    let history = &explorer.report().history;
    let node = explorer.tree().node(about.node);
    let span = |from| wording::within(from, explorer.report().date);
    match (about.change, history.previous_date()) {
        (Some(Change::Grown(gain)), Some(from)) => t_with(
            "has_grown",
            &[("size", &wording::size(gain)), ("span", &span(from))],
        ),
        (Some(Change::Shrunk(loss)), Some(from)) => t_with(
            "has_shrunk",
            &[("size", &wording::size(loss)), ("span", &span(from))],
        ),
        (Some(Change::Appeared), Some(_)) => {
            t_with("has_appeared", &[("size", &wording::size(node.size))])
        }
        (Some(Change::Same), Some(from)) => t_with("is_the_same", &[("span", &span(from))]),
        (_, None) => t_with("takes_first", &[("size", &wording::size(node.size))]),
        _ => t_with("takes", &[("size", &wording::size(node.size))]),
    }
}

/// A fact about the chosen part, and what follows from it.
fn explanation(app: &App, explorer: &Explorer, about: &About) -> (String, String) {
    let node = explorer.tree().node(about.node);
    let modified = explorer.modified(about.node);
    let ago = wording::ago(modified, app.now);
    match node.kind {
        Kind::Mount => return (t("other_disk").into(), t("other_disk_after").into()),
        Kind::Subvolume => return (t("subvolume").into(), t("other_disk_after").into()),
        Kind::CountedElsewhere => {
            return (t("counted_elsewhere").into(), t("frees_nothing").into());
        }
        Kind::SharedFile => return (t("shared_file").into(), t("frees_nothing").into()),
        Kind::Folder | Kind::File => {}
    }
    match &about.locked {
        Some(Refusal::Building) => {
            return (t("is_building").into(), Refusal::Building.message());
        }
        Some(refusal) if !refusal.spares_the_content() => {
            let reason = with_short_paths(app, &refusal.message());
            return (t("is_protected").into(), reason);
        }
        _ => {}
    }
    if let Some((rule, size)) = about.caches.first() {
        return (
            t_with(rule.source_key(), &[("size", &wording::size(*size))]),
            t(rule.remade_key()).to_string(),
        );
    }
    if node.is_folder() {
        let files = wording::count("files", u64::from(node.files)) + ".";
        return (files, t_with("changed", &[("ago", &ago)]));
    }
    let day = wording::whole_day(modified);
    (
        t_with("modified_on", &[("day", &day)]),
        t_with("that_is", &[("ago", &ago)]),
    )
}
