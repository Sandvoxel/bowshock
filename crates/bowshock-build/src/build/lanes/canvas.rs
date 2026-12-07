//! The Station Lanes canvas: draws the ruler, lanes, bars, balance marks and drag feedback, hit-tests with the cursor and turns
//! mouse input into the lanes' [`Message`]s. All geometry comes from [`geometry`](super::geometry); all data from the
//! [`Scene`]. Nothing here edits the document.
//!
//! The panel is upright (nose up, stations running down, a column per lane) but this module thinks in lane space (see
//! `geometry`): the cursor is transposed on the way in and everything is drawn through a [`Pen`] that transposes it back.
//! Text is the exception: it is placed in lane space but stays horizontal, so what is "wide" for a label is the lane's breadth
//! and what it takes along the axis is a line of text ([`LINE_H`]).
//!
//! Nothing is labelled at rest: a part, a joint, the CG, the CP and the margin are named (with their numbers) by a hover tip
//! ([`Tip`]) drawn last, kept inside the panel; the selection's name stands in the strip above the nose.

use std::time::{Duration, Instant};

use bowshock_model::{PartClass, PartId, RadialKind, Rocket, System};
use iced::advanced::text::Alignment;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, LineDash, Path, Stroke};
use iced::{alignment, keyboard, mouse, widget, Color, Pixels, Point, Rectangle, Renderer, Size, Theme};

use super::edit::{self, End, SNAP_PX};
use super::geometry::{self, Axis, Framing, Hit, LaneBox, Zone, Zoom, FOOT, LABEL_W, MAX_ZOOM, RULER_H};
use super::pen::{swap, Pen};
use super::pods::{self, PodLayout};
use super::scene::{describe, Bar, BarKey, Group, Scene, MASS_BIN};
use super::Message;
use crate::build::rail::{Site, Tip};
use bowshock_app_core::Selection;
use bowshock_ui::theme::{self, MONO, SANS, SANS_MEDIUM};
use bowshock_ui::tokens::{Tokens, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::{Quantity, UnitSystem};
use bowshock_ui::widgets::target;
use bowshock_ui::widgets::tip::{place as place_tip, Tip as HoverTip};

const TEXT_BAR: f32 = 11.5;
pub(super) const TEXT_SMALL: f32 = 10.5;
const MONO_EM: f32 = 0.6;
/// Movement before a press becomes a drag, px.
const DRAG_SLOP: f32 = 3.0;
/// Two presses this close in time are a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
/// Tallest mass bar in the ruler, px.
const MASS_H: f32 = 16.0;
/// Length of the collapse caret's hit area at the aft end of the ruler.
const CARET_W: f32 = 24.0;
/// Room one line of text (a ruler number) takes along the axis; also the least a carried part's ghost is long, so a 6 mm ring shows.
const LINE_H: f32 = 13.0;
/// Radius of the CG and CP markers in the foot, px, and how far below the tracks their centres are.
const MARK_R: f32 = 3.5;
const MARK_AT: f32 = 9.0;
/// Breadth of the margin bar between the markers, px.
const MARGIN_BAR: f32 = 3.0;
/// How near (along the axis, px) the cursor must be to a marker, or to the CG / CP line through the tracks, to hover it.
const MARK_GRIP: f32 = 6.0;
const LINE_GRIP: f32 = 3.0;
/// What a hover tip's box takes of the panel's breadth besides its text (padding and air), px.
const TIP_ROOM: f32 = 20.0;

/// A part being carried over the lanes (from the parts bin, or an airframe part picked up in the lanes): the ghost bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Carry {
    /// What it is called (`Centering ring`).
    pub name: String,
    /// The lane it belongs in: the ghost is drawn there whatever lane the cursor is over.
    pub system: System,
    /// Length along the axis, metres.
    pub extent: f64,
    /// Whether it is a motor mount: Shift sets its ends flush with the tube's before any other face.
    pub mount: bool,
    /// Station of its fore edge where it would land, if it would.
    pub landing: Option<f64>,
    /// The margin of the rocket as it would be if released here, calibers.
    pub margin: Option<f64>,
    /// The rail-button guidance for where it would land, when it is a rail button.
    pub rail: Option<Tip>,
    /// The stations to aim a rail button at (marked in every lane while it is carried); empty for any other part.
    pub aims: Vec<f64>,
}

/// What the cursor is over.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Over {
    Bar(Hit),
    Pod(PartId),
    Separation(usize),
    /// A recovery joint (an index into the scene's joints), by its line or its name.
    Joint(usize),
    /// The CG: its dotted line, or its marker in the foot.
    Cg,
    /// The CP, likewise.
    Cp,
    /// The bar between the CG and CP markers in the foot.
    Margin,
    /// Another configuration's CG (an index into the scene's `other_cgs`).
    CgTick(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Mode {
    #[default]
    Idle,
    /// Button down on a bar, not moved far enough to be a drag.
    Pressed { hit: Hit, at: Point, grab: f64 },
    /// Dragging a part along the length.
    Moving { id: PartId, grab: f64 },
    /// Dragging one end of a part.
    Resizing { id: PartId, end: End },
    /// Button down on a separation line, not moved far enough to be a drag.
    SepPressed { stage: usize, at: Point },
    /// Dragging a separation line along the joints it can take; `last` is the joint (the part just aft of it) it was last put at.
    Separating { stage: usize, last: Option<PartId> },
    /// Middle button: panning.
    Panning { last: f32 },
}

/// The canvas's own interaction state.
#[derive(Debug, Default)]
pub struct Interaction {
    mode: Mode,
    over: Option<Over>,
    cursor: Option<Point>,
    /// The held modifiers, once the window has reported them (until then the drive script's).
    modifiers: Option<keyboard::Modifiers>,
    last_click: Option<(Instant, Option<BarKey>)>,
}

impl Interaction {
    /// A drag of the lanes' own is in progress.
    fn dragging(&self) -> bool {
        matches!(self.mode, Mode::Moving { .. } | Mode::Resizing { .. } | Mode::Separating { .. })
    }
}

/// What the canvas draws and reacts to. Built by the lanes' `view` from the document each frame.
pub struct Lanes<'a> {
    /// The bars and marks.
    pub scene: Scene,
    /// The document (for the drag tag's container and the hover tag).
    pub rocket: &'a Rocket,
    /// The user's zoom and pan, or the stretch the viewport shows.
    pub framing: Framing,
    /// The display unit system.
    pub units: UnitSystem,
    /// What is selected (a separation, or the primary part).
    pub selection: Selection,
    /// Every selected part (several in a multi-selection): each bar of one is bracketed.
    pub parts: Vec<PartId>,
    /// The part just dropped or edited and how strong its flash still is (0 to 1).
    pub flash: Option<(PartId, f32)>,
    /// A part carried over the lanes.
    pub carry: Option<Carry>,
    /// Mass shading pinned on with `M`.
    pub pinned: bool,
    /// Only the ruler.
    pub collapsed: bool,
    /// Lane height (28 px at full size).
    pub lane_h: f32,
    /// Modifiers a drive script holds before the window reports any.
    pub drive_modifiers: keyboard::Modifiers,
}

/// `c` as it is drawn for a part that has dropped away (30 %).
fn faded(c: Color, dropped: bool) -> Color {
    if dropped {
        c.scale_alpha(0.3)
    } else {
        c
    }
}

fn lane_colors(t: &Tokens, system: System) -> (Color, Color) {
    match system {
        System::Structure => (t.lane_structure, t.part_body),
        System::Aero => (t.lane_aero, t.sys_aero),
        System::Propulsion => (t.lane_propulsion, t.sys_propulsion),
        System::Recovery => (t.lane_recovery, t.sys_recovery),
        System::Avionics => (t.lane_avionics, t.sys_avionics),
    }
}

pub(super) fn mono_w(chars: usize, size: f32) -> f32 {
    chars as f32 * size * MONO_EM
}

/// The width of `text` set in `font` at `size`, as the renderer lays it out.
fn text_w(text: &str, size: f32, font: iced::Font) -> f32 {
    use iced::advanced::text::{self as typeset, Paragraph as _};
    let paragraph = <Renderer as typeset::Renderer>::Paragraph::with_text(typeset::Text {
        content: text,
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: typeset::LineHeight::default(),
        font,
        align_x: Alignment::Left,
        align_y: alignment::Vertical::Top,
        shaping: typeset::Shaping::default(),
        wrapping: typeset::Wrapping::None,
        ellipsis: typeset::Ellipsis::None,
        hint_factor: None,
    });
    paragraph.min_width()
}

#[allow(clippy::too_many_arguments)]
fn put(pen: &mut Pen, content: &str, at: Point, color: Color, size: f32, font: iced::Font, ax: Alignment, ay: alignment::Vertical) {
    pen.text(content, at, color, size, font, ax, ay);
}

/// A filled framed tag, in screen space, with its text centred vertically on `y`, its left edge at `x` (or right edge with `right`).
fn tag(frame: &mut Frame, x: f32, y: f32, text: &str, fg: Color, bg: Color, edge: Option<Color>, right: bool) -> Rectangle {
    let (w, h) = (mono_w(text.chars().count(), TEXT_SMALL) + 8.0, 15.0);
    let left = if right { x - w } else { x };
    let left = left.clamp(0.0, (frame.width() - w).max(0.0));
    let rect = Rectangle { x: left, y: y - h / 2.0, width: w, height: h };
    frame.fill_rectangle(rect.position(), rect.size(), bg);
    if let Some(edge) = edge {
        frame.stroke_rectangle(Point::new(rect.x + 0.5, rect.y + 0.5), Size::new(w - 1.0, h - 1.0), Stroke::default().with_color(edge).with_width(1.0));
    }
    let mut pen = Pen(frame);
    pen.text(text, swap(Point::new(left + 4.0, y)), fg, TEXT_SMALL, MONO, Alignment::Left, alignment::Vertical::Center);
    rect
}

fn dotted<'a>(color: Color) -> Stroke<'a> {
    Stroke { line_dash: LineDash { segments: &[1.0, 2.0], offset: 0 }, ..Stroke::default().with_color(color).with_width(1.0) }
}

fn dashed<'a>(color: Color) -> Stroke<'a> {
    Stroke { line_dash: LineDash { segments: &[3.0, 2.0], offset: 0 }, ..Stroke::default().with_color(color).with_width(1.0) }
}

