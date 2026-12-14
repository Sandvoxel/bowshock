//! The [`Rocket`] document: the axial stack, radial parts, internal components and configurations, and the rules that keep
//! them consistent as parts are inserted, moved, resized and removed.

pub(crate) mod copy;
mod internals;
mod props;
mod radials;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::config::{ConfigId, Configuration};
use crate::geometry::{stack_stations, Part, PartKind, RadialPart};
use crate::internal::{InternalPart, PartRef};
use crate::PartId;

/// Why a radial part could not be placed.
#[derive(Debug, PartialEq, Eq)]
pub enum RadialError {
    /// The parent is not an axial part of the rocket.
    NoSuchParent,
    /// The count is zero or more than `MAX_COUNT`.
    BadCount,
    /// No radial part has this id (or the id is in use).
    NoSuchRadial,
}

impl fmt::Display for RadialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            RadialError::NoSuchParent => "the parent is not part of the rocket",
            RadialError::BadCount => "the symmetry count must be from 1 to 16",
            RadialError::NoSuchRadial => "no such radial part",
        })
    }
}

impl std::error::Error for RadialError {}

/// Why an internal part could not be placed.
#[derive(Debug, PartialEq, Eq)]
pub enum InternalError {
    /// The parent is not an axial part of the rocket.
    NoSuchParent,
    /// No internal part has this id (or the id is in use).
    NoSuchInternal,
}

impl fmt::Display for InternalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            InternalError::NoSuchParent => "the parent is not part of the rocket",
            InternalError::NoSuchInternal => "no such internal part",
        })
    }
}

impl std::error::Error for InternalError {}

/// Why an insertion was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum InsertError {
    /// A nose cone may only be placed first.
    NoseNotFirst,
    /// The rocket already has a nose cone (or something would go before it).
    SecondNose,
    /// Index beyond the number of parts.
    IndexOutOfRange,
    /// A part with this id is already in the rocket.
    DuplicateId,
}

impl fmt::Display for InsertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            InsertError::NoseNotFirst => "a nose cone can only go at the fore end",
            InsertError::SecondNose => "the rocket already has a nose cone",
            InsertError::IndexOutOfRange => "attach index out of range",
            InsertError::DuplicateId => "a part with this id is already in the rocket",
        })
    }
}

impl std::error::Error for InsertError {}

/// The size of an internal part with its automatic dimensions resolved against the parent, from
/// [`Rocket::resolved`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resolved {
    /// Length along the axis.
    pub length: f64,
    /// Outer diameter (of the packed bundle for recovery gear and mass).
    pub outer_diameter: f64,
    /// Inner diameter: the hole of a ring or the bore of a tube, 0 for solid parts.
    pub inner_diameter: f64,
    /// The outer diameter follows the parent (shown as `AUTO`).
    pub outer_auto: bool,
    /// The inner diameter follows the part it sits on (shown as `AUTO`).
    pub inner_auto: bool,
}

