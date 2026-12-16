//! The viewport's drawn overlays and HUD panels: [`Markers`] is the canvas of CG/CP markers, margin bracket, stage seams and exploded
//! leaders; [`hints_bar`] is the bottom-centre key-hint panel.

mod draw;
#[cfg(test)]
mod tests;

use bowshock_model::{ParkedId, PartId, Rocket, StabilityBands, Stage};
use glam::Vec3;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry};
use iced::widget::{container, responsive, row, text, Space};
use iced::{alignment, keyboard, mouse, Element, Fill, Point, Rectangle, Renderer, Size, Theme, Vector, Widget};

use super::{Camera, InsideView, Message};
use bowshock_app_core::physics::BALANCE_MACH;
use bowshock_app_core::render::mesh::{Mesh, ParkedBox};
use bowshock_app_core::Selection;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{Tokens, SPACE_1, SPACE_3, SPACE_4, TEXT_LABEL};
use bowshock_ui::units::{with_unit, Quantity, UnitSystem};
use bowshock_ui::widgets::marks;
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

/// The parked ghost under `at` (px in the viewport): the one whose screen box, with a little reach, holds it; the smallest if several.
pub(super) fn ghost_under(boxes: &[ParkedBox], camera: &Camera, size: Size, at: Point) -> Option<ParkedId> {
    boxes
        .iter()
        .map(|b| {
            let (mut lo, mut hi) = (Point::new(f32::MAX, f32::MAX), Point::new(f32::MIN, f32::MIN));
            for i in 0..8 {
                let c = Vec3::new(
                    if i & 1 == 0 { b.min.x } else { b.max.x },
                    if i & 2 == 0 { b.min.y } else { b.max.y },
                    if i & 4 == 0 { b.min.z } else { b.max.z },
                );
                let p = camera.project(c, size);
                (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(p.x), lo.y.min(p.y), hi.x.max(p.x), hi.y.max(p.y));
            }
            (b.id, Rectangle::new(Point::new(lo.x - 3.0, lo.y - 3.0), Size::new(hi.x - lo.x + 6.0, hi.y - lo.y + 6.0)))
        })
        .filter(|(_, r)| r.contains(at))
        .min_by(|a, b| (a.1.width * a.1.height).total_cmp(&(b.1.width * b.1.height)))
        .map(|(id, _)| id)
}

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

    /// The parked ghost under `at` (in the exploded view they are not shown).
    fn ghost_at(&self, at: Point, size: Size) -> Option<ParkedId> {
        (self.inside != InsideView::Exploded).then(|| ghost_under(&self.mesh.parked, &self.camera, size, at)).flatten()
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

    /// How much of the CG and CP markers shows: they fade out as the view turns axial or as the exploded view opens.
    fn fade(&self) -> f32 {
        let axial = self.camera.back().z.abs();
        (1.0 - ((axial - AXIAL_FADE_FROM) / (AXIAL_FADE_TO - AXIAL_FADE_FROM)).clamp(0.0, 1.0)) * (1.0 - self.explode).clamp(0.0, 1.0)
    }

    /// The right edge of the stage brackets, a staged rocket's glyph column never slides left of.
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
        if self.hit {
            // The top layer draws only the hover tips, above everything else.
            let local = Rectangle::with_size(size);
            let at = self.cursor.map(|c| Point::new(c.x - bounds.x, c.y - bounds.y)).filter(|c| self.interactive && local.contains(*c));
            if let Some(at) = at {
                self.hover_tip(&mut frame, t, at);
            }
            return vec![frame.into_geometry()];
        }
        self.draw_overlay(&mut frame, t, size);
        vec![frame.into_geometry()]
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

/// The pairs of `pairs` that fit in `room` px: the first always, then each next while the bar stays within `room`.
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
