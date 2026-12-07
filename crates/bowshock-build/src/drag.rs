//! Drags shared between the parts bin, the viewport and (later) the lanes: a part carried by the cursor that either lands on
//! a target or goes back where it was.
//!
//! The state is [`Drags`], held by the app beside the context and passed to the Build screen with it as a [`BuildCtx`]. A drag
//! starts with [`start_axial`] / [`start_radial`] (from a bin row) or [`grab`] (a part of the rocket picked up); the surface that
//! shows the targets reports them by setting `snap` / `target` on the drag; it ends with [`finish_axial`] / [`finish_radial`] (`drop = true` lands it on its target if it has one) or
//! [`cancel`]. All of it is one undo step through the document's drag support: a cancelled or target-less drag restores the
//! rocket exactly as it was before the drag began.
//!
//! To add another kind of drag (an internal part in the lanes, say) add a field to [`Drags`], a start/finish pair here that
//! wraps `ctx.doc.begin_drag` / `end_drag`, and include it in [`Drags::active`] and [`cancel`].

use std::time::Instant;

use bowshock_model::{
    Anchor, AssemblyDef, AssemblyId, Fit, FragmentKind, InstanceId, InternalKind, InternalPart, Part, PartId, PartKind, Placement, RadialKind, Rocket,
};
use bowshock_sim::from_model::Phase;

use crate::build::parts_bin::items;
use crate::build::{BuildCtx, BuildRef};
use crate::viewport::assembly::{body_of, Drag};
use crate::viewport::pick::{Pick, SurfaceTarget};
use crate::viewport::surface::RadialDrag;
use bowshock_app_core::render::held::{land_carried, restore_motors, Origin};
use bowshock_app_core::{Ctx, Selection};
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
    /// An assembly instance in hand: it rides the carry above that matches its kind (a stack the axial one, a surface assembly the
    /// radial one, an internal assembly the internal one), which the surfaces show and snap as usual; landing it places or moves the
    /// whole instance (see [`InstanceCarry`]).
    pub instance: Option<InstanceCarry>,
    /// Copies a new radial part gets (the parts bin's symmetry footer).
    pub symmetry: u8,
    /// Angle snap for radial parts, degrees (0 for none).
    pub angle_snap: u8,
    /// What the preview of the carry's landing was worked out for (see [`sync_shown`]): `Some` while a part is carried, with the
    /// document's revision, the physics phase and the landing (`None`: no valid target).
    preview: Option<(u64, Phase, Option<Landing>)>,
}

impl Default for Drags {
    fn default() -> Self {
        Drags { axial: None, radial: None, internal: None, lifted: None, instance: None, symmetry: 3, angle_snap: 0, preview: None }
    }
}

