//! The question before a move to the bin, with everything that would go, then
//! its result.

use crate::app::basket::{Basket, Item, Phase, State};
use crate::app::{CANCEL, Message};
use crate::i18n::{t, t_with};
use crate::ui::Look;
use crate::ui::controls::{bold, outline, pill, scroll, words};
use crate::wording;
use iced::alignment::Vertical;
use iced::widget::{Column, Row, column, container, row};
use iced::{Element, Length};

pub fn view<'a>(basket: &'a Basket, look: &Look) -> Element<'a, Message> {
    let total = basket.items.len() as u64;
    let moved = basket.count(|state| matches!(state, State::Moved(_))) as u64;
    let title = match basket.phase {
        Phase::Checking | Phase::Ready => wording::count("ask_title", total),
        Phase::Moving => t("moving_title").to_string(),
        Phase::Done => wording::count("moved_title", moved),
    };
    let list = Column::with_children(basket.items.iter().map(|item| line(look, item)))
        .spacing(look.px(10.0));
    column![
        bold(look, title, 22.0, look.heading),
        words(look, summary(basket), 13.0, look.muted),
        scroll(look, list).height(Length::Fill),
        buttons(basket, look),
    ]
    .spacing(look.px(12.0))
    .into()
}

fn summary(basket: &Basket) -> String {
    let done = (basket.items.len() - basket.waiting()) as u64;
    let step = |key| {
        let total = wording::number(basket.items.len() as u64);
        t_with(key, &[("done", &wording::number(done)), ("total", &total)])
    };
    let accepted = basket.accepted().count();
    match basket.phase {
        Phase::Checking => step("checking"),
        Phase::Ready if accepted == 0 => t("nothing_can_go").to_string(),
        Phase::Ready => {
            let files = basket
                .accepted()
                .map(|item| u64::from(item.candidate.files))
                .sum();
            let (files, size) = (wording::count("files", files), wording::size(basket.gain));
            t_with("frees_at_most", &[("files", &files), ("size", &size)])
        }
        Phase::Moving => step("moving"),
        Phase::Done => t("moved_after").to_string(),
    }
}

/// The whole path: this is what the user agrees to.
fn line<'a>(look: &Look, item: &'a Item) -> Element<'a, Message> {
    let (sign, color, detail) = match &item.state {
        State::Waiting => ("\u{f017}", look.faint, None),
        State::Accepted => ("\u{f105}", look.accent, None),
        State::Moved(_) => ("\u{f00c}", look.accent, Some(t("in_the_bin").to_string())),
        State::Refused(reason) => ("\u{f05e}", look.text_in(look.grown), Some(reason.clone())),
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
    let path = item.candidate.path.display().to_string();
    let path_color = if refused { look.muted } else { look.heading };
    let texts = column![
        words(look, path, 13.0, path_color).wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        words(look, size, 11.0, look.muted),
    ]
    .push(detail.map(|detail| words(look, detail, 12.0, look.text_in(color))))
    .spacing(look.px(2.0))
    .width(Length::Fill);
    row![
        words(look, sign, 13.0, color)
            .font(colony_ui::fonts::glyph_font())
            .width(look.px(24.0)),
        texts,
    ]
    .into()
}

fn buttons<'a>(basket: &Basket, look: &Look) -> Element<'a, Message> {
    let accepted = basket.accepted().count() as u64;
    let close = |key| outline(look, t(key), Some(Message::CloseSide)).id(CANCEL);
    let buttons: Vec<Element<'a, Message>> = match basket.phase {
        Phase::Checking | Phase::Ready => {
            let can_move = basket.phase == Phase::Ready && accepted > 0;
            let label = if can_move {
                wording::count("move_items", accepted)
            } else {
                t("move_to_bin").to_string()
            };
            vec![
                close("cancel").into(),
                pill(look, &label, can_move.then_some(Message::Move)).into(),
            ]
        }
        Phase::Moving => vec![close("stop").into()],
        Phase::Done => {
            let entries = basket.entries();
            let can_put_back = crate::engine::bin::CAN_PUT_BACK && !entries.is_empty();
            let mut buttons: Vec<Element<'a, Message>> = vec![close("close").into()];
            if can_put_back {
                let message = Message::PutBack(entries);
                buttons.push(outline(look, t("put_all_back"), Some(message)).into());
            }
            buttons
        }
    };
    container(
        Row::with_children(buttons)
            .spacing(look.px(12.0))
            .align_y(Vertical::Center)
            .wrap(),
    )
    .into()
}
