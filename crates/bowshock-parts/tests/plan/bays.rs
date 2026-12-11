//! A bay's rods and hardware, and manufacturing methods.

use super::*;

/// A rocket with one default avionics bay (a nose, a tube and a coupler with two closed ends).
fn bay_rocket() -> bowshock_model::Rocket {
    use bowshock_model::{Bay, InternalKind, PartKind, Rocket};
    let mut rocket = Rocket::default();
    rocket.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.076, tip_radius: 0.0 }).unwrap();
    let tube = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.076 }).unwrap();
    let coupler = rocket.attach_internal(tube, 0.1, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
    assert!(rocket.set_bay(coupler, Bay::default_for(0.07)));
    rocket
}

#[test]
fn a_cup_is_an_unpriced_made_line_and_never_missing() {
    use bowshock_model::{Bulkhead, InternalKind};
    let mut rocket = bay_rocket();
    let tube = rocket.parts()[1].id;
    let coupler = rocket.internals().iter().find(|p| p.kind.bay().is_some()).unwrap().id;
    rocket.remove_internal(coupler);
    rocket
        .attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let cup = rocket.attach_internal(tube, 0.3 - 0.006, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
    let wanted = bowshock_parts::require::needs(&rocket);
    let (catalog, inventory, settings, flats) = (catalog(), Inventory::default(), Settings::default(), Flats::new());
    let src = sources(&catalog, &inventory, &settings, &flats);
    let need = wanted.iter().find(|n| n.part == cup).unwrap();
    assert!(plan::is_local(&need.kind) && !plan::is_flat(&need.kind));
    let order = plan::order(&wanted, &Choices::new(), &src);
    assert!(!order.missing.contains(&cup), "{:?}", order.missing);
    let made: Vec<_> = order.lines.iter().filter(|l| l.vendor == plan::MADE_VENDOR).collect();
    assert_eq!(made.len(), 1);
    assert!(made[0].title.starts_with("Cup \u{d8}") && made[0].title.contains("over a \u{d8}54 mm tube"), "{}", made[0].title);
    assert_eq!((made[0].qty, made[0].for_parts.clone(), made[0].unit_price, made[0].product.clone()), (1, vec![cup], None, None));
    assert!(order.lines.iter().all(|l| l.vendor != plan::LOCAL_VENDOR));
    assert!(!order.per_vendor.contains_key(plan::MADE_VENDOR));
    // Nothing in the catalog is offered for it.
    let suggested = plan::suggest(&wanted, &Choices::new(), &src, &Filter::default(), &Context::default());
    assert!(!suggested.contains_key(&cup));
}

#[test]
fn a_bays_rods_and_hardware_are_unpriced_shopping_lines_and_never_missing() {
    let rocket = bay_rocket();
    let wanted = bowshock_parts::require::needs(&rocket);
    let (catalog, inventory, settings, flats) = (catalog(), Inventory::default(), Settings::default(), Flats::new());
    let src = sources(&catalog, &inventory, &settings, &flats);
    let local = |order: &plan::Order| order.lines.iter().filter(|l| l.vendor == plan::LOCAL_VENDOR).cloned().collect::<Vec<_>>();

    // With no choice at all the rods and bolts are sourced; the coupler tube and the (own-stock) closures are the ones with none.
    let order = plan::order(&wanted, &Choices::new(), &src);
    let local_parts: Vec<_> = wanted.iter().filter(|n| plan::is_local(&n.kind)).map(|n| n.part).collect();
    assert_eq!(local_parts.len(), 3, "the rods and a bolt on each end");
    assert!(local_parts.iter().all(|p| !order.missing.contains(p)), "{:?}", order.missing);
    let lines = local(&order);
    assert_eq!(lines.len(), 2, "the two bolts are one line: {lines:?}");
    assert_eq!(lines[0].title, "1/4-20 all-thread, 216.6 mm + 4 nuts");
    assert_eq!((lines[0].qty, lines[0].for_parts.clone()), (2, vec![local_parts[0]]));
    assert_eq!(lines[1].title, "U-bolt for 5.5 mm wire");
    assert_eq!((lines[1].qty, lines[1].for_parts.clone()), (2, vec![local_parts[1], local_parts[2]]));
    assert!(lines.iter().all(|l| l.unit_price.is_none() && l.product.is_none() && l.url.is_empty()));
    // Unpriced: no vendor total, no shipping.
    assert!(!order.per_vendor.contains_key(plan::LOCAL_VENDOR));
    assert_eq!(order.total, 0.0);

    // A choice for them changes nothing (they match no product), and the suggestion does not try to.
    let some = Choice { method: Method::Buy, product: Some("x:y:z".into()), ..Choice::default() };
    let choices: Choices = local_parts.iter().map(|p| (*p, some.clone())).collect();
    assert_eq!(local(&plan::order(&wanted, &choices, &src)), lines);
    let suggested = plan::suggest(&wanted, &Choices::new(), &src, &Filter::default(), &Context::default());
    assert!(local_parts.iter().all(|p| !suggested.contains_key(p)));

    // The shopping list is part of the CSV export: vendor, title and quantity, no price.
    let csv = plan::csv(&order);
    assert!(csv.contains("local,\"1/4-20 all-thread, 216.6 mm + 4 nuts\",,,2,,,"), "{csv}");
    assert!(csv.contains("local,U-bolt for 5.5 mm wire,,,2,,,"), "{csv}");

    // An open end has no bolt and no nut; an eyebolt is asked for by name.
    let mut changed = rocket.clone();
    let coupler = changed.internals().iter().find(|p| p.kind.bay().is_some()).unwrap().id;
    let mut bay = changed.bay(coupler).unwrap().clone();
    bay.aft.closed = false;
    bay.fore.disc.hardware = bowshock_model::Hardware::Eyebolt;
    assert!(changed.set_bay(coupler, bay));
    let titles: Vec<String> = local(&plan::order(&bowshock_parts::require::needs(&changed), &Choices::new(), &src)).into_iter().map(|l| l.title).collect();
    assert_eq!(titles.len(), 2, "{titles:?}");
    assert!(titles[0].ends_with("+ 2 nuts") && titles[1] == "Eyebolt for 5.5 mm wire", "{titles:?}");
}

#[test]
fn what_can_be_manufactured_depends_on_the_kind_of_part() {
    let material = || "fiberglass".to_string();
    let print_or_cut: &[Method] = &[Method::Print, Method::Cut];
    for kind in [
        NeedKind::Fins { count: 3, thickness: 0.003, material: material() },
        NeedKind::Ring { od: 0.076, id: 0.054, holes: 1, thickness: 0.006, material: material() },
        NeedKind::Bulkhead { od: 0.076, thickness: 0.006, material: material() },
    ] {
        assert_eq!(plan::manufacture_methods(&kind), print_or_cut, "{kind:?}");
    }
    for kind in [NeedKind::Nose { od: 0.076, length: 0.3, shape: NoseShape::TangentOgive }, NeedKind::Transition { fore: 0.076, aft: 0.05, length: 0.1 }] {
        assert_eq!(plan::manufacture_methods(&kind), &[Method::Print], "{kind:?}");
        assert!(plan::allows(&kind, Method::Print) && !plan::allows(&kind, Method::Cut));
    }
    for kind in [
        NeedKind::Tube { od: 0.076, wall: 0.002, length: 0.5, material: material() },
        NeedKind::InnerTube { od: 0.054, wall: 0.002, length: 0.3, motor_mm: Some(54), count: 1 },
        NeedKind::Coupler { od: 0.074, wall: 0.002, length: 0.2 },
        NeedKind::Chute { diameter: 1.0, cd: 1.5, packed_diameter: 0.07, packed_length: 0.2, drogue: false, bore: None },
        NeedKind::Streamer { length: 0.5, width: 0.05 },
        NeedKind::ShockCord { length: 3.0 },
    ] {
        assert!(plan::manufacture_methods(&kind).is_empty(), "{kind:?}");
        assert!(!plan::allows(&kind, Method::Print) && !plan::allows(&kind, Method::Cut));
        assert_eq!(plan::method_for(&kind, None), None);
    }
    // A method a part cannot use means buying it.
    let nose = NeedKind::Nose { od: 0.076, length: 0.3, shape: NoseShape::TangentOgive };
    let cut = Choice { method: Method::Cut, ..Choice::default() };
    assert_eq!(plan::method_for(&nose, Some(&cut)), Some(Method::Buy));
    assert_eq!(plan::method_for(&nose, None), Some(Method::Buy));
}

#[test]
fn a_printed_part_lists_nothing_and_a_cut_part_keeps_its_sheet() {
    let ring = NeedKind::Ring { od: 0.076, id: 0.054, holes: 1, thickness: 0.00318, material: "fiberglass".to_string() };
    let need = need(7, ring);
    let catalog = Catalog::bundled();
    let inventory = Inventory::default();
    let settings = Settings::default();
    let flats = Flats::new();
    let src = Sources { catalog, inventory: &inventory, settings: &settings, flats: &flats };
    let printed: Choices = [(7, Choice { method: Method::Print, ..Choice::default() })].into();
    let order = plan::order(std::slice::from_ref(&need), &printed, &src);
    assert!(order.lines.is_empty() && order.missing.is_empty() && order.sheet_layouts.is_empty() && order.own_stock.is_empty());
    let cut: Choices = [(7, Choice { method: Method::Cut, ..Choice::default() })].into();
    let order = plan::order(std::slice::from_ref(&need), &cut, &src);
    assert_eq!(order.sheet_layouts.len() + order.own_stock.len() + order.missing.len(), 1, "{order:?}");
}
