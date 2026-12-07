//! Where each part of the design comes from (the Parts screen): a catalog product to buy, an owned item, a sheet to cut it
//! from, or a DXF for a laser-cutting service. Stored with the document, keyed by part id, so the choices save, load and undo
//! with everything else. The catalog itself lives in `bowshock-parts`; the model only keeps the user's choices.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::rocket::Rocket;
use crate::PartId;

/// How a part is obtained.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// Bought premade (or taken from the inventory).
    #[default]
    Buy,
    /// Cut by the user from sheet stock (rings, bulkheads, fins).
    CutFromSheet,
    /// Sent out as a DXF to a laser-cutting service.
    SendOut,
}

/// The sourcing choice for one part.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// How the part is obtained.
    #[serde(default)]
    pub method: Method,
    /// The chosen catalog product (its catalog id, `<vendor>:<product>:<variant>`), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    /// The chosen owned inventory item (its inventory id), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inventory: Option<u64>,
    /// Only consider products from this vendor for the part (kept when suggesting the cheapest order).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock_vendor: Option<String>,
}

impl Rocket {
    /// The sourcing choices by part id.
    pub fn sourcing(&self) -> &BTreeMap<PartId, Choice> {
        &self.sourcing
    }

    /// Sets (or with `None` clears) the sourcing choice of part `id`. Returns whether `id` is a part of the rocket.
    pub fn set_sourcing(&mut self, id: PartId, choice: Option<Choice>) -> bool {
        if self.kind_of(id).is_none() {
            return false;
        }
        match choice {
            Some(c) => self.sourcing.insert(id, c),
            None => self.sourcing.remove(&id),
        };
        true
    }

    /// Forgets the choices of parts that are being removed.
    pub(crate) fn drop_sourcing(&mut self, ids: &[PartId]) {
        for id in ids {
            self.sourcing.remove(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::PartKind;

    #[test]
    fn choices_are_kept_per_part_saved_and_dropped_with_the_part() {
        let mut r = Rocket::default();
        let tube = r.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        // A document with no choices serialises without the key.
        assert!(!crate::format::cbor_text(&r).contains("sourcing"));
        let choice = Choice { method: Method::SendOut, product: Some("a:b".into()), inventory: Some(3), lock_vendor: None };
        assert!(r.set_sourcing(tube, Some(choice.clone())));
        assert!(!r.set_sourcing(999, Some(choice.clone())));
        let again = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(again.sourcing().get(&tube), Some(&choice));
        assert!(crate::format::cbor_text(&r).contains("sourcing"));
        r.remove(tube);
        assert!(r.sourcing().is_empty());
    }
}
