//! The viewport's drawn overlays and HUD panels: [`Markers`] is the canvas of CG/CP markers, margin bracket, stage seams and exploded
//! leaders; [`hints_bar`] is the bottom-centre key-hint panel.

use std::f32::consts::TAU;

use bowshock_model::{ParkedId, PartId, Rocket, StabilityBands, Stage};
use glam::Vec3;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::widget::{container, responsive, row, text, Space};
use iced::{alignment, keyboard, mouse, Element, Fill, Point, Rectangle, Renderer, Size, Theme, Vector, Widget};

use super::{Camera, InsideView, Message};
use bowshock_app_core::physics::BALANCE_MACH;
use bowshock_app_core::render::mesh::Mesh;
use bowshock_app_core::Selection;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{Tokens, SPACE_1, SPACE_3, SPACE_4, TEXT_LABEL};
use bowshock_ui::ui::bare;
use bowshock_ui::units::{with_unit, Quantity, UnitSystem};
use bowshock_ui::widgets::marks::{self, cg_glyph, cp_glyph};
use bowshock_ui::widgets::tip::Tip;

/// Radius of the CG and CP glyphs.
const GLYPH_R: f32 = marks::GLYPH_R;
/// How close (px) a click must be to a diamond to hit it.
const HIT: f32 = 10.0;
/// Half-diagonal of a separation's diamond.
const DIAMOND: f32 = 5.5;
/// How far (px) a pressed separation diamond must move before it drags instead of selecting.
const SEP_SLOP: f32 = 4.0;
/// |view direction . rocket axis| where the CG / CP markers start to fade, and where they are gone.
const AXIAL_FADE_FROM: f32 = 0.7;
const AXIAL_FADE_TO: f32 = 0.9;
/// Space kept on each side of a stage's label inside its bracket, px.
const STAGE_PAD: f32 = 8.0;
/// Where the pinned stage strip ends, px in from the viewport's right edge (clear of the scale and the view cube).
const STAGE_STRIP_EDGE: f32 = 24.0;
/// How far the arrow of a marker pinned to the viewport's edge reaches past its glyph, px.
const ARROW: f32 = 7.0;
/// The closest a pinned marker's centre comes to the left, right and bottom edges of the viewport, px (room for its arrow).
const PIN_EDGE: f32 = 24.0;
/// The top of the area the markers stand in: under the toolbar row and the ViewCube's top.
const PIN_TOP: f32 = super::CUBE_TOP + GLYPH_R + ARROW + 2.0;
/// Width of the hover target of the margin bracket, px, and the extra reach above and below it.
const BRACKET_HIT: f32 = 16.0;

/// What the markers draw, and the state they read.
pub struct Markers<'a> {
    pub rocket: &'a Rocket,
    pub camera: Camera,
    pub mesh: &'a Mesh,
    /// `(cg, cp, margin in calibers)` of the phase on show, from the physics cache.
    pub balance: Option<(f64, f64, f64)>,
    /// The committed `(cg, cp)` while a change is previewed: drawn faint where they were, joined to the previewed ones.
    pub ghost: Option<(f64, f64)>,
    pub stages: &'a [Stage],
    /// The motors of each stage in the active configuration, `(stage index, "H128W")`.
    pub motors: Vec<(usize, String)>,
    pub selection: Selection,
    pub inside: InsideView,
    pub explode: f32,
    pub units: UnitSystem,
    /// Clickable things react (off while a part is being dragged in).
    pub interactive: bool,
    /// The cursor in window coordinates (what the hover tips follow).
    pub cursor: Option<Point>,
    /// The stage whose separation diamond is being dragged: its eligible joints show as hollow diamonds.
    pub dragging: Option<usize>,
    /// This is the transparent layer above the manipulation overlay that takes clicks and draws the hover tips; the other
    /// instance draws the marks and takes none.
    pub hit: bool,
    /// Modifiers a drive script holds before the window reports any.
    pub drive_modifiers: keyboard::Modifiers,
}

/// Interaction state: the separation diamond or a parked ghost pressed.
#[derive(Debug, Default)]
pub struct State {
    sep: Option<SepPress>,
    ghost: Option<GhostPress>,
    /// The held modifiers, once the window has reported them (until then the drive script's).
    modifiers: Option<keyboard::Modifiers>,
}

/// A press on a parked section's ghost: a click selects it, a drag past [`SEP_SLOP`] carries it back.
#[derive(Debug)]
struct GhostPress {
    id: ParkedId,
    at: Point,
    /// Ctrl/Cmd was held at the press: a drag carries a copy.
    copy: bool,
}

/// A press on a separation diamond.
#[derive(Debug)]
struct SepPress {
    stage: usize,
    /// Where it was pressed, in the layer's coordinates.
    at: Point,
    /// The cursor has moved past the slop: the separation is being dragged.
    live: bool,
    /// The joint (the part just aft of it) the separation was last put at.
    last: Option<PartId>,
}

/// A separation drawn on the rocket.
struct Seam {
    stage: usize,
    station: f32,
    /// A warning: no joint found, drawn dashed in `warn`.
    issue: bool,
}

/// Largest outer radius of the airframe, metres.
fn rmax_of(rocket: &Rocket) -> f32 {
    rocket.parts().iter().map(|p| p.kind.fore_diameter().max(p.kind.aft_diameter()) as f32 / 2.0).fold(0.0, f32::max)
}

