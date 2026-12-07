//! Narrowing a list of products by material: the pure part of the Parts screen's material filter. The user picks any number
//! of materials; a product stays when its material is one of them. Nothing picked means no filtering, and while one is
//! active a product with no listed material is left out (it cannot be said to be any of them).

use std::collections::{BTreeMap, BTreeSet};

use crate::catalog::CatalogPart;

/// The material key of `part`, if the row lists one.
pub fn material_of(part: &CatalogPart) -> Option<&str> {
    part.material.as_deref().map(str::trim).filter(|m| !m.is_empty())
}

/// Whether `part` passes a material filter: always with nothing `picked`, else only when its material is one of them.
pub fn matches_materials(part: &CatalogPart, picked: &BTreeSet<String>) -> bool {
    picked.is_empty() || material_of(part).is_some_and(|m| picked.contains(m))
}

/// The products of `parts` that pass the material filter `picked` (the union of the picked materials), in order.
pub fn filter_materials<'a>(parts: impl IntoIterator<Item = &'a CatalogPart>, picked: &BTreeSet<String>) -> Vec<&'a CatalogPart> {
    parts.into_iter().filter(|p| matches_materials(p, picked)).collect()
}

/// How many of `parts` are of each material they list. Products with no material are not counted.
pub fn material_counts<'a>(parts: impl IntoIterator<Item = &'a CatalogPart>) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for key in parts.into_iter().filter_map(material_of) {
        *counts.entry(key.to_string()).or_default() += 1;
    }
    counts
}

/// The picked materials that `available` (see [`material_counts`]) still offers: a pick that no product of the list has is
/// dropped for that list rather than emptying it, and comes back when a list has it again.
pub fn active_materials(picked: &BTreeSet<String>, available: &BTreeMap<String, usize>) -> BTreeSet<String> {
    picked.iter().filter(|m| available.contains_key(*m)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Category, Confidence, Dims};

    fn part(id: &str, material: Option<&str>) -> CatalogPart {
        CatalogPart {
            id: id.to_string(),
            vendor: "loc".to_string(),
            url: String::new(),
            title: id.to_string(),
            variant: None,
            sku: None,
            price_usd: Some(1.0),
            available: None,
            fetched: String::new(),
            pack_qty: 1,
            category: Category::BodyTube,
            material: material.map(str::to_string),
            series: None,
            dims: Dims::default(),
            confidence: Confidence::default(),
            notes: None,
        }
    }

    fn picked(keys: &[&str]) -> BTreeSet<String> {
        keys.iter().map(|k| k.to_string()).collect()
    }

    fn ids(parts: &[&CatalogPart]) -> Vec<String> {
        parts.iter().map(|p| p.id.clone()).collect()
    }

    fn rows() -> Vec<CatalogPart> {
        vec![
            part("a", Some("cardboard")),
            part("b", Some("fiberglass")),
            part("c", Some("kraft_phenolic")),
            part("d", None),
            part("e", Some("cardboard")),
            part("f", Some("  ")),
        ]
    }

    #[test]
    fn two_picked_materials_give_the_union_in_order() {
        let rows = rows();
        assert_eq!(ids(&filter_materials(&rows, &picked(&["cardboard", "fiberglass"]))), ["a", "b", "e"]);
    }

    #[test]
    fn one_picked_material_keeps_only_that_one() {
        let rows = rows();
        assert_eq!(ids(&filter_materials(&rows, &picked(&["kraft_phenolic"]))), ["c"]);
    }

    #[test]
    fn nothing_picked_returns_everything_including_products_with_no_material() {
        let rows = rows();
        assert_eq!(ids(&filter_materials(&rows, &BTreeSet::new())), ["a", "b", "c", "d", "e", "f"]);
    }

    #[test]
    fn a_product_with_no_material_is_left_out_only_while_filtering() {
        let rows = rows();
        let none = part("x", None);
        assert!(matches_materials(&none, &BTreeSet::new()));
        assert!(!matches_materials(&none, &picked(&["cardboard"])));
        assert!(!matches_materials(&rows[5], &picked(&["cardboard"])), "a blank material is no material");
    }

    #[test]
    fn a_picked_material_no_product_has_gives_nothing() {
        let rows = rows();
        assert!(filter_materials(&rows, &picked(&["titanium"])).is_empty());
    }

    #[test]
    fn counts_cover_the_listed_materials_only() {
        let rows = rows();
        let counts = material_counts(&rows);
        assert_eq!(counts, BTreeMap::from([("cardboard".to_string(), 2), ("fiberglass".to_string(), 1), ("kraft_phenolic".to_string(), 1)]));
    }

    #[test]
    fn picks_a_list_does_not_offer_are_dropped_for_it() {
        let rows = rows();
        let counts = material_counts(&rows);
        assert_eq!(active_materials(&picked(&["cardboard", "titanium"]), &counts), picked(&["cardboard"]));
        assert!(active_materials(&picked(&["titanium"]), &counts).is_empty());
    }
}
