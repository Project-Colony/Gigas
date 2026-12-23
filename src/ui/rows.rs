//! A long list of lines, of which only those in view are built. The arrows move through it, so it needs to be scrolled to a line.

use super::controls::{scroll, scrollbar};
use super::look::Look;
use iced::advanced::widget::operation::scrollable::AbsoluteOffset;
use iced::advanced::widget::operation::{Operation, Scrollable};
use iced::advanced::widget::{Id, operate};
use iced::keyboard::key::Named;
use iced::widget::scrollable::{Direction, RelativeOffset};
use iced::widget::{Column, container, operation, space};
use iced::{Element, Length, Padding, Rectangle, Task, Vector};
use std::ops::Range;

/// Lines built on each side of those in view, for a fast wheel.
const SPARE: usize = 4;

/// The heights of the lines of a list.
pub enum Heights {
    /// This many lines of one height.
    Same(usize, f32),
    Each(Vec<f32>),
}

impl Heights {
    fn count(&self) -> usize {
        match self {
            Self::Same(count, _) => *count,
            Self::Each(heights) => heights.len(),
        }
    }

    /// Where the line `index` starts, and where it ends.
    pub fn place(&self, index: usize) -> (f32, f32) {
        match self {
            Self::Same(_, height) => (index as f32 * height, (index + 1) as f32 * height),
            Self::Each(heights) => {
                let top = heights.iter().take(index).sum();
                (top, top + heights.get(index).copied().unwrap_or_default())
            }
        }
    }

    /// The line at a distance from the top, or the number of lines below them.
    fn at(&self, distance: f32) -> usize {
        match self {
            Self::Same(count, height) => ((distance / height).max(0.0) as usize).min(*count),
            Self::Each(heights) => {
                let mut left = distance;
                heights
                    .iter()
                    .position(|height| {
                        left -= height;
                        left < 0.0
                    })
                    .unwrap_or(heights.len())
            }
        }
    }
}

pub struct Rows {
    pub id: &'static str,
    pub heights: Heights,
    /// How far the list is scrolled, and at most how much of it is in view.
    pub offset: f32,
    pub view: f32,
    /// Keeps the place of the scrollbar when there is none, for the columns to
    /// stay under those of a head.
    pub has_head: bool,
}

/// What the scrollbar and the gap before it take from the lines.
pub const SCROLLBAR: f32 = 12.0;

impl Rows {
    fn built(&self) -> Range<usize> {
        let count = self.heights.count();
        // A list that became shorter keeps its old offset for one frame.
        let (whole, _) = self.heights.place(count);
        let offset = self.offset.min(whole - self.view).max(0.0);
        let first = self.heights.at(offset);
        let last = self.heights.at(offset + self.view) + 1;
        first.saturating_sub(SPARE)..(last + SPARE).min(count)
    }

    pub fn view<'a, Message: 'a>(
        &self,
        look: &Look,
        line: impl Fn(usize) -> Element<'a, Message>,
        on_scroll: impl Fn(f32) -> Message + 'a,
    ) -> Element<'a, Message> {
        self.view_with(look, line, on_scroll, None)
    }

    /// The same with something after the last line, which scrolls with them.
    pub fn view_with<'a, Message: 'a>(
        &self,
        look: &Look,
        line: impl Fn(usize) -> Element<'a, Message>,
        on_scroll: impl Fn(f32) -> Message + 'a,
        after: Option<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let built = self.built();
        let (whole, _) = self.heights.place(self.heights.count());
        let (top, _) = self.heights.place(built.start);
        let (bottom, _) = self.heights.place(built.end);
        let above = space().height(top);
        let below = space().height(whole - bottom);
        let lines = Column::with_children(built.map(line));
        let content = Column::new()
            .push(above)
            .push(lines)
            .push(below)
            .push(after)
            .width(Length::Fill);
        let area = if self.has_head {
            let content = container(content).padding(Padding::ZERO.right(SCROLLBAR));
            // Over that place, and not next to it.
            scroll(look, content).direction(Direction::Vertical(scrollbar()))
        } else {
            scroll(look, content)
        };
        area.id(Id::new(self.id))
            .height(Length::Fill)
            .on_scroll(move |viewport| on_scroll(viewport.absolute_offset().y))
            .into()
    }
}

/// Scrolls the list `id` as little as possible to show a line at this place.
pub fn reveal<Message: Send + 'static>(
    id: &'static str,
    (top, bottom): (f32, f32),
) -> Task<Message> {
    operate(Reveal {
        id: Id::new(id),
        top,
        bottom,
    })
}

/// Scrolls the area `id` with a key, when it has no line to go to. `page` is
/// what Page down goes over. `None` for another key.
pub fn scroll_with<Message: Send + 'static>(
    id: &'static str,
    key: Named,
    page: f32,
) -> Option<Task<Message>> {
    const LINE: f32 = 40.0;
    let by = |y| operation::scroll_by(id, AbsoluteOffset { x: 0.0, y });
    Some(match key {
        Named::ArrowDown => by(LINE),
        Named::ArrowUp => by(-LINE),
        Named::PageDown => by(page),
        Named::PageUp => by(-page),
        Named::Home => operation::snap_to(id, RelativeOffset::START),
        Named::End => operation::snap_to_end(id),
        _ => return None,
    })
}

struct Reveal {
    id: Id,
    top: f32,
    bottom: f32,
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
        let y = if self.top < translation.y {
            self.top
        } else if self.bottom > translation.y + bounds.height {
            self.bottom - bounds.height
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
            heights: Heights::Same(count, 40.0),
            offset,
            view: 400.0,
            has_head: false,
        };
        assert_eq!(rows(3, 0.0).built(), 0..3);
        assert_eq!(rows(100_000, 0.0).built(), 0..15);
        assert_eq!(rows(100_000, 4000.0).built(), 96..115);
        assert_eq!(rows(5, 4000.0).built(), 0..5, "after a move to the bin");
        assert_eq!(rows(0, 0.0).built(), 0..0);

        let mixed = |offset| Rows {
            heights: Heights::Each([60.0, 40.0].repeat(100)),
            ..rows(0, offset)
        };
        assert_eq!(mixed(0.0).built(), 0..13);
        assert_eq!(mixed(1_000.0).built(), 16..33);
        assert_eq!(mixed(1e6).built().end, 200, "its end when it is too far");
        assert_eq!(mixed(0.0).heights.place(3), (160.0, 200.0));
    }
}
