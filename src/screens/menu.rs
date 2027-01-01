//! The menu of one part. Its name is written on it: a menu that acts on another
//! line than the one it opened on has cost people their documents.

use crate::app::{App, Message, Screen};
use crate::engine::bin::Refusal;
use crate::engine::protection::Reason;
use crate::i18n::t;
use crate::ui::controls::{one_line, words};
use crate::ui::look::mix;
use crate::ui::{Look, Press, icons};
use crate::wording;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{Frame, Path, Stroke};
use iced::widget::{Column, column, container, mouse_area, opaque, pin, row, space, stack};
use iced::{Element, Length, Point, Size, border};

/// The key that does the same, as the keyboard of the program has it.
fn key_of(message: &Message) -> Option<&'static str> {
    Some(match message {
        Message::Enter(_) => t("key_enter"),
        Message::OpenFolder(_) => "Ctrl O",
        Message::SetAside(_) => t("key_delete"),
        Message::ReadAgain(_) => "Ctrl R",
        _ => return None,
    })
}

/// A line between the ways in, what goes, and what keeps.
fn starts_a_group(message: &Message) -> bool {
    matches!(
        message,
        Message::SetAside(_)
            | Message::TakeOut(_)
            | Message::Protect(_)
            | Message::RemoveEntry(_)
            | Message::ShowProtection
            | Message::Uninstall(_)
    )
}

pub fn view<'a>(app: &App, look: &Look) -> Option<Element<'a, Message>> {
    let (Some(menu), Screen::Ready(explorer)) = (&app.menu, &app.screen) else {
        return None;
    };
    let look = *look;
    let tones = look.tones;
    let width = look.px(300.0).min(app.window.width - 16.0);
    let (around, line_height) = (look.px(8.0), look.px(36.0).round());
    let choices = app.menu_choices();
    let rules = choices
        .iter()
        .skip(1)
        .filter(|(_, message)| starts_a_group(message))
        .count();
    let tree = explorer.tree();
    let node = tree.node(menu.node);
    let is_folder = node.is_folder();
    // What the part is, when it is not like the others.
    let note = if explorer.left_out().contains_key(&menu.node) {
        Some(t("menu_left_out"))
    } else {
        match explorer.locked(menu.node) {
            Some(Refusal::Protected(Reason::Own(_))) => Some(t("menu_own")),
            Some(Refusal::Protected(_)) => Some(t("menu_kept")),
            _ => None,
        }
    };
    let head_height = look.px(if note.is_some() { 64.0 } else { 48.0 }).round();
    let rule_height = look.px(13.0);
    let height = head_height
        + choices.len() as f32 * line_height
        + rules as f32 * rule_height
        + 2.0 * around
        + look.px(6.0);

    let name = explorer.name_of(menu.node);
    let size = wording::size(node.size);
    let size_width = look.px(80.0);
    let room = width - 2.0 * (around + look.px(12.0)) - look.px(30.0) - size_width;
    let icon = look.px(18.0).round();
    let title = column![one_line(&look, &name, 14.4, tones.ink, room, true)]
        .push(note.map(|note| words(&look, note, 11.2, tones.soft)))
        .spacing(look.px(2.0))
        .width(room);
    let head = container(
        row![
            icons::view(
                if is_folder { "folder" } else { "file" },
                icon,
                look.px(1.6),
                tones.soft
            ),
            space().width(look.px(10.0)),
            title,
            space().width(Length::Fill),
            words(&look, size, 14.4, tones.ink),
        ]
        .align_y(Vertical::Center),
    )
    .padding([0.0, look.px(12.0)])
    .center_y(head_height);
    let mut lines: Vec<Element<'a, Message>> = Vec::new();
    for (index, (label, message)) in choices.into_iter().enumerate() {
        if index > 0 && starts_a_group(&message) {
            let line = tones.line;
            lines.push(
                container(
                    container(space())
                        .width(Length::Fill)
                        .height(1.5)
                        .style(move |_theme| container::background(line)),
                )
                .padding([look.px(6.0), look.px(10.0)])
                .into(),
            );
        }
        let is_on = menu.line == Some(index);
        let glyph = super::icon_of(&message);
        let key = key_of(&message);
        let content = row![
            glyph.map_or_else(
                || Element::from(space().width(icon)),
                |glyph| icons::view(glyph, icon, look.px(1.6), tones.accent),
            ),
            space().width(look.px(10.0)),
            words(&look, label, 13.6, tones.ink).width(Length::Fill),
        ]
        .push(key.map(|key| words(&look, key, 11.2, tones.soft)))
        .align_y(Vertical::Center);
        let draw = move |frame: &mut Frame, status: crate::ui::press::Status| {
            let strength = if status.pressed {
                1.0
            } else if is_on {
                0.8
            } else {
                status.hover
            };
            if strength > 0.0 {
                let shape = Path::rounded_rectangle(
                    Point::new(1.0, 1.0),
                    Size::new(frame.width() - 2.0, frame.height() - 2.0),
                    border::radius(look.px(8.0)),
                );
                // The hovered line stands out, raised with a fine edge.
                frame.fill(&shape, mix(tones.surface, tones.raised, strength));
                let edge = mix(tones.raised, tones.ink, 0.18);
                frame.stroke(
                    &shape,
                    Stroke::default()
                        .with_color(Color {
                            a: strength,
                            ..edge
                        })
                        .with_width(1.2),
                );
            }
        };
        lines.push(
            Press::new(content, draw)
                .on_press(Message::Choose(Box::new(message)))
                .tab_stop(false)
                .align(Horizontal::Left, Vertical::Center)
                .padding([0.0, look.px(12.0)])
                .width(Length::Fill)
                .height(line_height)
                .into(),
        );
    }
    let card = container(column![head, Column::with_children(lines)])
        .padding(around)
        .width(width)
        .height(height)
        .style(move |_theme| {
            container::background(tones.surface)
                .border(
                    border::rounded(look.px(12.0))
                        .color(mix(tones.line, tones.ink, 0.15))
                        .width(1.5),
                )
                .shadow(iced::Shadow {
                    color: Color {
                        a: 0.45,
                        ..tones.shade
                    },
                    offset: iced::Vector::new(0.0, 6.0),
                    blur_radius: 18.0,
                })
        });

    // Whole in the window, wherever it was asked for.
    let keep = |at: f32, size: f32, most: f32| at.min(most - size - 6.0).max(6.0);
    let x = keep(menu.at.x, width, app.window.width);
    let y = keep(menu.at.y, height, app.window.height);
    let outside = mouse_area(space().width(Length::Fill).height(Length::Fill))
        .on_press(Message::CloseMenu)
        .on_right_press(Message::CloseMenu);
    Some(stack![opaque(outside), pin(opaque(card)).x(x).y(y)].into())
}

use iced::Color;
