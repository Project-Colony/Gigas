//! The call-out: what the chosen part is, how it changed, and what can go.

use crate::app::explorer::{About, Explorer, Filter, Stage};
use crate::app::{App, Message};
use crate::engine::bin::Refusal;
use crate::engine::culprit::Culprit;
use crate::engine::history::{Change, RECORDED_SIZE, Why};
use crate::engine::steam;
use crate::engine::trash;
use crate::engine::tree::Kind;
use crate::i18n::{t, t_with};
use crate::screens::{caches, find, past, short_path, start_name, with_short_paths};
use crate::ui::chart::Chart;
use crate::ui::controls::{
    LINK_SIDE, beside_links, bold, choice, lines_of_links, link, link_in, links, one_line, pill,
    scroll, words,
};
use crate::ui::fit::{fit, fit_in, measure};
use crate::ui::{Look, Plan, chart};
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::{column, container, rich_text, row, space, span, text};
use iced::{Element, Length, Size};

/// The explanation of the chosen part. `in_foot`: its commands go to the foot of the
/// page, and come back with it.
pub fn view<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    size: Size,
    in_foot: bool,
) -> (Element<'a, Message>, Vec<(String, Message)>) {
    let (content, foot) = match explorer.about() {
        _ if let Some(finding) = find::instead(app, look) => {
            (beside_links(look, finding), Vec::new())
        }
        Some(about) => chosen(app, explorer, about, look, size, in_foot),
        None => (empty(explorer, look), Vec::new()),
    };
    (scroll(look, content).height(Length::Fill).into(), foot)
}

