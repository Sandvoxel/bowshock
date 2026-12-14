//! The drag overlay: valid attach nodes and the radial surface target while a part is dragged over the rocket.
//! A part is held at [`Drag::hold`] under the cursor; [`free_pose`] places its ends, and ghost and snapping both work from that.

use bowshock_model::{AssemblyDef, FragmentKind, Part, PartId, PartKind, PodBody, RadialKind, Rocket};
use glam::Vec3;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::{alignment, mouse, Color, Point, Rectangle, Renderer, Size, Theme, Vector};

use super::pick::{self, SurfaceTarget};
use super::pods::PodView;
use super::{Camera, Message};
use crate::drag::InstanceCarry;
use bowshock_app_core::render::held::Origin;
use bowshock_app_core::render::radial;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::TEXT_LABEL;
use bowshock_ui::ui::{len, len_unit};
use bowshock_ui::units::UnitSystem;

/// How close (px) the cursor must be to an attach node for the part to stack there rather than attach to the tube's side.
pub const NODE_PX: f32 = 20.0;
/// Screen distance from the axis line (and past either end) that still counts as "beside the rocket" for stacking; kept small so a
/// part pulled clear comes free instead of jumping to the nearest joint.
pub const VOID_PX: f32 = 48.0;
/// A node catches the cursor within this multiple of the airframe's projected radius there (when that is more than
/// [`NODE_PX`]), and never beyond [`CATCH_MAX_PX`] px.
const CATCH_SCALE: f32 = 1.15;
const CATCH_MAX_PX: f32 = 96.0;
/// The view counts as along the rocket when the view direction has more than this much of the axis in it (a view direction on
/// the axis is 1).
const FORESHORTENED: f32 = 0.75;
/// Diameter of a node ring.
const RING: f32 = 7.0;
/// Width of one MONO glyph at `TEXT_LABEL`, as a fraction of the font size (IBM Plex Mono advances 0.6 em).
const GLYPH_EM: f32 = 0.6;
const TAG_PAD: f32 = 6.0;

/// A part being dragged: what, and the attach node it would drop onto.
#[derive(Debug, Clone)]
pub struct Drag {
    /// The row of the parts bin it came from, if it came from there.
    pub row: Option<usize>,
    /// Where it was picked up from, if it is a part of the rocket being moved.
    pub origin: Option<Origin>,
    /// The bin's name for it ("Transition", "Boattail"), used in the cursor tag.
    pub name: &'static str,
    pub kind: PartKind,
    pub snap: Option<usize>,
    /// The tube side it would attach to radially instead (the part becomes a pod): at most one of `snap`, `pod_snap` and
    /// `surface` is set.
    pub surface: Option<SurfaceTarget>,
    /// Copies of the pod it would become on a tube's side (the bin's symmetry count, or the old pod's).
    pub count: u8,
    /// The node of a pod's stack it would drop onto instead: `(pod, node index)`. At most one of `snap` and `pod_snap` is set.
    pub pod_snap: Option<(PartId, usize)>,
    /// Where the part is held while it is carried: the distance (metres) from its fore face to the point under the cursor. Where
    /// it was grabbed for a part picked up off the rocket, its middle for one from the bin. See [`Drag::held`].
    pub hold: f64,
}

impl Drag {
    /// The hold point for a grab `grab` metres behind the part's fore face (`None`: its middle), limited to the part.
    pub fn held(kind: &PartKind, grab: Option<f64>) -> f64 {
        let length = kind.length();
        grab.unwrap_or(length / 2.0).clamp(0.0, length)
    }
}

/// The radius of the body a held radial or internal part would most plausibly go on: the selected part's (or, for a selected
/// radial or internal part, that of the part it stands on or in), else the rocket's widest body.
pub fn plausible_radius(rocket: &Rocket, selected: Option<PartId>) -> f64 {
    let radius = |p: &Part| p.kind.fore_diameter().max(p.kind.aft_diameter()) / 2.0;
    selected
        .and_then(|id| rocket.part(id).or_else(|| rocket.parent_of(id).and_then(|p| rocket.part(p))))
        .map(radius)
        .or_else(|| rocket.parts().iter().map(radius).max_by(f64::total_cmp))
        .unwrap_or(0.03)
}

