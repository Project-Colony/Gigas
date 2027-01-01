//! The call-out: what the chosen part is, how it changed, and what can go.

use crate::app::copies::Ask;
use crate::app::explorer::{About, Explorer, Filter, Stage};
use crate::app::{App, Message};
use crate::engine::bin::Refusal;
use crate::engine::caches::Rule;
use crate::engine::culprit::Culprit;
use crate::engine::history::{Change, RECORDED_SIZE, Why};
use crate::engine::steam;
use crate::engine::trash;
use crate::engine::tree::{Kind, NodeId};
use crate::i18n::{t, t_with};
use crate::screens::page::{self, Command, Foot, Type};
use crate::screens::{caches, find, past, short_path, start_name, with_short_paths};
use crate::ui::chart::Chart;
use crate::ui::controls::{self, LINK_SIDE, Plate, bold, one_line, scroll, words};
use crate::ui::fit::{fit_in, measure};
use crate::ui::look::mix;
use crate::ui::plan::Form;
use crate::ui::{Look, Plan, Press, chart, icons};
use crate::wording;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::{column, container, row, space};
use iced::{Element, Length, Padding, Rectangle};

/// The explanation of the chosen part, on the page at `at`. `in_foot`: its commands go
/// to the foot of the page, otherwise they follow the explanation.
pub fn view<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    look: &Look,
    plan: &Plan,
    at: Rectangle,
    in_foot: bool,
) -> (Element<'a, Message>, Foot) {
    let kind = page::sizes(look, plan.form);
    if let Some(finding) = find::instead(app, look, &kind) {
        return (
            scroll(look, finding).height(Length::Fill).into(),
            Foot::default(),
        );
    }
    let width = page::inner(look, plan, at, &Foot::default()).width;
    if let Some(results) = find::results(app, explorer, look, &kind, width) {
        return (results, Foot::default());
    }
    match explorer.about() {
        Some(about) => chosen(app, explorer, about, look, plan, at, in_foot),
        None => (empty(explorer, look, &kind), Foot::default()),
    }
}

/// The middle of the sentence about growth on the page beside the dial, in the
/// window: where the leader ends. It follows the head of [`chosen`].
pub fn growth_line(app: &App, explorer: &Explorer, look: &Look, plan: &Plan) -> Option<f32> {
    let about = explorer.about()?;
    let kind = page::sizes(look, plan.form);
    let inner = page::inner(look, plan, plan.side, &Foot::default()).width;
    if find::instead(app, look, &kind).is_some()
        || find::results(app, explorer, look, &kind, inner).is_some()
    {
        return None;
    }
    let width = column_width(look, plan, plan.side, &kind);
    let now = today(app, explorer, about, look, width, &kind);
    let head = Head::of(look, &kind, &[&now, &now], width);
    Some(plan.side.y + look.px(kind.top) + head.sentence_at + head.sentence_line / 2.0)
}

/// The width of the column of the explanation: the page less its sides, or the left half
/// of it in the stacked form.
fn column_width(look: &Look, plan: &Plan, at: Rectangle, kind: &Type) -> f32 {
    let width = page::inner(look, plan, at, &Foot::default()).width;
    if kind.form == Form::Stacked {
        width * 0.5 - look.px(24.0)
    } else {
        width
    }
}

