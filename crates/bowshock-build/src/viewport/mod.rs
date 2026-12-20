//! The 3D viewport: drawing-sheet ground, shaded model, ViewCube, toolbar and drawn overlays (markers, staging, key hints).
//! [`View`] is its state and [`Message`] its messages; the app calls [`View::update`], [`View::view`] and [`View::sync`].

pub mod assembly;
mod camera;
mod carry;
mod cube;
mod empty;
pub mod handles;
mod internal;
mod labels;
pub mod manipulate;
mod markers;
mod mesh;
pub(crate) use mesh::bay_origin;
mod message;
pub mod pick;
pub mod pods;
mod sheet;
mod snap;
pub mod surface;
#[cfg(test)]
mod tests;
mod toolbar;
mod view;

use std::sync::Arc;
use std::time::{Duration, Instant};

use bowshock_model::{Dim, PartId};
use glam::Vec3;
use iced::{keyboard, Point, Size, Task};

use crate::build::{BuildCtx, BuildRef};
use crate::drag;
use crate::viewport::manipulate::Hover;
use crate::viewport::pick::Pick;
use bowshock_app_core::render::mesh::{Cut, Marks, Mesh};
use bowshock_app_core::render::scene::InsideView;
use bowshock_app_core::{Action, Ctx, Request, Selection};
pub use bowshock_ui::camera::Camera;
use bowshock_ui::tokens::{CONTROL_H, SPACE_2, SPACE_4};
use camera::{home, Anim, Focus};
use mesh::MeshKey;

/// Logical size of the ViewCube canvas.
pub const CUBE_SIZE: f32 = 112.0;
/// Distance from the viewport's top edge to the ViewCube: under the toolbar row, so the row can run the width of the viewport.
pub const CUBE_TOP: f32 = SPACE_4 + CONTROL_H + SPACE_2;

/// Two selections of the same thing this close together are a double-click.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
/// Headless runs (`bowshock drive`, animations off) render between scripted clicks, which can take longer than that.
const HEADLESS_DOUBLE_CLICK: Duration = Duration::from_secs(10);

pub use message::{GridStep, Message, Projection};

/// The viewport's state: camera, toolbar choices, hover and the mesh on show.
pub struct View {
    camera: Camera,
    anim: Option<Anim>,
    profile: bool,
    mesh: Arc<Mesh>,
    /// Logical size of the viewport, as last reported.
    size: Size,
    /// Where the viewport's top-left corner is in the window, as last reported.
    origin: Point,
    /// Whether the viewport has been fitted to its first size.
    sized: bool,
    projection: Projection,
    inside: InsideView,
    /// The cutaway wedge.
    cut: Cut,
    /// The exploded view's progress, 0 to 1, and the animation moving it: `(from, to, start)`.
    explode: f32,
    explode_anim: Option<(f32, f32, Instant)>,
    /// The toolbar's grid step, metres.
    snap_step: f64,
    /// The key hints a direct edit asked for.
    hint: Vec<(&'static str, &'static str)>,
    /// The focused part's way back.
    focus: Option<Focus>,
    /// The last selection click: when, and on what.
    last_select: Option<(Instant, Option<PartId>)>,
    /// What is under the cursor.
    hover: Hover,
    mesh_key: Option<MeshKey>,
    /// How far (metres along the axis) the camera has been moved to keep the aft end of a part still while its fore end is dragged.
    fore_pan: f32,
    /// The inside view to go back to when the internal part being carried in from the bin is dropped or cancelled.
    drag_inside: Option<InsideView>,
    /// The axial part last pressed and how far behind its fore face (metres): where it is held if the press becomes a pick-up.
    held: Option<(PartId, f64)>,
    /// The camera, size and place the carried axial part's snap was last decided for (see [`View::resnap`]).
    snapped: Option<(Camera, Size, Point)>,
    /// The view was panned or zoomed by hand since the last fit: an edit leaves it alone (see [`View::reframe`]).
    navigated: bool,
    /// The last document revision [`View::reframe`] looked at (`None` before the first sync).
    reframed: Option<u64>,
    /// An edit left part of the rocket outside a view the user had set: the hint bar offers `F fit` while it stays that way.
    stray: bool,
}

