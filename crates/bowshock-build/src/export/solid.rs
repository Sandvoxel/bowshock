//! Watertight solids for 3D printing, built from the model's geometry: revolved noses and transitions with shoulders, and flat plates.
//! Millimetres in the print frame, bounding box at the origin; meshes are indexed and wound counter-clockwise from outside.

mod body;
mod formats;
mod layout;
mod mesh;
mod plate;
#[cfg(test)]
mod tests;
mod triangulate;

pub use body::body_pieces;
pub use formats::{stl, stl_bytes, threemf};
pub use layout::{layout, section_triangles, Layout, Piece, Section, PIECE_GAP};
pub use mesh::{cross3, dot3, lathe, sub, unit, Mesh};
pub use plate::{plates, Plate};

use std::f64::consts::TAU;
use std::fmt::Write;

use bowshock_model::{Joint, PartId, PartKind, Pieces, PrintOptions, Rocket};

use mesh::{area2, clean};
use plate::oriented;
use triangulate::{inside, triangulate, P};

/// Facets around the axis of a revolved part (a multiple of 4, so the bounding box is the true diameter).
pub const SEGMENTS: usize = 96;
/// Facets of a round hole in a plate.
const HOLE_SEGMENTS: usize = 64;
/// A radius at or below this is on the axis, mm.
const AXIS: f64 = 1e-9;
/// Smallest bore a hollow part keeps open, mm.
const MIN_BORE: f64 = 0.1;
/// Space left between the plates laid out on the bed, mm.
pub const BED_GAP: f64 = 5.0;
