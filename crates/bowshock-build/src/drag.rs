//! Carries shared by the parts bin, the viewport and the lanes: a part held by the cursor lands on a target or goes back.
//! A drag is one undo step through the document's drag support; a cancelled or target-less one restores the rocket exactly.

mod carry;
mod instance;
mod land;
mod park;
mod place;
#[cfg(test)]
mod tests;

pub use carry::{cancel, delete_selection, end_carry, end_lifted, finish_separation, move_separation, over_bin_or_shelf, Gesture, Over};
pub use instance::{grab_instance, start_assembly, start_fragment, start_parked, start_preset, unfit_notice, InstanceCarry};
pub use park::{delete_parked, unpark_at_end};
pub use place::{number_new, place, place_bay, place_in_pod};

use instance::{finish_instance, instance_placement, land_instance};
use land::{land_in_pod, land_internal, land_on_node, land_on_surface, land_radial};
use place::{insert_in_pod, insert_part, matched_notice, select_added};

use std::time::Instant;

use bowshock_model::{
    Anchor, AssemblyDef, AssemblyId, Fit, FragmentKind, InstanceId, InternalKind, InternalPart, ParkAt, Parked, ParkedId, ParkedSettings, Part, PartId,
    PartKind, Placement, RadialKind, Rocket,
};
use bowshock_sim::from_model::Phase;

use crate::build::parts_bin::items;
use crate::build::{BuildCtx, BuildRef};
use crate::viewport::assembly::{body_of, Drag};
use crate::viewport::pick::{Pick, SurfaceTarget};
use crate::viewport::surface::RadialDrag;
use bowshock_app_core::render::held::{land_carried, restore_motors, Origin};
use bowshock_app_core::Selection;
use bowshock_ui::ui;
use bowshock_ui::units::UnitSystem;

/// The drags in progress (at most one) and the placement settings the radial ones use.
#[derive(Debug, Clone)]
pub struct Drags {
    /// An axial part (nose, tube, transition) being carried.
    pub axial: Option<Drag>,
    /// A radial part (fins, lug, rail button) being carried.
    pub radial: Option<RadialDrag>,
    /// An internal part (ring, chute, ballast, ...) being carried.
    pub internal: Option<InternalDrag>,
    /// An internal part of the rocket being carried along it (the manipulation overlay's `Edit::Carry`): it stays in the rocket and
    /// moves as a live edit, so it is not one of the carries above, but it is in hand all the same.
    pub lifted: Option<PartId>,
    /// While [`lifted`](Self::lifted) is a Ctrl-drag copy: the copy that actually moves, the overlay carrying `lifted` (the part it
    /// was pressed on) all the while.
    pub lifted_copy: Option<PartId>,
    /// Whether the part in hand is a copy (Ctrl/Cmd held when the drag started, never toggled mid-drag): the original stays in the
    /// rocket, the copy lands where it is dropped and one dropped off the rocket is discarded. Cleared by [`sync_shown`] once nothing
    /// is in hand.
    pub copy: bool,
    /// While [`copy`](Self::copy): the part of the rocket the copy was made from (where its ghost stands if parked with no free pose).
    pub copy_of: Option<PartId>,
    /// An assembly instance in hand rides the carry matching its kind (axial, radial or internal); landing it places or moves the
    /// whole instance (see [`InstanceCarry`]).
    pub instance: Option<InstanceCarry>,
    /// Carry started with no mouse button held (e.g. Paste): behaves like click-to-place until it ends, even in drag-and-drop mode.
    pub click_held: bool,
    /// Where the part or ghost in hand stands if let go in the air now: the world position of its fore face (the viewport sets it with
    /// every move of a cursor over it; `None` with the cursor elsewhere). What is let go off the rocket is parked there.
    pub free_at: Option<glam::Vec3>,
    /// Copies a new radial part gets (the parts bin's symmetry footer).
    pub symmetry: u8,
    /// Angle snap for radial parts, degrees (0 for none).
    pub angle_snap: u8,
    /// What the preview of the carry's landing was worked out for (see [`sync_shown`]): `Some` while a part is carried, with the
    /// document's revision, the physics phase and the landing (`None`: no valid target).
    preview: Option<(u64, Phase, Option<Landing>)>,
    /// The cursor is over the parts bin (the bin reports it): a carried part released or clicked there is deleted or put back.
    pub over_bin: bool,
    /// The cursor is over the saved shelf at the foot of the bin (inside the bin): a carried part released there is saved (grouped).
    pub over_shelf: bool,
    /// Where the parts bin was last laid out (window coordinates), recorded by the bin's view as it draws.
    pub bin_bounds: std::cell::Cell<Option<iced::Rectangle>>,
    /// Where the saved shelf was last laid out (window coordinates), recorded by the shelf's view.
    pub shelf_bounds: std::cell::Cell<Option<iced::Rectangle>>,
}