impl Default for View {
    fn default() -> Self {
        Self::new()
    }
}

impl View {
    /// An empty view, side-on in 2D. The camera looks at about where a rocket of typical size will appear until the first fit.
    pub fn new() -> Self {
        let camera = home(Camera { target: Vec3::new(0.0, 0.0, 0.4), scale: 500.0, ..Camera::upright() });
        let mut view = View {
            camera,
            anim: None,
            profile: false,
            mesh: Arc::new(Mesh::from_rocket(&bowshock_model::Rocket::default(), Marks::default())),
            size: Size::new(450.0, 724.0),
            origin: Point::ORIGIN,
            sized: false,
            projection: Projection::Profile,
            inside: InsideView::Solid,
            cut: Cut::default(),
            explode: 0.0,
            explode_anim: None,
            snap_step: GridStep::ALL[2].0,
            hint: Vec::new(),
            focus: None,
            last_select: None,
            hover: Hover::None,
            mesh_key: None,
            fore_pan: 0.0,
            drag_inside: None,
            held: None,
            snapped: None,
            navigated: false,
            reframed: None,
            stray: false,
        };
        view.set_profile(true, false);
        view
    }

    /// Puts the view into the user's start view (at launch), without animating.
    pub fn start_as(&mut self, start: bowshock_app_core::settings::StartView) {
        self.projection = if start.three_d { Projection::ThreeD } else { Projection::Profile };
        self.set_profile(!start.three_d, false);
        self.set_inside(start.shell, false);
    }

    /// The camera.
    pub fn camera(&self) -> Camera {
        self.camera
    }

    /// Logical size of the viewport, as last reported.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Whether the viewport frames the whole rocket as the last fit left it: not panned or zoomed by hand since, and not focused
    /// on a part (turning the model about, a ViewCube snap or Home keep the fit's framing).
    pub fn framed(&self) -> bool {
        !self.navigated && self.focus.is_none()
    }

    /// The inside view chosen on the toolbar.
    #[cfg(any(test, feature = "test-support"))]
    pub fn inside(&self) -> InsideView {
        self.inside
    }

    /// Fits the model into the viewport at its last known size.
    pub fn fit(&mut self, animate: bool) {
        self.camera_update(Message::Fit(self.size), animate);
    }

    /// Notes where the part or ghost in hand would stand if let go in the air now (see `Drags::free_at`): the free pose of its fore face
    /// under the cursor. The app calls this before [`View::resnap`].
    pub fn track_free(&self, ctx: &mut BuildCtx<'_>) {
        ctx.drag.free_at = self.free_pose_of_hand(ctx);
    }

    fn free_pose_of_hand(&self, ctx: &BuildCtx<'_>) -> Option<Vec3> {
        let cursor = self.local_cursor(ctx)?;
        let rocket = ctx.doc.rocket();
        let (length, hold) = if let Some(carry) = &ctx.drag.instance {
            let def = rocket.assembly(&carry.assembly)?;
            let length = assembly::instance_length(def);
            (length, if def.kind() == bowshock_model::FragmentKind::Stack { ctx.drag.axial.as_ref().map_or(0.0, |d| d.hold) } else { length / 2.0 })
        } else if let Some(d) = &ctx.drag.axial {
            (d.kind.length(), d.hold)
        } else if let Some(d) = &ctx.drag.radial {
            let extent = d.kind.extent();
            (extent, extent / 2.0)
        } else {
            let extent = ctx.drag.internal.as_ref()?.kind.extent();
            (extent, extent / 2.0)
        };
        Some(assembly::free_pose(&self.camera, self.size, cursor, length, hold)?.fore)
    }

