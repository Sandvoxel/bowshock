//! Sheet layouts for flat parts.

use super::*;

fn best_sheet(
    material: Option<&str>,
    thickness: f64,
    parts: &[(f64, f64)],
    catalog: &Catalog,
    owned: &[CatalogPart],
) -> Option<(sheet::SheetOption, Vec<Vec<sheet::Placed>>, f64)> {
    sheet::best_of(&sheet::options(material, thickness, catalog, owned), parts)
}

fn rings_and_fins() -> Vec<(f64, f64)> {
    let mut parts = vec![(0.076, 0.076); 3];
    parts.extend(vec![(0.1, 0.08); 4]);
    parts
}

#[test]
fn rings_and_fins_fit_one_sheet() {
    let parts = rings_and_fins();
    let sheets = sheet::pack(&parts, (0.305, 0.305), GAP);
    assert_eq!(sheets.len(), 1);
    assert_valid_layout(&parts, &sheets, (0.305, 0.305));
}

#[test]
fn a_part_turns_only_when_it_must() {
    let sheets = sheet::pack(&[(0.4, 0.1)], (0.15, 0.5), GAP);
    assert_eq!(sheets.len(), 1);
    assert!(sheets[0][0].rotated);
    let sheets = sheet::pack(&[(0.1, 0.4)], (0.15, 0.5), GAP);
    assert!(!sheets[0][0].rotated);
}

#[test]
fn more_parts_open_more_sheets() {
    let parts = vec![(0.14, 0.14); 5];
    let sheets = sheet::pack(&parts, (0.305, 0.305), GAP);
    assert_eq!(sheets.len(), 2);
    assert_valid_layout(&parts, &sheets, (0.305, 0.305));
    assert!(sheet::pack(&[], (0.3, 0.3), GAP).is_empty());
}

#[test]
fn best_sheet_prices_the_layout() {
    let catalog = catalog();
    let g10 = row(&catalog, "giantleap", "G-10 Fiberglass Sheet", Some("0.125in"));
    let parts = vec![(0.076, 0.076); 3];
    let (option, layout, cost) = best_sheet(Some("fiberglass"), 0.00317, &parts, &catalog, &[]).unwrap();
    assert_eq!(option.part.as_deref(), Some(g10.id.as_str()));
    assert_eq!(option.size, (0.3048, 0.3048));
    assert_eq!((layout.len(), option.packs, cost), (1, 1, 32.49));
    // Thickness and material must match.
    assert!(best_sheet(Some("fiberglass"), 0.0025, &parts, &catalog, &[]).is_none());
    assert!(best_sheet(Some("carbon_fiber"), 0.00317, &parts, &catalog, &[]).is_none());
    // Too big for the sheet.
    assert!(best_sheet(Some("fiberglass"), 0.00317, &[(0.4, 0.4)], &catalog, &[]).is_none());
    // Several sheets cost several purchases.
    let (_, layout, cost) = best_sheet(Some("fiberglass"), 0.00317, &[(0.14, 0.14); 5], &catalog, &[]).unwrap();
    assert_eq!((layout.len(), cost), (2, 64.98));
}

#[test]
fn best_sheet_prefers_stock_in_store_and_owned_sheets() {
    let catalog = catalog();
    // The birch ply is cheaper but out of stock.
    let parts = vec![(0.076, 0.076); 3];
    let (option, _, cost) = best_sheet(None, 0.00317, &parts, &catalog, &[]).unwrap();
    assert_eq!(cost, 32.49);
    assert!(option.part.unwrap().starts_with("giantleap"));
    // Only the out-of-stock birch fits when nothing else is that material.
    let (option, _, cost) = best_sheet(Some("birch_plywood"), 0.003175, &parts, &catalog, &[]).unwrap();
    assert_eq!(cost, 7.25);
    assert!(option.part.unwrap().starts_with("nationalbalsa"));

    let mut inventory = Inventory::default();
    let dims = Dims { thickness_m: Some(0.00317), width_m: Some(0.3048), length_m: Some(0.3048), ..Dims::default() };
    let id = inventory.add("Scrap G10", Category::SheetStock, Some("fiberglass".into()), dims, 1);
    let owned = inventory.to_parts();
    let (option, layout, cost) = best_sheet(Some("fiberglass"), 0.00317, &parts, &catalog, &owned).unwrap();
    assert_eq!((option.owned, cost, layout.len()), (Some(id), 0.0, 1));
    // One owned sheet is not enough for two sheets of parts: buy.
    let (option, _, cost) = best_sheet(Some("fiberglass"), 0.00317, &[(0.14, 0.14); 5], &catalog, &owned).unwrap();
    assert_eq!((option.owned, cost), (None, 64.98));
}
