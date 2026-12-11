//! Operations on a [`Rocket`](crate::Rocket) that make, place, move, update and remove assemblies.
//! Whatever can fail part way works on a clone and swaps it in on success, so an error leaves the document unchanged.

mod lifecycle;
mod moving;
mod place;
mod query;
mod select;

use super::{FragmentKind, InstanceId};
use crate::PartId;

/// Lengths closer than this (a nanometre) are the same.
const EPS: f64 = 1e-9;

/// A member whose given outer diameter is within this (0.2 mm) of the host's bore, or beyond it, touched the wall.
const WALL_TOUCH: f64 = 2e-4;

/// Where an assembly goes, by kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Placement {
    /// A stack assembly: its first part goes at `index` of the stack (the rocket's or pod set `pod`'s), counted without the assembly's own parts
    /// (the stack with the instance taken out when moving it). It keeps its own diameters.
    Stack {
        /// The pod set whose stack it goes in; `None` for the rocket's own.
        pod: Option<PartId>,
        /// The node index: parts before it.
        index: usize,
    },
    /// An internal assembly: inside axial part `host`, its fore end `offset` behind the host's fore face (limited so it lies
    /// within the host).
    Internal {
        /// The host tube.
        host: PartId,
        /// Distance from the host's fore face to the fragment's origin.
        offset: f64,
    },
    /// A surface assembly: on `host`, its origin `offset` behind the fore face (limited so every member stays on it), the first radial part at
    /// `angle` (radians, 0 is +Y towards +X), the others keeping their angles relative to it.
    Surface {
        /// The host body.
        host: PartId,
        /// Distance from the host's fore face to the fragment's origin.
        offset: f64,
        /// Angle of the first radial part.
        angle: f64,
    },
}

impl Placement {
    /// The kind of assembly this placement is for.
    pub fn kind(&self) -> FragmentKind {
        match self {
            Placement::Stack { .. } => FragmentKind::Stack,
            Placement::Internal { .. } => FragmentKind::Internal,
            Placement::Surface { .. } => FragmentKind::Surface,
        }
    }
}

/// How the members of an internal assembly fit the host they were put in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fit {
    /// Members whose given outer diameter touched the wall of the host they were made in and now follow the new host's wall
    /// (they were resized; `AUTO` members follow by themselves and are not listed).
    pub resized: Vec<PartId>,
    /// Members that do not fit the host: wider than its bore, or longer than it. They are placed, with their own size.
    pub unfit: Vec<PartId>,
}

/// The result of [`Rocket::place`].
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// The new instance.
    pub instance: InstanceId,
    /// How its members fit.
    pub fit: Fit,
}

/// What [`Rocket::update_assembly`] did to one instance.
#[derive(Clone, Debug, PartialEq)]
pub struct InstanceUpdate {
    /// The instance.
    pub instance: InstanceId,
    /// Members that are new (new ids).
    pub added: Vec<PartId>,
    /// Members the new definition no longer has (deleted).
    pub removed: Vec<PartId>,
    /// Members that kept their id (re-made from the new definition).
    pub kept: Vec<PartId>,
    /// How an internal assembly's members fit the host.
    pub fit: Fit,
}