/// Nothing to choose: an empty folder, or no file for the filters.
fn empty<'a>(explorer: &Explorer, look: &Look, kind: &Type) -> Element<'a, Message> {
    let folder = explorer.tree().node(explorer.folder());
    let (sentence, way_out) = if explorer.stage == Stage::LargeFiles {
        let reset = page::small_button(
            look,
            kind,
            Some("undo"),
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
        let up = page::small_button(look, kind, Some("up"), t("go_up"), Some(Message::Up));
        (sentence, Some(up))
    };
    column![
        page::heading(look, kind, t("nothing_here")),
        page::said(look, kind.body, sentence, true),
        space().height(look.px(6.0)),
    ]
    .push(way_out)
    .spacing(look.px(10.0))
    .into()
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

/// The gaps of the mock-up between the parts of the page, for a form, in pixels of
/// the design at text scale 1.
struct Gaps {
    /// Above the line of the place, the name, the sentence and the line under it.
    place: f32,
    name: f32,
    sentence: f32,
    behind: f32,
    /// Above the chart, the hint, the rule, a title, the rows, the lines and the button.
    chart: f32,
    hint: f32,
    rule: f32,
    title: f32,
    rows: f32,
    line: f32,
    button: f32,
}

impl Gaps {
    fn of(form: Form) -> Self {
        let m = |v: f32| v / 1.25;
        match form {
            Form::Wide => Self {
                place: m(10.5),
                name: m(2.5),
                sentence: m(5.6),
                behind: m(9.0),
                chart: m(6.0),
                hint: m(16.0),
                rule: m(27.0),
                title: m(23.0),
                rows: m(22.0),
                line: m(8.0),
                button: m(22.0),
            },
            Form::Stacked => Self {
                place: 0.0,
                name: 2.0,
                sentence: 4.8,
                behind: 3.4,
                chart: 0.0,
                hint: 8.0,
                rule: 15.0,
                title: 14.0,
                rows: 12.0,
                line: 4.0,
                button: 17.0,
            },
            Form::Short | Form::Narrow => Self {
                place: 0.0,
                name: 2.0,
                sentence: 4.6,
                behind: 3.0,
                chart: 0.0,
                hint: 8.0,
                rule: 15.0,
                title: 15.0,
                rows: 10.0,
                line: 4.0,
                button: 12.0,
            },
        }
    }
}

/// Where the parts of the head are, the same today and on a day of the past: each takes
/// the room of the larger of the two.
struct Head {
    place: f32,
    name: f32,
    sentence: f32,
    behind: f32,
    /// The top of the sentence about growth, and the height of its first line.
    sentence_at: f32,
    sentence_line: f32,
    height: f32,
}

impl Head {
    fn of(look: &Look, kind: &Type, all: &[&Texts], width: f32) -> Self {
        let gaps = Gaps::of(kind.form);
        let high = |text: &str, font, size: f32| {
            measure(text, font, look.px(size).round(), width)
                .height
                .ceil()
        };
        let most =
            |part: &dyn Fn(&Texts) -> f32| all.iter().map(|texts| part(texts)).fold(0.0, f32::max);
        let has_place = kind.form == Form::Wide;
        let place = if has_place {
            look.px(kind.head * 1.39).round()
        } else {
            0.0
        };
        let name = most(&|texts| page::name_height(look, kind, &texts.name, &texts.size, width));
        // A long name is smaller and keeps the baseline of a short one (large.png).
        let name = if has_place {
            name.max((look.px(kind.name).round() * 1.3).ceil())
        } else {
            name
        };
        let sentence = most(&|texts| high(&texts.sentence, look.typo.bold, kind.sentence));
        let behind = most(&|texts| behind_height(look, kind, &texts.behind, width));
        let sentence_at =
            look.px(gaps.place) + place + look.px(gaps.name) + name + look.px(gaps.sentence);
        let behind_gap = if behind > 0.0 {
            look.px(gaps.behind)
        } else {
            0.0
        };
        Self {
            place,
            name,
            sentence,
            behind,
            sentence_at,
            sentence_line: (look.px(kind.sentence).round() * 1.3).ceil(),
            height: sentence_at + sentence + behind_gap + behind,
        }
    }
}

fn chosen<'a>(
    app: &'a App,
    explorer: &'a Explorer,
    about: &'a About,
    look: &Look,
    plan: &Plan,
    at: Rectangle,
    in_foot: bool,
) -> (Element<'a, Message>, Foot) {
    let kind = page::sizes(look, plan.form);
    let gaps = Gaps::of(kind.form);
    let width = column_width(look, plan, at, &kind);
    let is_file = explorer.tree().node(about.node).kind == Kind::File;
    let now = if is_file {
        a_file(app, explorer, about, look, &kind)
    } else {
        today(app, explorer, about, look, width, &kind)
    };
    let first = about.points.first().map(|point| point.column);
    let then = first.map(|first| in_the_past(app, explorer, about, first, look));
    let texts = match explorer.travel() {
        Some(travel) => in_the_past(app, explorer, about, travel.column, look),
        None => now.clone(),
    };
    let is_asked = app.asks_for_daily() && explorer.travel().is_none();
    // The question of the daily measure takes the foot until it is answered: there it
    // is always in sight, with the main button above it.
    let mut now = now;
    if is_asked && in_foot {
        now.foot = Foot {
            title: Some(t("daily_ask").to_string()),
            sentence: Some(why_every_day(app, explorer)),
            rows: vec![vec![
                Command::main(
                    t("daily_yes"),
                    Some("tick"),
                    Some(Message::AnswerDaily(true)),
                ),
                Command::second(t("daily_no"), Some("cross"), Message::AnswerDaily(false)),
            ]],
        };
    }
    let texts = match explorer.travel() {
        Some(_) => texts,
        None => now.clone(),
    };
    let all: Vec<&Texts> = [Some(&now), then.as_ref()].into_iter().flatten().collect();
    let head = Head::of(look, &kind, &all, width);
    let has_chart = about.points.len() > 2 && !is_file;
    // The scrollbar takes its room only when it comes: what scrolls is as wide today
    // as on a day of the past.
    let inner_width = width - SCROLLBAR;

    // The chart stays in its place and keeps its height between today and the past:
    // it takes the room that is left by the larger of the two.
    let foot_of = |texts: &Texts| {
        if in_foot {
            texts.foot.clone()
        } else {
            Foot::default()
        }
    };
    let below = |texts: &Texts| {
        let mut height = middle_height(look, &kind, texts, inner_width, has_chart);
        if !in_foot {
            height += inline_height(look, &kind, &texts.foot, inner_width);
        }
        if is_asked && !in_foot && std::ptr::eq(texts, &now) {
            height += look.px(150.0);
        }
        height
    };
    let room_for = |texts: &Texts| {
        let inner = page::inner(look, plan, at, &foot_of(texts)).height;
        inner - head.height - below(texts) - 4.0
    };
    let room = if kind.form == Form::Stacked {
        // The chart has the other column to itself.
        let inner = all
            .iter()
            .map(|texts| page::inner(look, plan, at, &foot_of(texts)).height)
            .fold(f32::MAX, f32::min);
        inner - look.px(14.0 + 16.0 + chart::DATES) - 4.0
    } else {
        all.iter()
            .map(|texts| room_for(texts))
            .fold(f32::MAX, f32::min)
    };
    let (least, most) = chart_range(kind.form);
    let plot = (room / look.typo.scale).clamp(least, most);

    let foot = foot_of(&texts);
    let inline = (!in_foot).then(|| texts.foot.clone());
    let question = (is_asked && !in_foot).then(|| daily_question(app, explorer, look, &kind));
    let head_view = head_view(look, &kind, &texts, &head, width);
    let chart = has_chart.then(|| curve(app, explorer, about, look, plot));
    let content: Element<'a, Message> = match kind.form {
        Form::Stacked => {
            let left = column![
                head_view,
                middle(look, &kind, &gaps, texts, None, width, inline)
            ]
            .push(question)
            .width(width);
            let whole = page::inner(look, plan, at, &Foot::default()).width;
            let right = column![space().height(look.px(14.0))]
                .push(chart)
                .width((whole - width - look.px(48.0) - SCROLLBAR).max(0.0));
            scroll(
                look,
                row![left, space().width(look.px(48.0)), right].align_y(Vertical::Top),
            )
            .height(Length::Fill)
            .into()
        }
        _ if is_file => {
            let middle = file_middle(app, explorer, about, look, &kind, &gaps, width);
            column![head_view, scroll(look, middle).height(Length::Fill)].into()
        }
        _ => {
            let middle = middle(look, &kind, &gaps, texts, chart, inner_width, inline);
            let middle = column![middle].push(question);
            column![head_view, scroll(look, middle).height(Length::Fill)].into()
        }
    };
    (content, foot)
}