/// Outer radius of the airframe at station `z`.
fn radius_at_of(rocket: &Rocket, z: f32) -> f32 {
    let stations = rocket.stations();
    rocket.parts().iter().enumerate().find(|(i, _)| z as f64 <= stations[i + 1] + 1e-9).map_or(0.0, |(i, p)| p.kind.radius_at(z as f64 - stations[i]) as f32)
}

/// Screen length of the largest radius at the middle of the rocket, px (the rows beside the body hang from it).
fn body_px_of(rocket: &Rocket, camera: &Camera, size: Size) -> f32 {
    let p = Vec3::new(0.0, 0.0, rocket.length() as f32 / 2.0);
    camera.project(p, size).distance(camera.project(p + camera.right() * rmax_of(rocket).max(0.005), size))
}

/// Screen length of the airframe's outer radius at station `z`, px.
fn radius_px_of(rocket: &Rocket, camera: &Camera, z: f32, size: Size) -> f32 {
    let p = Vec3::new(0.0, 0.0, z);
    camera.project(p, size).distance(camera.project(p + camera.right() * radius_at_of(rocket, z).max(0.005), size))
}

/// Where the stage brackets and the CG / CP glyphs stand, px to the right of the axis.
fn rows_of(rocket: &Rocket, camera: &Camera, size: Size, staged: bool) -> (f32, f32) {
    let body = body_px_of(rocket, camera, size);
    (body + 30.0, body + if staged { 78.0 } else { 40.0 })
}

/// What the CG / CP markers show, for working out where they fall.
#[derive(Debug, Clone, Copy)]
pub struct BalanceMarks {
    pub cg: f64,
    pub cp: f64,
    /// A staged rocket stands the glyphs further from the body, clear of the stage brackets.
    pub staged: bool,
}

/// A marker: where it belongs on screen, and where it is drawn (the same, unless that is outside the viewport).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pin {
    at: Point,
    shown: Point,
}

impl Pin {
    /// Pinned to the viewport's edge: its station is out of sight.
    fn pinned(&self) -> bool {
        self.at.distance(self.shown) > 0.5
    }

    /// The unit vector from the drawn glyph towards where it belongs (the way its arrow points), when pinned.
    fn towards(&self) -> Option<Vector> {
        let d = self.at - self.shown;
        let len = d.x.hypot(d.y);
        (self.pinned() && len > 0.0).then(|| d * (1.0 / len))
    }
}

/// The marker for the point `at` of a viewport of `size`: kept inside the viewport, clear of the toolbar row at the top.
fn pin(size: Size, at: Point) -> Pin {
    let right = (size.width - PIN_EDGE).max(PIN_EDGE);
    let bottom = (size.height - PIN_EDGE).max(PIN_TOP);
    Pin { at, shown: Point::new(at.x.clamp(PIN_EDGE, right), at.y.clamp(PIN_TOP, bottom)) }
}

/// Where the CG and CP glyphs and the margin bracket stand.
#[derive(Debug, Clone, Copy)]
struct Glyphs {
    cg: Pin,
    cp: Pin,
    /// The bracket's x.
    bracket_x: f32,
}

/// The glyphs of stations `cg` and `cp`: `glyph_row` right of the axis, no nearer the left than `floor`, pinned inside the viewport.
fn glyphs(camera: &Camera, size: Size, cg: f64, cp: f64, glyph_row: f32, floor: f32) -> Glyphs {
    let at = |z: f64| {
        let a = camera.project(Vec3::new(0.0, 0.0, z as f32), size);
        pin(size, Point::new((a.x + glyph_row).max(floor), a.y))
    };
    let (cg, cp) = (at(cg), at(cp));
    let bracket_x = (cg.shown.x.max(cp.shown.x) + 22.0).min(size.width - 8.0);
    Glyphs { cg, cp, bracket_x }
}

impl Glyphs {
    /// The screen rectangle of the margin bracket's hover target.
    fn bracket(&self) -> Rectangle {
        let (top, bottom) = (self.cg.shown.y.min(self.cp.shown.y), self.cg.shown.y.max(self.cp.shown.y));
        Rectangle::new(Point::new(self.bracket_x - BRACKET_HIT / 2.0, top - 3.0), Size::new(BRACKET_HIT, bottom - top + 6.0))
    }
}

/// What a hover tip is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hovered {
    Cg,
    Cp,
    Margin,
}

/// What is under `cursor`: a glyph, else the bracket.
fn hovered(g: &Glyphs, cursor: Point) -> Option<Hovered> {
    let near = |p: &Pin| p.shown.distance(cursor) <= GLYPH_R + 4.0;
    if near(&g.cg) {
        Some(Hovered::Cg)
    } else if near(&g.cp) {
        Some(Hovered::Cp)
    } else if g.bracket().contains(cursor) {
        Some(Hovered::Margin)
    } else {
        None
    }
}

/// Whether station `z` is off the rocket.
fn outside(z: f64, length: f64) -> bool {
    z < 0.0 || z > length
}

/// The tip of the CG marker.
fn cg_tip(cg: f64, units: UnitSystem) -> Tip {
    Tip::new("Centre of gravity").row("Station", with_unit(cg, Quantity::Length, units))
}

