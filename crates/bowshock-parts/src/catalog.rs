//! The parts catalog: one [`CatalogPart`] per vendor product option, as the catalog pipeline's `catalog.json` lists them
//! (see its `SCHEMA.md`) minus the categories Bowshock does not use (see [`Category`]). Lengths are metres, masses kilograms,
//! materials [`bowshock_model::MaterialId`] keys.

use std::fmt;

use serde::{Deserialize, Serialize};

/// One product option of one vendor (one row of `catalog.json`, one line of a vendor's `.jsonl` file).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CatalogPart {
    /// `<vendor>:<product_id>:<variant_id or 0>`, unique within the catalog.
    pub id: String,
    /// The vendor key, e.g. `loc`.
    pub vendor: String,
    /// The product page.
    pub url: String,
    /// The product title.
    pub title: String,
    /// The option of the product (size, length, colour), if it has options.
    #[serde(default)]
    pub variant: Option<String>,
    /// The vendor's SKU, if listed.
    #[serde(default)]
    pub sku: Option<String>,
    /// The price per purchase (of [`pack_qty`](Self::pack_qty) pieces), if known.
    #[serde(default)]
    pub price_usd: Option<f64>,
    /// Whether the store lists it as in stock, if known.
    #[serde(default)]
    pub available: Option<bool>,
    /// When the row was taken from the store (ISO-8601).
    #[serde(default)]
    pub fetched: String,
    /// Pieces per purchase.
    #[serde(default = "one")]
    pub pack_qty: u32,
    /// What kind of part it is.
    pub category: Category,
    /// The material as a [`bowshock_model::MaterialId`] key, if known.
    #[serde(default)]
    pub material: Option<String>,
    /// The tube family the part is made for, e.g. `loc:3.00` (see `SCHEMA.md`).
    #[serde(default)]
    pub series: Option<String>,
    /// The dimensions the vendor states (only those that apply and were found).
    #[serde(default)]
    pub dims: Dims,
    /// How sure the pipeline is of the dimensions.
    #[serde(default)]
    pub confidence: Confidence,
    /// A short note (e.g. `slotted 3 fins`).
    #[serde(default)]
    pub notes: Option<String>,
}

fn one() -> u32 {
    1
}

/// The display name of a vendor key (`modelrocketguy` → `Model Rocket Guy`); an unknown key is shown as it is.
pub fn vendor_name(slug: &str) -> &str {
    match slug {
        "aerodragon" => "AeroDragon",
        "aeropack" => "Aero Pack",
        "aerotech" => "AeroTech",
        "alwaysready" => "Always Ready",
        "bigredbee" => "Big Red Bee",
        "buyrocketmotors" => "BuyRocketMotors",
        "estes" => "Estes",
        "fruitychutes" => "Fruity Chutes",
        "giantleap" => "Giant Leap",
        "inventables" => "Inventables",
        "jollylogic" => "Jolly Logic",
        "loc" => "LOC Precision",
        "mac" => "MAC Performance",
        "modelrocketguy" => "Model Rocket Guy",
        "nationalbalsa" => "National Balsa",
        "newcentury" => "New Century",
        "owned" => "Owned",
        "pro38" => "Pro38",
        "rocketman" => "Rocketman",
        "sig" => "SIG",
        "spherachutes" => "Spherachutes",
        "sunward" => "Sunward",
        "wildman" => "Wildman",
        "woodcraft" => "Woodcraft",
        other => other,
    }
}

impl CatalogPart {
    /// The vendor product this row is an option of: `<vendor>:<product_id>` (all options of one product are one stock set).
    pub fn product_key(&self) -> &str {
        match self.id.rfind(':') {
            Some(i) if self.id[..i].contains(':') => &self.id[..i],
            _ => &self.id,
        }
    }
}