/// A rocket document: an airframe stack of parts ordered fore to aft with radial and internal parts attached to them, and
/// the motor configurations. All lengths are SI metres, masses kilograms, angles radians.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rocket {
    /// Name of the rocket.
    #[serde(default)]
    pub name: String,
    /// Who designed it.
    #[serde(default)]
    pub designer: String,
    pub(crate) parts: Vec<Part>,
    pub(crate) radials: Vec<RadialPart>,
    #[serde(default)]
    pub(crate) internals: Vec<InternalPart>,
    pub(crate) next_id: PartId,
    pub(crate) configs: Vec<Configuration>,
    pub(crate) active_config: ConfigId,
    pub(crate) next_config_id: ConfigId,
    /// Free-text notes by part id (the inspector's Notes section). Empty notes are not stored.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) notes: BTreeMap<PartId, String>,
    /// Where each part comes from (the Parts screen), by part id. Parts with no choice are not stored.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) sourcing: BTreeMap<PartId, crate::sourcing::Choice>,
    /// The stored flights of the Simulate screen (name, motors, launch conditions). Never empty.
    #[serde(default = "crate::flights::default_flights")]
    pub(crate) flights: Vec<crate::flights::FlightDef>,
    /// Formulas that compute dimensions of parts from dimensions of other parts (see [`crate::Formula`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) formulas: Vec<crate::expr::Formula>,
    /// The stability thresholds (gauge, warnings, Analyze lines). Not written while they are the defaults.
    #[serde(default, skip_serializing_if = "crate::bands::is_default")]
    pub(crate) bands: crate::bands::StabilityBands,
    /// The Simulate screen's plots (which data sources each panel draws). Not written while they are the defaults.
    #[serde(default, skip_serializing_if = "crate::flights::plots_are_default")]
    pub(crate) plots: crate::flights::PlotLayout,
    /// The Simulate plots' saved, named layouts. Not written while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) plot_views: Vec<crate::flights::PlotView>,
    /// Solved CFD drag tables of the Analyze screen (a cache: not part of the rocket's equality, see [`crate::cfd`]).
    #[serde(default, skip_serializing_if = "crate::cfd::CfdStore::is_empty")]
    pub(crate) cfd: crate::cfd::CfdStore,
    /// The separation joints the user chose: the first airframe part of the lower stage, keyed by the fore-most motor mount of
    /// the stage above (see [`Rocket::stages`]). Entries that no longer fit are ignored. Not written while empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) separation_joints: BTreeMap<PartId, PartId>,
    /// What the document keeps beside parts that were copied and are not in the rocket yet (see [`Rocket::renumbered`]). Never
    /// written.
    #[serde(skip)]
    pub(crate) copies: BTreeMap<PartId, copy::Waiting>,
    /// The user's recovery choices: which joint each device opens, which opened joints are tethered, what each device hangs
    /// from, which joints separate with no canopy (see [`crate::recovery`]). Not written while there are none.
    #[serde(default, skip_serializing_if = "crate::recovery::RecoveryChoices::is_empty")]
    pub(crate) recovery: crate::recovery::RecoveryChoices,
    /// The assembly definitions this document carries (see [`crate::assembly`]): every definition an instance uses, and shelf
    /// definitions nothing uses yet. Not written while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) assemblies: Vec<crate::assembly::AssemblyDef>,
    /// The uses of the definitions: which ordinary parts of this document are the members of which definition.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) instances: Vec<crate::assembly::AssemblyInstance>,
    /// Sections set aside beside the rocket (see [`crate::parked`]): no part of it. Not written while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) parked: Vec<crate::parked::Parked>,
    /// The next unused parked-section id.
    #[serde(default, skip_serializing_if = "crate::parked::is_zero")]
    pub(crate) next_parked: u32,
    /// The stand-in host tube of an assembly opened as a document ([`AssemblyDef::to_rocket`](crate::AssemblyDef::to_rocket)): not
    /// part of the assembly, stripped again by [`AssemblyDef::from_rocket`](crate::AssemblyDef::from_rocket).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) stand_in: Option<PartId>,
    /// Copies of the motor curves and catalogue products the document uses (see [`crate::Carried`]): not design, never part of
    /// the rocket's equality. Not written while empty.
    #[serde(default, skip_serializing_if = "crate::carried::Carried::is_empty")]
    pub(crate) carried: crate::carried::Carried,
    /// The document's id, dates, description, tags and publisher. Travels in the file's metadata, not in the rocket's CBOR
    /// (see [`crate::format`]).
    #[serde(skip)]
    pub info: crate::meta::DocInfo,
    /// This document's overrides of the app's checks, by check id (see [`crate::CheckOverride`]). Not written while there are none;
    /// an older reader skips the field.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) check_overrides: BTreeMap<String, crate::check_override::CheckOverride>,
}

impl Default for Rocket {
    fn default() -> Self {
        Rocket {
            name: String::new(),
            designer: String::new(),
            parts: Vec::new(),
            radials: Vec::new(),
            internals: Vec::new(),
            next_id: 0,
            configs: vec![Configuration::new(0, "")],
            active_config: 0,
            next_config_id: 1,
            notes: BTreeMap::new(),
            sourcing: BTreeMap::new(),
            flights: crate::flights::default_flights(),
            formulas: Vec::new(),
            bands: crate::bands::StabilityBands::default(),
            plots: crate::flights::PlotLayout::default(),
            plot_views: Vec::new(),
            cfd: crate::cfd::CfdStore::default(),
            separation_joints: BTreeMap::new(),
            copies: BTreeMap::new(),
            recovery: crate::recovery::RecoveryChoices::default(),
            assemblies: Vec::new(),
            instances: Vec::new(),
            parked: Vec::new(),
            next_parked: 0,
            stand_in: None,
            carried: crate::carried::Carried::default(),
            info: crate::meta::DocInfo::default(),
            check_overrides: BTreeMap::new(),
        }
    }
}

