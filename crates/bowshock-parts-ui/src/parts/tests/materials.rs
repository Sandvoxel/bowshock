//! The material filter.

use super::*;

/// The example's body tube with every filter off.
fn tube() -> (Ctx, State, PartId) {
    let (mut ctx, mut state) = example();
    let tube = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Tube { .. })).expect("a body tube").part;
    let _ = state.update(Message::ClearFilters, &mut ctx);
    let _ = state.update(Message::Select(Some(tube)), &mut ctx);
    (ctx, state, tube)
}

/// The material key of every row shown.
fn row_materials(state: &State, ctx: &Ctx) -> Vec<Option<String>> {
    let d = derived(state, ctx);
    d.detail.as_ref().expect("detail").rows.iter().map(|r| state.product(&r.id).expect("a row's product").material).collect()
}

#[test]
fn picked_materials_keep_only_products_of_any_of_them_and_the_chips_count_what_is_on_offer() {
    let (mut ctx, mut state, _) = tube();
    let all = derived(&state, &ctx).detail.as_ref().expect("detail").clone();
    assert!(all.materials.len() >= 2, "real tubes come in several materials: {:?}", all.materials);
    assert!(all.materials.iter().all(|m| !m.on) && all.unlisted == 0);
    assert!(all.materials.iter().map(|m| m.count).sum::<usize>() <= all.total);

    let (a, b) = (all.materials[0].clone(), all.materials[1].clone());
    let _ = state.update(Message::ToggleMaterial(a.key.clone()), &mut ctx);
    let _ = state.update(Message::ToggleMaterial(b.key.clone()), &mut ctx);

    let both = derived(&state, &ctx).detail.as_ref().expect("detail").clone();
    assert_eq!(both.total, a.count + b.count, "the union of the two");
    assert!(row_materials(&state, &ctx).iter().all(|m| [a.key.as_str(), b.key.as_str()].contains(&m.as_deref().unwrap_or(""))));
    // The chips still offer the whole list, so a pick can be undone and another added.
    let offered = |d: &derive::Detail| d.materials.iter().map(|m| (m.key.clone(), m.count)).collect::<Vec<_>>();
    assert_eq!(offered(&both), offered(&all));
    assert_eq!(both.materials.iter().filter(|m| m.on).count(), 2);

    let _ = state.update(Message::ToggleMaterial(a.key.clone()), &mut ctx);
    assert_eq!(derived(&state, &ctx).detail.as_ref().expect("detail").total, b.count, "unpicking one leaves the other");
    let _ = state.update(Message::ClearMaterials, &mut ctx);
    assert_eq!(derived(&state, &ctx).detail.as_ref().expect("detail").total, all.total, "nothing picked: everything");
}

#[test]
fn the_material_pick_survives_a_search_and_a_change_of_part_and_clear_filters_drops_it() {
    let (mut ctx, mut state, tube) = tube();
    let all = derived(&state, &ctx).detail.as_ref().expect("detail").clone();
    let pick = all.materials[0].key.clone();
    let _ = state.update(Message::ToggleMaterial(pick.clone()), &mut ctx);

    let _ = state.update(Message::Search("tube".to_string()), &mut ctx);
    assert!(state.materials.contains(&pick), "typing in the search keeps the pick");
    let searched = derived(&state, &ctx).detail.as_ref().expect("detail").clone();
    if searched.materials.iter().any(|m| m.on) {
        assert!(row_materials(&state, &ctx).iter().all(|m| m.as_deref() == Some(pick.as_str())));
    }

    // Another part: the pick stays, and a list that has none of the picked materials is not emptied by it.
    let chute = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Chute { .. })).expect("a chute").part;
    let _ = state.update(Message::Search(String::new()), &mut ctx);
    let _ = state.update(Message::Select(Some(chute)), &mut ctx);
    assert!(state.materials.contains(&pick));
    let on_chutes = derived(&state, &ctx).detail.as_ref().expect("detail").clone();
    assert!(on_chutes.materials.iter().all(|m| !m.on), "no parachute is {pick}");
    assert!(on_chutes.total > 0, "so the filter does not apply and nothing is hidden");
    let _ = state.update(Message::Select(Some(tube)), &mut ctx);
    assert!(derived(&state, &ctx).detail.as_ref().expect("detail").materials.iter().any(|m| m.on), "back on the tube it applies again");

    let _ = state.update(Message::ClearFilters, &mut ctx);
    assert!(state.materials.is_empty());
}
