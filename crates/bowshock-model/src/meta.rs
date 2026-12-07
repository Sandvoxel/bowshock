//! What a `.bowshock` or `.bowasm` file says about itself, readable without loading the document (see [`crate::peek`]): who
//! wrote it and when, its permanent id, its description and tags, a summary of the design, and for an assembly sold as a part,
//! who publishes it. Timestamps are RFC 3339 UTC (`2026-12-06T18:21:34Z`); lengths and masses SI.

use serde::{Deserialize, Serialize};

/// The metadata block of a file (stored uncompressed after the header, see [`crate::format`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    /// The app version that wrote this file (`0.4.0`); empty for a file written without one.
    pub written_with: String,
    /// When this file was written.
    pub modified: String,
    /// The document's permanent id (an assembly's identity), kept by every save.
    pub id: String,
    /// When the document was first saved.
    pub created: String,
    /// The app version that first saved it.
    pub created_with: String,
    /// The rocket's (or assembly's) name.
    pub name: String,
    /// Who designed it.
    pub designer: String,
    /// What it is, in the designer's words.
    pub description: String,
    /// Free tags.
    pub tags: Vec<String>,
    /// The design at a glance (a rocket file written by the app).
    pub summary: Option<Summary>,
    /// Who publishes it (an assembly shipped by a manufacturer).
    pub vendor: Option<Vendor>,
}

/// A rocket at a glance, as it was when saved.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Summary {
    /// Overall length, m.
    pub length: f64,
    /// Reference (largest body) diameter, m.
    pub diameter: f64,
    /// Lift-off mass with the active configuration's motors, kg.
    pub mass: Option<f64>,
    /// Static margin of the active configuration, calibres.
    pub margin_cal: Option<f64>,
    /// The active configuration's motor designations.
    pub motors: Vec<String>,
}

/// The publisher of an assembly sold as a part (an av-bay kit, a fin can).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Vendor {
    /// Who makes it.
    pub manufacturer: String,
    /// The manufacturer's part number.
    pub part_number: String,
    /// Where to buy it or read about it.
    pub url: String,
    /// List price, US dollars.
    pub price_usd: Option<f64>,
    /// Under what terms the file may be shared.
    pub licence: String,
    /// What it fits (airframe sizes, kits), free text.
    pub fits: Vec<String>,
}

impl Vendor {
    /// Whether every field is empty.
    pub fn is_empty(&self) -> bool {
        *self == Vendor::default()
    }
}

/// The document's own metadata, kept on the [`Rocket`](crate::Rocket) ([`Rocket::info`](crate::Rocket::info)) between an open and
/// a save. Not part of the rocket's CBOR body: it travels in the file's [`Meta`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocInfo {
    /// The permanent id (filled by the first save).
    pub id: String,
    /// When the document was first saved.
    pub created: String,
    /// The app version that first saved it.
    pub created_with: String,
    /// What it is.
    pub description: String,
    /// Free tags.
    pub tags: Vec<String>,
    /// Who publishes it (assemblies).
    pub vendor: Option<Vendor>,
}

impl DocInfo {
    /// The document's part of `meta`.
    pub(crate) fn from_meta(meta: &Meta) -> DocInfo {
        DocInfo {
            id: meta.id.clone(),
            created: meta.created.clone(),
            created_with: meta.created_with.clone(),
            description: meta.description.clone(),
            tags: meta.tags.clone(),
            vendor: meta.vendor.clone(),
        }
    }
}

/// What the app adds to a file when it saves one: its version, the time, a summary and a thumbnail.
#[derive(Clone, Debug, Default)]
pub struct SaveInfo<'a> {
    /// The app version ([`Meta::written_with`]).
    pub app_version: &'a str,
    /// Now, RFC 3339 UTC ([`Meta::modified`]).
    pub now: &'a str,
    /// The design at a glance.
    pub summary: Option<Summary>,
    /// A PNG picture of the design.
    pub thumbnail: Option<&'a [u8]>,
}

impl SaveInfo<'_> {
    /// No app version, no time, no summary, no thumbnail: a file whose bytes depend only on the document.
    pub fn anonymous() -> SaveInfo<'static> {
        SaveInfo::default()
    }
}