impl Default for Drags {
    fn default() -> Self {
        Drags {
            axial: None,
            radial: None,
            internal: None,
            lifted: None,
            lifted_copy: None,
            copy: false,
            copy_of: None,
            instance: None,
            click_held: false,
            free_at: None,
            symmetry: 3,
            angle_snap: 0,
            preview: None,
            over_bin: false,
            over_shelf: false,
            bin_bounds: std::cell::Cell::new(None),
            shelf_bounds: std::cell::Cell::new(None),
        }
    }
}

impl Drags {
    /// Drops everything in hand after a document was loaded (see [`Ctx::loaded`]); the placement settings stay.
    pub fn reload(&mut self) {
        let (bin, shelf) = (self.bin_bounds.take(), self.shelf_bounds.take());
        *self = Drags {
            symmetry: self.symmetry,
            angle_snap: self.angle_snap,
            over_bin: self.over_bin,
            over_shelf: self.over_shelf,
            bin_bounds: std::cell::Cell::new(bin),
            shelf_bounds: std::cell::Cell::new(shelf),
            ..Drags::default()
        };
    }

    /// Decides `over_bin` and `over_shelf` from the cursor against the laid-out bin and shelf bounds (before they are recorded, the bin's hover messages decide).
    /// The shelf is inside the bin. Called on every cursor move and before a release, so the cue and the action agree.
    pub fn refresh_over(&mut self, cursor: Option<iced::Point>) {
        let (Some(bin), Some(at)) = (self.bin_bounds.get(), cursor) else { return };
        self.over_bin = bin.contains(at);
        self.over_shelf = self.over_bin && self.shelf_bounds.get().is_some_and(|s| s.contains(at));
    }

    /// Whether a part is out of the rocket in a drag in progress: the carries above, which the rest of the app previews and
    /// guards against. An internal part carried along the rocket ([`Drags::lifted`]) stays in it and is not one.
    pub fn active(&self) -> bool {
        self.axial.is_some() || self.radial.is_some() || self.internal.is_some()
    }

    /// Whether any part is in hand: an active drag, or an internal part carried along the rocket.
    pub fn in_hand(&self) -> bool {
        self.active() || self.lifted.is_some()
    }
}

/// Starts carrying a new axial part from bin row `row`.
pub fn start_axial(ctx: &mut BuildCtx<'_>, row: usize, name: &'static str, kind: PartKind) {
    ctx.doc.begin_drag(&format!("Add {}", name.to_lowercase()));
    let count = ctx.drag.symmetry;
    let hold = Drag::held(&kind, None);
    ctx.drag.axial = Some(Drag { row: Some(row), origin: None, name, kind, snap: None, pod_snap: None, surface: None, count, hold });
}

/// How many copies a new radial part of `kind` gets with the Symmetry selection at `symmetry`: one for a rail button or lug, which
/// rides the rail alone.
pub fn new_count(kind: &RadialKind, symmetry: u8) -> u8 {
    if kind.is_rail_guide() {
        1
    } else {
        symmetry
    }
}

/// Starts carrying a new radial part from bin row `row`.
pub fn start_radial(ctx: &mut BuildCtx<'_>, row: usize, kind: RadialKind) {
    ctx.doc.begin_drag(&format!("Add {}", kind.name().to_lowercase()));
    // A pod from the bin is sized for this rocket.
    let kind = if kind.is_pod() { ctx.doc.rocket().default_pod() } else { kind };
    let count = new_count(&kind, ctx.drag.symmetry);
    ctx.drag.radial = Some(RadialDrag { row: Some(row), kind, count, origin: None, target: None, detached: false });
}