/// The bore of the body a held internal part would most plausibly go in: the selected body part's (or that of the part a selected
/// radial or internal part is on), else the widest bore in the rocket.
pub fn plausible_bore(rocket: &Rocket, selected: Option<PartId>) -> f64 {
    let bore = |p: &Part| p.inner_diameter_at(p.kind.length() / 2.0);
    selected
        .and_then(|id| rocket.part(id).or_else(|| rocket.parent_of(id).and_then(|p| rocket.part(p))))
        .map(bore)
        .or_else(|| rocket.parts().iter().map(bore).max_by(f64::total_cmp))
        .unwrap_or(0.05)
}

/// The point under screen point `at` on the plane through the rocket's axis that faces the camera (looking along the axis there is
/// no such plane: the one through the view target). `None` when the cursor's ray runs parallel to the plane.
pub fn plane_point(camera: &Camera, size: Size, at: Point) -> Option<Vec3> {
    let (from, dir) = camera.ray(at, size);
    let back = camera.back();
    let across = back - Vec3::Z * back.z;
    let (normal, through) = if across.length() > 0.05 { (across.normalize(), Vec3::ZERO) } else { (back, camera.target) };
    let facing = normal.dot(dir);
    if facing.abs() < 1e-4 {
        return None;
    }
    Some(from + dir * (normal.dot(through - from) / facing))
}

/// A held part in the air: where its fore and aft faces are, on its axis (parallel to the rocket's, the nose end towards the
/// rocket's nose).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreePose {
    /// World position of the fore face's centre.
    pub fore: Vec3,
    /// World position of the aft face's centre.
    pub aft: Vec3,
}

impl FreePose {
    /// The end `end`.
    pub fn end(&self, end: End) -> Vec3 {
        match end {
            End::Fore => self.fore,
            End::Aft => self.aft,
        }
    }
}

/// One end of a held part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The fore face (towards the rocket's nose).
    Fore,
    /// The aft face.
    Aft,
}

/// The free pose of a part `length` m long held `hold` m behind its fore face with that point under `at`: shared by the ghost and
/// the snapping. `None` when the cursor ray is parallel to the holding plane.
pub fn free_pose(camera: &Camera, size: Size, at: Point, length: f64, hold: f64) -> Option<FreePose> {
    let hit = plane_point(camera, size, at)?;
    let fore = Vec3::new(hit.x, hit.y, hit.z - hold.clamp(0.0, length) as f32);
    Some(FreePose { fore, aft: fore + Vec3::Z * length as f32 })
}

pub struct Overlay<'a> {
    pub rocket: &'a Rocket,
    pub drag: &'a Drag,
    pub camera: Camera,
    /// The cursor in window coordinates (tracked by the app, so it also draws without a live cursor).
    pub cursor: Option<Point>,
    /// Angle snap for the radial target, degrees (0 for none).
    pub snap_angle: u8,
    /// The view toolbar's grid step, metres.
    pub snap_step: f64,
    /// The display unit set the tag's stations are written in.
    pub units: UnitSystem,
    /// The assembly instance in hand, when the carry is one: its nodes are the assembly's, not the single part's.
    pub instance: Option<&'a InstanceCarry>,
    /// The part in hand is a copy: the cursor is the copy cursor and the tag says so.
    pub copy: bool,
    /// Click to place: a release does not park the part (nothing is released).
    pub click: bool,
}

/// The pod body the dragged part would be on a tube's side: that one part with what stands on and in it, ids kept for a part
/// of the rocket, placeholder ids for a new one.
pub fn body_of(drag: &Drag) -> PodBody {
    match &drag.origin {
        Some(o) => PodBody::single(Part { kind: drag.kind.clone(), ..o.part.clone() }, o.radials.clone(), o.internals.clone()),
        None => PodBody::single(Part::new(0, drag.kind.clone()), Vec::new(), Vec::new()),
    }
}

/// How long an assembly in hand is along its axis: a stack's parts end to end, else the host it was made in (what its ghost is held
/// by).
pub fn instance_length(def: &AssemblyDef) -> f64 {
    let frag = &def.fragment;
    if frag.kind() == FragmentKind::Stack {
        frag.parts().iter().map(|p| p.kind.length()).sum()
    } else {
        frag.host().map_or(0.1, |h| h.length).max(0.01)
    }
}

/// How long what `drag` holds is: the whole fragment for a stack assembly in hand (`instance`), else the one part.
pub fn carried_length(rocket: &Rocket, drag: &Drag, instance: Option<&InstanceCarry>) -> f64 {
    instance.and_then(|c| rocket.assembly(&c.assembly)).filter(|d| d.kind() == FragmentKind::Stack).map_or_else(|| drag.kind.length(), instance_length)
}

