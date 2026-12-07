//! Sheet layouts for flat parts (rings, bulkheads, fins) and the sheet stock to buy for them.

use crate::catalog::{Catalog, CatalogPart, Category};

/// Gap between parts on a sheet, m.
pub const GAP: f64 = 0.003;

/// How far a sheet's thickness may differ from the part's, m.
pub const THICKNESS_TOL: f64 = 0.0002;

/// Slack for float comparisons of lengths.
const EPS: f64 = 1e-9;

/// One part placed on a sheet (its lower-left corner, m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Index into the input parts.
    pub index: usize,
    pub x: f64,
    pub y: f64,
    /// Turned 90°: the part occupies `h` by `w` instead of `w` by `h`.
    pub rotated: bool,
}

/// An open shelf of a sheet: a row of parts of at most `height`.
struct Shelf {
    y: f64,
    height: f64,
    /// Where the next part starts.
    x: f64,
}

struct Sheet {
    placed: Vec<Placed>,
    shelves: Vec<Shelf>,
    /// Where the next shelf starts.
    y: f64,
}

/// Whether a `w` by `h` part fits a blank sheet, turned or not.
pub fn fits(part: (f64, f64), sheet: (f64, f64)) -> bool {
    (part.0 <= sheet.0 + EPS && part.1 <= sheet.1 + EPS) || (part.1 <= sheet.0 + EPS && part.0 <= sheet.1 + EPS)
}

/// Packs bounding boxes (w, h) onto sheets of size `sheet` with `gap` between parts; one `Vec` per sheet.
///
/// Shelf packing, tallest part first: a part goes on the first shelf with room (turned 90° if that is the only way it fits),
/// else it opens a new shelf, else a new sheet. A part larger than a blank sheet in both orientations gets a sheet of its own.
pub fn pack(parts: &[(f64, f64)], sheet: (f64, f64), gap: f64) -> Vec<Vec<Placed>> {
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by(|&a, &b| parts[b].1.total_cmp(&parts[a].1).then(parts[b].0.total_cmp(&parts[a].0)));
    let mut sheets: Vec<Sheet> = Vec::new();
    for index in order {
        let part = parts[index];
        let mut placed = false;
        for s in &mut sheets {
            if let Some(p) = place(s, index, part, sheet, gap) {
                s.placed.push(p);
                placed = true;
                break;
            }
        }
        if !placed {
            let mut s = Sheet { placed: Vec::new(), shelves: Vec::new(), y: 0.0 };
            let p = place(&mut s, index, part, sheet, gap).unwrap_or(Placed { index, x: 0.0, y: 0.0, rotated: false });
            s.placed.push(p);
            sheets.push(s);
        }
    }
    sheets.into_iter().map(|s| s.placed).collect()
}

/// Puts a part on `s` if it has room: existing shelf, then a new shelf; each unturned before turned.
fn place(s: &mut Sheet, index: usize, part: (f64, f64), sheet: (f64, f64), gap: f64) -> Option<Placed> {
    let turned = (part.1, part.0);
    for (rotated, (w, h)) in [(false, part), (true, turned)] {
        if let Some(shelf) = s.shelves.iter_mut().find(|sh| h <= sh.height + EPS && sh.x + w <= sheet.0 + EPS) {
            let p = Placed { index, x: shelf.x, y: shelf.y, rotated };
            shelf.x += w + gap;
            return Some(p);
        }
    }
    for (rotated, (w, h)) in [(false, part), (true, turned)] {
        if w <= sheet.0 + EPS && s.y + h <= sheet.1 + EPS {
            let p = Placed { index, x: 0.0, y: s.y, rotated };
            s.shelves.push(Shelf { y: s.y, height: h, x: w + gap });
            s.y += h + gap;
            return Some(p);
        }
    }
    None
}

/// One kind of sheet stock a layout can be bought as.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetOption {
    /// The catalog id of the sheet row (an owned item's synthetic `owned:<n>` id when it is owned).
    pub part: Option<String>,
    /// The inventory id when the sheet is owned.
    pub owned: Option<u64>,
    /// Width and length, m.
    pub size: (f64, f64),
    /// The price of one sheet (a purchase's price over its pack quantity), 0 for owned sheets.
    pub price_per_sheet: f64,
    /// Sheets per purchase.
    pub pack_qty: u32,
    /// How many purchases (packs) the layout needs.
    pub packs: u32,
}

