//! Where each part of the design comes from (the Parts screen): a catalog product to buy, an owned item, manufacturing it
//! (3D printing it, or cutting it from sheet). Stored with the document, keyed by part id (or by [`bay_closure_id`] for the end discs
//! of an avionics bay and the caps of bulkheads, [`bay_fitting_id`] for their rods and hardware), so the choices save, load and undo
//! with everything else. The catalog itself lives in
//! `bowshock-parts`; the model only keeps the user's choices.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bulkhead::{Face, Piece, PieceKind};
use crate::rocket::Rocket;
use crate::PartId;

/// Ids with this bit set are not parts but the closure discs of avionics bays and the caps of bulkheads (see [`bay_closure_id`]).
const BAY_CLOSURE: PartId = 1 << 62;
/// Ids with this bit set (and not [`BAY_CLOSURE`]) are the rods of an avionics bay or the hardware of a bay or a bulkhead (see
/// [`bay_fitting_id`]).
const BAY_FITTING: PartId = 1 << 61;
/// Ids with this bit set stand for a bay as a whole, the one item its components are listed under (see [`bay_group_id`]). Not a
/// sourcing key: the bay is not bought, its components are.
const BAY_GROUP: PartId = 1 << 60;
/// A closure's slot (end and plug or cap) sits above the bits of the coupler's id.
const SLOT_SHIFT: u32 = 48;
const SLOT_MASK: PartId = 0b11 << SLOT_SHIFT;

/// The id a closure disc of bay coupler `coupler` is sourced under: the plug (or, with `cap`, the cap) of end `side`; or, for a
/// bulkhead `coupler`, its cap on face `side` (its disc is the part itself). These discs are not parts of the design, but each has
/// its own sourcing choice, so each has a key of its own in [`Rocket::sourcing`] that no part's id can be (the choice is kept while
/// the end is open or the cap is off, and comes back with it).
pub fn bay_closure_id(coupler: PartId, side: Face, cap: bool) -> PartId {
    let slot = PartId::from(side == Face::Aft) << 1 | PartId::from(cap);
    BAY_CLOSURE | (slot << SLOT_SHIFT) | coupler
}

/// The bay coupler, end and plug-or-cap (`true`: cap) a sourcing id stands for; `None` for the id of a part.
pub fn bay_closure_of(id: PartId) -> Option<(PartId, Face, bool)> {
    let owner = id & ((1 << SLOT_SHIFT) - 1);
    let slot = (id & SLOT_MASK) >> SLOT_SHIFT;
    let (side, cap) = (if slot & 2 == 0 { Face::Fore } else { Face::Aft }, slot & 1 == 1);
    (id == bay_closure_id(owner, side, cap)).then_some((owner, side, cap))
}

/// A bought or made fitting of an avionics bay or a bulkhead that is not a disc.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BayFitting {
    /// All the bay's rods: one sourced item, `count` of them.
    Rods,
    /// The U-bolt or eyebolt on one end of a bay, or on one face of a bulkhead.
    Hardware(Face),
}

/// The id the rods or hardware `fitting` of bay coupler or bulkhead `coupler` are sourced under. Like [`bay_closure_id`], a key no part's id
/// can be and no closure's id equals; the closures keep the ids they have always had.
pub fn bay_fitting_id(coupler: PartId, fitting: BayFitting) -> PartId {
    let slot: PartId = match fitting {
        BayFitting::Rods => 0,
        BayFitting::Hardware(Face::Fore) => 1,
        BayFitting::Hardware(Face::Aft) => 2,
    };
    BAY_FITTING | (slot << SLOT_SHIFT) | coupler
}

/// The bay coupler and fitting a sourcing id stands for; `None` for the id of a part or a closure.
pub fn bay_fitting_of(id: PartId) -> Option<(PartId, BayFitting)> {
    let owner = id & ((1 << SLOT_SHIFT) - 1);
    let fitting = match (id & SLOT_MASK) >> SLOT_SHIFT {
        0 => BayFitting::Rods,
        1 => BayFitting::Hardware(Face::Fore),
        2 => BayFitting::Hardware(Face::Aft),
        _ => return None,
    };
    (id == bay_fitting_id(owner, fitting)).then_some((owner, fitting))
}

