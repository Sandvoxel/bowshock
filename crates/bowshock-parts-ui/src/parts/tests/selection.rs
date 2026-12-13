//! Selection, candidates, apply, suggestion and filters.

use super::*;

#[test]
fn before_the_catalog_loads_the_screen_has_nothing_to_derive() {
    let ctx = Ctx::new();
    assert!(State::new().derived(&ctx).is_none());
}

#[test]
fn every_part_of_the_example_is_in_the_tree_and_the_first_unsourced_one_is_selected() {
    let (ctx, state) = example();
    let d = derived(&state, &ctx);
    let wanted = needs(ctx.doc.rocket());
    assert!(!wanted.is_empty());
    assert_eq!(d.rows.iter().map(|r| r.part).collect::<Vec<_>>(), wanted.iter().map(|n| n.part).collect::<Vec<_>>());
    let first_open = tree::visible(&d, &state.open_bays).into_iter().find(|p| d.order.missing.contains(p));
    assert_eq!(ctx.selection.part(), first_open, "entering with nothing selected selects the first part without a source");
    assert_eq!(d.selected, first_open);
}

#[test]
fn next_unsourced_advances_in_tree_order_past_the_current_part_and_wraps() {
    let (mut ctx, mut state) = example();
    let d = derived(&state, &ctx);
    let wanted = |label: &str| d.rows.iter().find(|r| r.label == label).expect(label).part;
    let order = ["Nose cone", "Body tube", "Motor mount", "Shock cord", "Parachute", "Nose cone"];
    assert_eq!(state.selected(&ctx), Some(wanted(order[0])));
    for label in &order[1..] {
        let _ = state.update(Message::NextUnsourced, &mut ctx);
        assert_eq!(state.selected(&ctx), Some(wanted(label)), "queue must advance to {label}");
    }
}

#[test]
fn the_selection_is_the_apps_and_a_non_catalog_part_shows_no_detail() {
    let (mut ctx, mut state) = example();
    // A part selected elsewhere (Build) is the part shown here.
    let part = needs(ctx.doc.rocket()).last().expect("a need").part;
    ctx.select_one(Some(part));
    assert_eq!(derived(&state, &ctx).detail.as_ref().map(|x| x.part), Some(part));
    // Nothing selected: no part head, no table.
    let _ = state.update(Message::Select(None), &mut ctx);
    assert_eq!(ctx.selection, Selection::None);
    assert!(derived(&state, &ctx).detail.is_none());
    // A part no catalog sells stays selected, with no detail.
    let mass = ctx.doc.rocket().internals().iter().find(|p| matches!(p.kind, bowshock_model::InternalKind::MassComponent { .. })).map(|p| p.id);
    if let Some(mass) = mass {
        let _ = state.update(Message::Select(Some(mass)), &mut ctx);
        assert_eq!(ctx.selection.part(), Some(mass));
        assert!(derived(&state, &ctx).detail.is_none());
    }
}

#[test]
fn the_chute_has_candidates_and_a_target_band() {
    let (ctx, state, part) = chute();
    let d = derived(&state, &ctx);
    assert_eq!(d.selected, Some(part));
    let detail = d.detail.as_ref().expect("detail of the selection");
    assert!(detail.target.is_some(), "a chute has a target band");
    assert!(!detail.rows.is_empty(), "the example's chute has candidates");
    assert!(detail.columns.iter().any(|c| c.title.starts_with("Rate")), "the rate is a column with its unit in the title");
    assert!(detail.rows.iter().all(|r| r.cells.len() == detail.columns.len()));
}

#[test]
fn apply_changes_the_design_and_records_the_choice_in_one_undo_step() {
    let (mut ctx, mut state, part) = chute();
    let d = derived(&state, &ctx);
    let rows = &d.detail.as_ref().expect("detail").rows;
    let id = rows[0].id.clone();
    let product = state.product(&id).expect("product");
    let other = rows
        .iter()
        .find(|r| state.product(&r.id).is_some_and(|p| p.dims.chute_diameter_m != product.dims.chute_diameter_m))
        .expect("another candidate changes the canopy size differently");
    let before = ctx.doc.rocket().clone();

    let _ = state.update(Message::Pick(id.clone()), &mut ctx);
    let _ = state.update(Message::Hover(Some(other.id.clone())), &mut ctx);
    assert_eq!(*ctx.doc.rocket(), before, "pick and hover do not edit geometry");
    assert_eq!(state.shown(&ctx).expect("picked preview stays visible").product, id);
    let enter = keyboard::Key::Named(keyboard::key::Named::Enter);
    let commit = state.on_key(&enter, keyboard::Modifiers::default(), &ctx).expect("the primary action key");
    let _ = state.update(commit, &mut ctx);

    let choice = choice(&ctx, part).expect("choice recorded");
    assert_eq!(choice.product.as_deref(), Some(id.as_str()));
    let chute = product.dims.chute_diameter_m.expect("a chute row");
    assert!(
        matches!(ctx.doc.rocket().internal(part).map(|p| &p.kind), Some(bowshock_model::InternalKind::Parachute { diameter, .. }) if (*diameter - chute).abs() < 1e-9)
    );

    assert!(ctx.doc.undo().is_some());
    assert_eq!(*ctx.doc.rocket(), before, "one undo restores both the diameter and the choice");
}

