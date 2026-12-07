use super::*;
use bowshock_model::Rocket;
use bowshock_parts::require::{needs, NeedKind};
use bowshock_parts::Choice;

const EXAMPLE: &[u8] = include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock");

/// A context with the example rocket (physics synced) and a screen with the built-in catalog loaded.
fn example() -> (Ctx, State) {
    let mut ctx = Ctx::new();
    ctx.doc.replace(Rocket::from_bytes(EXAMPLE).expect("example loads"), None);
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.units, false);
    let mut state = State::new();
    let boot = Boot { active: Active::bundled(), inventory: Ok(Inventory::default()), settings: Ok(Settings::default()) };
    let _ = state.update(Message::Booted(Some(boot)), &mut ctx);
    (ctx, state)
}

/// The example with its main chute selected.
fn chute() -> (Ctx, State, PartId) {
    let (mut ctx, mut state) = example();
    let part = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Chute { .. })).expect("the example has a chute").part;
    let _ = state.update(Message::Select(Some(part)), &mut ctx);
    (ctx, state, part)
}

fn choice(ctx: &Ctx, part: PartId) -> Option<Choice> {
    ctx.doc.rocket().sourcing().get(&part).cloned()
}

fn derived(state: &State, ctx: &Ctx) -> Rc<Derived> {
    state.derived(ctx).expect("catalog loaded")
}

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
    let first_open = d.rows.iter().find(|r| r.status.dot() != profile::Dot::Chosen).map(|r| r.part);
    assert_eq!(ctx.selection.part(), first_open, "entering with nothing selected selects the first part without a source");
    assert_eq!(d.selected, first_open);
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
    let id = d.detail.as_ref().expect("detail").rows[0].id.clone();
    let product = state.product(&id).expect("product");
    let before = ctx.doc.rocket().clone();

    let _ = state.update(Message::Pick(id.clone()), &mut ctx);
    let _ = state.update(Message::Apply, &mut ctx);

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
    assert!(shown.numbers.is_some());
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
}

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

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("bowshock-parts-ui-ui-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir.join("inventory.json")
}

#[test]
fn marking_the_order_moves_its_lines_into_the_saved_inventory_and_points_the_choices_at_them() {
    let (mut ctx, mut state) = example();
    let path = temp("ordered");
    state.paths.inventory = Some(path.clone());
    let _ = state.update(Message::Suggest, &mut ctx);
    let lines = derived(&state, &ctx).order.lines.iter().filter(|l| l.product.is_some()).count();
    assert!(lines > 0, "the suggestion buys something");

    let _ = state.update(Message::MarkOrdered, &mut ctx);

    assert!(!state.inventory.items.is_empty());
    assert_eq!(Inventory::load(&path).expect("saved"), state.inventory);
    let left = derived(&state, &ctx).order.lines.iter().filter(|l| l.product.is_some()).count();
    assert!(left < lines, "{left} lines left of {lines}: the bought parts are owned now");
    assert!(ctx.doc.rocket().sourcing().values().any(|c| c.inventory.is_some()));
}

#[test]
fn an_unreadable_inventory_is_never_overwritten() {
    let (mut ctx, mut state) = example();
    let path = temp("unreadable");
    std::fs::write(&path, b"{ not json").expect("write");
    state.paths.inventory = Some(path.clone());
    state.inventory_error = Some("corrupt".to_string());
    let _ = state.update(Message::Suggest, &mut ctx);
    let before = ctx.doc.rocket().clone();
    let _ = state.update(Message::MarkOrdered, &mut ctx);
    assert_eq!(*ctx.doc.rocket(), before);
    assert_eq!(std::fs::read(&path).expect("still there"), b"{ not json");
}

#[test]
fn escape_drops_the_pick_then_the_selection() {
    let (mut ctx, mut state, part) = chute();
    let id = derived(&state, &ctx).detail.as_ref().expect("detail").rows[0].id.clone();
    let _ = state.update(Message::Pick(id), &mut ctx);
    let esc = keyboard::Key::Named(keyboard::key::Named::Escape);
    let m = state.on_key(&esc, keyboard::Modifiers::default(), &ctx).expect("a message");
    let _ = state.update(m, &mut ctx);
    assert!(state.picked.is_none());
    assert_eq!(ctx.selection.part(), Some(part));
    let m = state.on_key(&esc, keyboard::Modifiers::default(), &ctx).expect("a message");
    let _ = state.update(m, &mut ctx);
    assert_eq!(ctx.selection, Selection::None);
}

#[test]
fn the_screen_builds_before_and_after_the_catalog_loads() {
    let ctx = Ctx::new();
    let _ = State::new().view(&ctx);
    let (ctx, state) = example();
    let _ = state.view(&ctx);
    let (ctx, state, _) = chute();
    let _ = state.view(&ctx);
}

