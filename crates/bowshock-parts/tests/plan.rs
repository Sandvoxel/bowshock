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

const JSON: &[u8] = include_bytes!("fixtures/mini_catalog.json");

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
    need(part, NeedKind::Ring { od: 0.0762, id: 0.030734, thickness, material: material.into() })
}

fn fins(part: u64) -> Need {
    need(part, NeedKind::Fins { count: 4, thickness: 0.00317, material: "fiberglass".into() })
}

fn sources<'a>(catalog: &'a Catalog, inventory: &'a Inventory, settings: &'a Settings, flats: &'a Flats) -> Sources<'a> {
    Sources { catalog, inventory, settings, flats }
}

// ---- cutting ----

/// The cut plan of each 3.0"-bore body tube product family for `pieces`, with its family key.
fn family_plans(catalog: &Catalog, pieces: &[f64]) -> Vec<(String, Option<cutting::CutPlan>)> {
    let rows = catalog.by_category(Category::BodyTube).filter(|p| p.dims.id_m.is_some_and(|i| (i - 0.0762).abs() <= 0.0002));
    families(rows)
        .into_iter()
        .map(|(key, rows)| {
            let stocks: Vec<(f64, f64)> = rows.iter().map(|p| (p.dims.length_m.unwrap(), p.price_usd.unwrap())).collect();
            (key, cutting::cut(pieces, &stocks, KERF))
        })
        .collect()
}

fn cheapest(plans: &[(String, Option<cutting::CutPlan>)]) -> (&str, &cutting::CutPlan) {
    plans.iter().filter_map(|(k, p)| p.as_ref().map(|p| (k.as_str(), p))).min_by(|a, b| a.1.total.total_cmp(&b.1.total)).unwrap()
}

#[test]
fn two_36_inch_pieces_buy_loc_phenolic() {
    let catalog = catalog();
    let plans = family_plans(&catalog, &[0.9144, 0.9144]);
    let (key, plan) = cheapest(&plans);
    let loc = row(&catalog, "loc", "Phenolic Airframe Tubing", None);
    assert_eq!(key, loc.product_key());
    assert!((plan.total - 51.58).abs() < 1e-9, "{}", plan.total);
    assert_eq!(plan.bought.len(), 2);
    assert!(plan.bought.iter().all(|b| b.0 == 0.9144 && b.2 == vec![0.9144]));
    assert!(!plan.approximate);
    // The 34" cardboard cannot hold a 36" piece.
    let cardboard = row(&catalog, "loc", "Cardboard Airframes", None);
    assert!(plans.iter().find(|(k, _)| k == cardboard.product_key()).unwrap().1.is_none());
}

#[test]
fn shortened_pieces_buy_cardboard() {
    let catalog = catalog();
    let plans = family_plans(&catalog, &[0.8636, 0.8636]);
    let (key, plan) = cheapest(&plans);
    assert_eq!(key, row(&catalog, "loc", "Cardboard Airframes", None).product_key());
    assert!((plan.total - 28.32).abs() < 1e-9, "{}", plan.total);
    assert_eq!(plan.bought.len(), 2);
}

#[test]
fn families_group_variants_of_one_product() {
    let catalog = catalog();
    let all = families(catalog.by_category(Category::BodyTube));
    let wildman = row(&catalog, "wildman", "G12-3.0", Some("30")).product_key().to_string();
    assert_eq!(all[&wildman].len(), 2);
    assert!(all.values().all(|rows| rows.iter().all(|p| p.product_key() == rows[0].product_key())));
}

#[test]
fn kerf_rule() {
    // A piece as long as the stock fits; two pieces need one kerf between them.
    let one = cutting::cut(&[0.9144], &[(0.9144, 10.0)], KERF).unwrap();
    assert_eq!((one.bought.len(), one.total), (1, 10.0));
    let two = cutting::cut(&[0.4485, 0.4485], &[(0.9, 10.0)], KERF).unwrap();
    assert_eq!(two.bought.len(), 1);
    let apart = cutting::cut(&[0.4486, 0.4486], &[(0.9, 10.0)], KERF).unwrap();
    assert_eq!(apart.bought.len(), 2);
    assert!(cutting::cut(&[0.91], &[(0.9, 10.0)], KERF).is_none());
    let none = cutting::cut(&[], &[(0.9, 10.0)], KERF).unwrap();
    assert_eq!((none.bought.len(), none.total), (0, 0.0));
}

