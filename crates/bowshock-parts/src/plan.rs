//! The order: what to buy for the chosen products, what it costs per vendor with shipping, and the cheapest way to choose.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use bowshock_model::{Hardware, PartId, ROD_NUMBER_8, ROD_QUARTER_INCH};
use serde::{Deserialize, Serialize};

use crate::catalog::{Catalog, CatalogPart, Category};
use crate::cutting::{self, CutPlan, KERF};
use crate::fit::{self, Context, Filter};
use crate::inventory::{self, parse_owned_id, Demand, DemandKind, Inventory, Receipt};
use crate::require::{Need, NeedKind};
use crate::sheet::{self, Placed, SheetOption, THICKNESS_TOL};
use crate::{Choice, Choices, Method};

/// Shipping assumed for a vendor with no override in the settings, US dollars.
pub const DEFAULT_SHIPPING: f64 = 12.0;

/// The vendor of the hardware-store lines of an order (rods, bolts and the like: bought locally or taken from your own stock,
/// unpriced).
pub const LOCAL_VENDOR: &str = "local";
/// The vendor of the lines of an order for parts you make yourself (a cup, turned or printed): unpriced.
pub const MADE_VENDOR: &str = "made";

/// The flat bounding boxes (w, h in m) of each flat design part: one per ring or bulkhead, one per fin of a fin set. The
/// outlines come from the UI's templates; this crate does not draw.
pub type Flats = BTreeMap<PartId, Vec<(f64, f64)>>;

/// The Source settings (`~/.config/bowshock/sourcing.json`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Shipping per vendor key, US dollars; vendors not listed cost [`DEFAULT_SHIPPING`].
    pub shipping: BTreeMap<String, f64>,
    /// Vendors never suggested.
    pub excluded: BTreeSet<String>,
    /// The base URL of the user's parts server, if any.
    pub parts_server: Option<String>,
}

impl Settings {
    /// The shipping charged once for an order from `vendor`.
    pub fn shipping_for(&self, vendor: &str) -> f64 {
        self.shipping.get(vendor).copied().unwrap_or(DEFAULT_SHIPPING)
    }

    /// Reads the settings at `path`; a missing file is the defaults, a corrupt one an error.
    pub fn load(path: &Path) -> Result<Settings, String> {
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Writes the settings as pretty JSON, atomically.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        inventory::write_atomic(path, &json)
    }
}

/// Everything an order or a suggestion reads besides the design's needs and choices.
#[derive(Clone, Copy, Debug)]
pub struct Sources<'a> {
    pub catalog: &'a Catalog,
    pub inventory: &'a Inventory,
    pub settings: &'a Settings,
    /// The flat boxes of rings, bulkheads and fins (see [`Flats`]).
    pub flats: &'a Flats,
}

/// How a part is obtained unless the user chose otherwise: manufactured by cutting it from sheet for rings, bulkheads and fins, else
/// bought.
pub fn default_method(kind: &NeedKind) -> Method {
    if is_flat(kind) {
        Method::Cut
    } else {
        Method::Buy
    }
}

/// The ways a part of this kind can be manufactured: fins, rings and bulkheads printed or cut from sheet; nose cones and
/// transitions printed only; nothing else.
pub fn manufacture_methods(kind: &NeedKind) -> &'static [Method] {
    match kind {
        NeedKind::Fins { .. } | NeedKind::Ring { .. } | NeedKind::Bulkhead { .. } => &[Method::Print, Method::Cut],
        NeedKind::Nose { .. } | NeedKind::Transition { .. } => &[Method::Print],
        _ => &[],
    }
}

/// The method chosen when the user picks Manufacture for a part of this kind: the default method if it is a way of manufacturing
/// it (cutting, for the flat parts), else the first of [`manufacture_methods`]; `None` when it cannot be manufactured.
pub fn manufacture_default(kind: &NeedKind) -> Option<Method> {
    let methods = manufacture_methods(kind);
    Some(default_method(kind)).filter(|m| methods.contains(m)).or_else(|| methods.first().copied())
}