    /// While an axial part is carried, decides its snap again when the view changed under a still cursor (orbit, zoom, animation,
    /// resize): the overlay only decides on events. The app calls this before [`View::sync`].
    pub fn resnap(&mut self, ctx: &mut BuildCtx<'_>) {
        let Some(drag) = ctx.drag.axial.as_ref() else {
            self.snapped = None;
            return;
        };
        let view = (self.camera, self.size, self.origin);
        if self.snapped.replace(view) == Some(view) {
            return;
        }
        let Some(at) = self.local_cursor(ctx) else { return };
        let overlay = assembly::Overlay {
            rocket: ctx.doc.rocket(),
            drag,
            camera: self.camera,
            cursor: None,
            snap_angle: ctx.drag.angle_snap,
            snap_step: self.snap_step,
            units: ctx.settings.units,
            instance: ctx.drag.instance.as_ref(),
            copy: ctx.drag.copy,
            click: ctx.settings.click_to_place || ctx.drag.click_held,
        };
        let (snap, pod_snap, surface) = overlay.resolve(at, self.size);
        if let Some(drag) = ctx.drag.axial.as_mut() {
            (drag.snap, drag.pod_snap, drag.surface) = (snap, pod_snap, surface);
        }
    }

    /// Rebuilds the mesh if the document, selection, hover, cutaway or a drag ghost changed since it was built. The app calls
    /// this after every message.
    pub fn sync(&mut self, ctx: BuildRef<'_>) {
        // An internal part carried in from the bin opens the airframe: X-ray while it is carried, the view it was before after.
        match (ctx.drag.internal.as_ref().is_some_and(|d| d.origin.is_none()), self.drag_inside) {
            (true, None) => {
                self.drag_inside = Some(self.inside);
                self.set_inside(InsideView::XRay, ctx.env.animate);
            }
            (false, Some(before)) => {
                self.drag_inside = None;
                self.set_inside(before, ctx.env.animate);
            }
            _ => {}
        }
        self.rebuild_mesh(ctx);
        self.reframe(ctx);
    }

    /// Whether any of the rocket (as meshed) lies outside the viewport at the camera's goal.
    pub fn out_of_view(&self) -> bool {
        !self.mesh.is_empty() && !self.goal().contains(self.mesh.min, self.mesh.max, self.size)
    }

    /// After an edit that leaves the rocket beyond the viewport: refits if the user has not panned or zoomed since the last fit, else
    /// raises `stray` so the hint bar offers `F fit`. Never mid-drag, and never in a focus (which crops on purpose).
    fn reframe(&mut self, ctx: BuildRef<'_>) {
        if ctx.drag.active() || ctx.doc.editing_live() {
            return;
        }
        let revision = ctx.doc.revision();
        let before = self.reframed.replace(revision);
        if before.is_none() || before == Some(revision) || self.focus.is_some() {
            return;
        }
        self.stray = false;
        if self.out_of_view() {
            if self.navigated {
                self.stray = true;
            } else {
                self.fit(ctx.env.animate);
            }
        }
    }