#[test]
fn a_bays_closures_are_sourced_as_bulkheads_and_selecting_one_selects_its_bay() {
    use bowshock_model::{bay_closure_id, Bay, Face, InternalKind};
    let (mut ctx, mut state) = example();
    let tube = ctx.doc.rocket().parts().iter().find(|p| matches!(p.kind, bowshock_model::PartKind::BodyTube { .. })).expect("a body tube").id;
    let mut coupler = 0;
    ctx.doc.edit("Add a bay", |r| {
        coupler = r.attach_internal(tube, 0.05, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.15, bay: None }).expect("fits");
        let bore = r.resolved(coupler).expect("resolved").inner_diameter;
        assert!(r.set_bay(coupler, Bay::default_for(bore)));
    });
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.units, false);
    let (plug, cap) = (bay_closure_id(coupler, Face::Fore, false), bay_closure_id(coupler, Face::Fore, true));
    let d = derived(&state, &ctx);
    let rows: Vec<PartId> = d.rows.iter().map(|r| r.part).collect();
    assert!(rows.windows(2).any(|w| w[0] == coupler && w[1] == plug), "the closures follow their coupler");
    assert!(rows.contains(&cap) && d.rows.iter().find(|r| r.part == plug).is_some_and(|r| r.label.ends_with("Fore plug")));

    // Selecting a closure shows it, and leaves the app (Build) on the bay.
    let _ = state.update(Message::Select(Some(cap)), &mut ctx);
    assert_eq!(ctx.selection.part(), Some(coupler));
    let d = derived(&state, &ctx);
    assert_eq!((d.selected, d.detail.as_ref().map(|x| x.part)), (Some(cap), Some(cap)));
    // A bulkhead is cut from sheet unless told otherwise, and the choice is kept for the closure alone.
    assert_eq!(d.detail.as_ref().and_then(|x| x.method), Some(Method::Cut));
    let _ = state.update(Message::SetMethod(cap, MethodPick::Print), &mut ctx);
    assert_eq!(choice(&ctx, cap).map(|c| c.method), Some(Method::Print));
    assert_eq!(choice(&ctx, coupler), None);
    assert_eq!(derived(&state, &ctx).selected, Some(cap));
    // The sheet plan has the closure's rod and bolt holes in its DXF.
    assert!(flat::shapes(ctx.doc.rocket(), cap)[0].circles.len() >= 3);
    // The closure has a 3D model of its own, built from its dimensions: a flat disc with the same holes, one closed shell.
    let dir = std::env::temp_dir().join(format!("bowshock-cap-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("cap.stl");
    let written = export::write_print(ctx.doc.rocket(), cap, "Cap", &Default::default(), export::PrintFormat::Stl, &path).expect("a closure exports");
    assert_eq!(written, vec![path.clone()]);
    let tris = stl_triangles(&std::fs::read(&path).unwrap());
    assert_closed(&tris);
    let shape = &flat::shapes(ctx.doc.rocket(), cap)[0];
    let (x0, y0, x1, y1) = shape.bounds().unwrap();
    let [x, y, z] = stl_extent(&tris);
    assert!((x - (x1 - x0)).abs() < 0.01 && (y - (y1 - y0)).abs() < 0.01, "{x} × {y}");
    let thickness = match needs(ctx.doc.rocket()).into_iter().find(|n| n.part == cap).unwrap().kind {
        NeedKind::Ring { thickness, .. } | NeedKind::Bulkhead { thickness, .. } => thickness * 1000.0,
        other => panic!("{other:?}"),
    };
    assert!((z - thickness).abs() < 0.01, "{z} vs {thickness}");
    let _ = std::fs::remove_dir_all(&dir);

    // Choosing another part elsewhere (Build) shows that part, not the closure.
    ctx.select_one(Some(tube));
    assert_eq!(derived(&state, &ctx).selected, Some(tube));
    let _ = state.view(&ctx);
}

/// The example with a default avionics bay in its body tube (a long tube, so no switch band): the bay's coupler.
fn with_bay() -> (Ctx, State, PartId) {
    use bowshock_model::{Bay, InternalKind};
    let (mut ctx, state) = example();
    let tube = ctx.doc.rocket().parts().iter().find(|p| matches!(p.kind, bowshock_model::PartKind::BodyTube { .. })).expect("a body tube").id;
    let mut coupler = 0;
    ctx.doc.edit("Add a bay", |r| {
        coupler = r.attach_internal(tube, 0.05, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.15, bay: None }).expect("fits");
        let bore = r.resolved(coupler).expect("resolved").inner_diameter;
        assert!(r.set_bay(coupler, Bay::default_for(bore)));
    });
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.units, false);
    (ctx, state, coupler)
}

#[test]
fn a_bay_is_one_row_with_its_components_under_it() {
    use bowshock_model::{bay_closure_id, bay_fitting_id, bay_group_id, BayFitting, Face};
    let (mut ctx, mut state, coupler) = with_bay();
    let group = bay_group_id(coupler);
    let components = [
        coupler,
        bay_closure_id(coupler, Face::Fore, false),
        bay_closure_id(coupler, Face::Fore, true),
        bay_closure_id(coupler, Face::Aft, false),
        bay_closure_id(coupler, Face::Aft, true),
        bay_fitting_id(coupler, BayFitting::Rods),
        bay_fitting_id(coupler, BayFitting::Hardware(Face::Fore)),
        bay_fitting_id(coupler, BayFitting::Hardware(Face::Aft)),
    ];
    // Something else selected: the bay is one row and its components are folded away.
    let tube = needs(ctx.doc.rocket()).iter().find(|n| matches!(n.kind, NeedKind::Tube { .. })).expect("a tube").part;
    let _ = state.update(Message::Select(Some(tube)), &mut ctx);
    let d = derived(&state, &ctx);
    assert_eq!(d.bays.len(), 1);
    let bay = &d.bays[0];
    assert_eq!((bay.id, bay.coupler, bay.parts.as_slice()), (group, coupler, components.as_slice()));
    assert_eq!(bay.label, ctx.doc.rocket().internal(coupler).unwrap().display_name());
    let listed = tree::visible(&d, &state.open_bays);
    assert_eq!(listed.iter().filter(|p| **p == group).count(), 1, "one row for the bay");
    assert!(components.iter().all(|c| !listed.contains(c)), "folded away: {listed:?}");
    // The bay's row is not a part to source: every row is a component or an ordinary part, and the count is of components.
    assert_eq!(d.rows.len(), d.needs.len());
    assert!(!d.rows.iter().any(|r| r.part == group));
    assert_eq!(d.rows.iter().filter(|r| r.group == bowshock_parts::require::Group::Avionics).count(), components.len());
    assert!(d.rows.iter().filter(|r| r.bay == Some(coupler)).map(|r| r.part).eq(components));
    assert_eq!(d.sourced(), d.rows.iter().filter(|r| r.status.dot() == profile::Dot::Chosen).count());

    // The rods and the bolts are sourced, locally; the coupler tube is the part that is still open (it is a purchase).
    let row = |id: PartId| d.rows.iter().find(|r| r.part == id).expect("a row");
    for id in &components[5..] {
        let r = row(*id);
        assert_eq!((&r.status, r.right.as_str(), r.sub.as_str()), (&derive::Status::Local, "local", "hardware store"), "{}", r.label);
        assert_eq!(r.status.dot(), profile::Dot::Chosen);
        assert_ne!(r.right, "no match");
    }
    assert_eq!(row(components[5]).label.rsplit(" \u{b7} ").next(), Some("Threaded rod"));
    assert!(row(components[5]).requirement.starts_with("2 \u{d7}") && row(components[5]).requirement.ends_with("4 nuts"), "{}", row(components[5]).requirement);
    assert!(row(components[6]).requirement.starts_with("U-bolt"), "{}", row(components[6]).requirement);
    assert_ne!(row(coupler).status.dot(), profile::Dot::Chosen);
    // The bay row counts what its components have: everything but the coupler tube.
    assert_eq!((bay.sourced, bay.parts.len()), (components.len() - 1, components.len()));
    assert_ne!(bay.dot, profile::Dot::Chosen, "the bay is sourced when all of it is");
    assert_eq!(d.info[&group].status, ("Sourced".to_string(), "7/8".to_string()));

    // Selecting the bay opens its components under it, in order, right after its row.
    let _ = state.update(Message::Select(Some(group)), &mut ctx);
    let d = derived(&state, &ctx);
    let listed = tree::visible(&d, &state.open_bays);
    let at = listed.iter().position(|p| *p == group).expect("the bay row");
    assert_eq!(listed[at + 1..at + 1 + components.len()], components);
    // The chevron folds it again (dropping the selection that held it open) and opens it.
    let _ = state.update(Message::ToggleBay(group), &mut ctx);
    assert_eq!(ctx.selection, Selection::None);
    let d = derived(&state, &ctx);
    assert!(!tree::visible(&d, &state.open_bays).contains(&coupler));
    let _ = state.update(Message::ToggleBay(group), &mut ctx);
    let d = derived(&state, &ctx);
    assert!(tree::visible(&d, &state.open_bays).contains(&coupler), "opened by hand while nothing in it is selected");
    let _ = state.view(&ctx);
}

