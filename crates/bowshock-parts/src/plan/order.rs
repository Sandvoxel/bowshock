//! Order construction from design needs, sourcing choices, cut plans and sheet layouts.

use std::collections::{BTreeMap, BTreeSet};

use bowshock_model::PartId;

use super::{
    allows, boxes_of, flat_material, flat_thickness, shopping, FlatGroup, Order, OrderCut, OrderLine, Settings, SheetLayout, Sources, LOCAL_VENDOR, MADE_VENDOR,
};
use crate::catalog::{Catalog, CatalogPart, Category};
use crate::cutting::{self, KERF};
use crate::inventory::{self, parse_owned_id, Demand, DemandKind, Inventory};
use crate::require::{Need, NeedKind};
use crate::sheet::{self, THICKNESS_TOL};
use crate::{Choice, Choices, Method};

type Coverage<'a> = BTreeMap<PartId, Vec<(u64, &'a Demand, u32)>>;
type TubeFamilies<'a> = BTreeMap<String, (Vec<(PartId, f64)>, BTreeSet<&'a str>)>;
type BuyGroups<'a> = BTreeMap<&'a str, (&'a CatalogPart, BTreeMap<PartId, u32>)>;

/// A group of flat parts being collected for sheet cutting.
struct Group<'c> {
    group: FlatGroup,
    pin: Option<&'c CatalogPart>,
    /// Parts with no box (sent out all the same).
    unboxed: Vec<PartId>,
}

/// What to buy for `needs` given the `choices`: a line per chosen product (tubes on one product cut together), shared
/// composite sheet, unpriced local lines. A need with nothing to buy from is `missing`; shipping is once per vendor.
pub fn order(needs: &[Need], choices: &Choices, src: &Sources) -> Order {
    order_for_document(needs, choices, src, None)
}

/// Builds the current order taking account of a document's durable stock allocations.
pub fn order_for_document(needs: &[Need], choices: &Choices, src: &Sources, document: Option<&str>) -> Order {
    let received = coverage(src.inventory, document);
    let owned = src.inventory.to_parts();
    let mut out = Order::default();
    let mut tubes: TubeFamilies = BTreeMap::new();
    let mut buys: BuyGroups = BTreeMap::new();
    let mut cut_groups: Vec<Group> = Vec::new();
    let mut received_cut_groups: Vec<Group> = Vec::new();
    let mut own_groups: Vec<Group> = Vec::new();

    for need in needs {
        if let Some((title, qty)) = shopping(&need.kind) {
            push_shopping_line(&mut out.lines, need, title, qty);
            continue;
        }
        let Some(choice) = choices.get(&need.part) else {
            out.missing.push(need.part);
            continue;
        };
        match method_of(need, choice) {
            Method::Buy => collect_buy_need(need, choice, src, &received, &mut out, &mut tubes, &mut buys),
            // Printed at home: nothing to buy and nothing missing.
            Method::Print => {}
            Method::Cut => collect_cut_need(need, choice, src, &received, &owned, &mut out, &mut received_cut_groups, &mut own_groups, &mut cut_groups),
        }
    }

    for (row, parts) in buys.into_values() {
        let count: u32 = parts.values().sum();
        out.allocate(row, count.div_ceil(row.pack_qty.max(1)), count, parts);
    }
    allocate_tubes(&mut out, tubes, src.catalog);
    allocate_sheets(&mut out, received_cut_groups, cut_groups, own_groups, src, &owned);
    finalize_order(&mut out, src.settings);
    out
}

fn push_shopping_line(lines: &mut Vec<OrderLine>, need: &Need, title: String, qty: u32) {
    let vendor = if matches!(need.kind, NeedKind::Cup { .. }) { MADE_VENDOR } else { LOCAL_VENDOR };
    match lines.iter_mut().find(|l| l.vendor == vendor && l.title == title) {
        Some(l) => {
            l.qty += qty;
            l.for_parts.push(need.part);
        }
        None => lines.push(OrderLine {
            vendor: vendor.to_string(),
            title,
            variant: None,
            sku: None,
            qty,
            unit_price: None,
            url: String::new(),
            product: None,
            for_parts: vec![need.part],
        }),
    }
}