/// The room of the scrollbar and its gap: see [`controls::scroll`].
const SCROLLBAR: f32 = 12.0;

/// The least and most height of the chart in a form, in pixels of the design.
fn chart_range(form: Form) -> (f32, f32) {
    match form {
        Form::Wide => (*chart::HEIGHT.start(), *chart::HEIGHT.end()),
        Form::Stacked => (60.0, 208.0),
        Form::Short | Form::Narrow => (50.0, 150.0),
    }
}

/// The head: the place and the share, the name and the size, the sentence and what is
/// behind it.
fn head_view<'a>(
    look: &Look,
    kind: &Type,
    texts: &Texts,
    head: &Head,
    width: f32,
) -> Element<'a, Message> {
    let gaps = Gaps::of(kind.form);
    let mut column = column![space().height(look.px(gaps.place))];
    if head.place > 0.0 {
        column = column.push(page::head_line(
            look,
            kind,
            texts.icon,
            texts.icon_color,
            &texts.place,
            &texts.share,
            width,
        ));
        column = column.push(space().height(look.px(gaps.name)));
    }
    column = column.push(
        container(page::name_line(look, kind, &texts.name, &texts.size, width))
            .height(head.name)
            .align_y(Vertical::Bottom),
    );
    column = column.push(space().height(look.px(gaps.sentence)));
    let sentence = bold(
        look,
        texts.sentence.clone(),
        kind.sentence,
        texts.sentence_color,
    )
    .width(width);
    column = column.push(container(sentence).height(head.sentence));
    if head.behind > 0.0 {
        column = column.push(space().height(look.px(gaps.behind)));
        column =
            column.push(container(behind(look, kind, texts.behind.clone())).height(head.behind));
    }
    column.width(width).into()
}

/// What follows the head: the chart and its hint, what the folder holds, what can go
/// and the main button, and the commands when they are not in the foot.
fn middle<'a>(
    look: &Look,
    kind: &Type,
    gaps: &Gaps,
    texts: Texts,
    chart: Option<Element<'a, Message>>,
    width: f32,
    inline: Option<Foot>,
) -> Element<'a, Message> {
    let mut column = column![];
    let shows_rows = kind.form == Form::Wide && !texts.rows.is_empty();
    if let Some(chart) = chart {
        column = column.push(space().height(look.px(gaps.chart)));
        column = column.push(chart);
        if kind.form == Form::Wide {
            column = column.push(space().height(look.px(gaps.hint)));
            let hint = words(look, texts.hint, kind.note, look.tones.soft);
            column = column.push(container(hint).padding(Padding::ZERO.left(look.px(35.2))));
        }
    }
    if shows_rows {
        column = column.push(space().height(look.px(gaps.rule)));
        column = column.push(page::rule(look));
        column = column.push(space().height(look.px(gaps.title)));
        column = column.push(page::section(look, kind, texts.rows_title.clone()));
        column = column.push(space().height(look.px(gaps.rows * 0.5)));
        column = column.push(rows(look, kind, &texts.rows, texts.total, width));
    }
    if texts.chart_first && kind.form == Form::Stacked {
        // Nothing: in the stacked form the chart is in the other column.
    }
    if !texts.heading.is_empty() {
        let has_rule = chart_is_above(kind, shows_rows);
        column = column.push(space().height(look.px(if has_rule { gaps.rule } else { gaps.hint })));
        column = column.push(page::rule(look));
        column = column.push(space().height(look.px(gaps.title)));
        column = column.push(page::heading(look, kind, texts.heading.clone()));
        let lines = texts.lines.iter().filter(|_| kind.form != Form::Short);
        for (index, (line, soft)) in lines.enumerate() {
            if kind.form == Form::Stacked && index > 0 {
                break;
            }
            column = column.push(space().height(look.px(gaps.line)));
            column = column.push(page::said(look, kind.body, line.clone(), *soft));
        }
    }
    if let Some((label, icon, message)) = texts.button {
        column = column.push(space().height(look.px(gaps.button)));
        let button = page::main_button(look, kind, Some(icon), label, Some(message));
        let short = matches!(kind.form, Form::Short | Form::Narrow);
        let button = if short {
            button.width(Length::Fill)
        } else {
            button.width(look.px(kind.main.2).min(width * 0.58))
        };
        let note = texts.note.filter(|_| !short).map(|note| {
            row![
                icons::view(
                    "lock",
                    look.px(kind.note * 1.35).round(),
                    look.px(1.5),
                    look.tones.soft
                ),
                space().width(look.px(kind.note * 0.5)),
                words(look, note, kind.note, look.tones.soft).width(Length::Fill),
            ]
            .align_y(Vertical::Top)
        });
        // The short form's button takes the whole width (short.png).
        let air = (!short).then(|| space().width(look.px(kind.main.0 * 1.6)));
        column = column.push(row![button].push(air).push(note).align_y(Vertical::Center));
    }
    if let Some(foot) = inline {
        column = column.push(space().height(look.px(gaps.button)));
        column = column.push(inline_commands(look, kind, foot));
    }
    column = column.push(space().height(look.px(8.0)));
    column.width(width).into()
}