    /// Handles a message: camera and toolbar changes stay here; edits go to the document and drags to `app::drag`.
    pub fn update(&mut self, message: Message, ctx: &mut BuildCtx<'_>) -> Task<Action<Message>> {
        match message {
            Message::Projection(p) => {
                self.focus = None;
                self.projection = p;
                self.set_profile(p == Projection::Profile, ctx.env.animate);
            }
            Message::InsideView(v) => self.set_inside(v, ctx.env.animate),
            Message::Step(step) => self.snap_step = step.0,
            Message::Hover(hover) => self.hover = hover,
            Message::Select(pick) => {
                let id = pick.map(Pick::id);
                ctx.symmetry.instance = match pick {
                    Some(Pick::Radial { id, instance }) => Some((id, instance)),
                    _ => None,
                };
                // Two selections of the same thing in quick succession: focus the part, or fit on empty space.
                let now = Instant::now();
                let window = if ctx.env.animate { DOUBLE_CLICK } else { HEADLESS_DOUBLE_CLICK };
                let double = self.last_select.is_some_and(|(at, last)| now.duration_since(at) <= window && last == id);
                self.last_select = if double { None } else { Some((now, id)) };
                let member = id.filter(|&id| ctx.doc.rocket().is_member(id));
                if let (true, Some(member)) = (double, member) {
                    ctx.peek_one(member);
                } else {
                    ctx.select_one(id);
                }
                if double && member.is_none() {
                    match id {
                        Some(id) => self.focus_part(id, ctx),
                        None => self.fit(ctx.env.animate),
                    }
                }
            }
            Message::SelectPart(id) => {
                ctx.select_one(id);
                ctx.symmetry.instance = None;
            }
            Message::Toggle(pick) => {
                ctx.toggle_part(pick.id());
                if let (Pick::Radial { id, instance }, true) = (pick, ctx.selection.part() == Some(pick.id())) {
                    ctx.symmetry.instance = Some((id, instance));
                }
            }
            Message::PartMenu(pick) => {
                let id = pick.id();
                if !ctx.selected_parts().contains(&id) {
                    ctx.select_one(Some(id));
                    ctx.symmetry.instance = None;
                }
                if let (Pick::Radial { id, instance }, true) = (pick, ctx.selection.part() == Some(id)) {
                    ctx.symmetry.instance = Some((id, instance));
                }
                return Task::done(Action::Request(Request::OpenPartMenu(id)));
            }
            Message::SelectSeparation(stage) => ctx.selection = Selection::Separation(stage),
            Message::SelectParked(id) => {
                ctx.select_one(None);
                ctx.selection = Selection::Parked(id);
                ctx.symmetry.instance = None;
            }
            Message::GrabParked(id) | Message::GrabParkedCopy(id) => {
                if drag::start_parked(ctx, id, matches!(message, Message::GrabParkedCopy(_))) {
                    ctx.select_one(None);
                    self.hover = Hover::None;
                    ctx.symmetry.instance = None;
                }
            }
            Message::SeparationTo(stage, joint) => {
                drag::move_separation(ctx, stage, joint);
                self.hint = vec![("", "Slide to a joint"), ("Esc", "cancel")];
            }
            Message::SeparationEnd(commit) => {
                drag::finish_separation(ctx, commit);
                self.hint.clear();
            }
            Message::Held(id, hold) => self.held = Some((id, hold)),
            Message::Grab(pick) | Message::GrabCopy(pick) => {
                let copy = matches!(message, Message::GrabCopy(_));
                // Held where it was pressed, if that was this part; a part pressed elsewhere (or never) is held by its middle.
                let hold = match pick {
                    Pick::Axial(id) => self.held.take().filter(|(held, _)| *held == id).map(|(_, hold)| hold),
                    _ => None,
                };
                drag::grab(ctx, pick, hold, copy);
                self.hover = Hover::None;
                ctx.symmetry.instance = None;
            }
            Message::Edit(edit) => {
                if let Some(hint) = edit.hint() {
                    self.hint = hint;
                }
                let shift = self.follow_fore_edit(&edit, ctx);
                let task = manipulate::apply(edit, ctx);
                if let Some(shift) = shift {
                    ctx.doc.set_undo_shift(shift);
                }
                return task;
            }
            Message::Focus(id) => self.focus_part(id, ctx),
            Message::ExitFocus => self.exit_focus(ctx.env.animate),
            Message::Cut(cut) => self.cut = cut,
            Message::SnapNode(node) => {
                if let Some(drag) = ctx.drag.axial.as_mut() {
                    (drag.snap, drag.pod_snap, drag.surface) = (node, None, None);
                }
            }
            Message::SnapPodNode(node) => {
                if let Some(drag) = ctx.drag.axial.as_mut() {
                    (drag.snap, drag.pod_snap, drag.surface) = (None, node, None);
                }
            }
            Message::AxialSurface(target) => {
                if let Some(drag) = ctx.drag.axial.as_mut() {
                    (drag.snap, drag.pod_snap, drag.surface) = (None, None, target);
                }
            }
            Message::Surface(target, detached) => {
                let symmetry = ctx.drag.symmetry;
                if let Some(drag) = ctx.drag.radial.as_mut() {
                    // Pulling a group free of the rocket hands it the Symmetry selection: it lands with that many copies.
                    if detached && !drag.detached {
                        drag.count = crate::drag::new_count(&drag.kind, symmetry);
                    }
                    (drag.target, drag.detached) = (target, detached);
                }
            }
            Message::DropAxial | Message::DropRadial | Message::DropInternal => drag::end_carry(ctx, drag::Gesture::Release, drag::Over::Surface),
            Message::PlaceHere => drag::end_carry(ctx, drag::Gesture::Press, drag::Over::Surface),
            Message::InternalTarget(target) => {
                if let Some(drag) = ctx.drag.internal.as_mut() {
                    drag.target = target;
                }
            }
            Message::CopiesStep(forward) => crate::build::parts_bin::cycle_symmetry(ctx, forward),
            camera => self.camera_update(camera, ctx.env.animate),
        }
        Task::none()
    }