/// Picks up a part of the rocket: axial parts come out with their radial and internal parts (held `hold` metres behind the fore
/// face, else by the middle), radial parts whole. Does nothing while another drag runs. With `copy` the part stays where it is and
/// a copy of it (fresh ids, the same carried parts) is what is in hand; the choice is made here and holds for the whole drag.
pub fn grab(ctx: &mut BuildCtx<'_>, pick: Pick, hold: Option<f64>, copy: bool) {
    if ctx.drag.active() {
        return;
    }
    // The stand-in host of an assembly document stays where it is; a member of an instance picks the whole instance up.
    if ctx.doc.rocket().stand_in() == Some(pick.id()) {
        crate::assembly::refuse_member(ctx, pick.id());
        return;
    }
    if let Some(instance) = ctx.doc.rocket().instance_of(pick.id()).map(|i| i.id) {
        if copy {
            ctx.notify("An assembly instance is copied from the saved shelf");
            return;
        }
        grab_instance(ctx, instance, pick.id(), hold);
        return;
    }
    let label = if copy { format!("Copy {}", ctx.doc.rocket().part_label(pick.id()).unwrap_or_default().to_lowercase()) } else { "Move part".to_string() };
    // A part picked out of a multi-selection keeps the selection (released over the shelf, the selection is what is grouped).
    let keep = ctx.selected_parts().contains(&pick.id());
    // A single-part pod is that part with copies: picking its part up moves the part (it leaves the pod, which goes with it).
    let single = match pick {
        Pick::Axial(id) => ctx.doc.rocket().pod_of(id).filter(|p| p.kind.pod_body().is_some_and(|b| b.parts().len() == 1)).map(|p| (id, p.id, p.count)),
        _ => None,
    };
    if let Some((id, pod, count)) = single {
        ctx.doc.begin_drag(&label);
        let taken = ctx.doc.drag_update(|r| {
            if copy {
                let body = r.radial(pod)?.kind.pod_body()?.clone();
                let (part, radials, internals) = r.renumbered(body.parts().first()?.clone(), body.radials().to_vec(), body.internals().to_vec());
                return Some(Origin { part, radials, internals });
            }
            let radial = r.remove_radial(pod)?;
            let body = radial.kind.pod_body()?;
            Some(Origin { part: body.parts().first()?.clone(), radials: body.radials().to_vec(), internals: body.internals().to_vec() })
        });
        match taken {
            Some(origin) => {
                (ctx.drag.copy, ctx.drag.copy_of) = (copy, copy.then_some(id));
                if !copy {
                    ctx.selection = Selection::Part(id);
                }
                let (name, kind) = (origin.part.kind.name(), origin.part.kind.clone());
                let hold = Drag::held(&kind, None);
                ctx.drag.axial = Some(Drag { row: None, name, kind, snap: None, pod_snap: None, surface: None, count, origin: Some(origin), hold });
            }
            None => {
                ctx.doc.end_drag(false);
            }
        }
        return;
    }
    // A part of a bigger pod is carried with its pod: the body is the thing that moves.
    let pick = match pick {
        Pick::Axial(id) => match ctx.doc.rocket().pod_of(id) {
            Some(pod) => Pick::Radial { id: pod.id, instance: 0 },
            None => pick,
        },
        other => other,
    };
    match pick {
        Pick::Axial(id) => {
            ctx.doc.begin_drag(&label);
            let taken = ctx.doc.drag_update(|r| {
                if copy {
                    let (part, radials, internals) = r.copy_axial(id)?;
                    return Some(Origin { part, radials, internals });
                }
                r.index_of(id)?;
                let radials = r.take_radials(id);
                let internals = r.take_internals(id);
                let part = r.remove(id)?;
                Some(Origin { part, radials, internals })
            });
            match taken {
                Some(origin) => {
                    (ctx.drag.copy, ctx.drag.copy_of) = (copy, copy.then_some(id));
                    if !keep && !copy {
                        ctx.selection = Selection::Part(id);
                    }
                    let kind = origin.part.kind.clone();
                    ctx.drag.axial = Some(Drag {
                        row: None,
                        name: origin.part.kind.name(),
                        hold: Drag::held(&kind, hold),
                        kind,
                        snap: None,
                        pod_snap: None,
                        surface: None,
                        count: ctx.drag.symmetry,
                        origin: Some(origin),
                    });
                }
                None => {
                    ctx.doc.end_drag(false);
                }
            }
        }
        // An internal part is carried where it stands by the viewport's manipulation overlay (`Edit::Carry`), never picked up.
        Pick::Internal(_) => {}
        Pick::Radial { id, .. } => {
            ctx.doc.begin_drag(&label);
            match ctx.doc.drag_update(|r| if copy { r.copy_radial(id) } else { r.remove_radial(id) }) {
                Some(radial) => {
                    (ctx.drag.copy, ctx.drag.copy_of) = (copy, copy.then_some(id));
                    if !keep && !copy {
                        ctx.selection = Selection::Part(id);
                    }
                    ctx.drag.radial =
                        Some(RadialDrag { row: None, kind: radial.kind.clone(), count: radial.count, origin: Some(radial), target: None, detached: false });
                }
                None => {
                    ctx.doc.end_drag(false);
                }
            }
        }
    }
}

