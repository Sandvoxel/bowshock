//! The canvas that draws and drives a [`PlotGroup`]: panels, events strip, selection band, synced crosshair.

use std::time::{Duration, Instant};

use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::layout::{self, Layout as WidgetLayout};
use iced::advanced::text::Alignment;
use iced::advanced::widget::{tree, Meta, Tree};
use iced::advanced::{renderer, Renderer as _, Shell, Widget};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, LineDash, LineJoin, Path, Stroke, Text};
use iced::{alignment, keyboard, mouse, Color, Element, Fill, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector};

mod chrome;
mod draw;
mod input;
mod tooltip;

use self::chrome::*;
use self::draw::*;
use self::tooltip::*;
use super::ticks::{decimals_for, even_count, even_range, even_ticks, fmt_fixed, nice_step, nice_ticks};
#[cfg(test)]
use super::PanelEditor;
use super::{window_points, EventMark, LabelAt, LineStyle, Panel, PanelAction, PlotGroup, PlotMessage, PlotState, Readout, Series, Tag, YTicks};
use crate::theme::{self, MONO, SANS};
use crate::tokens::{Tokens, TEXT_LABEL};

/// Width kept at the right of the plots for a second y axis' tick labels.
const RIGHT_GUTTER: f32 = 44.0;

/// Left gutter for y tick labels.
const GUTTER: f32 = 54.0;
/// Clear space right of the plots (besides the group's label margin).
const PAD_R: f32 = 12.0;
/// Row under each plot for x tick labels.
const TICK_H: f32 = 18.0;
/// Gap above each plot (room for the panel header / y-axis title above the curves).
const PANEL_TOP: f32 = 22.0;
const STRIP_TIMELINE_H: f32 = 40.0;
const STRIP_MINI_H: f32 = 26.0;
const STRIP_GAP: f32 = 4.0;
/// Height of one thin row of the strip under the events (a dropped stage's flight).
const STRIP_ROW_H: f32 = 16.0;
/// Reach of a band's edge handle.
const EDGE_GRAB: f32 = 5.0;
/// Shift-drag snaps to an event within this many px.
const SNAP_PX: f32 = 6.0;
/// A press that moves less than this is a click, not a drag.
const DRAG_SLOP: f32 = 3.0;
const DOUBLE_CLICK: Duration = Duration::from_millis(350);
/// Advance of a MONO glyph, in em (IBM Plex Mono is 600/1000).
const GLYPH_EM: f32 = 0.6;
const TAG_H: f32 = 20.0;
/// Distance between the staggered rows of event tags above the first plot.
const TAG_ROW_PITCH: f32 = 14.0;
/// Height of one event tag.
const EVENT_TAG_H: f32 = 13.0;
/// Width of a chip that stands for several events.
const COUNT_CHIP_W: f32 = 20.0;
/// Space kept between neighbouring event tags.
const TAG_GAP: f32 = 3.0;
/// Longest event name on a tag, in characters.
const TAG_CHARS: usize = 10;
/// How near (px) the pointer must be to an event line to light it.
const EVENT_REACH: f32 = 4.0;
/// Events closer together than this fraction of the full x range fall at one instant: a count chip of only such events does
/// not zoom.
const ONE_INSTANT: f64 = 1e-4;
const TAG_PAD: f32 = 6.0;
const FONT_TICK: f32 = TEXT_LABEL;
const FONT_SMALL: f32 = 10.0;
/// Height of the row under the bottom plot that holds the x axis title.
const AXIS_TITLE_H: f32 = 14.0;

/// The linked-plot canvas for one [`PlotGroup`], publishing [`PlotMessage`]s for the app to feed into
/// [`PlotState::update`].
#[derive(Clone, Copy)]
pub struct PlotView<'a> {
    group: &'a PlotGroup,
    state: &'a PlotState,
    pinned: bool,
    selection_chip: bool,
    readout: Readout,
    names_on_hover: bool,
    opts: Opts,
}

