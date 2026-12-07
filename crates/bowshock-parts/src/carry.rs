//! Chosen products travel in the document: a copy of each product row a sourcing choice names, so the choice still reads
//! (title, vendor) on a machine whose catalogue no longer lists it.

use bowshock_model::{Carried, ProductCopy, Rocket};

use crate::catalog::{Catalog, CatalogPart};

/// `p` as the document stores it (its row as CBOR).
pub fn product_copy(p: &CatalogPart) -> ProductCopy {
    // A catalog row is plain strings and numbers; serialising it into a CBOR value cannot fail.
    let row = ciborium::Value::serialized(p).unwrap_or(ciborium::Value::Null);
    ProductCopy { id: p.id.clone(), row }
}

/// The copy of product `id` the document carries, if it has one that still reads.
pub fn carried_product(rocket: &Rocket, id: &str) -> Option<CatalogPart> {
    rocket.carried().products.iter().find(|c| c.id == id)?.row.deserialized().ok()
}

/// Brings `carried.products` in line with `rocket`'s sourcing choices: a copy of each chosen product the bundled catalogue
/// lists (refreshing any earlier copy), the existing copy kept for an id the catalogue lacks, and no copy for an id no choice names.
pub fn carry_products(rocket: &Rocket, carried: &mut Carried) {
    let catalog = Catalog::bundled();
    let mut out: Vec<ProductCopy> = Vec::new();
    for id in rocket.sourcing().values().filter_map(|c| c.product.as_deref()) {
        if out.iter().any(|c| c.id == id) {
            continue;
        }
        if let Some(p) = catalog.get(id) {
            out.push(product_copy(p));
        } else if let Some(old) = carried.products.iter().find(|c| c.id == id) {
            out.push(old.clone());
        }
    }
    carried.products = out;
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{Choice, PartKind, Rocket};

    fn rocket_choosing(ids: &[&str]) -> Rocket {
        let mut r = Rocket::default();
        for (i, id) in ids.iter().enumerate() {
            let tube = r.insert(0, PartKind::BodyTube { length: 0.5 + i as f64 * 0.1, diameter: 0.0762 }).expect("tube");
            assert!(r.set_sourcing(tube, Some(Choice { product: Some((*id).to_string()), ..Choice::default() })));
        }
        r
    }

    #[test]
    fn round_trips_a_bundled_part() {
        let part = Catalog::bundled().parts.first().expect("bundled catalogue has parts").clone();
        let copy = product_copy(&part);
        assert_eq!(copy.id, part.id);
        let mut r = Rocket::default();
        let mut c = Carried::default();
        c.products.push(copy);
        r.set_carried(c);
        assert_eq!(carried_product(&r, &part.id), Some(part));
        assert_eq!(carried_product(&r, "nope"), None);
    }

    #[test]
    fn carries_chosen_keeps_missing_drops_unnamed() {
        let cat = Catalog::bundled();
        let real = cat.parts.first().expect("part").clone();
        let mut gone = real.clone();
        gone.id = "zz:gone:0".to_string();
        let mut stale = real.clone();
        stale.id = "zz:unnamed:0".to_string();
        let r = rocket_choosing(&[&real.id, "zz:gone:0"]);
        let mut carried = Carried::default();
        carried.products.push(product_copy(&gone));
        carried.products.push(product_copy(&stale));
        carry_products(&r, &mut carried);
        let ids: Vec<_> = carried.products.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, [real.id.as_str(), "zz:gone:0"]);
    }
}