/// A line across the lanes (`y0` to `y1`) at lane-space `x`: a horizontal line on screen.
fn vline(pen: &mut Pen, x: f32, y0: f32, y1: f32, stroke: Stroke) {
    let x = x.floor() + 0.5;
    pen.line(Point::new(x, y0), Point::new(x, y1), stroke);
}

/// Outline of `r` inset by half a pixel, dashed or solid.
fn outline(pen: &mut Pen, r: Rectangle, stroke: Stroke) {
    pen.stroke_rectangle(Point::new(r.x + 0.5, r.y + 0.5), Size::new((r.width - 1.0).max(1.0), (r.height - 1.0).max(1.0)), stroke);
}

/// The link glyph of a symmetry group: two interlocked links, 9 px wide (on the screen), `at` its top-left (lane space).
fn link(pen: &mut Pen, at: Point, color: Color) {
    let stroke = Stroke::default().with_color(color).with_width(1.25);
    // Drawn in screen space: the glyph is not transposed.
    let at = swap(at);
    for (dx, dy) in [(0.0, 3.0), (3.5, 0.0)] {
        pen.screen().stroke_rectangle(Point::new(at.x + dx + 0.5, at.y + dy + 0.5), Size::new(5.0, 3.0), stroke);
    }
}

/// The recovery joint's mark in the ruler column: a small canopy (half disc) with its lines, and a short cord below it when the
/// pieces stay tied. `x` is the joint's station in pixels (lane space).
fn recovery_glyph(pen: &mut Pen, x: f32, color: Color, tethered: bool) {
    let c = swap(Point::new(x, RULER_H - 17.0));
    let canopy = Path::new(|b| {
        b.move_to(Point::new(c.x - 5.0, c.y));
        b.arc(canvas::path::Arc { center: c, radius: 5.0, start_angle: iced::Radians(std::f32::consts::PI), end_angle: iced::Radians(0.0) });
        b.close();
    });
    pen.screen().fill(&canopy, color);
    let stroke = Stroke::default().with_color(color).with_width(1.0);
    let cord = Path::new(|b| {
        b.move_to(Point::new(c.x - 5.0, c.y));
        b.line_to(Point::new(c.x, c.y + 6.0));
        b.line_to(Point::new(c.x + 5.0, c.y));
    });
    pen.screen().stroke(&cord, stroke);
    if tethered {
        // A short cord, as a zigzag, hung below the lines.
        let zig = Path::new(|b| {
            b.move_to(Point::new(c.x, c.y + 6.0));
            for (i, dx) in [2.0, -2.0, 2.0].iter().enumerate() {
                b.line_to(Point::new(c.x + dx, c.y + 8.0 + 2.0 * i as f32));
            }
        });
        pen.screen().stroke(&zig, stroke);
    }
}

/// `text` cut to `max` px with an ellipsis.
fn clipped(text: &str, max: f32, size: f32, font: iced::Font) -> String {
    if text_w(text, size, font) <= max {
        return text.to_string();
    }
    let mut out: String = text.to_string();
    while !out.is_empty() && text_w(&format!("{out}…"), size, font) > max {
        out.pop();
    }
    format!("{}…", out.trim_end())
}

impl Lanes<'_> {
    /// The axis in force for a canvas `width` px wide.
    pub fn axis(&self, width: f32) -> Axis {
        self.framing.axis(width, self.scene.length)
    }

    /// The pod brackets and their tags for this axis (which may add a row to a lane for a tag with nowhere else to go).
    fn pod_layout(&self, axis: &Axis, width: f32) -> PodLayout<'_> {
        if self.collapsed {
            return PodLayout { lanes: Vec::new(), pods: Vec::new() };
        }
        pods::layout(&self.scene, axis, width)
    }

    fn rows(&self, pods: &PodLayout, height: f32) -> Vec<LaneBox> {
        if self.collapsed {
            Vec::new()
        } else {
            geometry::rows(&pods.lanes, height, self.lane_h)
        }
    }

    /// The colour of the margin readout: ok, marginal or unstable.
    fn margin_color(&self, t: &Tokens, margin: f64) -> Color {
        let bands = self.rocket.stability_bands();
        if margin >= bands.stable {
            t.ok
        } else if margin >= bands.marginal {
            t.warn
        } else {
            t.err
        }
    }

    fn separation_at(&self, axis: &Axis, p: Point, tracks_end: f32) -> Option<usize> {
        if p.x < LABEL_W || p.y > tracks_end {
            return None;
        }
        self.scene.seps.iter().find(|s| (axis.px(s.station) - p.x).abs() <= 4.0).map(|s| s.stage)
    }

    /// Whether the mass shading is on: while something is dragged, on the CG, or pinned.
    fn shading(&self, state: &Interaction) -> bool {
        self.pinned || self.carry.is_some() || state.dragging() || state.over == Some(Over::Cg)
    }

    /// The part under the cursor: its bar is outlined.
    fn hot_key(state: &Interaction) -> Option<BarKey> {
        match state.over {
            Some(Over::Bar(hit)) => Some(hit.key),
            _ => None,
        }
    }

    /// The name of the selection, for the strip above the nose: the part, `N parts`, or the separation.
    fn selection_name(&self) -> Option<String> {
        if self.parts.len() > 1 {
            return Some(format!("{} parts", self.parts.len()));
        }
        match self.selection {
            Selection::Part(id) => self.scene.part_bar(id).map(|b| b.name.clone()),
            Selection::Separation(_) => Some("Separation".to_string()),
            Selection::None => None,
        }
    }

    /// What the cursor is over, as a hover tip: the name and what the thing is, with its numbers. A canvas tip does not wrap, so
    /// every line the document supplies is cut to `room` px (the panel is narrow).
    fn hover_tip(&self, state: &Interaction, pods: &PodLayout, room: f32) -> Option<HoverTip> {
        let len = |metres: f64| ui::with_unit(metres, Quantity::Length, self.units);
        let title = |text: &str| clipped(text, room, TEXT_BODY, SANS_MEDIUM);
        let line = |text: &str| clipped(text, room, TEXT_LABEL, SANS);
        Some(match state.over? {
            Over::Bar(hit) => {
                let bar = self.scene.bar(hit.key)?;
                let d = describe(bar, self.rocket);
                let mut tip = HoverTip::new(title(&d.name)).line(line(&d.what));
                if let Some(group) = self.scene.groups.iter().find(|g| g.members.contains(&bar.part())) {
                    tip = tip.line(line(&format!("In {}", group.label())));
                }
                tip
            }
            Over::Pod(id) => {
                let (span, _) = pods.pods.iter().find(|(s, _)| s.id == id)?;
                HoverTip::new(title(span.label)).line("Click to select the set")
            }
            Over::Separation(stage) => {
                let sep = self.scene.seps.iter().find(|s| s.stage == stage)?;
                HoverTip::new("Stage separation").line(line(&format!("{} | {}", sep.upper, sep.lower))).row("Station", len(sep.station))
            }
            Over::Joint(i) => {
                let joint = self.scene.joints.get(i)?;
                let tip = HoverTip::new("Separates").row("When", joint.when.clone());
                let tip = match &joint.by {
                    Some(by) => tip.row("By", by.clone()),
                    None => tip,
                };
                tip.line(if joint.tethered { "Tied by a cord" } else { "Not tied" })
            }
            Over::Cg => HoverTip::new("Centre of gravity").row("Station", len(self.scene.marks?.cg)),
            Over::Cp => HoverTip::new("Centre of pressure").row("Station", len(self.scene.marks?.cp)),
            Over::Margin => HoverTip::new("Static margin").row("Margin", format!("{:.2} cal", self.scene.marks?.margin)),
            Over::CgTick(i) => {
                let other = self.scene.other_cgs.get(i)?;
                HoverTip::new(title(&other.name)).line("Its centre of gravity").row("Station", len(other.cg))
            }
        })
    }

    /// What the cursor at `p` is over in the foot, the strip below the tracks where the CG and the CP stand as markers (with the
    /// margin between them) and the other configurations' CGs as ticks.
    fn foot_at(&self, axis: &Axis, tracks: f32, p: Point) -> Option<Over> {
        if p.y > tracks + FOOT {
            return None;
        }
        if let Some(i) = self.scene.other_cgs.iter().position(|o| (axis.px(o.cg) - p.x).abs() <= 3.0) {
            return Some(Over::CgTick(i));
        }
        let marks = self.scene.marks?;
        let (cg, cp) = (axis.px(marks.cg), axis.px(marks.cp));
        let (to_cg, to_cp) = ((cg - p.x).abs(), (cp - p.x).abs());
        match (to_cg <= MARK_GRIP, to_cp <= MARK_GRIP) {
            (true, true) => Some(if to_cg <= to_cp { Over::Cg } else { Over::Cp }),
            (true, false) => Some(Over::Cg),
            (false, true) => Some(Over::Cp),
            _ => (p.x > cg.min(cp) && p.x < cg.max(cp)).then_some(Over::Margin),
        }
    }

    /// The CG or CP line through the tracks under `p`, where no bar is in the way.
    fn line_at(&self, axis: &Axis, p: Point) -> Option<Over> {
        let marks = self.scene.marks?;
        if p.x < LABEL_W || p.y < RULER_H {
            return None;
        }
        let (to_cg, to_cp) = ((axis.px(marks.cg) - p.x).abs(), (axis.px(marks.cp) - p.x).abs());
        match (to_cg <= LINE_GRIP, to_cp <= LINE_GRIP) {
            (true, true) => Some(if to_cg <= to_cp { Over::Cg } else { Over::Cp }),
            (true, false) => Some(Over::Cg),
            (false, true) => Some(Over::Cp),
            _ => None,
        }
    }

    fn over(&self, axis: &Axis, rows: &[LaneBox], pods: &PodLayout, p: Point) -> Option<Over> {
        if self.collapsed || rows.is_empty() {
            return None;
        }
        let tracks = geometry::tracks_end(rows);
        if p.y >= tracks {
            return self.foot_at(axis, tracks, p);
        }
        if let Some(hit) = geometry::hit(&self.scene, rows, axis, p) {
            return Some(Over::Bar(hit));
        }
        if let Some(id) = pods.hit(rows, p) {
            return Some(Over::Pod(id));
        }
        if let Some(stage) = self.separation_at(axis, p, tracks) {
            return Some(Over::Separation(stage));
        }
        if p.x >= LABEL_W {
            if let Some(i) = self.scene.joints.iter().position(|j| (axis.px(j.station) - p.x).abs() <= 4.0) {
                return Some(Over::Joint(i));
            }
        }
        self.line_at(axis, p)
    }

    /// The cursor in lane space (transposed), if it is anywhere.
    fn local(cursor: mouse::Cursor, bounds: Rectangle) -> Option<Point> {
        cursor.position().map(|p| swap(Point::new(p.x - bounds.x, p.y - bounds.y)))
    }

    /// The station of the fore edge a bar being dragged gets: the cursor minus where on the bar it was grabbed, snapped to faces
    /// with Shift (a motor mount first to the ends of its tube).
    fn start_for(&self, key: Option<BarKey>, station: f64, grab: f64, axis: &Axis, shift: bool) -> f64 {
        let start = station - grab;
        let Some(bar) = key.and_then(|k| self.scene.bar(k)) else { return start };
        if !shift {
            return start;
        }
        let tolerance = f64::from(SNAP_PX / axis.ppm.abs().max(1e-3));
        edit::snap_span(start, bar.extent(), &edit::flush_ends(self.rocket, bar.part()), &self.scene.faces(Some(bar.key)), tolerance)
    }

    fn zoom_message(&self, bounds: Rectangle, next: Axis) -> Message {
        let fit = Axis::fit(bounds.width, self.scene.length);
        Message::SetZoom(Zoom::between(fit, next))
    }
}

