//! The contents of a pod.

use serde::{Deserialize, Serialize};

use super::{stack_stations, Part, RadialPart};
use crate::PartId;

/// The contents of a pod: its own axial stack (fore to aft) and the radial and internal parts on or in it, with ids from the
/// rocket's one id space; the [`Rocket`](crate::Rocket) edits it as a small rocket of its own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PodBody {
    pub(crate) parts: Vec<Part>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) radials: Vec<RadialPart>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) internals: Vec<crate::internal::InternalPart>,
}

impl PodBody {
    /// The pod's axial parts, fore to aft.
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// Radial parts (fins, lugs, buttons) on the pod's parts, in the order they were placed.
    pub fn radials(&self) -> &[RadialPart] {
        &self.radials
    }

    /// Internal parts inside the pod's parts, in the order they were placed.
    pub fn internals(&self) -> &[crate::internal::InternalPart] {
        &self.internals
    }

    /// Length of the stack along the pod's axis.
    pub fn length(&self) -> f64 {
        self.parts.iter().map(|p| p.kind.length()).sum()
    }

    /// Largest outer radius of the stack (the pod's body radius); 0 when empty.
    pub fn radius(&self) -> f64 {
        self.parts.iter().map(|p| p.kind.fore_diameter().max(p.kind.aft_diameter()) / 2.0).fold(0.0, f64::max)
    }

    /// Station of each part's fore face from the pod's fore end, with the length last (`len = parts + 1`).
    pub fn stations(&self) -> Vec<f64> {
        stack_stations(&self.parts)
    }

    /// Whether `id` is one of the ids in the body (any class).
    pub fn contains(&self, id: PartId) -> bool {
        self.parts.iter().any(|p| p.id == id) || self.radials.iter().any(|p| p.id == id) || self.internals.iter().any(|p| p.id == id)
    }

    /// Every id in the body: axial parts fore to aft, then radial parts, then internal parts.
    pub fn ids(&self) -> impl Iterator<Item = PartId> + '_ {
        self.parts.iter().map(|p| p.id).chain(self.radials.iter().map(|r| r.id)).chain(self.internals.iter().map(|i| i.id))
    }
}