/// The options that change where things sit, so [`Layout`] needs them too.
#[derive(Clone, Copy)]
struct Opts {
    /// The boxed event tags above the first plot (and their count chips).
    tags: bool,
    /// x tick labels under the last plot only.
    shared_x: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { tags: true, shared_x: false }
    }
}

impl<'a> PlotView<'a> {
    /// A view of `group` in the zoom/hover/band state `state`.
    pub fn new(group: &'a PlotGroup, state: &'a PlotState) -> Self {
        PlotView { group, state, pinned: false, selection_chip: false, readout: Readout::Each, names_on_hover: false, opts: Opts::default() }
    }

    /// Where the value of the line under the pointer is written: in every panel ([`Readout::Each`], the default), in the panel
    /// under the pointer only, or nowhere (the guide line and the dots alone, for a screen that prints the numbers elsewhere).
    pub fn readout(mut self, readout: Readout) -> Self {
        self.readout = readout;
        self
    }

    /// Draws the lines' names (end labels, reference line labels, panel legends) only while the pointer is over the plots.
    pub fn names_on_hover(mut self, on: bool) -> Self {
        self.names_on_hover = on;
        self
    }

    /// `false` drops the boxed event tags above the first plot and their count chips; the event lines and the events strip stay,
    /// and hovering a line or a strip tick still names the event.
    pub fn event_tags(mut self, on: bool) -> Self {
        self.opts.tags = on;
        self
    }

    /// Writes the x tick labels under the last plot only: the panels share one axis.
    pub fn last_x_labels_only(mut self, on: bool) -> Self {
        self.opts.shared_x = on;
        self
    }

    fn layout(&self, size: Size) -> Layout {
        Layout::with(size, self.group, self.state, self.opts)
    }

    /// Keeps every editable panel's controls (`+ series`, move, remove) visible, as while a source picker is open; otherwise
    /// they show only under the pointer.
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    /// Draws the selection's range, width and key hints as a chip on the band, for a screen whose header carries no hint row
    /// ([`header_parts`](super::header_parts) with `compact`), so a drag costs no layout space.
    pub fn selection_chip(mut self, on: bool) -> Self {
        self.selection_chip = on;
        self
    }

    /// The canvas as an element filling its space; `.map` it into the app's message.
    pub fn element(self) -> Element<'a, PlotMessage> {
        iced::Widget::boxed(Layered { canvas: canvas::Canvas::new(self).width(Fill).height(Fill), view: self })
    }
}

/// The plot canvas with extra render layers over it: a canvas draws all its text over all its shapes, so what must cover
/// that text (hover tags, selection chip) and the popups above those get a layer each.
struct Layered<'a> {
    canvas: canvas::Canvas<PlotView<'a>, PlotMessage>,
    view: PlotView<'a>,
}

impl Meta for Layered<'_> {}

impl Widget<PlotMessage, Theme, Renderer> for Layered<'_> {
    fn size(&self) -> Size<Length> {
        Widget::<PlotMessage, Theme, Renderer>::size(&self.canvas)
    }

    fn tag(&self) -> tree::Tag {
        Widget::<PlotMessage, Theme, Renderer>::tag(&self.canvas)
    }

    fn state(&self) -> tree::State {
        Widget::<PlotMessage, Theme, Renderer>::state(&self.canvas)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        self.canvas.layout(tree, renderer, limits);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: WidgetLayout,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, PlotMessage>,
        viewport: &Rectangle,
    ) {
        self.canvas.update(tree, event, layout, cursor, renderer, shell, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: WidgetLayout, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.canvas.mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: WidgetLayout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        Widget::<PlotMessage, Theme, Renderer>::draw(&self.canvas, tree, renderer, theme, style, layout, cursor, viewport);
        let bounds = layout.bounds();
        if bounds.width < 1.0 || bounds.height < 1.0 {
            return;
        }
        let st = tree.state.downcast_ref::<Interaction>();
        for over in self.view.draw_over(st, renderer, theme, bounds, cursor) {
            renderer.with_layer(bounds, |renderer| {
                renderer.with_translation(Vector::new(bounds.x, bounds.y), |renderer| renderer.draw_geometry(over));
            });
        }
    }
}

