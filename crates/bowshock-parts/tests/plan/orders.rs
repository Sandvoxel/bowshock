//! The order: lines, shipping, sheets and CSV.

use super::*;

#[test]
fn tubes_on_one_product_are_cut_together() {
    let catalog = catalog();
    let loc = row(&catalog, "loc", "Phenolic Airframe Tubing", None);
    let needs = [tube(1, 0.9144), tube(2, 0.9144)];
    let choices: Choices = [(1, buy(&loc.id)), (2, buy(&loc.id))].into();
    let (inv, settings, flats) = Default::default();
    let order = plan::order(&needs, &choices, &sources(&catalog, &inv, &settings, &flats));
    assert_eq!(order.lines.len(), 1);
    let line = &order.lines[0];
    assert_eq!((line.vendor.as_str(), line.qty, line.unit_price, &line.for_parts[..]), ("loc", 2, Some(25.79), &[1, 2][..]));
    assert_eq!(line.product.as_deref(), Some(loc.id.as_str()));
    assert_eq!(order.cut_plans.len(), 1);
    assert_eq!(order.cut_plans[0].plan.bought.len(), 2);
    assert!(order.missing.is_empty());
    let (items, shipping) = order.per_vendor["loc"];
    assert!((items - 51.58).abs() < 1e-9);
    assert_eq!(shipping, DEFAULT_SHIPPING);
    assert!((order.total - 63.58).abs() < 1e-9);
}

#[test]
fn every_tube_of_a_motor_cluster_is_bought() {
    let catalog = catalog();
    let mount = row(&catalog, "alwaysready", "Airframes", Some("38"));
    let cluster = need(1, NeedKind::InnerTube { od: 0.041758, wall: 0.00157, length: 0.25, motor_mm: Some(38), count: 3 });
    let (inv, settings, flats) = Default::default();
    let order = plan::order(std::slice::from_ref(&cluster), &[(1, buy(&mount.id))].into(), &sources(&catalog, &inv, &settings, &flats));
    // three 250 mm pieces cut from one 304.8 mm tube each: three tubes to buy, all for the one part
    assert_eq!(order.cut_plans.len(), 1);
    assert_eq!(order.cut_plans[0].plan.bought.len(), 3, "{:?}", order.cut_plans[0].plan.bought);
    assert_eq!(order.lines.iter().map(|l| l.qty).sum::<u32>(), 3);
    assert_eq!(order.lines[0].for_parts, [1]);
    let lone = need(1, NeedKind::InnerTube { od: 0.041758, wall: 0.00157, length: 0.25, motor_mm: Some(38), count: 1 });
    let one = plan::order(std::slice::from_ref(&lone), &[(1, buy(&mount.id))].into(), &sources(&catalog, &inv, &settings, &flats));
    assert_eq!(one.lines.iter().map(|l| l.qty).sum::<u32>(), 1);
}

#[test]
fn shorter_pieces_may_use_a_longer_variant_of_the_product() {
    let catalog = catalog();
    let short = row(&catalog, "wildman", "G12-3.0", Some("30"));
    let needs = [tube(1, 0.7), tube(2, 0.7)];
    let choices: Choices = [(1, buy(&short.id)), (2, buy(&short.id))].into();
    let (inv, mut settings, flats) = (Inventory::default(), Settings::default(), Flats::new());
    settings.shipping.insert("wildman".into(), 5.0);
    let order = plan::order(&needs, &choices, &sources(&catalog, &inv, &settings, &flats));
    // One 60" at $124.09 beats two 30" at $62.92.
    assert_eq!(order.lines.len(), 1);
    assert_eq!((order.lines[0].variant.as_deref(), order.lines[0].qty), (Some("60\""), 1));
    assert!((order.total - (124.09 + 5.0)).abs() < 1e-9);
}

#[test]
fn a_piece_too_long_for_the_product_is_missing() {
    let catalog = catalog();
    let cardboard = row(&catalog, "loc", "Cardboard Airframes", None);
    let order =
        plan::order(&[tube(1, 0.9144)], &[(1, buy(&cardboard.id))].into(), &sources(&catalog, &Inventory::default(), &Settings::default(), &Flats::new()));
    assert_eq!(order.missing, vec![1]);
    assert!(order.lines.is_empty() && order.total == 0.0);
}

