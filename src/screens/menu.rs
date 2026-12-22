//! The menu of one part. Its name is written on it: a menu that acts on another
//! line than the one it opened on has cost people their documents.

use crate::app::{App, Message, Screen};
use crate::ui::controls::{one_line, words};
use crate::ui::look::mix;
use crate::ui::{Look, Press};
use crate::wording;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{Frame, Path};
use iced::widget::{Column, column, container, mouse_area, opaque, pin, space, stack};
use iced::{Element, Length, Point, border};

pub fn view<'a>(app: &App, look: &Look) -> Option<Element<'a, Message>> {
    let (Some(menu), Screen::Ready(explorer)) = (&app.menu, &app.screen) else {
        return None;
    };
    let look = *look;
    let width = look.px(232.0).min(app.window.width - 16.0);
    let (around, line_height) = (look.px(6.0), look.px(32.0).round());
    let head_height = look.px(44.0).round();
    let choices = app.menu_choices();
    let height = head_height + choices.len() as f32 * line_height + 2.0 * around;

    let tree = explorer.tree();
    let name = wording::visible(tree.name(menu.node));
    let room = width - 2.0 * (around + look.px(10.0));
    let head = container(
        column![
            one_line(&look, &name, 13.0, look.heading, room, true),
            words(
                &look,
                wording::size(tree.node(menu.node).size),
                11.0,
                look.on_card(look.muted)
            ),
        ]
        .spacing(look.px(1.0)),
    )
    .padding([0.0, look.px(10.0)])
    .center_y(head_height);
    let lines = choices
        .into_iter()
        .enumerate()
        .map(|(index, (label, message))| {
            let is_on = menu.line == Some(index);
            let label = words(&look, label, 13.0, look.heading);
            let draw = move |frame: &mut Frame, status: crate::ui::press::Status| {
                let strength = if status.pressed {
                    0.3
                } else if is_on {
                    0.2
                } else {
                    0.2 * status.hover
                };
                if strength > 0.0 {
                    let shape = Path::rounded_rectangle(
                        Point::ORIGIN,
                        frame.size(),
                        border::radius(look.px(6.0)),
                    );
                    frame.fill(&shape, mix(look.surface, look.accent, strength));
                }
            };
            Press::new(label, draw)
                .on_press(Message::Choose(Box::new(message)))
                .tab_stop(false)
                .align(Horizontal::Left, Vertical::Center)
                .padding([0.0, look.px(10.0)])
                .width(Length::Fill)
                .height(line_height)
                .into()
        });
    let card = container(column![head, Column::with_children(lines)])
        .padding(around)
        .width(width)
        .height(height)
        .style(move |_theme| {
            container::background(look.surface).border(
                border::rounded(look.px(10.0))
                    .color(mix(look.line, look.accent, 0.5))
                    .width(1.5),
            )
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
