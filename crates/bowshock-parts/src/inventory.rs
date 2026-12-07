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
        self.items
            .iter()
            .filter(|o| o.qty > 0)
            .map(|o| CatalogPart {
                id: owned_id(o.id),
                vendor: "owned".to_string(),
                url: String::new(),
                title: o.label.clone(),
                variant: None,
                sku: None,
                price_usd: Some(0.0),
                available: Some(true),
                fetched: String::new(),
                pack_qty: o.qty,
                category: o.category,
                material: o.material.clone(),
                series: None,
                dims: o.dims.clone(),
                confidence: Confidence::High,
                notes: None,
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
        self.insert(Owned { id: 0, catalog_id: None, label: label.to_string(), category, material, dims, qty, reserved: BTreeMap::new() })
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
}

/// Writes `bytes` to `path` through a sibling temporary file, creating the directory if needed.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(err)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, bytes).map_err(err)?;
    std::fs::rename(&tmp, path).map_err(err)
}