#[test]
fn packs_shipping_and_missing() {
    let catalog = catalog();
    let loc_ring = row(&catalog, "loc", "Centering Rings", Some("29mm"));
    let coupler = row(&catalog, "giantleap", "Phenolic Coupler", None);
    let needs = [
        ring(1, 0.00317),
        ring(2, 0.00317),
        ring(3, 0.00317),
        need(4, NeedKind::Coupler { od: 0.0762, wall: 0.0015, length: 0.2 }),
        tube(5, 0.5),
        tube(6, 0.5),
    ];
    let mut choices: Choices = [(1, buy(&loc_ring.id)), (2, buy(&loc_ring.id)), (3, buy(&loc_ring.id)), (4, buy(&coupler.id))].into();
    // Part 5 has a Buy choice with no product; part 6 has no choice at all.
    choices.insert(5, Choice::default());
    let mut settings = Settings::default();
    settings.shipping.insert("loc".into(), 4.0);
    let order = plan::order(&needs, &choices, &sources(&catalog, &Inventory::default(), &settings, &Flats::new()));
    // Three rings in packs of two: two packs.
    let rings = order.lines.iter().find(|l| l.vendor == "loc").unwrap();
    assert_eq!((rings.qty, rings.unit_price, &rings.for_parts[..]), (2, Some(8.6), &[1, 2, 3][..]));
    assert_eq!(order.per_vendor["loc"], (17.2, 4.0));
    assert_eq!(order.per_vendor["giantleap"], (7.99, DEFAULT_SHIPPING));
    assert!((order.total - (17.2 + 4.0 + 7.99 + DEFAULT_SHIPPING)).abs() < 1e-9);
    assert_eq!(order.missing, vec![5, 6]);
}

#[test]
fn owned_choices_make_no_line() {
    let catalog = catalog();
    let mut inv = Inventory::default();
    let id = inv.add("Ring", Category::CenteringRing, None, Dims { od_m: Some(0.0762), ..Dims::default() }, 1);
    let choices: Choices = [(1, Choice { inventory: Some(id), ..Choice::default() }), (2, Choice { inventory: Some(id + 9), ..Choice::default() })].into();
    let order = plan::order(&[ring(1, 0.003), ring(2, 0.003)], &choices, &sources(&catalog, &inv, &Settings::default(), &Flats::new()));
    assert!(order.lines.is_empty());
    assert!(order.per_vendor.is_empty());
    // The second names an item that is gone.
    assert_eq!(order.missing, vec![2]);
}

#[test]
fn flat_parts_share_sheets() {
    let catalog = catalog();
    let mut flats = Flats::new();
    flats.insert(4, vec![(0.1, 0.08); 4]);
    let needs = [ring(1, 0.00317), ring(2, 0.00317), ring(3, 0.00317), fins(4)];
    let choices: Choices = needs.iter().map(|n| (n.part, cut_choice())).collect();
    let order = plan::order(&needs, &choices, &sources(&catalog, &Inventory::default(), &Settings::default(), &flats));
    assert!(order.missing.is_empty(), "{:?}", order.missing);
    // Rings take the fins' G10: one sheet, one line.
    assert_eq!(order.lines.len(), 1);
    assert_eq!((order.lines[0].qty, order.lines[0].unit_price), (1, Some(32.49)));
    assert_eq!(order.lines[0].for_parts, vec![1, 2, 3, 4]);
    assert_eq!(order.sheet_layouts.len(), 1);
    let layout = &order.sheet_layouts[0];
    assert_eq!(layout.group.material.as_deref(), Some("fiberglass"));
    assert_eq!((layout.group.boxes.len(), layout.sheets.len(), layout.cost), (7, 1, 32.49));
    let mut owners = layout.group.owners.clone();
    owners.sort_unstable();
    assert_eq!(owners, vec![1, 2, 3, 4, 4, 4, 4]);
    assert_valid_layout(&layout.group.boxes, &layout.sheets, layout.sheet.size);
    assert!((order.total - (32.49 + DEFAULT_SHIPPING)).abs() < 1e-9);
}

#[test]
fn g10_rings_alone_take_the_cheapest_g10_sheet() {
    let catalog = catalog();
    let order = plan::order(&[ring(1, 0.00317)], &[(1, cut_choice())].into(), &sources(&catalog, &Inventory::default(), &Settings::default(), &Flats::new()));
    assert_eq!(order.lines.len(), 1);
    assert!(order.lines[0].title.contains("G-10"));
    // No sheet that thick: missing. A fin set with no boxes cannot be laid out either.
    let thick = plan::order(
        &[ring(1, 0.01), fins(2)],
        &[(1, cut_choice()), (2, cut_choice())].into(),
        &sources(&catalog, &Inventory::default(), &Settings::default(), &Flats::new()),
    );
    assert_eq!(thick.missing, vec![1, 2]);
    assert!(thick.lines.is_empty());
}

#[test]
fn plywood_parts_are_cut_from_own_stock_and_never_priced() {
    let catalog = catalog();
    let needs = [ring_of(1, 0.003175, "birch_plywood"), ring_of(2, 0.006, "birch_plywood"), ring(3, 0.00317)];
    let choices: Choices = needs.iter().map(|n| (n.part, cut_choice())).collect();
    let order = plan::order(&needs, &choices, &sources(&catalog, &Inventory::default(), &Settings::default(), &Flats::new()));
    // The plywood rings, even the 6 mm one no store stocks, need nothing bought and are not missing; the G10 ring is bought.
    assert!(order.missing.is_empty(), "{:?}", order.missing);
    assert_eq!(order.own_stock.iter().flat_map(|g| g.owners.clone()).collect::<Vec<_>>(), vec![1, 2]);
    assert_eq!(order.lines.len(), 1);
    assert_eq!(order.lines[0].for_parts, vec![3]);
    // Suggest leaves a plywood ring to be cut from stock.
    let picked =
        suggest(&[ring_of(1, 0.006, "birch_plywood")], &Choices::new(), &Inventory::default(), &Settings::default(), &Flats::new(), &Context::default());
    assert_eq!(picked[&1], cut_choice());
}