/// The id that stands for the whole of bay coupler `coupler` (the bay as one item in a list, with its components under it).
pub fn bay_group_id(coupler: PartId) -> PartId {
    BAY_GROUP | coupler
}

/// The bay coupler a [`bay_group_id`] stands for; `None` for any other id.
pub fn bay_group_of(id: PartId) -> Option<PartId> {
    (id & !((1 << SLOT_SHIFT) - 1) == BAY_GROUP).then_some(id & ((1 << SLOT_SHIFT) - 1))
}

/// The bay coupler an id of the bay's own (a closure, a fitting, or the bay as a whole) belongs to; `None` for the id of a part.
pub fn bay_owner_of(id: PartId) -> Option<PartId> {
    bay_closure_of(id).map(|c| c.0).or_else(|| bay_fitting_of(id).map(|f| f.0)).or_else(|| bay_group_of(id))
}

/// How a part is obtained.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// Bought premade (or taken from the inventory).
    #[default]
    Buy,
    /// Manufactured by the user, 3D printed: the part's model is exported as STL or 3MF (fins, rings, bulkheads, nose cones,
    /// transitions; see `bowshock_parts::plan::manufacture_methods`).
    Print,
    /// Manufactured by the user, cut from sheet stock: the outline is exported as DXF, SVG or PDF (rings, bulkheads, fins). Files
    /// written before the Manufacture source existed call it `cut_from_sheet`, and what was once "sent out" as a DXF is the same
    /// outline.
    #[serde(alias = "cut_from_sheet", alias = "send_out")]
    Cut,
}

/// Whether a printed nose cone or transition is one solid or a body and its shoulders to glue together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pieces {
    /// One solid: a ring of material joins each shoulder to the body at its base.
    #[default]
    One,
    /// A file for the body and one for each shoulder; the shoulder has a lip that slides into the body's base.
    Two,
}

/// The shape of the ring that joins a printed shoulder to the body of a one-piece nose cone or transition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Joint {
    /// A funnel at 45° from the shoulder's bore out to the body's wall.
    #[default]
    Cone,
    /// A flat plate across the base.
    Flat,
}

/// How a 3D printed nose cone or transition is built, as exported. Lengths are SI metres; `None` is the default noted on each field.
/// Fins, rings and bulkheads have no options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PrintOptions {
    /// One piece or two (a body with a shoulder).
    #[serde(default)]
    pub pieces: Pieces,
    /// The ring of a one-piece part (and the slope of a two-piece part's lip).
    #[serde(default)]
    pub joint: Joint,
    /// Solid all through instead of hollow with a wall (the default).
    #[serde(default)]
    pub solid: bool,
    /// The wall of the printed body and shoulders; the part's own thickness unless set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<f64>,
    /// The thickness of the ring or lip; the printed wall unless set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ring: Option<f64>,
    /// A nose cone's tip is open (a hole as wide as the wall) instead of closed (the default).
    #[serde(default)]
    pub open_tip: bool,
    /// The diameter of an eye-bolt hole through the base of the (aft) shoulder; no hole unless set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eyebolt: Option<f64>,
    /// The height of the print bed: a longer part is split into pieces no taller than it; not split unless set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bed: Option<f64>,
}

impl PrintOptions {
    /// Whether every option has its default (so it need not be saved).
    pub fn is_default(&self) -> bool {
        *self == PrintOptions::default()
    }
}

/// The sourcing choice for one part.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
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
    /// How a 3D printed part is built (see [`PrintOptions`]).
    #[serde(default, skip_serializing_if = "PrintOptions::is_default")]
    pub print: PrintOptions,
}

impl Rocket {
    /// The sourcing choices by part id.
    pub fn sourcing(&self) -> &BTreeMap<PartId, Choice> {
        &self.sourcing
    }