/// Ends the axial drag: lands it on its snap node if `drop`, else abandons it. A part picked up from the rocket that is not
/// landed goes back where it was, as it was.
pub fn finish_axial(ctx: &mut BuildCtx<'_>, drop: bool) {
    if ctx.drag.instance.is_some() && ctx.drag.axial.is_some() {
        finish_instance(ctx, drop);
        return;
    }
    let Some(drag) = ctx.drag.axial.take() else {
        return;
    };
    let base = ctx.doc.drag_base().cloned();
    let before = ctx.doc.rocket().ids();
    let copy = ctx.drag.copy;
    // Over a tube's side the part lands there as a pod (the part, with what stands on and in it, ids kept if it came from the
    // rocket).
    if let (true, None, None, Some(t), false) = (drop, drag.snap, drag.pod_snap, drag.surface, drag.name == items::BAY_NAME) {
        let landed = ctx.doc.drag_update(|r| land_on_surface(r, &drag, base.as_ref(), t));
        if let Some(part) = landed {
            ctx.selection = Selection::Part(part);
            ctx.camera_fit |= drag.origin.is_none();
        }
        ctx.doc.end_drag(landed.is_some());
        return;
    }
    let placed = match (drag.snap, drag.pod_snap) {
        (Some(node), _) if drop => ctx.doc.drag_update(|r| land_on_node(r, &drag, node, base.as_ref())),
        (None, Some((pod, node))) if drop => ctx.doc.drag_update(|r| land_in_pod(r, &drag, pod, node)),
        _ => None,
    };
    // Released clear of the rocket, what is in hand (a part picked up off it, a copy, or a new part from the bin) is parked there.
    let parks = drop && placed.is_none() && drag.snap.is_none() && drag.pod_snap.is_none() && drag.surface.is_none();
    if parks && park::park_axial(ctx, &drag) {
        return;
    }
    if let Some(matched) = &placed {
        if let Some(message) = matched_notice(&drag.kind, matched, ctx.units) {
            ctx.notify(message);
        }
        // A part from the bin frames the rocket; one that was moved leaves the camera where the user put it.
        ctx.camera_fit |= drag.origin.is_none();
    }
    let landed = ctx.doc.end_drag(placed.is_some());
    // A copy is selected where it landed (the original keeps nothing of the selection but its place).
    if let (true, true, Some(origin)) = (copy, landed && placed.is_some(), &drag.origin) {
        ctx.selection = Selection::Part(origin.part.id);
    }
    // A part from the bin is selected where it landed; one that was moved stays selected as it was.
    if landed && placed.is_some() && drag.origin.is_none() {
        select_added(ctx, &before);
        if let (Some(id), false) = (ctx.selection.part(), drag.name == items::BAY_NAME) {
            crate::build::inspector::start_size::offer(ctx, &before, id);
        }
    }
}