/// The tip of the CP marker. A CP that is off the rocket is not a position anyone can use: no value, the reason instead.
fn cp_tip(cp: f64, length: f64, units: UnitSystem) -> Tip {
    let tip = Tip::new("Centre of pressure");
    if outside(cp, length) {
        tip.body("Outside the rocket").line("Stability is not valid")
    } else {
        tip.row("Station", with_unit(cp, Quantity::Length, units)).line(format!("At Mach {BALANCE_MACH:.2}"))
    }
}

/// The tip of the margin bracket: the margin and the band it falls in.
fn margin_tip(margin: f64, bands: StabilityBands) -> Tip {
    let band = if margin >= bands.over {
        "Over-stable"
    } else if margin >= bands.stable {
        "Stable"
    } else if margin >= bands.marginal {
        "Marginal"
    } else {
        "Unstable"
    };
    Tip::new("Stability margin").row("Margin", format!("{margin:.2} cal")).line(band)
}

/// Screen rectangles of the CG and CP markers (glyph each, and the margin bracket), as [`Markers`] draws them (px in the
/// viewport), so other overlays can keep their text off them.
pub fn balance_rects(rocket: &Rocket, camera: &Camera, size: Size, marks: &BalanceMarks) -> Vec<Rectangle> {
    let (_, glyph_row) = rows_of(rocket, camera, size, marks.staged);
    let g = glyphs(camera, size, marks.cg, marks.cp, glyph_row, f32::MIN);
    let mut out: Vec<Rectangle> =
        [g.cg, g.cp].iter().map(|p| Rectangle::new(Point::new(p.shown.x - GLYPH_R, p.shown.y - GLYPH_R), Size::new(2.0 * GLYPH_R, 2.0 * GLYPH_R))).collect();
    out.push(g.bracket());
    out
}

