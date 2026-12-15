//! Parts the user owns, shared by every rocket (`~/.config/bowshock/inventory.json`).

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::Path;

use bowshock_model::PartId;
use serde::{Deserialize, Serialize};

use crate::catalog::{CatalogPart, Category, Confidence, Dims};

/// The inventory file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Inventory {
    pub next_id: u64,
    pub items: Vec<Owned>,
}

/// One owned item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Owned {
    pub id: u64,
    #[serde(default)]
    pub catalog_id: Option<String>,
    pub label: String,
    pub category: Category,
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub dims: Dims,
    pub qty: u32,
    /// Which parts of which documents (path or name) it is set aside for.
    #[serde(default)]
    pub reserved: BTreeMap<String, Vec<PartId>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) receipts: Vec<Receipt>,
}

/// The design demand a purchased item was allocated to, before any owned-choice rewrite.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Demand {
    pub part: PartId,
    pub product: Option<String>,
    pub kind: DemandKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum DemandKind {
    Buy(crate::require::NeedKind),
    Cut { material: Option<String>, thickness: f64, boxes: Vec<(f64, f64)> },
}

/// One received order line. Use physical stock and the allocated demand, not the SKU that happened to be on the order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Receipt {
    pub document: String,
    /// Whole stock consumed by the allocation, without surplus units from a pack.
    pub allocated_stock: u32,
    pub allocations: Vec<(Demand, u32)>,
}

impl Owned {
    pub(crate) fn receipts<'a, 'doc>(&'a self, document: &'doc str) -> impl Iterator<Item = &'a Receipt> + use<'a, 'doc> {
        let mut remaining = self.qty;
        self.receipts
            .iter()
            .take_while(move |r| match remaining.checked_sub(r.allocated_stock) {
                Some(left) => {
                    remaining = left;
                    true
                }
                None => false,
            })
            .filter(move |r| r.document == document)
    }

    pub(crate) fn unallocated_qty(&self) -> u32 {
        self.receipts.iter().fold(self.qty, |left, r| left.saturating_sub(r.allocated_stock))
    }

    fn catalog_part(&self, qty: u32) -> CatalogPart {
        CatalogPart {
            id: owned_id(self.id),
            vendor: "owned".to_string(),
            url: String::new(),
            title: self.label.clone(),
            variant: None,
            sku: None,
            price_usd: Some(0.0),
            available: Some(true),
            fetched: String::new(),
            pack_qty: qty,
            category: self.category,
            material: self.material.clone(),
            series: None,
            dims: self.dims.clone(),
            confidence: Confidence::High,
            notes: None,
        }
    }
}

/// The synthetic catalog id of owned item `id`.
pub fn owned_id(id: u64) -> String {
    format!("owned:{id}")
}

/// The inventory id of a synthetic owned catalog id (`owned:<n>`).
pub fn parse_owned_id(catalog_id: &str) -> Option<u64> {
    catalog_id.strip_prefix("owned:")?.parse().ok()
}

impl Inventory {
    /// Every item in stock as a synthetic catalog row (vendor `owned`, id [`owned_id`], price 0, in stock). The row's
    /// `pack_qty` is the quantity owned, so a layout can tell whether there are enough sheets.
    pub fn to_parts(&self) -> Vec<CatalogPart> {
        self.items.iter().filter(|o| o.qty > 0).map(|o| o.catalog_part(o.qty)).collect()
    }

    pub(crate) fn unallocated_sheets(&self) -> Vec<CatalogPart> {
        self.items
            .iter()
            .filter(|o| o.category == Category::SheetStock)
            .filter_map(|o| {
                let qty = o.unallocated_qty();
                (qty > 0).then(|| o.catalog_part(qty))
            })
            .collect()
    }

    /// Reads the inventory at `path`. A missing file is an empty inventory; an unreadable or corrupt one is an error (the file
    /// is left alone so the user can fix it).
    pub fn load(path: &Path) -> Result<Inventory, String> {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Inventory::default()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let mut inv: Inventory = serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        let floor = inv.items.iter().map(|o| o.id + 1).max().unwrap_or(0);
        inv.next_id = inv.next_id.max(floor);
        Ok(inv)
    }

    /// Writes the inventory as pretty JSON, atomically (a temporary file renamed into place).
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_atomic(path, &json)
    }

    /// The item `id`.
    pub fn get(&self, id: u64) -> Option<&Owned> {
        self.items.iter().find(|o| o.id == id)
    }

    /// Adds an item and returns its id.
    pub fn add(&mut self, label: &str, category: Category, material: Option<String>, dims: Dims, qty: u32) -> u64 {
        self.insert(Owned { id: 0, catalog_id: None, label: label.to_string(), category, material, dims, qty, reserved: BTreeMap::new(), receipts: Vec::new() })
    }

    /// Adds `qty` of a catalog product and returns the item's id. A product already owned (same catalog id) gains the quantity.
    pub fn add_product(&mut self, part: &CatalogPart, qty: u32) -> u64 {
        if let Some(o) = self.items.iter_mut().find(|o| o.catalog_id.as_deref() == Some(part.id.as_str())) {
            o.qty += qty;
            return o.id;
        }
        let label = match &part.variant {
            Some(v) if !v.is_empty() => format!("{} ({v})", part.title),
            _ => part.title.clone(),
        };
        let id = self.add(&label, part.category, part.material.clone(), part.dims.clone(), qty);
        if let Some(o) = self.items.iter_mut().find(|o| o.id == id) {
            o.catalog_id = Some(part.id.clone());
        }
        id
    }

    fn insert(&mut self, mut item: Owned) -> u64 {
        let id = self.next_id.max(self.items.iter().map(|o| o.id + 1).max().unwrap_or(0));
        item.id = id;
        self.next_id = id + 1;
        self.items.push(item);
        id
    }

    /// Removes item `id`; whether it existed.
    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|o| o.id != id);
        self.items.len() != before
    }

    /// Sets item `id` aside for `parts` of `document` (adds to what is already reserved there). Whether the item exists.
    pub fn reserve(&mut self, id: u64, document: &str, parts: &[PartId]) -> bool {
        let Some(o) = self.items.iter_mut().find(|o| o.id == id) else { return false };
        let list = o.reserved.entry(document.to_string()).or_default();
        for p in parts {
            if !list.contains(p) {
                list.push(*p);
            }
        }
        true
    }

    /// Drops every reservation `document` holds.
    pub fn release(&mut self, document: &str) {
        for o in &mut self.items {
            o.reserved.remove(document);
        }
    }

    /// Takes delivery of `qty` of `part` ordered for `for_parts` of `document`: adds to the item with the same catalog id (else
    /// a new item) and reserves it for those parts. Returns the item's id.
    pub fn receive(&mut self, part: &CatalogPart, qty: u32, document: &str, for_parts: &[PartId]) -> u64 {
        let id = self.add_product(part, qty);
        if !for_parts.is_empty() {
            self.reserve(id, document, for_parts);
        }
        id
    }

    pub(crate) fn record_receipt(&mut self, part: &CatalogPart, qty: u32, receipt: Receipt, for_parts: &[PartId]) -> u64 {
        let id = self.receive(part, qty, &receipt.document, for_parts);
        self.items.iter_mut().find(|item| item.id == id).expect("received item").receipts.push(receipt);
        id
    }
}

/// Writes `bytes` to `path` through a sibling temporary file, creating the directory if needed.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", path.display());
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(err)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(err)?;
    std::io::Write::write_all(&mut tmp, bytes).map_err(err)?;
    tmp.as_file().sync_all().map_err(err)?;
    tmp.persist(path).map(drop).map_err(|e| err(e.error))
}