#[test]
fn a_pinned_sheet_is_used() {
    let catalog = catalog();
    let birch = row(&catalog, "nationalbalsa", "1/8 x 12 x 12 Birch", None);
    let choice = Choice { method: Method::Cut, product: Some(birch.id.clone()), ..Choice::default() };
    let order = plan::order(&[ring(1, 0.003175)], &[(1, choice)].into(), &sources(&catalog, &Inventory::default(), &Settings::default(), &Flats::new()));
    assert_eq!(order.lines.len(), 1);
    assert_eq!(order.lines[0].product.as_deref(), Some(birch.id.as_str()));
    assert_eq!(order.sheet_layouts[0].group.material.as_deref(), Some("birch_plywood"));
}

#[test]
fn received_sheets_cover_their_original_cut_but_not_a_different_documents_cut() {
    let catalog = catalog();
    let sheet = row(&catalog, "nationalbalsa", "1/8 x 12 x 12 Birch", None);
    let choice = Choice { method: Method::Cut, product: Some(sheet.id.clone()), ..Choice::default() };
    let choices = [(1, choice)].into();
    let design = [ring(1, 0.003175)];
    let (mut inv, settings, mut flats) = (Inventory::default(), Settings::default(), Flats::new());
    let order = plan::order_for_document(&design, &choices, &sources(&catalog, &inv, &settings, &flats), Some("original"));
    let (lines, assigned) = order.receive(&catalog, &mut inv, "original");
    assert_eq!(lines, 1);

    let original = plan::order_for_document(&design, &choices, &sources(&catalog, &inv, &settings, &flats), Some("original"));
    assert!(original.lines.is_empty());
    assert_eq!(original.sheet_layouts[0].sheet.owned, Some(assigned[&1]));
    let other = plan::order_for_document(&design, &choices, &sources(&catalog, &inv, &settings, &flats), Some("other"));
    assert_eq!(other.lines[0].product.as_deref(), Some(sheet.id.as_str()));

    flats.insert(1, vec![(0.25, 0.25); 2]);
    let changed = plan::order_for_document(&design, &choices, &sources(&catalog, &inv, &settings, &flats), Some("original"));
    assert_eq!(changed.lines[0].qty, 2);
}

#[test]
fn owned_sheets_cost_nothing() {
    let catalog = catalog();
    let mut inv = Inventory::default();
    let dims = Dims { thickness_m: Some(0.00317), width_m: Some(0.3048), length_m: Some(0.3048), ..Dims::default() };
    inv.add("Scrap G10", Category::SheetStock, Some("fiberglass".into()), dims, 1);
    let order = plan::order(&[ring(1, 0.00317)], &[(1, cut_choice())].into(), &sources(&catalog, &inv, &Settings::default(), &Flats::new()));
    assert!(order.lines.is_empty() && order.missing.is_empty());
    assert_eq!((order.sheet_layouts[0].cost, order.sheet_layouts[0].sheet.owned), (0.0, Some(0)));
    assert_eq!(order.total, 0.0);
}

#[test]
fn csv_quotes_fields() {
    let mut order = plan::Order::default();
    order.lines.push(plan::OrderLine {
        vendor: "loc".into(),
        title: "Tube, 3\" phenolic".into(),
        variant: None,
        sku: Some("PT-3.0".into()),
        qty: 2,
        unit_price: Some(25.79),
        url: "https://example.com/p?a=1,2".into(),
        product: Some("loc:1:2".into()),
        for_parts: vec![3, 9],
    });
    order.lines.push(plan::OrderLine {
        vendor: "dxf".into(),
        title: "DXF: fiberglass 3.17 mm".into(),
        variant: None,
        sku: None,
        qty: 1,
        unit_price: None,
        url: String::new(),
        product: None,
        for_parts: vec![1],
    });
    let csv = plan::csv(&order);
    let rows: Vec<&str> = csv.lines().collect();
    assert_eq!(rows[0], "vendor,title,variant,sku,qty,unit_price,url,for_parts");
    assert_eq!(rows[1], r#"loc,"Tube, 3"" phenolic",,PT-3.0,2,25.79,"https://example.com/p?a=1,2",3;9"#);
    assert_eq!(rows[2], "dxf,DXF: fiberglass 3.17 mm,,,1,,,1");
    assert_eq!(rows.len(), 3);
}