impl Markers<'_> {
    /// Outer radius of the airframe at station `z`.
    fn radius_at(&self, z: f32) -> f32 {
        radius_at_of(self.rocket, z)
    }

    fn axis(&self, z: f32, size: Size) -> Point {
        self.camera.project(Vec3::new(0.0, 0.0, z), size)
    }

    /// Screen length of the airframe's outer radius, px.
    fn radius_px(&self, z: f32, size: Size) -> f32 {
        radius_px_of(self.rocket, &self.camera, z, size)
    }

    /// Screen length of the largest radius at the middle of the rocket, px (the rows beside the body hang from it).
    fn body_px(&self, size: Size) -> f32 {
        body_px_of(self.rocket, &self.camera, size)
    }

    /// Nearest eligible joint to the cursor `at` while a separation diamond is pressed: past the slop the drag is live, and
    /// the separation is published each time the nearest joint changes (and once when the drag starts).
    fn drag_separation(&self, press: &mut SepPress, at: Point, size: Size) -> Option<Action<Message>> {
        if !press.live && at.distance(press.at) < SEP_SLOP {
            return Some(Action::capture());
        }
        let nearest = self
            .rocket
            .separation_joints(press.stage)
            .into_iter()
            .min_by(|a, b| self.axis(a.station as f32, size).distance(at).total_cmp(&self.axis(b.station as f32, size).distance(at)))?;
        let first = !press.live;
        press.live = true;
        let aft = nearest.between.1;
        if !first && press.last == Some(aft) {
            return Some(Action::capture());
        }
        press.last = Some(aft);
        Some(Action::publish(Message::SeparationTo(press.stage, Some(aft))).and_capture())
    }

    /// The screen rectangles of the parked ghosts (in the exploded view they are not shown).
    fn ghosts(&self, size: Size) -> Vec<(ParkedId, Rectangle)> {
        if self.inside == InsideView::Exploded {
            return Vec::new();
        }
        self.mesh.parked.iter().map(|b| (b.id, self.exploded_rect(b.min, b.max, Vec3::ZERO, size))).collect()
    }

    /// The parked ghost under `at` (the smallest if several), with a little reach round its outline.
    fn ghost_at(&self, at: Point, size: Size) -> Option<ParkedId> {
        self.ghosts(size)
            .into_iter()
            .filter(|(_, r)| Rectangle::new(Point::new(r.x - 3.0, r.y - 3.0), Size::new(r.width + 6.0, r.height + 6.0)).contains(at))
            .min_by(|a, b| (a.1.width * a.1.height).total_cmp(&(b.1.width * b.1.height)))
            .map(|(id, _)| id)
    }

    fn seams(&self) -> Vec<Seam> {
        if self.stages.len() < 2 || self.explode > 0.01 {
            return Vec::new();
        }
        self.stages
            .iter()
            .filter_map(|s| match (&s.separation, &s.issue) {
                (Some(sep), _) => Some(Seam { stage: s.index, station: sep.station as f32, issue: false }),
                (None, Some(bowshock_model::StageIssue::NoJoint { station, .. })) => Some(Seam { stage: s.index, station: *station as f32, issue: true }),
                _ => None,
            })
            .collect()
    }

    /// Screen rectangle of a part's box moved by `explode`, for picking in the exploded view.
    fn exploded_rect(&self, min: Vec3, max: Vec3, offset: Vec3, size: Size) -> Rectangle {
        let (mut lo, mut hi) = (Point::new(f32::MAX, f32::MAX), Point::new(f32::MIN, f32::MIN));
        for i in 0..8 {
            let c = Vec3::new(if i & 1 == 0 { min.x } else { max.x }, if i & 2 == 0 { min.y } else { max.y }, if i & 4 == 0 { min.z } else { max.z });
            let p = self.camera.project(c + offset * self.explode, size);
            (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(p.x), lo.y.min(p.y), hi.x.max(p.x), hi.y.max(p.y));
        }
        Rectangle::new(lo, Size::new(hi.x - lo.x, hi.y - lo.y))
    }

    fn exploded_pick(&self, at: Point, size: Size) -> Option<PartId> {
        self.mesh
            .parts
            .iter()
            .map(|b| (b.id, self.exploded_rect(b.min, b.max, b.explode, size)))
            .filter(|(_, r)| Rectangle::new(Point::new(r.x - 3.0, r.y - 3.0), Size::new(r.width + 6.0, r.height + 6.0)).contains(at))
            .min_by(|a, b| (a.1.width * a.1.height).total_cmp(&(b.1.width * b.1.height)))
            .map(|(id, _)| id)
    }

    /// Where the stage brackets, CG/CP glyphs and margin bracket stand, px to the right of the axis.
    fn rows(&self, size: Size) -> (f32, f32) {
        rows_of(self.rocket, &self.camera, size, self.stages.len() > 1)
    }

    /// How much of the CG and CP markers shows: they are meaningless looking down the axis (everything stacks at the centre), so
    /// they fade out as the view turns axial, and in the exploded view (the parts leave the stations they stand for) as it opens.
    fn fade(&self) -> f32 {
        let axial = self.camera.back().z.abs();
        (1.0 - ((axial - AXIAL_FADE_FROM) / (AXIAL_FADE_TO - AXIAL_FADE_FROM)).clamp(0.0, 1.0)) * (1.0 - self.explode).clamp(0.0, 1.0)
    }

    /// The right edge of the stage brackets, a staged rocket's glyph column never slides left of: in a tilted view the tail can
    /// sit well to one side of the nose, and the glyphs would run into the brackets.
    fn glyph_floor(&self, size: Size) -> f32 {
        if self.stages.len() > 1 && self.explode < 0.01 {
            let right = self.stages.iter().flat_map(|s| [s.fore_station, s.aft_station]).map(|z| self.axis(z as f32, size).x).fold(f32::MIN, f32::max);
            right + self.rows(size).0 + 24.0 + GLYPH_R
        } else {
            f32::MIN
        }
    }

    /// The glyphs of a station pair as this layer draws them.
    fn glyphs(&self, size: Size, cg: f64, cp: f64) -> Glyphs {
        glyphs(&self.camera, size, cg, cp, self.rows(size).1, self.glyph_floor(size))
    }

    /// The hover tip of the marker or bracket under `cursor`, drawn into `frame`.
    fn hover_tip(&self, frame: &mut Frame, t: &Tokens, cursor: Point) {
        let Some((cg, cp, margin)) = self.balance.filter(|_| self.fade() > 0.5) else {
            return;
        };
        let size = frame.size();
        let g = self.glyphs(size, cg, cp);
        let Some(over) = hovered(&g, cursor) else {
            return;
        };
        let (tip, anchor) = match over {
            Hovered::Cg => (cg_tip(cg, self.units), g.cg.shown),
            Hovered::Cp => (cp_tip(cp, self.rocket.length(), self.units), g.cp.shown),
            Hovered::Margin => (margin_tip(margin, self.rocket.stability_bands()), cursor),
        };
        tip.draw(frame, t, anchor, Rectangle::with_size(size));
    }
}

pub(super) fn margin_color(t: &Tokens, bands: bowshock_model::StabilityBands, margin: f64) -> iced::Color {
    if margin >= bands.stable {
        t.ok
    } else if margin >= bands.marginal {
        t.warn
    } else {
        t.err
    }
}

fn label(frame: &mut Frame, content: String, at: Point, color: iced::Color, align: alignment::Horizontal, valign: alignment::Vertical) {
    frame.fill_text(Text { content, position: at, color, size: TEXT_LABEL.into(), font: MONO, align_x: align.into(), align_y: valign, ..Text::default() });
}

/// The arrow beside a glyph pinned to the viewport's edge, pointing along unit `dir` to where the marker really is.
fn pointer(frame: &mut Frame, c: Point, dir: Vector, color: iced::Color) {
    let perp = Vector::new(-dir.y, dir.x);
    let (tip, base) = (c + dir * (GLYPH_R + ARROW), c + dir * (GLYPH_R + 2.0));
    let head = Path::new(|b| {
        b.move_to(tip);
        b.line_to(base + perp * 3.5);
        b.line_to(base - perp * 3.5);
        b.close();
    });
    frame.fill(&head, color);
}

fn diamond(c: Point, half: f32) -> Path {
    Path::new(|b| {
        b.move_to(Point::new(c.x, c.y - half));
        b.line_to(Point::new(c.x + half, c.y));
        b.line_to(Point::new(c.x, c.y + half));
        b.line_to(Point::new(c.x - half, c.y));
        b.close();
    })
}

