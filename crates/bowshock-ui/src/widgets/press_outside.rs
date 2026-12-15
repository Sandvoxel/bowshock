//! A press anywhere outside a widget as a message: the way a text field that edits in place commits when the user clicks away
//! (iced's text input has no blur message).

use super::forward::forward;
use iced::advanced::layout::Layout;
use iced::advanced::widget::Tree;
use iced::advanced::{Shell, Widget};
use iced::{mouse, Element, Event, Rectangle, Renderer, Theme, Widget as _};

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
    forward!(diff, size, layout, operate, draw, mouse_interaction, overlay);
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::widget::{column, text_input};
    use iced::{Point, Size};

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
