//! Keeps background widgets mounted without giving them input or focus traversal.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{overlay, renderer, Shell, Widget};
use iced::{mouse, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, Widget as _};

/// Disables input and focus traversal without rebuilding the background widgets.
pub fn background<'a, M: 'a>(content: Element<'a, M>, blocked: bool) -> Element<'a, M> {
    Scope { content, blocked }.boxed()
}

struct Scope<'a, M> {
    content: Element<'a, M>,
    blocked: bool,
}

impl<M> iced::advanced::widget::Meta for Scope<'_, M> {}

impl<M> Widget<M, Theme, Renderer> for Scope<'_, M> {
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        self.content.layout(&mut tree.children[0], renderer, limits);
        tree.size = tree.children[0].size;
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout, viewport: &Rectangle, renderer: &Renderer, op: &mut dyn Operation) {
        if !self.blocked {
            self.content.operate(&mut tree.children[0], layout, viewport, renderer, op);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if !self.blocked || matches!(event, Event::Window(_)) {
            let cursor = if self.blocked { mouse::Cursor::Unavailable } else { cursor };
            self.content.update(&mut tree.children[0], event, layout, cursor, renderer, shell, viewport);
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout, cursor: mouse::Cursor, viewport: &Rectangle) {
        let cursor = if self.blocked { mouse::Cursor::Unavailable } else { cursor };
        self.content.draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        if self.blocked {
            mouse::Interaction::None
        } else {
            self.content.mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
        window: Size,
    ) -> Vec<overlay::Element<'b, M, Theme, Renderer>> {
        if self.blocked {
            Vec::new()
        } else {
            self.content.overlay(&mut tree.children[0], layout, renderer, viewport, translation, window)
        }
    }
}