    /// The shortcut `key` maps to in the viewport (`1`..`4` choose the inside view), if any. Nothing while a handle is being
    /// dragged: typed digits belong to the drag's tag.
    pub fn on_key(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers, ctx: &Ctx) -> Option<Message> {
        if !modifiers.is_empty() || ctx.doc.dragging() {
            return None;
        }
        let keyboard::Key::Character(c) = key else {
            return None;
        };
        match c.as_str() {
            "1" => Some(Message::InsideView(InsideView::Solid)),
            "2" => Some(Message::InsideView(InsideView::Cutaway)),
            "3" => Some(Message::InsideView(InsideView::XRay)),
            "4" => Some(Message::InsideView(InsideView::Exploded)),
            _ => None,
        }
    }

    /// Escape: goes back from a focused part, or leaves the exploded view; also clears the hover and the key hints.
    pub fn cancel(&mut self, animate: bool) {
        self.hover = Hover::None;
        self.hint.clear();
        if self.focus.is_some() {
            self.exit_focus(animate);
        } else if self.inside == InsideView::Exploded {
            self.set_inside(InsideView::Solid, animate);
        }
    }

    /// Dragging a stacked part's fore end keeps its aft end still: the camera follows the change in length. Cancel moves it back; a
    /// release or typed value keeps it and returns the whole shift for the undo step.
    fn follow_fore_edit(&mut self, edit: &manipulate::Edit, ctx: &Ctx) -> Option<f32> {
        use manipulate::Edit;
        let rocket = ctx.doc.rocket();
        let delta = match edit {
            Edit::Dim(id, Dim::ForeLength, value) | Edit::Commit(id, Dim::ForeLength, value) if rocket.parts().iter().any(|p| p.id == *id) => {
                let now = rocket.dim(*id, Dim::Length).unwrap_or(0.0);
                rocket.clamp_dim(*id, Dim::ForeLength, *value).map_or(0.0, |(v, _)| v - now) as f32
            }
            Edit::Cancel => -self.fore_pan,
            _ => 0.0,
        };
        let total = self.fore_pan + delta;
        self.fore_pan = match edit {
            Edit::Cancel | Edit::End | Edit::Commit(..) => 0.0,
            _ => total,
        };
        self.shift_axis(delta);
        (matches!(edit, Edit::End | Edit::Commit(..)) && total != 0.0).then_some(total)
    }
}
