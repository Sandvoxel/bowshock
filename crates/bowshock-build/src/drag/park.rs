//! Parking: a part picked up off the rocket and released clear of it is set aside as a ghost beside the rocket, and a parked section
//! is carried back, put at the end, or deleted ([`Rocket::park_stack`]).

use super::*;

/// Parks the axial part in hand as one undo step, `Park <name>` (`Park copy of <name>` for a Ctrl-drag copy, whose settings come with
/// it): one picked up off the rocket, a copy, or a new part from the bin. Its ghost stands where it was let go. Returns whether it was
/// parked; if not the drag is left open.
pub(super) fn park_axial(ctx: &mut BuildCtx<'_>, drag: &Drag) -> bool {
    let (mut part, radials, internals) = match &drag.origin {
        Some(origin) => (origin.part.clone(), origin.radials.clone(), origin.internals.clone()),
        None => {
            let origin =
                if drag.name == items::BAY_NAME { crate::viewport::bay_origin(&drag.kind) } else { bowshock_app_core::render::held::bin_origin(&drag.kind) };
            (Part { kind: drag.kind.clone(), ..origin.part }, origin.radials, origin.internals)
        }
    };
    if drag.origin.is_none() && ctx.drag.free_at.is_none() {
        return false;
    }
    if drag.origin.is_none() && drag.name == items::BAY_NAME {
        part.name = Some(items::BAY_NAME.to_string());
    }
    let at = drop_spot(ctx, part.id);
    let name = part.display_name();
    let base = ctx.doc.drag_base().cloned();
    let parked = ctx.doc.drag_update(|r| r.park_stack(part, radials, internals, at, base.as_ref()));
    finish_park(ctx, parked.is_some(), &name)
}

/// Parks the radial group in hand (pulled free of the rocket, a copy, or new from the bin) as one undo step; see [`park_axial`]. A
/// new group has no tube to stand on: a stand-in copy of the rocket's own, so it comes back as a group to put on any tube.
pub(super) fn park_radial(ctx: &mut BuildCtx<'_>, drag: &RadialDrag) -> bool {
    let base = ctx.doc.drag_base().cloned();
    let base = base.as_ref();
    let rocket_host = |parent: Option<PartId>| {
        let found = parent.and_then(|id| base.and_then(|b| b.part(id))).cloned();
        found.unwrap_or_else(|| stand_in_host(base))
    };
    let Some(origin) = &drag.origin else {
        if ctx.drag.free_at.is_none() {
            return false;
        }
        let at = drop_spot(ctx, 0);
        let host = rocket_host(None);
        let (kind, count, name) = (drag.kind.clone(), drag.count, drag.kind.name().to_string());
        let parked = ctx.doc.drag_update(|r| r.park_new_radial(kind, count, &host, at));
        return finish_park(ctx, parked.is_some(), &name);
    };
    let at = drop_spot(ctx, origin.id);
    let host = rocket_host(Some(origin.parent));
    let name = origin.display_name();
    let parked = ctx.doc.drag_update(|r| r.park_radial(origin.clone(), &host, at, base));
    finish_park(ctx, parked.is_some(), &name)
}

/// Parks a new internal part from the bin let go in the air, on a stand-in tube sized as the one it would go in; see [`park_radial`].
pub(super) fn park_internal(ctx: &mut BuildCtx<'_>, drag: &InternalDrag) -> bool {
    if ctx.drag.free_at.is_none() {
        return false;
    }
    let rocket = ctx.doc.rocket();
    let host = items::host_for(rocket, ctx.selection, items::zone_of(&drag.kind))
        .and_then(|id| rocket.part(id))
        .cloned()
        .unwrap_or_else(|| stand_in_host(Some(rocket)));
    let kind = items::fitted(&drag.kind, host.inner_diameter_at(host.kind.length() / 2.0));
    let at = drop_spot(ctx, 0);
    let name = drag.name.to_string();
    let parked = ctx.doc.drag_update(|r| {
        let id = r.park_new_internal(kind, &host, at)?;
        if drag.name == "Drogue" {
            let mut section = r.take_parked(id)?;
            let mut scratch = section.def.to_rocket();
            if let Some(pid) = scratch.internals().first().map(|p| p.id) {
                scratch.set_name(pid, Some("Drogue".into()));
            }
            if let Ok(def) = AssemblyDef::from_rocket(section.def.identity.clone(), section.def.version, "Drogue", &scratch) {
                section.def = def;
            }
            r.park_again(section, at);
        }
        Some(id)
    });
    finish_park(ctx, parked.is_some(), &name)
}

/// A body tube as wide as the rocket (the default width without one), for a group that stood on no tube.
fn stand_in_host(rocket: Option<&Rocket>) -> Part {
    Part::new(0, PartKind::BodyTube { length: 0.3, diameter: rocket.and_then(|r| r.reference_diameter()).unwrap_or(0.0762) })
}

/// Where the part `id` in hand is set down: where it was let go in the air, else at the station it came from (a copy's original's;
/// a new part's, the aft end of the rocket).
fn drop_spot(ctx: &BuildCtx<'_>, id: PartId) -> ParkAt {
    match ctx.drag.free_at {
        Some(free) => ParkAt { station: f64::from(free.z), side: Some([f64::from(free.x), f64::from(free.y)]) },
        None => {
            let from = ctx.drag.copy_of.unwrap_or(id);
            let station = ctx.doc.drag_base().and_then(|b| b.part_station(from)).unwrap_or_else(|| ctx.doc.rocket().length());
            ParkAt { station, side: None }
        }
    }
}

fn finish_park(ctx: &mut BuildCtx<'_>, parked: bool, name: &str) -> bool {
    if !parked {
        return false;
    }
    let label = if ctx.drag.copy { format!("Park copy of {name}") } else { format!("Park {name}") };
    ctx.doc.rename_drag(&label);
    ctx.doc.end_drag(true);
    ctx.select_one(None);
    let of = if ctx.drag.copy { "a copy of " } else { "" };
    ctx.notify(format!("Parked {of}{name} beside the rocket · drag it back to place it"));
    true
}

/// Puts parked section `id` at the end of the rocket as one undo step, `Unpark <name>`, and selects what it added first. Says why when
/// it cannot go there.
pub fn unpark_at_end(ctx: &mut BuildCtx<'_>, id: ParkedId) {
    if ctx.drag.in_hand() {
        return;
    }
    let Some(name) = ctx.doc.rocket().parked_section(id).map(|p| p.name().to_string()) else { return };
    let added = ctx.doc.edit(&format!("Unpark {name}"), |r| r.unpark(id));
    match added.and_then(|ids| ids.into_iter().min()) {
        Some(first) => ctx.select_one(Some(first)),
        None => ctx.notify(format!("{name} has nowhere to go at the end of the rocket")),
    }
}

/// Deletes parked section `id` as one undo step, `Delete <name>`.
pub fn delete_parked(ctx: &mut BuildCtx<'_>, id: ParkedId) {
    let Some(name) = ctx.doc.rocket().parked_section(id).map(|p| p.name().to_lowercase()) else { return };
    ctx.doc.edit(&format!("Delete parked {name}"), |r| r.delete_parked(id));
    ctx.select_one(None);
}