/// Whether a part of this kind can be obtained by `method`: buying always; manufacturing as [`manufacture_methods`] says.
pub fn allows(kind: &NeedKind, method: Method) -> bool {
    match method {
        Method::Buy => true,
        Method::Print | Method::Cut => manufacture_methods(kind).contains(&method),
    }
}

/// How the part is obtained as the screen shows it: `None` for a part that can only be bought, else the chosen method (the default
/// one when there is no choice), `Buy` when the choice names a method the part cannot use.
pub fn method_for(kind: &NeedKind, choice: Option<&Choice>) -> Option<Method> {
    if !is_flat(kind) && manufacture_methods(kind).is_empty() {
        return None;
    }
    let method = choice.map_or_else(|| default_method(kind), |c| c.method);
    Some(if allows(kind, method) { method } else { Method::Buy })
}

/// Whether the part is a flat one that can be cut from sheet or sent out (ring, bulkhead, fins).
pub fn is_flat(kind: &NeedKind) -> bool {
    matches!(kind, NeedKind::Ring { .. } | NeedKind::Bulkhead { .. } | NeedKind::Fins { .. })
}

/// Whether the catalog has no category for the part (a bay's rods, U-bolts, eyebolts, a cup): it is never matched to a product
/// and is a [`LOCAL_VENDOR`] line of the order.
pub fn is_local(kind: &NeedKind) -> bool {
    matches!(kind, NeedKind::Rod { .. } | NeedKind::Hardware { .. } | NeedKind::Cup { .. })
}

/// Millimetres of `m`, whole when they are: `190`, `5.6`.
fn mm(m: f64) -> String {
    let v = m * 1000.0;
    if (v - v.round()).abs() < 0.05 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

/// The thread of all-thread of diameter `d`: `1/4-20`, `#8-32`, or its diameter when it is none of the common ones.
fn thread(d: f64) -> String {
    match [(ROD_QUARTER_INCH, "1/4-20"), (ROD_NUMBER_8, "#8-32")].into_iter().find(|(size, _)| (size - d).abs() < 1e-4) {
        Some((_, name)) => name.to_string(),
        None => format!("\u{d8}{} mm", mm(d)),
    }
}

/// The shopping-list line of a local need: what to ask for and how many (the rods are counted, their nuts named in the title;
/// a U-bolt, an eyebolt or a cup is one). `None` for any other need.
pub fn shopping(kind: &NeedKind) -> Option<(String, u32)> {
    match kind {
        NeedKind::Rod { diameter, length, count, nuts } => {
            let nuts = match nuts {
                0 => String::new(),
                1 => " + 1 nut".to_string(),
                n => format!(" + {n} nuts"),
            };
            Some((format!("{} all-thread, {} mm{nuts}", thread(*diameter), mm(*length)), *count))
        }
        NeedKind::Hardware { kind, wire, .. } => {
            let name = if *kind == Hardware::Eyebolt { "Eyebolt" } else { "U-bolt" };
            Some((format!("{name} for {} mm wire", mm(*wire)), 1))
        }
        NeedKind::Cup { od, id, thickness, depth, .. } => {
            Some((format!("Cup \u{d8}{} mm, {} mm tall over a \u{d8}{} mm tube (turned or printed)", mm(*od), mm(thickness + depth), mm(*id)), 1))
        }
        _ => None,
    }
}

/// One line of the order.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderLine {
    pub vendor: String,
    pub title: String,
    pub variant: Option<String>,
    pub sku: Option<String>,
    /// Purchases.
    pub qty: u32,
    /// Price of one purchase; `None` for a DXF line (the cutting service quotes it).
    pub unit_price: Option<f64>,
    pub url: String,
    /// The catalog id, `None` for a DXF line.
    pub product: Option<String>,
    /// The design parts it is for.
    pub for_parts: Vec<PartId>,
}

