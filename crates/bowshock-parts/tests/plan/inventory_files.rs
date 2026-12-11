//! Inventory and settings files.

use super::*;

#[test]
fn inventory_missing_file_is_empty_and_corrupt_is_an_error() {
    let path = temp("inventory.json");
    assert_eq!(Inventory::load(&path).unwrap(), Inventory::default());
    std::fs::write(&path, "{ not json").unwrap();
    let err = Inventory::load(&path).unwrap_err();
    assert!(err.contains("inventory.json"), "{err}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
}

#[test]
fn inventory_round_trips_and_leaves_no_temp_file() {
    let catalog = catalog();
    let path = temp("nested/inventory.json");
    let mut inv = Inventory::default();
    let a = inv.add("Spare ring", Category::CenteringRing, Some("birch_plywood".into()), Dims { od_m: Some(0.0762), ..Dims::default() }, 2);
    let b = inv.receive(row(&catalog, "alwaysready", "Bulkheads", None), 3, "rocket.bowshock", &[4, 5]);
    inv.reserve(a, "rocket.bowshock", &[1]);
    inv.save(&path).unwrap();
    assert_eq!(Inventory::load(&path).unwrap(), inv);
    assert!(!path.with_file_name("inventory.json.tmp").exists());
    assert!(std::fs::read_to_string(&path).unwrap().contains("\n  "), "pretty JSON");
    assert_ne!(a, b);
}

#[test]
fn receive_merges_the_same_product_and_reserves() {
    let catalog = catalog();
    let sheet = row(&catalog, "giantleap", "G-10 Fiberglass Sheet", Some("0.125in"));
    let mut inv = Inventory::default();
    let id = inv.receive(sheet, 1, "a.bowshock", &[7]);
    assert_eq!(inv.receive(sheet, 2, "a.bowshock", &[7, 8]), id);
    assert_eq!(inv.receive(sheet, 1, "b.bowshock", &[]), id);
    assert_eq!(inv.items.len(), 1);
    let item = inv.get(id).unwrap();
    assert_eq!(item.qty, 4);
    assert_eq!(item.catalog_id.as_deref(), Some(sheet.id.as_str()));
    assert_eq!(item.category, Category::SheetStock);
    assert_eq!(item.reserved["a.bowshock"], vec![7, 8]);
    assert!(!item.reserved.contains_key("b.bowshock"));
    inv.release("a.bowshock");
    assert!(inv.get(id).unwrap().reserved.is_empty());
    assert!(inv.remove(id) && !inv.remove(id));
}

#[test]
fn owned_items_become_synthetic_catalog_rows() {
    let mut inv = Inventory::default();
    let a = inv.add("Ring", Category::CenteringRing, None, Dims { od_m: Some(0.0762), ..Dims::default() }, 2);
    let gone = inv.add("Used up", Category::Bulkhead, None, Dims::default(), 0);
    let rows = inv.to_parts();
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].id.as_str(), rows[0].vendor.as_str(), rows[0].price_usd), (owned_id(a).as_str(), "owned", Some(0.0)));
    assert_eq!(rows[0].available, Some(true));
    assert!(inv.get(gone).is_some());
    // Ids are not reused.
    inv.remove(a);
    assert!(inv.add("New", Category::Bulkhead, None, Dims::default(), 1) > gone);
}

#[test]
fn settings_defaults_and_round_trip() {
    let path = temp("sourcing.json");
    assert_eq!(Settings::load(&path).unwrap(), Settings::default());
    std::fs::write(&path, r#"{"shipping": {"loc": 5.5}, "excluded": ["pml"]}"#).unwrap();
    let s = Settings::load(&path).unwrap();
    assert_eq!((s.shipping_for("loc"), s.shipping_for("giantleap")), (5.5, DEFAULT_SHIPPING));
    assert!(s.excluded.contains("pml") && s.parts_server.is_none());
    let mut s = s;
    s.parts_server = Some("http://localhost:8080".into());
    s.save(&path).unwrap();
    assert_eq!(Settings::load(&path).unwrap(), s);
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert!(json["shipping"].is_object() && json["excluded"].is_array());
    std::fs::write(&path, "nope").unwrap();
    assert!(Settings::load(&path).is_err());
}
