//! Avionics bays, bulkheads and cups.

use super::*;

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
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.settings.units, false);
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
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.settings.units, false);
    (ctx, state, coupler)
}

#[test]
fn next_unsourced_reveals_a_component_in_a_closed_bay() {
    let (mut ctx, mut state, coupler) = with_bay();
    let tube = needs(ctx.doc.rocket()).iter().find(|n| matches!(n.kind, NeedKind::Tube { .. })).expect("a tube").part;
    let _ = state.update(Message::Select(Some(tube)), &mut ctx);
    let _ = state.update(Message::ShowOrder(true), &mut ctx);
    assert!(!tree::visible(&derived(&state, &ctx), &state.open_bays).contains(&coupler));
    let _ = state.update(Message::NextUnsourced, &mut ctx);
    let d = derived(&state, &ctx);
    assert_eq!(d.selected, Some(coupler));
    assert!(tree::visible(&d, &state.open_bays).contains(&coupler));
    assert!(!state.show_order, "the queue opens the compact side of the workspace that contains its destination");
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
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.settings.units, false);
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
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.settings.units, false);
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
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.settings.units, false);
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
