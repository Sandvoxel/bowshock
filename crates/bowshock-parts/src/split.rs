//! Splitting the catalog pipeline's `catalog.json` into what the bundled data keeps.
//!
//! * Rows of the categories Bowshock does not use (kits, tools, fin cans, motor hardware, anything unclassified) are dropped.
//! * Motor rows leave the parts and become [`Offer`]s of the motor each one names, in the motor catalogue's sidecars. A row
//!   names a motor by its shop title, read the way the motor search reads a query ([`Listing`]); it must fit the diameter
//!   the row states. A title that names the maker picks that maker's motor; else the shop's own maker (`aerotech`, `estes`
//!   and `pro38` sell their own motors only); else the motor must be the only maker's with that name. A row that names no
//!   motor, or several makers', is reported and dropped.
//! * Every other row is kept, to be written per vendor by [`raw::write_dir`](crate::raw::write_dir).

use std::collections::BTreeMap;
use std::fmt;

use bowshock_motors::raw::Entry;
use bowshock_motors::search::{Listing, Names};
use bowshock_motors::Offer;
use serde::Deserialize;
use serde_json::Value;

use crate::catalog::{Catalog, CatalogError, CatalogPart};

/// Categories (as `catalog.json` spells them) the bundled catalog leaves out.
const DROPPED: [&str; 5] = ["kit", "other", "tool_supply", "fin_can", "motor_hardware"];
/// The category of the rows that become offers.
const MOTOR: &str = "motor";
/// Shops that sell one maker's motors only, and the maker (as the motor catalogue spells it).
const VENDOR_MAKERS: [(&str, &str); 3] = [("aerotech", "AeroTech"), ("estes", "Estes"), ("pro38", "Cesaroni")];

/// A motor row that matched no motor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmatched {
    /// The row's id.
    pub id: String,
    /// The shop's title.
    pub title: String,
    /// Why it matched nothing.
    pub reason: &'static str,
}

/// What a split did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Rows kept, by category.
    pub kept: BTreeMap<String, usize>,
    /// Rows dropped, by category.
    pub dropped: BTreeMap<String, usize>,
    /// Motor rows seen.
    pub motor_rows: usize,
    /// Motor rows that became offers.
    pub matched: usize,
    /// Motor rows that matched no motor, and are dropped.
    pub unmatched: Vec<Unmatched>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let list = |counts: &BTreeMap<String, usize>| counts.iter().map(|(c, n)| format!("{c} {n}")).collect::<Vec<_>>().join(", ");
        writeln!(f, "kept {} rows: {}", self.kept.values().sum::<usize>(), list(&self.kept))?;
        writeln!(f, "dropped {} rows: {}", self.dropped.values().sum::<usize>(), list(&self.dropped))?;
        writeln!(f, "motor rows {}: {} matched a motor, {} did not", self.motor_rows, self.matched, self.unmatched.len())?;
        for u in &self.unmatched {
            writeln!(f, "  unmatched {} ({}): {}", u.id, u.reason, u.title)?;
        }
        Ok(())
    }
}

/// The catalog file as far as the split reads it: rows stay JSON until their category says what to do with them.
#[derive(Deserialize)]
struct RawCatalog {
    generated: String,
    parts: Vec<Value>,
}

/// The fields of a motor row that make an offer and name a motor.
#[derive(Deserialize)]
struct MotorRow {
    id: String,
    vendor: String,
    url: String,
    title: String,
    #[serde(default)]
    price_usd: Option<f64>,
    #[serde(default)]
    available: Option<bool>,
    #[serde(default)]
    fetched: String,
    #[serde(default)]
    pack_qty: Option<u32>,
    #[serde(default)]
    dims: MotorDims,
}

#[derive(Deserialize, Default)]
struct MotorDims {
    motor_mm: Option<u32>,
}