    /// Sets (or with `None` clears) the sourcing choice of part `id`, or of a bay's closure (see [`bay_closure_id`]) or rods or
    /// hardware (see [`bay_fitting_id`]) that exist. Returns whether `id` is one.
    pub fn set_sourcing(&mut self, id: PartId, choice: Option<Choice>) -> bool {
        if self.kind_of(id).is_none() && self.bay_closure(id).is_none() && self.bay_fitting(id).is_empty() {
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
    pub fn bay_closure(&self, id: PartId) -> Option<Piece> {
        let (coupler, side, cap) = bay_closure_of(id)?;
        let kind = if cap { PieceKind::Cap } else { PieceKind::Disc };
        self.solids(coupler).into_iter().find(|p| p.side == Some(side) && p.kind == kind)
    }

    /// The solids of the bay fitting `id` (see [`bay_fitting_id`]): every rod, or the one bolt of an end. Empty if `id` is not a
    /// fitting of a bay, or the bay has none such.
    pub fn bay_fitting(&self, id: PartId) -> Vec<Piece> {
        let Some((coupler, fitting)) = bay_fitting_of(id) else { return Vec::new() };
        let of = |p: &Piece| match fitting {
            BayFitting::Rods => p.kind == PieceKind::Rod,
            BayFitting::Hardware(side) => p.side == Some(side) && matches!(p.kind, PieceKind::UBolt | PieceKind::Eyebolt),
        };
        self.solids(coupler).into_iter().filter(of).collect()
    }

    /// The solids that closure and fitting ids of `owner` pick from: a bay's pieces, or a bulkhead's (whose cap and hardware are
    /// sourced under ids of their own, the disc under the part's id).
    fn solids(&self, owner: PartId) -> Vec<Piece> {
        if self.bay(owner).is_some() {
            self.bay_pieces(owner)
        } else {
            self.bulkhead_pieces(owner)
        }
    }

    /// Forgets the choices of parts that are being removed, and of the closures and fittings of the bays among them.
    pub(crate) fn drop_sourcing(&mut self, ids: &[PartId]) {
        self.sourcing.retain(|key, _| !ids.contains(key) && bay_owner_of(*key).is_none_or(|coupler| !ids.contains(&coupler)));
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
        let choice = Choice { method: Method::Print, product: Some("a:b".into()), inventory: Some(3), ..Choice::default() };
        assert!(r.set_sourcing(tube, Some(choice.clone())));
        assert!(!r.set_sourcing(999, Some(choice.clone())));
        let again = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(again.sourcing().get(&tube), Some(&choice));
        assert!(crate::format::cbor_text(&r).contains("sourcing"));
        r.remove(tube);
        assert!(r.sourcing().is_empty());
    }

    #[test]
    fn the_manufacture_methods_round_trip_and_the_old_cut_name_still_reads() {
        let (mut printed, mut cut) = (Vec::new(), Vec::new());
        ciborium::into_writer(&Method::Print, &mut printed).unwrap();
        ciborium::into_writer(&Method::Cut, &mut cut).unwrap();
        assert_ne!(printed, cut);
        assert_eq!(ciborium::from_reader::<Method, _>(&printed[..]).unwrap(), Method::Print);
        assert_eq!(ciborium::from_reader::<Method, _>(&cut[..]).unwrap(), Method::Cut);
        // What a document written before the Manufacture source stored for a part cut from sheet.
        let mut old = Vec::new();
        ciborium::into_writer("cut_from_sheet", &mut old).unwrap();
        assert_eq!(ciborium::from_reader::<Method, _>(&old[..]).unwrap(), Method::Cut);
    }

    #[test]
    fn a_bays_closures_keep_choices_of_their_own_while_the_bay_exists() {
        use crate::bay::Bay;
        use crate::bulkhead::{Disc, Stepped};
        use crate::internal::InternalKind;
        let mut r = Rocket::default();
        let tube = r.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None };
        let coupler = r.attach_internal(tube, 0.1, kind).unwrap();
        let (plug, cap) = (bay_closure_id(coupler, Face::Aft, false), bay_closure_id(coupler, Face::Aft, true));
        let choice = Choice { method: Method::Print, ..Choice::default() };
        // The ids decode, and no part's id is one.
        assert_eq!((bay_closure_of(plug), bay_closure_of(cap)), (Some((coupler, Face::Aft, false)), Some((coupler, Face::Aft, true))));
        assert!(bay_closure_of(coupler).is_none() && bay_closure_of(tube).is_none() && bay_closure_of(BAY_CLOSURE | (1 << 50)).is_none());
        // A plain coupler has no closures to source.
        assert!(!r.set_sourcing(plug, Some(choice.clone())));
        assert!(r.set_sourcing(coupler, Some(choice.clone())));

        assert!(r.set_bay(coupler, Bay::default_for(0.07)));
        assert!(r.set_sourcing(plug, Some(choice.clone())) && r.set_sourcing(cap, Some(choice.clone())));
        assert_eq!(r.bay_closure(cap).map(|p| p.kind), Some(PieceKind::Cap));
        // The choices travel with the document, and an end with no such disc takes none (an unstepped end has a plug but no cap).
        assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().sourcing().len(), 3);
        let mut bay = r.bay(coupler).unwrap().clone();
        bay.aft = crate::bay::BayEnd { closed: true, disc: Disc { thickness: 0.006, stepped: Stepped::Off, ..bay.aft.disc } };
        assert!(r.set_bay(coupler, bay));
        assert!(r.bay_closure(cap).is_none() && !r.set_sourcing(cap, None));
        assert!(r.sourcing().contains_key(&cap), "kept for when the end is stepped again");

        // They go with the coupler.
        r.remove_internal(coupler);
        assert!(r.sourcing().is_empty(), "{:?}", r.sourcing());
    }