/// The page of a file, under its head: its place among its neighbours, then what can be
/// done with it, each command with what it does.
fn file_middle<'a>(
    app: &App,
    explorer: &Explorer,
    about: &About,
    look: &Look,
    kind: &Type,
    gaps: &Gaps,
    width: f32,
) -> Element<'a, Message> {
    let tones = look.tones;
    let tree = explorer.tree();
    let node = tree.node(about.node);
    let path = tree.path(about.node);
    let holder = tree.parent(about.node).unwrap_or(explorer.folder());
    let whole = tree.node(holder).size.max(1);
    let largest = tree
        .children(holder)
        .iter()
        .filter(|other| **other != about.node)
        .max_by_key(|other| tree.node(**other).size);
    let mut parts = vec![(
        t("this_file").to_string(),
        node.size,
        mix(
            tones.accent,
            tones.ground,
            if tones.dark { 0.30 } else { 0.0 },
        ),
    )];
    if let Some(other) = largest {
        parts.push((
            explorer.name_of(*other),
            tree.node(*other).size,
            tones.rank(0.85),
        ));
    }
    let rest = whole.saturating_sub(parts.iter().map(|(_, size, _)| size).sum());
    if rest > 0 {
        parts.push((t("the_rest").to_string(), rest, tones.rank(0.45)));
    }
    let height = look.px(kind.main.1 * 0.72);
    // The bars to scale; the words under them take the room they need.
    let gap = look.px(4.0);
    let portion = |share: f32| (share * 1000.0).round().max(1.0) as u16;
    let shares: Vec<f32> = parts
        .iter()
        .map(|(_, size, _)| (*size as f32 / whole as f32).max(0.03))
        .collect();
    let bars = parts.iter().zip(&shares).map(|((_, _, color), share)| {
        container(page::plain_bar(look, *color, height))
            .width(Length::FillPortion(portion(*share)))
            .into()
    });
    // The words under their bars (large.png); when one of them has no room under its
    // own bar, each is as wide as it is.
    let total_share: f32 = shares.iter().sum();
    let room = width - gap * shares.len().saturating_sub(1) as f32;
    let under_bars = parts.iter().zip(&shares).all(|((name, size, _), share)| {
        let name = measure(
            name,
            look.typo.regular,
            look.px(kind.note).round(),
            f32::MAX,
        );
        let size = measure(
            &wording::size(*size),
            look.typo.bold,
            look.px(kind.body).round(),
            f32::MAX,
        );
        name.width.max(size.width) + look.px(8.0) <= room * share / total_share
    });
    let labels = parts.iter().zip(&shares).map(|((name, size, _), share)| {
        let label = column![
            words(look, name.clone(), kind.note, tones.soft),
            words(look, wording::size(*size), kind.body, tones.ink).font(look.typo.bold),
        ];
        if under_bars {
            container(label)
                .width(Length::FillPortion(portion(*share)))
                .into()
        } else {
            label.into()
        }
    });
    let folder = wording::visible(tree.name(holder));
    let locked = about.locked.is_some() || explorer.is_partial();
    let commands: Vec<(&'static str, &'static str, &'static str, Option<Message>)> = vec![
        (
            "explorer",
            "open_its_folder",
            "open_its_folder_why",
            Some(Message::OpenFolder(path.clone())),
        ),
        (
            "same",
            "find_its_copies",
            "find_its_copies_why",
            (!explorer.is_partial())
                .then(|| Message::Copies(Ask::CopiesOf(path.clone(), node.size))),
        ),
        (
            "lock",
            "protect",
            "protect_why",
            (!locked).then_some(Message::Protect(about.node)),
        ),
    ];
    let short = matches!(kind.form, Form::Short | Form::Narrow);
    let button_width = look.px(kind.main.2 * 0.7).min(width * 0.45);
    let rows = commands.into_iter().map(|(icon, label, why, message)| {
        let button = page::second_button(look, kind, Some(icon), t(label), message)
            .height(look.px(kind.main.1 * 0.89));
        let why = page::said(look, kind.body * 0.95, t(why), true);
        // A narrow page puts the sentence under its button.
        if short {
            column![button.width(Length::Fill), why]
                .spacing(look.px(6.0))
                .into()
        } else {
            row![
                button.width(button_width),
                space().width(look.px(20.0)),
                why
            ]
            .align_y(Vertical::Center)
            .into()
        }
    });
    let _ = app;
    column![
        space().height(look.px(gaps.rule)),
        page::rule(look),
        space().height(look.px(gaps.title)),
        page::section(look, kind, t_with("its_place_in", &[("folder", &folder)])),
        space().height(look.px(gaps.rows)),
        iced::widget::Row::with_children(bars)
            .spacing(gap)
            .width(width),
        space().height(look.px(10.0)),
        iced::widget::Row::with_children(labels)
            .spacing(if under_bars { gap } else { look.px(18.0) })
            .width(width),
        space().height(look.px(gaps.rule)),
        page::rule(look),
        space().height(look.px(gaps.title)),
        page::section(look, kind, t("what_to_do")),
        space().height(look.px(gaps.rows)),
        iced::widget::Column::with_children(rows).spacing(look.px(16.0)),
        space().height(look.px(8.0)),
    ]
    .width(width)
    .into()
}

/// Whether a rule with its large gap comes after the chart or the rows.
fn chart_is_above(kind: &Type, shows_rows: bool) -> bool {
    shows_rows || kind.form != Form::Short
}