#[test]
fn mixed_lengths_take_the_cheapest_mix() {
    // 0.9 needs the long stock; 0.45 fits the short one: 10 + 6 beats 2 × 10.
    let plan = cutting::cut(&[0.45, 0.9], &[(1.0, 10.0), (0.5, 6.0)], KERF).unwrap();
    assert_eq!(plan.total, 16.0);
    assert!((plan.waste - (1.5 - 1.35)).abs() < 1e-9);
}

/// The cheapest price by trying every assignment of pieces to bins and stock types.
fn brute(pieces: &[f64], stocks: &[(f64, f64)], bins: &mut Vec<(usize, f64)>, i: usize) -> f64 {
    if i == pieces.len() {
        return bins.iter().map(|b| stocks[b.0].1).sum();
    }
    let p = pieces[i];
    let mut best = f64::INFINITY;
    for b in 0..bins.len() {
        let (s, load) = bins[b];
        if load + p + KERF <= stocks[s].0 + KERF + 1e-9 {
            bins[b].1 += p + KERF;
            best = best.min(brute(pieces, stocks, bins, i + 1));
            bins[b].1 -= p + KERF;
        }
    }
    for s in 0..stocks.len() {
        if p <= stocks[s].0 + 1e-9 {
            bins.push((s, p + KERF));
            best = best.min(brute(pieces, stocks, bins, i + 1));
            bins.pop();
        }
    }
    best
}

#[test]
fn exact_search_matches_brute_force() {
    let mut seed = 12345u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / f64::from(1u32 << 31)
    };
    for _ in 0..60 {
        let n = 2 + (next() * 5.0) as usize;
        let pieces: Vec<f64> = (0..n).map(|_| 0.1 + next() * 0.7).collect();
        let stocks: Vec<(f64, f64)> = (0..3).map(|_| (0.8 + next() * 1.2, 5.0 + (next() * 20.0).round())).collect();
        let mut sorted = pieces.clone();
        sorted.sort_by(|a, b| b.total_cmp(a));
        let want = brute(&sorted, &stocks, &mut Vec::new(), 0);
        let plan = cutting::cut(&pieces, &stocks, KERF).unwrap();
        assert!((plan.total - want).abs() < 1e-9, "{pieces:?} {stocks:?}: {} vs {want}", plan.total);
        let mut cut: Vec<f64> = plan.bought.iter().flat_map(|b| b.2.clone()).collect();
        cut.sort_by(|a, b| b.total_cmp(a));
        assert_eq!(cut, sorted);
        for (len, _, held) in &plan.bought {
            assert!(held.iter().sum::<f64>() + KERF * (held.len() - 1) as f64 <= len + 1e-9);
        }
        assert!(!plan.approximate);
    }
}

#[test]
fn many_pieces_are_approximate() {
    let pieces = vec![0.1; 13];
    let plan = cutting::cut(&pieces, &[(1.0, 5.0)], KERF).unwrap();
    assert!(plan.approximate);
    assert_eq!(plan.bought.iter().map(|b| b.2.len()).sum::<usize>(), 13);
    assert_eq!(plan.total, 10.0);
    for (len, _, held) in &plan.bought {
        assert!(held.iter().sum::<f64>() + KERF * (held.len() - 1) as f64 <= len + 1e-9);
    }
    assert!(!cutting::cut(&pieces[..12], &[(1.0, 5.0)], KERF).unwrap().approximate);
}

// ---- sheet ----

fn rect(boxes: &[(f64, f64)], p: &Placed) -> (f64, f64, f64, f64) {
    let (w, h) = if p.rotated { (boxes[p.index].1, boxes[p.index].0) } else { boxes[p.index] };
    (p.x, p.y, p.x + w, p.y + h)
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
    let (option, layout, cost) = sheet::best_sheet("fiberglass", 0.00317, &parts, &catalog, &[]).unwrap();
    assert_eq!(option.part.as_deref(), Some(g10.id.as_str()));
    assert_eq!(option.size, (0.3048, 0.3048));
    assert_eq!((layout.len(), option.packs, cost), (1, 1, 32.49));
    // Thickness and material must match.
    assert!(sheet::best_sheet("fiberglass", 0.0025, &parts, &catalog, &[]).is_none());
    assert!(sheet::best_sheet("carbon_fiber", 0.00317, &parts, &catalog, &[]).is_none());
    // Too big for the sheet.
    assert!(sheet::best_sheet("fiberglass", 0.00317, &[(0.4, 0.4)], &catalog, &[]).is_none());
    // Several sheets cost several purchases.
    let (_, layout, cost) = sheet::best_sheet("fiberglass", 0.00317, &[(0.14, 0.14); 5], &catalog, &[]).unwrap();
    assert_eq!((layout.len(), cost), (2, 64.98));
}