    #[test]
    fn a_bays_rods_and_hardware_have_sourcing_ids_that_leave_the_closures_alone() {
        use crate::bay::Bay;
        use crate::bulkhead::Hardware;
        use crate::internal::InternalKind;
        let mut r = Rocket::default();
        let tube = r.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None };
        let coupler = r.attach_internal(tube, 0.1, kind).unwrap();
        let rods = bay_fitting_id(coupler, BayFitting::Rods);
        let (fore, aft) = (bay_fitting_id(coupler, BayFitting::Hardware(Face::Fore)), bay_fitting_id(coupler, BayFitting::Hardware(Face::Aft)));
        // The ids decode to their own kind only; closures, fittings, the bay as a whole and parts never collide.
        assert_eq!(
            (bay_fitting_of(rods), bay_fitting_of(fore), bay_fitting_of(aft)),
            (Some((coupler, BayFitting::Rods)), Some((coupler, BayFitting::Hardware(Face::Fore))), Some((coupler, BayFitting::Hardware(Face::Aft))))
        );
        let closure = bay_closure_id(coupler, Face::Aft, true);
        let group = bay_group_id(coupler);
        let all = [coupler, tube, rods, fore, aft, closure, group];
        for (i, a) in all.iter().enumerate() {
            assert!(all.iter().skip(i + 1).all(|b| a != b), "{all:?}");
        }
        assert!(bay_fitting_of(coupler).is_none() && bay_fitting_of(closure).is_none() && bay_fitting_of(group).is_none());
        assert!(bay_closure_of(rods).is_none() && bay_closure_of(fore).is_none() && bay_closure_of(group).is_none());
        assert_eq!((bay_group_of(group), bay_group_of(coupler), bay_group_of(rods)), (Some(coupler), None, None));
        assert_eq!([rods, fore, closure, group, coupler].map(bay_owner_of), [Some(coupler), Some(coupler), Some(coupler), Some(coupler), None]);
        // The closure id is what it has always been.
        assert_eq!(closure, (1 << 62) | (0b11 << 48) | coupler);

        // A plain coupler has no fittings to source; a bay's rods and bolts are the pieces its settings make.
        let choice = Choice::default();
        assert!(!r.set_sourcing(rods, Some(choice.clone())) && r.bay_fitting(rods).is_empty());
        assert!(r.set_bay(coupler, Bay::default_for(0.07)));
        assert_eq!(r.bay_fitting(rods).len(), 2, "two 1/4-20 rods in a 70 mm bore");
        assert!(r.bay_fitting(fore).len() == 1 && r.bay_fitting(aft).len() == 1);
        assert!(r.set_sourcing(rods, Some(choice.clone())) && r.set_sourcing(fore, Some(choice.clone())));
        // An open end has no hardware to source (the choice is kept for when it closes).
        let mut bay = r.bay(coupler).unwrap().clone();
        bay.aft.closed = false;
        bay.fore.disc.hardware = Hardware::Eyebolt;
        assert!(r.set_bay(coupler, bay));
        assert!(r.bay_fitting(aft).is_empty() && !r.set_sourcing(aft, Some(choice)));
        assert!(r.sourcing().contains_key(&fore));
        // They go with the coupler.
        r.remove_internal(coupler);
        assert!(r.sourcing().is_empty(), "{:?}", r.sourcing());
    }
}
