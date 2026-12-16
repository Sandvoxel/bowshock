//! GroundTrack (design/components/GroundTrack): the flight seen from above, north up, equal scale, with rings, wind, one
//! track per flight and landing labels. Linked to the time plots through the hover time.

mod data;
mod draw;
mod overlay;

use crate::units::{Quantity, Unit, UnitSystem};

use std::time::{Duration, Instant};

use iced::advanced::image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::text::Alignment;
use iced::advanced::widget::{self, Meta, Tree};
use iced::advanced::Shell;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, LineCap, LineDash, Path, Stroke, Text};
use iced::{alignment, mouse, window, Background, Color, Element, Fill, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector, Widget};

use super::plot::SeriesColor;
use crate::theme::{self, MONO};
use crate::tokens::{Tokens, TEXT_LABEL};

use self::overlay::*;
pub use data::{bearing_deg, confidence_ellipse, landing_label, ring_spacing, Dropped, Ellipse, GroundTrack, Track, TrackPoint, Wind};

const GLYPH_EM: f32 = 0.6;
const DOUBLE_CLICK: Duration = Duration::from_millis(350);
/// Hover reach of a track, in px.
const HIT_PX: f32 = 8.0;
/// Click reach of a landing marker, in px.
const LANDING_HIT_PX: f32 = 10.0;
/// Rings are drawn at least this many px apart.
const RING_MIN_PX: f32 = 60.0;
/// 95 % of a 2-D normal lies inside the ellipse whose squared Mahalanobis radius is the χ² quantile with 2 dof, 5.991.
const CHI2_95_2DOF: f64 = 5.991;
/// A halo's extra width in px: each side of a line or dot gets this much of the surface colour around it.
const HALO_PX: f32 = 2.5;

/// What a ground track tells the app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GroundMessage {
    /// The cursor is over a track at this flight time (move the time plots' crosshair), or left it.
    Hover(Option<f64>),
    /// A landing marker was clicked: select that flight (index into [`GroundTrack::tracks`]).
    Select(usize),
    /// The ground the view shows now (it was panned, zoomed or resized): sent only by a view with imagery
    /// ([`GroundTrackView::imagery`]), so the app can fetch the tiles it needs.
    Region(Region),
}

/// The ground a view shows: its edges in metres east and north of the pad, and how many metres one pixel spans.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    /// The west edge (m east of the pad).
    pub west: f64,
    /// The south edge (m north of the pad).
    pub south: f64,
    /// The east edge.
    pub east: f64,
    /// The north edge.
    pub north: f64,
    /// Metres per pixel.
    pub metres_per_px: f64,
}

/// One satellite image tile under the tracks: its edges in metres east and north of the pad and the image.
#[derive(Debug, Clone)]
pub struct MapTile {
    /// The west edge (m east of the pad).
    pub west: f64,
    /// The south edge (m north of the pad).
    pub south: f64,
    /// The east edge.
    pub east: f64,
    /// The north edge.
    pub north: f64,
    /// The tile's pixels.
    pub handle: image::Handle,
}

/// Which of the canvas' notes are drawn: all but [`Marks::names_on_hover`] by default.
#[derive(Clone, Copy)]
struct Marks {
    wind_note: bool,
    field_note: bool,
    ring_labels: bool,
    scale_bar: bool,
    names_on_hover: bool,
}

/// The ground track canvas.
pub struct GroundTrackView<'a> {
    data: &'a GroundTrack,
    hover_time: Option<f64>,
    /// The satellite tiles drawn under everything (coarse first), the region the app last heard of and the opacity of the ground
    /// colour laid over them, when imagery is on.
    imagery: Option<(&'a [MapTile], Option<Region>, f32)>,
    marks: Marks,
}

impl<'a> GroundTrackView<'a> {
    /// A view of `data`, with a dot on each track at `hover_time` (the time plots' crosshair), if any.
    pub fn new(data: &'a GroundTrack, hover_time: Option<f64>) -> Self {
        let marks = Marks { wind_note: true, field_note: true, ring_labels: true, scale_bar: true, names_on_hover: false };
        GroundTrackView { data, hover_time, imagery: None, marks }
    }

