//! Ending a carry: drops on the bin and shelf, deletion and separation moves.

use super::*;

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

/// The one decision point for what a button does to a part in hand; every release or click that matters reports here.
/// Drag and drop: a release ends the carry (surface target, bin or back). Click to place: a press over a surface lands the part, over the bin drops it.
pub fn end_carry(ctx: &mut BuildCtx<'_>, gesture: Gesture, over: Over) {
    if !ctx.drag.in_hand() {
        return;
    }
    let click = ctx.settings.click_to_place || ctx.drag.click_held;
    match (click, gesture, over) {
        (false, Gesture::Press, _) | (true, Gesture::Release, _) => {}
        (_, _, Over::Bin) => drop_on_bin(ctx),
        (_, _, Over::Shelf) => drop_on_shelf(ctx),
        (false, _, Over::Surface) => finish(ctx, true),
        (false, _, Over::Elsewhere) => cancel(ctx),
        (true, _, Over::Surface) => {
            let landing = ctx.drag.landing();
            let target = landing.as_ref().is_some_and(|l| *l != Landing::Parked);
            let parks = landing == Some(Landing::Parked)
                || (landing.is_none()
                    && ctx.drag.free_at.is_some()
                    && if let Some(c) = &ctx.drag.instance {
                        c.parked.is_some() || c.moving.is_none()
                    } else if ctx.drag.axial.is_some() {
                        true
                    } else if let Some(d) = &ctx.drag.radial {
                        d.detached || d.origin.is_none()
                    } else {
                        ctx.drag.internal.as_ref().is_some_and(|d| d.origin.is_none())
                    });
            if (target && landed(ctx.view()).is_some()) || parks {
                finish(ctx, true);
            }
        }
        (true, _, Over::Elsewhere) => {}
    }
}

/// Where the cursor is as far as the bin is concerned: over its shelf, over the rest of it, or neither (`None`).
pub fn over_bin_or_shelf(drag: &Drags) -> Option<Over> {
    if drag.over_shelf {
        Some(Over::Shelf)
    } else if drag.over_bin {
        Some(Over::Bin)
    } else {
        None
    }
}

/// The part picked up off the rocket that is in hand (the carried part's id), if the thing in hand came from the rocket.
pub(super) fn picked(ctx: &BuildCtx<'_>) -> Option<PartId> {
    // A copy has nothing of the rocket in hand: dropped on the bin or the shelf it is simply discarded.
    if ctx.drag.copy {
        return None;
    }
    ctx.drag
        .axial
        .as_ref()
        .and_then(|d| d.origin.as_ref().map(|o| o.part.id))
        .or_else(|| ctx.drag.radial.as_ref().and_then(|d| d.origin.as_ref().map(|o| o.id)))
        .or_else(|| ctx.drag.internal.as_ref().and_then(|d| d.origin.as_ref().map(|o| o.id)))
        .or(ctx.drag.lifted)
}

/// A part in hand released or clicked over the saved shelf is saved: an instance goes back, parts off the rocket go back and are
/// grouped in place (one undo step), a bin part is put back.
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
pub(super) fn finish(ctx: &mut BuildCtx<'_>, drop: bool) {
    finish_axial(ctx, drop);
    finish_radial(ctx, drop);
    finish_internal(ctx, drop);
}

/// A carried part released or clicked over the bin: one picked up off the rocket is deleted like Delete ([`delete_parts`]);
/// one from the bin is discarded without an undo step.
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
    if ctx.drag.over_bin {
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
    if let Selection::Parked(id) = ctx.selection {
        delete_parked(ctx, id);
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