/// The indices of the motors `row` names, or why none.
fn motors_named(row: &MotorRow, listing: &Listing, names: &[Names], motors: &[Entry]) -> Result<Vec<usize>, &'static str> {
    let fits = |i: usize| row.dims.motor_mm.is_none_or(|mm| (motors[i].motor.diameter * 1000.0).round() as u32 == mm);
    let named = |by: &dyn Fn(&Names) -> bool| (0..motors.len()).filter(|&i| by(&names[i]) && fits(i)).collect::<Vec<_>>();
    let mut found = named(&|n| listing.names(n));
    if found.is_empty() {
        found = named(&|n| listing.names_start(n));
    }
    if found.is_empty() {
        return Err("no motor of that name");
    }
    let by_title: Vec<usize> = found.iter().copied().filter(|&i| listing.names_maker(&names[i])).collect();
    if !by_title.is_empty() {
        return Ok(by_title);
    }
    if let Some((_, maker)) = VENDOR_MAKERS.iter().find(|(vendor, _)| *vendor == row.vendor) {
        let by_vendor: Vec<usize> = found.iter().copied().filter(|&i| motors[i].motor.manufacturer.eq_ignore_ascii_case(maker)).collect();
        if !by_vendor.is_empty() {
            return Ok(by_vendor);
        }
    }
    let maker = &motors[found[0]].motor.manufacturer;
    if found.iter().all(|&i| motors[i].motor.manufacturer == *maker) {
        Ok(found)
    } else {
        Err("several makers have a motor of that name")
    }
}

