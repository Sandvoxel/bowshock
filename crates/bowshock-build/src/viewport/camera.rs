//! Camera animation, part focus and the exploded-view animation.

use std::f32::consts::FRAC_PI_2;
use std::time::{Duration, Instant};

use bowshock_model::{InternalKind, PartId, PartRef};
use glam::Vec3;
use iced::Vector;

use super::{Message, Projection, View};
use bowshock_app_core::render::scene::InsideView;
use bowshock_app_core::{Ctx, Selection};
use bowshock_ui::camera::Camera;

const SNAP_TIME: Duration = Duration::from_millis(320);
/// How much of the orthographic blend one orbit step takes away, so a drag off a face view eases into perspective.
const ORBIT_TO_PERSPECTIVE: f32 = 0.2;
/// The focus move and the exploded view animate over this long.
const FOCUS_TIME: Duration = Duration::from_millis(250);
/// Fraction of the viewport kept clear on each side of a focused part (the part fills about the middle half).
const FOCUS_MARGIN: f32 = 0.25;
/// The most a focus zooms in, relative to fitting the whole rocket.
const FOCUS_MAX_ZOOM: f32 = 2.0;

pub(super) struct Anim {
    from: Camera,
    to: Camera,
    start: Instant,
    duration: Duration,
}

/// The camera, projection and view mode to go back to when a focus ends.
pub(super) struct Focus {
    camera: Camera,
    profile: bool,
    projection: Projection,
    inside: InsideView,
    /// The tag on the toolbar: `ORTHO · SIDE · FIN SET A`.
    pub(super) tag: String,
}

impl View {
    /// Shows the shell as `view`, animating the exploded view in or out.
    pub(super) fn set_inside(&mut self, view: InsideView, animate: bool) {
        self.inside = view;
        let to = if view == InsideView::Exploded { 1.0 } else { 0.0 };
        if animate {
            self.explode_anim = Some((self.explode, to, Instant::now()));
        } else {
            self.explode = to;
            self.explode_anim = None;
        }
    }

    /// Focuses a part: square-on (side-on, aft-on for rings and bulkheads) in an orthographic view that fills the viewport with it, and
    /// selects it. An internal part also opens the shell (Cutaway, X-ray when aft-on). Focusing another part does not stack.
    pub(super) fn focus_part(&mut self, id: PartId, ctx: &mut Ctx) {
        let Some(bounds) = self.mesh.part_bounds(id).copied() else {
            return;
        };
        let rocket = ctx.doc.rocket();
        let part = rocket.kind_of(id);
        let aft_on = matches!(
            part,
            Some(PartRef::Internal(p)) if matches!(p.kind, InternalKind::Bulkhead(_))
        );
        let internal = matches!(part, Some(PartRef::Internal(_)));
        let mut tag = format!("ORTHO · {} · {}", if aft_on { "AFT" } else { "SIDE" }, part.map_or_else(String::new, |p| p.name()).to_uppercase());
        if let (Some(PartRef::Radial(r)), Some((rid, i))) = (part, ctx.symmetry.instance) {
            if r.count > 1 && rid == id {
                tag.push(' ');
                tag.push((b'A' + (i % 26) as u8) as char);
            }
        }
        if self.focus.is_none() {
            self.focus = Some(Focus { camera: self.goal(), profile: self.profile, projection: self.projection, inside: self.inside, tag: String::new() });
        }
        if let Some(f) = self.focus.as_mut() {
            f.tag = tag;
        }
        if internal {
            match (self.inside, aft_on) {
                (_, true) => self.set_inside(InsideView::XRay, ctx.env.animate),
                (InsideView::Solid, false) => self.set_inside(InsideView::Cutaway, ctx.env.animate),
                _ => {}
            }
        }
        let mut to = self.goal();
        (to.yaw, to.pitch, to.roll) = if aft_on { (0.0, -FRAC_PI_2, 0.0) } else { (-FRAC_PI_2, 0.0, 0.0) };
        to.ortho_blend = 1.0;
        // Leave room around the part so its neighbours stay in view, and never zoom in more than `FOCUS_MAX_ZOOM`× the
        // whole-rocket fit: a small part (a rail button, a ring) would otherwise fill the screen with no context.
        to.fit_in(bounds.min, bounds.max, self.size, Vector::new(self.size.width * FOCUS_MARGIN, self.size.height * FOCUS_MARGIN));
        if !self.mesh.is_empty() {
            let mut whole = to;
            whole.fit(self.mesh.min, self.mesh.max, self.size);
            to.scale = to.scale.min(whole.scale * FOCUS_MAX_ZOOM);
        }
        self.animate_for(to, FOCUS_TIME, ctx.env.animate);
        ctx.selection = Selection::Part(id);
    }

    /// Back to where the camera, projection and view mode were before the focus.
    pub(super) fn exit_focus(&mut self, animate: bool) {
        let Some(f) = self.focus.take() else {
            return;
        };
        self.profile = f.profile;
        self.projection = f.projection;
        if self.inside != f.inside {
            self.set_inside(f.inside, animate);
        }
        self.animate_for(f.camera, FOCUS_TIME, animate);
    }

