//! The question before a move to the bin, with everything that would go, then
//! its result.

use crate::app::basket::{Basket, DEAF, Item, Phase, Shared, State};
use crate::app::{App, CANCEL, Message, NAME_FIELD, SIDE};
use crate::engine::bin::{CAN_PUT_BACK, Ignored, Naming};
use crate::i18n::{t, t_with};
use crate::screens::page::{self, Type};
use crate::screens::{copies, short_path, with_short_paths};
use crate::ui::Look;
use crate::ui::controls::{bold, field, link, pill_not_yet, scroll, words};
use crate::ui::fit::measure;
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::{Column, Row, column, container, row, space};
use iced::{Element, Length, Padding, Size};

/// The space between two buttons, in pixels of the design.
const BETWEEN: f32 = 12.0;

/// The least height, in pixels of the design, for a list between fixed lines.
const TALL: f32 = 420.0;

pub fn view<'a>(
    app: &App,
    basket: &'a Basket,
    look: &Look,
    kind: &Type,
    size: Size,
) -> Element<'a, Message> {
    let total = basket.items.len() as u64;
    let moved = basket.count(|state| matches!(state, State::Moved(_))) as u64;
    let title = match basket.phase {
        Phase::Checking => wording::count("ask_title", total),
        Phase::Ready => match basket.accepted().count() as u64 {
            0 => t("nothing_can_go").to_string(),
            accepted => wording::count("ask_title", accepted),
        },
        Phase::Moving => t("moving_title").to_string(),
        Phase::Done if moved == 0 => t("nothing_moved").to_string(),
        Phase::Done => wording::count("moved_title", moved),
    };
    let items = basket.items.iter().enumerate();
    let list = Column::with_children(items.map(|(index, item)| {
        let is_open = basket.phase == Phase::Ready;
        line(app, look, item, index, is_open)
    }))
    .spacing(look.px(8.0))
    .padding(Padding::ZERO.right(look.px(4.0)));
    let is_low = size.height / look.typo.scale < TALL;
    let letters = if is_low { kind.heading } else { kind.title };
    let title = bold(look, title, letters, look.tones.ink).width(size.width);
    let summary = words(look, summary(basket), kind.body, look.tones.soft);
    // Always there, even empty: the buttons under it keep the keyboard only as long
    // as they keep their rank.
    let back = match (basket.phase, basket.compared) {
        (Phase::Moving, Some((read, all))) => {
            copies::bar(look, (read as f64 / all.max(1) as f64) as f32)
        }
        _ => space_back(basket, look).unwrap_or_else(|| space().into()),
    };
    let page = if is_low {
        // The list has to be seen: the rest scrolls with it, after the names to
        // write.
        // The list keeps its rank among them, or a field being written loses the
        // keyboard when the last letter of a name comes.
        let (before, after): (Element<'a, Message>, Element<'a, Message>) =
            if basket.missing_name().is_some() {
                (space().into(), summary.into())
            } else {
                (summary.into(), space().into())
            };
        let page = column![before, list, after];
        let page = page.push(back).spacing(look.px(12.0));
        column![title, scroll(look, page).id(SIDE).height(Length::Fill)]
    } else {
        let list = scroll(look, list).id(SIDE).height(Length::Fill);
        column![title, summary, list].push(back)
    };
    page.push(buttons(basket, look, kind, size.width))
        .spacing(look.px(12.0))
        .into()
}

fn summary(basket: &Basket) -> String {
    let done = (basket.items.len() - basket.waiting()) as u64;
    let step = |key| {
        let total = wording::number(basket.items.len() as u64);
        t_with(key, &[("done", &wording::number(done)), ("total", &total)])
    };
    let refused = basket.count(|state| matches!(state, State::Refused(_))) as u64;
    let stay = if refused == 0 {
        String::new()
    } else {
        format!(" {}", wording::count("stay", refused))
    };
    match basket.phase {
        Phase::Checking => step("checking"),
        Phase::Ready | Phase::Done if refused == basket.items.len() as u64 => {
            t("reasons_below").to_string()
        }
        Phase::Ready => {
            let files = basket
                .accepted()
                .map(|item| u64::from(item.candidate.files))
                .sum();
            let (files, size) = (wording::count("files", files), wording::size(basket.gain));
            t_with("frees_at_most", &[("files", &files), ("size", &size)]) + &stay
        }
        Phase::Moving => match basket.compared {
            Some((read, all)) => {
                let (read, all) = (wording::size(read), wording::size(all));
                let compared = t_with("comparing", &[("read", &read), ("all", &all)]);
                format!("{compared} {}", step("handled"))
            }
            None => step("moving"),
        },
        Phase::Done => t("moved_after").to_string() + &stay,
    }
}

