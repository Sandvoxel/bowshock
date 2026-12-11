//! The cheapest suggestion.

use super::*;

#[test]
fn suggest_takes_the_best_candidate() {
    let catalog = catalog();
    let loc = row(&catalog, "loc", "Phenolic Airframe Tubing", None);
    let picked = suggest(&[tube(1, 0.9144)], &Choices::new(), &Inventory::default(), &Settings::default(), &Flats::new(), &Context::default());
    assert_eq!(picked[&1], buy(&loc.id));
}

#[test]
fn suggest_consolidates_vendors_when_shipping_dominates() {
    let catalog = catalog();
    let needs = [tube(1, 0.9144), need(2, NeedKind::Coupler { od: 0.0794, wall: 0.0016, length: 0.2 })];
    // Cheapest each is LOC; with $50 LOC shipping one Giant Leap order is cheaper.
    let mut settings = Settings::default();
    let cheap = suggest(&needs, &Choices::new(), &Inventory::default(), &settings, &Flats::new(), &Context::default());
    assert_eq!(catalog.get(cheap[&1].product.as_deref().unwrap()).unwrap().vendor, "loc");
    assert_eq!(catalog.get(cheap[&2].product.as_deref().unwrap()).unwrap().vendor, "loc");
    settings.shipping.insert("loc".into(), 50.0);
    let picked = suggest(&needs, &Choices::new(), &Inventory::default(), &settings, &Flats::new(), &Context::default());
    for part in [1, 2] {
        assert_eq!(catalog.get(picked[&part].product.as_deref().unwrap()).unwrap().vendor, "giantleap", "part {part}");
    }
    // The order of the suggestion is the cheaper one.
    let flats = Flats::new();
    let inv = Inventory::default();
    let src = sources(&catalog, &inv, &settings, &flats);
    let a = plan::order(&needs, &picked, &src);
    let b = plan::order(&needs, &cheap, &src);
    assert!(a.total < b.total, "{} vs {}", a.total, b.total);
}

#[test]
fn suggest_skips_excluded_vendors_and_honours_locks_and_kept_choices() {
    let catalog = catalog();
    let mut settings = Settings::default();
    settings.excluded.insert("loc".into());
    let picked = suggest(&[tube(1, 0.9144)], &Choices::new(), &Inventory::default(), &settings, &Flats::new(), &Context::default());
    assert_eq!(catalog.get(picked[&1].product.as_deref().unwrap()).unwrap().vendor, "giantleap");

    let lock = Choice { lock_vendor: Some("alwaysready".into()), ..Choice::default() };
    let picked = suggest(&[tube(1, 0.9144)], &[(1, lock)].into(), &Inventory::default(), &Settings::default(), &Flats::new(), &Context::default());
    assert_eq!(catalog.get(picked[&1].product.as_deref().unwrap()).unwrap().vendor, "alwaysready");
    assert_eq!(picked[&1].lock_vendor.as_deref(), Some("alwaysready"));

    let wildman = row(&catalog, "wildman", "G12-3.0", Some("60"));
    let kept = suggest(&[tube(1, 0.9144)], &[(1, buy(&wildman.id))].into(), &Inventory::default(), &Settings::default(), &Flats::new(), &Context::default());
    assert_eq!(kept[&1], buy(&wildman.id));
}

#[test]
fn suggest_prefers_owned_and_cuts_flat_parts_from_sheet() {
    let catalog = catalog();
    let mut inv = Inventory::default();
    let id = inv.add("My ring", Category::CenteringRing, None, Dims { od_m: Some(0.0762), id_m: Some(0.0307), thickness_m: Some(0.003), ..Dims::default() }, 3);
    let needs = [ring(1, 0.00317)];
    let picked = suggest(&needs, &Choices::new(), &inv, &Settings::default(), &Flats::new(), &Context::default());
    assert_eq!(picked[&1], Choice { method: Method::Buy, inventory: Some(id), ..Choice::default() });
    let picked = suggest(&needs, &Choices::new(), &Inventory::default(), &Settings::default(), &Flats::new(), &Context::default());
    assert_eq!(picked[&1], cut_choice());
    // No sheet of that thickness: the premade ring.
    let premade = suggest(&[ring(1, 0.01)], &Choices::new(), &Inventory::default(), &Settings::default(), &Flats::new(), &Context::default());
    assert_eq!(premade[&1], buy(&row(&catalog, "loc", "Centering Rings", Some("29mm")).id));
    // A method the user chose stays.
    let printed = Choice { method: Method::Print, ..Choice::default() };
    let kept = suggest(&needs, &[(1, printed.clone())].into(), &Inventory::default(), &Settings::default(), &Flats::new(), &Context::default());
    assert_eq!(kept[&1], printed);
}

#[test]
fn suggest_picks_a_chute_in_the_target_band() {
    let catalog = catalog();
    let chute = need(1, NeedKind::Chute { diameter: 0.9144, cd: 1.5, packed_diameter: 0.06, packed_length: 0.2, drogue: false, bore: Some(0.0762) });
    let ctx = Context { descent: [(1, Descent { mass: 2.0, mass_estimated: false, target: (0.0, 7.0) })].into() };
    let picked = suggest(&[chute], &Choices::new(), &Inventory::default(), &Settings::default(), &Flats::new(), &ctx);
    let elliptical = row(&catalog, "fruitychutes", "36\" Compact Elliptical", None);
    assert_eq!(picked[&1], buy(&elliptical.id));
}

#[test]
fn nose_need_is_a_plain_buy() {
    let catalog = catalog();
    let nose = need(1, NeedKind::Nose { od: 0.0794, length: 0.4, shape: NoseShape::VonKarman });
    let picked = suggest(&[nose], &Choices::new(), &Inventory::default(), &Settings::default(), &Flats::new(), &Context::default());
    let product = catalog.get(picked[&1].product.as_deref().unwrap()).unwrap();
    assert_eq!(product.category, Category::NoseCone);
    assert_eq!(product.dims.nose_shape.as_deref(), Some("von_karman"));
}