/// The thin rows under the events strip, one per dropped stage: a bar over its span, its phases over it, and a tick per event
/// with its name beside it (key event first; a name that would overprint another is dropped).
fn draw_rows(f: &mut Frame, t: &Tokens, group: &PlotGroup, layout: &Layout, rect: Rectangle) {
    let (x0, x1) = (rect.x, rect.x + rect.width);
    let span = |a: f64, b: f64| (layout.strip_px(a).max(x0), layout.strip_px(b).min(x1));
    let free = |taken: &[(f32, f32)], a: f32, b: f32| a >= x0 && b <= x1 && taken.iter().all(|&(s, e)| a >= e + 4.0 || b + 4.0 <= s);
    let mid = alignment::Vertical::Center;
    for (i, row) in group.rows.iter().enumerate() {
        let y = rect.y + STRIP_ROW_H * i as f32;
        f.fill_rectangle(Point::new(x0, y + 12.0), Size::new(rect.width, 1.0), t.line_200);
        let (a, b) = span(row.from, row.to);
        if b > a {
            f.fill_rectangle(Point::new(a, y + 11.0), Size::new(b - a, 4.0), row.color.resolve(t));
        }
        // The phases over the bar's top half: its lower half keeps the flight's colour.
        for ph in &row.phases {
            let (a, b) = span(ph.from, ph.to);
            if b > a {
                f.fill_rectangle(Point::new(a, y + 11.0), Size::new(b - a, 2.0), ph.color.resolve(t));
            }
        }
        let mut events: Vec<&EventMark> = row.events.iter().collect();
        events.sort_by(|a, b| b.is_key().cmp(&a.is_key()).then(a.x.total_cmp(&b.x)));
        let mut taken: Vec<(f32, f32)> = Vec::new();
        let mut ticks: Vec<(f32, f32)> = Vec::new();
        for e in events {
            let px = crisp(layout.strip_px(e.x));
            let color = e.role.color().resolve(t);
            line(f, Point::new(px, y + 3.0), Point::new(px, y + 15.0), color, 1.0, LineStyle::Solid);
            ticks.push((px - 1.0, px + 1.0));
            let text = e.label.to_uppercase();
            let w = mono_width(text.chars().count(), FONT_SMALL);
            if let Some(start) = [px + 3.0, px - 3.0 - w].into_iter().find(|&s| free(&taken, s, s + w)) {
                put(f, &text, Point::new(start, y + 6.0), color, FONT_SMALL, Alignment::Left, mid, MONO);
                taken.push((start, start + w));
            }
        }
        let name = row.name.to_uppercase();
        let w = mono_width(name.chars().count(), FONT_SMALL);
        let gutter = x0 - 6.0 - 4.0;
        taken.extend(ticks);
        if w <= gutter {
            put(f, &name, Point::new(6.0, y + 6.0), t.ink_faint, FONT_SMALL, Alignment::Left, mid, MONO);
        } else if free(&taken, x1 - w, x1) {
            put(f, &name, Point::new(x1, y + 6.0), t.ink_faint, FONT_SMALL, Alignment::Right, mid, MONO);
        } else {
            let fit = (gutter / (FONT_SMALL * GLYPH_EM)).floor().max(1.0) as usize;
            let cut: String = name.chars().take(fit - 1).chain(['…']).collect();
            put(f, &cut, Point::new(6.0, y + 6.0), t.ink_faint, FONT_SMALL, Alignment::Left, mid, MONO);
        }
    }
}

/// The x axis title (`Time · s`, `Mach number`) in the row under the bottom plot's tick labels, at the right end of the axis.
fn draw_axis_title(f: &mut Frame, t: &Tokens, group: &PlotGroup, layout: &Layout) {
    let title = group.x.title();
    if title.is_empty() || layout.plots.is_empty() {
        return;
    }
    put(f, &title, Point::new(layout.x1, layout.bottom + 1.0), t.ink_muted, FONT_SMALL, Alignment::Right, alignment::Vertical::Top, MONO);
}