fn collect_buy_need<'a>(
    need: &Need,
    choice: &Choice,
    src: &Sources<'a>,
    received: &Coverage<'_>,
    out: &mut Order,
    tubes: &mut TubeFamilies<'a>,
    buys: &mut BuyGroups<'a>,
) {
    let owned_id = choice.inventory.or_else(|| choice.product.as_deref().and_then(parse_owned_id));
    let product = choice.product.as_deref().filter(|id| parse_owned_id(id).is_none());
    // An explicit owned choice has no catalog fallback. A receipt-backed choice retains its original purchase intent.
    if product.is_none() && owned_id.is_some_and(|n| src.inventory.get(n).is_some_and(|item| item.qty > 0)) {
        return;
    }
    let (demand, count) = buy_demand(need, product);
    let count =
        received.get(&need.part).into_iter().flatten().filter(|(_, have, _)| *have == &demand).fold(count, |left, (_, _, units)| left.saturating_sub(*units));
    if count == 0 {
        out.received.insert(need.part);
        return;
    }
    let Some(row) = product.and_then(|id| src.catalog.get(id)) else {
        out.missing.push(need.part);
        return;
    };
    out.demands.insert(need.part, demand);
    match need.kind {
        NeedKind::Tube { length, .. } | NeedKind::InnerTube { length, .. } if row.dims.length_m.is_some() => {
            let entry = tubes.entry(row.product_key().to_string()).or_default();
            // Every unmet tube of a motor cluster is a piece of its own.
            for _ in 0..count {
                entry.0.push((need.part, length));
            }
            entry.1.insert(row.id.as_str());
        }
        _ => {
            let entry = buys.entry(row.id.as_str()).or_insert_with(|| (row, BTreeMap::new()));
            *entry.1.entry(need.part).or_default() += count;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_cut_need<'a>(
    need: &Need,
    choice: &Choice,
    src: &Sources<'a>,
    received: &Coverage<'_>,
    owned: &'a [CatalogPart],
    out: &mut Order,
    received_cut_groups: &mut Vec<Group<'a>>,
    own_groups: &mut Vec<Group<'a>>,
    cut_groups: &mut Vec<Group<'a>>,
) {
    let boxes = boxes_of(need, src.flats);
    let demand = Demand {
        part: need.part,
        product: choice.product.clone(),
        kind: DemandKind::Cut {
            material: flat_material(&need.kind).map(str::to_string),
            thickness: flat_thickness(&need.kind).unwrap_or_default(),
            boxes: boxes.clone(),
        },
    };
    let receipt_pin = received
        .get(&need.part)
        .into_iter()
        .flatten()
        .find_map(|(item, have, _)| (*have == &demand).then(|| inventory::owned_id(*item)).and_then(|id| owned.iter().find(|p| p.id == id)));
    if let Some(row) = receipt_pin {
        add_to_group(received_cut_groups, need, row.material.clone(), Some(row), boxes);
        return;
    }
    // If the allocated shape changes, a receipt-backed pin falls back to its catalog selection.
    let pin = match &choice.product {
        Some(id) if choice.inventory.is_some() => src.catalog.get(id).filter(|p| p.category == Category::SheetStock),
        _ => pinned_sheet(choice, src.catalog, owned),
    };
    let material = pin.and_then(|p| p.material.clone()).or(flat_material(&need.kind).map(str::to_string));
    // Wood and other cheap sheet is the user's own stock: nothing to price unless a sheet was pinned.
    if pin.is_none() && !sheet::priced(material.as_deref()) {
        add_to_group(own_groups, need, material, None, boxes);
        return;
    }
    out.demands.insert(need.part, demand);
    add_to_group(cut_groups, need, material, pin, boxes);
}

fn allocate_tubes(out: &mut Order, tubes: TubeFamilies<'_>, catalog: &Catalog) {
    for (key, (pieces, chosen)) in tubes {
        let stock = tube_stock(catalog, &key, &chosen);
        let stocks: Vec<(f64, f64)> = stock.iter().map(|p| (p.dims.length_m.unwrap_or(0.0), p.price_usd.unwrap_or(0.0))).collect();
        let lengths: Vec<f64> = pieces.iter().map(|p| p.1).collect();
        let parts: Vec<PartId> = pieces.iter().map(|p| p.0).collect();
        let Some(plan) = cutting::cut(&lengths, &stocks, KERF) else {
            out.missing.extend(parts);
            continue;
        };
        // A cut plan stores lengths, not design ids. Identical cuts are interchangeable within this stock family.
        let mut by_length: BTreeMap<u64, Vec<PartId>> = BTreeMap::new();
        for (part, length) in pieces.into_iter().rev() {
            by_length.entry(length.to_bits()).or_default().push(part);
        }
        for (length, price, cuts) in &plan.bought {
            if let Some(row) = stock.iter().find(|p| p.dims.length_m == Some(*length) && p.price_usd == Some(*price)) {
                let mut allocated = BTreeMap::new();
                for cut in cuts {
                    let part = by_length.get_mut(&cut.to_bits()).and_then(Vec::pop).expect("cut from input piece");
                    *allocated.entry(part).or_default() += 1;
                }
                out.allocate(row, 1, 1, allocated);
            }
        }
        let title = stock.first().map(|p| p.title.clone()).unwrap_or_default();
        out.cut_plans.push(OrderCut { family: key, title, parts, plan });
    }
}

fn allocate_sheets(
    out: &mut Order,
    received_cut_groups: Vec<Group<'_>>,
    cut_groups: Vec<Group<'_>>,
    own_groups: Vec<Group<'_>>,
    src: &Sources<'_>,
    owned: &[CatalogPart],
) {
    let free_sheets = if cut_groups.iter().any(|g| g.pin.is_none()) { src.inventory.unallocated_sheets() } else { Vec::new() };
    for g in received_cut_groups.into_iter().chain(merge_auto(cut_groups)) {
        let Group { mut group, pin, unboxed } = g;
        let owners: BTreeSet<PartId> = group.owners.iter().copied().collect();
        out.missing.extend(unboxed);
        let found = if group.boxes.is_empty() {
            None
        } else if let Some(row) = pin {
            sheet::best_of(&[row], &group.boxes)
        } else {
            let rows = sheet::options(group.material.as_deref(), group.thickness, src.catalog, &free_sheets);
            sheet::best_of(&rows, &group.boxes)
        };
        let Some((option, sheets, cost)) = found else {
            out.missing.extend(owners);
            continue;
        };
        let row = option.part.as_deref().and_then(|id| src.catalog.get(id));
        if let Some(row) = row {
            group.material = row.material.clone().or(group.material);
            let mut allocated = BTreeMap::new();
            for placed in sheets.iter().flatten() {
                *allocated.entry(group.owners[placed.index]).or_default() += 1;
            }
            out.allocate(row, option.packs, sheets.len() as u32, allocated);
        } else if let Some(row) = option.part.as_deref().and_then(|id| owned.iter().find(|p| p.id == id)) {
            group.material = row.material.clone().or(group.material);
        }
        out.sheet_layouts.push(SheetLayout { group, sheet: option, sheets, cost });
    }
    for g in own_groups {
        out.own_stock.push(g.group);
    }
}

fn finalize_order(out: &mut Order, settings: &Settings) {
    out.lines.sort_by(|a, b| (&a.vendor, &a.title, &a.variant).cmp(&(&b.vendor, &b.title, &b.variant)));
    for l in &mut out.lines {
        l.for_parts.sort_unstable();
        l.for_parts.dedup();
    }
    for l in out.lines.iter().filter(|l| l.unit_price.is_some()) {
        let entry = out.per_vendor.entry(l.vendor.clone()).or_insert((0.0, settings.shipping_for(&l.vendor)));
        entry.0 += f64::from(l.qty) * l.unit_price.unwrap_or(0.0);
    }
    // `+ 0.0`: an empty f64 sum is -0.0, which prints as `$-0.00`.
    out.total = out.per_vendor.values().map(|(items, shipping)| items + shipping).sum::<f64>() + 0.0;
    out.missing.sort_unstable();
    out.missing.dedup();
}

fn buy_demand(need: &Need, product: Option<&str>) -> (Demand, u32) {
    let mut kind = need.kind.clone();
    // A cluster changing its count can still use the individual tubes it already received.
    let count = if let NeedKind::InnerTube { count, .. } = &mut kind { std::mem::replace(count, 1).max(1) } else { 1 };
    (Demand { part: need.part, product: product.map(str::to_string), kind: DemandKind::Buy(kind) }, count)
}

fn coverage<'a>(inventory: &'a Inventory, document: Option<&str>) -> Coverage<'a> {
    let mut out = Coverage::new();
    if let Some(document) = document {
        for item in &inventory.items {
            for receipt in item.receipts(document) {
                for (demand, units) in &receipt.allocations {
                    out.entry(demand.part).or_default().push((item.id, demand, *units));
                }
            }
        }
    }
    out
}