/// What the cursor chooses.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Choice {
    Node(Snap),
    Surface(SurfaceTarget),
}

/// Interaction state: trackpad scroll not yet worth a step.
#[derive(Debug, Default)]
pub struct State {
    wheel: f32,
}

impl Overlay<'_> {
    /// `label` for the cursor tag, marked as a copy when one is in hand.
    fn copy_tag(&self, label: String) -> String {
        if self.copy {
            format!("{label} · + copy")
        } else {
            label
        }
    }

    /// Whether releasing the part here parks it: anything in hand (a part, a copy, a part, preset or assembly from the bin, a ghost) let
    /// go in the air, off the rocket, is set down there as a ghost; not when clicking to place.
    fn parks(&self) -> bool {
        match self.instance {
            Some(carry) => carry.parked.is_some() || carry.moving.is_none(),
            None => true,
        }
    }

    /// Whether the part carries a pod (a part of the core that has pods on it cannot go into a pod: pods do not nest).
    fn carries_pod(&self) -> bool {
        self.drag.origin.as_ref().is_some_and(|o| o.radials.iter().any(|r| r.kind.is_pod()))
    }

    /// Valid nodes of the core and of every pod's stack, with their screen positions (a pod's on each of its copies).
    fn nodes(&self, size: Size) -> Vec<Node> {
        let own = |pod: Option<PartId>| match self.instance {
            Some(carry) => self.rocket.assembly_nodes(&carry.assembly, pod, None),
            None => match pod {
                Some(pod) => self.rocket.nodes_for_pod(pod, &self.drag.kind),
                None => self.rocket.nodes_for(&self.drag.kind),
            },
        };
        let core = own(None).into_iter().map(|(index, station)| {
            let at = self.camera.project(Vec3::new(0.0, 0.0, station as f32), size);
            Node { snap: Snap::Core(index), station, at, catch: self.catch_px(index, at, size) }
        });
        let mut nodes: Vec<Node> = core.collect();
        if !self.carries_pod() {
            for pod in self.rocket.pods() {
                let Some(view) = PodView::of_pod(self.rocket, pod, &self.camera) else { continue };
                for (index, station) in own(Some(pod.id)) {
                    for (pose, camera) in view.poses.iter().zip(&view.cameras) {
                        let at = camera.project(Vec3::Z * (station as f32 - pose.z0), size);
                        nodes.push(Node { snap: Snap::Pod(pod.id, index), station, at, catch: NODE_PX });
                    }
                }
            }
        }
        nodes
    }

    /// Catch radius (px) of core node `index` at `at`: [`NODE_PX`], or 1.15 times the airframe's projected radius there if larger
    /// (at most [`CATCH_MAX_PX`]), so the disc covers the tube's end face.
    fn catch_px(&self, index: usize, at: Point, size: Size) -> f32 {
        let parts = self.rocket.parts();
        let fore = parts.get(index).map_or(0.0, |p| p.kind.fore_diameter());
        let aft = index.checked_sub(1).and_then(|i| parts.get(i)).map_or(0.0, |p| p.kind.aft_diameter());
        let rim = self.camera.project(
            Vec3::new(0.0, 0.0, self.rocket.stations().get(index).copied().unwrap_or(0.0) as f32) + self.camera.right() * (fore.max(aft) / 2.0) as f32,
            size,
        );
        (CATCH_SCALE * at.distance(rim)).clamp(NODE_PX, CATCH_MAX_PX)
    }

    /// The held part's fore and aft faces on screen for the cursor at `at`: the [`free_pose`] projected. `None` when the part cannot
    /// be placed in the air (the cursor's ray runs parallel to the plane it is held in).
    fn ends(&self, at: Point, size: Size) -> Option<[(End, Point); 2]> {
        let pose = free_pose(&self.camera, size, at, carried_length(self.rocket, self.drag, self.instance), self.drag.hold)?;
        Some([End::Fore, End::Aft].map(|end| (end, self.camera.project(pose.end(end), size))))
    }

    /// The ends of the held part that may meet node `snap`: either at a joint, only aft ahead of the first part, only fore behind the
    /// last; an empty stack takes either.
    fn meets(&self, snap: Snap) -> &'static [End] {
        let (index, stack) = match snap {
            Snap::Core(index) => (index, self.rocket.parts().len()),
            Snap::Pod(pod, index) => (index, self.rocket.radial(pod).and_then(|p| p.kind.pod_body()).map_or(0, |b| b.parts().len())),
        };
        match (index == 0, index >= stack) {
            (true, false) => &[End::Aft],
            (false, true) => &[End::Fore],
            _ => &[End::Fore, End::Aft],
        }
    }

    /// What the cursor at `at` chooses, as the fields of the drag it sets: `(snap, pod_snap, surface)`. For the viewport to apply the
    /// decision itself when the view changes under a cursor that has not moved (see `View::resnap`).
    pub fn resolve(&self, at: Point, size: Size) -> (Option<usize>, Option<(PartId, usize)>, Option<SurfaceTarget>) {
        match self.choice(at, size) {
            Some(Choice::Node(Snap::Core(index))) => (Some(index), None, None),
            Some(Choice::Node(Snap::Pod(pod, index))) => (None, Some((pod, index)), None),
            Some(Choice::Surface(target)) => (None, None, Some(target)),
            None => (None, None, None),
        }
    }

    /// What the cursor chooses: the far-end node over a part's surface when looking along the rocket, else a node an end is caught by,
    /// else the tube side under the cursor (unless the part carries a pod), else the nearest node beside the rocket.
    fn choice(&self, at: Point, size: Size) -> Option<Choice> {
        self.decide(at, size).map(|(choice, _)| choice)
    }

    /// [`choice`](Self::choice), and the end of the part that a node choice is made by (`None` for a surface, a far end, and an
    /// empty rocket's one node). It depends on the free pose and the cursor only, never on where the snapped ghost is drawn.
    fn decide(&self, at: Point, size: Size) -> Option<(Choice, Option<End>)> {
        let nodes = self.nodes(size);
        if let Some(snap) = self.far_end(&nodes, at, size) {
            return Some((Choice::Node(snap), None));
        }
        // The cursor itself past either end of the rocket, beside its axis: the part goes on that end, whatever joint its far end
        // happens to reach (a long part held by its middle must not snap to a joint up the stack).
        if let Some((snap, end)) = self.past_end(at, size) {
            return Some((Choice::Node(snap), Some(end)));
        }
        let ends = self.ends(at, size);
        let mut caught: Option<(Snap, Option<End>, f32)> = None;
        for &(end, point) in ends.iter().flatten() {
            for node in nodes.iter().filter(|n| self.meets(n.snap).contains(&end)) {
                let distance = node.at.distance(point);
                if distance <= node.catch && caught.is_none_or(|(_, _, best)| distance < best) {
                    caught = Some((node.snap, Some(end), distance));
                }
            }
        }
        // Failing an end, the part's centre catches a node too: holding the part over a joint puts it there, whichever way it is held.
        if let (None, Some([(_, fore), (_, aft)])) = (caught, ends) {
            let centre = Point::new((fore.x + aft.x) / 2.0, (fore.y + aft.y) / 2.0);
            for node in &nodes {
                let distance = node.at.distance(centre);
                if distance <= node.catch && caught.is_none_or(|(_, _, best)| distance < best) {
                    caught = Some((node.snap, None, distance));
                }
            }
        }
        if let Some((snap, end, _)) = caught {
            return Some((Choice::Node(snap), end));
        }
        if !self.carries_pod() {
            if let Some(target) = self.surface_under(at, size) {
                return Some((Choice::Surface(target), None));
            }
        }
        // In the open space beside the rocket (the hold point within [`VOID_PX`] of its axis line), the node nearest along the axis to
        // an end takes the part, so dropping a part just below the stack still stacks it at the joint above.
        if let Some((snap, end)) = self.beside(at, size) {
            return Some((Choice::Node(snap), Some(end)));
        }
        // Far from the rocket there is no target ("no node"); an empty rocket has only its first node.
        nodes.first().filter(|_| self.rocket.parts().is_empty()).map(|n| (Choice::Node(n.snap), None))
    }

    /// The tube side under the cursor, where the part would stand as a pod.
    fn surface_under(&self, at: Point, size: Size) -> Option<SurfaceTarget> {
        let kind = RadialKind::Pod { gap: 0.0, body: body_of(self.drag) };
        pick::surface_target(self.rocket, &self.camera, at, size, &kind, pick::Snapping { angle: self.snap_angle, station: Some(self.snap_step) })
    }

    /// Looking along the rocket (over [`FORESHORTENED`] of the view on the axis) nodes collapse to a few px: over a piece's surface its
    /// far end from the viewer is the node, if the part can stack there.
    fn far_end(&self, nodes: &[Node], at: Point, size: Size) -> Option<Snap> {
        let along = self.camera.back().z;
        if along.abs() <= FORESHORTENED {
            return None;
        }
        let index = self.rocket.index_of(self.surface_under(at, size)?.parent)?;
        let snap = Snap::Core(if along < 0.0 { index + 1 } else { index });
        nodes.iter().any(|n| n.snap == snap).then_some(snap)
    }

    /// The core node nearest along the axis to an end of the held part (see [`meets`](Self::meets)), when the cursor is within
    /// [`VOID_PX`] of the axis line and the end is not more than that past either end of the rocket; with that end.
    fn beside(&self, at: Point, size: Size) -> Option<(Snap, End)> {
        let nodes: Vec<Node> = self.nodes(size).into_iter().filter(|n| matches!(n.snap, Snap::Core(_))).collect();
        let first = nodes.iter().min_by(|a, b| a.station.total_cmp(&b.station))?;
        let last = nodes.iter().max_by(|a, b| a.station.total_cmp(&b.station))?;
        let axis = last.at - first.at;
        let len = axis.x.hypot(axis.y);
        if len < 1.0 {
            return None;
        }
        let dir = Vector::new(axis.x / len, axis.y / len);
        let rel = at - first.at;
        if (rel.x * dir.y - rel.y * dir.x).abs() > VOID_PX {
            return None;
        }
        let along = |p: Point| {
            let r = p - first.at;
            r.x * dir.x + r.y * dir.y
        };
        let mut best: Option<(Snap, End, f32)> = None;
        for (end, point) in self.ends(at, size)? {
            let end_along = along(point);
            if end_along < -VOID_PX || end_along > len + VOID_PX {
                continue;
            }
            for node in nodes.iter().filter(|n| self.meets(n.snap).contains(&end)) {
                let distance = (along(node.at) - end_along).abs();
                if best.is_none_or(|(_, _, b)| distance < b) {
                    best = Some((node.snap, end, distance));
                }
            }
        }
        best.map(|(snap, end, _)| (snap, end))
    }

    /// The core node at the end of the rocket the cursor is past (aft of the last node, or ahead of the first), when the cursor is
    /// within [`VOID_PX`] of the axis line on screen and the part may stack there; with the end of the part that meets it.
    fn past_end(&self, at: Point, size: Size) -> Option<(Snap, End)> {
        let nodes: Vec<Node> = self.nodes(size).into_iter().filter(|n| matches!(n.snap, Snap::Core(_))).collect();
        let parts = self.rocket.parts().len();
        let (first, last) = (self.rocket.stations().first().copied()?, self.rocket.stations().last().copied()?);
        let project = |station: f64| self.camera.project(Vec3::new(0.0, 0.0, station as f32), size);
        let (fore, aft) = (project(first), project(last));
        let axis = aft - fore;
        let len = axis.x.hypot(axis.y);
        if parts == 0 || len < 1.0 {
            return None;
        }
        let dir = Vector::new(axis.x / len, axis.y / len);
        let rel = at - fore;
        if (rel.x * dir.y - rel.y * dir.x).abs() > VOID_PX {
            return None;
        }
        let along_of = |p: Point| {
            let r = p - fore;
            r.x * dir.x + r.y * dir.y
        };
        let along = along_of(at);
        // The end of the part that meets the rocket's end must not hang past it by more than the open space: it may reach up into the
        // stack (a long part held by its middle), but a part held clear of the rocket does not snap.
        let [(_, fore_end), (_, aft_end)] = self.ends(at, size)?;
        let (index, end) = if along > len && along_of(fore_end) <= len + VOID_PX {
            (parts, End::Fore)
        } else if along < 0.0 && along_of(aft_end) >= -VOID_PX {
            (0, End::Aft)
        } else {
            return None;
        };
        nodes.iter().any(|n| n.snap == Snap::Core(index)).then_some((Snap::Core(index), end))
    }

    /// Where the drag is snapped now.
    fn current(&self) -> Option<Choice> {
        self.drag
            .surface
            .map(Choice::Surface)
            .or_else(|| self.drag.snap.map(|i| Choice::Node(Snap::Core(i))))
            .or_else(|| self.drag.pod_snap.map(|(pod, index)| Choice::Node(Snap::Pod(pod, index))))
    }

    /// The node the drag is snapped to, if it stacks.
    fn current_node(&self) -> Option<Snap> {
        match self.current() {
            Some(Choice::Node(snap)) => Some(snap),
            _ => None,
        }
    }

    /// What releasing here would do, as a tag.
    fn tag(&self, snap: Snap) -> String {
        let name = self.drag.name;
        match snap {
            Snap::Core(snap) => {
                let parts = self.rocket.parts().len();
                if snap == 0 {
                    format!("{name} → snap fore")
                } else if snap == parts {
                    format!("{name} → snap aft")
                } else {
                    format!("{name} → insert")
                }
            }
            Snap::Pod(pod, index) => {
                let copies = self.rocket.radial(pod).map_or(1, |p| p.count);
                let times = if copies > 1 { format!(" ×{copies}") } else { String::new() };
                let parts = self.rocket.radial(pod).and_then(|p| p.kind.pod_body()).map_or(0, |b| b.parts().len());
                let place = if index == 0 {
                    "fore".to_string()
                } else if index == parts {
                    "aft".to_string()
                } else {
                    "between".to_string()
                };
                format!("{name} → pod{times}, {place}")
            }
        }
    }
}