/// What may not come back, and what the last time was like. The place of the
/// first line is kept while it is counted, so that no button moves.
fn space_back<'a>(basket: &Basket, look: &Look) -> Option<Element<'a, Message>> {
    /// Less is not worth a sentence.
    const WORTH_TELLING: u64 = 1 << 20;
    if basket.phase != Phase::Ready || basket.accepted().next().is_none() {
        return None;
    }
    let shared = match basket.shared {
        Shared::Counting => Some(t("counting_shared").to_string()),
        Shared::Known(part) if part >= WORTH_TELLING => {
            let part = wording::size(part.min(basket.gain));
            Some(t_with("shared_may_stay", &[("size", &part)]))
        }
        Shared::Known(_) => Some(t("nothing_shared").to_string()),
        Shared::Unknown => None,
    };
    let last = basket.last.map(|last| {
        t_with(
            "last_time",
            &[
                ("announced", &wording::size(last.announced)),
                ("returned", &wording::size(last.returned)),
            ],
        )
    });
    let lines: Vec<_> = [shared, last]
        .into_iter()
        .flatten()
        .map(|text| words(look, text, 12.0, look.muted).into())
        .collect();
    (!lines.is_empty()).then(|| Column::with_children(lines).spacing(look.px(3.0)).into())
}

/// The whole path: this is what the user agrees to.
fn line<'a>(
    app: &App,
    look: &Look,
    item: &'a Item,
    index: usize,
    is_open: bool,
) -> Element<'a, Message> {
    let (sign, color, detail) = match &item.state {
        State::Waiting => ("\u{f017}", look.faint, None),
        State::Accepted(_) if item.needs_its_name() => ("\u{f071}", look.text_in(look.grown), None),
        State::Accepted(_) => ("\u{f105}", look.accent, None),
        State::Moved(_) => ("\u{f00c}", look.accent, Some(t("in_the_bin").to_string())),
        State::Refused(reason) => ("\u{f05e}", look.text_in(look.grown), Some(reason.message())),
    };
    let refused = matches!(item.state, State::Refused(_));
    let size = t_with(
        "size_and_files",
        &[
            ("size", &wording::size(item.candidate.size)),
            (
                "files",
                &wording::count("files", u64::from(item.candidate.files)),
            ),
        ],
    );
    let path = short_path(app, &item.candidate.path);
    // The words of the link have a margin above them.
    let top = look.px(4.0);
    let path_color = if refused { look.muted } else { look.heading };
    let mut texts = column![
        words(look, path, 13.0, path_color).wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        words(look, size, 11.0, look.muted),
    ]
    .push(detail.map(|detail| {
        words(
            look,
            with_short_paths(app, &detail),
            12.0,
            look.text_in(color),
        )
    }))
    .spacing(look.px(2.0))
    .padding(Padding::ZERO.top(top))
    .width(Length::Fill);
    let is_going = matches!(item.state, State::Waiting | State::Accepted(_));
    if let Some(original) = item.candidate.copy_of.as_ref().filter(|_| is_going) {
        let text = t_with("copy_of", &[("path", &short_path(app, &original.path))]);
        texts = texts.push(words(look, text, 12.0, look.muted));
    }
    if let State::Accepted(review) = &item.state {
        texts = texts.push(ignored(app, look, item, &review.ignored));
        for warning in review.warnings() {
            let warning = with_short_paths(app, &warning);
            texts = texts.push(words(look, warning, 12.0, look.text_in(look.grown)));
        }
        if !review.cautions.is_empty() {
            texts = texts.push(name_field(look, item, index));
        }
    }
    let leave_out = is_open.then(|| link(look, t("leave_out"), Some(Message::LeaveOut(index))));
    let sign = words(look, sign, 13.0, color)
        .font(colony_ui::fonts::glyph_font())
        .width(look.px(24.0));
    row![container(sign).padding(Padding::ZERO.top(top)), texts,]
        .push(leave_out)
        .into()
}