#[test]
fn selecting_a_bay_lists_its_components_and_each_one_drills_into_its_own_source() {
    use bowshock_model::{bay_closure_id, bay_fitting_id, bay_group_id, BayFitting, Face};
    let (mut ctx, mut state, coupler) = with_bay();
    let group = bay_group_id(coupler);
    let name = ctx.doc.rocket().internal(coupler).unwrap().display_name();

    // The bay as a whole: the head names it, the pane lists its components with their source, no catalog table.
    let _ = state.update(Message::Select(Some(group)), &mut ctx);
    assert_eq!(ctx.selection.part(), Some(coupler), "Build shows the bay");
    let d = derived(&state, &ctx);
    assert_eq!(d.selected, Some(group));
    let detail = d.detail.as_ref().expect("a detail for the bay");
    assert_eq!((detail.part, detail.mode, detail.label.as_str()), (group, ListMode::Bay, name.as_str()));
    assert!(detail.rows.is_empty() && detail.method.is_none() && detail.chosen.is_none());
    assert_eq!(detail.components.len(), 8);
    assert!(detail.requirement.starts_with("8 components"), "{}", detail.requirement);
    let shorts: Vec<&str> = detail.components.iter().map(|r| d.bays[0].short(&r.label)).collect();
    assert_eq!(shorts, ["Coupler tube", "Fore plug", "Fore cap", "Aft plug", "Aft cap", "Threaded rod", "Fore U-bolt", "Aft U-bolt"]);
    assert!(list::actions(&state, &ctx, &d).is_none(), "nothing to pick or apply for the bay itself");
    let _ = state.view(&ctx);

    // A component: its own detail (the closure as a bulkhead, the rod as hardware), the app's selection still the bay's coupler.
    let cap = bay_closure_id(coupler, Face::Fore, true);
    let _ = state.update(Message::Select(Some(cap)), &mut ctx);
    let d = derived(&state, &ctx);
    assert_eq!((d.selected, d.detail.as_ref().map(|x| x.mode)), (Some(cap), Some(ListMode::OwnStock)));
    let rods = bay_fitting_id(coupler, BayFitting::Rods);
    let _ = state.update(Message::Select(Some(rods)), &mut ctx);
    assert_eq!(ctx.selection.part(), Some(coupler));
    let d = derived(&state, &ctx);
    let detail = d.detail.as_ref().expect("a detail for the rods");
    assert_eq!((d.selected, detail.part, detail.mode), (Some(rods), rods, ListMode::Local));
    assert!(detail.rows.is_empty() && detail.columns.is_empty());
    assert!(detail.ask.starts_with("2 \u{d7} 1/4-20 all-thread, ") && detail.ask.ends_with(" mm + 4 nuts"), "{}", detail.ask);
    assert_eq!(detail.label, format!("{name} \u{b7} Threaded rod"));
    assert!(list::actions(&state, &ctx, &d).is_none());
    let _ = state.view(&ctx);

    // The coupler tube is the plain coupler purchase: a catalog table, with no rod, bulkhead or bay-whole mode.
    let _ = state.update(Message::Select(Some(coupler)), &mut ctx);
    let d = derived(&state, &ctx);
    assert_eq!((d.selected, d.detail.as_ref().map(|x| x.mode)), (Some(coupler), Some(ListMode::Products)));
    assert_eq!(d.detail.as_ref().map(|x| x.label.clone()), Some(format!("{name} \u{b7} Coupler tube")));

    // Coming back to the screen with the bay selected (in Build) is the bay as a whole again.
    let _ = state.enter(&mut ctx);
    assert_eq!(derived(&state, &ctx).selected, Some(group));
    let _ = state.update(Message::Select(Some(rods)), &mut ctx);
    ctx.select_one(Some(coupler));
    assert_eq!(derived(&state, &ctx).selected, Some(rods), "the screen's own selection of a component stands while the bay stays selected");
    let _ = state.update(Message::Select(None), &mut ctx);
    assert_eq!((ctx.selection, derived(&state, &ctx).selected), (Selection::None, None));

    // The arrow keys step through what the list shows: the bay's row, then its components.
    let _ = state.update(Message::Select(Some(group)), &mut ctx);
    let down = |state: &State, ctx: &Ctx| state.on_key(&keyboard::Key::Named(keyboard::key::Named::ArrowDown), keyboard::Modifiers::default(), ctx);
    assert!(matches!(down(&state, &ctx), Some(Message::Select(Some(p))) if p == coupler));
}

#[test]
fn a_bays_rods_and_hardware_are_in_the_order_as_a_shopping_list_and_its_export() {
    use bowshock_parts::plan::LOCAL_VENDOR;
    let (ctx, state, _) = with_bay();
    let d = derived(&state, &ctx);
    let lines: Vec<_> = d.order.lines.iter().filter(|l| l.vendor == LOCAL_VENDOR).collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].title.starts_with("1/4-20 all-thread, ") && lines[0].title.ends_with(" mm + 4 nuts") && lines[0].qty == 2, "{:?}", lines[0]);
    assert!(lines[1].title.starts_with("U-bolt for ") && lines[1].title.ends_with(" mm wire") && lines[1].qty == 2, "{:?}", lines[1]);
    assert!(lines.iter().all(|l| l.unit_price.is_none() && l.product.is_none()));
    // Sourced, so not in the unsourced count of the order, and no price in its totals.
    assert!(d.rows.iter().filter(|r| r.status == derive::Status::Local).all(|r| !d.order.missing.contains(&r.part)));
    assert!(!d.order.per_vendor.contains_key(LOCAL_VENDOR));
    // The order panel builds with them, and the CSV export carries them: vendor, title, quantity, no price.
    let _ = state.view(&ctx);
    let path = temp("shopping.csv");
    assert!(export::write_csv(&d.order, &path).is_ok());
    let text = std::fs::read_to_string(&path).expect("written");
    let want = format!("local,\"{}\",,,2,,,", lines[0].title);
    assert!(text.contains(&want), "{text}");
    assert!(text.contains(&format!("local,{},,,2,,,", lines[1].title)), "{text}");
    // Marking the order as ordered has nothing to do for them.
    assert!(d.order.lines.iter().filter(|l| l.vendor == LOCAL_VENDOR).all(|l| l.product.is_none()));
}

