//! The bulkhead: one internal part for a solid disc, a centering ring, a cup over a motor mount and a bay's stepped closure.
//! A [`Bulkhead`] is a [`Disc`] with a [`Hole`], an optional step ([`Stepped`]), an optional [`Cup`] and optional hardware.

mod pieces;
mod query;

#[cfg(test)]
mod tests;

pub use pieces::{hardware_wire, Piece, PieceKind};
pub(crate) use pieces::{nut_mass, wire_mass, DiscBuild, NUT_THICKNESS};

use serde::{Deserialize, Serialize};

use crate::internal::InternalKind;
use crate::rocket::Resolved;
use crate::PartId;

/// Thickness of a new disc, metres (a quarter inch).
pub const DEFAULT_THICKNESS: f64 = 0.00635;
/// Thickness of the cap of a new disc, metres (an eighth of an inch).
pub const DEFAULT_CAP: f64 = 0.0032;
/// The thinnest disc, metres.
pub const MIN_THICKNESS: f64 = 0.0005;
/// Depth of a [`Cup::Depth`] set where there is no mount to measure by, metres (two inches).
pub const DEFAULT_CUP_DEPTH: f64 = 0.0508;

/// A face of a disc, or an end of a bay: toward the nose or toward the tail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Face {
    /// The face toward the nose.
    Fore,
    /// The face toward the tail.
    Aft,
}

impl Face {
    /// Both faces, fore first.
    pub const ALL: [Face; 2] = [Face::Fore, Face::Aft];

    /// Display name.
    pub fn name(self) -> &'static str {
        match self {
            Face::Fore => "Fore",
            Face::Aft => "Aft",
        }
    }
}

/// The hole through a bulkhead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Hole {
    /// The outer diameter of the inner tube passing through the disc, else none.
    #[default]
    Auto,
    /// None: a solid disc.
    Solid,
    /// This inner diameter, metres.
    Custom(f64),
}

/// Whether a disc has a cap one size up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Stepped {
    /// A cap when the disc sits flush inside the end of a coupler (always, for the end of a bay), else none.
    #[default]
    Auto,
    /// Always.
    On,
    /// Never.
    Off,
}

/// Whether a bulkhead is a cup over the fore end of a motor mount.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Cup {
    /// A cup one outer diameter of the mount deep where the disc's aft face is on the fore end of a motor mount, else a plain disc.
    #[default]
    Auto,
    /// Never.
    Off,
    /// A cup this deep, metres, where the disc's aft face is on the fore end of a motor mount, else a plain disc.
    Depth(f64),
}

/// What is bolted through a disc.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Hardware {
    /// Nothing.
    None,
    /// A U-bolt through the disc, its loop outside.
    UBolt,
    /// An eyebolt through the disc, its eye outside.
    Eyebolt,
}

/// The settings a bulkhead and an end of an avionics bay share.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Disc {
    /// Thickness along the axis.
    pub thickness: f64,
    /// Whether it has a cap.
    pub stepped: Stepped,
    /// Thickness of the cap, kept while the disc is not stepped.
    pub cap: f64,
    /// What is bolted through it.
    pub hardware: Hardware,
}

impl Default for Disc {
    fn default() -> Self {
        Disc { thickness: DEFAULT_THICKNESS, stepped: Stepped::Auto, cap: DEFAULT_CAP, hardware: Hardware::None }
    }
}

impl Disc {
    /// The settings made valid: finite thicknesses, the disc at least `MIN_THICKNESS` thick and the cap not negative.
    pub fn sanitized(self) -> Disc {
        let finite = |v: f64| if v.is_finite() { v.max(0.0) } else { 0.0 };
        Disc { thickness: finite(self.thickness).max(MIN_THICKNESS), cap: finite(self.cap), ..self }
    }

    /// The disc scaled by `f` in every length.
    pub fn scaled(self, f: f64) -> Disc {
        Disc { thickness: self.thickness * f, cap: self.cap * f, ..self }
    }
}

/// An internal part that is a disc: a bulkhead, or with a hole a centering ring. A cap and a cup's sides stand outside its span
/// ([`InternalKind::extent`] stays the thickness); a cup's hardware is on its fore face, on the axis.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bulkhead {
    /// Outer diameter; auto is the bore of what it sits in (the coupler's, where it steps against one).
    pub outer_diameter: Option<f64>,
    /// Its hole.
    pub hole: Hole,
    /// Thickness, step and hardware.
    pub disc: Disc,
    /// The face its hardware stands on; also the side a cap forced on away from a coupler end stands on.
    pub face: Face,
    /// Whether it is a cup over a motor mount.
    #[serde(default)]
    pub cup: Cup,
}

impl Default for Bulkhead {
    fn default() -> Self {
        Bulkhead { outer_diameter: None, hole: Hole::Auto, disc: Disc::default(), face: Face::Aft, cup: Cup::Auto }
    }
}

impl Bulkhead {
    /// A disc of `thickness`, everything else automatic.
    pub fn new(thickness: f64) -> Bulkhead {
        Bulkhead { disc: Disc { thickness, ..Disc::default() }, ..Bulkhead::default() }
    }

    /// The same with outer diameter `d`.
    pub fn with_outer(self, d: f64) -> Bulkhead {
        Bulkhead { outer_diameter: Some(d), ..self }
    }

    /// The same with `hole`.
    pub fn with_hole(self, hole: Hole) -> Bulkhead {
        Bulkhead { hole, ..self }
    }

    /// The same with the given step setting.
    pub fn with_stepped(self, stepped: Stepped) -> Bulkhead {
        Bulkhead { disc: Disc { stepped, ..self.disc }, ..self }
    }

    /// The same with the given cup setting.
    pub fn with_cup(self, cup: Cup) -> Bulkhead {
        Bulkhead { cup, ..self }
    }

    /// The same with `hardware` on `face`.
    pub fn with_hardware(self, hardware: Hardware, face: Face) -> Bulkhead {
        Bulkhead { disc: Disc { hardware, ..self.disc }, face, ..self }
    }
}

impl From<Bulkhead> for InternalKind {
    fn from(b: Bulkhead) -> InternalKind {
        InternalKind::Bulkhead(b)
    }
}

/// The tube a disc steps against: the bore its body fills and the outer diameter its cap fills. Metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Housing {
    /// Length along the axis, from its fore end to its aft end.
    pub length: f64,
    /// Inner diameter: what the disc's body fills.
    pub bore: f64,
    /// Outer diameter: what the cap fills.
    pub outer_diameter: f64,
}

impl Housing {
    /// The housing of a coupler of resolved size `size`.
    pub fn of(size: &Resolved) -> Housing {
        Housing { length: size.length, bore: size.inner_diameter, outer_diameter: size.outer_diameter }
    }
}

/// How a bulkhead steps: the housing it steps against and the face its cap stands against.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// Inner diameter of the housing: the diameter an auto bulkhead has.
    pub bore: f64,
    /// Outer diameter of the housing: the diameter of the cap.
    pub outer_diameter: f64,
    /// The face of the disc the cap stands on.
    pub outward: Face,
}

/// A bulkhead made a cup, its auto settings resolved (see [`Rocket::bulkhead_cup`](crate::Rocket::bulkhead_cup)). Metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CupShape {
    /// The motor mount its aft face is on.
    pub mount: PartId,
    /// Outer diameter of the mount: the inner diameter of the cup's sides.
    pub mount_diameter: f64,
    /// How far the sides reach aft of the disc, limited to the length of the mount.
    pub depth: f64,
    /// The deepest it may be: the length of the mount.
    pub reach: f64,
}