/// Splits the `catalog.json` bytes `json`: the kept rows as a [`Catalog`], and the motor rows as the `offers` of `motors`
/// (which all lose the offers they had). Callers write `motors`' sidecars afterwards.
pub fn split(json: &[u8], motors: &mut [Entry]) -> Result<(Catalog, Report), CatalogError> {
    let raw: RawCatalog = serde_json::from_slice(json).map_err(|e| CatalogError::Json(e.to_string()))?;
    let names: Vec<Names> = motors.iter().map(|e| Names::of(&e.motor)).collect();
    for entry in motors.iter_mut() {
        entry.motor.offers.clear();
    }
    let mut report = Report::default();
    let mut parts = Vec::new();
    for row in raw.parts {
        let category = row.get("category").and_then(Value::as_str).unwrap_or_default().to_string();
        if DROPPED.contains(&category.as_str()) {
            *report.dropped.entry(category).or_default() += 1;
        } else if category == MOTOR {
            let row: MotorRow = serde_json::from_value(row).map_err(|e| CatalogError::Json(format!("a motor row: {e}")))?;
            report.motor_rows += 1;
            match motors_named(&row, &Listing::parse(&row.title), &names, motors) {
                Ok(found) => {
                    report.matched += 1;
                    for i in found {
                        let offer = Offer {
                            vendor: row.vendor.clone(),
                            url: row.url.clone(),
                            price_usd: row.price_usd,
                            pack_qty: row.pack_qty.unwrap_or(1),
                            available: row.available,
                            fetched: row.fetched.clone(),
                        };
                        motors[i].motor.offers.push(offer);
                    }
                }
                Err(reason) => report.unmatched.push(Unmatched { id: row.id, title: row.title, reason }),
            }
        } else {
            let part: CatalogPart = serde_json::from_value(row).map_err(|e| CatalogError::Json(format!("a `{category}` row: {e}")))?;
            *report.kept.entry(category).or_default() += 1;
            parts.push(part);
        }
    }
    for entry in motors.iter_mut() {
        entry.motor.offers.sort_by(|a, b| (&a.vendor, &a.url).cmp(&(&b.vendor, &b.url)));
    }
    Ok((Catalog { generated: raw.generated, parts }, report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_motors::MotorDb;
    use serde_json::json;

    fn entries() -> Vec<Entry> {
        MotorDb::bundled().motors.into_iter().map(|motor| Entry { path: format!("{}.eng", motor.id).into(), motor }).collect()
    }

    fn part(id: &str, category: &str) -> Value {
        json!({"id": id, "vendor": "loc", "url": "u", "title": "t", "category": category})
    }

    fn motor_row(id: &str, vendor: &str, title: &str, mm: Option<u32>) -> Value {
        let dims = mm.map_or(json!({}), |mm| json!({"motor_mm": mm}));
        json!({"id": id, "vendor": vendor, "url": format!("https://shop/{id}"), "title": title, "price_usd": 54.99, "available": true,
               "fetched": "2026-12-06", "pack_qty": 2, "category": "motor", "dims": dims})
    }

    fn run(rows: Vec<Value>, motors: &mut [Entry]) -> (Catalog, Report) {
        split(json!({"generated": "2026-12-06T18:35:34Z", "parts": rows}).to_string().as_bytes(), motors).unwrap()
    }

    fn offers_of<'a>(motors: &'a [Entry], designation: &str) -> Vec<&'a Offer> {
        motors.iter().filter(|e| e.motor.designation == designation).flat_map(|e| &e.motor.offers).collect()
    }

    #[test]
    fn dropped_categories_go_and_the_rest_is_kept() {
        let rows = vec![
            part("loc:1:0", "body_tube"),
            part("loc:2:0", "kit"),
            part("loc:3:0", "tool_supply"),
            part("loc:4:0", "fin_can"),
            part("loc:5:0", "shock_cord"),
        ];
        let (catalog, report) = run(rows, &mut entries());
        assert_eq!(catalog.parts.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["loc:1:0", "loc:5:0"]);
        assert_eq!(catalog.generated, "2026-12-06T18:35:34Z");
        assert_eq!((report.kept["body_tube"], report.kept["shock_cord"], report.dropped["kit"], report.dropped.len()), (1, 1, 1, 3));
        assert_eq!(report.motor_rows, 0);
    }

    #[test]
    fn a_motor_row_becomes_an_offer_of_the_motor_it_names() {
        let mut motors = entries();
        let rows = vec![
            motor_row("wildman:1:1", "wildman", "AeroTech H128W-14A 29mm DMS", Some(29)),
            motor_row("aerotech:2:2", "aerotech", "H128W", None),
            motor_row("wildman:3:3", "wildman", "H128W 38mm", Some(38)),
            motor_row("wildman:4:4", "wildman", "Not a motor 12-pack", None),
        ];
        let (catalog, report) = run(rows, &mut motors);
        assert!(catalog.parts.is_empty());
        assert_eq!((report.motor_rows, report.matched), (4, 2));
        assert_eq!(report.unmatched.iter().map(|u| u.id.as_str()).collect::<Vec<_>>(), ["wildman:3:3", "wildman:4:4"]);
        let offers = offers_of(&motors, "H128W");
        assert_eq!(offers.iter().map(|o| o.vendor.as_str()).collect::<Vec<_>>(), ["aerotech", "wildman"], "sorted by vendor");
        let wildman = offers[1];
        assert_eq!((wildman.price_usd, wildman.pack_qty, wildman.available), (Some(54.99), 2, Some(true)));
        assert_eq!(wildman.url, "https://shop/wildman:1:1");
    }

    #[test]
    fn a_shop_that_sells_one_makers_motors_settles_a_title_without_one() {
        let mut motors = entries();
        let rows = vec![motor_row("estes:1:1", "estes", "A8-3 Engines", None), motor_row("wildman:2:2", "wildman", "A8-3", None)];
        let (_, report) = run(rows, &mut motors);
        assert_eq!(report.matched, 1, "{report}");
        assert_eq!(report.unmatched[0].reason, "several makers have a motor of that name");
        assert!(motors.iter().filter(|e| !e.motor.offers.is_empty()).all(|e| e.motor.manufacturer == "Estes"));
    }

    #[test]
    fn a_second_split_replaces_the_offers() {
        let mut motors = entries();
        run(vec![motor_row("wildman:1:1", "wildman", "AeroTech H128W-14A", None)], &mut motors);
        run(vec![motor_row("wildman:9:9", "wildman", "AeroTech H128W-14A", None)], &mut motors);
        let offers = offers_of(&motors, "H128W");
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].url, "https://shop/wildman:9:9");
    }
}