#[test]
fn use_as_drawn_records_the_choice_and_leaves_the_design_numbers() {
    let (mut ctx, mut state, part) = chute();
    let d = derived(&state, &ctx);
    let id = d.detail.as_ref().expect("detail").rows[0].id.clone();
    let before = ctx.doc.rocket().clone();
    let _ = state.update(Message::Pick(id.clone()), &mut ctx);
    let _ = state.update(Message::UseKeep, &mut ctx);
    assert_eq!(choice(&ctx, part).and_then(|c| c.product), Some(id));
    let mut expected = before;
    expected.set_sourcing(part, choice(&ctx, part));
    assert_eq!(*ctx.doc.rocket(), expected);
}

#[test]
fn hovering_a_candidate_previews_it_without_touching_the_document() {
    let (mut ctx, mut state, _) = chute();
    let d = derived(&state, &ctx);
    let id = d.detail.as_ref().expect("detail").rows[0].id.clone();
    let before = ctx.doc.rocket().clone();
    let _ = state.update(Message::Hover(Some(id.clone())), &mut ctx);
    let shown = state.shown(&ctx).expect("a preview is shown");
    assert_eq!(shown.product, id);
    assert!(shown.preview.as_ref().is_some_and(|preview| preview.numbers.is_some()));
    assert_eq!(*ctx.doc.rocket(), before);
    let _ = state.update(Message::Hover(None), &mut ctx);
    assert!(state.shown(&ctx).is_none());
}

#[test]
fn hovering_a_part_is_remembered_without_rederiving() {
    let (mut ctx, mut state, part) = chute();
    let stamp = state.stamp;
    let _ = state.update(Message::HoverPart(Some(part)), &mut ctx);
    assert_eq!(state.hover_part, Some(part));
    assert_eq!(state.stamp, stamp);
}

#[test]
fn suggest_cheapest_chooses_in_one_undo_step_and_keeps_flat_parts_on_sheet() {
    let (mut ctx, mut state) = example();
    assert!(ctx.doc.rocket().sourcing().is_empty());
    let flats: Vec<PartId> = needs(ctx.doc.rocket()).iter().filter(|n| plan::is_flat(&n.kind)).map(|n| n.part).collect();
    let _ = state.update(Message::Suggest, &mut ctx);
    assert!(!ctx.doc.rocket().sourcing().is_empty());
    for part in &flats {
        if let Some(c) = choice(&ctx, *part) {
            assert_ne!(c.method, Method::Buy, "a flat part shown as manufactured (cut) is not swapped to premade");
        }
    }
    assert!(ctx.doc.undo().is_some());
    assert!(ctx.doc.rocket().sourcing().is_empty());
}

#[test]
fn suggest_reports_unresolved_parts_without_overwriting_an_unavailable_choice() {
    let (mut ctx, mut state, part) = chute();
    ctx.doc.edit("Record a product that is no longer in the catalog", |r| {
        r.set_sourcing(part, Some(Choice { product: Some("absent:product:0".to_string()), ..Choice::default() }));
    });
    let _ = state.update(Message::IncludeAll(false), &mut ctx);
    let count = derived(&state, &ctx).order.missing.len();
    assert!(count > 0 && derived(&state, &ctx).order.missing.contains(&part));
    let before = ctx.doc.rocket().clone();
    let _ = state.update(Message::Suggest, &mut ctx);
    assert_eq!(*ctx.doc.rocket(), before);
    let notice = &ctx.notice.as_ref().expect("suggestion result").0;
    let noun = if count == 1 { "part" } else { "parts" };
    assert_eq!(notice, &format!("No new sources found \u{b7} {count} {noun} still unsourced"));
}

