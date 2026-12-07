//! Drive targets: names a drive script (`drive.rs`) can press where no text says what a thing is (an icon tile, a dropdown's
//! closed face, a bar drawn on a canvas).
//!
//! A target is a widget [`Id`]. Two shapes:
//!
//! * a **singleton** is a plain id (`shell-view`, `compare-menu`): wrap the widget with [`mark`], and a script says `click #shell-view`;
//! * a **family** has a kind and a name (`tile:Nose cone`, `lane:Fin set`): the id is [`id`]`(kind, name)`, and a script says
//!   `click tile "Nose cone"`. [`KINDS`] lists the kinds the script syntax knows.
//!
//! The emulator finds a widget by id wherever a container reports it, so [`mark`] wraps a widget in an id'd container (which keeps
//! its size). A canvas draws its own bars, which no widget reports: [`over`] wraps it and reports one rectangle per bar.
//! Nothing here changes how a widget lays out, draws or reacts; the ids are read only by the drive harness.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{overlay, renderer, Shell, Widget};
use iced::widget::{container, Id};
use iced::{mouse, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, Widget as _};

/// A parts-bin tile or row (named as its hover tip names it: `Nose cone`, `H128W`).
pub const TILE: &str = "tile";
/// A category button of the parts bin's rail (`Fins & guides`).
pub const RAIL: &str = "rail";
/// A bar of Station Lanes (the part's name, or the motor's; `lane "Body tube" 2` is the second of that name).
pub const LANE: &str = "lane";
/// An accordion section's head, by its title as written (`section "Geometry"`).
pub const SECTION: &str = "section";
/// A saved assembly's tile in the shelf's "This rocket" list, by its name (`shelf "Payload section"`).
pub const SHELF: &str = "shelf";
/// A saved assembly's tile in the shelf's Library list, by its name (`library "Payload section"`).
pub const LIBRARY: &str = "library";

/// A part drawn on the Parts screen's profile (its name; `profile "Centering ring" 2` is the second of that name).
pub const PROFILE: &str = "profile";

/// A material chip of the Parts screen's material filter (its name as shown, without the count: `material "Fiberglass"`).
pub const MATERIAL: &str = "material";

/// The kinds `drive.rs` accepts in `click <kind> "<name>"`.
pub const KINDS: [&str; 8] = [TILE, RAIL, LANE, SECTION, SHELF, LIBRARY, PROFILE, MATERIAL];

/// The id of the `name` of a family `kind`.
pub fn id(kind: &str, name: &str) -> Id {
    Id::from(format!("{kind}:{name}"))
}

/// `content`, findable by a drive script as `id` (the container takes the content's size).
pub fn mark<'a, M: 'a>(content: impl Into<Element<'a, M>>, id: Id) -> Element<'a, M> {
    container(content.into()).id(id).boxed()
}

/// `content` with extra targets for a drive script: `targets(size)` lists, for a content `size` wide and high, the targets and
/// where each sits inside it (relative to its top left corner).
pub fn over<'a, M: 'a>(content: impl Into<Element<'a, M>>, targets: impl Fn(Size) -> Vec<(Id, Rectangle)> + 'a) -> Element<'a, M> {
    iced::Widget::boxed(Over { content: content.into(), targets: Box::new(targets) })
}

struct Over<'a, M> {
    content: Element<'a, M>,
    targets: Box<dyn Fn(Size) -> Vec<(Id, Rectangle)> + 'a>,
}

impl<M> iced::advanced::widget::Meta for Over<'_, M> {}

impl<M> Widget<M, Theme, Renderer> for Over<'_, M> {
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

    fn operate(&mut self, tree: &mut Tree, layout: Layout, viewport: &Rectangle, renderer: &Renderer, operation: &mut dyn Operation) {
        let bounds = layout.bounds();
        for (id, rect) in (self.targets)(bounds.size()) {
            operation.container(Some(&id), rect + Vector::new(bounds.x, bounds.y), viewport);
        }
        self.content.operate(&mut tree.children[0], layout, viewport, renderer, operation);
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
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.content.draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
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