impl canvas::Program<Message> for Markers<'_> {
    type State = State;

    fn update(&self, state: &mut State, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        if !self.hit || !self.interactive {
            state.sep = None;
            state.ghost = None;
            return None;
        }
        let size = bounds.size();
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                state.modifiers = Some(*modifiers);
                None
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let id = self.ghost_at(cursor.position_in(bounds)?, size)?;
                Some(Action::publish(Message::SelectParked(id)).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let at = cursor.position_in(bounds)?;
                if let Some(id) = self.ghost_at(at, size) {
                    state.ghost = Some(GhostPress { id, at, copy: state.modifiers.unwrap_or(self.drive_modifiers).command() });
                    return Some(Action::capture());
                }
                if let Some(seam) = self.seams().into_iter().find(|s| !s.issue && self.axis(s.station, size).distance(at) <= HIT) {
                    // A plain click selects; a drag past the slop slides the separation along its joints.
                    let joint = self.stages.iter().find(|s| s.index == seam.stage).and_then(|s| s.separation).map(|s| s.joint_between.1);
                    state.sep = Some(SepPress { stage: seam.stage, at, live: false, last: joint });
                    return Some(Action::publish(Message::SelectSeparation(seam.stage)).and_capture());
                }
                if self.inside == InsideView::Exploded && self.explode > 0.5 {
                    return Some(Action::publish(Message::SelectPart(self.exploded_pick(at, size))).and_capture());
                }
                None
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if let Some(press) = &state.ghost {
                    let at = Point::new(position.x - bounds.x, position.y - bounds.y);
                    if at.distance(press.at) < SEP_SLOP {
                        return Some(Action::capture());
                    }
                    let (id, copy) = (press.id, press.copy);
                    state.ghost = None;
                    return Some(Action::publish(if copy { Message::GrabParkedCopy(id) } else { Message::GrabParked(id) }).and_capture());
                }
                let press = state.sep.as_mut()?;
                let at = Point::new(position.x - bounds.x, position.y - bounds.y);
                self.drag_separation(press, at, size)
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.ghost.is_some() => {
                let press = state.ghost.take()?;
                Some(Action::publish(Message::SelectParked(press.id)).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => match state.sep.take() {
                Some(press) if press.live => Some(Action::publish(Message::SeparationEnd(true)).and_capture()),
                Some(_) => Some(Action::capture()),
                None => None,
            },
            Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Named(keyboard::key::Named::Escape), .. }) => match state.sep.take() {
                Some(press) if press.live => Some(Action::publish(Message::SeparationEnd(false)).and_capture()),
                _ => None,
            },
            _ => None,
        }
    }

    fn mouse_interaction(&self, state: &State, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if !self.hit || !self.interactive {
            return mouse::Interaction::None;
        }
        if state.sep.as_ref().is_some_and(|p| p.live) {
            return mouse::Interaction::Grabbing;
        }
        let Some(at) = cursor.position_in(bounds) else {
            return mouse::Interaction::None;
        };
        let size = bounds.size();
        if state.ghost.is_some() || self.ghost_at(at, size).is_some() {
            return mouse::Interaction::Grab;
        }
        if self.seams().iter().any(|s| !s.issue && self.axis(s.station, size).distance(at) <= HIT) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(&self, _: &State, renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let size = bounds.size();
        let mut frame = Frame::new(renderer, size);
        if self.mesh.is_empty() {
            return vec![frame.into_geometry()];
        }
        let local = Rectangle::with_size(size);
        let over = self.cursor.map(|c| Point::new(c.x - bounds.x, c.y - bounds.y)).filter(|c| self.interactive && local.contains(*c));
        if !self.hit {
            self.draw_ghosts(&mut frame, t, over.and_then(|at| self.ghost_at(at, size)), size);
        }
        if self.hit {
            // The top layer draws only the hover tips, above everything else. The cursor is the app's (window coordinates), as
            // the manipulation overlay reads it.
            let local = Rectangle::with_size(size);
            let at = self.cursor.map(|c| Point::new(c.x - bounds.x, c.y - bounds.y)).filter(|c| self.interactive && local.contains(*c));
            if let Some(at) = at {
                self.hover_tip(&mut frame, t, at);
            }
            return vec![frame.into_geometry()];
        }
        let dotted =
            |color: iced::Color| Stroke { line_dash: LineDash { segments: &[2.0, 3.0], offset: 0 }, ..Stroke::default().with_color(color).with_width(1.0) };
        let dashed =
            |color: iced::Color| Stroke { line_dash: LineDash { segments: &[5.0, 3.0], offset: 0 }, ..Stroke::default().with_color(color).with_width(1.0) };
        let (stage_row, _) = self.rows(size);
        let body = self.body_px(size);

        // Exploded view: dashed leaders from each internal part back to its station.
        if self.explode > 0.01 {
            for l in &self.mesh.leaders {
                let a = self.camera.project(l.origin + Vec3::new(0.0, 0.0, l.offset.z * self.explode), size);
                let b = self.camera.project(l.origin + l.offset * self.explode + self.camera.right() * l.radius, size);
                frame.stroke(&Path::line(a, b), dotted(t.ink_faint.scale_alpha(self.explode)));
            }
        }

        // Separation seams, diamonds and stage brackets.
        for seam in self.seams() {
            let selected = self.selection == Selection::Separation(seam.stage);
            let color = if seam.issue { t.warn } else { t.accent };
            let r = self.radius_at(seam.station);
            let back = self.camera.back();
            let ring: Vec<(Point, bool)> = (0..=48)
                .map(|i| {
                    let a = TAU * i as f32 / 48.0;
                    let (s, c) = a.sin_cos();
                    (self.camera.project(Vec3::new(r * c, r * s, seam.station), size), Vec3::new(c, s, 0.0).dot(back) > -0.02)
                })
                .collect();
            let arc = Path::new(|b| {
                let mut pen = false;
                for &(p, visible) in &ring {
                    match (visible, pen) {
                        (true, false) => {
                            b.move_to(p);
                            pen = true;
                        }
                        (true, true) => b.line_to(p),
                        (false, _) => pen = false,
                    }
                }
            });
            frame.stroke(&arc, if seam.issue { dashed(color) } else { Stroke::default().with_color(color).with_width(1.0) });
            let c = self.axis(seam.station, size);
            let tag_color = if selected || seam.issue { color } else { t.ink_muted };
            let station = bare(f64::from(seam.station), Quantity::Length, self.units);
            let words = if seam.issue { format!("NO JOINT · {station}") } else { format!("SEPARATION · {station}") };
            // To the left of the body on a plate of the ground, so the text stays clear of the stage brackets and balance marks.
            let w = words.chars().count() as f32 * TEXT_LABEL * 0.62 + 8.0;
            let at = Point::new(c.x - body - 14.0, c.y);
            frame.fill_rectangle(Point::new(at.x - w, at.y - TEXT_LABEL / 2.0 - 3.0), Size::new(w + 4.0, TEXT_LABEL + 6.0), t.bg_000.scale_alpha(0.82));
            label(&mut frame, words, at, tag_color, alignment::Horizontal::Right, alignment::Vertical::Center);
            if !seam.issue {
                if self.dragging == Some(seam.stage) {
                    // Every joint the separation can move to, as a hollow diamond.
                    for joint in self.rocket.separation_joints(seam.stage) {
                        let at = self.axis(joint.station as f32, size);
                        frame.fill(&diamond(at, DIAMOND * 0.8), t.bg_000);
                        frame.stroke(&diamond(at, DIAMOND * 0.8), Stroke::default().with_color(t.accent).with_width(1.0));
                    }
                }
                let d = diamond(c, DIAMOND);
                frame.fill(&d, if selected { t.accent } else { t.bg_000 });
                frame.stroke(&d, Stroke::default().with_color(t.accent).with_width(1.5));
            }
        }
        if self.stages.len() > 1 && self.explode < 0.01 {
            let named: Vec<(f32, f32, String)> = self
                .stages
                .iter()
                .map(|s| {
                    let motors: Vec<&str> = self.motors.iter().filter(|(i, _)| *i == s.index).map(|(_, m)| m.as_str()).collect();
                    let mut name = format!("STAGE {}", s.index);
                    if s.index == self.stages.len() {
                        name.push_str(" · SUSTAINER");
                    }
                    if !motors.is_empty() {
                        name.push_str(&format!(" · {}", motors.join(" + ")));
                    }
                    (s.fore_station as f32, s.aft_station as f32, name)
                })
                .collect();
            // Beside the rocket while the view shows its length (each stage's span must hold its label); turned towards the axis the
            // spans shrink, so the strip is pinned to the right edge at a fixed size, nose end at the top.
            let label_w = |name: &str| name.chars().count() as f32 * TEXT_LABEL * 0.62 + STAGE_PAD;
            let label_h = TEXT_LABEL + 2.0 * STAGE_PAD;
            let spans: Vec<(f32, f32)> = named.iter().map(|(fore, aft, _)| (self.axis(*fore, size).y, self.axis(*aft, size).y)).collect();
            let tracked = named.iter().zip(&spans).all(|(_, (y0, y1))| y1 - y0 >= label_h);
            // The line stands right of the rightmost end of the rocket: in a tilted view the tail can sit well to one side of the
            // nose, and a line hung from the nose would run through the body.
            let right = self.stages.iter().flat_map(|s| [s.fore_station, s.aft_station]).map(|z| self.axis(z as f32, size).x).fold(f32::MIN, f32::max);
            let widest = named.iter().map(|(_, _, name)| label_w(name)).fold(0.0, f32::max);
            let (spans, x) = if tracked {
                (spans, right + stage_row)
            } else {
                let total = label_h * named.len() as f32;
                let mut y = (size.height - total) / 2.0;
                let mut order: Vec<usize> = (0..named.len()).collect();
                order.sort_by(|a, b| named[*a].0.total_cmp(&named[*b].0));
                let mut fixed = vec![(0.0, 0.0); named.len()];
                for i in order {
                    fixed[i] = (y, y + label_h);
                    y += label_h;
                }
                (fixed, size.width - STAGE_STRIP_EDGE - widest)
            };
            if !tracked {
                // The pinned strip can lie over the rocket: a plate of the ground keeps it readable.
                let (top, bottom) = spans.iter().fold((f32::MAX, f32::MIN), |(l, r), (y0, y1)| (l.min(*y0), r.max(*y1)));
                frame.fill_rectangle(Point::new(x - 9.0, top - 6.0), Size::new(widest + 22.0, bottom - top + 12.0), t.bg_000.scale_alpha(0.82));
            }
            for ((_, _, name), (y0, y1)) in named.into_iter().zip(spans) {
                let bracket = Path::new(|b| {
                    b.move_to(Point::new(x - 5.0, y0 + 1.0));
                    b.line_to(Point::new(x, y0 + 1.0));
                    b.line_to(Point::new(x, y1 - 1.0));
                    b.line_to(Point::new(x - 5.0, y1 - 1.0));
                });
                frame.stroke(&bracket, Stroke::default().with_color(t.ink_faint).with_width(1.0));
                label(&mut frame, name, Point::new(x + 7.0, (y0 + y1) / 2.0), t.ink_muted, alignment::Horizontal::Left, alignment::Vertical::Center);
            }
        }

        // CG and CP: a glyph each right of the body on a thin stem, and the margin bracket between them. No numbers: they come up
        // on hover (`hover_tip`). A glyph whose station is out of the viewport is pinned to its edge with an arrow towards it.
        let fade = self.fade();
        if let Some((cg, cp, margin)) = self.balance.filter(|_| fade > 0.02) {
            let g = self.glyphs(size, cg, cp);
            if let Some((gcg, gcp)) = self.ghost {
                for (z, now, color, cp) in [(gcg, cg, t.cg, false), (gcp, cp, t.cp, true)] {
                    if (z - now).abs() < 1e-9 {
                        continue;
                    }
                    let (from, to) = (self.axis(z as f32, size), self.axis(now as f32, size));
                    let faint = color.scale_alpha(0.45 * fade);
                    let (_, glyph_row) = self.rows(size);
                    let floor = self.glyph_floor(size);
                    let g0 = pin(size, Point::new((from.x + glyph_row).max(floor), from.y)).shown;
                    let g1 = pin(size, Point::new((to.x + glyph_row).max(floor), to.y)).shown;
                    let r = self.radius_px(z as f32, size).max(body * 0.2);
                    let thin = Stroke::default().with_color(faint).with_width(1.0);
                    frame.stroke(&Path::line(Point::new(from.x + r, from.y), Point::new(g0.x - GLYPH_R, g0.y)), thin);
                    // From where it was to where it would be.
                    let lead = GLYPH_R.copysign(g1.y - g0.y);
                    frame.stroke(&Path::line(Point::new(g0.x, g0.y + lead), Point::new(g1.x, g1.y - lead)), thin);
                    if cp {
                        cp_glyph(&mut frame, g0, faint, t.bg_000.scale_alpha(fade));
                    } else {
                        cg_glyph(&mut frame, g0, faint, t.bg_000.scale_alpha(fade));
                    }
                }
            }
            for (z, mark, color, is_cp) in [(cg as f32, g.cg, t.cg.scale_alpha(fade), false), (cp as f32, g.cp, t.cp.scale_alpha(fade), true)] {
                // The stem from the body to the glyph, and a glyph.
                if !mark.pinned() {
                    let from = Point::new(self.axis(z, size).x + self.radius_px(z, size).max(body * 0.2), mark.at.y);
                    frame.stroke(&Path::line(from, Point::new(mark.shown.x - GLYPH_R, mark.shown.y)), dotted(color.scale_alpha(0.7)));
                }
                if is_cp {
                    cp_glyph(&mut frame, mark.shown, color, t.bg_000.scale_alpha(fade));
                } else {
                    cg_glyph(&mut frame, mark.shown, color, t.bg_000.scale_alpha(fade));
                }
                if let Some(dir) = mark.towards() {
                    pointer(&mut frame, mark.shown, dir, color);
                }
            }
            let color = margin_color(t, self.rocket.stability_bands(), margin).scale_alpha(fade);
            let x = g.bracket_x;
            let bracket = Path::new(|p| {
                p.move_to(Point::new(x - 5.0, g.cg.shown.y));
                p.line_to(Point::new(x, g.cg.shown.y));
                p.line_to(Point::new(x, g.cp.shown.y));
                p.line_to(Point::new(x - 5.0, g.cp.shown.y));
            });
            frame.stroke(&bracket, Stroke::default().with_color(color).with_width(1.5));
        }
        vec![frame.into_geometry()]
    }
}