#[test]
fn the_switch_band_is_a_component_and_selecting_it_in_build_shows_the_bay() {
    use bowshock_model::{bay_group_id, Bay, InternalKind, PartKind};
    let (mut ctx, mut state) = example();
    let (mut band, mut coupler) = (0, 0);
    ctx.doc.edit("Add a bay", |r| {
        let diameter = r.parts().iter().find_map(|p| if let PartKind::BodyTube { diameter, .. } = p.kind { Some(diameter) } else { None }).expect("a tube");
        let at = r.parts().len();
        band = r.insert(at, PartKind::BodyTube { length: diameter / 2.0, diameter }).expect("a short tube");
        coupler =
            r.attach_internal(band, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: diameter / 2.0, bay: None }).expect("fits");
        let bore = r.resolved(coupler).expect("resolved").inner_diameter;
        assert!(r.set_bay(coupler, Bay::default_for(bore)));
    });
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.units, false);
    let group = bay_group_id(coupler);
    let d = derived(&state, &ctx);
    assert_eq!(d.bays.len(), 1);
    assert_eq!(d.bays[0].parts[..2], [band, coupler], "the band, then the bay's coupler tube");
    let band_row = d.rows.iter().find(|r| r.part == band).expect("the band's row");
    assert_eq!((band_row.group, band_row.bay), (bowshock_parts::require::Group::Avionics, Some(coupler)));
    assert!(matches!(d.needs.iter().find(|n| n.part == band).map(|n| &n.kind), Some(NeedKind::Tube { .. })), "the band is a tube purchase");
    assert!(band_row.label.ends_with("Switch band") && d.bays[0].short(&band_row.label) == "Switch band");

    // Build on the band, or on the bay's coupler: the bay as a whole.
    ctx.select_one(Some(band));
    assert_eq!(derived(&state, &ctx).selected, Some(group));
    ctx.select_one(Some(coupler));
    assert_eq!(derived(&state, &ctx).selected, Some(group));
    // The band's row selects the band alone (a tube table), the app's selection following it; the bay's row goes back.
    let _ = state.update(Message::Select(Some(band)), &mut ctx);
    assert_eq!(ctx.selection.part(), Some(band));
    let d = derived(&state, &ctx);
    assert_eq!((d.selected, d.detail.as_ref().map(|x| x.mode)), (Some(band), Some(ListMode::Products)));
    assert!(tree::visible(&d, &state.open_bays).contains(&coupler), "a component's bay is open");
    let _ = state.update(Message::Select(Some(group)), &mut ctx);
    assert_eq!((ctx.selection.part(), derived(&state, &ctx).selected), (Some(coupler), Some(group)));
    let _ = state.view(&ctx);
}

#[test]
fn a_stepped_bolted_bulkhead_lists_its_cap_and_bolt_after_it_and_selecting_them_keeps_it_selected() {
    use bowshock_model::{bay_closure_id, bay_fitting_id, BayFitting, Bulkhead, Face, Hardware, Hole, InternalKind, Stepped};
    let (mut ctx, mut state, coupler) = with_bay();
    let tube = ctx.doc.rocket().parent_of(coupler).unwrap();
    let mut id = 0;
    ctx.doc.edit("Add a ring", |r| {
        let disc = Bulkhead::new(0.006).with_hole(Hole::Custom(0.03)).with_stepped(Stepped::On).with_hardware(Hardware::UBolt, Face::Aft);
        id = r.attach_internal(tube, 0.4, InternalKind::Bulkhead(disc)).expect("fits");
    });
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.units, false);
    let (cap, bolt) = (bay_closure_id(id, Face::Aft, true), bay_fitting_id(id, BayFitting::Hardware(Face::Aft)));
    let d = derived(&state, &ctx);
    let rows: Vec<PartId> = d.rows.iter().map(|r| r.part).collect();
    assert!(rows.windows(3).any(|w| w == [id, cap, bolt]), "the cap and the bolt follow their disc: {rows:?}");
    let row = |part| d.rows.iter().find(|r| r.part == part).unwrap();
    assert_eq!(
        (row(id).group, row(cap).group, row(bolt).group),
        (bowshock_parts::require::Group::MotorMount, bowshock_parts::require::Group::MotorMount, bowshock_parts::require::Group::MotorMount)
    );
    assert!(row(cap).label.ends_with("Aft cap") && row(bolt).label.ends_with("Aft U-bolt") && row(id).label.starts_with("Centering ring"));
    assert!(d.bays.iter().all(|b| b.coupler != id), "a bulkhead is no bay");

    // Selecting the cap shows it and leaves the app on the bulkhead; the bolt is bought at a hardware store.
    let _ = state.update(Message::Select(Some(cap)), &mut ctx);
    assert_eq!(ctx.selection.part(), Some(id));
    let d = derived(&state, &ctx);
    assert_eq!(d.selected, Some(cap));
    let _ = state.update(Message::Select(Some(bolt)), &mut ctx);
    let d = derived(&state, &ctx);
    assert_eq!((d.selected, d.detail.as_ref().map(|x| x.mode)), (Some(bolt), Some(ListMode::Local)));
    // The ring and its cap are cut with the bolt's two holes through each, a leg either side of the ring's middle.
    let r = ctx.doc.rocket();
    assert_eq!(flat::shapes(r, id)[0].circles.len(), 3, "the hole and two legs");
    assert_eq!(flat::shapes(r, cap)[0].circles.len(), 3);
    // Choosing the part elsewhere shows it.
    ctx.select_one(Some(tube));
    assert_eq!(derived(&state, &ctx).selected, Some(tube));
    let _ = state.view(&ctx);
}

#[test]
fn a_cup_is_one_made_row_with_its_bolt_after_it_and_is_not_a_flat_part() {
    use bowshock_model::{bay_fitting_id, BayFitting, Bulkhead, Face, Hardware, InternalKind};
    let (mut ctx, mut state, coupler) = with_bay();
    let tube = ctx.doc.rocket().parent_of(coupler).unwrap();
    let mut id = 0;
    ctx.doc.edit("Add a cup", |r| {
        r.remove_internal(coupler);
        r.attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 })
            .expect("fits");
        id = r.attach_internal(tube, 0.3 - 0.006, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hardware(Hardware::Eyebolt, Face::Aft))).expect("fits");
    });
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.units, false);
    let bolt = bay_fitting_id(id, BayFitting::Hardware(Face::Fore));
    let d = derived(&state, &ctx);
    let rows: Vec<PartId> = d.rows.iter().map(|r| r.part).collect();
    assert!(rows.windows(2).any(|w| w == [id, bolt]), "the bolt follows the cup: {rows:?}");
    let row = d.rows.iter().find(|r| r.part == id).unwrap();
    assert!(row.label.starts_with("Cup") && matches!(row.status, derive::Status::Local), "{:?}", row.label);
    assert!(d.rows.iter().find(|r| r.part == id).is_some_and(|r| r.requirement.contains("54")), "the diameters and the height");
    // Made, not cut from sheet: no flat shape for the cup.
    assert!(flat::shapes(ctx.doc.rocket(), id).is_empty());
    let _ = state.update(Message::Select(Some(id)), &mut ctx);
    let d = derived(&state, &ctx);
    assert_eq!((d.selected, d.detail.as_ref().map(|x| x.mode)), (Some(id), Some(ListMode::Local)));
    let _ = state.view(&ctx);
}

/// The width and height of each closed polygon in a DXF's `POLYLINE`s, mm (sorted, short side first).
fn dxf_polygons(text: &str) -> Vec<[f64; 2]> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut polygons: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut i = 0;
    while i + 1 < lines.len() {
        match (lines[i], lines[i + 1]) {
            ("0", "POLYLINE") => polygons.push(Vec::new()),
            ("0", "VERTEX") => {
                // Group codes 10 (x) and 20 (y) follow.
                let at = |code: &str| lines[i + 2..].windows(2).find(|w| w[0] == code).map(|w| w[1].parse::<f64>().unwrap()).unwrap();
                polygons.last_mut().unwrap().push((at("10"), at("20")));
            }
            _ => {}
        }
        i += 2;
    }
    polygons.iter().map(|p| extent(p)).collect()
}