/// Pixels the lanes travel per wheel notch when zoomed in.
const WHEEL_LINE_PX: f32 = 48.0;

/// `axis` moved `dy` px along the rocket (positive: towards the nose), stopping where the nose or the tail reaches the edge the
/// whole-rocket `fit` puts it at, so the rocket never scrolls out of the panel.
fn travel(axis: Axis, fit: Axis, length: f64, width: f32, dy: f32) -> Axis {
    let ends = |a: &Axis| {
        let (n, t) = (a.px(0.0), a.px(length));
        (n.min(t), n.max(t))
    };
    let (lo, hi) = ends(&fit);
    let (lo, hi) = (lo.min(width), hi.max(0.0));
    let next = axis.panned(dy);
    let (a, b) = ends(&next);
    // The rocket's first pixel may not come below the fit's, nor its last above the fit's.
    let fix = if a > lo {
        lo - a
    } else if b < hi {
        hi - b
    } else {
        0.0
    };
    next.panned(fix)
}

/// The lanes behind a shared pointer, so the drive targets can be worked out from the same data the canvas draws.
pub struct Shared<'a>(pub std::rc::Rc<Lanes<'a>>);

impl canvas::Program<Message> for Shared<'_> {
    type State = Interaction;

    fn update(&self, state: &mut Interaction, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        self.0.update(state, event, bounds, cursor)
    }

    fn draw(&self, state: &Interaction, renderer: &Renderer, theme: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        self.0.draw(state, renderer, theme, bounds, cursor)
    }

    fn mouse_interaction(&self, state: &Interaction, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        self.0.mouse_interaction(state, bounds, cursor)
    }
}

impl Lanes<'_> {
    /// The bars as drive targets (`click lane "Body tube"`), each with its rectangle in a canvas `screen` wide and high: the
    /// bar's name without its count or copies (`Fin set ×3 (A, C)` is `Fin set`, `H128W ×2` is `H128W`), `#2` for the second of one
    /// name, and `:fore` / `:aft` for the resize edge of a bar that has one. A target is the spot a press there lands on that
    /// bar (and zone): the middle of the bar, or the nearest to it that no other bar covers; a bar that is covered all along has
    /// none.
    pub fn drive_targets(&self, screen: Size) -> Vec<(widget::Id, Rectangle)> {
        // Lane space: the panel laid on its side.
        let (width, height) = (screen.height, screen.width);
        let axis = self.axis(width);
        let pods = self.pod_layout(&axis, width);
        let rows = self.rows(&pods, height);
        // A spot of `rect` (lane space) at `along` of its length, as the 1 px wide screen rectangle a press there is at.
        let spot = |rect: Rectangle, along: f32| {
            let at = Point::new(rect.x + rect.width * along, rect.y + rect.height / 2.0);
            (at, Rectangle { x: rect.y, y: at.x - 0.5, width: rect.height, height: 1.0 })
        };
        let lands = |at: Point, key: BarKey, zone: Zone| geometry::hit(&self.scene, &rows, &axis, at).is_some_and(|h| h.key == key && h.zone == zone);
        let mut seen: Vec<(&str, usize)> = Vec::new();
        let mut out = Vec::new();
        for bar in &self.scene.bars {
            let Some(rect) = geometry::bar_rect(bar, &rows, &axis) else { continue };
            let name = bar.name.split(" ×").next().unwrap_or(&bar.name);
            let nth = match seen.iter_mut().find(|(n, _)| *n == name) {
                Some((_, n)) => {
                    *n += 1;
                    *n
                }
                None => {
                    seen.push((name, 1));
                    1
                }
            };
            let named = if nth == 1 { name.to_string() } else { format!("{name}#{nth}") };
            let mut push = |suffix: &str, zone: Zone, spots: &[(Rectangle, f32)]| {
                let found = spots.iter().map(|&(r, along)| spot(r, along)).find(|&(at, _)| lands(at, bar.key, zone));
                if let Some((_, screen_rect)) = found {
                    out.push((target::id(target::LANE, &format!("{named}{suffix}")), screen_rect));
                }
            };
            push("", Zone::Body, &[0.5, 0.3, 0.7, 0.15, 0.85, 0.05, 0.95].map(|along| (rect, along)));
            if rect.width >= 20.0 {
                // The zones `geometry::hit` finds: the left edge is the fore end unless the axis is flipped.
                let edge = geometry::EDGE_W.min(rect.width / 3.0);
                let (left, right) = if axis.ppm < 0.0 { (Zone::Aft, Zone::Fore) } else { (Zone::Fore, Zone::Aft) };
                let name_of = |zone| if zone == Zone::Fore { ":fore" } else { ":aft" };
                if bar.edit.resize_fore {
                    push(name_of(left), left, &[(Rectangle { width: edge, ..rect }, 0.5)]);
                }
                if bar.edit.resize_aft {
                    push(name_of(right), right, &[(Rectangle { x: rect.x + rect.width - edge, width: edge, ..rect }, 0.5)]);
                }
            }
        }
        out
    }
}