/// The height of [`middle`], without the chart's drawing.
fn middle_height(look: &Look, kind: &Type, texts: &Texts, width: f32, has_chart: bool) -> f32 {
    let gaps = Gaps::of(kind.form);
    let high = |text: &str, font, size: f32| {
        measure(text, font, look.px(size).round(), width)
            .height
            .ceil()
    };
    let mut height = look.px(8.0);
    let shows_rows = kind.form == Form::Wide && !texts.rows.is_empty();
    if has_chart && kind.form != Form::Stacked {
        height += look.px(gaps.chart) + look.px(16.0 + chart::DATES);
        if kind.form == Form::Wide {
            height += look.px(gaps.hint) + high(texts.hint, look.typo.regular, kind.note);
        }
    }
    if shows_rows {
        height += look.px(gaps.rule + gaps.title + gaps.rows * 0.5) + 1.5;
        height += high(&texts.rows_title, look.typo.bold, kind.section);
        height += texts.rows.len() as f32 * look.px(kind.row_pitch);
    }
    if !texts.heading.is_empty() {
        let has_rule = chart_is_above(kind, shows_rows);
        height += look.px(if has_rule { gaps.rule } else { gaps.hint }) + 1.5 + look.px(gaps.title);
        height += high(&texts.heading, look.typo.bold, kind.heading);
        let lines = texts.lines.iter().filter(|_| kind.form != Form::Short);
        for (index, (line, _)) in lines.enumerate() {
            if kind.form == Form::Stacked && index > 0 {
                break;
            }
            height += look.px(gaps.line) + high(line, look.typo.regular, kind.body);
        }
    }
    if texts.button.is_some() {
        // A short page has no room for the note beside the button.
        let short = matches!(kind.form, Form::Short | Form::Narrow);
        let note = texts.note.filter(|_| !short).map_or(0.0, |note| {
            let room = width - look.px(kind.main.2).min(width * 0.58) - look.px(kind.main.0 * 2.5);
            measure(
                note,
                look.typo.regular,
                look.px(kind.note).round(),
                room.max(1.0),
            )
            .height
        });
        height += look.px(gaps.button) + look.px(kind.main.1).max(note);
    }
    height
}

/// The commands of the foot, where the page has no foot: a row that wraps.
fn inline_commands<'a>(look: &Look, kind: &Type, foot: Foot) -> Element<'a, Message> {
    let buttons = foot.rows.into_iter().flatten().map(|command| {
        let plate = if command.main {
            Plate::Main
        } else {
            Plate::Second
        };
        controls::button(
            look,
            command.icon,
            command.label,
            kind.small.0,
            plate,
            command.message,
        )
        .height(look.px(kind.small.1))
        .into()
    });
    iced::widget::Row::with_children(buttons)
        .spacing(look.px(8.0))
        .wrap()
        .vertical_spacing(look.px(8.0))
        .into()
}

/// The height of [`inline_commands`] in `width`.
fn inline_height(look: &Look, kind: &Type, foot: &Foot, width: f32) -> f32 {
    let labels: Vec<_> = foot.rows.iter().flatten().collect();
    if labels.is_empty() {
        return 0.0;
    }
    let gap = look.px(8.0);
    let (mut lines, mut taken) = (1.0, 0.0);
    for command in labels {
        let size = look.px(kind.small.0).round();
        let wide = measure(&command.label, look.typo.medium, size, f32::MAX).width
            + size * (if command.icon.is_some() { 3.9 } else { 2.1 });
        if taken > 0.0 && taken + wide > width {
            lines += 1.0;
            taken = 0.0;
        }
        taken += wide + gap;
    }
    Gaps::of(kind.form).button * look.typo.scale
        + lines * look.px(kind.small.1)
        + (lines - 1.0) * gap
}

/// One line of "Dans ce dossier".
#[derive(Debug, Clone)]
struct Line {
    icon: &'static str,
    name: String,
    size: u64,
    /// What grew in it.
    gain: u64,
    node: Option<NodeId>,
}

/// The lines of what a folder holds: its name, a bar to scale with what grew at its
/// end, the growth, the size.
fn rows<'a>(
    look: &Look,
    kind: &Type,
    lines: &[Line],
    total: u64,
    width: f32,
) -> Element<'a, Message> {
    let t = look.tones;
    let mut column = column![];
    let pitch = look.px(kind.row_pitch);
    let icon = look.px(kind.row * 1.25).round();
    for line in lines {
        let grew = line.gain > 0;
        let icon_color = if grew {
            t.growth
        } else {
            mix(t.warm, t.ink, 0.30)
        };
        let share = if total > 0 {
            line.size as f32 / total as f32
        } else {
            0.0
        };
        let gained = if total > 0 {
            line.gain as f32 / total as f32
        } else {
            0.0
        };
        let name_room = width * 0.33 - icon - look.px(8.0);
        let gain = if grew {
            format!("+{}", wording::amount(line.gain).0)
        } else {
            String::new()
        };
        let content = row![
            icons::view(line.icon, icon, look.px(1.6), icon_color),
            space().width(look.px(kind.row * 0.55)),
            container(
                one_line(look, &line.name, kind.row, t.ink, name_room, false)
                    .font(look.typo.medium)
            )
            .width(name_room),
            space().width(Length::Fill),
            page::bar(
                look,
                share,
                gained,
                grew,
                width * 0.41,
                look.px(kind.row * 0.56)
            ),
            container(bold(look, gain, kind.row, t.grown_text))
                .width(width * 0.10)
                .align_x(Horizontal::Right),
            container(bold(look, wording::size(line.size), kind.row, t.ink))
                .width(width * 0.16)
                .align_x(Horizontal::Right),
        ]
        .align_y(Vertical::Center);
        let row: Element<'a, Message> = match line.node {
            Some(node) => Press::new(
                content,
                |_frame: &mut iced::widget::canvas::Frame, _status| {},
            )
            .on_press(Message::GoTo(node))
            .tab_stop(false)
            .width(width)
            .height(pitch)
            .into(),
            None => container(content).center_y(pitch).width(width).into(),
        };
        column = column.push(row);
    }
    column.into()
}

