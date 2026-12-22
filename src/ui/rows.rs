//! A long list of lines of the same height, of which only those in view are
//! built. The arrows move through it, so it needs to be scrolled to a line.

use super::controls::scroll;
use super::look::Look;
use iced::advanced::widget::operation::scrollable::AbsoluteOffset;
use iced::advanced::widget::operation::{Operation, Scrollable};
use iced::advanced::widget::{Id, operate};
use iced::widget::{Column, space};
use iced::{Element, Length, Rectangle, Task, Vector};
use std::ops::Range;

/// Lines built on each side of those in view, for a fast wheel.
const SPARE: usize = 4;

pub struct Rows {
    pub id: &'static str,
    pub count: usize,
    /// The height of a line.
    pub height: f32,
    /// How far the list is scrolled, and at most how much of it is in view.
    pub offset: f32,
    pub view: f32,
}

impl Rows {
    fn built(&self) -> Range<usize> {
        let first = (self.offset / self.height).max(0.0) as usize;
        let shown = (self.view / self.height).ceil() as usize + 1;
        // A list that became shorter keeps its old offset for one frame.
        let first = first.min(self.count.saturating_sub(shown));
        first.saturating_sub(SPARE)..(first + shown + SPARE).min(self.count)
    }

    pub fn view<'a, Message: 'a>(
        &self,
        look: &Look,
        line: impl Fn(usize) -> Element<'a, Message>,
        on_scroll: impl Fn(f32) -> Message + 'a,
    ) -> Element<'a, Message> {
        let built = self.built();
        let gap = |lines: usize| space().height(lines as f32 * self.height);
        let above = gap(built.start);
        let below = gap(self.count - built.end);
        let lines = Column::with_children(built.map(line));
        scroll(
            look,
            Column::new()
                .push(above)
                .push(lines)
                .push(below)
                .width(Length::Fill),
        )
        .id(Id::new(self.id))
        .height(Length::Fill)
        .on_scroll(move |viewport| on_scroll(viewport.absolute_offset().y))
        .into()
    }
}

/// Scrolls the list `id` as little as possible to show the line `index`.
pub fn reveal<Message: Send + 'static>(
    id: &'static str,
    index: usize,
    height: f32,
) -> Task<Message> {
    operate(Reveal {
        id: Id::new(id),
        top: index as f32 * height,
        height,
    })
}

struct Reveal {
    id: Id,
    top: f32,
    height: f32,
}

impl<T> Operation<T> for Reveal {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _content: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if id != Some(&self.id) {
            return;
        }
        let bottom = self.top + self.height;
        let y = if self.top < translation.y {
            self.top
        } else if bottom > translation.y + bounds.height {
            bottom - bounds.height
        } else {
            return;
        };
        state.scroll_to(AbsoluteOffset {
            x: None,
            y: Some(y),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_lines_in_view_are_built() {
        let rows = |count, offset| Rows {
            id: "test",
            count,
            height: 40.0,
            offset,
            view: 400.0,
        };
        assert_eq!(rows(3, 0.0).built(), 0..3);
        assert_eq!(rows(100_000, 0.0).built(), 0..15);
        assert_eq!(rows(100_000, 4000.0).built(), 96..115);
        assert_eq!(rows(5, 4000.0).built(), 0..5, "after a move to the bin");
        assert_eq!(rows(0, 0.0).built(), 0..0);
    }
}
