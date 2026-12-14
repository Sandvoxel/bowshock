//! What an app-drawn title bar needs from the window: a region that moves it and a frame that resizes it. The OS draws neither once
//! its decorations are off, so both are asked of it by message (iced's `window::drag` and `window::drag_resize`).

use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse::{click, Click};
use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{overlay, renderer, Shell, Widget};
use iced::window::Direction;
use iced::{mouse, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, Widget as _};

/// How far the pointer travels from a press before it is a drag, px: a press that stays put can still be half of a double click.
const DRAG_SLOP: f32 = 3.0;
/// Width of the resize band along each side, px.
const EDGE: f32 = 5.0;
/// How far along a side the diagonal resize reaches from a corner, px.
const CORNER: f32 = 12.0;

/// `content` as a region that moves the window: a press on it that the content leaves alone starts a drag once the pointer moves,
/// a double click and a right click publish their own messages.
pub fn drag_area<'a, M: Clone + 'a>(content: Element<'a, M>) -> DragArea<'a, M> {
    DragArea { content, on_drag: None, on_double_click: None, on_right_click: None }
}

/// See [`drag_area`].
pub struct DragArea<'a, M> {
    content: Element<'a, M>,
    on_drag: Option<M>,
    on_double_click: Option<M>,
    on_right_click: Option<M>,
}

impl<M> DragArea<'_, M> {
    /// Published once when a press moves away from where it landed; the OS takes the pointer from there.
    pub fn on_drag(mut self, message: M) -> Self {
        self.on_drag = Some(message);
        self
    }

    /// Published on the second press of a double click.
    pub fn on_double_click(mut self, message: M) -> Self {
        self.on_double_click = Some(message);
        self
    }

    /// Published on a right press.
    pub fn on_right_click(mut self, message: M) -> Self {
        self.on_right_click = Some(message);
        self
    }
}

#[derive(Default)]
struct DragState {
    /// Where the left button went down, while a drag may still begin.
    armed: Option<Point>,
    last_click: Option<Click>,
}

impl<M> iced::advanced::widget::Meta for DragArea<'_, M> {}

impl<M: Clone> Widget<M, Theme, Renderer> for DragArea<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<DragState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(DragState::default())
    }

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
        self.content.update(&mut tree.children[0], event, layout, cursor, renderer, shell, viewport);
        if shell.is_event_captured() {
            return;
        }
        let state = tree.state.downcast_mut::<DragState>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(at) = cursor.position_over(layout.bounds()) else { return };
                let click = Click::new(at, mouse::Button::Left, state.last_click);
                if click.kind() == click::Kind::Double {
                    state.armed = None;
                    state.last_click = None;
                    if let Some(message) = &self.on_double_click {
                        shell.publish(message.clone());
                    }
                } else {
                    state.armed = Some(at);
                    state.last_click = Some(click);
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if let Some(from) = state.armed {
                    if from.distance(*position) >= DRAG_SLOP {
                        state.armed = None;
                        if let Some(message) = &self.on_drag {
                            shell.publish(message.clone());
                        }
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => state.armed = None,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) if cursor.is_over(layout.bounds()) => {
                if let Some(message) = &self.on_right_click {
                    shell.publish(message.clone());
                    shell.capture_event();
                }
            }
            _ => {}
        }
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

impl<'a, M: Clone + 'a> From<DragArea<'a, M>> for Element<'a, M> {
    fn from(area: DragArea<'a, M>) -> Self {
        area.boxed()
    }
}

/// `content` with the window's resize edges laid over it: a press in the band along its sides and corners asks `on_resize` for
/// that direction and never reaches the content.
pub fn resize_edges<'a, M: 'a>(content: Element<'a, M>, on_resize: impl Fn(Direction) -> M + 'a) -> ResizeEdges<'a, M> {
    ResizeEdges { content, on_resize: Box::new(on_resize), enabled: true }
}

/// See [`resize_edges`].
pub struct ResizeEdges<'a, M> {
    content: Element<'a, M>,
    on_resize: Box<dyn Fn(Direction) -> M + 'a>,
    enabled: bool,
}

impl<M> ResizeEdges<'_, M> {
    /// Whether the edges act (a maximized window has none). Default on.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// Which resize edge of `bounds` the point `p` is on: the band of [`EDGE`] px inside each side, and within [`CORNER`] px of a corner
/// along either side the diagonal. `None` in the interior and outside `bounds`.
pub fn edge(bounds: Rectangle, p: Point) -> Option<Direction> {
    if !bounds.contains(p) {
        return None;
    }
    let (left, right) = (p.x - bounds.x, bounds.x + bounds.width - p.x);
    let (top, bottom) = (p.y - bounds.y, bounds.y + bounds.height - p.y);
    let near = |a: f32| a < EDGE;
    let corner = |a: f32| a < CORNER;
    let west = near(left) || (near(top) || near(bottom)) && corner(left);
    let east = near(right) || (near(top) || near(bottom)) && corner(right);
    let north = near(top) || (near(left) || near(right)) && corner(top);
    let south = near(bottom) || (near(left) || near(right)) && corner(bottom);
    match (north, south, west, east) {
        (true, _, true, _) => Some(Direction::NorthWest),
        (true, _, _, true) => Some(Direction::NorthEast),
        (_, true, true, _) => Some(Direction::SouthWest),
        (_, true, _, true) => Some(Direction::SouthEast),
        (true, ..) => Some(Direction::North),
        (_, true, ..) => Some(Direction::South),
        (_, _, true, _) => Some(Direction::West),
        (_, _, _, true) => Some(Direction::East),
        _ => None,
    }
}

impl<M> iced::advanced::widget::Meta for ResizeEdges<'_, M> {}