/// Where the name is written, with the name to write above it.
fn name_field<'a>(look: &Look, item: &'a Item, index: usize) -> Element<'a, Message> {
    let name = item.name();
    let ask = t_with("write_its_name", &[("name", &name)]);
    let field = field(look, &name, &item.typed, move |typed| {
        Message::TypeName(index, typed)
    })
    .id(format!("{NAME_FIELD}{index}"))
    .on_submit(Message::Move);
    let is_right = item
        .is_named()
        .then(|| words(look, "\u{f00c}", 14.0, look.accent).font(colony_ui::fonts::glyph_font()));
    column![
        words(look, ask, 12.0, look.heading),
        row![
            container(field)
                .width(Length::Fill)
                .max_width(look.px(280.0))
        ]
        .push(is_right)
        .spacing(look.px(10.0))
        .align_y(Vertical::Center),
    ]
    .spacing(look.px(5.0))
    .padding(Padding::from([look.px(4.0), 0.0]))
    .into()
}

/// The files that git ignores: they are nowhere else, and nobody thinks of them.
fn ignored<'a>(
    app: &App,
    look: &Look,
    item: &Item,
    ignored: &Ignored,
) -> Option<Element<'a, Message>> {
    if ignored.count == 0 {
        return None;
    }
    let names: Vec<_> = ignored
        .first
        .iter()
        .map(|path| match path.strip_prefix(&item.candidate.path) {
            Ok(inside) => wording::visible(inside),
            Err(_) => short_path(app, path),
        })
        .collect();
    let mut names = names.join(", ");
    let more = ignored.count - ignored.first.len();
    if more > 0 {
        names = format!("{names} {}", wording::count("and_more", more as u64));
    }
    let text = t_with("ignored_by_git", &[("names", &names)]);
    let text = words(look, text, 12.0, look.text_in(look.grown))
        .wrapping(iced::widget::text::Wrapping::WordOrGlyph);
    Some(text.into())
}

fn buttons<'a>(basket: &Basket, look: &Look, kind: &Type, width: f32) -> Element<'a, Message> {
    let accepted = basket.accepted().count() as u64;
    let close = |key| {
        page::second_button(look, kind, Some("cross"), t(key), Some(Message::CloseSide))
            .id(CANCEL)
            .deaf_until(basket.asked_at + DEAF)
    };
    // Side by side, the buttons leave more room to the list. The title counts too.
    let move_label = |count| {
        let whole = wording::count("move_items", count);
        let letters = look.px(kind.main.0).round();
        let taken = |label: &str, font| measure(label, font, letters, f32::MAX).width;
        // The buttons go on two rows before the words are shortened.
        let alone = taken(&whole, look.typo.bold) + look.px(kind.main.0 * 3.9);
        if alone > width {
            t("move_short").to_string()
        } else {
            whole
        }
    };
    let buttons: Vec<Element<'a, Message>> = match basket.phase {
        Phase::Checking => vec![
            close("cancel").into(),
            page::main_button(
                look,
                kind,
                Some("bin"),
                move_label(basket.items.len() as u64),
                None,
            )
            .into(),
        ],
        Phase::Ready if accepted > 0 => {
            let label = move_label(accepted);
            let button = if basket.missing_name().is_some() {
                pill_not_yet(look, &label, Message::AskForName)
            } else {
                page::main_button(look, kind, Some("bin"), label, Some(Message::Move))
            };
            let ready = basket.ready_at.unwrap_or(basket.asked_at);
            vec![
                close("cancel").into(),
                button.deaf_until(ready + DEAF).into(),
            ]
        }
        Phase::Ready => {
            let again = page::main_button(
                look,
                kind,
                Some("reread"),
                t("read_again"),
                Some(Message::ReadRefusedAgain),
            );
            let again = (!basket.outdated().is_empty()).then(|| again.into());
            std::iter::once(close("close").into())
                .chain(again)
                .collect()
        }
        Phase::Moving => vec![close("stop").into()],
        Phase::Done => {
            let entries = basket.entries();
            let mut buttons: Vec<Element<'a, Message>> = vec![close("close").into()];
            if !entries.is_empty() {
                if CAN_PUT_BACK {
                    let message = Message::PutBack(entries, Naming::Same);
                    let back = page::second_button(
                        look,
                        kind,
                        Some("undo"),
                        t("put_all_back"),
                        Some(message),
                    );
                    buttons.push(back.into());
                }
                let see = page::second_button(
                    look,
                    kind,
                    Some("bin"),
                    t("see_the_bin"),
                    Some(Message::ShowContents),
                );
                buttons.push(see.into());
            }
            buttons
        }
    };
    container(
        Row::with_children(buttons)
            .spacing(look.px(BETWEEN))
            .align_y(Vertical::Center)
            .wrap(),
    )
    .into()
}