#[test]
fn best_sheet_prefers_stock_in_store_and_owned_sheets() {
    let catalog = catalog();
    // The birch ply is cheaper but out of stock.
    let parts = vec![(0.076, 0.076); 3];
    let (option, _, cost) = sheet::best_sheet_any(0.00317, &parts, &catalog, &[]).unwrap();
    assert_eq!(cost, 32.49);
    assert!(option.part.unwrap().starts_with("giantleap"));
    // Only the out-of-stock birch fits when nothing else is that material.
    let (option, _, cost) = sheet::best_sheet("birch_plywood", 0.003175, &parts, &catalog, &[]).unwrap();
    assert_eq!(cost, 7.25);
    assert!(option.part.unwrap().starts_with("nationalbalsa"));

    let mut inventory = Inventory::default();
    let dims = Dims { thickness_m: Some(0.00317), width_m: Some(0.3048), length_m: Some(0.3048), ..Dims::default() };
    let id = inventory.add("Scrap G10", Category::SheetStock, Some("fiberglass".into()), dims, 1);
    let owned = inventory.to_parts();
    let (option, layout, cost) = sheet::best_sheet("fiberglass", 0.00317, &parts, &catalog, &owned).unwrap();
    assert_eq!((option.owned, cost, layout.len()), (Some(id), 0.0, 1));
    // One owned sheet is not enough for two sheets of parts: buy.
    let (option, _, cost) = sheet::best_sheet("fiberglass", 0.00317, &[(0.14, 0.14); 5], &catalog, &owned).unwrap();
    assert_eq!((option.owned, cost), (None, 64.98));
}

// ---- dxf ----

fn disc(radius: f64, hole: f64) -> Shape {
    let n = 24;
    let outline = (0..n)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / f64::from(n);
            (radius * a.cos(), radius * a.sin())
        })
        .collect();
    Shape { outline: vec![outline], circles: vec![((0.0, 0.0), hole)] }
}

fn rectangle(w: f64, h: f64, closed: bool) -> Shape {
    let mut pts = vec![(10.0, 20.0), (10.0 + w, 20.0), (10.0 + w, 20.0 + h), (10.0, 20.0 + h)];
    if closed {
        pts.push(pts[0]);
    }
    Shape { outline: vec![pts], circles: Vec::new() }
}

/// The (group code, value) pairs of a DXF.
fn pairs(dxf: &str) -> Vec<(u32, String)> {
    let lines: Vec<&str> = dxf.lines().collect();
    assert_eq!(lines.len() % 2, 0);
    lines.chunks(2).map(|c| (c[0].trim().parse().unwrap(), c[1].to_string())).collect()
}

#[test]
fn dxf_has_units_circles_and_closed_polylines() {
    let shapes = vec![disc(38.1, 15.4), disc(38.1, 15.4), rectangle(100.0, 80.0, false)];
    let layout = vec![
        Placed { index: 0, x: 0.0, y: 0.0, rotated: false },
        Placed { index: 1, x: 0.1, y: 0.0, rotated: false },
        Placed { index: 2, x: 0.0, y: 0.1, rotated: false },
    ];
    let out = dxf::write(&layout, &shapes, (0.305, 0.305));
    let p = pairs(&out);
    let at = p.iter().position(|(c, v)| *c == 9 && v == "$INSUNITS").unwrap();
    assert_eq!(p[at + 1], (70, "4".to_string()));
    assert_eq!(p.iter().filter(|(c, v)| *c == 0 && v == "CIRCLE").count(), 2);
    assert_eq!(p.iter().filter(|(c, v)| *c == 0 && v == "POLYLINE").count(), 3);
    assert_eq!(p.iter().filter(|(c, v)| *c == 0 && v == "SEQEND").count(), 3);
    assert_eq!(p.last().unwrap(), &(0, "EOF".to_string()));
    // Every polyline is closed (flag 70 = 1) and has its vertices.
    for (i, (c, v)) in p.iter().enumerate() {
        if *c == 0 && v == "POLYLINE" {
            let flag = p[i..].iter().find(|(c, _)| *c == 70).unwrap();
            assert_eq!(flag.1, "1");
        }
    }
    assert_eq!(p.iter().filter(|(c, v)| *c == 0 && v == "VERTEX").count(), 24 + 24 + 4);
    // The second disc sits 100 mm along: its hole is centred there (radius 38.1 from the corner).
    let hole = p.iter().enumerate().filter(|(_, (c, v))| *c == 0 && v == "CIRCLE").map(|(i, _)| p[i + 2].1.parse::<f64>().unwrap()).collect::<Vec<_>>();
    assert!((hole[0] - 38.1).abs() < 1e-3 && (hole[1] - 138.1).abs() < 1e-3, "{hole:?}");
}

