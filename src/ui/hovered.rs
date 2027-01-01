//! A line in two forms: as it stands, and while the pointer is on it. The list shows
//! its commands in the place of the bar of a line only under the pointer (list.png).
//!
//! Both forms are laid out in the same place. Only the one on screen gets the clicks;
//! the moves of the pointer and the frames go to both, so that each knows where the
//! pointer is when it comes back. The keyboard goes through the first form only.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, touch};

pub struct Hovered<'a, Message> {
    rest: Element<'a, Message>,
    over: Element<'a, Message>,
}

impl<'a, Message> Hovered<'a, Message> {
    pub fn new(
        rest: impl Into<Element<'a, Message>>,
        over: impl Into<Element<'a, Message>>,
    ) -> Self {
        Self {
            rest: rest.into(),
            over: over.into(),
        }
    }
}

/// Whether the pointer was on it at the last look.
#[derive(Debug, Default)]
struct State {
    over: bool,
}

fn is_over(cursor: mouse::Cursor, bounds: Rectangle) -> bool {
    cursor.position().is_some_and(|at| bounds.contains(at))
}

/// What only the form on screen may hear: what the buttons of the mouse and the
/// fingers do.
fn is_a_press(event: &Event) -> bool {
    matches!(
        event,
        Event::Mouse(
            mouse::Event::ButtonPressed(_)
                | mouse::Event::ButtonReleased(_)
                | mouse::Event::WheelScrolled { .. }
        ) | Event::Touch(
            touch::Event::FingerPressed { .. }
                | touch::Event::FingerLifted { .. }
                | touch::Event::FingerLost { .. }
        )
    )
}

impl<Message> Widget<Message, Theme, Renderer> for Hovered<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.rest), Tree::new(&self.over)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[self.rest.as_widget(), self.over.as_widget()]);
    }

    fn size(&self) -> Size<Length> {
        self.rest.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let rest = self
            .rest
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let size = rest.size();
        let over = self.over.as_widget_mut().layout(
            &mut tree.children[1],
            renderer,
            &layout::Limits::new(Size::ZERO, size),
        );
        layout::Node::with_children(size, vec![rest, over])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let rest = layout.children().next().expect("the first form");
        self.rest
            .as_widget_mut()
            .operate(&mut tree.children[0], rest, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let over = is_over(cursor, layout.bounds());
        let state = tree.state.downcast_mut::<State>();
        if state.over != over {
            state.over = over;
            shell.request_redraw();
        }
        let mut forms = layout.children();
        let (rest, over_form) = (forms.next().expect("rest"), forms.next().expect("over"));
        let (rest_tree, over_tree) = tree.children.split_at_mut(1);
        let both = !is_a_press(event);
        if both || !over {
            self.rest.as_widget_mut().update(
                &mut rest_tree[0],
                event,
                rest,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
        if both || over {
            self.over.as_widget_mut().update(
                &mut over_tree[0],
                event,
                over_form,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let over = is_over(cursor, layout.bounds());
        let (index, form) = if over {
            (1, &self.over)
        } else {
            (0, &self.rest)
        };
        let child = layout.children().nth(index).expect("both forms");
        form.as_widget().draw(
            &tree.children[index],
            renderer,
            theme,
            style,
            child,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let over = is_over(cursor, layout.bounds());
        let (index, form) = if over {
            (1, &self.over)
        } else {
            (0, &self.rest)
        };
        let child = layout.children().nth(index).expect("both forms");
        form.as_widget()
            .mouse_interaction(&tree.children[index], child, cursor, viewport, renderer)
    }
}

impl<'a, Message: 'a> From<Hovered<'a, Message>> for Element<'a, Message> {
    fn from(hovered: Hovered<'a, Message>) -> Self {
        Self::new(hovered)
    }
}