    pub(super) fn camera_update(&mut self, message: Message, animate: bool) {
        match message {
            // An empty rocket has nothing to turn round: the camera stays put so the empty-state view keeps its framing.
            Message::Orbit(delta) if !self.profile && !self.mesh.is_empty() => {
                self.anim = None;
                self.camera.orbit(delta);
                // Turning away from a face view eases back into perspective (a focus stays orthographic until `Esc`).
                if self.focus.is_none() {
                    self.camera.ortho_blend = (self.camera.ortho_blend - ORBIT_TO_PERSPECTIVE).max(0.0);
                }
            }
            Message::Orbit(_) => {}
            Message::RollBy(delta) if !self.profile && !self.mesh.is_empty() => {
                self.anim = None;
                self.camera.roll_by(delta);
            }
            Message::RollBy(_) => {}
            Message::Pan(delta) => {
                self.navigated = true;
                self.settle();
                self.camera.pan(delta);
            }
            Message::Travel(along) => {
                self.navigated = true;
                self.settle();
                // Stations run along world +Z (see `Camera::axis_stations`).
                self.camera.target.z += along;
            }
            Message::Zoom { factor, offset } => {
                self.navigated = true;
                self.settle();
                self.camera.zoom(factor, offset);
            }
            Message::Fit(size) => {
                (self.size, self.sized) = (size, true);
                (self.navigated, self.stray) = (false, false);
                // Nothing to frame: keep the camera.
                if !self.mesh.is_empty() {
                    let mut to = self.goal();
                    to.fit(self.mesh.min, self.mesh.max, size);
                    self.animate(to, animate);
                }
            }
            Message::Resized(bounds) => {
                let changed = bounds.size() != self.size;
                (self.size, self.origin) = (bounds.size(), bounds.position());
                // The first report is the initial fit; until the camera is moved by hand, a new size (the panes settling, a window or
                // pane resize) frames the rocket again, so the upright rocket keeps filling the height.
                if !self.sized || (changed && !self.navigated) {
                    self.fit(false);
                }
            }
            Message::Capture(capture) => self.capture = capture,
            Message::Snap(dir) if !self.profile => {
                let mut to = self.goal();
                (to.yaw, to.pitch) = to.facing(dir.as_vec3());
                // A face is seen square-on, so orthographic like a drawing view; an edge or corner keeps perspective.
                let face = dir.abs().element_sum() == 1;
                to.ortho_blend = if face { 1.0 } else { 0.0 };
                self.animate(to, animate);
            }
            Message::Snap(_) => {}
            Message::Home => {
                let to = home(self.goal());
                self.animate(to, animate);
            }
            Message::Roll(dir) if !self.profile => {
                let mut to = self.goal();
                to.roll += f32::from(dir) * FRAC_PI_2;
                self.animate(to, animate);
            }
            Message::Roll(_) => {}
            Message::Tick(now) => {
                if let Some(anim) = &self.anim {
                    let t = (now.saturating_duration_since(anim.start).as_secs_f32() / anim.duration.as_secs_f32()).min(1.0);
                    self.camera = anim.from.lerp(&anim.to, ease(t));
                    if t >= 1.0 {
                        self.anim = None;
                    }
                }
                if let Some((from, to, start)) = self.explode_anim {
                    let t = (now.saturating_duration_since(start).as_secs_f32() / FOCUS_TIME.as_secs_f32()).min(1.0);
                    self.explode = from + (to - from) * ease(t);
                    if t >= 1.0 {
                        self.explode_anim = None;
                    }
                }
            }
            _ => {}
        }
    }

    /// Locks the camera side-on and orthographic (Profile) or unlocks it into the perspective home view (3D).
    pub fn set_profile(&mut self, profile: bool, animate: bool) {
        self.profile = profile;
        let mut to = self.goal();
        if profile {
            (to.yaw, to.pitch, to.roll) = (-FRAC_PI_2, 0.0, 0.0);
            to.ortho_blend = 1.0;
        } else {
            to = home(to);
        }
        self.animate(to, animate);
    }

    /// Advances the camera and exploded-view animations.
    pub fn tick(&mut self, now: Instant) {
        self.camera_update(Message::Tick(now), true);
    }

    /// Whether a camera or exploded-view animation is running (and so wants frame ticks).
    pub fn animating(&self) -> bool {
        self.anim.is_some() || self.explode_anim.is_some()
    }

    /// Where the camera is heading: the end of the running animation, or the camera itself.
    pub(super) fn goal(&self) -> Camera {
        self.anim.as_ref().map_or(self.camera, |a| a.to)
    }

    /// Moves the camera (and any animation in flight) `dz` along the rocket's axis. Undo and redo of a fore-end length drag
    /// use it to keep the part's aft end still on screen.
    pub fn shift_axis(&mut self, dz: f32) {
        if dz != 0.0 {
            self.camera.target.z += dz;
            if let Some(anim) = self.anim.as_mut() {
                anim.from.target.z += dz;
                anim.to.target.z += dz;
            }
        }
    }

    /// Ends any animation at its goal (so a pan or zoom during a snap does not get overwritten).
    pub(super) fn settle(&mut self) {
        if let Some(anim) = self.anim.take() {
            self.camera = anim.to;
        }
    }

    pub(super) fn animate(&mut self, to: Camera, animate: bool) {
        self.animate_for(to, SNAP_TIME, animate);
    }

    pub(super) fn animate_for(&mut self, to: Camera, duration: Duration, animate: bool) {
        if animate {
            self.anim = Some(Anim { from: self.camera, to, start: Instant::now(), duration });
        } else {
            self.anim = None;
            self.camera = to;
        }
    }
}

/// The home view: three-quarter from above, forward and the left side, like Fusion's home, in perspective.
pub(super) fn home(camera: Camera) -> Camera {
    let (yaw, pitch) = camera.facing(Vec3::new(-1.0, 0.55, -0.3));
    Camera { yaw, pitch, roll: 0.0, ortho_blend: 0.0, ..camera }
}

fn ease(t: f32) -> f32 {
    // Cubic ease-in-out.
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}