#[test]
fn wood_flat_parts_are_cut_from_own_stock_with_nothing_to_buy() {
    let (mut ctx, mut state) = example();
    let wood: Vec<PartId> = needs(ctx.doc.rocket())
        .into_iter()
        .filter(|n| plan::is_flat(&n.kind) && !bowshock_parts::sheet::priced(plan::flat_material(&n.kind)))
        .map(|n| n.part)
        .collect();
    assert!(!wood.is_empty(), "the example has plywood rings or fins");
    let _ = state.update(Message::Select(Some(wood[0])), &mut ctx);
    let d = derived(&state, &ctx);
    let detail = d.detail.as_ref().expect("detail");
    assert_eq!(detail.mode, ListMode::OwnStock);
    assert!(detail.rows.is_empty() && list::actions(&state, &ctx, &d).is_none(), "no table, no prices, no action bar");
    for part in &wood {
        assert!(!d.order.missing.contains(part));
        assert!(d.order.lines.iter().all(|l| !l.for_parts.contains(part)), "nothing bought for own stock");
        assert_eq!(d.rows.iter().find(|r| r.part == *part).map(|r| r.right.as_str()), Some("own stock"));
    }
}

#[test]
fn the_method_switch_writes_the_choice_of_a_flat_part() {
    let (mut ctx, mut state) = example();
    let ring = needs(ctx.doc.rocket()).into_iter().find(|n| plan::is_flat(&n.kind)).expect("the example has a flat part").part;
    let _ = state.update(Message::Select(Some(ring)), &mut ctx);
    assert_eq!(derived(&state, &ctx).detail.as_ref().and_then(|x| x.method), Some(Method::Cut));
    let _ = state.update(Message::SetMethod(ring, MethodPick::Print), &mut ctx);
    assert_eq!(choice(&ctx, ring).map(|c| c.method), Some(Method::Print));
    let d = derived(&state, &ctx);
    assert_eq!(d.rows.iter().find(|r| r.part == ring).map(|r| r.status.clone()), Some(derive::Status::Printed));
    assert_eq!(d.detail.as_ref().map(|x| x.mode), Some(ListMode::Print));
    // Buying is still the other way.
    let _ = state.update(Message::SetMethod(ring, MethodPick::Premade), &mut ctx);
    assert_eq!(choice(&ctx, ring).map(|c| c.method), Some(Method::Buy));
}

#[test]
fn a_target_band_edit_is_kept_and_reset() {
    let (mut ctx, mut state, part) = chute();
    let _ = state.update(Message::Target(Band::High, 9.0), &mut ctx);
    assert_eq!(derived(&state, &ctx).detail.as_ref().and_then(|x| x.target).map(|t| (t.band.1, t.custom)), Some((9.0, true)));
    let _ = state.update(Message::ResetTarget, &mut ctx);
    assert!(!state.targets.contains_key(&part));
}

#[test]
fn the_in_stock_filter_defaults_on_and_stores_can_be_left_out() {
    let (mut ctx, mut state) = example();
    assert!(state.filter().in_stock_only);
    let vendor = state.loaded.as_ref().expect("loaded").vendors[0].clone();
    let _ = state.update(Message::Include(vendor.clone(), false), &mut ctx);
    assert!(!state.filter().vendors.expect("vendors").contains(&vendor));
    let _ = state.update(Message::IncludeAll(true), &mut ctx);
    assert!(state.filter().vendors.expect("vendors").contains(&vendor));
    let _ = state.update(Message::ClearFilters, &mut ctx);
    assert!(!state.filter().in_stock_only);
}

#[test]
fn the_example_body_tube_lists_near_misses_instead_of_nothing() {
    let (mut ctx, mut state) = example();
    let tube = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Tube { .. })).expect("a body tube").part;
    let _ = state.update(Message::ClearFilters, &mut ctx);
    let _ = state.update(Message::Select(Some(tube)), &mut ctx);
    let d = derived(&state, &ctx);
    let detail = d.detail.as_ref().expect("detail");
    assert!(detail.near > 0, "real 3 in tubes are close to the example's tube");
    let first_near = detail.rows.iter().position(|r| r.near).expect("a near row");
    assert!(detail.rows[first_near..].iter().all(|r| r.near), "near misses come after every exact match");
    let before = ctx.doc.rocket().clone();
    let _ = state.update(Message::Pick(detail.rows[first_near].id.clone()), &mut ctx);
    let _ = state.update(Message::UseKeep, &mut ctx);
    assert_eq!(*ctx.doc.rocket(), before, "the only valid commit for a near match is a design update");
}