/// Where a carried part would attach: a node of the core's stack or of a pod's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Snap {
    /// Node `index` of the core.
    Core(usize),
    /// Node `index` of pod `pod`'s stack.
    Pod(PartId, usize),
}

/// An attach node on screen.
struct Node {
    snap: Snap,
    station: f64,
    at: Point,
    /// How close (px) the cursor must be for the node to catch it.
    catch: f32,
}

impl canvas::Program<Message> for Overlay<'_> {
    type State = State;

    fn update(&self, state: &mut State, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        // A release over the viewport drops (the app decides what that does: see `drag::end_carry`), and so does a press, which
        // places a part held with no button down (click to place); elsewhere the app decides.
        if let Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) = event {
            return cursor.position_over(bounds).map(|_| Action::publish(Message::DropAxial).and_capture());
        }
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            return cursor.position_over(bounds).map(|_| Action::publish(Message::PlaceHere).and_capture());
        }
        if let (Event::Mouse(mouse::Event::WheelScrolled { delta }), true) = (event, self.drag.surface.is_some()) {
            // Over a tube's side the wheel steps the number of copies rather than zooming.
            cursor.position_over(bounds)?;
            let steps = match *delta {
                mouse::ScrollDelta::Lines { y, .. } => y,
                mouse::ScrollDelta::Pixels { y, .. } => {
                    state.wheel += y / 40.0;
                    let whole = state.wheel.trunc();
                    state.wheel -= whole;
                    whole
                }
            };
            return Some(if steps == 0.0 { Action::capture() } else { Action::publish(Message::CopiesStep(steps > 0.0)).and_capture() });
        }
        let choice = cursor.position_in(bounds).and_then(|p| self.choice(p, bounds.size()));
        (choice != self.current()).then(|| {
            Action::publish(match choice {
                Some(Choice::Node(Snap::Pod(pod, index))) => Message::SnapPodNode(Some((pod, index))),
                Some(Choice::Node(Snap::Core(index))) => Message::SnapNode(Some(index)),
                Some(Choice::Surface(target)) => Message::AxialSurface(Some(target)),
                None => Message::SnapNode(None),
            })
        })
    }

    fn draw(&self, _: &State, renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let size = bounds.size();
        let mut frame = Frame::new(renderer, size);
        let nodes = self.nodes(size);

        // Parts after the ghost have moved aft by its length: draw their nodes where those parts now are. Snapping keeps
        // to the settled positions, so the target does not slide under the cursor.
        let ghost = self.drag.snap.map(|snap| (snap, self.rocket.matched(snap, &self.drag.kind).length()));
        let current = self.current_node();
        for node in &nodes {
            let at = match (ghost, node.snap) {
                (Some((snap, len)), Snap::Core(index)) if index > snap => self.camera.project(Vec3::new(0.0, 0.0, (node.station + len) as f32), size),
                _ => node.at,
            };
            let target = current == Some(node.snap);
            if target {
                frame.fill(&Path::circle(at, RING * 1.5), t.ok.scale_alpha(0.18));
            }
            let color = if target { t.ok } else { t.ok.scale_alpha(0.5) };
            frame.stroke(&Path::circle(at, RING / 2.0), Stroke::default().with_color(color).with_width(1.5));
        }

        // Cursor feedback only while the cursor is over the viewport.
        let local = self.cursor.map(|c| Point::new(c.x - bounds.x, c.y - bounds.y));
        let Some(cursor) = local.filter(|c| (0.0..=size.width).contains(&c.x) && (0.0..=size.height).contains(&c.y)) else {
            return vec![frame.into_geometry()];
        };

        // Where the part's ends are in the air: a hollow ring at each, filled where an end is caught by a node. A part that would
        // attach to a tube's side has no ends in play.
        if self.drag.surface.is_none() {
            let caught = self.decide(cursor, size).and_then(|(choice, end)| end.filter(|_| matches!(choice, Choice::Node(_))));
            for (end, at) in self.ends(cursor, size).into_iter().flatten() {
                if caught == Some(end) {
                    frame.fill(&Path::circle(at, RING / 2.0), t.accent);
                    frame.stroke(&Path::circle(at, RING / 2.0), Stroke::default().with_color(t.accent).with_width(1.5));
                } else {
                    frame.stroke(&Path::circle(at, RING / 2.0), Stroke::default().with_color(t.ink_muted).with_width(1.5));
                }
            }
        }

        if let Some(target) = self.drag.surface {
            // Radial: a ring where the part would stand on the tube, a leader to it and what releasing does.
            let extent = self.drag.kind.length();
            let station = self.rocket.index_of(target.parent).map_or(0.0, |i| self.rocket.stations()[i]);
            let radius = self.rocket.surface_radius(target.parent, target.offset + extent / 2.0).unwrap_or(0.0);
            let (u, _) = radial::dirs(target.angle as f32);
            let at = self.camera.project(u * radius as f32 + Vec3::Z * (station + target.offset + extent / 2.0) as f32, size);
            frame.fill(&Path::circle(at, RING * 1.5), t.ok.scale_alpha(0.18));
            frame.stroke(&Path::circle(at, RING / 2.0), Stroke::default().with_color(t.ok).with_width(1.5));
            let dashed = Stroke { line_dash: LineDash { segments: &[4.0, 3.0], offset: 0 }, ..Stroke::default().with_color(t.ok).with_width(1.0) };
            frame.stroke(&Path::line(cursor, at), dashed);
            let times = if self.drag.count > 1 { format!(" ×{}", self.drag.count) } else { String::new() };
            let parent = self.rocket.part(target.parent).map_or("", |p| p.kind.name());
            let label = format!(
                "{}{times} → {parent} @ {} {}, {:.0}° · radial",
                self.drag.name,
                len(station + target.offset, self.units),
                len_unit(self.units),
                target.angle.to_degrees().round() % 360.0
            );
            tag(&mut frame, cursor, 0.0, &self.copy_tag(label), t.ink, t.line_200, t.bg_200);
            return vec![frame.into_geometry()];
        }

        let target = current.and_then(|snap| nodes.iter().find(|n| n.snap == snap));
        let label = match target {
            Some(node) => {
                // A dashed accent outline round the ghost where the view is square-on (the 3D view shows its edge instead).
                if let (Snap::Core(index), true) = (node.snap, self.camera.is_ortho()) {
                    let b = pick::screen_bounds(&self.camera, size, node.station, &self.rocket.matched(index, &self.drag.kind));
                    let outline = Stroke { line_dash: LineDash { segments: &[4.0, 3.0], offset: 0 }, ..Stroke::default().with_color(t.accent).with_width(1.0) };
                    frame.stroke_rectangle(b.position(), b.size(), outline);
                }
                let leader = Path::line(cursor, node.at);
                let dashed = Stroke { line_dash: LineDash { segments: &[4.0, 3.0], offset: 0 }, ..Stroke::default().with_color(t.ok).with_width(1.0) };
                frame.stroke(&leader, dashed);
                self.tag(node.snap)
            }
            // A part held clear of the rocket is parked where it is dropped (release on drag, click in click-to-place).
            None if self.parks() && self.instance.is_some_and(|c| c.parked.is_some() && c.copying) => {
                if self.click { "Click to park a copy here" } else { "Release to park a copy here" }.to_string()
            }
            None if self.parks() && self.instance.is_some_and(|c| c.parked.is_some()) => {
                if self.click { "Click to move the ghost here" } else { "Release to move the ghost here" }.to_string()
            }
            None if self.parks() && self.instance.is_some() => if self.click { "Click to park here" } else { "Release to park here" }.to_string(),
            None if self.parks() => format!("{} · {}", self.drag.name, if self.click { "click to park" } else { "release to park" }),
            None => {
                no_entry(&mut frame, cursor + iced::Vector::new(14.0, 14.0), t.err);
                "No attach node".to_string()
            }
        };
        // The tag sits down-right of the cursor (after the no-entry glyph when there is one).
        let glyph = if target.is_some() || self.parks() { 0.0 } else { 18.0 };
        tag(&mut frame, cursor, glyph, &self.copy_tag(label), t.ink, t.line_200, t.bg_200);
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, _: &State, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        match (cursor.is_over(bounds), self.current()) {
            (false, _) => mouse::Interaction::default(),
            (true, Some(_)) if self.copy => mouse::Interaction::Copy,
            (true, Some(_)) => mouse::Interaction::Grabbing,
            (true, None) if self.parks() => mouse::Interaction::Grabbing,
            (true, None) => mouse::Interaction::NotAllowed,
        }
    }
}

