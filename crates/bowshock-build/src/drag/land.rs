//! Landing a carried part on its target in a rocket.

use super::*;

/// Lands the carried axial part over a tube's side as a pod (the part, with what stands on and in it, ids kept if it came from
/// the rocket); the id of the part inside the pod. `base` is the rocket as it was when the drag began.
pub(super) fn land_on_surface(r: &mut Rocket, drag: &Drag, base: Option<&Rocket>, t: SurfaceTarget) -> Option<PartId> {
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
pub(super) fn land_on_node(r: &mut Rocket, drag: &Drag, node: usize, base: Option<&Rocket>) -> Option<PartKind> {
    match &drag.origin {
        // The parts it carried go back on it, wherever it landed (the ghost shows the same: see `land_carried`).
        Some(origin) => land_carried(r, node, &drag.kind, origin, base),
        None => insert_part(r, node, &drag.kind, None, drag.name == items::BAY_NAME),
    }
}

/// Lands the carried axial part on node `node` of pod `pod`'s stack; the matched kind.
pub(super) fn land_in_pod(r: &mut Rocket, drag: &Drag, pod: PartId, node: usize) -> Option<PartKind> {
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
pub(super) fn land_radial(r: &mut Rocket, drag: &RadialDrag, t: SurfaceTarget) -> bool {
    // Rail buttons and lugs land in line with the ones already there (the carried one is out of the rocket).
    let t = SurfaceTarget { angle: r.rail_snapped(&drag.kind, t.angle), ..t };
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
pub(super) fn land_internal(r: &mut Rocket, drag: &InternalDrag, t: InternalTarget, base: Option<&Rocket>) -> bool {
    let ok = match &drag.origin {
        Some(part) => r.restore_internal(InternalPart { parent: t.parent, offset: t.offset, ..part.clone() }).is_ok(),
        None => match r.attach_internal(t.parent, t.offset, drag.kind.clone()) {
            Ok(id) => {
                // A new part is placed from the end of its body part it is nearer to (a motor mount always from the bottom).
                let length = r.part(t.parent).map_or(0.0, |p| p.kind.length());
                let aft = drag.kind.is_motor_mount() || t.offset + drag.kind.extent() / 2.0 > length / 2.0;
                r.set_anchor(id, if aft { Anchor::Bottom } else { Anchor::Top });
                if drag.name == "Drogue" {
                    r.set_name(id, Some("Drogue".into()));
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