impl canvas::Program<Message> for Lanes<'_> {
    type State = Interaction;

    fn update(&self, state: &mut Interaction, event: &Event, screen: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        // Lane space: the panel laid on its side.
        let bounds = Rectangle { x: 0.0, y: 0.0, width: screen.height, height: screen.width };
        let axis = self.axis(bounds.width);
        let pods = self.pod_layout(&axis, bounds.width);
        let rows = self.rows(&pods, bounds.height);
        let local = Self::local(cursor, screen);
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                state.modifiers = Some(*m);
                None
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.cursor = None;
                (state.over.take().is_some()).then(Action::request_redraw)
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let p = local?;
                state.cursor = Some(p);
                let shift = state.modifiers.unwrap_or(self.drive_modifiers).shift();
                match state.mode {
                    Mode::Idle => {
                        let over =
                            if p.x >= 0.0 && p.y >= 0.0 && p.x <= bounds.width && p.y <= bounds.height { self.over(&axis, &rows, &pods, p) } else { None };
                        if self.carry.is_some() {
                            return self.carry_at(state, &axis, &rows, p, bounds);
                        }
                        // A tip follows the cursor, so a cursor on something redraws at every step.
                        let changed = over != state.over || over.is_some();
                        state.over = over;
                        changed.then(Action::request_redraw)
                    }
                    Mode::Pressed { hit, at, grab } => {
                        if p.distance(at) < DRAG_SLOP {
                            return None;
                        }
                        let bar = self.scene.bar(hit.key)?;
                        let id = bar.part();
                        match hit.zone {
                            Zone::Body if bar.edit.movable => {
                                state.mode = Mode::Moving { id, grab };
                                if bar.class == Some(PartClass::Axial) && bar.pod.is_none() {
                                    return Some(Action::publish(Message::GrabAxial(id, grab)));
                                }
                                let start = self.start_for(Some(hit.key), axis.station(p.x), grab, &axis, shift);
                                Some(Action::publish(Message::MoveTo { id, start }).and_capture())
                            }
                            Zone::Aft | Zone::Fore => {
                                let end = if hit.zone == Zone::Fore { End::Fore } else { End::Aft };
                                state.mode = Mode::Resizing { id, end };
                                let station = self.edge_station(hit.key, axis.station(p.x), &axis, shift);
                                Some(Action::publish(Message::ResizeTo { id, end, station }).and_capture())
                            }
                            Zone::Body => None,
                        }
                    }
                    Mode::Moving { id, grab } => {
                        let station = axis.station(p.x);
                        if let Some(carry) = &self.carry {
                            let start = self.carry_start(station, carry, grab, &axis, shift);
                            return Some(Action::publish(Message::CarryAt(start)).and_capture());
                        }
                        let start = self.start_for(Some(BarKey::Part(id)), station, grab, &axis, shift);
                        Some(Action::publish(Message::MoveTo { id, start }).and_capture())
                    }
                    Mode::Resizing { id, end } => {
                        let station = self.edge_station(BarKey::Part(id), axis.station(p.x), &axis, shift);
                        Some(Action::publish(Message::ResizeTo { id, end, station }).and_capture())
                    }
                    Mode::SepPressed { stage, at } => {
                        if p.distance(at) < DRAG_SLOP {
                            return None;
                        }
                        state.mode = Mode::Separating { stage, last: None };
                        self.slide_separation(state, &axis, p)
                    }
                    Mode::Separating { .. } => self.slide_separation(state, &axis, p),
                    Mode::Panning { last } => {
                        state.mode = Mode::Panning { last: p.x };
                        let next = axis.panned(p.x - last);
                        Some(Action::publish(self.zoom_message(bounds, next)).and_capture())
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(button)) => {
                let p = local.filter(|p| p.x >= 0.0 && p.y >= 0.0 && p.x <= bounds.width && p.y <= bounds.height)?;
                if self.carry.is_some() {
                    // A part held with no button down (click to place) is put down by a left press over the lanes.
                    return (*button == mouse::Button::Left).then(|| Action::publish(Message::Place).and_capture());
                }
                match button {
                    mouse::Button::Left => self.press(state, &axis, &rows, &pods, p, bounds.size()),
                    mouse::Button::Right => {
                        let hit = geometry::hit(&self.scene, &rows, &axis, p).map(|h| h.key);
                        match (hit, geometry::lane_at(&rows, p.y)) {
                            (Some(key), _) => Some(Action::publish(Message::PartMenu(key)).and_capture()),
                            (None, Some(lane)) if p.x >= LABEL_W => Some(
                                Action::publish(Message::Menu { at: swap(p), system: lane.lane.system, station: axis.station(p.x), size: screen.size() })
                                    .and_capture(),
                            ),
                            _ => None,
                        }
                    }
                    mouse::Button::Middle => {
                        state.mode = Mode::Panning { last: p.x };
                        Some(Action::capture())
                    }
                    _ => None,
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Named(keyboard::key::Named::Escape), .. })
                if matches!(state.mode, Mode::SepPressed { .. } | Mode::Separating { .. }) =>
            {
                let live = matches!(state.mode, Mode::Separating { .. });
                state.mode = Mode::Idle;
                live.then(|| Action::publish(Message::SeparationEnd(false)).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(button)) => match (button, state.mode) {
                (mouse::Button::Left, Mode::Separating { .. }) => {
                    state.mode = Mode::Idle;
                    Some(Action::publish(Message::SeparationEnd(true)).and_capture())
                }
                (mouse::Button::Left, Mode::SepPressed { .. }) => {
                    state.mode = Mode::Idle;
                    Some(Action::capture())
                }
                (mouse::Button::Left, Mode::Moving { id, .. }) => {
                    state.mode = Mode::Idle;
                    // A free fin released on a group's bar asks to rejoin it; anywhere else the move just ends.
                    let group = local.and_then(|p| self.rejoin_target(&axis, &rows, p, id));
                    let message = group.map_or(Message::EditEnd, |group| Message::DropOnGroup { part: id, group });
                    Some(Action::publish(message).and_capture())
                }
                (mouse::Button::Left, Mode::Resizing { .. }) => {
                    state.mode = Mode::Idle;
                    Some(Action::publish(Message::EditEnd).and_capture())
                }
                (mouse::Button::Left, Mode::Pressed { hit, .. }) => {
                    state.mode = Mode::Idle;
                    matches!(hit.key, BarKey::Motor { config, .. } if self.rocket.active_config_id() == config)
                        .then(|| Action::publish(Message::OpenConfigMenu).and_capture())
                }
                (mouse::Button::Left, Mode::Idle) if self.carry.is_some() => {
                    // A part from the bin released over the lanes lands (or, with no landing, goes back).
                    local
                        .filter(|p| p.x >= 0.0 && p.y >= 0.0 && p.x <= bounds.width && p.y <= bounds.height)
                        .map(|_| Action::publish(Message::EditEnd).and_capture())
                }
                (mouse::Button::Middle, Mode::Panning { .. }) => {
                    state.mode = Mode::Idle;
                    Some(Action::capture())
                }
                _ => None,
            },
            Event::Mouse(mouse::Event::WheelScrolled { .. } | mouse::Event::PinchGesture { .. }) => {
                let p = local.filter(|p| p.x >= 0.0 && p.y >= 0.0 && p.x <= bounds.width && p.y <= bounds.height)?;
                let fit = Axis::fit(bounds.width, self.scene.length);
                let zoomed = axis.ppm.abs() > fit.ppm.abs() * 1.001;
                let held = state.modifiers.unwrap_or(self.drive_modifiers);
                // Zoomed in, the wheel (or a two-finger scroll) travels along the rocket; a pinch, or the wheel with Ctrl / ⌘, zooms.
                // At the whole-rocket fit there is nowhere to travel, so the wheel zooms in from there.
                let k = match event {
                    Event::Mouse(mouse::Event::PinchGesture { delta, .. }) => bowshock_ui::widgets::pinch::factor(*delta),
                    Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                        let (y, px) = match delta {
                            mouse::ScrollDelta::Lines { y, .. } => (*y, *y * WHEEL_LINE_PX),
                            mouse::ScrollDelta::Pixels { y, .. } => (*y / 40.0, *y),
                        };
                        if y == 0.0 {
                            return None;
                        }
                        if zoomed && !held.control() && !held.logo() {
                            let next = travel(axis, fit, self.scene.length, bounds.width, px);
                            // The 3D view travels the same stretch of the rocket.
                            let along = next.station(0.0) - axis.station(0.0);
                            return Some(Action::publish(Message::Travel(Zoom::between(fit, next), along)).and_capture());
                        }
                        1.15f32.powf(y)
                    }
                    _ => return None,
                };
                // Zoom the axis in force about the cursor; the lanes do not zoom out past the whole rocket.
                let min = fit.ppm.abs();
                let next = axis.zoomed(k, p.x, min, fit.ppm.abs() * MAX_ZOOM);
                Some(Action::publish(self.zoom_message(bounds, next)).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, state: &Interaction, renderer: &Renderer, theme: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let screen = bounds.size();
        // Lane space: the panel laid on its side.
        let size = Size::new(screen.height, screen.width);
        // Text is drawn over all the shapes of its geometry layer, so what must cover text (short bars, the lane-name header over
        // bars that scrolled under it) is a layer of its own.
        let (mut base_frame, mut thin_frame, mut over_frame, mut column_frame) =
            (Frame::new(renderer, screen), Frame::new(renderer, screen), Frame::new(renderer, screen), Frame::new(renderer, screen));
        let (mut base, mut thin, mut over, mut column) = (Pen(&mut base_frame), Pen(&mut thin_frame), Pen(&mut over_frame), Pen(&mut column_frame));
        let axis = self.axis(size.width);
        let pods = self.pod_layout(&axis, size.width);
        let rows = self.rows(&pods, size.height);
        let unit = *Quantity::Length.unit_for(self.units);
        let busy = self.shading(state);

        // The hover tip is placed first: text of a lower layer shows through a shape of a higher one, so the ruler's numbers keep
        // out of its box, and the box keeps out of the strip above the nose.
        let below_header = Rectangle { x: 0.0, y: LABEL_W, width: screen.width, height: (screen.height - LABEL_W).max(1.0) };
        let hover = match (self.hover_tip(state, &pods, screen.width - TIP_ROOM), state.cursor) {
            (Some(tip), Some(p)) if !(state.dragging() || self.carry.is_some()) => {
                let at = swap(p);
                Some((place_tip(at, tip.size(), below_header), at, tip))
            }
            _ => None,
        };

        // Background: the panel, the ruler strip and the foot.
        base.fill_rectangle(Point::ORIGIN, size, t.bg_200);
        if self.scene.bars.is_empty() && self.carry.is_none() {
            // Nothing to line up yet: the panel stays blank until the first part is placed.
            return vec![base_frame.into_geometry()];
        }
        base.fill_rectangle(Point::ORIGIN, Size::new(size.width, RULER_H), t.bg_100);

        self.draw_ruler(&mut base, t, &axis, &unit, size, busy, hover.as_ref().map(|(rect, ..)| *rect));
        if !self.collapsed {
            self.draw_lanes(&mut base, &mut thin, &mut over, t, &axis, &rows, &pods, state, size);
        }

        // The collapse caret at the aft end of the ruler: pointing out while the lanes are open, in when only the ruler shows.
        let (cx, cy) = (size.width - CARET_W / 2.0, RULER_H / 2.0);
        let tip = if self.collapsed { -2.0 } else { 2.0 };
        // The kit's panel has no caret at rest: it appears while the cursor is over the lanes (or the lanes are collapsed).
        if self.collapsed || cursor.is_over(bounds) {
            column.fill_polygon(&[Point::new(cx - 4.0, cy - tip), Point::new(cx + 4.0, cy - tip), Point::new(cx, cy + tip)], t.ink_faint);
        }

        // The strip above the nose sits over everything that scrolled under it: the unit, and the name of the selection.
        column.fill_rectangle(Point::ORIGIN, Size::new(LABEL_W, size.height), t.bg_100);
        column.fill_rectangle(Point::new(LABEL_W - 1.0, 0.0), Size::new(1.0, size.height), t.line_100);
        column.fill_rectangle(Point::new(0.0, RULER_H - 1.0), Size::new(size.width, 1.0), t.line_100);
        let heading = unit.symbol.to_uppercase();
        put(&mut column, &heading, Point::new(LABEL_W / 2.0, RULER_H / 2.0), t.ink_faint, 10.0, MONO, Alignment::Center, alignment::Vertical::Center);
        if let Some(name) = self.selection_name() {
            let room = size.height - RULER_H - 8.0;
            put(
                &mut column,
                &clipped(&name, room, TEXT_BAR, SANS),
                Point::new(LABEL_W / 2.0, RULER_H + 6.0),
                t.ink,
                TEXT_BAR,
                SANS,
                Alignment::Left,
                alignment::Vertical::Center,
            );
        }
        // The hover tip is the last thing drawn: it covers every layer and stays inside the panel.
        if let Some((_, at, tip)) = hover {
            tip.draw(column.screen(), t, at, below_header);
        }
        vec![base_frame.into_geometry(), thin_frame.into_geometry(), over_frame.into_geometry(), column_frame.into_geometry()]
    }

    fn mouse_interaction(&self, state: &Interaction, _bounds: Rectangle, _cursor: mouse::Cursor) -> mouse::Interaction {
        match (state.mode, state.over) {
            (Mode::Moving { .. } | Mode::Separating { .. }, _) => mouse::Interaction::Grabbing,
            (Mode::Resizing { .. }, _) => mouse::Interaction::ResizingHorizontally,
            (Mode::Panning { .. }, _) => mouse::Interaction::Grabbing,
            _ if self.carry.is_some() => mouse::Interaction::Grabbing,
            (_, Some(Over::Bar(Hit { zone: Zone::Fore | Zone::Aft, .. }))) => mouse::Interaction::ResizingHorizontally,
            (_, Some(Over::Bar(_))) => mouse::Interaction::Grab,
            (_, Some(Over::Separation(_))) => mouse::Interaction::Grab,
            (_, Some(Over::Joint(_) | Over::Pod(_))) => mouse::Interaction::Pointer,
            _ => mouse::Interaction::default(),
        }
    }
}

impl Lanes<'_> {
    /// A separation line being dragged with the cursor at `p`: the nearest eligible joint, published when it changes.
    fn slide_separation(&self, state: &mut Interaction, axis: &Axis, p: Point) -> Option<Action<Message>> {
        let Mode::Separating { stage, last } = state.mode else { return None };
        let nearest =
            self.rocket.separation_joints(stage).into_iter().min_by(|a, b| (axis.px(a.station) - p.x).abs().total_cmp(&(axis.px(b.station) - p.x).abs()))?;
        let aft = nearest.between.1;
        if last == Some(aft) {
            return Some(Action::capture());
        }
        state.mode = Mode::Separating { stage, last: Some(aft) };
        Some(Action::publish(Message::SeparationTo(stage, Some(aft))).and_capture())
    }

    /// The station an end being dragged lands on: the cursor, snapped to faces with Shift.
    fn edge_station(&self, key: BarKey, station: f64, axis: &Axis, shift: bool) -> f64 {
        if !shift {
            return station;
        }
        let tolerance = f64::from(SNAP_PX / axis.ppm.abs().max(1e-3));
        let flush = self.scene.bar(key).map(|b| edit::flush_ends(self.rocket, b.part())).unwrap_or_default();
        edit::snap_edge(station, &flush, &self.scene.faces(Some(key)), tolerance)
    }

    /// A carried part over the lanes: where it would land with the cursor here.
    fn carry_at(&self, state: &mut Interaction, axis: &Axis, rows: &[LaneBox], p: Point, bounds: Rectangle) -> Option<Action<Message>> {
        let inside = p.x >= LABEL_W && p.x <= bounds.width && geometry::lane_at(rows, p.y).is_some();
        let carry = self.carry.as_ref()?;
        let start = self.carry_start(axis.station(p.x), carry, carry.extent / 2.0, axis, state.modifiers.unwrap_or(self.drive_modifiers).shift());
        inside.then(|| Action::publish(Message::CarryAt(start)))
    }

    /// Where a carried part's fore edge is with the cursor at `station` having grabbed it `grab` from its fore edge; Shift
    /// snaps either of its faces to a face of the rocket.
    fn carry_start(&self, station: f64, carry: &Carry, grab: f64, axis: &Axis, shift: bool) -> f64 {
        let start = station - grab;
        if !shift {
            return start;
        }
        let tolerance = f64::from(SNAP_PX / axis.ppm.abs().max(1e-3));
        let flush = if carry.mount { edit::flush_ends_at(self.rocket, carry.extent, start) } else { Vec::new() };
        edit::snap_span(start, carry.extent, &flush, &self.scene.faces(None), tolerance)
    }

    /// A left press: selects what is under the cursor and starts a possible drag.
    #[allow(clippy::too_many_arguments)]
    fn press(&self, state: &mut Interaction, axis: &Axis, rows: &[LaneBox], pods: &PodLayout, p: Point, size: Size) -> Option<Action<Message>> {
        let (bounds_width, tracks) = (size.width, geometry::tracks_end(rows));
        let now = Instant::now();
        let double = |key: Option<BarKey>| state.last_click.is_some_and(|(at, k)| k == key && now.duration_since(at) <= DOUBLE_CLICK);
        if p.y < RULER_H && p.x >= bounds_width - CARET_W {
            return Some(Action::publish(Message::ToggleCollapsed).and_capture());
        }
        // The separation line is also taken in the ruler, where no bar is in the way.
        if p.y < RULER_H {
            if let Some(stage) = self.separation_at(axis, p, tracks) {
                state.last_click = None;
                state.mode = Mode::SepPressed { stage, at: p };
                return Some(Action::publish(Message::SelectSeparation(stage)).and_capture());
            }
        }
        if p.y < RULER_H {
            let was = double(None);
            state.last_click = Some((now, None));
            return was.then(|| Action::publish(Message::ResetView).and_capture());
        }
        if p.x < LABEL_W {
            return None;
        }
        // A pod's `Pod ×N` tag or its bracket selects the pod set.
        if let Some(id) = pods.hit(rows, p) {
            state.last_click = None;
            return Some(Action::publish(Message::Select(Some(BarKey::Part(id)))).and_capture());
        }
        match self.over(axis, rows, pods, p) {
            // The CG and CP markers only answer a hover.
            Some(Over::Cg | Over::Cp | Over::Margin | Over::CgTick(_)) => None,
            Some(Over::Bar(hit)) => {
                // Shift-click or Cmd/Ctrl-click adds the part to the selection (or removes it): no drag starts.
                let held = state.modifiers.unwrap_or(self.drive_modifiers);
                if held.shift() || held.command() || held.control() {
                    state.last_click = None;
                    return Some(Action::publish(Message::Toggle(hit.key)).and_capture());
                }
                let was = double(Some(hit.key));
                state.last_click = Some((now, Some(hit.key)));
                let bar = self.scene.bar(hit.key)?;
                let grab = axis.station(p.x) - bar.start;
                state.mode = Mode::Pressed { hit, at: p, grab };
                let message = if was { Message::Focus(bar.part()) } else { Message::Select(Some(hit.key)) };
                Some(Action::publish(message).and_capture())
            }
            Some(Over::Joint(i)) => {
                state.last_click = None;
                let part = self.scene.joints.get(i)?.select;
                Some(Action::publish(Message::Select(Some(BarKey::Part(part)))).and_capture())
            }
            Some(Over::Separation(stage)) => {
                state.last_click = None;
                state.mode = Mode::SepPressed { stage, at: p };
                Some(Action::publish(Message::SelectSeparation(stage)).and_capture())
            }
            _ => {
                state.last_click = None;
                Some(Action::publish(Message::Select(None)).and_capture())
            }
        }
    }

    /// The ruler down the left edge: a mass profile while shading is on, ticks (longer at the numbered ones) with their numbers
    /// hung below them. Stage names are not on it (they cannot be set across a ruler this narrow): hover a separation to read them.
    fn draw_ruler(&self, f: &mut Pen, t: &Tokens, axis: &Axis, unit: &bowshock_ui::units::Unit, size: Size, busy: bool, avoid: Option<Rectangle>) {
        // Mass shading: a faint bar chart per 50 mm behind the ticks.
        if busy && !self.scene.mass.is_empty() {
            let max = self.scene.mass.iter().copied().fold(0.0f32, f32::max).max(1e-6);
            for (i, &m) in self.scene.mass.iter().enumerate() {
                let (a, b) = (axis.px(i as f64 * MASS_BIN), axis.px((i + 1) as f64 * MASS_BIN));
                let (left, right) = (a.min(b), a.max(b));
                let h = (m / max * MASS_H).max(if m > 0.0 { 1.0 } else { 0.0 });
                f.fill_rectangle(Point::new(left + 1.0, RULER_H - 1.0 - h), Size::new((right - left - 1.0).max(1.0), h), t.ink_muted.scale_alpha(0.28));
            }
        }
        for tick in geometry::ticks(axis, LABEL_W, size.width, unit) {
            let x = tick.x.floor();
            f.fill_rectangle(Point::new(x, RULER_H - 1.0 - tick.height), Size::new(1.0, tick.height), t.ink_faint);
            if let Some(label) = &tick.label {
                // The number hangs below its tick, right-aligned in the ruler column (on the screen: `x` runs down).
                let number = Rectangle { x: 0.0, y: x + 2.0, width: RULER_H - 4.0, height: LINE_H };
                if x + 2.0 + LINE_H < size.width - CARET_W && !avoid.is_some_and(|a| a.intersects(&number)) {
                    put(f, label, Point::new(x + 2.0, RULER_H - 4.0), t.ink_muted, TEXT_SMALL, MONO, Alignment::Right, alignment::Vertical::Top);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_lanes<'a>(
        &self,
        base: &mut Pen<'a>,
        thin: &mut Pen<'a>,
        over: &mut Pen<'a>,
        t: &Tokens,
        axis: &Axis,
        rows: &[LaneBox],
        pods: &PodLayout,
        state: &Interaction,
        size: Size,
    ) {
        let foot = geometry::tracks_end(rows);
        let f = &mut *base;

        // The tracks: a faint wash of each system's colour with a hairline under it.
        for lane in rows {
            let (_, edge) = lane_colors(t, lane.lane.system);
            let wash = edge.scale_alpha(0.07);
            f.fill_rectangle(Point::new(LABEL_W, lane.y), Size::new(size.width - LABEL_W, lane.h), wash);
            f.fill_rectangle(Point::new(LABEL_W, lane.y + lane.h - 1.0), Size::new(size.width - LABEL_W, 1.0), t.line_100);
        }

        // Faint dotted rules between sub-rows.
        for lane in rows {
            for sub in 1..lane.lane.subs {
                let y = lane.y + (geometry::BAR_GAP + geometry::SUB_PITCH * sub as f32) * lane.k - 1.0;
                f.line(Point::new(LABEL_W, y.floor() + 0.5), Point::new(size.width, y.floor() + 0.5), dotted(t.line_200));
            }
        }

        // Separation lines run through every lane (and the ruler); one can be selected but not dragged.
        for sep in &self.scene.seps {
            let selected = self.selection == Selection::Separation(sep.stage);
            let color = if selected { t.accent } else { t.line_200 };
            vline(f, axis.px(sep.station), 0.0, foot, dashed(color));
        }

        // Recovery joints: a dashed line in the recovery colour across the tracks, with a canopy over it in the ruler (and a cord
        // when the pieces stay tied).
        for (i, joint) in self.scene.joints.iter().enumerate() {
            let lit = state.over == Some(Over::Joint(i)) || self.parts.contains(&joint.select) || self.parts.contains(&joint.aft);
            let x = axis.px(joint.station);
            let color = if lit { t.sys_recovery } else { t.sys_recovery.scale_alpha(0.75) };
            vline(f, x.floor() + 0.5, RULER_H, foot, dashed(color));
            recovery_glyph(f, x.floor() + 0.5, color, joint.tethered);
        }

        // Harness lines, then bars: other configurations' motors, regular bars, then short ones on top.
        for h in &self.scene.harness {
            if let Some(lane) = rows.iter().find(|l| l.lane.system == System::Recovery) {
                let (y, bar_h) = lane.row(h.sub);
                let (a, b) = (axis.px(h.from), axis.px(h.to));
                let y = (y + bar_h / 2.0).floor() + 0.5;
                f.line(Point::new(a, y), Point::new(b, y), dotted(t.sys_recovery));
            }
        }
        self.draw_groups(f, t, rows, axis, state);
        self.draw_pod_lines(f, t, rows, pods);
        let moving = if let Mode::Moving { id, .. } | Mode::Resizing { id, .. } = state.mode { Some(id) } else { None };
        for i in geometry::paint_order(&self.scene) {
            let bar = &self.scene.bars[i];
            if let Some(rect) = geometry::bar_rect(bar, rows, axis) {
                let target: &mut Pen<'a> = if bar.thin { &mut *thin } else { &mut *f };
                self.draw_bar(target, t, moving, bar, rect);
            }
        }

        // Drag feedback.
        let f = over;
        self.draw_pod_labels(f, t, rows, pods);
        // The part under the cursor is outlined.
        if let Some(rect) = Self::hot_key(state).and_then(|k| self.scene.bar(k)).and_then(|b| geometry::bar_rect(b, rows, axis)) {
            let grown = Rectangle { x: rect.x - 1.0, y: rect.y - 1.0, width: rect.width + 2.0, height: rect.height + 2.0 };
            outline(f, grown, Stroke::default().with_color(t.ink).with_width(1.5));
        }
        let moving = match state.mode {
            Mode::Moving { id, .. } | Mode::Resizing { id, .. } => self.scene.part_bar(id),
            _ => None,
        };
        if let Some(bar) = moving {
            if matches!(state.mode, Mode::Moving { .. }) && bar.class == Some(PartClass::Internal) {
                if let Some((a, b)) = bar.container {
                    for wall in [a, b] {
                        vline(f, axis.px(wall), RULER_H, foot, dashed(t.ink_muted));
                    }
                }
            }
            if let Some(rect) = geometry::bar_rect(bar, rows, axis) {
                let x = rect.x;
                vline(f, x, RULER_H, rect.y, Stroke::default().with_color(t.accent).with_width(1.0));
                if let Some((_, aims)) = self.rail_tip(bar) {
                    self.draw_rail_aims(f, t, axis, foot, &aims);
                }
                self.draw_move_tag(f, t, bar, x, rect.y);
            }
        }
        if let Some(carry) = &self.carry {
            self.draw_rail_aims(f, t, axis, foot, &carry.aims);
            self.draw_ghost(f, t, carry, axis, rows, state);
        }

        // CG and CP run through every lane as dotted lines and stand in the foot as markers, a bar of the margin's colour between
        // them; their numbers are in the hover tips.
        if let Some(marks) = self.scene.marks {
            let (cg_x, cp_x) = (axis.px(marks.cg), axis.px(marks.cp));
            let (line_end, mid) = (foot + MARK_AT, foot + MARK_AT);
            // Where they were, faint, while a change is previewed.
            if let Some((was_cg, was_cp)) = self.scene.was {
                for (station, color) in [(was_cg, t.cg), (was_cp, t.cp)] {
                    vline(f, axis.px(station), RULER_H, line_end, dotted(color.scale_alpha(0.3)));
                }
            }
            vline(f, cg_x, RULER_H, line_end, dotted(t.cg));
            vline(f, cp_x, RULER_H, line_end, dotted(t.cp));
            let (left, right) = (cg_x.min(cp_x), cg_x.max(cp_x));
            let margin = if state.over == Some(Over::Margin) { MARGIN_BAR + 2.0 } else { MARGIN_BAR };
            // A margin that runs off the plot (a CP far aft or fore) stops at the plot's edges, clear of the name header.
            let (left, right) = (left.max(LABEL_W), right.min(size.width));
            f.fill_rectangle(Point::new(left, mid - margin / 2.0), Size::new((right - left).max(1.0), margin), self.margin_color(t, marks.margin));
            let size = |over: Over| if state.over == Some(over) { MARK_R + 1.5 } else { MARK_R };
            f.screen().fill(&Path::circle(swap(Point::new(cg_x, mid)), size(Over::Cg)), t.cg);
            let ring = Path::circle(swap(Point::new(cp_x, mid)), size(Over::Cp));
            f.screen().fill(&ring, t.bg_200);
            f.screen().stroke(&ring, Stroke::default().with_color(t.cp).with_width(1.5));
        }
        for other in &self.scene.other_cgs {
            vline(f, axis.px(other.cg), foot + 2.0, foot + MARK_AT * 2.0 - 2.0, Stroke::default().with_color(t.cg.scale_alpha(0.6)).with_width(1.0));
        }

        // Dragging a separation: every joint it can move to, and the live station.
        if let Mode::Separating { stage, .. } = state.mode {
            for joint in self.rocket.separation_joints(stage) {
                let x = axis.px(joint.station);
                vline(f, x, RULER_H, foot, dotted(t.accent.scale_alpha(0.6)));
                f.polygon_filled(
                    &[Point::new(x, RULER_H - 11.0), Point::new(x + 4.5, RULER_H - 6.5), Point::new(x, RULER_H - 2.0), Point::new(x - 4.5, RULER_H - 6.5)],
                    t.bg_100,
                    Stroke::default().with_color(t.accent).with_width(1.0),
                );
            }
            if let Some(sep) = self.scene.seps.iter().find(|s| s.stage == stage) {
                let words = format!("SEPARATION · {}", ui::bare(sep.station, Quantity::Length, self.units));
                tag(f.screen(), RULER_H + 6.0, axis.px(sep.station) + 12.0, &words, t.ink, t.bg_300, Some(t.accent), false);
            }
        }

        // A free part carried onto a group's bar: the bar it would rejoin is outlined and named.
        if let (Mode::Moving { id, .. }, Some(p)) = (state.mode, state.cursor) {
            let target = self.rejoin_target(axis, rows, p, id).and_then(|g| self.scene.bars.iter().find(|b| b.key == BarKey::Part(g)));
            if let Some((bar, rect)) = target.and_then(|b| geometry::bar_rect(b, rows, axis).map(|r| (b, r))) {
                outline(
                    f,
                    Rectangle { x: rect.x - 2.0, y: rect.y - 2.0, width: rect.width + 4.0, height: rect.height + 4.0 },
                    Stroke::default().with_color(t.accent).with_width(2.0),
                );
                let at = swap(p);
                tag(
                    f.screen(),
                    at.x + 10.0,
                    (at.y - 14.0).max(LABEL_W + 8.0),
                    &format!("Release to rejoin {}", bar.name),
                    t.ink,
                    t.bg_300,
                    Some(t.accent),
                    false,
                );
            }
        }
    }

    fn draw_bar(&self, f: &mut Pen, t: &Tokens, moving: Option<PartId>, bar: &Bar, rect: Rectangle) {
        let dim = |c: Color| faded(c, bar.dropped);
        let (fill, edge) = lane_colors(t, bar.system);
        let selected = self.parts.contains(&bar.part()) && !bar.alt;
        let dragging = moving == Some(bar.part()) && !bar.alt;
        let edge_color = dim(if selected {
            t.accent
        } else if bar.alt {
            edge.scale_alpha(0.55)
        } else {
            edge
        });
        if dragging {
            // A part being moved: the dashed accent outline over a faint accent wash (the kit's drag style).
            f.fill_rectangle(rect.position(), rect.size(), t.bg_200);
            f.fill_rectangle(rect.position(), rect.size(), t.accent_soft);
            outline(f, rect, dashed(t.accent));
        } else if bar.alt || bar.dashed {
            // Another configuration's motor, or a shock cord: a dashed outline with no fill.
            outline(f, rect, dashed(edge_color));
        } else {
            f.fill_rectangle(rect.position(), rect.size(), dim(fill));
            outline(f, rect, Stroke::default().with_color(edge_color).with_width(1.0));
        }
        if let (Some(bay), false) = (self.rocket.bay(bar.part()), bar.alt) {
            // A bay's closed ends, as a bulkhead shows: a solid stripe at the end of the coupler, its plug's thickness (at least 3 px).
            let per_metre = rect.width / bar.extent().max(1e-9) as f32;
            for (closure, at_fore) in [(bay.fore.closure, true), (bay.aft.closure, false)] {
                if !closure.is_closed() {
                    continue;
                }
                let w = (closure.plug() as f32 * per_metre).clamp(3.0, rect.width / 2.0);
                let x = if at_fore { rect.x } else { rect.x + rect.width - w };
                f.fill_rectangle(Point::new(x, rect.y), Size::new(w, rect.height), dim(edge));
            }
        }
        if selected {
            // Corner brackets, never a fill.
            let (x0, x1, y0, y1) = (rect.x - 4.0, rect.x + rect.width + 4.0, rect.y - 4.0, rect.y + rect.height + 4.0);
            let s = Stroke::default().with_color(t.accent).with_width(2.0);
            for (x, dx) in [(x0 + 1.0, 6.0), (x1 - 1.0, -6.0)] {
                f.stroke_lines(&[Point::new(x + dx, y0 + 1.0), Point::new(x, y0 + 1.0), Point::new(x, y1 - 1.0), Point::new(x + dx, y1 - 1.0)], s);
            }
        }
        if let Some((_, level)) = self.flash.filter(|&(id, _)| bar.part() == id && !bar.alt) {
            // A part just dropped or edited: its bar flashes once, an accent wash and outline fading with the viewport's.
            f.fill_rectangle(rect.position(), rect.size(), t.accent_soft.scale_alpha(level));
            outline(f, rect, Stroke::default().with_color(t.accent.scale_alpha(level)).with_width(2.0));
        }
        if bar.warn {
            f.fill_rectangle(Point::new(rect.x + rect.width + 3.0, rect.y + rect.height / 2.0 - 3.0), Size::new(6.0, 6.0), dim(t.warn));
        }
    }
    /// The pixel box of a group: its members' bars across the lanes they stand in, a little outside them.
    fn group_rect(&self, group: &Group, rows: &[LaneBox], axis: &Axis) -> Option<Rectangle> {
        let rects: Vec<Rectangle> = self
            .scene
            .bars
            .iter()
            .filter(|b| !b.alt && !b.shoulder && matches!(b.key, BarKey::Part(id) if group.members.contains(&id)))
            .filter_map(|b| geometry::bar_rect(b, rows, axis))
            .collect();
        let first = *rects.first()?;
        let (x0, y0, x1, y1) = rects.iter().fold((first.x, first.y, first.x + first.width, first.y + first.height), |a, r| {
            (a.0.min(r.x), a.1.min(r.y), a.2.max(r.x + r.width), a.3.max(r.y + r.height))
        });
        let x0 = (x0 - 3.0).max(LABEL_W);
        Some(Rectangle { x: x0, y: y0 - 3.0, width: (x1 + 3.0 - x0).max(1.0), height: y1 - y0 + 6.0 })
    }

    /// Whether the cursor is on a member of `group`.
    fn group_hovered(&self, group: &Group, state: &Interaction) -> bool {
        matches!(state.over, Some(Over::Bar(hit)) if group.members.contains(&hit.key.part()))
    }

    /// The assembly instances: a soft rounded band behind the members' bars (hovering a member names it). The band is accent at a
    /// low alpha, stronger while the instance is selected or hovered.
    fn draw_groups(&self, f: &mut Pen, t: &Tokens, rows: &[LaneBox], axis: &Axis, state: &Interaction) {
        for group in &self.scene.groups {
            let Some(rect) = self.group_rect(group, rows, axis) else { continue };
            let selected = group.members.iter().any(|m| self.parts.contains(m));
            let hot = selected || self.group_hovered(group, state);
            let dropped = self.scene.dropped_from.is_some_and(|from| group.start >= from - 1e-6);
            let band = Rectangle { x: rect.x + 0.5, y: rect.y + 0.5, width: (rect.width - 1.0).max(1.0), height: rect.height - 1.0 };
            let edge = if selected {
                t.accent
            } else if hot {
                t.accent.scale_alpha(0.6)
            } else {
                t.accent.scale_alpha(0.3)
            };
            f.rounded(
                band,
                4.0,
                faded(t.accent.scale_alpha(if hot { 0.12 } else { 0.06 }), dropped),
                Stroke::default().with_color(faded(edge, dropped)).with_width(1.0),
            );
        }
    }

    /// The bracket that ties a pod's parts in one lane together: a thin line beside their bars (on the lane's left) with a tick
    /// at each end, `accent` while the pod is selected.
    fn draw_pod_lines(&self, f: &mut Pen, t: &Tokens, rows: &[LaneBox], pods: &PodLayout) {
        for (s, _) in &pods.pods {
            let Some(lane) = rows.iter().find(|l| l.lane.system == s.system) else { continue };
            let row_y = lane.row(s.row).0;
            let color = faded(if self.parts.contains(&s.id) { t.accent } else { t.ink_muted }, s.dropped);
            let y = (row_y - 2.0).floor() + 0.5;
            let stroke = Stroke::default().with_color(color).with_width(1.0);
            f.line(Point::new(s.x0.max(LABEL_W), y), Point::new(s.x1, y), stroke);
            for x in [s.x0, s.x1] {
                if x >= LABEL_W {
                    vline(f, x - 0.5, y, row_y + 2.0, stroke);
                }
            }
        }
    }

    /// The chip of each pod bracket (the link glyph; hovering it says `Pod ×2`), where [`pods::layout`] put it: beside the
    /// bracket's ends, or along it, or in another row of the lane; never left out.
    fn draw_pod_labels(&self, f: &mut Pen, t: &Tokens, rows: &[LaneBox], pods: &PodLayout) {
        for (s, tag) in &pods.pods {
            let Some(lane) = rows.iter().find(|l| l.lane.system == s.system) else { continue };
            let (row_y, row_h) = lane.row(tag.row);
            let mid = row_y + row_h / 2.0;
            let ink = faded(if self.parts.contains(&s.id) { t.accent } else { t.ink_muted }, s.dropped);
            let rect = Rectangle { x: tag.x, y: mid - pods::TAG_H / 2.0, width: tag.w, height: pods::TAG_H };
            f.fill_rectangle(rect.position(), rect.size(), t.bg_200);
            outline(f, rect, Stroke::default().with_color(faded(t.line_200, s.dropped)).with_width(1.0));
            link(f, Point::new(tag.x + tag.w / 2.0 - 3.0, mid - 4.5), ink);
        }
    }
    /// The radial group a free part `part` dragged to `p` would rejoin: the bar of another radial part of the same family under
    /// the cursor (the dragged bar itself follows the cursor, so it is skipped).
    fn rejoin_target(&self, axis: &Axis, rows: &[LaneBox], p: Point, part: PartId) -> Option<PartId> {
        self.scene.bars.iter().filter(|b| !b.alt).find_map(|b| {
            let BarKey::Part(group) = b.key else { return None };
            let candidate = group != part && b.class == Some(PartClass::Radial) && self.rocket.can_rejoin(part, group);
            (candidate && geometry::bar_rect(b, rows, axis)?.contains(p)).then_some(group)
        })
    }

    /// The accent tags of a part being moved, hung above its fore end: where it is from the tip, and from the nearest face of
    /// what it sits in.
    fn draw_move_tag(&self, f: &mut Pen, t: &Tokens, bar: &Bar, x: f32, across: f32) {
        let text = self.move_tag_text(bar);
        let tip = self.rail_tip(bar);
        let mut lines: Vec<TagLine> = tip.iter().flat_map(|(tip, _)| tip_lines(t, tip)).collect();
        lines.extend(text.split(" · ").map(|s| (s, t.accent_ink, t.accent, None)));
        hang_tags(f, across, x, &lines);
    }

    /// The rail-button guidance for `bar` when it is a rail button of the core: the tip for where it is now and the stations to
    /// aim at, which the lanes mark while it moves.
    fn rail_tip(&self, bar: &Bar) -> Option<(Tip, Vec<f64>)> {
        let id = bar.part();
        if bar.pod.is_some() || !matches!(self.rocket.radial(id)?.kind, RadialKind::RailButton { .. }) {
            return None;
        }
        let site = Site::of(self.rocket, self.scene.marks.map(|m| m.cg), Some(id))?;
        Some((Tip::new(&site, (bar.start + bar.end) / 2.0, self.units), site.aims()))
    }

    /// Faint dotted lines through every lane at the stations to aim for, while a rail button is placed or moved.
    fn draw_rail_aims(&self, f: &mut Pen, t: &Tokens, axis: &Axis, foot: f32, aims: &[f64]) {
        for &aim in aims {
            vline(f, axis.px(aim), RULER_H, foot, dotted(t.ok.scale_alpha(0.55)));
        }
    }

    fn move_tag_text(&self, bar: &Bar) -> String {
        let len = |m: f64| ui::with_unit(m, Quantity::Length, self.units);
        let mut text = format!("{} from tip", len(bar.start));
        if let Some((fore, aft)) = bar.container {
            let (to_fore, to_aft) = (bar.start - fore, aft - bar.end);
            if bar.fin {
                text = format!("{text} · {} from aft", len(to_aft));
            } else if to_fore <= to_aft {
                text = format!("{text} · {} from {} front", len(to_fore), bar.container_word);
            } else {
                text = format!("{text} · {} from {} aft", len(to_aft), bar.container_word);
            }
        }
        text
    }

    /// Where the carried part's ghost is drawn: in its own lane's first sub-row, at the landing station (or under the cursor),
    /// at least two such lines long.
    fn ghost_rect(&self, carry: &Carry, axis: &Axis, rows: &[LaneBox], state: &Interaction) -> Option<Rectangle> {
        let lane = rows.iter().find(|l| l.lane.system == carry.system)?;
        let start = match (carry.landing, state.cursor) {
            (Some(s), _) => s,
            (None, Some(p)) => axis.station(p.x) - carry.extent / 2.0,
            (None, None) => return None,
        };
        let (y, h) = lane.row(0);
        let (x0, x1) = axis.span(start, start + carry.extent);
        let x1 = x1.max(x0 + 2.0 * LINE_H + 2.0);
        Some(Rectangle { x: x0, y, width: x1 - x0, height: h })
    }

    /// The dashed accent ghost of a carried part in its own lane, with its station tag above it.
    fn draw_ghost(&self, f: &mut Pen, t: &Tokens, carry: &Carry, axis: &Axis, rows: &[LaneBox], state: &Interaction) {
        let Some(rect) = self.ghost_rect(carry, axis, rows, state) else { return };
        f.fill_rectangle(rect.position(), rect.size(), t.bg_200);
        f.fill_rectangle(rect.position(), rect.size(), t.accent_soft);
        outline(f, rect, dashed(t.accent));
        // A ghost that starts before the plot (a negative station) keeps its tag clear of the lane-name header.
        let x = rect.x.max(LABEL_W);
        let busy = carry.landing.is_some();
        let text = self.ghost_tag_text(carry, axis, rect);
        let station = (text.as_str(), if busy { t.accent_ink } else { t.ink_faint }, if busy { t.accent } else { t.bg_300 }, None);
        let mut lines: Vec<TagLine> = carry.rail.iter().flat_map(|tip| tip_lines(t, tip)).collect();
        lines.push(station);
        hang_tags(f, rect.y, x, &lines);
    }

    /// The ghost's station tag: its station and, where the landing is known, the margin it would give.
    fn ghost_tag_text(&self, carry: &Carry, axis: &Axis, rect: Rectangle) -> String {
        let start = carry.landing.unwrap_or_else(|| axis.station(rect.x));
        let station = ui::with_unit(start, Quantity::Length, self.units);
        match carry.margin {
            Some(margin) => format!("{station} · {margin:.2} cal"),
            None => station,
        }
    }
}

/// One line of a stack of tags: its text, ink, fill and optional edge.
type TagLine<'a> = (&'a str, Color, Color, Option<Color>);

/// The three short lines of the rail-button guidance (where it is, what to do, the aim), edged in `ok` for a good placement and
/// `warn` otherwise: short enough for the narrow lanes pane.
fn tip_lines<'a>(t: &Tokens, tip: &'a Tip) -> [TagLine<'a>; 3] {
    let edge = Some(if tip.good { t.ok } else { t.warn });
    [(&tip.place, t.ink, t.bg_200, edge), (&tip.say, if tip.good { t.ok } else { t.warn }, t.bg_200, edge), (&tip.detail, t.ink_muted, t.bg_200, edge)]
}

/// Tags stacked above `along` (the pixel row of a bar's fore end), left edge at `across`: a live readout beside what is being
/// dragged. Kept below the lane-name header.
fn hang_tags(f: &mut Pen, across: f32, along: f32, lines: &[TagLine]) {
    let n = lines.len();
    for (i, (text, fg, bg, edge)) in lines.iter().enumerate() {
        let y = (along - 11.0 - 16.0 * (n - 1 - i) as f32).max(LABEL_W + 9.0 + 16.0 * i as f32);
        tag(f.screen(), across, y, text, *fg, *bg, *edge, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::lanes::scene::{Inputs, Marks};
    use bowshock_motors::MotorDb;
    use bowshock_sim::from_model::Phase;

    #[test]
    fn zoomed_wheel_travel_moves_along_the_rocket_and_stops_at_its_ends() {
        let (width, length) = (600.0, 1.2);
        let fit = Axis::fit(width, length);
        let zoomed = fit.zoomed(4.0, width / 2.0, fit.ppm.abs(), fit.ppm.abs() * MAX_ZOOM);
        // A step towards the tail moves the view, keeping the scale.
        let down = travel(zoomed, fit, length, width, -48.0);
        assert!((down.x0 - (zoomed.x0 - 48.0)).abs() < 1e-3 && down.ppm == zoomed.ppm);
        // However far it goes, the nose stops at the fit's nose edge and the tail at the fit's tail edge.
        let top = travel(zoomed, fit, length, width, 1e6);
        assert!((top.px(0.0) - fit.px(0.0)).abs() < 1e-3);
        let bottom = travel(zoomed, fit, length, width, -1e6);
        assert!((bottom.px(length) - fit.px(length)).abs() < 1e-3);
    }

    /// The lanes of `rocket` as they are drawn, with the balance marks of a stable rocket.
    fn lanes(rocket: &Rocket) -> Lanes<'_> {
        let db = MotorDb::bundled();
        let stages = rocket.stages();
        let mut scene = Scene::build(&Inputs { rocket, stages: &stages, phase: Phase::Full, motors: &db, units: UnitSystem::MM_G_S, compare: false });
        scene.marks = Some(Marks { cg: 0.70, cp: 0.85, margin: 1.9 });
        Lanes {
            scene,
            rocket,
            framing: Framing::default(),
            units: UnitSystem::MM_G_S,
            selection: Selection::None,
            parts: Vec::new(),
            flash: None,
            carry: None,
            pinned: false,
            collapsed: false,
            lane_h: geometry::TRACK_H,
            drive_modifiers: keyboard::Modifiers::empty(),
        }
    }

    fn example() -> Rocket {
        Rocket::from_bytes(include_bytes!("../../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).expect("the example loads")
    }

    /// The panel the tests hover: 700 px along the stations, 160 px across (the default pane).
    const SIZE: Size = Size::new(700.0, 160.0);

    fn hover(l: &Lanes, p: Point) -> Option<Over> {
        let axis = l.axis(SIZE.width);
        let pods = l.pod_layout(&axis, SIZE.width);
        let rows = l.rows(&pods, SIZE.height);
        l.over(&axis, &rows, &pods, p)
    }

    #[test]
    fn the_cg_and_cp_markers_in_the_foot_name_themselves_and_the_margin_between_them() {
        let rocket = example();
        let l = lanes(&rocket);
        let axis = l.axis(SIZE.width);
        let pods = l.pod_layout(&axis, SIZE.width);
        let foot = geometry::tracks_end(&l.rows(&pods, SIZE.height)) + MARK_AT;
        let (cg, cp) = (axis.px(0.70), axis.px(0.85));
        assert_eq!(hover(&l, Point::new(cg, foot)), Some(Over::Cg));
        assert_eq!(hover(&l, Point::new(cp, foot)), Some(Over::Cp));
        assert_eq!(hover(&l, Point::new((cg + cp) / 2.0, foot)), Some(Over::Margin));
        // Past the foot there is nothing to hover.
        assert_eq!(hover(&l, Point::new(cg, foot + FOOT)), None);
        // The tips carry the numbers the lanes no longer print.
        let tip = |over| l.hover_tip(&Interaction { over: Some(over), ..Interaction::default() }, &l.pod_layout(&axis, SIZE.width), SIZE.height - TIP_ROOM);
        assert_eq!(tip(Over::Cg), Some(HoverTip::new("Centre of gravity").row("Station", "700.0 mm")));
        assert_eq!(tip(Over::Cp), Some(HoverTip::new("Centre of pressure").row("Station", "850.0 mm")));
        assert_eq!(tip(Over::Margin), Some(HoverTip::new("Static margin").row("Margin", "1.90 cal")));
    }

    #[test]
    fn the_dotted_cg_line_through_the_tracks_is_hovered_where_no_bar_is_in_the_way() {
        let rocket = example();
        let l = lanes(&rocket);
        let axis = l.axis(SIZE.width);
        // Just under the ruler, in the lanes' first row, at the CG: the structure lane's bar is there, a bar wins …
        let at_cg = Point::new(axis.px(0.70), RULER_H + 1.0);
        assert!(matches!(hover(&l, at_cg), Some(Over::Bar(_)) | Some(Over::Cg)));
        // … and the line itself answers where nothing else does.
        assert_eq!(l.line_at(&axis, at_cg), Some(Over::Cg));
        assert_eq!(l.line_at(&axis, Point::new(axis.px(0.85), RULER_H + 1.0)), Some(Over::Cp));
        assert_eq!(l.line_at(&axis, Point::new(axis.px(0.775), RULER_H + 1.0)), None);
        // Not in the ruler, nor in the lane-name header.
        assert_eq!(l.line_at(&axis, Point::new(axis.px(0.70), RULER_H - 1.0)), None);
    }

    #[test]
    fn a_bar_is_named_with_its_lane_and_its_numbers_on_hover() {
        let rocket = example();
        let l = lanes(&rocket);
        let axis = l.axis(SIZE.width);
        let pods = l.pod_layout(&axis, SIZE.width);
        let bar = l.scene.bars.iter().find(|b| b.name == "Body tube" && !b.alt).expect("the example has a body tube");
        let d = describe(bar, &rocket);
        assert_eq!(d.what, "Structure");
        let state = Interaction { over: Some(Over::Bar(Hit { key: bar.key, zone: Zone::Body })), ..Interaction::default() };
        assert_eq!(l.hover_tip(&state, &pods, SIZE.height - TIP_ROOM), Some(HoverTip::new("Body tube").line("Structure")));
    }

    #[test]
    fn a_recovery_joint_is_hovered_in_the_ruler_and_says_when_it_opens() {
        let rocket = example();
        let l = lanes(&rocket);
        let axis = l.axis(SIZE.width);
        let pods = l.pod_layout(&axis, SIZE.width);
        let joint = &l.scene.joints[0];
        // The canopy in the ruler column.
        let p = Point::new(axis.px(joint.station), RULER_H - 10.0);
        assert_eq!(hover(&l, p), Some(Over::Joint(0)));
        let tip = l.hover_tip(&Interaction { over: Some(Over::Joint(0)), ..Interaction::default() }, &pods, SIZE.height - TIP_ROOM).expect("a tip");
        let by = joint.by.clone().expect("the parachute opens it");
        assert_eq!(tip, HoverTip::new("Separates").row("When", joint.when.clone()).row("By", by).line("Tied by a cord"));
    }

    #[test]
    fn a_tip_is_kept_inside_the_panel_at_every_edge() {
        let rocket = example();
        let l = lanes(&rocket);
        let pods = l.pod_layout(&l.axis(SIZE.width), SIZE.width);
        let tip = l.hover_tip(&Interaction { over: Some(Over::Joint(0)), ..Interaction::default() }, &pods, SIZE.height - TIP_ROOM).expect("a tip");
        let panel = Rectangle::with_size(Size::new(SIZE.height, SIZE.width));
        for anchor in [Point::ORIGIN, Point::new(panel.width, 0.0), Point::new(0.0, panel.height), Point::new(panel.width, panel.height)] {
            let rect = bowshock_ui::widgets::tip::place(anchor, tip.size(), panel);
            assert!(
                rect.x >= 0.0 && rect.y >= 0.0 && rect.x + rect.width <= panel.width + 0.5 && rect.y + rect.height <= panel.height + 0.5,
                "{anchor:?} {rect:?}"
            );
        }
    }

    #[test]
    fn the_selection_is_named_above_the_nose_and_several_parts_are_counted() {
        let rocket = example();
        let mut l = lanes(&rocket);
        assert_eq!(l.selection_name(), None);
        let bar = l.scene.bars.iter().find(|b| b.name == "Body tube" && !b.alt).expect("the example has a body tube");
        let (id, name) = (bar.part(), bar.name.clone());
        l.selection = Selection::Part(id);
        l.parts = vec![id];
        assert_eq!(l.selection_name(), Some(name));
        let other = l.scene.bars.iter().find(|b| b.part() != id && !b.alt).unwrap().part();
        l.parts = vec![id, other];
        assert_eq!(l.selection_name(), Some("2 parts".to_string()));
        l.selection = Selection::Separation(1);
        l.parts = Vec::new();
        assert_eq!(l.selection_name(), Some("Separation".to_string()));
    }

    #[test]
    fn an_empty_rocket_has_nothing_to_hover() {
        let rocket = Rocket::default();
        let mut l = lanes(&rocket);
        l.scene.marks = None;
        assert!(l.scene.bars.is_empty());
        for p in [Point::new(100.0, 50.0), Point::new(100.0, 100.0), Point::new(10.0, 10.0)] {
            assert_eq!(hover(&l, p), None);
        }
    }
    #[test]
    fn every_bar_is_a_drive_target_that_a_press_on_it_hits() {
        let rocket = example();
        let l = lanes(&rocket);
        let screen = Size::new(160.0, 723.0);
        let targets = l.drive_targets(screen);
        let id = |name: &str| target::id(target::LANE, name);
        let rect = |name: &str| targets.iter().find(|(i, _)| *i == id(name)).unwrap_or_else(|| panic!("no target {name}")).1;
        for (_, r) in &targets {
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.width <= screen.width + 0.01 && r.y + r.height <= screen.height + 0.01, "{r:?}");
        }
        // The bars are named as the part is, a repeated name counts up, a resizable bar has its edges.
        for name in ["Nose cone", "Body tube", "Fins", "Rail", "Rail#2", "Fins:aft", "Motor mount:fore", "Centering ring#2"] {
            rect(name);
        }
        // The aft edge of the body tube is under the last centering ring: no press there lands on it.
        assert!(!targets.iter().any(|(i, _)| *i == id("Body tube:aft")));
        assert!(!targets.iter().any(|(i, _)| *i == id("Fins:fore") || *i == id("Fins ×3")));
        // Pressing at a target lands on that bar (lane space is the screen transposed), at an edge target on that edge.
        let axis = l.axis(screen.height);
        let pods = l.pod_layout(&axis, screen.height);
        let rows = l.rows(&pods, screen.width);
        let at = |name: &str| geometry::hit(&l.scene, &rows, &axis, swap(rect(name).center())).map(|h| (h.key, h.zone));
        let key = |name: &str| l.scene.bars.iter().find(|b| b.name.starts_with(name)).unwrap().key;
        assert_eq!(at("Nose cone"), Some((key("Nose cone"), Zone::Body)));
        assert_eq!(at("Body tube"), Some((key("Body tube"), Zone::Body)));
        assert_eq!(at("Fins"), Some((key("Fins"), Zone::Body)));
        assert_eq!(at("Fins:aft"), Some((key("Fins"), Zone::Aft)));
        assert_eq!(at("Motor mount:fore"), Some((key("Motor mount"), Zone::Fore)));
        assert_eq!(targets.len(), targets.iter().map(|(i, _)| i).collect::<std::collections::HashSet<_>>().len(), "ids are unique");
    }
}
