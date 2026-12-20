//! Placing a part by click and the naming and matching it gets.

use super::*;

/// Names a part just added `Body tube 2`, `Body tube 3`, ... when another part already has its name, so no two read alike; a
/// part with its own name is left alone.
pub fn number_new(rocket: &mut Rocket, id: PartId) {
    let Some(name) = rocket.part_label(id) else { return };
    let taken: Vec<String> = rocket.ids().into_iter().filter(|&other| other != id).filter_map(|other| rocket.part_label(other)).collect();
    if !taken.contains(&name) {
        return;
    }
    let numbered = (2..).map(|n| format!("{name} {n}")).find(|candidate| !taken.contains(candidate));
    rocket.set_name(id, numbered);
}

/// Selects the part a drop added (the first id the rocket did not have in `before`), so the Inspector shows it at once.
pub(super) fn select_added(ctx: &mut BuildCtx<'_>, before: &[PartId]) {
    let added = ctx.doc.rocket().ids().into_iter().find(|id| !before.contains(id));
    if added.is_some() {
        ctx.select_one(added);
    }
}

/// Puts `kind` into `rocket` at attach node `index` (matched to its neighbours). With `origin` the part comes back exactly as
/// it was (material, finish, overrides), only with the matched geometry. Returns the matched kind when it was placed.
pub(super) fn insert_part(rocket: &mut Rocket, index: usize, kind: &PartKind, origin: Option<&Part>, bay: bool) -> Option<PartKind> {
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
pub(super) fn insert_in_pod(rocket: &mut Rocket, pod: PartId, index: usize, kind: &PartKind, origin: Option<&Part>) -> Option<PartKind> {
    let matched = rocket.matched_in_pod(pod, index, kind);
    let placed = match origin {
        Some(part) => rocket.restore_in_pod(pod, index, Part { kind: matched.clone(), ..part.clone() }).is_ok(),
        None => rocket.insert_in_pod(pod, index, kind.clone()).map(|id| number_new(rocket, id)).is_ok(),
    };
    placed.then_some(matched)
}

/// The status message for a part whose diameter was changed to fit its neighbours, if it was.
pub(super) fn matched_notice(asked: &PartKind, matched: &PartKind, units: UnitSystem) -> Option<String> {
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

/// [`place`] for the avionics bay: the switch band `kind` with its bay coupler ([`items::make_avionics_bay`]), or at a nose cone's
/// joint the bay coupler alone ([`items::make_nose_bay`]), selected.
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
        if let Some(message) = matched_notice(&kind, matched, ctx.settings.units) {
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
        if let Some(message) = matched_notice(&kind, matched, ctx.settings.units) {
            ctx.notify(message);
        }
        ctx.camera_fit = true;
    }
    placed.is_some()
}