/// Ends the radial drag: lands it on its surface target if `drop`, else abandons it. A group from the rocket goes back as it was,
/// except one pulled free (`detached`) and released over empty space: that is parked as a ghost beside the rocket (one undo step).
pub fn finish_radial(ctx: &mut BuildCtx<'_>, drop: bool) {
    if ctx.drag.instance.is_some() && ctx.drag.radial.is_some() {
        finish_instance(ctx, drop);
        return;
    }
    let Some(drag) = ctx.drag.radial.take() else {
        return;
    };
    let before = ctx.doc.rocket().ids();
    let copy = ctx.drag.copy;
    let placed = match (drop, drag.target) {
        (true, Some(t)) => ctx.doc.drag_update(|r| land_radial(r, &drag, t)),
        _ => false,
    };
    if drop && !placed && drag.target.is_none() && (drag.detached || drag.origin.is_none()) {
        if park::park_radial(ctx, &drag) {
            return;
        }
        ctx.doc.end_drag(false);
        return;
    }
    let landed = ctx.doc.end_drag(placed);
    if landed && placed && drag.origin.is_none() {
        select_added(ctx, &before);
    }
    if let (true, true, Some(origin)) = (copy, landed && placed, &drag.origin) {
        ctx.select_one(Some(origin.id));
    }
}

/// Where a carried internal part would land: in axial part `parent`, `offset` metres behind its fore face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InternalTarget {
    /// The axial part it goes in.
    pub parent: PartId,
    /// Distance from the parent's fore face to the part's fore edge.
    pub offset: f64,
}

/// An internal part (ring, chute, ballast, ...) being carried. The surface that shows the targets (viewport, lanes) sets
/// `target` and ends the drag with [`finish_internal`].
#[derive(Debug, Clone)]
pub struct InternalDrag {
    /// The bin row it came from, if it came from there.
    pub row: Option<usize>,
    /// The bin's name for it, for the cursor tag of the surface that shows the targets.
    pub name: &'static str,
    /// Its geometry.
    pub kind: InternalKind,
    /// The part as it was (material, overrides), when picked up from the rocket.
    pub origin: Option<InternalPart>,
    /// Where it would land now.
    pub target: Option<InternalTarget>,
}

/// Starts carrying a new internal part from bin row `row`.
pub fn start_internal(ctx: &mut BuildCtx<'_>, row: Option<usize>, name: &'static str, kind: InternalKind) {
    ctx.doc.begin_drag(&format!("Add {}", name.to_lowercase()));
    ctx.drag.internal = Some(InternalDrag { row, name, kind, origin: None, target: None });
}

/// Ends the internal drag: lands it on its target if `drop`, else abandons it (a part picked up from the rocket goes back as it
/// was, motors included).
pub fn finish_internal(ctx: &mut BuildCtx<'_>, drop: bool) {
    if ctx.drag.instance.is_some() && ctx.drag.internal.is_some() {
        finish_instance(ctx, drop);
        return;
    }
    let Some(drag) = ctx.drag.internal.take() else {
        return;
    };
    let base = ctx.doc.drag_base().cloned();
    let placed = match drag.target {
        Some(t) if drop => ctx.doc.drag_update(|r| land_internal(r, &drag, t, base.as_ref())),
        _ => false,
    };
    // A new part let go in the air is parked there.
    if drop && !placed && drag.target.is_none() && drag.origin.is_none() && park::park_internal(ctx, &drag) {
        return;
    }
    if placed && drag.origin.is_none() {
        // Select what was just added.
        let added = ctx.doc.rocket().internals().last().map(|p| p.id);
        if added.is_some() {
            ctx.select_one(added);
        }
        // A coupler at the joint of a shouldered nose keeps its set length.
        let shouldered = added.is_some_and(|id| {
            let r = ctx.doc.rocket();
            drag.name == items::COUPLER_NAME
                && r.part(r.internal(id).map_or(id, |p| p.parent)).is_some()
                && r.parts().first().is_some_and(|n| n.shoulder_aft.length > 0.0 && matches!(n.kind, PartKind::NoseCone { .. }))
                && r.part_span(id).zip(r.stations().get(1)).is_some_and(|((f, a), &j)| f < j - 1e-9 && a > j + 1e-9)
        });
        if shouldered {
            ctx.notify(items::NOSE_SHOULDERED);
        }
    }
    ctx.doc.end_drag(placed);
}