/// A framed square tag with `label` in MONO, down-right of `cursor` (`indent` px further right), flipped and then pinned to stay
/// inside the frame (the viewport: never over the parts bin or the lanes beside it).
pub fn tag(frame: &mut Frame, cursor: Point, indent: f32, label: &str, ink: Color, edge: Color, bg: Color) {
    let size = frame.size();
    let (w, h) = (label.chars().count() as f32 * TEXT_LABEL * GLYPH_EM + 2.0 * TAG_PAD, TEXT_LABEL + 2.0 * TAG_PAD - 2.0);
    let mut origin = cursor + iced::Vector::new(14.0 + indent, 14.0);
    if origin.x + w > size.width {
        origin.x = cursor.x - 14.0 - w;
    }
    if origin.y + h > size.height {
        origin.y = cursor.y - 14.0 - h;
    }
    origin.x = origin.x.min(size.width - w).max(0.0);
    origin.y = origin.y.min(size.height - h).max(0.0);
    frame.fill_rectangle(origin, Size::new(w, h), bg);
    frame.stroke_rectangle(origin, Size::new(w, h), Stroke::default().with_color(edge).with_width(1.0));
    frame.fill_text(Text {
        content: label.to_string(),
        position: Point::new(origin.x + TAG_PAD, origin.y + h / 2.0),
        color: ink,
        size: TEXT_LABEL.into(),
        font: MONO,
        align_y: alignment::Vertical::Center,
        ..Text::default()
    });
}