/// What kind of part a catalog row is: `SCHEMA.md`'s category list without the ones the bundled catalog leaves out, which are
/// kits, tools, fin cans, motor hardware and anything unclassified, and motors (those are the offers of the motor catalogue,
/// see [`split`](crate::split)).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    // Airframe.
    BodyTube,
    Coupler,
    MotorTube,
    NoseCone,
    Transition,
    CenteringRing,
    Bulkhead,
    FinSet,
    LaunchLug,
    RailButton,
    // Motor hardware.
    MotorRetainer,
    MotorAdapter,
    ThrustPlate,
    AvBay,
    // Recovery.
    Parachute,
    Drogue,
    Streamer,
    DeploymentBag,
    ChuteProtector,
    ShockCord,
    RecoveryHardware,
    // Electronics.
    Altimeter,
    Tracker,
    ElectronicsOther,
    // Stock.
    SheetStock,
}

/// How sure the pipeline is of a row's dimensions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Explicit numbers.
    High,
    /// Inferred from a nominal size or the tube series.
    #[default]
    Medium,
    /// A guess.
    Low,
}

/// The dimensions of a catalog row (`SCHEMA.md`'s dims keys). Every key is optional; lengths are metres.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dims {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub od_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot_width_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shoulder_od_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shoulder_length_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fore_od_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aft_od_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fore_shoulder_od_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aft_shoulder_od_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thickness_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root_chord_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tip_chord_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sweep_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chute_diameter_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub packed_diameter_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motor_length_m: Option<f64>,
    /// Fin slots in a tube.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slots: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fin_count: Option<u32>,
    /// Motor diameter in mm the part is for (tube, retainer, adapter).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motor_mm: Option<u32>,
    /// Motor diameter in mm an adapter takes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_motor_mm: Option<u32>,
    /// Nose cone length over diameter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fineness: Option<f64>,
    /// Drag coefficient of a canopy as the vendor states it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rated_mass_kg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rated_load_kg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mass_kg: Option<f64>,
    /// `conical|tangent_ogive|von_karman|elliptical|parabolic|power_series|haack|ogive`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nose_shape: Option<String>,
    /// Launch rail or rod: `1010`, `1515`, `1/8in rod`, ...
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rail: Option<String>,
    /// Canopy shape: `round|hemispherical|elliptical|cruciform|annular|toroidal|parasheet|x`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
}

/// A whole catalog snapshot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    /// When the snapshot was built, ISO-8601 UTC (sorts lexically, so a later snapshot compares greater).
    pub generated: String,
    /// Every row.
    pub parts: Vec<CatalogPart>,
}

impl Catalog {
    /// Reads a `catalog.json`.
    pub fn from_json(bytes: &[u8]) -> Result<Catalog, CatalogError> {
        serde_json::from_slice(bytes).map_err(|e| CatalogError::Json(e.to_string()))
    }

    /// The rows of one category.
    pub fn by_category(&self, category: Category) -> impl Iterator<Item = &CatalogPart> {
        self.parts.iter().filter(move |p| p.category == category)
    }

    /// The row with catalog id `id`.
    pub fn get(&self, id: &str) -> Option<&CatalogPart> {
        self.parts.iter().find(|p| p.id == id)
    }
}

/// Why a catalog could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    /// Reading or writing the file failed.
    Io(String),
    /// Not a parts catalog file (wrong magic).
    Magic,
    /// A parts catalog of a version this build does not read.
    Version(u16),
    /// A damaged or truncated binary stream.
    Decode(String),
    /// A `catalog.json` that does not parse.
    Json(String),
    /// A file of the raw catalog (see [`raw`](crate::raw)) that cannot be read or written, with its path and the reason.
    Source(String),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CatalogError::Io(e) => write!(f, "{e}"),
            CatalogError::Magic => f.write_str("not a parts catalog file"),
            CatalogError::Version(v) => write!(f, "parts catalog version {v} is not supported"),
            CatalogError::Decode(e) => write!(f, "damaged parts catalog: {e}"),
            CatalogError::Json(e) => write!(f, "invalid catalog.json: {e}"),
            CatalogError::Source(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for CatalogError {}
