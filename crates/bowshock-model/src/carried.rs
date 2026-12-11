//! Copies of what a document uses from outside the model (motor curves, catalogue products), so it opens identically without the motor database or catalogue.
//! Not design: [`Carried`]'s equality is always true (like [`crate::CfdStore`]'s) and saving one is not an undoable edit.

use serde::{Deserialize, Serialize};

use crate::skip::is_zero;

/// A motor as the document used it: everything a flight needs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MotorCopy {
    /// The motor database id (`tc:…`, `eng:<hash>`), what [`crate::MotorRef::id`] names.
    pub id: String,
    /// Designation, e.g. `H128W`.
    pub designation: String,
    /// Manufacturer.
    pub manufacturer: String,
    /// The common name (`H128`).
    pub common_name: String,
    /// Diameter, m.
    pub diameter: f64,
    /// Length, m.
    pub length: f64,
    /// Available ejection delays, s.
    pub delays: Vec<f64>,
    /// Propellant mass, kg.
    pub propellant_mass: f64,
    /// Total (loaded) mass, kg.
    pub total_mass: f64,
    /// The thrust curve, (time s, thrust N).
    pub points: Vec<(f64, f64)>,
    /// Whether the curve was approximated from the motor's listed numbers.
    #[serde(default)]
    pub approximated: bool,
    /// The certified total impulse, N·s, the curve is flown at (`Motor::certified_scale`); `0` for a motor with no listing, flown as it is. Format 1.1: a
    /// document whose copies have one requires it ([`crate::Rocket::requires`]), as a 1.0 reader would fly the file unscaled.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub listed_impulse: f64,
}

/// A catalogue product the document's sourcing chose: the catalogue's row as CBOR (a `bowshock-parts` `CatalogPart`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProductCopy {
    /// The product id the sourcing choice names.
    pub id: String,
    /// The catalogue row.
    pub row: ciborium::Value,
}

/// Every copy a document carries.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Carried {
    /// Motor curves, one per id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub motors: Vec<MotorCopy>,
    /// Catalogue products, one per id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub products: Vec<ProductCopy>,
}

impl PartialEq for Carried {
    fn eq(&self, _: &Carried) -> bool {
        true
    }
}

impl Carried {
    /// Whether there is nothing carried.
    pub fn is_empty(&self) -> bool {
        self.motors.is_empty() && self.products.is_empty()
    }
}