impl<M> Widget<M, Theme, Renderer> for ResizeEdges<'_, M> {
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
        if self.enabled && matches!(event, Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))) {
            let direction = cursor.position().and_then(|p| edge(layout.bounds(), p));
            if let Some(direction) = direction {
                shell.publish((self.on_resize)(direction));
                shell.capture_event();
                return;
            }
        }
        self.content.update(&mut tree.children[0], event, layout, cursor, renderer, shell, viewport);
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.content.draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let direction = if self.enabled { cursor.position().and_then(|p| edge(layout.bounds(), p)) } else { None };
        match direction {
            Some(Direction::East | Direction::West) => mouse::Interaction::ResizingHorizontally,
            Some(Direction::North | Direction::South) => mouse::Interaction::ResizingVertically,
            Some(Direction::NorthWest | Direction::SouthEast) => mouse::Interaction::ResizingDiagonallyDown,
            Some(Direction::NorthEast | Direction::SouthWest) => mouse::Interaction::ResizingDiagonallyUp,
            None => self.content.mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer),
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
        self.content.overlay(&mut tree.children[0], layout, renderer, viewport, translation, window)
    }
}

impl<'a, M: 'a> From<ResizeEdges<'a, M>> for Element<'a, M> {
    fn from(edges: ResizeEdges<'a, M>) -> Self {
        edges.boxed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::widget::{button, Space};

    const BOUNDS: Rectangle = Rectangle { x: 10.0, y: 20.0, width: 200.0, height: 100.0 };

    fn at(x: f32, y: f32) -> Option<Direction> {
        edge(BOUNDS, Point::new(x, y))
    }

    #[test]
    fn the_band_along_each_side_resizes_that_side() {
        assert!(matches!(at(100.0, 20.0), Some(Direction::North)));
        assert!(matches!(at(100.0, 24.0), Some(Direction::North)));
        assert!(matches!(at(100.0, 119.0), Some(Direction::South)));
        assert!(matches!(at(10.0, 70.0), Some(Direction::West)));
        assert!(matches!(at(14.0, 70.0), Some(Direction::West)));
        assert!(matches!(at(209.0, 70.0), Some(Direction::East)));
    }

    #[test]
    fn the_corners_resize_diagonally_along_either_side() {
        assert!(matches!(at(10.0, 20.0), Some(Direction::NorthWest)));
        assert!(matches!(at(20.0, 22.0), Some(Direction::NorthWest)), "along the top, inside the corner reach");
        assert!(matches!(at(12.0, 30.0), Some(Direction::NorthWest)), "along the left side, inside the corner reach");
        assert!(matches!(at(209.0, 20.0), Some(Direction::NorthEast)));
        assert!(matches!(at(10.0, 119.0), Some(Direction::SouthWest)));
        assert!(matches!(at(209.0, 119.0), Some(Direction::SouthEast)));
        assert!(matches!(at(100.0, 22.0), Some(Direction::North)), "past the corner reach it is the plain side");
        assert!(matches!(at(12.0, 60.0), Some(Direction::West)));
    }

    #[test]
    fn the_interior_and_outside_are_not_edges() {
        assert!(at(100.0, 70.0).is_none());
        assert!(at(15.0, 25.0).is_none(), "just inside the band's depth on both axes");
        assert!(at(9.0, 70.0).is_none());
        assert!(at(100.0, 120.0).is_none());
        assert!(at(210.0, 70.0).is_none());
        assert!(at(100.0, 19.0).is_none());
    }

    const PRESS: Event = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    const RELEASE: Event = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));

    fn moved(x: f32, y: f32) -> Event {
        Event::Mouse(mouse::Event::CursorMoved { position: Point::new(x, y) })
    }

    fn messages(content: Element<'static, &'static str>, events: impl IntoIterator<Item = Event>) -> Vec<&'static str> {
        let area = drag_area(content).on_drag("drag").on_double_click("double");
        let mut sim = crate::widgets::simulator(Size::new(400.0, 100.0), Element::from(area));
        sim.point_at(Point::new(100.0, 50.0));
        let _ = sim.simulate(events);
        sim.into_messages().collect()
    }

    fn blank() -> Element<'static, &'static str> {
        Space::new().width(Length::Fill).height(Length::Fill).boxed()
    }

    #[test]
    fn a_drag_area_reads_press_motion_and_double_clicks() {
        // A drag starts on motion after a press, not on the press.
        assert!(messages(blank(), [PRESS]).is_empty());
        assert!(messages(blank(), [PRESS, moved(101.0, 50.0)]).is_empty(), "under the slop");
        assert_eq!(messages(blank(), [PRESS, moved(104.0, 50.0), moved(120.0, 50.0)]), ["drag"], "once");
        assert!(messages(blank(), [moved(120.0, 50.0)]).is_empty(), "no press, no drag");
        assert!(messages(blank(), [PRESS, RELEASE, moved(120.0, 50.0)]).is_empty(), "released before moving");

        // Two quick clicks in one place are a double click.
        assert_eq!(messages(blank(), [PRESS, RELEASE, PRESS, RELEASE]), ["double"]);
        assert!(messages(blank(), [PRESS, RELEASE]).is_empty());

        // A press a child button takes is neither a drag nor a double click.
        let child = || -> Element<'static, &'static str> { button(Space::new().width(Length::Fill).height(Length::Fill)).on_press("pressed").boxed() };
        assert_eq!(messages(child(), [PRESS, moved(130.0, 50.0), RELEASE]), ["pressed"]);
        assert_eq!(messages(child(), [PRESS, RELEASE, PRESS, RELEASE]), ["pressed", "pressed"]);
    }
}