fn extent(points: &[(f64, f64)]) -> [f64; 2] {
    let span = |f: fn(&(f64, f64)) -> f64| points.iter().map(f).fold(f64::MIN, f64::max) - points.iter().map(f).fold(f64::MAX, f64::min);
    let mut d = [span(|p| p.0), span(|p| p.1)];
    d.sort_by(f64::total_cmp);
    d
}

fn same(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01
}

#[test]
fn a_fin_sets_outline_exports_as_dxf_svg_and_pdf_at_one_to_one() {
    let (ctx, _) = example();
    let rocket = ctx.doc.rocket();
    let fins = needs(rocket).into_iter().find(|n| matches!(n.kind, NeedKind::Fins { .. })).expect("the example has fins");
    let NeedKind::Fins { count, .. } = fins.kind else { unreachable!() };
    let shapes = flat::shapes(rocket, fins.part);
    assert_eq!(shapes.len(), count as usize);
    let (x0, y0, x1, y1) = shapes[0].bounds().expect("an outline");
    let expected = {
        let mut d = [x1 - x0, y1 - y0];
        d.sort_by(f64::total_cmp);
        d
    };
    assert!(expected[0] > 20.0, "a fin is tens of millimetres: {expected:?}");
    let dir = std::env::temp_dir().join(format!("bowshock-cut-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    let path = dir.join("fins.dxf");
    export::write_cut(rocket, fins.part, export::CutFormat::Dxf, bowshock_parts::outline::Paper::A4, &path).expect("dxf");
    let dxf = std::fs::read_to_string(&path).unwrap();
    assert!(dxf.contains("$INSUNITS") && dxf.contains("POLYLINE"));
    let polygons = dxf_polygons(&dxf);
    assert_eq!(polygons.len(), count as usize);
    assert!(polygons.iter().all(|p| same(*p, expected)), "{polygons:?} vs {expected:?}");

    let path = dir.join("fins.svg");
    export::write_cut(rocket, fins.part, export::CutFormat::Svg, bowshock_parts::outline::Paper::A4, &path).expect("svg");
    let svg = std::fs::read_to_string(&path).unwrap();
    assert!(svg.contains("mm\" height=\""), "{svg}");
    let polygons: Vec<[f64; 2]> = svg
        .lines()
        .filter_map(|l| l.strip_prefix("<polygon points=\"")?.split('"').next())
        .map(|pts| extent(&pts.split(' ').map(|p| p.split_once(',').map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap())).unwrap()).collect::<Vec<_>>()))
        .collect();
    assert_eq!(polygons.len(), count as usize);
    assert!(polygons.iter().all(|p| same(*p, expected)), "{polygons:?} vs {expected:?}");

    let path = dir.join("fins.pdf");
    export::write_cut(rocket, fins.part, export::CutFormat::Pdf, bowshock_parts::outline::Paper::A4, &path).expect("pdf");
    let pdf = String::from_utf8(std::fs::read(&path).unwrap()).expect("the content is plain text");
    assert!(pdf.starts_with("%PDF-1.4"));
    // One scale in points per millimetre, then paths in millimetres.
    assert!(pdf.contains("2.8346 0 0 2.8346 0 0 cm"), "{pdf}");
    let mut polygons: Vec<Vec<(f64, f64)>> = Vec::new();
    for line in pdf.lines() {
        let n: Vec<&str> = line.split(' ').collect();
        match n.as_slice() {
            [x, y, "m"] => polygons.push(vec![(x.parse().unwrap(), y.parse().unwrap())]),
            [x, y, "l"] => polygons.last_mut().unwrap().push((x.parse().unwrap(), y.parse().unwrap())),
            _ => {}
        }
    }
    let polygons: Vec<[f64; 2]> = polygons.iter().map(|p| extent(p)).collect();
    assert_eq!(polygons.len(), count as usize);
    assert!(polygons.iter().all(|p| same(*p, expected)), "{polygons:?} vs {expected:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn manufacturing_a_part_says_so_in_the_list_and_orders_nothing_for_a_print() {
    let (mut ctx, mut state) = example();
    let all = needs(ctx.doc.rocket());
    let ring = all.iter().find(|n| matches!(n.kind, NeedKind::Ring { .. })).expect("the example has a ring").part;
    let _ = state.update(Message::Select(Some(ring)), &mut ctx);
    let _ = state.update(Message::SetMethod(ring, MethodPick::Print), &mut ctx);
    assert_eq!(choice(&ctx, ring).map(|c| c.method), Some(Method::Print));
    let d = derived(&state, &ctx);
    let row = d.rows.iter().find(|r| r.part == ring).expect("a row");
    assert_eq!((row.status.clone(), row.sub.as_str()), (derive::Status::Printed, "Manufacture \u{b7} 3D print"));
    assert_eq!(d.detail.as_ref().map(|x| x.mode), Some(ListMode::Print));
    assert!(d.order.lines.iter().all(|l| !l.for_parts.contains(&ring)) && !d.order.missing.contains(&ring));
    assert!(d.order.sheet_layouts.iter().all(|l| !l.group.owners.contains(&ring)) && d.order.own_stock.iter().all(|g| !g.owners.contains(&ring)));

    // Cut keeps listing its sheet or stock, and says Manufacture · Cut.
    let _ = state.update(Message::SetMethod(ring, MethodPick::Cut), &mut ctx);
    let d = derived(&state, &ctx);
    assert_eq!(d.rows.iter().find(|r| r.part == ring).map(|r| r.sub.as_str()), Some("Manufacture \u{b7} Cut"));
    assert!(d.order.sheet_layouts.iter().any(|l| l.group.owners.contains(&ring)) || d.order.own_stock.iter().any(|g| g.owners.contains(&ring)));
}

#[test]
fn a_nose_cone_can_be_printed_but_not_cut_and_a_tube_cannot_be_manufactured() {
    let (mut ctx, mut state) = example();
    let all = needs(ctx.doc.rocket());
    let nose = all.iter().find(|n| matches!(n.kind, NeedKind::Nose { .. })).expect("a nose cone").part;
    let tube = all.iter().find(|n| matches!(n.kind, NeedKind::Tube { .. })).expect("a tube").part;
    let _ = state.update(Message::Select(Some(nose)), &mut ctx);
    let d = derived(&state, &ctx);
    let detail = d.detail.as_ref().expect("detail");
    assert_eq!((detail.manufacture.0, detail.method), (&[Method::Print][..], Some(Method::Buy)));
    let _ = state.update(Message::SetMethod(nose, MethodPick::Print), &mut ctx);
    assert_eq!(derived(&state, &ctx).rows.iter().find(|r| r.part == nose).map(|r| r.status.clone()), Some(derive::Status::Printed));
    let _ = state.update(Message::Select(Some(tube)), &mut ctx);
    let d = derived(&state, &ctx);
    let detail = d.detail.as_ref().expect("detail");
    assert!(detail.manufacture.0.is_empty() && detail.method.is_none());
}

#[test]
fn the_export_file_is_named_after_the_part() {
    assert_eq!(export_name("Fin set", "svg"), "fin-set.svg");
    assert_eq!(export_name("  ", "stl"), "part.stl");
}

/// The triangles of a binary STL.
fn stl_triangles(bytes: &[u8]) -> Vec<[[f32; 3]; 3]> {
    let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    assert_eq!(bytes.len(), 84 + 50 * count);
    let f = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    (0..count).map(|i| std::array::from_fn(|v| std::array::from_fn(|c| f(84 + 50 * i + 12 + 12 * v + 4 * c)))).collect()
}

/// The size of the mesh's bounding box, which must start at the origin.
fn stl_extent(tris: &[[[f32; 3]; 3]]) -> [f64; 3] {
    std::array::from_fn(|c| {
        let hi = tris.iter().flatten().map(|p| f64::from(p[c])).fold(f64::MIN, f64::max);
        let lo = tris.iter().flatten().map(|p| f64::from(p[c])).fold(f64::MAX, f64::min);
        assert!(lo.abs() < 1e-3, "starts at the origin, axis {c}: {lo}");
        hi
    })
}

/// Every edge of the mesh is used once each way: a closed surface, wound consistently.
fn assert_closed(tris: &[[[f32; 3]; 3]]) {
    let key = |p: [f32; 3]| p.map(|v| (f64::from(v) * 1000.0).round() as i64);
    let mut edges: std::collections::HashMap<([i64; 3], [i64; 3]), i32> = std::collections::HashMap::new();
    for t in tris {
        for i in 0..3 {
            *edges.entry((key(t[i]), key(t[(i + 1) % 3]))).or_default() += 1;
        }
    }
    for (&(a, b), &n) in &edges {
        assert_eq!(n, 1, "edge {a:?}->{b:?} used {n} times");
        assert_eq!(edges.get(&(b, a)), Some(&1), "edge {a:?}->{b:?} has no partner");
    }
}

/// How many separate shells (triangles sharing a corner are one).
fn stl_shells(tris: &[[[f32; 3]; 3]]) -> usize {
    let key = |p: [f32; 3]| p.map(|v| (f64::from(v) * 1000.0).round() as i64);
    let mut ids: std::collections::HashMap<[i64; 3], usize> = std::collections::HashMap::new();
    let mut parent: Vec<usize> = Vec::new();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for t in tris {
        let idx: Vec<usize> = t
            .iter()
            .map(|&p| {
                *ids.entry(key(p)).or_insert_with(|| {
                    parent.push(parent.len());
                    parent.len() - 1
                })
            })
            .collect();
        for w in [(idx[0], idx[1]), (idx[1], idx[2])] {
            let (a, b) = (find(&mut parent, w.0), find(&mut parent, w.1));
            parent[b] = a;
        }
    }
    (0..parent.len()).filter(|&i| find(&mut parent, i) == i).count()
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("bowshock-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_rings_3d_export_is_its_exact_size_as_an_stl_and_a_3mf() {
    let (ctx, _) = example();
    let ring = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Ring { .. })).expect("the example has a ring");
    let NeedKind::Ring { od, thickness, .. } = ring.kind else { unreachable!() };
    let dir = temp_dir("ring");
    let stl = dir.join("ring.stl");
    export::write_print(ctx.doc.rocket(), ring.part, "Ring", &Default::default(), export::PrintFormat::Stl, &stl).expect("stl");
    let tris = stl_triangles(&std::fs::read(&stl).unwrap());
    assert_closed(&tris);
    assert_eq!(stl_shells(&tris), 1);
    let [x, y, z] = stl_extent(&tris);
    assert!((x - od * 1000.0).abs() < 0.01 && (y - od * 1000.0).abs() < 0.01 && (z - thickness * 1000.0).abs() < 0.01, "{x} × {y} × {z}");
    let mf = dir.join("ring.3mf");
    export::write_print(ctx.doc.rocket(), ring.part, "Ring", &Default::default(), export::PrintFormat::ThreeMf, &mf).expect("3mf");
    assert!(std::fs::read(&mf).unwrap().starts_with(b"PK\x03\x04"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_fin_is_printed_flat_and_spaced_on_the_bed() {
    let (ctx, _) = example();
    let fins = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Fins { .. })).expect("the example has fins");
    let NeedKind::Fins { count, thickness, .. } = fins.kind else { unreachable!() };
    let dir = temp_dir("fins");
    let path = dir.join("fins.stl");
    export::write_print(ctx.doc.rocket(), fins.part, "Fins", &Default::default(), export::PrintFormat::Stl, &path).expect("stl");
    let tris = stl_triangles(&std::fs::read(&path).unwrap());
    assert_closed(&tris);
    assert_eq!(stl_shells(&tris), count as usize, "one shell per fin");
    let [x, y, z] = stl_extent(&tris);
    // Each fin lies flat: it is as thick as the fin set along Z, whatever its chord and span.
    assert!((z - thickness * 1000.0).abs() < 0.01, "{z} vs {}", thickness * 1000.0);
    let outline = &flat::shapes(ctx.doc.rocket(), fins.part)[0];
    let (x0, y0, x1, y1) = outline.bounds().unwrap();
    let (w, h) = (x1 - x0, y1 - y0);
    assert!((y - h).abs() < 0.01, "{y} vs {h}");
    // Laid in a row, 5 mm apart.
    assert!((x - (w * f64::from(count) + 5.0 * f64::from(count - 1))).abs() < 0.01, "{x}");
    // Every fin on its own: z range of each shell is 0..thickness.
    let mut shells: std::collections::BTreeMap<i64, (f64, f64)> = std::collections::BTreeMap::new();
    for t in &tris {
        let cx = t.iter().map(|p| f64::from(p[0])).sum::<f64>() / 3.0;
        let fin = (cx / (w + 5.0)).floor() as i64;
        let e = shells.entry(fin).or_insert((f64::MAX, f64::MIN));
        for p in t {
            e.0 = e.0.min(f64::from(p[2]));
            e.1 = e.1.max(f64::from(p[2]));
        }
    }
    assert_eq!(shells.len(), count as usize);
    assert!(shells.values().all(|&(lo, hi)| lo.abs() < 1e-3 && (hi - thickness * 1000.0).abs() < 0.01));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_nose_cone_is_printed_as_the_options_say() {
    let (mut ctx, mut state) = example();
    let nose = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Nose { .. })).expect("a nose cone").part;
    let _ = state.update(Message::Select(Some(nose)), &mut ctx);
    let _ = state.update(Message::SetMethod(nose, MethodPick::Print), &mut ctx);
    // The defaults: one piece, 45° cone, hollow with the part's wall, closed tip, no eye-bolt hole, no split.
    let c = choice(&ctx, nose).expect("a choice");
    assert_eq!(c.print, bowshock_model::PrintOptions::default());
    assert_eq!((c.print.pieces, c.print.joint, c.print.solid, c.print.open_tip), (bowshock_model::Pieces::One, bowshock_model::Joint::Cone, false, false));
    assert!(c.print.wall.is_none() && c.print.ring.is_none() && c.print.eyebolt.is_none() && c.print.bed.is_none());
    // Edits are kept in the choice, one undo step each.
    let before = ctx.doc.undo_label().map(str::to_string);
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Pieces(bowshock_model::Pieces::Two)), &mut ctx);
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Set(PrintField::Bed, Some(0.2))), &mut ctx);
    let c = choice(&ctx, nose).unwrap();
    assert_eq!((c.print.pieces, c.print.bed), (bowshock_model::Pieces::Two, Some(0.2)));
    assert_ne!(ctx.doc.undo_label().map(str::to_string), before);
    let reloaded = Rocket::from_bytes(&ctx.doc.rocket().to_bytes()).unwrap();
    assert_eq!(reloaded.sourcing().get(&nose).map(|c| c.print), Some(c.print), "saved with the document");
    let d = derived(&state, &ctx);
    assert_eq!(d.detail.as_ref().map(|x| x.print), Some(c.print));
    assert!(d.detail.as_ref().and_then(|x| x.body).is_some());

    // The example's nose has no shoulder: one closed shell, exactly its length and diameter, at the part's own wall.
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Pieces(bowshock_model::Pieces::One)), &mut ctx);
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Set(PrintField::Bed, None)), &mut ctx);
    let dir = temp_dir("nose");
    let path = dir.join("nose.stl");
    let r = ctx.doc.rocket();
    let files = export::write_print(r, nose, "Nose", &choice(&ctx, nose).unwrap().print, export::PrintFormat::Stl, &path).expect("prints");
    assert_eq!(files, vec![path.clone()]);
    let tris = stl_triangles(&std::fs::read(&path).unwrap());
    assert_closed(&tris);
    assert_eq!(stl_shells(&tris), 1);
    let NeedKind::Nose { od, length, .. } = needs(r).into_iter().find(|n| n.part == nose).unwrap().kind else { unreachable!() };
    let [x, y, z] = stl_extent(&tris);
    assert!((x - od * 1000.0).abs() < 0.01 && (y - od * 1000.0).abs() < 0.01 && (z - length * 1000.0).abs() < 0.01, "{x} × {y} × {z}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_tube_has_nothing_to_print() {
    let (ctx, _) = example();
    let tube = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Tube { .. })).expect("a tube").part;
    let path = std::env::temp_dir().join("bowshock-never-written.stl");
    assert!(export::write_print(ctx.doc.rocket(), tube, "Tube", &Default::default(), export::PrintFormat::Stl, &path).is_err());
    assert!(!path.exists());
}