/// The rail-button guidance box ([`crate::build::rail::Tip`]): verdict in `ink`, aim in `ink-muted`, edged `ok` or `warn`. Top-left at
/// `preferred`, lifted to end at `flip_y` if it would run off the bottom, kept inside sideways. Returns its size.
pub fn tip_box(frame: &mut Frame, preferred: Point, flip_y: f32, tip: &crate::build::rail::Tip, t: &bowshock_ui::tokens::Tokens) -> Size {
    let size = frame.size();
    let line_h = TEXT_LABEL + 3.0;
    let headline = tip.headline();
    let chars = headline.chars().count().max(tip.detail.chars().count());
    let (w, h) = (chars as f32 * TEXT_LABEL * GLYPH_EM + 2.0 * TAG_PAD, 2.0 * line_h + 2.0 * TAG_PAD - 4.0);
    let x = preferred.x.clamp(4.0, (size.width - w - 4.0).max(4.0));
    let y = if preferred.y + h > size.height - 4.0 { flip_y - h } else { preferred.y };
    let origin = Point::new(x, y.max(4.0));
    frame.fill_rectangle(origin, Size::new(w, h), t.bg_200);
    frame.stroke_rectangle(origin, Size::new(w, h), Stroke::default().with_color(if tip.good { t.ok } else { t.warn }).with_width(1.0));
    for (i, (content, color)) in [(&headline, t.ink), (&tip.detail, t.ink_muted)].into_iter().enumerate() {
        frame.fill_text(Text {
            content: content.clone(),
            position: Point::new(origin.x + TAG_PAD, origin.y + TAG_PAD - 2.0 + (i as f32 + 0.5) * line_h),
            color,
            size: TEXT_LABEL.into(),
            font: MONO,
            align_y: alignment::Vertical::Center,
            ..Text::default()
        });
    }
    Size::new(w, h)
}

/// A ⊘ glyph with its top-left at `at`: a ring crossed by a slash, in `color`.
pub fn no_entry(frame: &mut Frame, at: Point, color: Color) {
    let r = 6.0;
    let centre = Point::new(at.x + r, at.y + r);
    let stroke = Stroke::default().with_color(color).with_width(1.5);
    frame.stroke(&Path::circle(centre, r), stroke);
    let d = r * std::f32::consts::FRAC_1_SQRT_2;
    frame.stroke(&Path::line(Point::new(centre.x - d, centre.y + d), Point::new(centre.x + d, centre.y - d)), stroke);
}

#[cfg(test)]
mod tests;