impl Rocket {
    /// Parts, fore to aft.
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// Station of each part's fore face from the fore end, with the total length last (`len = parts + 1`).
    pub fn stations(&self) -> Vec<f64> {
        stack_stations(&self.parts)
    }

    /// Total length.
    pub fn length(&self) -> f64 {
        self.parts.iter().map(|p| p.kind.length()).sum()
    }

    /// Largest diameter, `None` when empty.
    pub fn reference_diameter(&self) -> Option<f64> {
        self.parts.iter().map(|p| p.kind.fore_diameter().max(p.kind.aft_diameter())).reduce(f64::max)
    }

    fn has_nose(&self) -> bool {
        matches!(self.parts.first(), Some(Part { kind: PartKind::NoseCone { .. }, .. }))
    }

    fn check_insert(&self, index: usize, kind: &PartKind) -> Result<(), InsertError> {
        if index > self.parts.len() {
            return Err(InsertError::IndexOutOfRange);
        }
        let is_nose = matches!(kind, PartKind::NoseCone { .. });
        if is_nose {
            if index != 0 {
                return Err(InsertError::NoseNotFirst);
            }
            if self.has_nose() {
                return Err(InsertError::SecondNose);
            }
        } else if index == 0 && self.has_nose() {
            return Err(InsertError::SecondNose);
        }
        Ok(())
    }

    /// Attach node indices where `kind` may be inserted, each with its station. Node `i` is the fore
    /// face of part `i`; node `parts.len()` is the aft face of the last part.
    pub fn nodes_for(&self, kind: &PartKind) -> Vec<(usize, f64)> {
        let stations = self.stations();
        (0..=self.parts.len()).filter(|&i| self.check_insert(i, kind).is_ok() && !self.inside_instance(i)).map(|i| (i, stations[i])).collect()
    }

    /// The kind as it would be inserted at `index`, with diameters matched to its neighbours.
    pub fn matched(&self, index: usize, kind: &PartKind) -> PartKind {
        let before = index.checked_sub(1).and_then(|i| self.parts.get(i));
        let after = self.parts.get(index);
        let mut out = kind.clone();
        match &mut out {
            PartKind::NoseCone { diameter, .. } | PartKind::BodyTube { diameter, .. } => {
                if let Some(b) = before {
                    *diameter = b.kind.aft_diameter();
                } else if let Some(a) = after {
                    let d = a.kind.fore_diameter();
                    if d > 0.0 {
                        *diameter = d;
                    }
                }
            }
            PartKind::Transition { fore_diameter, aft_diameter, .. } => {
                let ratio = if *fore_diameter > 0.0 { *aft_diameter / *fore_diameter } else { 1.0 };
                if let Some(b) = before {
                    *fore_diameter = b.kind.aft_diameter();
                }
                if let Some(a) = after {
                    *aft_diameter = a.kind.fore_diameter();
                } else if before.is_some() {
                    *aft_diameter = *fore_diameter * ratio;
                }
            }
        }
        out.sanitized_tip()
    }

    pub(crate) fn fresh_id(&mut self) -> PartId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Inserts `matched(index, kind)` at `index` and returns its id. The part gets the default material, finish and wall of
    /// its kind ([`Part::new`]).
    pub fn insert(&mut self, index: usize, kind: PartKind) -> Result<PartId, InsertError> {
        self.check_insert(index, &kind)?;
        let kind = self.matched(index, &kind);
        let id = self.fresh_id();
        self.parts.insert(index, Part::new(id, kind));
        Ok(id)
    }

    /// Inserts `matched(index, kind)` at `index` keeping `id` (a part moved within the rocket). Fails if `id` is already
    /// present. The part gets the default material of its kind; [`restore`](Self::restore) keeps a removed part's properties.
    pub fn insert_with_id(&mut self, index: usize, id: PartId, kind: PartKind) -> Result<(), InsertError> {
        self.restore(index, Part::new(id, self.matched(index, &kind)))
    }

    /// Puts `part` back at `index` exactly as it is, without matching diameters (undoing a removal).
    pub fn restore(&mut self, index: usize, part: Part) -> Result<(), InsertError> {
        self.check_insert(index, &part.kind)?;
        if self.parts.iter().any(|p| p.id == part.id) {
            return Err(InsertError::DuplicateId);
        }
        self.next_id = self.next_id.max(part.id + 1);
        let id = part.id;
        self.parts.insert(index, part);
        self.adopt_copy(id);
        Ok(())
    }