/// The example with a 50 mm shoulder on its nose cone, and the screen on it.
fn shouldered() -> (Ctx, State) {
    let mut ctx = Ctx::new();
    ctx.doc.replace(Rocket::from_bytes(include_bytes!("../../../bowshock/scripts/fixtures/print-shoulder.bowshock")).expect("the fixture loads"), None);
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.units, false);
    let mut state = State::new();
    let boot = Boot { active: Active::bundled(), inventory: Ok(Inventory::default()), settings: Ok(Settings::default()) };
    let _ = state.update(Message::Booted(Some(boot)), &mut ctx);
    (ctx, state)
}

fn preview_of(state: &State, ctx: &Ctx) -> Option<Rc<preview::Preview>> {
    state.manufactured_preview(ctx, &derived(state, ctx))
}

fn solid_of(p: &preview::Preview) -> &preview::Solid {
    match p {
        preview::Preview::Solid(s) => s,
        other => panic!("not a solid preview: {other:?}"),
    }
}

#[test]
fn the_top_strip_previews_a_part_to_print_and_the_rocket_when_it_is_bought() {
    let (mut ctx, mut state) = shouldered();
    let nose = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Nose { .. })).expect("a nose cone").part;
    let _ = state.update(Message::Select(Some(nose)), &mut ctx);
    // Bought: the rocket drawing.
    assert!(preview_of(&state, &ctx).is_none());
    let _ = state.update(Message::SetMethod(nose, MethodPick::Print), &mut ctx);
    let one = preview_of(&state, &ctx).expect("a preview");
    let s = solid_of(&one);
    assert!(s.revolved && s.instances.len() == 1 && s.title.contains("3D print") && s.title.contains("1 piece"), "{}", s.title);
    // The mesh is the export's: its triangles are those of the piece, and the cutaway has the section's faces at both planes.
    let piece = &export::print_pieces(ctx.doc.rocket(), nose, &Default::default()).unwrap()[0];
    assert_eq!(s.mesh.outer.len(), 3 * piece.mesh.triangles.len());
    assert!(!s.mesh.caps.is_empty());
    // Nothing changed: the same preview, not a new one.
    assert!(Rc::ptr_eq(&one, &preview_of(&state, &ctx).unwrap()));
    // Two pieces: two drawings of the mesh, one each, and a plain grid under them.
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Pieces(bowshock_model::Pieces::Two)), &mut ctx);
    let two = preview_of(&state, &ctx).expect("a preview");
    assert!(!Rc::ptr_eq(&one, &two));
    let s = solid_of(&two);
    assert_eq!((s.instances.len(), s.instances[0].parts, s.instances[1].parts), (2, (0, 0), (1, 1)));
    assert!(s.title.contains("2 pieces") && !s.bed.is_empty());
    // The pieces stand in a row across the view, 10 mm apart.
    let (a, b) = (s.instances[0].model.w_axis, s.instances[1].model.w_axis);
    assert!((b.y - a.y).abs() > 0.07 && (b.x - a.x).abs() < 1e-6, "{a:?} {b:?}");
    // A bed height: the split pieces on a bed outline of that side.
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Pieces(bowshock_model::Pieces::One)), &mut ctx);
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Set(PrintField::Bed, Some(0.12))), &mut ctx);
    let split = preview_of(&state, &ctx).expect("a preview");
    let s = solid_of(&split);
    assert_eq!(s.instances.len(), 3);
    assert!(s.title.contains("on a 120 mm bed"));
    // The bed's outline reaches 120 mm along each side (the box the camera frames is the bed's at least).
    assert!(s.max.x >= 0.1199 && -s.min.y >= 0.1199, "{:?} {:?}", s.min, s.max);
    // An eye-bolt hole too big for the shoulder: nothing to show, and why.
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Set(PrintField::Eyebolt, Some(0.2))), &mut ctx);
    assert!(matches!(&*preview_of(&state, &ctx).unwrap(), preview::Preview::Failed(why) if why.contains("eye-bolt")));
    // Buying it brings the rocket back.
    let _ = state.update(Message::SetMethod(nose, MethodPick::Premade), &mut ctx);
    assert!(preview_of(&state, &ctx).is_none());
}

