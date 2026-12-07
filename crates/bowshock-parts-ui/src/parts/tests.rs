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
            assert_ne!(c.method, Method::Buy, "a flat part shown as cut from sheet is not swapped to premade");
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
    assert_eq!(derived(&state, &ctx).detail.as_ref().and_then(|x| x.flat), Some(Method::CutFromSheet));
    let _ = state.update(Message::SetMethod(ring, MethodPick::Dxf), &mut ctx);
    assert_eq!(choice(&ctx, ring).map(|c| c.method), Some(Method::SendOut));
    let d = derived(&state, &ctx);
    assert_eq!(d.rows.iter().find(|r| r.part == ring).map(|r| r.status.clone()), Some(derive::Status::Dxf));
    assert_eq!(d.detail.as_ref().map(|x| x.mode), Some(ListMode::Dxf));
    assert!(!d.order.send_out.is_empty());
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
    use bowshock_model::{bay_closure_id, Bay, BaySide, InternalKind};
    let (mut ctx, mut state) = example();
    let tube = ctx.doc.rocket().parts().iter().find(|p| matches!(p.kind, bowshock_model::PartKind::BodyTube { .. })).expect("a body tube").id;
    let mut coupler = 0;
    ctx.doc.edit("Add a bay", |r| {
        coupler = r.attach_internal(tube, 0.05, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.15, bay: None }).expect("fits");
        let bore = r.resolved(coupler).expect("resolved").inner_diameter;
        assert!(r.set_bay(coupler, Bay::default_for(bore)));
    });
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.units, false);
    let (plug, cap) = (bay_closure_id(coupler, BaySide::Fore, false), bay_closure_id(coupler, BaySide::Fore, true));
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
    assert_eq!(d.detail.as_ref().and_then(|x| x.flat), Some(Method::CutFromSheet));
    let _ = state.update(Message::SetMethod(cap, MethodPick::Dxf), &mut ctx);
    assert_eq!(choice(&ctx, cap).map(|c| c.method), Some(Method::SendOut));
    assert_eq!(choice(&ctx, coupler), None);
    assert_eq!(derived(&state, &ctx).selected, Some(cap));
    // The sheet plan has the closure's rod and bolt holes in its DXF.
    assert!(flat::shapes(ctx.doc.rocket(), cap)[0].circles.len() >= 3);

    // Choosing another part elsewhere (Build) shows that part, not the closure.
    ctx.select_one(Some(tube));
    assert_eq!(derived(&state, &ctx).selected, Some(tube));
    let _ = state.view(&ctx);
}
