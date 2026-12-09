//! Copies of what a document uses from outside the model (motor curves, catalogue products), saved with it so it opens
//! identically on a machine whose motor database or parts catalogue lacks them. A copy, not design: it never makes two rockets
//! differ ([`Carried`]'s equality is always true, like [`crate::CfdStore`]'s) and it is not an undoable edit.

use serde::{Deserialize, Serialize};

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
    /// The motor's certified total impulse, N·s, which the curve is flown at (`bowshock_motors::Motor::certified_scale`); `0` for a motor with no
    /// listing (a user's file), whose curve is flown as it is. Carried so the copy flies as the original did. Format 1.1: a document whose
    /// copies have one requires it ([`crate::Rocket::requires`]), because a 1.0 reader would drop the field and fly the file unscaled.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub listed_impulse: f64,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's `skip_serializing_if` passes a reference
fn is_zero(v: &f64) -> bool {
    *v == 0.0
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