/// What the page says, from top to bottom.
#[derive(Clone)]
struct Texts {
    icon: &'static str,
    icon_color: iced::Color,
    place: String,
    share: String,
    name: String,
    size: String,
    sentence: String,
    sentence_color: iced::Color,
    behind: Behind,
    hint: &'static str,
    rows_title: String,
    rows: Vec<Line>,
    /// What the rows are a part of.
    total: u64,
    chart_first: bool,
    heading: String,
    /// Lines under the heading, each with whether it is soft.
    lines: Vec<(String, bool)>,
    /// With a lock in front of it, beside the button.
    note: Option<&'static str>,
    button: Option<(String, &'static str, Message)>,
    foot: Foot,
}

/// The lines under the first sentence.
#[derive(Clone)]
enum Behind {
    Nothing,
    Words(String),
    /// Folders to go to, and words that lead to nothing. Each one with whether it
    /// is about growth.
    Ways(Vec<(String, bool, Option<Message>)>),
}

/// Where the part is and the share of the folder on screen it takes.
fn place_and_share(
    app: &App,
    explorer: &Explorer,
    node: NodeId,
    size: u64,
    whole: u64,
) -> (String, String) {
    let tree = explorer.tree();
    let is_folder = tree.node(node).is_folder();
    let path = if is_folder {
        tree.path(node)
    } else {
        tree.parent(node)
            .map_or_else(|| tree.path(node), |parent| tree.path(parent))
    };
    let place = short_path(app, &path);
    let percent = if whole > 0 {
        (size as f64 / whole as f64 * 100.0).round() as u64
    } else {
        0
    };
    let share = wording::number(percent.min(100));
    let holder = if is_folder {
        explorer.folder()
    } else {
        tree.parent(node).unwrap_or(explorer.folder())
    };
    let is_home = app
        .places
        .as_ref()
        .is_some_and(|places| places.home == tree.path(holder));
    let share = if is_home {
        t_with("share_of_home", &[("share", &share)])
    } else {
        let folder = wording::visible(tree.name(holder));
        t_with("share_of", &[("share", &share), ("folder", &folder)])
    };
    (place, share)
}

/// What a folder holds: the largest parts, and the rest together.
fn lines_of(
    explorer: &Explorer,
    node: NodeId,
    total: u64,
    size_of: &dyn Fn(NodeId) -> Option<u64>,
    gain_of: &dyn Fn(NodeId) -> u64,
) -> Vec<Line> {
    let tree = explorer.tree();
    if !tree.node(node).is_folder() {
        return Vec::new();
    }
    let mut parts: Vec<(NodeId, u64)> = tree
        .children(node)
        .iter()
        .filter_map(|child| size_of(*child).map(|size| (*child, size)))
        .filter(|(_, size)| *size > 0)
        .collect();
    parts.sort_by_key(|part| std::cmp::Reverse(part.1));
    let shown = if parts.len() <= 3 { parts.len() } else { 2 };
    let mut lines: Vec<Line> = parts[..shown]
        .iter()
        .map(|(child, size)| Line {
            icon: if tree.node(*child).is_folder() {
                "folder"
            } else {
                "file"
            },
            name: explorer.name_of(*child),
            size: *size,
            gain: gain_of(*child),
            node: Some(*child),
        })
        .collect();
    let rest = total.saturating_sub(lines.iter().map(|line| line.size).sum());
    if rest > 0 && (parts.len() > shown || !lines.is_empty()) {
        lines.push(Line {
            icon: "files",
            name: t("the_rest").to_string(),
            size: rest,
            gain: 0,
            node: None,
        });
    }
    lines
}

/// What the caches of a folder are, the two largest kinds in one sentence as in the
/// mock-ups ("116 Gio de compilations Rust et 37 Gio de paquets AUR."), then what
/// happens once they are gone.
fn sources_of(caches: &[(Rule, u64)]) -> (String, String) {
    let mut kinds: Vec<(Rule, u64)> = Vec::new();
    for (rule, size) in caches {
        match kinds
            .iter_mut()
            .find(|(kind, _)| kind.share_key() == rule.share_key())
        {
            Some((_, total)) => *total += size,
            None => kinds.push((*rule, *size)),
        }
    }
    kinds.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
    let share =
        |(rule, size): &(Rule, u64)| t_with(rule.share_key(), &[("size", &wording::size(*size))]);
    match kinds.as_slice() {
        [] => (String::new(), String::new()),
        [(rule, size)] => (
            t_with(rule.source_key(), &[("size", &wording::size(*size))]),
            t(rule.remade_key()).to_string(),
        ),
        [one, two, ..] => {
            let rules: Vec<Rule> = kinds.iter().map(|(rule, _)| *rule).collect();
            let remade = Rule::remade_together_key(&rules).unwrap_or(one.0.remade_key());
            (
                t_with(
                    "cache_sources_two",
                    &[("one", &share(one)), ("two", &share(two))],
                ),
                t(remade).to_string(),
            )
        }
    }
}

fn today(
    app: &App,
    explorer: &Explorer,
    about: &About,
    look: &Look,
    width: f32,
    kind: &Type,
) -> Texts {
    let _ = width;
    let (fact, follows) = explanation(app, explorer, about);
    let tree = explorer.tree();
    let node = tree.node(about.node);
    let kind_of = node.kind;
    let path = || tree.path(about.node);
    let is_a_game = kind_of == Kind::Folder;
    let game = is_a_game
        .then(|| explorer.steam().game_in(&path()))
        .flatten();
    // The folder stays, and what it holds is free: the rest is as usual.
    let is_shell = about
        .locked
        .as_ref()
        .is_some_and(Refusal::spares_the_content);
    let button = if kind_of == Kind::LeftOut {
        Some(("count_again", "count", Message::CountAgain(path())))
    } else if app.is_read_now(explorer, about.node) {
        None
    } else if explorer.is_thrown_away(about.node) {
        Some(("see_the_bin", "bin", Message::ShowContents))
    } else if kind_of == Kind::Gone || explorer.has_changed(about.node) {
        Some(("read_again", "reread", Message::ReadAgain(vec![path()])))
    } else if explorer.is_partial() {
        Some(("analyse_again", "again", Message::AnalyseAgain))
    } else if let Some(game) = game {
        Some(("uninstall", "bin", Message::Uninstall(game)))
    } else if kind_of.is_elsewhere() {
        Some(("read_too", "open", Message::ReadToo(about.node)))
    } else {
        (!about.caches.is_empty()).then_some(("see_what_can_go", "go", Message::ShowCaches))
    };
    let shows_caches = matches!(button, Some((_, _, Message::ShowCaches)));
    let (heading, lines) = if shows_caches {
        let all: u64 = about.caches.iter().map(|(_, size)| size).sum();
        let (sources, remade) = sources_of(&about.caches);
        (
            t_with("can_go_from_here", &[("size", &wording::size(all))]),
            vec![(sources, false), (remade, true)],
        )
    } else {
        (fact, vec![(follows, true)])
    };
    let actions = actions(app, explorer, about);
    let foot = Foot::of(
        actions
            .into_iter()
            .map(|(label, message)| Command::second(label, super::icon_of(&message), message))
            .chain(explorer.is_chosen_day().then(|| {
                Command::second(
                    t("compare_as_usual"),
                    Some("cross"),
                    Message::CompareWith(None),
                )
            }))
            .collect(),
    );
    let whole = tree.node(explorer.folder()).size;
    let (place, share) = place_and_share(app, explorer, about.node, node.size, whole);
    let grew = |child: NodeId| match explorer.change(child) {
        Some(Change::Grown(gain) | Change::Appeared(gain)) if explorer.has_grown(child) => gain,
        _ => 0,
    };
    let rows = lines_of(
        explorer,
        about.node,
        node.size,
        &|child| Some(tree.node(child).size),
        &grew,
    );
    let color = if about.grown {
        look.tones.grown_text
    } else {
        look.tones.soft
    };
    Texts {
        icon: if node.is_folder() { "folder" } else { "file" },
        icon_color: if about.grown {
            look.tones.growth
        } else {
            look.tones.soft
        },
        place,
        share,
        name: title_of(explorer, about),
        size: wording::size(node.size),
        sentence: change_sentence(app, explorer, about),
        sentence_color: color,
        behind: reasons(app, explorer, about, look, width),
        hint: t("drag_the_hand"),
        rows_title: t("in_this_folder").to_string(),
        rows,
        total: node.size,
        chart_first: true,
        heading,
        lines,
        note: is_shell.then(|| {
            t(if kind.form == Form::Stacked {
                "keeps_this_folder_short"
            } else {
                "keeps_this_folder"
            })
        }),
        button: button.map(|(key, icon, message)| (t(key).to_string(), icon, message)),
        foot,
    }
}

/// The page of a file: its place among its neighbours and what can be done with it.
fn a_file(app: &App, explorer: &Explorer, about: &About, look: &Look, kind: &Type) -> Texts {
    let _ = kind;
    let tree = explorer.tree();
    let node = tree.node(about.node);
    let holder = tree.parent(about.node).unwrap_or(explorer.folder());
    let whole = tree.node(holder).size;
    let (place, share) = place_and_share(app, explorer, about.node, node.size, whole);
    let modified = explorer.modified(about.node);
    let foot = Foot {
        title: Some(t("it_can_wait").to_string()),
        sentence: Some(t("it_can_wait_why").to_string()),
        rows: vec![vec![
            Command::main(
                t("set_aside"),
                Some("later"),
                Some(Message::SetAside(vec![about.node])),
            ),
            Command::second(
                t("to_the_bin"),
                Some("bin"),
                Message::ToTheBin(vec![about.node]),
            ),
        ]],
    };
    let locked = about.locked.is_some() || explorer.is_partial();
    Texts {
        icon: "file",
        icon_color: look.tones.soft,
        place,
        share,
        name: title_of(explorer, about),
        size: wording::size(node.size),
        sentence: t_with("modified_ago", &[("ago", &wording::ago(modified, app.now))]),
        sentence_color: look.tones.ink,
        behind: Behind::Words(t_with(
            "modified_on",
            &[("day", &wording::whole_day(modified))],
        )),
        hint: "",
        rows_title: String::new(),
        rows: Vec::new(),
        total: node.size,
        chart_first: false,
        heading: String::new(),
        lines: Vec::new(),
        note: None,
        button: None,
        foot: if locked { Foot::default() } else { foot },
    }
}

/// The same for a day of the past.
fn in_the_past(app: &App, explorer: &Explorer, about: &About, column: usize, look: &Look) -> Texts {
    let tree = explorer.tree();
    let history = &explorer.report().history;
    let path = tree.path(about.node);
    let then = history.size_at(&path, column).unwrap_or(0);
    let date = history
        .columns()
        .get(column)
        .map_or(app.now, |column| column.date);
    let (_, difference) = past::sentences(app, explorer, about, column);
    let is_compared = explorer.baseline().map(|since| since.column) == Some(column);
    let folder_then = history
        .size_at(&tree.path(explorer.folder()), column)
        .unwrap_or(0);
    let (place, share) = place_and_share(app, explorer, about.node, then, folder_then);
    let size_of = |child: NodeId| history.size_at(&tree.path(child), column);
    let rows = lines_of(explorer, about.node, then, &size_of, &|_| 0);
    let mut commands = Vec::new();
    if !is_compared {
        commands.push(Command::main(
            t("compare_with_day"),
            Some("compare"),
            Some(Message::CompareWith(Some(column))),
        ));
    }
    commands.push(Command::second(
        t("back_to_today"),
        Some("undo"),
        Message::BackToToday,
    ));
    let size = if history.size_at(&path, column).is_some() {
        wording::size(then)
    } else {
        String::new()
    };
    Texts {
        icon: "folder",
        icon_color: look.tones.soft,
        place,
        share,
        name: title_of(explorer, about),
        size,
        sentence: wording::on_day(date, app.now),
        sentence_color: look.tones.accent,
        behind: Behind::Words(difference.unwrap_or_else(|| {
            let day = wording::on_day(date, app.now);
            t_with("past_unknown", &[("day", &day)])
        })),
        hint: t("drag_the_hand_past"),
        rows_title: t("in_this_folder_then").to_string(),
        rows,
        total: then,
        chart_first: true,
        heading: t("past_title").to_string(),
        lines: vec![
            (t("past_nothing_moves").to_string(), true),
            (
                t(if is_compared {
                    "past_is_compared"
                } else {
                    "past_compare_shows"
                })
                .to_string(),
                true,
            ),
        ],
        note: None,
        button: None,
        foot: Foot {
            rows: vec![commands],
            ..Foot::default()
        },
    }
}

/// What is behind the change, or why there is none to tell. Without a chart, the
/// other analysis is here.
fn reasons(app: &App, explorer: &Explorer, about: &About, look: &Look, width: f32) -> Behind {
    let tree = explorer.tree();
    // Only the path of a sentence is cut.
    let with_path = |path: &str, sentence: &dyn Fn(&str) -> String| {
        let (font, size) = (look.typo.regular, look.px(16.0).round());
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

/// The height of those lines.
fn behind_height(look: &Look, kind: &Type, behind: &Behind, width: f32) -> f32 {
    let size = look.px(kind.explain).round();
    let one = |text: &str| measure(text, look.typo.regular, size, width).height.ceil();
    match behind {
        Behind::Nothing => 0.0,
        Behind::Words(text) => one(text),
        Behind::Ways(ways) => {
            let labels: Vec<_> = ways.iter().map(|(text, ..)| text.as_str()).collect();
            let joined = labels.join("  ");
            one(&joined) + look.px(2.0)
        }
    }
}

fn behind<'a>(look: &Look, kind: &Type, behind: Behind) -> Element<'a, Message> {
    let soft = look.tones.soft;
    match behind {
        Behind::Nothing => space().into(),
        Behind::Words(text) => page::said(look, kind.explain, text, true),
        Behind::Ways(ways) => {
            let ways = ways.into_iter().map(|(text, _, message)| match message {
                Some(message) => page::text_link(look, text, kind.explain, soft, message).into(),
                None => words(look, text, kind.explain, soft).into(),
            });
            iced::widget::Row::with_children(ways)
                .spacing(look.px(kind.explain * 0.6))
                .wrap()
                .into()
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
        grown: about.grown,
        height,
        words: match super::page_type(app, look).form {
            Form::Stacked | Form::Short => 1.25,
            Form::Wide | Form::Narrow => 1.0,
        },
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
fn daily_question<'a>(
    app: &App,
    explorer: &Explorer,
    look: &Look,
    kind: &Type,
) -> Element<'a, Message> {
    let answers = row![
        page::small_button(
            look,
            kind,
            Some("tick"),
            t("daily_yes"),
            Some(Message::AnswerDaily(true))
        ),
        page::small_button(
            look,
            kind,
            None,
            t("daily_no"),
            Some(Message::AnswerDaily(false))
        ),
    ]
    .spacing(look.px(12.0))
    .align_y(Vertical::Center);
    column![
        space().height(look.px(12.0)),
        page::rule(look),
        space().height(look.px(10.0)),
        page::heading(look, kind, t("daily_ask")),
        page::said(look, kind.body, why_every_day(app, explorer), true),
        space().height(look.px(4.0)),
        answers,
    ]
    .spacing(look.px(6.0))
    .into()
}

/// What can be done with the chosen part, besides the main button. Where lines are
/// ticked, the button under them is the way to the bin.
fn actions(app: &App, explorer: &Explorer, about: &About) -> Vec<(&'static str, Message)> {
    let path = explorer.tree().path(about.node);
    let mut choices = app.choices(explorer, about.node, &path);
    // What is seldom asked for is in the menu, and the button says the other.
    choices.retain(|(_, message)| {
        let is_elsewhere = matches!(message, Message::Uninstall(_) | Message::Copies(_));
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

/// The name of the chosen part, as the dial writes it.
fn title_of(explorer: &Explorer, about: &About) -> String {
    if explorer.game_of(about.node).is_some() {
        caches::game(explorer, about.node)
    } else {
        explorer.name_of(about.node)
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;

    #[test]
    fn two_kinds_of_caches_are_said_in_one_sentence() {
        // The texts are global: one test at a time.
        crate::app::demo::with_globals(|| {
            let size = |gib: u64| wording::size(gib * GIB);
            let share = |rule: Rule, gib: u64| t_with(rule.share_key(), &[("size", &size(gib))]);
            // Builds of two profiles are one kind; paru comes second (main.png).
            let caches = [
                (Rule::CargoTarget, 100),
                (Rule::Paru, 37),
                (Rule::CargoProfile, 16),
            ]
            .map(|(rule, gib)| (rule, gib * GIB));
            let (sources, remade) = sources_of(&caches);
            let two = [
                ("one", share(Rule::CargoTarget, 116)),
                ("two", share(Rule::Paru, 37)),
            ];
            let two = two.iter().map(|(key, words)| (*key, words.as_str()));
            assert_eq!(
                sources,
                t_with("cache_sources_two", &two.collect::<Vec<_>>())
            );
            assert_eq!(remade, t("cache_all_remade_build"));
            // A node_modules does not come back by itself.
            let caches = [(Rule::NodeModules, 3 * GIB), (Rule::Thumbnails, GIB)];
            assert_eq!(sources_of(&caches).1, t("cache_after_node_modules"));
            // One kind keeps its own sentence.
            let (sources, remade) = sources_of(&[(Rule::Paru, 37 * GIB)]);
            let one = t_with(Rule::Paru.source_key(), &[("size", &size(37))]);
            assert_eq!(
                (sources, remade),
                (one, t(Rule::Paru.remade_key()).to_string())
            );
            assert_eq!(sources_of(&[]), (String::new(), String::new()));
        });
    }
}