/// The selection chip: `31.1 – 67.6 s · Δ 36.54 s   Enter zoom · Esc clear` in `accent` on a framed backing, centred on the band
/// (kept inside the plots) just under the first panel's header row.
fn draw_selection_chip(f: &mut Frame, t: &Tokens, group: &PlotGroup, layout: &Layout, (a, b): (f64, f64)) {
    let Some(first) = layout.plots.first() else { return };
    let text = format!("{} · Δ {}   Enter zoom · Esc clear", group.x.format_range(a, b), group.x.format_width(b - a));
    let w = mono_width(text.chars().count(), FONT_SMALL) + 2.0 * TAG_PAD;
    let mid = (layout.px(a).max(layout.x0) + layout.px(b).min(layout.x1)) / 2.0;
    let x = (mid - w / 2.0).clamp(layout.x0, (layout.x1 - w).max(layout.x0)).round();
    let y = (first.y + CHIP_H + 8.0).round();
    f.fill_rectangle(Point::new(x, y), Size::new(w, 16.0), t.bg_200);
    f.stroke_rectangle(Point::new(x + 0.5, y + 0.5), Size::new(w - 1.0, 15.0), Stroke::default().with_color(t.accent).with_width(1.0));
    put(f, &text, Point::new(x + TAG_PAD, y + 8.0), t.accent, FONT_SMALL, Alignment::Left, alignment::Vertical::Center, MONO);
}

// Layout

#[derive(Clone, Copy, PartialEq, Eq)]
enum StripKind {
    /// Events with phase bars (Simulate), always shown.
    Timeline,
    /// Minimap of the first series, shown while zoomed.
    Mini,
}

/// Where everything sits, computed from the canvas size and the group; shared by `draw` and `update`.
struct Layout {
    x0: f32,
    x1: f32,
    window: (f64, f64),
    full: (f64, f64),
    strip: Option<(Rectangle, StripKind)>,
    /// The thin rows under the strip (one per [`StripRow`]), when the group has a timeline.
    rows: Option<Rectangle>,
    plots: Vec<Rectangle>,
    top: f32,
    bottom: f32,
    /// Rows of event tags above the first plot (0 without events, 1 for a lone event, else 2).
    tag_rows: usize,
    /// Height of that tag block.
    tags_h: f32,
}

impl Layout {
    #[cfg(test)]
    fn new(size: Size, group: &PlotGroup, state: &PlotState) -> Layout {
        Layout::with(size, group, state, Opts::default())
    }