    /// `false` draws the wind arrow without its `WIND 2.2 m/s · 250°` text (the screen's conditions already say it).
    pub fn wind_note(mut self, on: bool) -> Self {
        self.marks.wind_note = on;
        self
    }

    /// `false` draws the field ring without its `FIELD 300 m` key.
    pub fn field_note(mut self, on: bool) -> Self {
        self.marks.field_note = on;
        self
    }

    /// `false` draws the range rings without their distance labels (the scale bar says the scale).
    pub fn ring_labels(mut self, on: bool) -> Self {
        self.marks.ring_labels = on;
        self
    }

    /// `false` leaves out the scale bar at the bottom right (the ring labels say the scale).
    pub fn scale_bar(mut self, on: bool) -> Self {
        self.marks.scale_bar = on;
        self
    }

    /// Writes a landing's label only while the pointer is over its marker.
    pub fn names_on_hover(mut self, on: bool) -> Self {
        self.marks.names_on_hover = on;
        self
    }

    /// Draws `tiles` (coarse first) under a `scrim` of the ground colour (0 to 1) beneath the tracks, and sends
    /// [`GroundMessage::Region`] when the ground shown differs from `reported`. Marks over imagery get a halo.
    pub fn imagery(mut self, tiles: &'a [MapTile], reported: Option<Region>, scrim: f32) -> Self {
        self.imagery = Some((tiles, reported, scrim));
        self
    }

    /// The canvas filling its space (over its imagery, when it has some); `.map` it into the app's message.
    pub fn element(self) -> Element<'a, GroundMessage> {
        let (data, imagery) = (self.data, self.imagery);
        let canvas = canvas::Canvas::new(self).width(Fill).height(Fill).boxed();
        match imagery {
            Some((tiles, reported, scrim)) => Imagery { canvas, data, tiles, reported, scrim }.boxed(),
            None => canvas,
        }
    }
}

/// The region `data` shows in a view `size` px across at the canvas' first zoom and pan (before any gesture): what the app
/// fetches for until the view reports its own.
pub fn initial_region(data: &GroundTrack, size: Size) -> Region {
    Xf::new(data, size, &View::default()).region(size)
}

/// Satellite tiles under a ground track canvas. The canvas draws its marks as meshes, which a renderer puts under any image in the
/// same layer, so the tiles are drawn here first and the canvas in a layer over them; they follow the canvas' own pan and zoom.
struct Imagery<'a> {
    canvas: Element<'a, GroundMessage>,
    data: &'a GroundTrack,
    tiles: &'a [MapTile],
    reported: Option<Region>,
    scrim: f32,
}

impl Imagery<'_> {
    /// The canvas' pan and zoom (its widget state) as a transform for a view `size` px across.
    fn xf(&self, tree: &Tree, size: Size) -> Xf {
        let view = tree.children.first().map(|c| c.state.downcast_ref::<View>());
        Xf::new(self.data, size, view.unwrap_or(&View::default()))
    }
}

impl Meta for Imagery<'_> {}