/// Whether sheet of `material` is worth pricing: composite plate (fiberglass / G10, carbon fiber) is an expensive, specific
/// purchase; plywood, balsa and other wood is cheap stock a builder has or picks up locally, so it is not priced.
pub fn priced(material: Option<&str>) -> bool {
    matches!(material, Some("fiberglass" | "carbon_fiber"))
}

/// The sheet stock rows that could be used for `material` (any when `None`) at `thickness`: sheet stock of that material and
/// thickness within [`THICKNESS_TOL`] with a stated size and, for catalog rows, a price.
pub fn options<'c>(material: Option<&str>, thickness: f64, catalog: &'c Catalog, owned: &'c [CatalogPart]) -> Vec<&'c CatalogPart> {
    catalog
        .by_category(Category::SheetStock)
        .chain(owned.iter().filter(|p| p.category == Category::SheetStock))
        .filter(|p| material.is_none_or(|m| p.material.as_deref() == Some(m)))
        .filter(|p| p.dims.thickness_m.is_some_and(|t| (t - thickness).abs() <= THICKNESS_TOL))
        .filter(|p| p.dims.width_m.is_some() && p.dims.length_m.is_some() && p.price_usd.is_some())
        .collect()
}

/// The sheet option of `rows` (see [`options`]) that holds `parts` for the least money, and its layout and cost.
///
/// The cost is whole purchases: `ceil(sheets / pack_qty) × price`. Owned sheets cost 0 but only count when there are enough of
/// them (their `pack_qty` is the number owned); sheets the store lists out of stock come after those in stock whatever the price.
/// `None` when no row holds every part.
pub fn best_of(rows: &[&CatalogPart], parts: &[(f64, f64)]) -> Option<(SheetOption, Vec<Vec<Placed>>, f64)> {
    let mut best: Option<((bool, f64, usize), SheetOption, Vec<Vec<Placed>>, f64)> = None;
    for row in rows {
        let (Some(w), Some(l), Some(price)) = (row.dims.width_m, row.dims.length_m, row.price_usd) else { continue };
        let size = (w, l);
        if parts.iter().any(|p| !fits(*p, size)) {
            continue;
        }
        let layout = pack(parts, size, GAP);
        let sheets = layout.len() as u32;
        let is_owned = row.vendor == "owned";
        let pack_qty = row.pack_qty.max(1);
        if is_owned && sheets > pack_qty {
            continue;
        }
        let (packs, cost) = if is_owned { (sheets, 0.0) } else { (sheets.div_ceil(pack_qty), f64::from(sheets.div_ceil(pack_qty)) * price) };
        let key = (row.available == Some(false), cost, layout.len());
        if best.as_ref().is_some_and(|b| key >= b.0) {
            continue;
        }
        let option = SheetOption {
            part: Some(row.id.clone()),
            owned: if is_owned { row.id.strip_prefix("owned:").and_then(|n| n.parse().ok()) } else { None },
            size,
            price_per_sheet: price / f64::from(pack_qty),
            pack_qty,
            packs,
        };
        best = Some((key, option, layout, cost));
    }
    best.map(|(_, option, layout, cost)| (option, layout, cost))
}

/// [`best_of`] over every sheet of `material` at `thickness` in the catalog and the owned rows (`Inventory::to_parts`).
pub fn best_sheet(
    material: &str,
    thickness: f64,
    parts: &[(f64, f64)],
    catalog: &Catalog,
    owned: &[CatalogPart],
) -> Option<(SheetOption, Vec<Vec<Placed>>, f64)> {
    best_of(&options(Some(material), thickness, catalog, owned), parts)
}

/// [`best_sheet`] for parts with no required material: any material at `thickness`.
pub fn best_sheet_any(thickness: f64, parts: &[(f64, f64)], catalog: &Catalog, owned: &[CatalogPart]) -> Option<(SheetOption, Vec<Vec<Placed>>, f64)> {
    best_of(&options(None, thickness, catalog, owned), parts)
}
