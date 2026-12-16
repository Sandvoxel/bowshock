//! The order: what to buy for the chosen products, what it costs per vendor with shipping, and the cheapest way to choose.

mod order;
mod suggest;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use bowshock_model::{Hardware, PartId, ROD_NUMBER_8, ROD_QUARTER_INCH};
use serde::{Deserialize, Serialize};

use crate::catalog::{Catalog, CatalogPart};
use crate::cutting::CutPlan;
use crate::inventory::{self, Demand, Inventory, Receipt};
use crate::require::{Need, NeedKind};
use crate::sheet::{Placed, SheetOption};
use crate::{Choice, Method};

pub use order::{order, order_for_document};
pub use suggest::suggest;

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

pub(super) fn flat_thickness(kind: &NeedKind) -> Option<f64> {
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
pub(super) fn boxes_of(need: &Need, flats: &Flats) -> Vec<(f64, f64)> {
    if let Some(b) = flats.get(&need.part) {
        return b.clone();
    }
    match need.kind {
        NeedKind::Ring { od, .. } | NeedKind::Bulkhead { od, .. } => vec![(od, od)],
        _ => Vec::new(),
    }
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
    pub(super) demands: BTreeMap<PartId, Demand>,
    pub(super) allocations: BTreeMap<String, Allocation>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Allocation {
    pub(super) stock: u32,
    pub(super) parts: BTreeMap<PartId, u32>,
}

impl Order {
    pub(super) fn allocate(&mut self, row: &CatalogPart, qty: u32, stock: u32, parts: BTreeMap<PartId, u32>) {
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

pub(super) fn push_line(lines: &mut Vec<OrderLine>, row: &CatalogPart, qty: u32, parts: impl Iterator<Item = PartId>) {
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