impl Markers<'_> {
    /// The parked ghosts' frames and names: a dashed outline round each, the name above it; accent while hovered or selected.
    fn draw_ghosts(&self, frame: &mut Frame, t: &Tokens, hovered: Option<ParkedId>, size: Size) {
        for (id, r) in self.ghosts(size) {
            let lit = hovered == Some(id) || self.selection == Selection::Parked(id);
            let color = if lit { t.accent } else { t.ink_faint };
            let outline = Stroke {
                line_dash: LineDash { segments: &[4.0, 3.0], offset: 0 },
                ..Stroke::default().with_color(color).with_width(if lit { 1.5 } else { 1.0 })
            };
            let pad = 3.0;
            frame.stroke_rectangle(Point::new(r.x - pad, r.y - pad), Size::new(r.width + 2.0 * pad, r.height + 2.0 * pad), outline);
            let Some(parked) = self.rocket.parked_section(id) else { continue };
            let words = format!("PARKED · {}", parked.name().to_uppercase());
            label(
                frame,
                words,
                Point::new(r.x + r.width / 2.0, r.y - pad - 4.0),
                if lit { t.accent } else { t.ink_muted },
                alignment::Horizontal::Center,
                alignment::Vertical::Bottom,
            );
        }
    }
}

/// The bottom-centre key-hint bar: pairs of `(key, what it does)`, a key drawn as a framed mono keycap; an empty key is plain
/// text (`Drag tip`).
pub fn hints<'a, M: 'a>(pairs: &[(&'static str, &'static str)]) -> Element<'a, M> {
    let mut items: Vec<Element<'a, M>> = Vec::new();
    for &(key, what) in pairs {
        let mut part: Vec<Element<'a, M>> = Vec::new();
        if !key.is_empty() {
            part.push(container(text(key).font(MONO).size(TEXT_LABEL - 1.0)).padding([0.0, 4.0]).style(theme::keycap).boxed());
        }
        part.push(text(what).size(TEXT_LABEL + 1.0).boxed());
        items.push(row(part).spacing(SPACE_1).align_y(iced::Center).boxed());
    }
    container(row(items).spacing(SPACE_3).align_y(iced::Center)).padding([SPACE_1 + 2.0, SPACE_3]).style(theme::overlay).boxed()
}