/// The middle of the sentence about growth on the page beside the dial, in the
/// window: where the leader ends. It follows the head of [`chosen`].
pub fn growth_line(app: &App, explorer: &Explorer, look: &Look, plan: &Plan) -> Option<f32> {
    let about = explorer.about()?;
    if find::instead(app, look).is_some() {
        return None;
    }
    let margins = super::page::margins(look, plan);
    let width = super::page::inner(look, plan, plan.side, true).width - look.px(LINK_SIDE);
    let (_, title_height) = title(explorer, about, look, width);
    let sentence = look.px(16.0).round() * 1.3;
    Some(plan.side.y + margins.top + title_height + look.px(6.0) + sentence / 2.0)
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
    in_foot: bool,
) -> (Element<'a, Message>, Vec<(String, Message)>) {
    let is_past = explorer.travel().is_some();
    let now = today(app, explorer, about, look, width);
    let color = if about.grown && !is_past {
        look.text_in(look.grown)
    } else {
        look.muted
    };
    // What the rest needs, in pixels of the design. The chart takes what is
    // left, so that a longer sentence does not push the actions out of sight.
    let high = |text: &str, size: f32, width: f32| {
        let size = look.px(size).round();
        measure(text, look.typo.regular, size, width).height / look.typo.scale
    };
    let lines = |text: &str, size: f32| {
        let line = look.px(size).round() * 1.3 / look.typo.scale;
        (high(text, size, width) / line).round()
    };
    let is_asked = app.asks_for_daily();
    // The question takes the place of the note, and leaves the button in sight.
    let note_room = width - look.px(18.0);
    let above = |texts: &Texts| {
        21.0 * lines(&texts.sentence, 16.0) + behind_height(look, &texts.behind, width)
    };
    let below = |texts: &Texts, gaps: Gaps| {
        let paragraph = lines(&format!("{} {}", texts.fact, texts.follows), 15.0);
        let note = match texts.note.filter(|_| !is_asked) {
            Some(note) => high(note, 12.0, note_room) + gaps.note,
            None => 0.0,
        };
        let labels: Vec<_> = texts.links.iter().map(|(label, _)| &**label).collect();
        let link_lines = if in_foot {
            0.0
        } else {
            27.0 * f32::from(lines_of_links(look, &labels, width))
        };
        24.0 * paragraph
            + note
            + if texts.button.is_some() {
                gaps.button + 47.0 + gaps.links
            } else {
                14.0
            }
            + link_lines
    };
    let question_height = if is_asked {
        high(&why_every_day(app, explorer), 12.0, width) + 83.0
    } else {
        0.0
    };
    let (title, title_height) = title(explorer, about, look, width);

    // The chart stays where it is on the way to the past, at the same height, or
    // the handle would leave the hand: there is room for both from the start.
    let above_now = above(&now);
    let height_now = |gaps| above_now + below(&now, gaps) + question_height;
    let height_of = |past: &Texts, gaps| above_now.max(above(past)) + below(past, gaps);
    let first = about.points.first().map(|point| point.column);
    let then = first.map(|first| in_the_past(app, explorer, about, first));
    let room = |gaps: Gaps| {
        let height_then = then.as_ref().map_or(0.0, |then| height_of(then, gaps));
        let rest = 6.0 + title_height / look.typo.scale + gaps.chart + chart::DATES + gaps.text;
        // What was measured line by line is a little less than what is laid out.
        height / look.typo.scale - rest - height_now(gaps).max(height_then) - 4.0
    };
    // A low window is closer together before it scrolls.
    let least = *chart::HEIGHT.start();
    let gaps = if room(Gaps::WIDE) < least {
        Gaps::CLOSE
    } else {
        Gaps::WIDE
    };
    let room = room(gaps);
    // Without room for all, the whole of it scrolls, today and in the past.
    let scrolls = room < least;
    let height_now = height_now(gaps);
    let (texts, lower, end) = match explorer.travel() {
        Some(travel) => {
            let past = in_the_past(app, explorer, about, travel.column);
            let lower = (above_now - above(&past)).max(0.0);
            let end = (height_now - height_of(&past, gaps)).max(0.0);
            (past, lower, if scrolls { end } else { 0.0 })
        }
        None => (now, 0.0, 0.0),
    };
    let behind = behind(look, texts.behind);
    let question = (is_asked && !is_past).then(|| daily_question(app, explorer, look));
    let note = texts.note.filter(|_| !is_asked);

    let mut content = column![];
    if about.points.len() > 2 {
        let room = room.clamp(least, *chart::HEIGHT.end());
        content = content.push(space().height(look.px(gaps.chart + lower)));
        content = content.push(curve(app, explorer, about, look, room));
        content = content.push(space().height(look.px(gaps.text)));
    } else {
        content = content.push(space().height(look.px(gaps.text)));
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
            part(texts.fact, look.heading),
            part(" ".to_string(), look.muted),
            part(texts.follows, look.muted),
        ])
        .line_height(text::LineHeight::Relative(1.6))
        .width(Length::Fill),
    );
    if let Some(note) = note {
        let sign = words(look, "\u{f023}", 11.0, look.faint)
            .font(colony_ui::fonts::glyph_font())
            .width(look.px(18.0));
        let note = words(look, note, 12.0, look.faint).width(Length::Fill);
        content = content.push(space().height(look.px(gaps.note)));
        content = content.push(row![sign, note].align_y(Vertical::Top));
    }
    if let Some((label, message)) = texts.button {
        content = content.push(space().height(look.px(gaps.button)));
        content = content.push(pill(look, &label, Some(message)));
        content = content.push(space().height(look.px(gaps.links)));
    } else {
        content = content.push(space().height(look.px(14.0)));
    }

    let (foot, inline) = if in_foot {
        (texts.links, Vec::new())
    } else {
        (Vec::new(), texts.links)
    };
    let links_below = inline
        .into_iter()
        .map(|(label, message)| link(look, label, Some(message)).into());
    let head = column![
        title,
        space().height(look.px(6.0)),
        words(look, texts.sentence, 16.0, color)
    ];
    let content = column![
        beside_links(look, head),
        behind,
        beside_links(look, content),
        links(look, links_below),
    ]
    // Last: the main button stays in sight in a low window.
    .push(question.map(|question| {
        let question = column![space().height(look.px(16.0)), question];
        beside_links(look, question)
    }))
    .push(space().height(look.px(end)))
    .into();
    (content, foot)
}

/// The free lines between the parts of the call-out, in pixels of the design.
#[derive(Clone, Copy)]
struct Gaps {
    chart: f32,
    text: f32,
    note: f32,
    button: f32,
    links: f32,
}

impl Gaps {
    const WIDE: Self = Self {
        chart: 13.0,
        text: 16.0,
        note: 9.0,
        button: 17.0,
        links: 8.0,
    };
    /// For a low window.
    const CLOSE: Self = Self {
        chart: 8.0,
        text: 9.0,
        note: 5.0,
        button: 10.0,
        links: 3.0,
    };
}

/// What the call-out says, from top to bottom.
struct Texts {
    sentence: String,
    behind: Behind,
    fact: String,
    follows: String,
    /// With a lock in front of it.
    note: Option<&'static str>,
    button: Option<(String, Message)>,
    links: Vec<(String, Message)>,
}

/// The lines under the first sentence.
enum Behind {
    Nothing,
    Words(String),
    /// Folders to go to, and words that lead to nothing. Each one with whether it
    /// is about growth.
    Ways(Vec<(String, bool, Option<Message>)>),
}