/// A cut plan of one tube product and the parts cut from it.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderCut {
    /// The vendor product (`CatalogPart::product_key`).
    pub family: String,
    pub title: String,
    pub parts: Vec<PartId>,
    pub plan: CutPlan,
}

/// Flat parts of one material and thickness.
#[derive(Clone, Debug, PartialEq)]
pub struct FlatGroup {
    /// The material key, `None` when any material would do.
    pub material: Option<String>,
    /// m.
    pub thickness: f64,
    /// The design part of each box.
    pub owners: Vec<PartId>,
    /// The bounding box of each part, m.
    pub boxes: Vec<(f64, f64)>,
}

/// Flat parts cut from sheet stock: what stock and where each part goes.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetLayout {
    /// The parts (`material` is the sheet's).
    pub group: FlatGroup,
    pub sheet: SheetOption,
    /// One `Vec` per sheet; `Placed::index` indexes `group.boxes`.
    pub sheets: Vec<Vec<Placed>>,
    /// US dollars (0 for owned sheets).
    pub cost: f64,
}

/// What to buy for a design.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Order {
    pub lines: Vec<OrderLine>,
    /// Per vendor: (items, shipping).
    pub per_vendor: BTreeMap<String, (f64, f64)>,
    /// Items plus shipping of every vendor.
    pub total: f64,
    pub cut_plans: Vec<OrderCut>,
    pub sheet_layouts: Vec<SheetLayout>,
    /// Parts cut from the user's own stock (wood and other cheap sheet, see [`sheet::priced`]): nothing to buy, nothing missing.
    pub own_stock: Vec<FlatGroup>,
    /// Parts with no choice, no product or no sheet to cut from.
    pub missing: Vec<PartId>,
    /// Parts whose buy demand is entirely covered by receipts for this document.
    pub received: BTreeSet<PartId>,
    demands: BTreeMap<PartId, Demand>,
    allocations: BTreeMap<String, Allocation>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Allocation {
    stock: u32,
    parts: BTreeMap<PartId, u32>,
}

impl Order {
    fn allocate(&mut self, row: &CatalogPart, qty: u32, stock: u32, parts: BTreeMap<PartId, u32>) {
        push_line(&mut self.lines, row, qty, parts.keys().copied());
        let allocation = self.allocations.entry(row.id.clone()).or_default();
        allocation.stock += stock;
        for (part, count) in parts {
            *allocation.parts.entry(part).or_default() += count;
        }
    }

    /// Credits the purchasable lines into inventory and records which demand their actual stock fills.
    /// Returns the number of received lines and a representative inventory item for each allocated part.
    pub fn receive(&self, catalog: &Catalog, inventory: &mut Inventory, document: &str) -> (usize, BTreeMap<PartId, u64>) {
        let mut lines = 0;
        let mut assigned = BTreeMap::new();
        for line in &self.lines {
            let Some(row) = line.product.as_deref().and_then(|id| catalog.get(id)) else { continue };
            let allocation = &self.allocations[&row.id];
            let allocations = allocation.parts.iter().map(|(part, count)| (self.demands[part].clone(), *count)).collect();
            let receipt = Receipt { document: document.to_string(), allocated_stock: allocation.stock, allocations };
            let item = inventory.record_receipt(row, line.qty * row.pack_qty.max(1), receipt, &line.for_parts);
            lines += 1;
            for &part in &line.for_parts {
                assigned.entry(part).or_insert(item);
            }
        }
        (lines, assigned)
    }
}

fn buy_demand(need: &Need, product: Option<&str>) -> (Demand, u32) {
    let mut kind = need.kind.clone();
    // A cluster changing its count can still use the individual tubes it already received.
    let count = if let NeedKind::InnerTube { count, .. } = &mut kind { std::mem::replace(count, 1).max(1) } else { 1 };
    (Demand { part: need.part, product: product.map(str::to_string), kind: DemandKind::Buy(kind) }, count)
}