impl Drags {
    /// Drops everything in hand after a document was loaded (see [`Ctx::loaded`]); the placement settings stay.
    pub fn reload(&mut self) {
        *self = Drags { symmetry: self.symmetry, angle_snap: self.angle_snap, ..Drags::default() };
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

/// An assembly instance being carried: a new one off the shelf, or one of the rocket picked up by any of its members (whose members
/// are out of the rocket while it is carried, as a picked-up part is).
#[derive(Debug, Clone, PartialEq)]
pub struct InstanceCarry {
    /// The definition it is an instance of.
    pub assembly: AssemblyId,
    /// The instance being moved; `None` for a new one.
    pub moving: Option<InstanceId>,
    /// The library's definition, when the rocket did not hold the assembly: it is added to the rocket for the length of the drag
    /// (so the overlays read it there) and stays only if the instance lands, in the same undo step.
    pub library: Option<AssemblyDef>,
}

/// What the status strip says when an internal assembly's members do not fit the tube they were put in.
pub fn unfit_notice(name: &str, unfit: usize) -> String {
    if unfit == 1 {
        format!("1 part of {name} does not fit this tube")
    } else {
        format!("{unfit} parts of {name} do not fit this tube")
    }
}

/// Starts carrying a new instance of assembly `identity` off the shelf: this rocket's definition, else the library's (which the
/// rocket gets for the drag). Returns whether a carry started: not while something is in hand, not in an assembly document (an
/// assembly holds no assemblies), not for an assembly neither has.
pub fn start_assembly(ctx: &mut BuildCtx<'_>, identity: &AssemblyId) -> bool {
    if ctx.drag.in_hand() || ctx.doc.dragging() || ctx.assembly_doc.is_some() {
        return false;
    }
    let (def, library) = match ctx.doc.rocket().assembly(identity) {
        Some(def) => (def.clone(), None),
        None => match ctx.library.def(identity) {
            Some(def) => (def.clone(), Some(def.clone())),
            None => return false,
        },
    };
    ctx.doc.begin_drag(&format!("Place {}", def.name));
    if let Some(def) = &library {
        if ctx.doc.drag_update(|r| r.add_assembly(def.clone())).is_err() {
            ctx.doc.end_drag(false);
            return false;
        }
    }
    let frag = &def.fragment;
    let started = match def.kind() {
        FragmentKind::Stack => frag.parts().first().map(|p| {
            let kind = p.kind.clone();
            // Held by the middle of the whole fragment.
            let hold = frag.parts().iter().map(|p| p.kind.length()).sum::<f64>() / 2.0;
            ctx.drag.axial =
                Some(Drag { row: None, origin: None, name: kind.name(), kind, snap: None, pod_snap: None, surface: None, count: ctx.drag.symmetry, hold });
        }),
        FragmentKind::Surface => frag.radials().first().map(|r| {
            ctx.drag.radial = Some(RadialDrag { row: None, kind: r.kind.clone(), count: r.count, origin: None, target: None, detached: false });
        }),
        FragmentKind::Internal => frag.internals().first().map(|i| {
            ctx.drag.internal = Some(InternalDrag { row: None, name: i.kind.name(), kind: i.kind.clone(), origin: None, target: None });
        }),
    };
    if started.is_none() {
        ctx.doc.end_drag(false);
        return false;
    }
    ctx.drag.instance = Some(InstanceCarry { assembly: def.identity.clone(), moving: None, library });
    true
}

/// Picks up assembly instance `instance` by its member `primary`: the whole instance is selected, its members come out of the rocket
/// (one undo step, `Move <name>`, opens) and it is carried by the carry of its kind, `primary` (or the first member of that class)
/// standing for it under the cursor.
pub fn grab_instance(ctx: &mut BuildCtx<'_>, instance: InstanceId, primary: PartId, hold: Option<f64>) {
    if ctx.drag.in_hand() {
        return;
    }
    let rocket = ctx.doc.rocket();
    let Some(def) = rocket.instance(instance).and_then(|i| rocket.assembly(&i.assembly)).cloned() else { return };
    let members = rocket.members(instance);
    let pick = |ok: &dyn Fn(PartId) -> bool| if ok(primary) { Some(primary) } else { members.iter().copied().find(|&m| ok(m)) };
    let base = rocket.clone();
    ctx.select_one(Some(primary));
    let carried = match def.kind() {
        FragmentKind::Stack => pick(&|id| base.part(id).is_some()).and_then(|id| {
            let part = base.part(id)?.clone();
            let radials = base.radials().iter().filter(|r| r.parent == id).cloned().collect();
            let internals = base.internals().iter().filter(|i| i.parent == id).cloned().collect();
            let kind = part.kind.clone();
            // Held where it was grabbed: that part's offset from the instance's first part is added.
            let before: f64 = base.parts().iter().take_while(|p| p.id != id).filter(|p| members.contains(&p.id)).map(|p| p.kind.length()).sum();
            Some(Drag {
                row: None,
                name: kind.name(),
                hold: before + Drag::held(&kind, hold),
                kind,
                snap: None,
                pod_snap: None,
                surface: None,
                count: ctx.drag.symmetry,
                origin: Some(Origin { part, radials, internals }),
            })
        }),
        _ => None,
    };
    let radial = (def.kind() == FragmentKind::Surface).then(|| pick(&|id| base.radial(id).is_some()).and_then(|id| base.radial(id).cloned())).flatten();
    let internal = (def.kind() == FragmentKind::Internal).then(|| pick(&|id| base.internal(id).is_some()).and_then(|id| base.internal(id).cloned())).flatten();
    if carried.is_none() && radial.is_none() && internal.is_none() {
        return;
    }
    ctx.doc.begin_drag(&format!("Move {}", def.name));
    if ctx.doc.drag_update(|r| r.delete_instance(instance)).is_err() {
        ctx.doc.end_drag(false);
        return;
    }
    ctx.drag.axial = carried;
    ctx.drag.radial = radial.map(|r| RadialDrag { row: None, kind: r.kind.clone(), count: r.count, origin: Some(r), target: None, detached: false });
    ctx.drag.internal = internal.map(|i| InternalDrag { row: None, name: i.kind.name(), kind: i.kind.clone(), origin: Some(i), target: None });
    ctx.drag.instance = Some(InstanceCarry { assembly: def.identity, moving: Some(instance), library: None });
}

/// Where the instance in hand would go, from the target its carry has now.
fn instance_placement(drags: &Drags) -> Option<Placement> {
    if let Some(d) = &drags.axial {
        return match (d.snap, d.pod_snap) {
            (Some(index), _) => Some(Placement::Stack { pod: None, index }),
            (None, Some((pod, index))) => Some(Placement::Stack { pod: Some(pod), index }),
            _ => None,
        };
    }
    if let Some(t) = drags.radial.as_ref().and_then(|d| d.target) {
        return Some(Placement::Surface { host: t.parent, offset: t.offset, angle: t.angle });
    }
    drags.internal.as_ref().and_then(|d| d.target).map(|t| Placement::Internal { host: t.parent, offset: t.offset })
}

/// Lands the instance in hand at `at`: a new one is placed into `r` (the rocket as it is during the drag); one being moved is moved
/// in `base`, the rocket as it was before it was picked up, which then becomes `r`. How its members fit; `None` when refused.
fn land_instance(r: &mut Rocket, carry: &InstanceCarry, base: Option<&Rocket>, at: Placement) -> Option<Fit> {
    match carry.moving {
        Some(instance) => {
            let mut work = base?.clone();
            let fit = work.move_instance(instance, at).ok()?;
            *r = work;
            Some(fit)
        }
        None => r.place(&carry.assembly, at).ok().map(|p| p.fit),
    }
}

/// Ends the carry of an instance: lands it on its carry's target if `drop`, else the rocket goes back exactly as it was (a new
/// instance's library definition goes with it).
fn finish_instance(ctx: &mut BuildCtx<'_>, drop: bool) {
    let Some(carry) = ctx.drag.instance.take() else { return };
    let at = if drop { instance_placement(ctx.drag) } else { None };
    (ctx.drag.axial, ctx.drag.radial, ctx.drag.internal) = (None, None, None);
    let base = ctx.doc.drag_base().cloned();
    let name = ctx.doc.rocket().assembly(&carry.assembly).map(|d| d.name.clone()).unwrap_or_default();
    let primary = ctx.selection.part();
    let fit = at.and_then(|at| ctx.doc.drag_update(|r| land_instance(r, &carry, base.as_ref(), at)));
    ctx.doc.end_drag(fit.is_some());
    let Some(fit) = fit else { return };
    if !fit.unfit.is_empty() {
        ctx.notify(unfit_notice(&name, fit.unfit.len()));
    }
    let rocket = ctx.doc.rocket();
    let select = match carry.moving {
        Some(instance) => primary.filter(|&p| rocket.instance_of(p).is_some_and(|i| i.id == instance)).or_else(|| rocket.members(instance).first().copied()),
        None => rocket.instances().last().and_then(|i| rocket.members(i.id).first().copied()),
    };
    ctx.select_one(select);
}

/// Names a part just added `Body tube 2`, `Body tube 3`, ... when another part of the rocket already has its name, so two parts never
/// read the same in the lanes, the Inspector and the tooltips. The first of a name keeps the plain name; a part with a name of its
/// own (or none taken) is left alone.
pub fn number_new(rocket: &mut Rocket, id: PartId) {
    let Some(name) = rocket.kind_of(id).map(|p| p.name()) else { return };
    let taken: Vec<String> = rocket.ids().into_iter().filter(|&other| other != id).filter_map(|other| rocket.kind_of(other).map(|p| p.name())).collect();
    if !taken.contains(&name) {
        return;
    }
    let numbered = (2..).map(|n| format!("{name} {n}")).find(|candidate| !taken.contains(candidate));
    rocket.set_name(id, numbered);
}

/// Selects the part a drop added (the first id the rocket did not have in `before`), so the Inspector shows it at once.
fn select_added(ctx: &mut BuildCtx<'_>, before: &[PartId]) {
    let added = ctx.doc.rocket().ids().into_iter().find(|id| !before.contains(id));
    if added.is_some() {
        ctx.select_one(added);
    }
}

/// Puts `kind` into `rocket` at attach node `index` (matched to its neighbours). With `origin` the part comes back exactly as
/// it was (material, finish, overrides), only with the matched geometry. Returns the matched kind when it was placed.
fn insert_part(rocket: &mut Rocket, index: usize, kind: &PartKind, origin: Option<&Part>, bay: bool) -> Option<PartKind> {
    let matched = rocket.matched(index, kind);
    let placed = match origin {
        Some(part) => rocket.restore(index, Part { kind: matched.clone(), ..part.clone() }).is_ok(),
        // An avionics bay at a nose cone's joint is a bay coupler alone, with no switch band.
        None if bay && items::make_nose_bay(rocket, index) => return Some(kind.clone()),
        None => rocket
            .insert(index, kind.clone())
            .map(|id| {
                number_new(rocket, id);
                if bay {
                    items::make_avionics_bay(rocket, id);
                }
            })
            .is_ok(),
    };
    placed.then_some(matched)
}

/// [`insert_part`] into the stack of pod `pod`.
fn insert_in_pod(rocket: &mut Rocket, pod: PartId, index: usize, kind: &PartKind, origin: Option<&Part>) -> Option<PartKind> {
    let matched = rocket.matched_in_pod(pod, index, kind);
    let placed = match origin {
        Some(part) => rocket.restore_in_pod(pod, index, Part { kind: matched.clone(), ..part.clone() }).is_ok(),
        None => rocket.insert_in_pod(pod, index, kind.clone()).map(|id| number_new(rocket, id)).is_ok(),
    };
    placed.then_some(matched)
}

/// The status message for a part whose diameter was changed to fit its neighbours, if it was.
fn matched_notice(asked: &PartKind, matched: &PartKind, units: UnitSystem) -> Option<String> {
    let differs = |a: f64, b: f64| (a - b).abs() > 1e-9;
    if !differs(matched.fore_diameter(), asked.fore_diameter()) && !differs(matched.aft_diameter(), asked.aft_diameter()) {
        return None;
    }
    let diameter =
        if differs(matched.fore_diameter(), asked.fore_diameter()) && matched.fore_diameter() > 0.0 { matched.fore_diameter() } else { matched.aft_diameter() };
    Some(format!("Diameter matched to {} {}", ui::len(diameter, units), ui::len_unit(units)))
}

/// Inserts `kind` at attach node `index` as one undo step (a click on a bin row). A new part also frames the rocket.
pub fn place(ctx: &mut BuildCtx<'_>, index: usize, kind: PartKind) -> bool {
    place_as(ctx, index, kind, false)
}

/// [`place`] for the avionics bay: the switch band `kind` with its bay coupler ([`items::make_avionics_bay`]), or at a nose cone's joint the bay coupler alone ([`items::make_nose_bay`]), selected.
pub fn place_bay(ctx: &mut BuildCtx<'_>, index: usize, kind: PartKind) -> bool {
    let before = ctx.doc.rocket().ids();
    let placed = place_as(ctx, index, kind, true);
    if placed {
        select_added(ctx, &before);
    }
    placed
}

fn place_as(ctx: &mut BuildCtx<'_>, index: usize, kind: PartKind, bay: bool) -> bool {
    let name = if bay { items::BAY_NAME } else { kind.name() };
    let placed = ctx.doc.edit(&format!("Add {}", name.to_lowercase()), |r| insert_part(r, index, &kind, None, bay));
    if let Some(matched) = &placed {
        if let Some(message) = matched_notice(&kind, matched, ctx.units) {
            ctx.notify(message);
        }
        ctx.camera_fit = true;
    }
    placed.is_some()
}

/// [`place`] into the stack of pod `pod` (a click on a bin row with a part of that pod selected).
pub fn place_in_pod(ctx: &mut BuildCtx<'_>, pod: PartId, index: usize, kind: PartKind) -> bool {
    let name = kind.name();
    let placed = ctx.doc.edit(&format!("Add {}", name.to_lowercase()), |r| insert_in_pod(r, pod, index, &kind, None));
    if let Some(matched) = &placed {
        if let Some(message) = matched_notice(&kind, matched, ctx.units) {
            ctx.notify(message);
        }
        ctx.camera_fit = true;
    }
    placed.is_some()
}

/// Starts carrying a new axial part from bin row `row`.
pub fn start_axial(ctx: &mut BuildCtx<'_>, row: usize, name: &'static str, kind: PartKind) {
    ctx.doc.begin_drag(&format!("Add {}", name.to_lowercase()));
    let count = ctx.drag.symmetry;
    let hold = Drag::held(&kind, None);
    ctx.drag.axial = Some(Drag { row: Some(row), origin: None, name, kind, snap: None, pod_snap: None, surface: None, count, hold });
}

/// Starts carrying a new radial part from bin row `row`.
pub fn start_radial(ctx: &mut BuildCtx<'_>, row: usize, kind: RadialKind) {
    ctx.doc.begin_drag(&format!("Add {}", kind.name().to_lowercase()));
    // A pod from the bin is sized for this rocket.
    let kind = if kind.is_pod() { ctx.doc.rocket().default_pod() } else { kind };
    let count = ctx.drag.symmetry;
    ctx.drag.radial = Some(RadialDrag { row: Some(row), kind, count, origin: None, target: None, detached: false });
}

/// Picks up a part of the rocket: an axial part comes out of the rocket with the radial and internal parts it carries (held
/// `hold` metres behind its fore face, else by its middle); a radial part comes out whole. Nothing happens while another drag is
/// in progress.
pub fn grab(ctx: &mut BuildCtx<'_>, pick: Pick, hold: Option<f64>) {
    if ctx.drag.active() {
        return;
    }
    // The stand-in host of an assembly document stays where it is; a member of an instance picks the whole instance up.
    if ctx.doc.rocket().stand_in() == Some(pick.id()) {
        crate::assembly::refuse_member(ctx, pick.id());
        return;
    }
    if let Some(instance) = ctx.doc.rocket().instance_of(pick.id()).map(|i| i.id) {
        grab_instance(ctx, instance, pick.id(), hold);
        return;
    }
    // A part picked out of a multi-selection keeps the selection (released over the shelf, the selection is what is grouped).
    let keep = ctx.selected_parts().contains(&pick.id());
    // A single-part pod is that part with copies: picking its part up moves the part (it leaves the pod, which goes with it).
    let single = match pick {
        Pick::Axial(id) => ctx.doc.rocket().pod_of(id).filter(|p| p.kind.pod_body().is_some_and(|b| b.parts().len() == 1)).map(|p| (id, p.id, p.count)),
        _ => None,
    };
    if let Some((id, pod, count)) = single {
        ctx.doc.begin_drag("Move part");
        let taken = ctx.doc.drag_update(|r| {
            let radial = r.remove_radial(pod)?;
            let body = radial.kind.pod_body()?;
            Some(Origin { part: body.parts().first()?.clone(), radials: body.radials().to_vec(), internals: body.internals().to_vec() })
        });
        match taken {
            Some(origin) => {
                ctx.selection = Selection::Part(id);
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
            ctx.doc.begin_drag("Move part");
            let taken = ctx.doc.drag_update(|r| {
                r.index_of(id)?;
                let radials = r.take_radials(id);
                let internals = r.take_internals(id);
                let part = r.remove(id)?;
                Some(Origin { part, radials, internals })
            });
            match taken {
                Some(origin) => {
                    if !keep {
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
            ctx.doc.begin_drag("Move part");
            match ctx.doc.drag_update(|r| r.remove_radial(id)) {
                Some(radial) => {
                    if !keep {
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
    if let Some(matched) = &placed {
        if let Some(message) = matched_notice(&drag.kind, matched, ctx.units) {
            ctx.notify(message);
        }
        // A part from the bin frames the rocket; one that was moved leaves the camera where the user put it.
        ctx.camera_fit |= drag.origin.is_none();
    }
    let landed = ctx.doc.end_drag(placed.is_some());
    // A part from the bin is selected where it landed; one that was moved stays selected as it was.
    if landed && placed.is_some() && drag.origin.is_none() {
        select_added(ctx, &before);
    }
}

/// Ends the radial drag: lands it on its surface target if `drop`, else abandons it. A group picked up from the rocket that is
/// not landed goes back as it was, except one pulled free of the rocket (`detached`) and released over empty space: that is
/// removed (one undo step, with a notice).
pub fn finish_radial(ctx: &mut BuildCtx<'_>, drop: bool) {
    if ctx.drag.instance.is_some() && ctx.drag.radial.is_some() {
        finish_instance(ctx, drop);
        return;
    }
    let Some(drag) = ctx.drag.radial.take() else {
        return;
    };
    let before = ctx.doc.rocket().ids();
    let placed = match (drop, drag.target) {
        (true, Some(t)) => ctx.doc.drag_update(|r| land_radial(r, &drag, t)),
        _ => false,
    };
    if drop && !placed && drag.target.is_none() && drag.detached && drag.origin.is_some() {
        let name = drag.kind.name();
        ctx.doc.rename_drag(&format!("Remove {}", name.to_lowercase()));
        if ctx.doc.end_drag(true) {
            ctx.select_one(None);
            ctx.notify(format!("Removed {name} · Undo brings it back"));
        }
        return;
    }
    let landed = ctx.doc.end_drag(placed);
    if landed && placed && drag.origin.is_none() {
        select_added(ctx, &before);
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

/// Lands the carried axial part over a tube's side as a pod (the part, with what stands on and in it, ids kept if it came from
/// the rocket); the id of the part inside the pod. `base` is the rocket as it was when the drag began.
fn land_on_surface(r: &mut Rocket, drag: &Drag, base: Option<&Rocket>, t: SurfaceTarget) -> Option<PartId> {
    let body = body_of(drag);
    let pod = match &drag.origin {
        Some(_) => r.attach_pod_keeping_ids(t.parent, t.offset, t.angle, drag.count, body).ok()?,
        None => {
            let pod = r.attach_radial(t.parent, t.offset, t.angle, drag.count, RadialKind::Pod { gap: 0.0, body }).ok()?;
            number_new(r, pod);
            pod
        }
    };
    if let Some(base) = base {
        restore_motors(r, base);
    }
    let part = r.radial(pod)?.kind.pod_body()?.parts().first().map(|p| p.id)?;
    if drag.origin.is_none() {
        number_new(r, part);
    }
    Some(part)
}

/// Lands the carried axial part on attach node `node`, with what it carried; the matched kind.
fn land_on_node(r: &mut Rocket, drag: &Drag, node: usize, base: Option<&Rocket>) -> Option<PartKind> {
    match &drag.origin {
        // The parts it carried go back on it, wherever it landed (the ghost shows the same: see `land_carried`).
        Some(origin) => land_carried(r, node, &drag.kind, origin, base),
        None => insert_part(r, node, &drag.kind, None, drag.name == items::BAY_NAME),
    }
}

/// Lands the carried axial part on node `node` of pod `pod`'s stack; the matched kind.
fn land_in_pod(r: &mut Rocket, drag: &Drag, pod: PartId, node: usize) -> Option<PartKind> {
    // The avionics bay goes in the core stack only.
    if drag.name == items::BAY_NAME {
        return None;
    }
    let matched = insert_in_pod(r, pod, node, &drag.kind, drag.origin.as_ref().map(|o| &o.part));
    if let (Some(_), Some(origin)) = (&matched, &drag.origin) {
        r.restore_radials(origin.radials.clone());
        r.restore_internals(origin.internals.clone());
    }
    matched
}

/// Lands the carried radial part on `t`.
fn land_radial(r: &mut Rocket, drag: &RadialDrag, t: SurfaceTarget) -> bool {
    match &drag.origin {
        Some(origin) => {
            let moved = bowshock_model::RadialPart { kind: drag.kind.clone(), parent: t.parent, offset: t.offset, angle: t.angle, ..origin.clone() };
            // A new count re-spaces the group: the overrides and letters of its copies are dropped, as by any count change.
            r.restore_radial(moved).is_ok() && (drag.count == origin.count || r.set_radial(origin.id, drag.kind.clone(), drag.count))
        }
        // New fins over a motor mount are glued to it through the wall (the common build); the inspector's tab toggle undoes it.
        None => r
            .attach_radial(t.parent, t.offset, t.angle, drag.count, drag.kind.clone())
            .map(|id| {
                r.set_fin_tab_to_motor_mount(id);
                number_new(r, id);
            })
            .is_ok(),
    }
}

/// Lands the carried internal part on `t`, its motors back with it.
fn land_internal(r: &mut Rocket, drag: &InternalDrag, t: InternalTarget, base: Option<&Rocket>) -> bool {
    let ok = match &drag.origin {
        Some(part) => r.restore_internal(InternalPart { parent: t.parent, offset: t.offset, ..part.clone() }).is_ok(),
        None => match r.attach_internal(t.parent, t.offset, drag.kind.clone()) {
            Ok(id) => {
                // A new part is placed from the end of its body part it is nearer to (a motor mount always from the bottom).
                let length = r.part(t.parent).map_or(0.0, |p| p.kind.length());
                let aft = drag.kind.is_motor_mount() || t.offset + drag.kind.extent() / 2.0 > length / 2.0;
                r.set_anchor(id, if aft { Anchor::Bottom } else { Anchor::Top });
                if drag.name == crate::build::parts_bin::items::EBAY_NAME {
                    crate::build::parts_bin::items::make_ebay(r, id);
                }
                number_new(r, id);
                if drag.name == items::COUPLER_NAME {
                    items::fit_coupler_to_nose(r, id);
                }
                true
            }
            Err(_) => false,
        },
    };
    if let (true, Some(base)) = (ok, base) {
        restore_motors(r, base);
    }
    ok
}

/// Where the carried part would land now: compared between frames so the preview is only worked out when it moved.
#[derive(Debug, Clone, PartialEq)]
pub enum Landing {
    /// An axial part: on a node of the stack, in a pod's stack, or on a tube's side.
    Axial { snap: Option<usize>, pod_snap: Option<(PartId, usize)>, surface: Option<SurfaceTarget>, count: u8 },
    /// A radial part on a tube's surface.
    Radial { target: SurfaceTarget, count: u8 },
    /// A radial group pulled free of the rocket and over empty space: released, it is removed.
    Removed,
    /// An internal part inside an airframe part.
    Internal { target: InternalTarget },
}

impl Drags {
    /// Where the part carried now would land; `None` when nothing is carried or the carried part has no target (it would go
    /// back, so the rocket would not change).
    pub fn landing(&self) -> Option<Landing> {
        if let Some(d) = &self.axial {
            return (d.snap.is_some() || d.pod_snap.is_some() || d.surface.is_some()).then_some(Landing::Axial {
                snap: d.snap,
                pod_snap: d.pod_snap,
                surface: d.surface,
                count: d.count,
            });
        }
        if let Some(d) = &self.radial {
            return d.target.map(|target| Landing::Radial { target, count: d.count }).or((d.detached && d.origin.is_some()).then_some(Landing::Removed));
        }
        self.internal.as_ref().and_then(|d| d.target).map(|target| Landing::Internal { target })
    }
}

/// The rocket as it would be if the drag in progress were released now: the document's rocket (the carried part is out of it)
/// with the part landed on its target, exactly as [`finish_axial`], [`finish_radial`] and [`finish_internal`] land it. `None`
/// when there is no target or the landing is refused.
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

/// Tells the context what the rest of the app needs to know of the carry ([`Ctx::in_hand`]), works out the preview of the carried
/// part's landing if the landing changed since the last time, and points the status strip's gauge at the margin on show. The app
/// calls it once after every message.
pub fn sync_shown(ctx: &mut BuildCtx<'_>) {
    ctx.core.in_hand = ctx.drag.in_hand();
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

/// Abandons whichever drag is in progress (an internal part carried along the rocket goes back where it was).
pub fn cancel(ctx: &mut BuildCtx<'_>) {
    finish_axial(ctx, false);
    finish_radial(ctx, false);
    finish_internal(ctx, false);
    if ctx.drag.lifted.take().is_some() {
        ctx.doc.end_drag(false);
    }
}

/// What a press or a release of the left button is, to a part in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    /// The button went up (the end of a drag).
    Release,
    /// The button went down (a click, with a part held and no button down).
    Press,
}

/// Where a [`Gesture`] happened, as far as a carried part is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    /// Over a surface that shows targets and set the part's target (the viewport, Station Lanes).
    Surface,
    /// Over the parts bin (the part list, not its shelf).
    Bin,
    /// Over the saved shelf at the foot of the parts bin.
    Shelf,
    /// Anywhere else.
    Elsewhere,
}

/// The one decision point for what a button does to a part in hand; every place that sees a release (the viewport's overlays, the
/// lanes, the parts bin, the window's root) or a click (the viewport, the lanes, the bin) reports it here.
///
/// * **Drag and drop** (`ctx.click_to_place` off): the release ends the carry. Over a surface it lands the part on its target (no
///   target: it goes back as it was); over the bin it is deleted or discarded ([`drop_on_bin`]); anywhere else it goes back. A
///   press does nothing.
/// * **Click to place**: the release does nothing, the part stays in hand and follows the cursor. A press over a surface lands
///   the part if it has a target the model accepts (else nothing happens and it stays in hand); a press over the bin is the bin
///   drop; a press elsewhere is not reported.
pub fn end_carry(ctx: &mut BuildCtx<'_>, gesture: Gesture, over: Over) {
    if !ctx.drag.in_hand() {
        return;
    }
    match (ctx.click_to_place, gesture, over) {
        (false, Gesture::Press, _) | (true, Gesture::Release, _) => {}
        (_, _, Over::Bin) => drop_on_bin(ctx),
        (_, _, Over::Shelf) => drop_on_shelf(ctx),
        (false, _, Over::Surface) => finish(ctx, true),
        (false, _, Over::Elsewhere) => cancel(ctx),
        (true, _, Over::Surface) => {
            // A group pulled free over empty space would be removed by a release; a click there does nothing (the bin deletes).
            let target = ctx.drag.landing().is_some_and(|l| l != Landing::Removed);
            if target && landed(ctx.view()).is_some() {
                finish(ctx, true);
            }
        }
        (true, _, Over::Elsewhere) => {}
    }
}

/// Where the cursor is as far as the bin is concerned: over its shelf, over the rest of it, or neither (`None`).
pub fn over_bin_or_shelf(ctx: &Ctx) -> Option<Over> {
    if ctx.over_shelf {
        Some(Over::Shelf)
    } else if ctx.over_bin {
        Some(Over::Bin)
    } else {
        None
    }
}

/// The part picked up off the rocket that is in hand (the carried part's id), if the thing in hand came from the rocket.
fn picked(ctx: &BuildCtx<'_>) -> Option<PartId> {
    ctx.drag
        .axial
        .as_ref()
        .and_then(|d| d.origin.as_ref().map(|o| o.part.id))
        .or_else(|| ctx.drag.radial.as_ref().and_then(|d| d.origin.as_ref().map(|o| o.id)))
        .or_else(|| ctx.drag.internal.as_ref().and_then(|d| d.origin.as_ref().map(|o| o.id)))
        .or(ctx.drag.lifted)
}

/// Something in hand is released over (or, clicking to place, clicked on) the saved shelf: it is *saved*. An instance is already
/// saved, so it goes back where it was (or, new off the shelf, back to the shelf); parts picked up off the rocket go back and are
/// grouped in place as Cmd/Ctrl+G groups them (the selection, when the carried part is in it, else that part), one undo step; a part
/// from the bin is put back.
fn drop_on_shelf(ctx: &mut BuildCtx<'_>) {
    if let Some(carry) = ctx.drag.instance.clone() {
        cancel(ctx);
        if carry.moving.is_some() {
            let name = ctx.doc.rocket().assembly(&carry.assembly).map(|d| d.name.clone()).unwrap_or_default();
            ctx.notify(format!("{name} is already saved"));
        }
        return;
    }
    let picked = picked(ctx);
    cancel(ctx);
    let Some(id) = picked else { return };
    if ctx.assembly_doc.is_some() {
        ctx.notify("An assembly cannot hold another assembly");
        return;
    }
    let selected = ctx.selected_parts();
    let ids = if selected.contains(&id) { selected } else { vec![id] };
    let name = crate::assembly::default_name(ctx.doc.rocket());
    crate::assembly::group(ctx, &ids, &name);
}

/// Ends whichever drag is in progress, landing it on its target if `drop`.
fn finish(ctx: &mut BuildCtx<'_>, drop: bool) {
    finish_axial(ctx, drop);
    finish_radial(ctx, drop);
    finish_internal(ctx, drop);
}

/// A carried part is released over (or, clicking to place, clicked on) the parts bin. A part picked up off the rocket is deleted
/// with everything it carries, exactly as Delete would delete it ([`delete_parts`]: one undo step, `Delete part`, which brings the
/// rocket back as it was); a part from the bin is discarded, with no change to the document and no undo step.
fn drop_on_bin(ctx: &mut BuildCtx<'_>) {
    // An instance picked up off the rocket is deleted whole (its definition stays on the shelf); a new one is put back.
    if let Some(carry) = ctx.drag.instance.clone() {
        cancel(ctx);
        if let Some(instance) = carry.moving {
            crate::assembly::delete_instance(ctx, instance);
        }
        return;
    }
    let picked = picked(ctx);
    // The drag's own step is abandoned: the rocket is exactly as it was before the part was lifted, and the deletion is a step of
    // its own on top of that.
    cancel(ctx);
    if let Some(id) = picked {
        delete_parts(ctx, &[id]);
    }
}

/// Ends the carry of an internal part along the rocket (the manipulation overlay's `Edit::Carry`: the part moves inside the rocket
/// as a live edit): placed where it is as one undo step, or, with the cursor over the parts bin, deleted ([`drop_on_bin`]).
pub fn end_lifted(ctx: &mut BuildCtx<'_>) {
    if ctx.over_bin {
        drop_on_bin(ctx);
    } else {
        ctx.drag.lifted = None;
        ctx.doc.end_drag(true);
    }
}

/// Deletes every selected part (an axial part takes its radial and internal parts with it; a radial part is a whole group) as
/// one undo step.
pub fn delete_selection(ctx: &mut BuildCtx<'_>) {
    if ctx.drag.active() {
        return;
    }
    let ids = ctx.selected_parts();
    if ids.is_empty() {
        return;
    }
    // Members go only with their whole instance (Delete on a selected instance, see `assembly::delete_instance`).
    if let Some(&member) = ids.iter().find(|&&id| ctx.is_member(id)) {
        crate::assembly::refuse_member(ctx, member);
        return;
    }
    delete_parts(ctx, &ids);
}

/// Deletes `ids` as one undo step (`Delete part`, or `Delete n parts`) and clears the selection: what Delete, the part menu's
/// Delete and a part dropped on the parts bin all do.
fn delete_parts(ctx: &mut BuildCtx<'_>, ids: &[PartId]) {
    let label = if ids.len() > 1 { format!("Delete {} parts", ids.len()) } else { "Delete part".to_string() };
    ctx.doc.edit(&label, |r| ids.iter().for_each(|id| remove_any(r, *id)));
    ctx.select_one(None);
}

/// Removes the part `id` of whatever class it is.
fn remove_any(rocket: &mut Rocket, id: PartId) {
    if rocket.remove(id).is_none() && rocket.remove_radial(id).is_none() {
        rocket.remove_internal(id);
    }
}

/// Slides the separation of stage `stage` to the joint just aft of airframe part `joint` (`None`: the automatic joint), live.
/// The first call opens the drag's one undo step, `Move separation`, and selects the separation; [`finish_separation`] ends it.
pub fn move_separation(ctx: &mut BuildCtx<'_>, stage: usize, joint: Option<PartId>) {
    ctx.doc.begin_drag("Move separation");
    ctx.doc.drag_update(|r| r.set_separation_joint(stage, joint));
    ctx.selection = Selection::Separation(stage);
}

/// Ends a [`move_separation`] drag: `commit` keeps it as one undo step, otherwise the rocket goes back as it was.
pub fn finish_separation(ctx: &mut BuildCtx<'_>, commit: bool) {
    ctx.doc.end_drag(commit);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tube with a 54 mm motor mount under its aft 300 mm.
    fn rocket() -> (Rocket, PartId) {
        let mut r = Rocket::default();
        let tube = r.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let mount = InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 };
        r.attach_internal(tube, 0.2, mount).unwrap();
        (r, tube)
    }

    fn drag(kind: RadialKind) -> RadialDrag {
        RadialDrag { row: None, kind, count: 3, origin: None, target: None, detached: false }
    }

    /// New fins dropped over a motor mount are glued to it through the wall (the common build); fins elsewhere, and lugs, get no tab.
    #[test]
    fn new_fins_over_a_motor_mount_get_a_through_the_wall_tab_to_it() {
        let (mut r, tube) = rocket();
        let fin = RadialKind::FinSet { root_chord: 0.2, tip_chord: 0.08, span: 0.08, sweep: 0.08, thickness: 0.004 };
        let over = SurfaceTarget { parent: tube, offset: 0.25, angle: 0.0, copy: 0 };
        assert!(land_radial(&mut r, &drag(fin.clone()), over));
        let placed = r.radials().last().unwrap();
        let tab = placed.tab.expect("a tab to the mount");
        assert!((tab.height - 0.023).abs() < 1e-12 && (tab.length - 0.2).abs() < 1e-12 && tab.position.abs() < 1e-12, "{tab:?}");
        // Ahead of the mount: no tab. A lug never has one.
        let ahead = SurfaceTarget { parent: tube, offset: 0.0, angle: 0.0, copy: 0 };
        assert!(land_radial(&mut r, &drag(fin), ahead));
        assert!(r.radials().last().unwrap().tab.is_none());
        assert!(land_radial(&mut r, &drag(RadialKind::LaunchLug { length: 0.05, diameter: 0.01 }), over));
        assert!(r.radials().last().unwrap().tab.is_none());
    }
}