fn today(app: &App, explorer: &Explorer, about: &About, look: &Look, width: f32) -> Texts {
    let (fact, follows) = explanation(app, explorer, about);
    let tree = explorer.tree();
    let kind = tree.node(about.node).kind;
    let path = || tree.path(about.node);
    let is_a_game = kind == Kind::Folder;
    let game = is_a_game
        .then(|| explorer.steam().game_in(&path()))
        .flatten();
    // The folder stays, and what it holds is free: the rest is as usual.
    let is_shell = about
        .locked
        .as_ref()
        .is_some_and(Refusal::spares_the_content);
    let button = if kind == Kind::LeftOut {
        Some(("count_again", Message::CountAgain(path())))
    } else if app.is_read_now(explorer, about.node) {
        None
    } else if explorer.is_thrown_away(about.node) {
        Some(("see_the_bin", Message::ShowContents))
    } else if kind == Kind::Gone || explorer.has_changed(about.node) {
        Some(("read_again", Message::ReadAgain(vec![path()])))
    } else if explorer.is_partial() {
        Some(("analyse_again", Message::AnalyseAgain))
    } else if let Some(game) = game {
        Some(("uninstall", Message::Uninstall(game)))
    } else if kind.is_elsewhere() {
        Some(("read_too", Message::ReadToo(about.node)))
    } else {
        (!about.caches.is_empty()).then_some(("see_what_can_go", Message::ShowCaches))
    };
    let actions = actions(app, explorer, about).into_iter();
    let links = actions.map(|(label, message)| (label.to_string(), message));
    // The sentence names that day.
    let compared = explorer.is_chosen_day().then(|| {
        let label = t("compare_as_usual").to_string();
        (label, Message::CompareWith(None))
    });
    Texts {
        sentence: change_sentence(app, explorer, about),
        behind: reasons(app, explorer, about, look, width),
        fact,
        follows,
        note: is_shell.then(|| t("only_its_content")),
        button: button.map(|(key, message)| (t(key).to_string(), message)),
        links: links.chain(compared).collect(),
    }
}

/// The same for a day of the past.
fn in_the_past(app: &App, explorer: &Explorer, about: &About, column: usize) -> Texts {
    let (sentence, difference) = past::sentences(app, explorer, about, column);
    // Not under the sentence, where today may have no line: the chart would move.
    let fact = difference.unwrap_or_else(|| t("past_fact").to_string());
    let is_compared = explorer.baseline().map(|since| since.column) == Some(column);
    Texts {
        sentence,
        behind: Behind::Nothing,
        fact,
        follows: t(if is_compared {
            "past_is_compared"
        } else {
            "past_after"
        })
        .to_string(),
        note: None,
        button: (!is_compared).then(|| {
            (
                t("compare_with_day").to_string(),
                Message::CompareWith(Some(column)),
            )
        }),
        links: vec![(t("back_to_today").to_string(), Message::BackToToday)],
    }
}

/// What is behind the change, or why there is none to tell. Without a chart, the
/// other analysis is here.
fn reasons(app: &App, explorer: &Explorer, about: &About, look: &Look, width: f32) -> Behind {
    let tree = explorer.tree();
    // Only the path of a sentence is cut.
    let with_path = |path: &str, sentence: &dyn Fn(&str) -> String| {
        let (font, size) = (look.typo.regular, look.px(12.0).round());
        // Less the scrollbar, which comes when the window is low.
        let width = width - 2.0 * look.px(LINK_SIDE) - 12.0;
        fit_in(path, font, size, width, 1, sentence)
    };
    if let Some((path, why)) = &about.uneven {
        let key = match why {
            Why::LeftOut => "uneven_left_out",
            Why::Unreadable => "uneven_unreadable",
        };
        let name = wording::visible(path.file_name().unwrap_or(path.as_os_str()));
        return Behind::Words(t_with(key, &[("name", &name)]));
    }
    let way = |label: String, grown, node| (label, grown, Some(Message::GoTo(node)));
    let mut ways = Vec::new();
    match &about.culprit {
        Some(Culprit::One(node, gain)) => {
            let path = tree.path(*node);
            let whole = tree.path(about.node);
            let path = wording::visible(path.strip_prefix(&whole).unwrap_or(&path));
            let size = wording::size(*gain);
            let label = with_path(&path, &|path| {
                t_with("culprit_one", &[("size", &size), ("path", path)])
            });
            ways.push(way(label, about.grown, *node));
        }
        Some(Culprit::Several(several)) => {
            ways.push((t("culprit_several").to_string(), about.grown, None));
            ways.extend(several.iter().map(|(node, gain)| {
                let name = wording::visible(tree.name(*node));
                let label = format!("{name} +{}", wording::size(*gain));
                way(label, about.grown, *node)
            }));
        }
        Some(Culprit::NoDetail) if about.grown => {
            ways.push((t("culprit_no_detail").to_string(), false, None));
        }
        _ => {}
    }
    if about.thrown_away >= RECORDED_SIZE && !explorer.is_thrown_away(about.node) {
        let size = wording::size(about.thrown_away);
        let label = t_with("holds_the_bin", &[("size", &size)]);
        ways.push((label, false, Some(Message::ShowContents)));
    }
    let is_loss = matches!(about.change, Some(Change::Shrunk(_)));
    if let Some(other) = &about.moved
        && is_loss
        && trash::is_thrown_away(other)
    {
        let see = Some(Message::ShowContents);
        ways.push((t("moved_to_the_bin").to_string(), false, see));
    } else if let Some(other) = &about.moved {
        let key = if is_loss { "moved_to" } else { "moved_from" };
        let path = short_path(app, other);
        let label = with_path(&path, &|path| t_with(key, &[("path", path)]));
        let node = tree.find(other).map(Message::GoTo);
        ways.push((label, false, node));
    }
    if let [then, _] = about.points.as_slice() {
        let day = wording::that_day(then.date, app.now);
        let size = wording::size(then.size);
        let label = t_with("other_analysis", &[("day", &day), ("size", &size)]);
        ways.push((label, false, Some(Message::TravelTo(then.column))));
    }
    if ways.is_empty() {
        Behind::Nothing
    } else {
        Behind::Ways(ways)
    }
}