/// Where the carried part would land now: compared between frames so the preview is only worked out when it moved.
#[derive(Debug, Clone, PartialEq)]
pub enum Landing {
    /// An axial part: on a node of the stack, in a pod's stack, or on a tube's side.
    Axial { snap: Option<usize>, pod_snap: Option<(PartId, usize)>, surface: Option<SurfaceTarget>, count: u8 },
    /// A radial part on a tube's surface.
    Radial { target: SurfaceTarget, count: u8 },
    /// A part pulled free of the rocket and over empty space: released, it is parked beside the rocket.
    Parked,
    /// An internal part inside an airframe part.
    Internal { target: InternalTarget },
}

impl Drags {
    /// Where the part carried now would land; `None` when nothing is carried or the carried part has no target (it would go
    /// back, so the rocket would not change).
    pub fn landing(&self) -> Option<Landing> {
        if let Some(d) = &self.axial {
            let target = d.snap.is_some() || d.pod_snap.is_some() || d.surface.is_some();
            let parks = !target && d.origin.is_some() && self.instance.is_none();
            return target
                .then_some(Landing::Axial { snap: d.snap, pod_snap: d.pod_snap, surface: d.surface, count: d.count })
                .or(parks.then_some(Landing::Parked));
        }
        if let Some(d) = &self.radial {
            return d.target.map(|target| Landing::Radial { target, count: d.count }).or((d.detached && d.origin.is_some()).then_some(Landing::Parked));
        }
        self.internal.as_ref().and_then(|d| d.target).map(|target| Landing::Internal { target })
    }
}

/// The rocket as it would be if the drag in progress were released now, landed as the `finish_*` functions do; `None` with no
/// target or when the landing is refused.
pub fn landed(ctx: BuildRef<'_>) -> Option<Rocket> {
    let mut rocket = ctx.doc.rocket().clone();
    let base = ctx.doc.drag_base();
    let ok = if let Some(carry) = &ctx.drag.instance {
        instance_placement(ctx.drag).is_some_and(|at| land_instance(&mut rocket, carry, base, at).is_some())
    } else if let Some(drag) = &ctx.drag.axial {
        match (drag.snap, drag.pod_snap, drag.surface) {
            (Some(node), _, _) => land_on_node(&mut rocket, drag, node, base).is_some(),
            (None, Some((pod, node)), _) => land_in_pod(&mut rocket, drag, pod, node).is_some(),
            (None, None, Some(t)) => land_on_surface(&mut rocket, drag, base, t).is_some(),
            _ => false,
        }
    } else if let Some(drag) = &ctx.drag.radial {
        // A group pulled free and over empty space is removed on release: the rocket as it is, without it.
        drag.target.map_or(drag.detached && drag.origin.is_some(), |t| land_radial(&mut rocket, drag, t))
    } else if let Some(drag) = &ctx.drag.internal {
        drag.target.is_some_and(|t| land_internal(&mut rocket, drag, t, base))
    } else {
        false
    };
    if ok {
        rocket.apply_formulas();
    }
    ok.then_some(rocket)
}

/// Syncs the carry into the context ([`Ctx::in_hand`]), refreshes the landing preview if the landing moved and points the status
/// strip's gauge at the margin on show. The app calls it once after every message.
pub fn sync_shown(ctx: &mut BuildCtx<'_>) {
    ctx.core.in_hand = ctx.drag.in_hand();
    if !ctx.core.in_hand {
        (ctx.drag.copy, ctx.drag.copy_of, ctx.drag.click_held) = (false, None, false);
    }
    refresh_preview(ctx);
    ctx.core.show_margin();
}

fn refresh_preview(ctx: &mut BuildCtx<'_>) {
    let key = ctx.drag.active().then(|| (ctx.doc.revision(), ctx.physics.phase(), ctx.drag.landing()));
    if key == ctx.drag.preview && ctx.preview.carrying() == key.is_some() {
        return;
    }
    let start = Instant::now();
    let landed = key.as_ref().and_then(|(_, _, landing)| landing.as_ref()).and_then(|_| landed(ctx.view()));
    ctx.core.show_preview(key.is_some(), landed.as_ref(), start);
    ctx.drag.preview = key;
}
