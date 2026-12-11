//! Cut plans, sheet layouts, DXF, inventory, the order and the suggestion.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use bowshock_model::{Choice, Method, NoseShape};
use bowshock_parts::cutting::{self, families, KERF};
use bowshock_parts::descent::Descent;
use bowshock_parts::dxf::{self, Shape};
use bowshock_parts::fit::{Context, Filter};
use bowshock_parts::inventory::{owned_id, Inventory};
use bowshock_parts::plan::{self, Flats, Settings, Sources, DEFAULT_SHIPPING};
use bowshock_parts::require::{Need, NeedKind};
use bowshock_parts::sheet::{self, Placed, GAP};
use bowshock_parts::{Catalog, CatalogPart, Category, Choices, Dims};

const JSON: &[u8] = include_bytes!("../fixtures/mini_catalog.json");

fn catalog() -> Catalog {
    Catalog::from_json(JSON).unwrap()
}

fn temp(name: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("bowshock-parts-plan-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn row<'c>(catalog: &'c Catalog, vendor: &str, title: &str, variant: Option<&str>) -> &'c CatalogPart {
    catalog
        .parts
        .iter()
        .find(|p| p.vendor == vendor && p.title.starts_with(title) && variant.is_none_or(|v| p.variant.as_deref().is_some_and(|x| x.contains(v))))
        .unwrap_or_else(|| panic!("no row {vendor} {title}"))
}

fn buy(product: &str) -> Choice {
    Choice { method: Method::Buy, product: Some(product.to_string()), ..Choice::default() }
}

fn need(part: u64, kind: NeedKind) -> Need {
    Need { part, label: format!("part {part}"), parent: None, bay: None, group: kind.group(), kind }
}

fn tube(part: u64, length: f64) -> Need {
    need(part, NeedKind::Tube { od: 0.0794, wall: 0.0016, length, material: "kraft_phenolic".into() })
}

/// A G10 centering ring.
fn ring(part: u64, thickness: f64) -> Need {
    ring_of(part, thickness, "fiberglass")
}

fn ring_of(part: u64, thickness: f64, material: &str) -> Need {
    need(part, NeedKind::Ring { od: 0.0762, id: 0.030734, holes: 1, thickness, material: material.into() })
}

fn fins(part: u64) -> Need {
    need(part, NeedKind::Fins { count: 4, thickness: 0.00317, material: "fiberglass".into() })
}

fn sources<'a>(catalog: &'a Catalog, inventory: &'a Inventory, settings: &'a Settings, flats: &'a Flats) -> Sources<'a> {
    Sources { catalog, inventory, settings, flats }
}

fn assert_valid_layout(boxes: &[(f64, f64)], sheets: &[Vec<Placed>], size: (f64, f64)) {
    let mut seen = vec![false; boxes.len()];
    for sheet in sheets {
        for (i, a) in sheet.iter().enumerate() {
            assert!(!std::mem::replace(&mut seen[a.index], true), "part {} placed twice", a.index);
            let ra = rect(boxes, a);
            assert!(ra.0 >= -1e-9 && ra.1 >= -1e-9 && ra.2 <= size.0 + 1e-9 && ra.3 <= size.1 + 1e-9, "{ra:?} outside the sheet");
            for b in &sheet[i + 1..] {
                let rb = rect(boxes, b);
                let apart = ra.2 + GAP <= rb.0 + 1e-9 || rb.2 + GAP <= ra.0 + 1e-9 || ra.3 + GAP <= rb.1 + 1e-9 || rb.3 + GAP <= ra.1 + 1e-9;
                assert!(apart, "{ra:?} touches {rb:?}");
            }
        }
    }
    assert!(seen.iter().all(|s| *s), "a part was not placed");
}

fn rect(boxes: &[(f64, f64)], p: &Placed) -> (f64, f64, f64, f64) {
    let (w, h) = if p.rotated { (boxes[p.index].1, boxes[p.index].0) } else { boxes[p.index] };
    (p.x, p.y, p.x + w, p.y + h)
}

fn suggest(needs: &[Need], chosen: &Choices, inv: &Inventory, settings: &Settings, flats: &Flats, ctx: &Context) -> Choices {
    let catalog = catalog();
    let filter = Filter { vendors: None, in_stock_only: true };
    plan::suggest(needs, chosen, &sources(&catalog, inv, settings, flats), &filter, ctx)
}

fn cut_choice() -> Choice {
    Choice { method: Method::Cut, ..Choice::default() }
}

mod bays;
mod cut_plans;
mod dxf_export;
mod inventory_files;
mod orders;
mod sheets;
mod suggestions;