/// Half of the gap between those lines. They are closer than links are elsewhere,
/// for the chart to keep its place.
const HALF_GAP: f32 = 2.5;

/// The height of those lines, in pixels of the design.
fn behind_height(look: &Look, behind: &Behind, width: f32) -> f32 {
    match behind {
        Behind::Nothing => 0.0,
        Behind::Words(text) => {
            let size = look.px(12.0).round();
            let taken = measure(text, look.typo.regular, size, width).height;
            taken / look.typo.scale + 2.0 * HALF_GAP
        }
        Behind::Ways(ways) => {
            let labels: Vec<_> = ways.iter().map(|(text, ..)| text.as_str()).collect();
            let line = 15.6 + 2.0 * HALF_GAP;
            line * f32::from(lines_of_links(look, &labels, width))
        }
    }
}

fn behind<'a>(look: &Look, behind: Behind) -> Element<'a, Message> {
    let say = |text: String, color| {
        container(words(look, text, 12.0, color)).padding([look.px(HALF_GAP), look.px(LINK_SIDE)])
    };
    match behind {
        Behind::Nothing => space().into(),
        Behind::Words(text) => say(text, look.muted).into(),
        Behind::Ways(ways) => {
            let ways = ways.into_iter().map(|(text, grown, message)| {
                let color = if grown {
                    look.text_in(look.grown)
                } else {
                    look.muted
                };
                match message {
                    Some(message) => link_in(look, text, color, Some(message))
                        .padding([look.px(HALF_GAP), look.px(LINK_SIDE)])
                        .into(),
                    None => say(text, color).into(),
                }
            });
            links(look, ways)
        }
    }
}

fn curve<'a>(
    app: &App,
    explorer: &Explorer,
    about: &About,
    look: &Look,
    height: f32,
) -> Element<'a, Message> {
    let marks = about.points.clone();
    let column = explorer.travel().map(|travel| travel.column);
    let place = |column| marks.iter().position(|mark| Some(mark.column) == column);
    let shown = place(column);
    Chart {
        look: *look,
        compared: place(explorer.baseline().map(|since| since.column)),
        shown: shown.unwrap_or(marks.len() - 1),
        marks,
        color: if about.grown {
            look.grown
        } else {
            look.tint_strong()
        },
        height,
        now: app.now,
        on_move: Box::new(|mark| Message::TravelTo(mark.column)),
    }
    .into()
}

fn why_every_day(app: &App, explorer: &Explorer) -> String {
    let place = start_name(app, &explorer.report().request.root);
    t_with("daily_ask_why", &[("place", &place)])
}

/// Asked once: whether this place is measured every day.
fn daily_question<'a>(app: &App, explorer: &Explorer, look: &Look) -> Element<'a, Message> {
    let answers = row![
        choice(look, t("daily_yes"), true, Message::AnswerDaily(true)),
        link(look, t("daily_no"), Some(Message::AnswerDaily(false))),
    ]
    .spacing(look.px(12.0))
    .align_y(Vertical::Center);
    column![
        super::rule(look),
        space().height(look.px(4.0)),
        bold(look, t("daily_ask"), 14.0, look.heading),
        words(look, why_every_day(app, explorer), 12.0, look.muted),
        answers,
    ]
    .spacing(look.px(5.0))
    .into()
}