    fn with(size: Size, group: &PlotGroup, state: &PlotState, opts: Opts) -> Layout {
        let x0 = GUTTER;
        // A second y axis keeps a gutter at the right for its tick labels.
        let gutter = if group.panels.iter().any(|p| p.right.is_some()) { RIGHT_GUTTER } else { 0.0 };
        let x1 = (size.width - group.right_margin - PAD_R - gutter).max(x0 + 1.0);
        // Zoomed in, the overview (ALL: a mini curve with the window boxed) replaces the events strip, in the same height so the
        // plots do not jump (PlotZoom).
        let strip = if state.is_zoomed() {
            let h = if group.timeline { STRIP_TIMELINE_H } else { STRIP_MINI_H };
            Some((Rectangle::new(Point::new(x0, 0.0), Size::new(x1 - x0, h)), StripKind::Mini))
        } else if group.timeline {
            Some((Rectangle::new(Point::new(x0, 0.0), Size::new(x1 - x0, STRIP_TIMELINE_H)), StripKind::Timeline))
        } else {
            None
        };
        let rows = strip
            .filter(|_| group.timeline && !group.rows.is_empty())
            .map(|(r, _)| Rectangle::new(Point::new(r.x, r.y + r.height), Size::new(r.width, STRIP_ROW_H * group.rows.len() as f32)));
        let top = rows.or(strip.map(|(r, _)| r)).map_or(0.0, |r| r.y + r.height + STRIP_GAP);
        // A row under the bottom plot's tick labels names what the x axis measures.
        let title_h = if group.x.title().is_empty() { 0.0 } else { AXIS_TITLE_H };
        let bottom = (size.height - 2.0 - title_h).max(top);
        // The staggered rows of event tags above the first plot.
        let tag_rows = match group.events.len() {
            _ if !opts.tags => 0,
            0 => 0,
            1 => 1,
            _ => 2,
        };
        let tags_h = if tag_rows == 0 { 0.0 } else { 2.0 + TAG_ROW_PITCH * tag_rows as f32 };
        let total: f32 = group.panels.iter().map(|p| p.weight.max(0.01)).sum();
        let mut y = top;
        let plots = group
            .panels
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let slot = (bottom - top) * p.weight.max(0.01) / total.max(0.01);
                let lead = if i == 0 && tag_rows > 0 { tags_h + PANEL_TOP } else { PANEL_TOP };
                // Panels that share the bottom one's axis keep no room for tick labels.
                let tick_h = if opts.shared_x && i + 1 < group.panels.len() { 4.0 } else { TICK_H };
                let plot = Rectangle::new(Point::new(x0, y + lead), Size::new(x1 - x0, (slot - lead - tick_h).max(8.0)));
                y += slot;
                plot
            })
            .collect();
        Layout { x0, x1, window: state.window(), full: state.full(), strip, rows, plots, top, bottom, tag_rows, tags_h }
    }

    /// The block of event tag rows above the first plot, when there are events.
    fn tag_row(&self) -> Option<Rectangle> {
        let first = self.plots.first()?;
        (self.tags_h > 0.0).then(|| Rectangle::new(Point::new(self.x0, first.y - self.tags_h - PANEL_TOP), Size::new(self.x1 - self.x0, self.tags_h)))
    }

    fn width(&self) -> f32 {
        (self.x1 - self.x0).max(1.0)
    }

    /// Canvas x of data x.
    fn px(&self, x: f64) -> f32 {
        self.x0 + ((x - self.window.0) / (self.window.1 - self.window.0)) as f32 * self.width()
    }

    /// Data x at canvas x.
    fn x_at(&self, px: f32) -> f64 {
        self.window.0 + ((px - self.x0) / self.width()) as f64 * (self.window.1 - self.window.0)
    }

    /// Canvas x of data x on the overview strip, which always spans the full range.
    fn strip_px(&self, x: f64) -> f32 {
        self.x0 + ((x - self.full.0) / (self.full.1 - self.full.0)) as f32 * self.width()
    }

    fn strip_x_at(&self, px: f32) -> f64 {
        self.full.0 + ((px - self.x0) / self.width()) as f64 * (self.full.1 - self.full.0)
    }

    fn in_plots(&self, p: Point) -> bool {
        !self.plots.is_empty() && p.x >= self.x0 && p.x <= self.x1 && p.y >= self.top && p.y <= self.bottom
    }

    fn in_strip(&self, p: Point) -> bool {
        self.strip.is_some_and(|(r, _)| r.contains(p))
    }

    fn plots_span(&self) -> Option<(f32, f32)> {
        let first = self.plots.first()?;
        let last = self.plots.last()?;
        Some((first.y, last.y + last.height))
    }
}

// Interaction

/// Canvas-local interaction state: the gesture in progress. Everything that outlives a gesture lives in [`PlotState`].
#[derive(Default)]
pub struct Interaction {
    modifiers: keyboard::Modifiers,
    space: bool,
    hovering: bool,
    /// The last pointer position over the canvas.
    pointer: Option<Point>,
    /// The events under the pointer (what is highlighted), to redraw when they change.
    hot: Vec<usize>,
    drag: Option<Drag>,
    last_click: Option<(Instant, Point)>,
    /// A Cmd/Ctrl + scroll zoom is in progress (its level closes when the modifier is released).
    pinching: bool,
}