impl widget::Widget<GroundMessage, Theme, Renderer> for Imagery<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.canvas));
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        let canvas = &mut self.canvas;
        layout::contained(tree, limits, Length::Fill, Length::Fill, |child, limits| {
            canvas.layout(child, renderer, limits);
            child.size
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, GroundMessage>,
        viewport: &Rectangle,
    ) {
        if let Some((child_layout, child)) = layout.iter_mut(&mut tree.children).next() {
            self.canvas.update(child, event, child_layout, cursor, renderer, shell, viewport);
        }
        // Every frame drawn: tell the app when the ground shown has changed.
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            let size = layout.bounds().size();
            let region = self.xf(tree, size).region(size);
            if size.width > 0.0 && size.height > 0.0 && self.reported != Some(region) {
                shell.publish(GroundMessage::Region(region));
            }
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        layout
            .iter(&tree.children)
            .next()
            .map_or(mouse::Interaction::default(), |(l, child)| self.canvas.mouse_interaction(child, l, cursor, viewport, renderer))
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout, cursor: mouse::Cursor, viewport: &Rectangle) {
        use iced::advanced::image::Renderer as _;
        use iced::advanced::Renderer as _;
        let t = theme::tokens(theme);
        let bounds = layout.bounds();
        let quad = |renderer: &mut Renderer, color: Color| {
            renderer.fill_quad(renderer::Quad { bounds, ..renderer::Quad::default() }, Background::Color(color));
        };
        quad(renderer, t.bg_200);
        let xf = self.xf(tree, bounds.size());
        for tile in self.tiles {
            let (a, b) = (xf.to_screen(tile.west, tile.north), xf.to_screen(tile.east, tile.south));
            // Half a pixel more each way, so neighbouring tiles never leave a seam between them.
            let rect = Rectangle::new(Point::new(bounds.x + a.x - 0.5, bounds.y + a.y - 0.5), Size::new(b.x - a.x + 1.0, b.y - a.y + 1.0));
            if rect.width >= 1.5 && rect.intersects(&bounds) {
                renderer.draw_image(image::Image::new(tile.handle.clone()), rect, bounds);
            }
        }
        // The scrim keeps the tracks, rings and labels readable over the photograph.
        quad(renderer, Color { a: self.scrim, ..t.bg_200 });
        if let Some((child_layout, child)) = layout.iter(&tree.children).next() {
            renderer.with_layer(bounds, |renderer| self.canvas.draw(child, renderer, theme, style, child_layout, cursor, viewport));
        }
    }
}

/// Pan, zoom and gesture state, local to the canvas (independent of the time-axis zoom stack).
pub struct View {
    zoom: f32,
    pan: Vector,
    drag: Option<(Point, Vector)>,
    last_click: Option<(Instant, Point)>,
    over_track: bool,
}

impl Default for View {
    fn default() -> Self {
        View { zoom: 1.0, pan: Vector::new(0.0, 0.0), drag: None, last_click: None, over_track: false }
    }
}

/// Metres ↔ pixels for the current size, pan and zoom.
struct Xf {
    /// Screen position of the world centre.
    origin: Point,
    /// World centre (east, north).
    centre: (f64, f64),
    /// Pixels per metre.
    scale: f32,
}

impl Xf {
    /// The fit that shows the whole extent with a margin, then the view's zoom and pan on top.
    fn new(data: &GroundTrack, size: Size, view: &View) -> Xf {
        let (e0, n0, e1, n1) = data.extent();
        let (w, h) = (((e1 - e0) as f32).max(40.0), ((n1 - n0) as f32).max(40.0));
        let fit = (size.width / w).min(size.height / h) * 0.72;
        Xf {
            origin: Point::new(size.width / 2.0 + view.pan.x, size.height / 2.0 + view.pan.y),
            centre: ((e0 + e1) / 2.0, (n0 + n1) / 2.0),
            scale: fit * view.zoom,
        }
    }

    fn to_screen(&self, east: f64, north: f64) -> Point {
        Point::new(self.origin.x + (east - self.centre.0) as f32 * self.scale, self.origin.y - (north - self.centre.1) as f32 * self.scale)
    }

    fn pad(&self) -> Point {
        self.to_screen(0.0, 0.0)
    }

    /// The ground a view `size` px across shows.
    fn region(&self, size: Size) -> Region {
        let scale = f64::from(self.scale);
        Region {
            west: self.centre.0 - f64::from(self.origin.x) / scale,
            east: self.centre.0 + f64::from(size.width - self.origin.x) / scale,
            north: self.centre.1 + f64::from(self.origin.y) / scale,
            south: self.centre.1 - f64::from(size.height - self.origin.y) / scale,
            metres_per_px: 1.0 / scale,
        }
    }
}