/// Width the scale bar takes at the bottom right, px (see `sheet`).
const SCALE_W: f32 = 120.0;

/// The pairs of `pairs` that fit in `room` px: the first always, then each next while the bar stays within `room`. The widths are
/// estimates from the glyph counts (keycap `TEXT_LABEL - 1` mono, words `TEXT_LABEL + 1` sans), the paddings and the gaps.
fn fit_hints(pairs: &[(&'static str, &'static str)], room: f32) -> usize {
    let pair = |(key, what): &(&str, &str)| {
        let cap = if key.is_empty() { 0.0 } else { key.chars().count() as f32 * (TEXT_LABEL - 1.0) * 0.6 + 10.0 + SPACE_1 };
        cap + what.chars().count() as f32 * (TEXT_LABEL + 1.0) * 0.52
    };
    let mut width = 2.0 * SPACE_3;
    let mut count = 0;
    for p in pairs {
        width += pair(p) + if count > 0 { SPACE_3 } else { 0.0 };
        if count > 0 && width > room {
            break;
        }
        count += 1;
    }
    count
}

/// The bottom row, `space-4` from the edges: key hints in the middle and room at the right for the scale bar. Hint pairs that do not
/// fit are left off (the last ones, `Esc cancel` before the main verb).
pub fn hints_bar<'a, M: 'a>(pairs: Vec<(&'static str, &'static str)>) -> Element<'a, M> {
    if pairs.is_empty() {
        return Space::new().boxed();
    }
    responsive(move |size| {
        let room = size.width - 2.0 * SPACE_4 - SCALE_W - 2.0 * SPACE_3;
        let items: Vec<Element<'a, M>> = vec![
            Space::new().width(Fill).boxed(),
            hints(&pairs[..fit_hints(&pairs, room)]),
            Space::new().width(Fill).boxed(),
            Space::new().width(SCALE_W).boxed(),
        ];
        container(row(items).align_y(alignment::Vertical::Bottom)).width(Fill).height(Fill).padding(SPACE_4).align_y(alignment::Vertical::Bottom).boxed()
    })
    .boxed()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size { width: 400.0, height: 300.0 };

    #[test]
    fn a_marker_inside_the_viewport_stays_where_it_is() {
        let p = pin(SIZE, Point::new(200.0, 150.0));
        assert_eq!(p.shown, p.at);
        assert!(!p.pinned() && p.towards().is_none());
    }

    #[test]
    fn a_marker_out_of_the_viewport_is_pinned_to_its_edge_with_an_arrow_towards_it() {
        // Far above (an unstable rocket's CP is metres up the page) and far to the right.
        let above = pin(SIZE, Point::new(200.0, -900.0));
        assert_eq!((above.shown.x, above.shown.y), (200.0, PIN_TOP));
        let dir = above.towards().expect("pinned");
        assert!(dir.y < -0.99 && dir.x.abs() < 0.01, "points up: {dir:?}");
        let corner = pin(SIZE, Point::new(5000.0, 5000.0));
        assert_eq!((corner.shown.x, corner.shown.y), (SIZE.width - PIN_EDGE, SIZE.height - PIN_EDGE));
        assert!(corner.towards().is_some_and(|d| d.x > 0.0 && d.y > 0.0));
    }

    #[test]
    fn a_tiny_viewport_never_inverts_the_pin_area() {
        let p = pin(Size::new(10.0, 10.0), Point::new(-50.0, -50.0));
        assert!(p.shown.x.is_finite() && p.shown.y.is_finite());
    }

    #[test]
    fn a_station_off_the_rocket_is_outside() {
        assert!(outside(-0.646, 1.142) && outside(1.2, 1.142));
        assert!(!outside(0.0, 1.142) && !outside(0.7, 1.142) && !outside(1.142, 1.142));
    }

    #[test]
    fn the_cursor_picks_the_glyph_before_the_bracket() {
        let g = glyphs(&Camera::default(), SIZE, 0.0, 0.0, 40.0, f32::MIN);
        assert_eq!(hovered(&g, g.cg.shown), Some(Hovered::Cg));
        assert_eq!(hovered(&g, Point::new(g.bracket_x, g.cg.shown.y)), Some(Hovered::Margin));
        assert_eq!(hovered(&g, Point::new(0.0, 0.0)), None);
    }
}
