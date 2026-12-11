//! Assembly instances carried off the shelf or picked up off the rocket.

use super::*;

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

/// Starts carrying a new instance of assembly `identity` off the shelf (this rocket's definition, else the library's). Returns
/// whether a carry started: not while something is in hand, in an assembly document, or for an unknown assembly.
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

/// Picks up assembly instance `instance` by member `primary`: the whole instance is selected, its members leave the rocket (one
/// undo step, `Move <name>`) and `primary` (or the first member of its class) stands for it under the cursor.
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
pub(super) fn instance_placement(drags: &Drags) -> Option<Placement> {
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
pub(super) fn land_instance(r: &mut Rocket, carry: &InstanceCarry, base: Option<&Rocket>, at: Placement) -> Option<Fit> {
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
pub(super) fn finish_instance(ctx: &mut BuildCtx<'_>, drop: bool) {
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