impl canvas::Program<GroundMessage> for GroundTrackView<'_> {
    type State = View;

    fn update(&self, st: &mut View, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<GroundMessage>> {
        let local = cursor.position().map(|p| Point::new(p.x - bounds.x, p.y - bounds.y));
        let xf = Xf::new(self.data, bounds.size(), st);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds)?;
                for (i, track) in self.data.tracks.iter().enumerate() {
                    if let Some(l) = track.landing() {
                        if xf.to_screen(l.east, l.north).distance(p) <= LANDING_HIT_PX {
                            return Some(Action::publish(GroundMessage::Select(i)).and_capture());
                        }
                    }
                }
                let now = Instant::now();
                if st.last_click.is_some_and(|(then, at)| now.duration_since(then) < DOUBLE_CLICK && at.distance(p) < 6.0) {
                    // Double-click fits all tracks.
                    st.last_click = None;
                    st.zoom = 1.0;
                    st.pan = Vector::new(0.0, 0.0);
                    return Some(Action::request_redraw().and_capture());
                }
                st.last_click = Some((now, p));
                st.drag = Some((p, st.pan));
                Some(Action::capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => st.drag.take().map(|_| Action::capture()),
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some((from, pan0)) = st.drag {
                    let p = local?;
                    st.pan = pan0 + (p - from);
                    return Some(Action::request_redraw().and_capture());
                }
                match local.filter(|p| bounds.contains(Point::new(p.x + bounds.x, p.y + bounds.y))).and_then(|p| self.data.nearest(&xf, p, HIT_PX)) {
                    Some((_, point)) => {
                        st.over_track = true;
                        let same = self.hover_time.is_some_and(|t| (t - point.t).abs() < 1e-6);
                        (!same).then(|| Action::publish(GroundMessage::Hover(Some(point.t))))
                    }
                    None => std::mem::take(&mut st.over_track).then(|| Action::publish(GroundMessage::Hover(None))),
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) if st.over_track => {
                st.over_track = false;
                Some(Action::publish(GroundMessage::Hover(None)))
            }
            Event::Mouse(mouse::Event::WheelScrolled { .. } | mouse::Event::PinchGesture { .. }) => {
                let p = cursor.position_in(bounds)?;
                // The wheel steps by notch (or by pixels of trackpad scroll); a pinch zooms by the gesture's own amount.
                let step = match event {
                    Event::Mouse(mouse::Event::PinchGesture { delta, .. }) => super::pinch::factor(*delta),
                    Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                        let lines = match delta {
                            mouse::ScrollDelta::Lines { y, .. } => *y,
                            mouse::ScrollDelta::Pixels { y, .. } => *y / 40.0,
                        };
                        1.15f32.powf(lines)
                    }
                    _ => return None,
                };
                // Zoom around the cursor: the world point under it stays put.
                let zoom = (st.zoom * step).clamp(0.2, 400.0);
                let k = zoom / st.zoom;
                let centre = Point::new(bounds.width / 2.0, bounds.height / 2.0);
                let under = Vector::new(p.x - centre.x - st.pan.x, p.y - centre.y - st.pan.y);
                st.pan = Vector::new(p.x - centre.x - under.x * k, p.y - centre.y - under.y * k);
                st.zoom = zoom;
                Some(Action::request_redraw().and_capture())
            }
            _ => None,
        }
    }

    fn mouse_interaction(&self, st: &View, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if st.drag.is_some() {
            return mouse::Interaction::Grabbing;
        }
        let Some(p) = cursor.position_in(bounds) else { return mouse::Interaction::default() };
        let xf = Xf::new(self.data, bounds.size(), st);
        let on_landing = self.data.tracks.iter().filter_map(|t| t.landing()).any(|l| xf.to_screen(l.east, l.north).distance(p) <= LANDING_HIT_PX);
        if on_landing {
            mouse::Interaction::Pointer
        } else if self.data.nearest(&xf, p, HIT_PX).is_some() {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::Grab
        }
    }

    fn draw(&self, st: &View, renderer: &Renderer, theme: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        self.draw_canvas(st, renderer, theme, bounds, cursor)
    }
}

#[cfg(test)]
mod tests;