/// What can be done with the chosen part, besides the main button. Where lines are
/// ticked, the button under them is the way to the bin.
fn actions(app: &App, explorer: &Explorer, about: &About) -> Vec<(&'static str, Message)> {
    let path = explorer.tree().path(about.node);
    let mut choices = app.choices(explorer, about.node, &path);
    // What is seldom asked for is in the menu, and the button says the other.
    choices.retain(|(_, message)| {
        let is_elsewhere = matches!(
            message,
            Message::DoNotCount(_)
                | Message::CountAgain(_)
                | Message::Uninstall(_)
                | Message::Copies(_)
        );
        !is_elsewhere
    });
    if !explorer.ticked().is_empty() {
        choices.retain(|(_, message)| !matches!(message, Message::SetAside(_)));
    }
    // The button says it already, or a file has nothing to read below it.
    let is_folder = explorer.tree().node(about.node).is_folder();
    if explorer.has_changed(about.node) || !is_folder {
        choices.retain(|(_, message)| !matches!(message, Message::ReadAgain(_)));
    }
    if app.is_read_now(explorer, about.node) {
        choices.retain(|(_, message)| !matches!(message, Message::ReadAgain(_)));
        choices.push((t("stop_again"), Message::StopAgain));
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
    let name = if explorer.game_of(about.node).is_some() {
        caches::game(explorer, about.node)
    } else {
        explorer.name_of(about.node)
    };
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

/// What happened since the analysis that today is compared with.
fn change_sentence(app: &App, explorer: &Explorer, about: &About) -> String {
    let node_size = explorer.tree().node(about.node).size;
    let size = wording::size(node_size);
    if let Some(before) = explorer.gone().get(&about.node) {
        return t_with("is_gone", &[("size", &wording::size(*before))]);
    }
    if explorer.is_partial() {
        return t_with("takes_at_least", &[("size", &size)]);
    }
    if explorer.has_changed(about.node) {
        return t_with("took_then", &[("size", &size)]);
    }
    if let Some(before) = explorer.left_out().get(&about.node) {
        return t_with("is_left_out", &[("size", &wording::size(*before))]);
    }
    let path = explorer.tree().path(about.node);
    if trash::is_bin(&path) {
        return t_with("to_be_emptied", &[("size", &size)]);
    }
    let Some(since) = explorer.baseline() else {
        return t_with("takes_first", &[("size", &size)]);
    };
    // A day that the user chose is named.
    let span = if explorer.is_chosen_day() {
        wording::since_day(since.date, app.now)
    } else {
        wording::within(since.date, explorer.report().date)
    };
    // What came to the bin in it, or left it, is no change of its own.
    let history = &explorer.report().history;
    let same_total = history.size_at(&path, since.column) == Some(node_size);
    let (key, size) = match about.change {
        Some(Change::Same) if !same_total => ("takes", size),
        Some(Change::Grown(gain)) => ("has_grown", wording::size(gain)),
        Some(Change::Shrunk(loss)) => ("has_shrunk", wording::size(loss)),
        Some(Change::Appeared(new)) => ("has_appeared", wording::size(new)),
        Some(Change::Same) => ("is_the_same", size),
        Some(Change::NotCompared) | None => ("takes", size),
    };
    t_with(key, &[("size", &size), ("span", &span)])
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
        Kind::LeftOut => {
            return (t("left_out_fact").into(), t("left_out_after").into());
        }
        Kind::Gone => return (t("gone_fact").into(), t("gone_after").into()),
        Kind::Folder | Kind::File => {}
    }
    if explorer.is_partial() {
        return (t("partial_fact").into(), t("partial_after").into());
    }
    if app.is_read_now(explorer, about.node) {
        return (t("read_now_fact").into(), t("read_now_after").into());
    }
    if explorer.has_changed(about.node) {
        return (t("changed_fact").into(), t("changed_after").into());
    }
    if explorer.is_thrown_away(about.node) {
        return (t("in_the_bin").into(), t("moved_after").into());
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
    match explorer.game_of(about.node) {
        Some(steam::About::Prefix(_)) => {
            return (t("prefix_fact").into(), t("prefix_after").into());
        }
        Some(steam::About::Shaders(_)) => {
            return (t("shaders_fact").into(), t("cache_after_shaders").into());
        }
        None => {}
    }
    if explorer
        .steam()
        .game_in(&explorer.tree().path(about.node))
        .is_some()
    {
        return (t("game_fact").into(), t("game_after").into());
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