#[test]
fn dxf_drops_a_repeated_closing_point_and_places_the_box() {
    let open = dxf::write(&[Placed { index: 0, x: 0.005, y: 0.0, rotated: false }], &[rectangle(100.0, 80.0, false)], (0.3, 0.3));
    let closed = dxf::write(&[Placed { index: 0, x: 0.005, y: 0.0, rotated: false }], &[rectangle(100.0, 80.0, true)], (0.3, 0.3));
    assert_eq!(open, closed);
    let p = pairs(&open);
    let xs: Vec<f64> = p.iter().enumerate().filter(|(_, (c, v))| *c == 0 && v == "VERTEX").map(|(i, _)| p[i + 2].1.parse().unwrap()).collect();
    assert_eq!(xs.len(), 4);
    assert!((xs.iter().copied().fold(f64::MAX, f64::min) - 5.0).abs() < 1e-3);
    assert!((xs.iter().copied().fold(f64::MIN, f64::max) - 105.0).abs() < 1e-3);
}

#[test]
fn dxf_rotates_a_part() {
    let out = dxf::write(&[Placed { index: 0, x: 0.0, y: 0.0, rotated: true }], &[rectangle(100.0, 40.0, false)], (0.3, 0.3));
    let p = pairs(&out);
    let verts: Vec<(f64, f64)> =
        p.iter().enumerate().filter(|(_, (c, v))| *c == 0 && v == "VERTEX").map(|(i, _)| (p[i + 2].1.parse().unwrap(), p[i + 3].1.parse().unwrap())).collect();
    assert_eq!(verts.len(), 4);
    let (max_x, max_y) = verts.iter().fold((0.0f64, 0.0f64), |m, v| (m.0.max(v.0), m.1.max(v.1)));
    let (min_x, min_y) = verts.iter().fold((f64::MAX, f64::MAX), |m, v| (m.0.min(v.0), m.1.min(v.1)));
    assert!(min_x.abs() < 1e-3 && min_y.abs() < 1e-3);
    assert!((max_x - 40.0).abs() < 1e-3 && (max_y - 100.0).abs() < 1e-3, "{verts:?}");
}

#[test]
fn sendcutsend_flags_thickness_holes_and_sizes() {
    let ring = disc(38.1, 15.4);
    assert!(dxf::check_sendcutsend(0.00159, "fiberglass", std::slice::from_ref(&ring)).is_empty());
    let thin = dxf::check_sendcutsend(0.0005, "fiberglass", std::slice::from_ref(&ring));
    assert_eq!(thin.len(), 1);
    assert!(thin[0].contains("thickness"), "{thin:?}");
    let tiny_hole = Shape { circles: vec![((0.0, 0.0), 0.25)], ..disc(38.1, 15.4) };
    let flagged = dxf::check_sendcutsend(0.00159, "fiberglass", &[tiny_hole]);
    assert_eq!(flagged.len(), 1);
    assert!(flagged[0].contains("hole"), "{flagged:?}");
    // A hole of exactly half the thickness is fine.
    let ok_hole = Shape { circles: vec![((0.0, 0.0), 0.4)], ..disc(38.1, 15.4) };
    assert!(dxf::check_sendcutsend(0.00159, "fiberglass", &[ok_hole]).is_empty());
    let huge = rectangle(2000.0, 100.0, false);
    assert!(dxf::check_sendcutsend(0.00159, "fiberglass", &[huge]).iter().any(|m| m.contains("up to")));
    let small = rectangle(20.0, 10.0, false);
    assert!(dxf::check_sendcutsend(0.00159, "fiberglass", &[small]).iter().any(|m| m.contains("at least")));
    assert_eq!(dxf::check_sendcutsend(0.003, "balsa", &[]).len(), 1);
}

// ---- inventory and settings ----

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

// ---- order ----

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

