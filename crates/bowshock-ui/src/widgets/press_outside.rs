//! A press anywhere outside a widget as a message: the way a text field that edits in place commits when the user clicks away
//! (iced's text input has no blur message).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{overlay, renderer, Shell, Widget};
use iced::{mouse, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, Widget as _};

/// `content`, publishing `message` when a mouse button is pressed outside it.
pub fn on_press_outside<'a, M: Clone + 'a>(content: Element<'a, M>, message: M) -> Element<'a, M> {
    Outside { content, message }.boxed()
}

struct Outside<'a, M> {
    content: Element<'a, M>,
    message: M,
}

impl<M> iced::advanced::widget::Meta for Outside<'_, M> {}

impl<M: Clone> Widget<M, Theme, Renderer> for Outside<'_, M> {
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
        self.content.operate(&mut tree.children[0], layout, viewport, renderer, op);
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
        // Whatever else the press does (selecting another row, say) still happens: it is not captured here.
        if let Event::Mouse(mouse::Event::ButtonPressed(_)) = event {
            if cursor.position().is_some_and(|p| !layout.bounds().contains(p)) {
                shell.publish(self.message.clone());
            }
        }
        self.content.update(&mut tree.children[0], event, layout, cursor, renderer, shell, viewport);
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.content.draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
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
        self.content.overlay(&mut tree.children[0], layout, renderer, viewport, translation, window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::widget::{column, text_input};
    use iced::Point;

    fn presses_at(y: f32) -> Vec<&'static str> {
        let field = on_press_outside(text_input("", "Nominal").on_input(|_| "typed").boxed(), "commit");
        let page = column![field, iced::widget::Space::new().height(80)].boxed();
        let mut sim = crate::widgets::simulator(Size::new(200.0, 120.0), page);
        sim.point_at(Point::new(50.0, y));
        let _ = sim.simulate([Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
        sim.into_messages().filter(|m| *m == "commit").collect()
    }

    #[test]
    fn a_press_outside_commits_and_one_inside_does_not() {
        assert_eq!(presses_at(100.0), ["commit"]);
        assert!(presses_at(8.0).is_empty());
    }
}