#[test]
fn building_the_preview_of_a_nose_cone_takes_milliseconds() {
    let (mut ctx, mut state) = shouldered();
    let nose = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Nose { .. })).expect("a nose cone").part;
    let _ = state.update(Message::Select(Some(nose)), &mut ctx);
    let _ = state.update(Message::SetMethod(nose, MethodPick::Print), &mut ctx);
    let key = preview::Key {
        part: nose,
        method: Method::Print,
        print: Default::default(),
        cut: export::CutFormat::Dxf,
        paper: bowshock_parts::outline::Paper::A4,
        revision: 0,
    };
    let started = std::time::Instant::now();
    for _ in 0..5 {
        let _ = preview::build(ctx.doc.rocket(), &key, "Nose cone").expect("a preview");
    }
    let each = started.elapsed() / 5;
    eprintln!("preview of a nose cone: {each:?}");
    assert!(each < std::time::Duration::from_millis(250), "{each:?}");
}

#[test]
fn a_part_to_cut_previews_as_its_outline_on_the_chosen_page() {
    let (mut ctx, mut state) = example();
    let ring = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Ring { .. })).expect("a ring").part;
    let _ = state.update(Message::Select(Some(ring)), &mut ctx);
    // A ring is cut unless told otherwise.
    let on_sheet = preview_of(&state, &ctx).expect("a preview");
    let preview::Preview::Outline(o) = &*on_sheet else { panic!("{on_sheet:?}") };
    assert!(o.page.is_none() && o.title.contains("DXF") && o.shapes.len() == 1);
    let _ = state.update(Message::CutFormat(export::CutFormat::Pdf), &mut ctx);
    let mut sizes = Vec::new();
    for paper in [bowshock_parts::outline::Paper::A4, bowshock_parts::outline::Paper::Letter, bowshock_parts::outline::Paper::A3] {
        let _ = state.update(Message::Paper(paper), &mut ctx);
        let p = preview_of(&state, &ctx).expect("a preview");
        let preview::Preview::Outline(o) = &*p else { panic!("{p:?}") };
        let page = o.page.expect("the PDF's page");
        // The ring stands in the middle of the page.
        let (x0, y0, x1, y1) = bowshock_parts::outline::bounds(&o.shapes).unwrap();
        assert!(((x0 + x1) / 2.0 - page.size.0 / 2.0).abs() < 1e-6 && ((y0 + y1) / 2.0 - page.size.1 / 2.0).abs() < 1e-6);
        sizes.push(page.size);
    }
    assert_eq!(sizes, [(210.0, 297.0), (215.9, 279.4), (297.0, 420.0)]);
}