/// The method a choice means for a need: a method the part cannot use means buying.
fn method_of(need: &Need, choice: &Choice) -> Method {
    if allows(&need.kind, choice.method) {
        choice.method
    } else {
        Method::Buy
    }
}

/// The sheet stock row a choice pins a flat part to (an owned sheet or a chosen `sheet_stock` product).
fn pinned_sheet<'c>(choice: &Choice, catalog: &'c Catalog, owned: &'c [CatalogPart]) -> Option<&'c CatalogPart> {
    let row = match (choice.inventory, &choice.product) {
        (Some(n), _) => owned.iter().find(|p| p.id == inventory::owned_id(n)),
        (None, Some(id)) => catalog.get(id).or_else(|| owned.iter().find(|p| &p.id == id)),
        _ => None,
    }?;
    (row.category == Category::SheetStock).then_some(row)
}

/// Collects `need` into the group of the same material, pinned sheet and thickness.
fn add_to_group<'c>(groups: &mut Vec<Group<'c>>, need: &Need, material: Option<String>, pin: Option<&'c CatalogPart>, boxes: Vec<(f64, f64)>) {
    let Some(thickness) = flat_thickness(&need.kind) else { return };
    let found = groups
        .iter_mut()
        .find(|g| g.group.material == material && g.pin.map(|p| &p.id) == pin.map(|p| &p.id) && (g.group.thickness - thickness).abs() <= THICKNESS_TOL);
    let g = match found {
        Some(g) => g,
        None => {
            groups.push(Group { group: FlatGroup { material, thickness, owners: Vec::new(), boxes: Vec::new() }, pin, unboxed: Vec::new() });
            groups.last_mut().expect("just pushed")
        }
    };
    if boxes.is_empty() {
        g.unboxed.push(need.part);
    }
    g.group.owners.extend(boxes.iter().map(|_| need.part));
    g.group.boxes.extend(boxes);
}