    /// The axial part with `id`: of the core, or of a pod's stack.
    pub fn part(&self, id: PartId) -> Option<&Part> {
        self.parts.iter().find(|p| p.id == id).or_else(|| self.pod_parts().find(|p| p.id == id))
    }

    /// Position (fore to aft) of the part with `id`; it is the node index of that part's fore face.
    pub fn index_of(&self, id: PartId) -> Option<usize> {
        self.parts.iter().position(|p| p.id == id)
    }

    /// Replaces the geometry of part `id`, which must stay the same kind of part (a nose cone stays a nose cone). Radial and
    /// internal parts on it are limited to its new length. Returns whether it was applied.
    pub fn set_kind(&mut self, id: PartId, kind: PartKind) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_kind(id, kind)).unwrap_or(false);
        }
        match self.parts.iter_mut().find(|p| p.id == id) {
            Some(part) if std::mem::discriminant(&part.kind) == std::mem::discriminant(&kind) => {
                part.kind = kind.sanitized_tip();
                self.clamp_radials(id);
                self.clamp_internals(id);
                true
            }
            _ => false,
        }
    }

    /// Removes the axial part with `id` and the radial and internal parts on it, returning it. Motors configured for removed
    /// mounts are dropped from every configuration; assembly instances with a removed member are detached first.
    pub fn remove(&mut self, id: PartId) -> Option<Part> {
        let doomed = self.carried_ids(id);
        self.release_touching(&doomed);
        self.drop_sourcing(&doomed);
        if let Some(i) = self.pod_index(id) {
            let pod = self.radials[i].id;
            let part = self.in_pod(id, |s| s.remove(id)).flatten();
            // A pod with nothing left goes too.
            if self.radials[i].kind.pod_body().is_some_and(|b| b.parts.is_empty()) {
                self.remove_radial(pod);
            }
            return part;
        }
        let i = self.parts.iter().position(|p| p.id == id)?;
        self.radials.retain(|r| r.parent != id);
        self.internals.retain(|p| p.parent != id);
        self.prune_configs();
        let part = self.parts.remove(i);
        self.prune_recovery();
        Some(part)
    }

    /// The part with `id`, whatever class it is of.
    pub fn kind_of(&self, id: PartId) -> Option<PartRef<'_>> {
        if let Some(p) = self.part(id) {
            Some(PartRef::Axial(p))
        } else if let Some(p) = self.radial(id) {
            Some(PartRef::Radial(p))
        } else {
            self.internal(id).map(PartRef::Internal)
        }
    }

    /// Every part id: the axial stack fore to aft, then radial parts, then internal parts.
    pub fn ids(&self) -> Vec<PartId> {
        let core = self.parts.iter().map(|p| p.id).chain(self.radials.iter().map(|r| r.id)).chain(self.internals.iter().map(|i| i.id));
        core.chain(self.radials.iter().filter_map(|r| r.kind.pod_body()).flat_map(|b| b.ids())).collect()
    }

    /// Station of the fore edge of any part, from the fore end of the rocket.
    pub fn part_station(&self, id: PartId) -> Option<f64> {
        if let Some((z0, sub)) = self.scratch_of(id) {
            return Some(z0 + sub.part_station(id)?);
        }
        match self.kind_of(id)? {
            PartRef::Axial(p) => Some(self.stations()[self.index_of(p.id)?]),
            PartRef::Radial(r) => self.radial_station(r),
            PartRef::Internal(i) => Some(self.stations()[self.index_of(i.parent)?] + i.offset),
        }
    }

    /// Stations of the fore and aft edges of any part (a fin group's root chord, a packed parachute's packed length).
    pub fn part_span(&self, id: PartId) -> Option<(f64, f64)> {
        let fore = self.part_station(id)?;
        let extent = match self.kind_of(id)? {
            PartRef::Axial(p) => p.kind.length(),
            PartRef::Radial(r) => r.kind.extent(),
            PartRef::Internal(i) => i.kind.extent(),
        };
        Some((fore, fore + extent))
    }

    /// The part `id` sits on or in; `None` for axial parts and unknown ids.
    pub fn parent_of(&self, id: PartId) -> Option<PartId> {
        self.kind_of(id)?.parent()
    }
}