#[derive(Clone, Copy)]
enum Drag {
    /// Drawing a new band from `anchor`; `from` is the press x in px.
    Band { anchor: f64, from: f32, moved: bool },
    /// Moving one edge of the band; `fixed` is the other.
    Edge { fixed: f64 },
    /// Sliding the whole band; `grab` is the press offset from its start.
    Slide { grab: f64, len: f64 },
    /// Panning x: the window and the press x px at the start.
    Pan { window: (f64, f64), from: f32 },
    /// Dragging the overview window: `grab` is the press offset from the window's start.
    Strip { grab: f64 },
}

impl Interaction {
    fn shaping_band(&self) -> bool {
        matches!(self.drag, Some(Drag::Band { moved: true, .. } | Drag::Edge { .. } | Drag::Slide { .. }))
    }
}

impl canvas::Program<PlotMessage> for PlotView<'_> {
    type State = Interaction;

    fn update(&self, st: &mut Interaction, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<PlotMessage>> {
        let layout = self.layout(bounds.size());
        let local = cursor.position().map(|p| Point::new(p.x - bounds.x, p.y - bounds.y));
        let over = cursor.is_over(bounds);
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                st.modifiers = *m;
                (st.pinching && !m.command() && !m.control()).then(|| {
                    st.pinching = false;
                    Action::publish(PlotMessage::PinchEnd)
                })
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Named(named), modifiers, .. }) => {
                st.modifiers = *modifiers;
                match named {
                    keyboard::key::Named::Space if over => {
                        st.space = true;
                        None
                    }
                    keyboard::key::Named::Enter if over && self.state.can_zoom_in() => Some(Action::publish(PlotMessage::ZoomIn).and_capture()),
                    // Shift+Esc is the PlotZoom "full range" and works wherever the cursor is; plain Esc steps back under the cursor.
                    keyboard::key::Named::Escape if (over || modifiers.shift()) && self.state.can_back() => {
                        let message = if modifiers.shift() { PlotMessage::Reset } else { PlotMessage::Back };
                        Some(Action::publish(message).and_capture())
                    }
                    _ => None,
                }
            }
            Event::Keyboard(keyboard::Event::KeyReleased { key: keyboard::Key::Named(keyboard::key::Named::Space), .. }) => {
                st.space = false;
                None
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => self.press(st, &layout, local?),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)) => {
                let p = local.filter(|p| layout.in_plots(*p))?;
                st.drag = Some(Drag::Pan { window: layout.window, from: p.x });
                Some(Action::capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left | mouse::Button::Middle)) => {
                let drag = st.drag.take()?;
                match drag {
                    // A click that never became a drag clears the band.
                    Drag::Band { moved: false, .. } if self.state.band().is_some() => Some(Action::publish(PlotMessage::Band(None)).and_capture()),
                    _ => Some(Action::capture()),
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                st.pointer = local;
                self.moved(st, &layout, local)
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                st.pointer = None;
                let unlit = !std::mem::take(&mut st.hot).is_empty();
                if st.drag.is_none() {
                    match std::mem::take(&mut st.hovering) {
                        true => Some(Action::publish(PlotMessage::Hover(None))),
                        false => unlit.then(Action::request_redraw),
                    }
                } else {
                    None
                }
            }
            // The fingers lifted: the pinch's level closes, like the modifier's release does for the Cmd/Ctrl + scroll stand-in.
            Event::Mouse(mouse::Event::PinchGesture { phase: crate::widgets::pinch::Phase::Ended, .. }) => {
                std::mem::take(&mut st.pinching).then(|| Action::publish(PlotMessage::PinchEnd))
            }
            Event::Mouse(mouse::Event::WheelScrolled { .. } | mouse::Event::PinchGesture { .. }) => {
                let p = local.filter(|p| layout.in_plots(*p))?;
                // How much the x-range scales by, and whether this is a pinch (a level of its own on the zoom stack) rather than
                // a wheel step. Cmd/Ctrl + scroll is the pinch stand-in.
                let (scale, pinched) = match event {
                    Event::Mouse(mouse::Event::PinchGesture { delta, .. }) => (f64::from(crate::widgets::pinch::span_factor(*delta)), true),
                    Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                        let lines = match delta {
                            mouse::ScrollDelta::Lines { y, .. } => *y,
                            mouse::ScrollDelta::Pixels { y, .. } => *y / 40.0,
                        };
                        if lines == 0.0 {
                            return None;
                        }
                        (0.85f64.powf(f64::from(lines)), st.modifiers.command() || st.modifiers.control())
                    }
                    _ => return None,
                };
                let (w0, w1) = layout.window;
                let span = (w1 - w0) * scale;
                if span >= layout.full.1 - layout.full.0 && !self.state.is_zoomed() {
                    return Some(Action::capture());
                }
                let frac = f64::from((p.x - layout.x0) / layout.width());
                let x = layout.x_at(p.x);
                let lo = x - frac * span;
                // A pinch adds a level of its own, closed when the fingers lift (or the modifier is released).
                if pinched {
                    st.pinching = true;
                    return Some(Action::publish(PlotMessage::Pinch((lo, lo + span))).and_capture());
                }
                Some(Action::publish(PlotMessage::Window((lo, lo + span))).and_capture())
            }
            _ => None,
        }
    }

    fn mouse_interaction(&self, st: &Interaction, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        match st.drag {
            Some(Drag::Pan { .. } | Drag::Strip { .. }) => return mouse::Interaction::Grabbing,
            Some(Drag::Edge { .. }) => return mouse::Interaction::ResizingHorizontally,
            Some(Drag::Slide { .. }) => return mouse::Interaction::Grabbing,
            _ => {}
        }
        let Some(p) = cursor.position_in(bounds) else { return mouse::Interaction::default() };
        let layout = self.layout(bounds.size());
        if layout.in_strip(p) && self.state.is_zoomed() {
            return mouse::Interaction::Grab;
        }
        if self.chip_at(&layout, p).is_some_and(|(_, chip)| chip.enabled) {
            return mouse::Interaction::Pointer;
        }
        if self.cluster_zoom(&layout, p).is_some() {
            return mouse::Interaction::Pointer;
        }
        if !layout.in_plots(p) {
            return mouse::Interaction::default();
        }
        if st.space {
            return mouse::Interaction::Grab;
        }
        match self.state.band() {
            Some((a, b)) if (p.x - layout.px(a)).abs() <= EDGE_GRAB || (p.x - layout.px(b)).abs() <= EDGE_GRAB => mouse::Interaction::ResizingHorizontally,
            Some((a, b)) if (layout.x_at(p.x)) >= a && layout.x_at(p.x) <= b => mouse::Interaction::Grab,
            _ => mouse::Interaction::Crosshair,
        }
    }

    fn draw(&self, st: &Interaction, renderer: &Renderer, theme: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let mut frame = Frame::new(renderer, bounds.size());
        let layout = self.layout(bounds.size());
        let (ranges, rights) = self.y_ranges(&layout);

        // The strip sits on `bg-100`, the plots on `bg-200`, flush with the panel: no frame around the group.
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), t.bg_200);
        if layout.top > 0.0 {
            frame.fill_rectangle(Point::ORIGIN, Size::new(bounds.width, layout.top), t.bg_100);
        }
        let (hot, lit) = self.hot_lit(st, &layout, bounds, cursor);
        if let Some((rect, kind)) = layout.strip {
            self.draw_strip(&mut frame, t, &layout, rect, kind, &lit);
        }
        if let Some(rect) = layout.rows {
            draw_rows(&mut frame, t, self.group, &layout, rect);
        }
        let names = !self.names_on_hover || hot.is_some_and(|p| layout.in_plots(p));
        for (((panel, plot), range), rrange) in self.group.panels.iter().zip(&layout.plots).zip(&ranges).zip(&rights) {
            self.draw_panel(&mut frame, t, &layout, panel, *plot, *range, *rrange, &lit, names);
        }
        for (panel, plot) in self.group.panels.iter().zip(&layout.plots) {
            self.draw_chrome(&mut frame, t, panel, *plot, hot, names);
        }
        draw_axis_title(&mut frame, t, self.group, &layout);
        self.draw_event_tags(&mut frame, t, &layout, &lit);
        if let Some(band) = self.state.band() {
            self.draw_band(&mut frame, t, &layout, band);
        }
        vec![frame.into_geometry()]
    }
}