/// Merges groups with no material and no pinned sheet into a group of the same thickness that has one (they share its sheets).
fn merge_auto(groups: Vec<Group<'_>>) -> Vec<Group<'_>> {
    let (auto, mut explicit): (Vec<_>, Vec<_>) = groups.into_iter().partition(|g| g.group.material.is_none() && g.pin.is_none());
    let mut rest = Vec::new();
    for a in auto {
        match explicit.iter_mut().find(|g| (g.group.thickness - a.group.thickness).abs() <= THICKNESS_TOL) {
            Some(g) => {
                g.group.owners.extend(a.group.owners);
                g.group.boxes.extend(a.group.boxes);
                g.unboxed.extend(a.unboxed);
            }
            None => rest.push(a),
        }
    }
    explicit.extend(rest);
    explicit
}

/// The stock of one tube product: its options with a length and a price, those in stock only unless that leaves nothing
/// (the chosen options always count).
fn tube_stock<'c>(catalog: &'c Catalog, key: &str, chosen: &BTreeSet<&str>) -> Vec<&'c CatalogPart> {
    let rows: Vec<&CatalogPart> = catalog.parts.iter().filter(|p| p.product_key() == key && p.dims.length_m.is_some() && p.price_usd.is_some()).collect();
    let in_stock: Vec<&CatalogPart> = rows.iter().copied().filter(|p| p.available != Some(false) || chosen.contains(p.id.as_str())).collect();
    if in_stock.is_empty() {
        rows
    } else {
        in_stock
    }
}
