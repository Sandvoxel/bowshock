//! Where each part of the design comes from (the Parts screen): a catalog product to buy, an owned item, a sheet to cut it
//! from, or a DXF for a laser-cutting service. Stored with the document, keyed by part id (or by [`bay_closure_id`] for the closure
//! discs of an avionics bay), so the choices save, load and undo with everything else. The catalog itself lives in
//! `bowshock-parts`; the model only keeps the user's choices.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bay::{BayPiece, BayPieceKind, BaySide};
use crate::rocket::Rocket;
use crate::PartId;

/// Ids with this bit set are not parts but the closures of avionics bays (see [`bay_closure_id`]).
const BAY_CLOSURE: PartId = 1 << 62;
/// A closure's slot (end and plug or cap) sits above the bits of the coupler's id.
const SLOT_SHIFT: u32 = 48;
const SLOT_MASK: PartId = 0b11 << SLOT_SHIFT;

/// The id a closure disc of bay coupler `coupler` is sourced under: the plug (or, with `cap`, the cap) of end `side`. A bay's
/// closures are not parts of the design, but each is a bulkhead with its own sourcing choice, so each has a key of its own in
/// [`Rocket::sourcing`] that no part's id can be (the choice is kept while the end is open and comes back with it).
pub fn bay_closure_id(coupler: PartId, side: BaySide, cap: bool) -> PartId {
    let slot = PartId::from(side == BaySide::Aft) << 1 | PartId::from(cap);
    BAY_CLOSURE | (slot << SLOT_SHIFT) | coupler
}

/// The bay coupler, end and plug-or-cap (`true`: cap) a sourcing id stands for; `None` for the id of a part.
pub fn bay_closure_of(id: PartId) -> Option<(PartId, BaySide, bool)> {
    let owner = id & ((1 << SLOT_SHIFT) - 1);
    let slot = (id & SLOT_MASK) >> SLOT_SHIFT;
    let (side, cap) = (if slot & 2 == 0 { BaySide::Fore } else { BaySide::Aft }, slot & 1 == 1);
    (id == bay_closure_id(owner, side, cap)).then_some((owner, side, cap))
}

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

    /// Sets (or with `None` clears) the sourcing choice of part `id`, or of a bay's closure (see [`bay_closure_id`]) that is closed.
    /// Returns whether `id` is one.
    pub fn set_sourcing(&mut self, id: PartId, choice: Option<Choice>) -> bool {
        if self.kind_of(id).is_none() && self.bay_closure(id).is_none() {
            return false;
        }
        match choice {
            Some(c) => self.sourcing.insert(id, c),
            None => self.sourcing.remove(&id),
        };
        true
    }

    /// The solid of the bay closure `id` (see [`bay_closure_id`]): the plug or cap of an end that is closed that way. `None` if `id`
    /// is not a closure of a bay, or that end has no such disc.
    pub fn bay_closure(&self, id: PartId) -> Option<BayPiece> {
        let (coupler, side, cap) = bay_closure_of(id)?;
        let kind = if cap { BayPieceKind::Cap } else { BayPieceKind::Plug };
        self.bay_pieces(coupler).into_iter().find(|p| p.side == Some(side) && p.kind == kind)
    }

    /// Forgets the choices of parts that are being removed, and of the closures of the bays among them.
    pub(crate) fn drop_sourcing(&mut self, ids: &[PartId]) {
        self.sourcing.retain(|key, _| !ids.contains(key) && bay_closure_of(*key).is_none_or(|(coupler, ..)| !ids.contains(&coupler)));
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

    #[test]
    fn a_bays_closures_keep_choices_of_their_own_while_the_bay_exists() {
        use crate::bay::{Bay, Closure};
        use crate::internal::InternalKind;
        let mut r = Rocket::default();
        let tube = r.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None };
        let coupler = r.attach_internal(tube, 0.1, kind).unwrap();
        let (plug, cap) = (bay_closure_id(coupler, BaySide::Aft, false), bay_closure_id(coupler, BaySide::Aft, true));
        let choice = Choice { method: Method::SendOut, product: None, inventory: None, lock_vendor: None };
        // The ids decode, and no part's id is one.
        assert_eq!((bay_closure_of(plug), bay_closure_of(cap)), (Some((coupler, BaySide::Aft, false)), Some((coupler, BaySide::Aft, true))));
        assert!(bay_closure_of(coupler).is_none() && bay_closure_of(tube).is_none() && bay_closure_of(BAY_CLOSURE | (1 << 50)).is_none());
        // A plain coupler has no closures to source.
        assert!(!r.set_sourcing(plug, Some(choice.clone())));
        assert!(r.set_sourcing(coupler, Some(choice.clone())));

        assert!(r.set_bay(coupler, Bay::default_for(0.07)));
        assert!(r.set_sourcing(plug, Some(choice.clone())) && r.set_sourcing(cap, Some(choice.clone())));
        assert_eq!(r.bay_closure(cap).map(|p| p.kind), Some(BayPieceKind::Cap));
        // The choices travel with the document, and an end with no such disc takes none (a flat end has a plug but no cap).
        assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().sourcing().len(), 3);
        let mut bay = r.bay(coupler).unwrap().clone();
        bay.aft.closure = Closure::Flat { thickness: 0.006 };
        assert!(r.set_bay(coupler, bay));
        assert!(r.bay_closure(cap).is_none() && !r.set_sourcing(cap, None));
        assert!(r.sourcing().contains_key(&cap), "kept for when the end is stepped again");

        // They go with the coupler.
        r.remove_internal(coupler);
        assert!(r.sourcing().is_empty(), "{:?}", r.sourcing());
    }
}