type Coverage<'a> = BTreeMap<PartId, Vec<(u64, &'a Demand, u32)>>;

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

fn flat_thickness(kind: &NeedKind) -> Option<f64> {
    match kind {
        NeedKind::Ring { thickness, .. } | NeedKind::Bulkhead { thickness, .. } | NeedKind::Fins { thickness, .. } => Some(*thickness),
        _ => None,
    }
}

/// The material key of a flat need.
pub fn flat_material(kind: &NeedKind) -> Option<&str> {
    match kind {
        NeedKind::Ring { material, .. } | NeedKind::Bulkhead { material, .. } | NeedKind::Fins { material, .. } => Some(material.as_str()),
        _ => None,
    }
}

/// The boxes of a flat need: the supplied ones, else the disc of a ring or bulkhead.
fn boxes_of(need: &Need, flats: &Flats) -> Vec<(f64, f64)> {
    if let Some(b) = flats.get(&need.part) {
        return b.clone();
    }
    match need.kind {
        NeedKind::Ring { od, .. } | NeedKind::Bulkhead { od, .. } => vec![(od, od)],
        _ => Vec::new(),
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

/// A group of flat parts being collected for sheet cutting.
struct Group<'c> {
    group: FlatGroup,
    pin: Option<&'c CatalogPart>,
    /// Parts with no box (sent out all the same).
    unboxed: Vec<PartId>,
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

fn push_line(lines: &mut Vec<OrderLine>, row: &CatalogPart, qty: u32, parts: impl Iterator<Item = PartId>) {
    if let Some(l) = lines.iter_mut().find(|l| l.product.as_deref() == Some(row.id.as_str())) {
        l.qty += qty;
        l.for_parts.extend(parts);
        return;
    }
    lines.push(OrderLine {
        vendor: row.vendor.clone(),
        title: row.title.clone(),
        variant: row.variant.clone(),
        sku: row.sku.clone(),
        qty,
        unit_price: row.price_usd,
        url: row.url.clone(),
        product: Some(row.id.clone()),
        for_parts: parts.collect(),
    });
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
    let mut tubes: BTreeMap<String, (Vec<(PartId, f64)>, BTreeSet<&str>)> = BTreeMap::new();
    let mut buys: BTreeMap<&str, (&CatalogPart, BTreeMap<PartId, u32>)> = BTreeMap::new();
    let mut cut_groups: Vec<Group> = Vec::new();
    let mut received_cut_groups: Vec<Group> = Vec::new();
    let mut own_groups: Vec<Group> = Vec::new();

    for need in needs {
        if let Some((title, qty)) = shopping(&need.kind) {
            let vendor = if matches!(need.kind, NeedKind::Cup { .. }) { MADE_VENDOR } else { LOCAL_VENDOR };
            match out.lines.iter_mut().find(|l| l.vendor == vendor && l.title == title) {
                Some(l) => {
                    l.qty += qty;
                    l.for_parts.push(need.part);
                }
                None => out.lines.push(OrderLine {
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
            continue;
        }
        let Some(choice) = choices.get(&need.part) else {
            out.missing.push(need.part);
            continue;
        };
        match method_of(need, choice) {
            Method::Buy => {
                let owned_id = choice.inventory.or_else(|| choice.product.as_deref().and_then(parse_owned_id));
                let product = choice.product.as_deref().filter(|id| parse_owned_id(id).is_none());
                // An explicit owned choice has no catalog fallback. A receipt-backed choice retains its original purchase intent.
                if product.is_none() && owned_id.is_some_and(|n| src.inventory.get(n).is_some_and(|item| item.qty > 0)) {
                    continue;
                }
                let (demand, count) = buy_demand(need, product);
                let count = received
                    .get(&need.part)
                    .into_iter()
                    .flatten()
                    .filter(|(_, have, _)| *have == &demand)
                    .fold(count, |left, (_, _, units)| left.saturating_sub(*units));
                if count == 0 {
                    out.received.insert(need.part);
                    continue;
                }
                let Some(row) = product.and_then(|id| src.catalog.get(id)) else {
                    out.missing.push(need.part);
                    continue;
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
            // Printed at home: nothing to buy and nothing missing.
            Method::Print => {}
            Method::Cut => {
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
                    add_to_group(&mut received_cut_groups, need, row.material.clone(), Some(row), boxes);
                    continue;
                }
                // If the allocated shape changes, a receipt-backed pin falls back to its catalog selection.
                let pin = match &choice.product {
                    Some(id) if choice.inventory.is_some() => src.catalog.get(id).filter(|p| p.category == Category::SheetStock),
                    _ => pinned_sheet(choice, src.catalog, &owned),
                };
                let material = pin.and_then(|p| p.material.clone()).or(flat_material(&need.kind).map(str::to_string));
                // Wood and other cheap sheet is the user's own stock: nothing to price unless a sheet was pinned.
                if pin.is_none() && !sheet::priced(material.as_deref()) {
                    add_to_group(&mut own_groups, need, material, None, boxes);
                    continue;
                }
                out.demands.insert(need.part, demand);
                add_to_group(&mut cut_groups, need, material, pin, boxes);
            }
        }
    }

    for (row, parts) in buys.into_values() {
        let count: u32 = parts.values().sum();
        out.allocate(row, count.div_ceil(row.pack_qty.max(1)), count, parts);
    }

    for (key, (pieces, chosen)) in tubes {
        let stock = tube_stock(src.catalog, &key, &chosen);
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

    out.lines.sort_by(|a, b| (&a.vendor, &a.title, &a.variant).cmp(&(&b.vendor, &b.title, &b.variant)));
    for l in &mut out.lines {
        l.for_parts.sort_unstable();
        l.for_parts.dedup();
    }
    for l in out.lines.iter().filter(|l| l.unit_price.is_some()) {
        let entry = out.per_vendor.entry(l.vendor.clone()).or_insert((0.0, src.settings.shipping_for(&l.vendor)));
        entry.0 += f64::from(l.qty) * l.unit_price.unwrap_or(0.0);
    }
    // `+ 0.0`: an empty f64 sum is -0.0, which prints as `$-0.00`.
    out.total = out.per_vendor.values().map(|(items, shipping)| items + shipping).sum::<f64>() + 0.0;
    out.missing.sort_unstable();
    out.missing.dedup();
    out
}

/// The choices for every need that has none: the best candidate of each, then the cheapest spread over one to three vendors.
/// Existing product, owned and flat-method choices and vendor locks are kept; `excluded` vendors are never suggested.
pub fn suggest(needs: &[Need], chosen: &Choices, src: &Sources, filter: &Filter, ctx: &Context) -> Choices {
    let owned = src.inventory.to_parts();
    let mut out = chosen.clone();
    let mut fixed: BTreeSet<String> = BTreeSet::new();
    let mut pools: Vec<Pool> = Vec::new();

    for need in needs {
        let existing = chosen.get(&need.part);
        let keep = existing.is_some_and(|c| c.product.is_some() || c.inventory.is_some() || (allows(&need.kind, c.method) && c.method != Method::Buy));
        if keep {
            if let Some(row) = existing.and_then(|c| c.product.as_deref()).and_then(|id| src.catalog.get(id)) {
                fixed.insert(row.vendor.clone());
            }
            continue;
        }
        let lock = existing.and_then(|c| c.lock_vendor.clone());
        let cands: Vec<fit::Candidate> = fit::candidates(need, src.catalog, &owned, filter, chosen, ctx)
            .into_iter()
            .filter(|c| !c.near)
            .filter(|c| c.part.vendor == "owned" || (!src.settings.excluded.contains(&c.part.vendor) && lock.as_ref().is_none_or(|l| *l == c.part.vendor)))
            .collect();
        if is_flat(&need.kind) {
            let owned_fit = cands.iter().find(|c| c.part.vendor == "owned");
            if let Some(c) = owned_fit {
                out.insert(need.part, choice_for(c.part, lock));
                continue;
            }
            let boxes = boxes_of(need, src.flats);
            let thickness = flat_thickness(&need.kind).unwrap_or(0.0);
            let material = flat_material(&need.kind);
            // Own stock (wood): always cut from sheet; nothing to look up.
            if !sheet::priced(material) {
                out.insert(need.part, Choice { method: Method::Cut, lock_vendor: lock, ..Choice::default() });
                continue;
            }
            let rows = sheet::options(material, thickness, src.catalog, &owned);
            let rows: Vec<&CatalogPart> = rows
                .into_iter()
                .filter(|r| r.vendor == "owned" || (!src.settings.excluded.contains(&r.vendor) && lock.as_ref().is_none_or(|l| *l == r.vendor)))
                .collect();
            if !boxes.is_empty() && sheet::best_of(&rows, &boxes).is_some() {
                out.insert(need.part, Choice { method: Method::Cut, lock_vendor: lock, ..Choice::default() });
                continue;
            }
        }
        if !cands.is_empty() {
            pools.push(Pool { part: need.part, lock, cands });
        }
    }

    for (pool, pick) in pools.iter().zip(consolidate(&pools, &fixed, src.settings)) {
        out.insert(pool.part, choice_for(pool.cands[pick].part, pool.lock.clone()));
    }
    out
}

/// A need's ranked candidates (best first).
struct Pool<'c> {
    part: PartId,
    lock: Option<String>,
    cands: Vec<fit::Candidate<'c>>,
}

fn choice_for(part: &CatalogPart, lock_vendor: Option<String>) -> Choice {
    match parse_owned_id(&part.id) {
        Some(n) => Choice { method: Method::Buy, inventory: Some(n), lock_vendor, ..Choice::default() },
        None => Choice { method: Method::Buy, product: Some(part.id.clone()), lock_vendor, ..Choice::default() },
    }
}

/// The most vendors considered when searching vendor sets (by how many needs they could serve).
const VENDOR_CAP: usize = 40;

/// The candidate each pool takes: the best-ranked one, unless taking each need's cheapest candidate among one to three vendors
/// (plus the `fixed` vendors, whose shipping is already due) costs less overall including shipping.
fn consolidate(pools: &[Pool], fixed: &BTreeSet<String>, settings: &Settings) -> Vec<usize> {
    let baseline: Vec<usize> = vec![0; pools.len()];
    let mut vendors: Vec<&str> = Vec::new();
    for pool in pools {
        for c in &pool.cands {
            if !vendors.contains(&c.part.vendor.as_str()) {
                vendors.push(c.part.vendor.as_str());
            }
        }
    }
    let index = |v: &str| vendors.iter().position(|x| *x == v).unwrap_or(0);
    // Per pool and vendor: the cheapest candidate that fits as well as the best one does (a chute in the target band stays in it).
    let mut best: Vec<Vec<Option<(f64, usize)>>> = Vec::with_capacity(pools.len());
    for pool in pools {
        let mut per = vec![None; vendors.len()];
        let eligible = eligible(pool);
        for (i, c) in pool.cands.iter().enumerate().filter(|(i, _)| eligible[*i]) {
            let slot = &mut per[index(&c.part.vendor)];
            if slot.is_none_or(|(cost, _)| c.cost.total < cost - 1e-9) {
                *slot = Some((c.cost.total, i));
            }
        }
        best.push(per);
    }
    let free: Vec<usize> = vendors.iter().enumerate().filter(|(_, v)| **v == "owned" || fixed.contains(**v)).map(|(i, _)| i).collect();
    let mut selectable: Vec<usize> = (0..vendors.len()).filter(|i| !free.contains(i)).collect();
    selectable.sort_by_key(|&v| (std::cmp::Reverse(best.iter().filter(|b| b[v].is_some()).count()), vendors[v]));
    selectable.truncate(VENDOR_CAP);
    let shipping: Vec<f64> = vendors.iter().map(|v| settings.shipping_for(v)).collect();

    let baseline_total = {
        let used: BTreeSet<usize> = pools.iter().map(|p| index(&p.cands[0].part.vendor)).filter(|v| !free.contains(v)).collect();
        pools.iter().map(|p| p.cands[0].cost.total).sum::<f64>() + used.iter().map(|&v| shipping[v]).sum::<f64>()
    };

    let mut winner: Option<(f64, usize, Vec<usize>)> = None;
    let mut try_set = |set: &[usize]| {
        let mut picks = Vec::with_capacity(pools.len());
        let mut used: BTreeSet<usize> = BTreeSet::new();
        let mut total = 0.0;
        for per in &best {
            let pick = free.iter().chain(set).filter_map(|&v| per[v].map(|(cost, i)| (cost, v, i))).min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((cost, v, i)) = pick else { return };
            total += cost;
            if !free.contains(&v) {
                used.insert(v);
            }
            picks.push(i);
        }
        total += used.iter().map(|&v| shipping[v]).sum::<f64>();
        if winner.as_ref().is_none_or(|w| (total, used.len()) < (w.0 - 1e-9, w.1)) {
            winner = Some((total, used.len(), picks));
        }
    };
    try_set(&[]);
    for (a, &va) in selectable.iter().enumerate() {
        try_set(&[va]);
        for (b, &vb) in selectable.iter().enumerate().skip(a + 1) {
            try_set(&[va, vb]);
            for &vc in selectable.iter().skip(b + 1) {
                try_set(&[va, vb, vc]);
            }
        }
    }
    match winner {
        Some((total, _, picks)) if total < baseline_total - 0.005 => picks,
        _ => baseline,
    }
}

/// How much worse (fit score) a candidate may rank than the best and still count as an equal fit when spreading lines over
/// vendors. A fit criterion adds at least 1e4 per unit and prices stay below 1e4, so this admits 0.1 unit of misfit.
const SAME_FIT: f64 = 1000.0;

/// Which candidates of a pool count as equally good fits as the best product (owned ones always do).
fn eligible(pool: &Pool) -> Vec<bool> {
    let owned = |c: &fit::Candidate| c.part.vendor == "owned";
    let best = pool.cands.iter().filter(|c| !owned(c)).map(|c| c.score).fold(f64::INFINITY, f64::min);
    pool.cands.iter().map(|c| owned(c) || c.score - best <= SAME_FIT).collect()
}

/// The order as CSV: `vendor,title,variant,sku,qty,unit_price,url,for_parts` (RFC 4180 quoting; part ids joined with `;`).
pub fn csv(order: &Order) -> String {
    let mut out = String::from("vendor,title,variant,sku,qty,unit_price,url,for_parts\n");
    for l in &order.lines {
        let price = l.unit_price.map(|p| format!("{p:.2}")).unwrap_or_default();
        let parts: Vec<String> = l.for_parts.iter().map(|p| p.to_string()).collect();
        let fields = [
            csv_field(&l.vendor),
            csv_field(&l.title),
            csv_field(l.variant.as_deref().unwrap_or("")),
            csv_field(l.sku.as_deref().unwrap_or("")),
            l.qty.to_string(),
            price,
            csv_field(&l.url),
            csv_field(&parts.join(";")),
        ];
        out.push_str(&fields.join(","));
        out.push('\n');
    }
    out
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}