#[test]
fn the_fin_set_previews_flat_on_the_bed() {
    let (mut ctx, mut state) = example();
    let fins = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Fins { .. })).expect("fins").part;
    let _ = state.update(Message::Select(Some(fins)), &mut ctx);
    let _ = state.update(Message::SetMethod(fins, MethodPick::Print), &mut ctx);
    let p = preview_of(&state, &ctx).expect("a preview");
    let s = solid_of(&p);
    assert!(!s.revolved && s.instances.len() == 1 && s.mesh.caps.is_empty());
    // Flat: a few millimetres tall over a bed 366 mm long.
    assert!(s.min.z > -0.004 && s.max.x > 0.36, "{:?} {:?}", s.min, s.max);
}

#[test]
fn the_view_is_framed_afresh_for_a_new_part_and_kept_through_option_edits_that_leave_its_box() {
    let (mut ctx, mut state) = shouldered();
    let all = needs(ctx.doc.rocket());
    let nose = all.iter().find(|n| matches!(n.kind, NeedKind::Nose { .. })).expect("a nose cone").part;
    let ring = all.iter().find(|n| matches!(n.kind, NeedKind::Ring { .. })).expect("a ring").part;
    let _ = state.update(Message::Select(Some(nose)), &mut ctx);
    let _ = state.update(Message::SetMethod(nose, MethodPick::Print), &mut ctx);
    let camera = |state: &State, ctx: &Ctx| state.preview_camera(solid_of(&preview_of(state, ctx).unwrap()));
    let first = camera(&state, &ctx);
    // The part fills the view: its box, in a view of the strip's size, comes to within the margin.
    let p = preview_of(&state, &ctx).unwrap();
    let s = solid_of(&p);
    let size = state.preview_size.get();
    let tip = first.project(s.min, size);
    let base = first.project(s.max, size);
    assert!((tip.y - base.y).abs() > 0.8 * size.height, "{tip:?} {base:?} in {size:?}");
    // The user zooms; an edit that leaves the pieces' box alone keeps the zoom, and one that changes it frames it again.
    let _ = state.update(Message::PreviewNav(Nav::Zoom { factor: 1.5, offset: iced::Vector::new(0.0, 0.0) }), &mut ctx);
    let zoomed = camera(&state, &ctx);
    assert!(zoomed.scale > first.scale * 1.4);
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Joint(bowshock_model::Joint::Flat)), &mut ctx);
    assert_eq!(camera(&state, &ctx).scale, zoomed.scale);
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Pieces(bowshock_model::Pieces::Two)), &mut ctx);
    assert_ne!(camera(&state, &ctx).scale, zoomed.scale, "two pieces make a wider box");
    // A new part is framed afresh.
    let _ = state.update(Message::Select(Some(ring)), &mut ctx);
    let _ = state.update(Message::SetMethod(ring, MethodPick::Print), &mut ctx);
    assert_ne!(camera(&state, &ctx).scale, zoomed.scale);
}

#[test]
fn an_open_tip_is_ringed_in_the_whole_view_and_has_a_close_up_of_its_own() {
    let (mut ctx, mut state) = shouldered();
    let nose = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Nose { .. })).expect("a nose cone").part;
    let _ = state.update(Message::Select(Some(nose)), &mut ctx);
    let _ = state.update(Message::SetMethod(nose, MethodPick::Print), &mut ctx);
    let closed = preview_of(&state, &ctx).unwrap();
    assert!(solid_of(&closed).tip.is_none() && solid_of(&closed).marked.is_none());
    let _ = state.update(Message::PrintOption(nose, PrintEdit::OpenTip(true)), &mut ctx);
    let open = preview_of(&state, &ctx).unwrap();
    let s = solid_of(&open);
    let (lo, hi) = s.tip.expect("a box round the opening");
    assert!(hi.z - lo.z > 0.039 && hi.z - lo.z < 0.041 && (hi.y - lo.y - 0.0762).abs() < 1e-4, "{lo:?} {hi:?}");
    assert!(s.marked.as_ref().unwrap().vertices.len() > s.bed.vertices.len());
    // The close-up frames that box and turns the base's off.
    let whole = state.preview_camera(s);
    let _ = state.update(Message::CloseUp(true), &mut ctx);
    let _ = state.update(Message::TipCloseUp(true), &mut ctx);
    assert!(state.tip_close_up && !state.close_up);
    let near = state.preview_camera(s);
    assert!(near.scale > 3.0 * whole.scale, "{} vs {}", near.scale, whole.scale);
    assert!(near.is_ortho(), "square on to the section");
}