fn cut_choice() -> Choice {
    Choice { method: Method::Cut, ..Choice::default() }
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
fn sent_out_parts_make_one_unpriced_dxf_line_per_material_and_thickness() {
    let catalog = catalog();
    let mut flats = Flats::new();
    flats.insert(2, vec![(0.1, 0.08); 4]);
    let send = Choice { method: Method::SendOut, ..Choice::default() };
    let needs = [ring(1, 0.00317), fins(2), ring(3, 0.00159)];
    let choices: Choices = needs.iter().map(|n| (n.part, send.clone())).collect();
    let order = plan::order(&needs, &choices, &sources(&catalog, &Inventory::default(), &Settings::default(), &flats));
    assert_eq!(order.lines.len(), 2);
    let line = order.lines.iter().find(|l| l.title == "DXF: fiberglass 3.17 mm").unwrap();
    assert_eq!((line.unit_price, line.qty, &line.for_parts[..]), (None, 1, &[1, 2][..]));
    assert!(order.lines.iter().any(|l| l.title == "DXF: fiberglass 1.59 mm"));
    assert_eq!(order.send_out.len(), 2);
    assert!(order.per_vendor.is_empty() && order.total == 0.0 && order.missing.is_empty());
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

// ---- suggest ----

fn suggest(needs: &[Need], chosen: &Choices, inv: &Inventory, settings: &Settings, flats: &Flats, ctx: &Context) -> Choices {
    let catalog = catalog();
    let filter = Filter { vendors: None, in_stock_only: true };
    plan::suggest(needs, chosen, &sources(&catalog, inv, settings, flats), &filter, ctx)
}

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
    assert_eq!(picked[&1], Choice { method: Method::Buy, product: None, inventory: Some(id), lock_vendor: None });
    let picked = suggest(&needs, &Choices::new(), &Inventory::default(), &Settings::default(), &Flats::new(), &Context::default());
    assert_eq!(picked[&1], cut_choice());
    // No sheet of that thickness: the premade ring.
    let premade = suggest(&[ring(1, 0.01)], &Choices::new(), &Inventory::default(), &Settings::default(), &Flats::new(), &Context::default());
    assert_eq!(premade[&1], buy(&row(&catalog, "loc", "Centering Rings", Some("29mm")).id));
    // A method the user chose stays.
    let send = Choice { method: Method::SendOut, ..Choice::default() };
    let kept = suggest(&needs, &[(1, send.clone())].into(), &Inventory::default(), &Settings::default(), &Flats::new(), &Context::default());
    assert_eq!(kept[&1], send);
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

// ---- a bay's rods and hardware ----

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
    rocket.attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 }).unwrap();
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
        NeedKind::Ring { od: 0.076, id: 0.054, thickness: 0.006, material: material() },
        NeedKind::Bulkhead { od: 0.076, thickness: 0.006, material: material() },
    ] {
        assert_eq!(plan::manufacture_methods(&kind), print_or_cut, "{kind:?}");
    }
    for kind in [NeedKind::Nose { od: 0.076, length: 0.3, shape: NoseShape::TangentOgive }, NeedKind::Transition { fore: 0.076, aft: 0.05, length: 0.1 }] {
        assert_eq!(plan::manufacture_methods(&kind), &[Method::Print], "{kind:?}");
        assert!(plan::allows(&kind, Method::Print) && !plan::allows(&kind, Method::Cut) && !plan::allows(&kind, Method::SendOut));
    }
    for kind in [
        NeedKind::Tube { od: 0.076, wall: 0.002, length: 0.5, material: material() },
        NeedKind::InnerTube { od: 0.054, wall: 0.002, length: 0.3, motor_mm: Some(54) },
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
    let ring = NeedKind::Ring { od: 0.076, id: 0.054, thickness: 0.00318, material: "fiberglass".to_string() };
    let need = need(7, ring);
    let catalog = Catalog::bundled();
    let inventory = Inventory::default();
    let settings = Settings::default();
    let flats = Flats::new();
    let src = Sources { catalog, inventory: &inventory, settings: &settings, flats: &flats };
    let printed: Choices = [(7, Choice { method: Method::Print, ..Choice::default() })].into();
    let order = plan::order(std::slice::from_ref(&need), &printed, &src);
    assert!(order.lines.is_empty() && order.missing.is_empty() && order.sheet_layouts.is_empty() && order.own_stock.is_empty() && order.send_out.is_empty());
    let cut: Choices = [(7, Choice { method: Method::Cut, ..Choice::default() })].into();
    let order = plan::order(std::slice::from_ref(&need), &cut, &src);
    assert_eq!(order.sheet_layouts.len() + order.own_stock.len() + order.missing.len(), 1, "{order:?}");
}