impl PlotView<'_> {
    /// Each panel's y range and its right axis' range, fitted to the window and headed so the data clears the title row.
    #[allow(clippy::type_complexity)]
    fn y_ranges(&self, layout: &Layout) -> (Vec<(f64, f64)>, Vec<Option<(f64, f64)>>) {
        let fit = |range: (f64, f64), panel: &Panel, plot: &Rectangle| {
            let (lo, hi) = below_header(range, plot.height, panel.editor.is_some() || !panel.legend.is_empty());
            match self.group.y_ticks {
                YTicks::Even(n) => even_range(lo, hi, even_count(n, plot.height)),
                YTicks::Nice => (lo, hi),
            }
        };
        let (w0, w1) = layout.window;
        let panels = || self.group.panels.iter().zip(&layout.plots);
        let ranges = panels().map(|(p, plot)| fit(p.y_range(w0, w1), p, plot)).collect();
        let rights = panels().map(|(p, plot)| p.right.as_ref().map(|r| fit(r.y_range(w0, w1), p, plot))).collect();
        (ranges, rights)
    }

    /// The pointer and the events under it (none while dragging): their lines, tags and strip ticks highlight together. The
    /// pointer is also tracked from events, so a hosted canvas without a live cursor (the headless driver) still shows hover.
    fn hot_lit(&self, st: &Interaction, layout: &Layout, bounds: Rectangle, cursor: mouse::Cursor) -> (Option<Point>, Vec<usize>) {
        let hot = cursor.position_in(bounds).or(st.pointer);
        let lit = match (hot, &st.drag) {
            (Some(p), None) => self.hot_events(layout, p),
            _ => Vec::new(),
        };
        (hot, lit)
    }

    /// What is drawn in the layers over the canvas ([`Layered`]), bottom first: the selection chip and the crosshair with hover
    /// tags or tooltips; then the popups (panel chrome tips, the event tooltip).
    fn draw_over(&self, st: &Interaction, renderer: &Renderer, theme: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> [Geometry; 2] {
        let t = theme::tokens(theme);
        let (mut f, mut popups) = (Frame::new(renderer, bounds.size()), Frame::new(renderer, bounds.size()));
        let layout = self.layout(bounds.size());
        let (hot, lit) = self.hot_lit(st, &layout, bounds, cursor);
        if let (Some(band), true) = (self.state.band(), self.selection_chip) {
            draw_selection_chip(&mut f, t, self.group, &layout, band);
        }
        if let (Some(x), false) = (self.state.hover_x(), st.shaping_band()) {
            if x >= layout.window.0 && x <= layout.window.1 {
                let (ranges, rights) = self.y_ranges(&layout);
                self.draw_hover(&mut f, t, &layout, &ranges, &rights, x, hot);
            }
        }
        for (panel, plot) in self.group.panels.iter().zip(&layout.plots) {
            self.draw_chrome_tips(&mut popups, t, panel, *plot, hot);
        }
        if let (Some(p), false) = (hot, lit.is_empty()) {
            let hint = self.cluster_zoom(&layout, p).map(|_| "Click to zoom to these events");
            draw_event_tooltip(&mut popups, t, self.group, bounds.size(), p, &lit, hint);
        }
        [f.into_geometry(), popups.into_geometry()]
    }
}

#[cfg(test)]
mod tests;
