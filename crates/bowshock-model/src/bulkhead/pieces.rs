use std::f64::consts::PI;

use super::{Disc, Face, Hardware};
use crate::material::{MaterialId, MaterialKind};

/// A nut is as thick as this many rod diameters; its flats are [`NUT_FLATS`] diameters across.
pub(crate) const NUT_THICKNESS: f64 = 0.8;
const NUT_FLATS: f64 = 1.8;
/// Hardware wire is this fraction of the disc's diameter, limited to [`WIRE_MIN`]..[`WIRE_MAX`] metres.
const WIRE_FRACTION: f64 = 0.08;
const WIRE_MIN: f64 = 0.003;
const WIRE_MAX: f64 = 0.012;
/// Threads stand this many wire diameters past the nut.
pub(super) const THREAD_PAST: f64 = 2.0;
/// A loop stands this many wire diameters out of the disc, and is this many wide (outside).
const LOOP_HEIGHT: f64 = 6.0;
const LOOP_WIDTH: f64 = 6.0;

/// What a [`Piece`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PieceKind {
    /// A disc: a bulkhead's body, a ring when it has a hole, or the plug of a bay end.
    Disc,
    /// A disc one size up against the outside of a disc's face.
    Cap,
    /// The sides of a cup: an annulus aft of its disc, from the tube's bore in to the mount tube's outer diameter.
    Wall,
    /// One rod of a bay, nuts included.
    Rod,
    /// A U-bolt.
    UBolt,
    /// An eyebolt.
    Eyebolt,
}

/// One solid of a bay or a bulkhead. Axial positions are measured from the reference the list is in: the coupler's fore end for a
/// bay, the disc's fore face for a bulkhead; a cap lies at a negative `fore` or past the length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    /// What it is.
    pub kind: PieceKind,
    /// The end or face it belongs to; `None` for a rod (it spans both) and for a bulkhead's own disc.
    pub side: Option<Face>,
    /// Fore face, metres from the reference (negative: in front of it).
    pub fore: f64,
    /// Aft face, same measure.
    pub aft: f64,
    /// Outer diameter of a disc; thread diameter of a rod; width of a hardware loop.
    pub diameter: f64,
    /// Hole diameter of a disc or cap (0 for a solid one and for the rest).
    pub inner: f64,
    /// Distance of its axis from the part's axis (a rod's circle, a bolt off the centre of a ring; 0 for the rest).
    pub axis_offset: f64,
    /// Angle around the axis of its centre, radians (0 for the rest).
    pub angle: f64,
    /// How many holes of diameter `inner` a disc or cap has: one at the middle for a ring, one per tube where a clustered tube passes
    /// through it ([`Rocket::ring_holes`](crate::Rocket::ring_holes)), 0 for a solid disc and for the rest.
    pub holes: u8,
    /// The mean squared distance of the holes' centres from the axis, m^2 (0 for one hole at the middle).
    pub hole_r2: f64,
    /// Mass, kg.
    pub mass: f64,
    /// What it is made of.
    pub material: MaterialId,
}

impl Piece {
    /// A piece with no hole, no axis offset and no angle: the common case the others override fields of.
    pub(crate) fn plain(kind: PieceKind, side: Option<Face>, fore: f64, aft: f64, diameter: f64, mass: f64, material: MaterialId) -> Piece {
        Piece { kind, side, fore, aft, diameter, inner: 0.0, axis_offset: 0.0, angle: 0.0, holes: 0, hole_r2: 0.0, mass, material }
    }

    /// Length along the axis.
    pub fn length(&self) -> f64 {
        self.aft - self.fore
    }
}

fn steel() -> f64 {
    MaterialId::STEEL.density_as(MaterialKind::Bulk, MaterialId::STEEL)
}

/// Mass of one hex nut for thread diameter `d`.
pub(crate) fn nut_mass(d: f64) -> f64 {
    let flats = NUT_FLATS * d;
    steel() * ((3.0_f64.sqrt() / 2.0) * flats * flats - PI / 4.0 * d * d) * NUT_THICKNESS * d
}

/// Mass of steel wire of diameter `d` and length `len`.
pub(crate) fn wire_mass(d: f64, len: f64) -> f64 {
    steel() * PI / 4.0 * d * d * len
}

/// The wire diameter of the hardware in a disc of `diameter` metres: `WIRE_FRACTION` of it, limited to 3 to 12 mm.
pub fn hardware_wire(diameter: f64) -> f64 {
    (WIRE_FRACTION * diameter).clamp(WIRE_MIN, WIRE_MAX)
}

/// One disc to make solids of. Positions are in the caller's reference.
pub(crate) struct DiscBuild {
    pub disc: Disc,
    /// Fore and aft faces of the body.
    pub body: (f64, f64),
    /// Outer and inner diameter of the body.
    pub outer: f64,
    pub inner: f64,
    /// The face the cap stands on and its outer diameter; `None` for no cap.
    pub cap: Option<(Face, f64)>,
    /// The face the hardware stands on.
    pub face: Face,
    /// Whether the pieces name the end they belong to (a bay's) or only the cap and the hardware do (a bulkhead's).
    pub name_body: bool,
    pub density: f64,
    pub material: MaterialId,
    /// A clustered tube passes through: how many holes and their mean squared distance from the axis (see [`Piece::holes`]); `None` for a
    /// single hole at the middle.
    pub cluster: Option<(u8, f64)>,
    /// For a cup, how deep its sides are and the outer diameter of the mount they fill in to; its hardware stands on the fore face,
    /// on the axis.
    pub cup: Option<(f64, f64)>,
}

impl DiscBuild {
    /// The solids of the disc, fore to aft by kind: the body, a cup's sides, its cap, its hardware.
    pub(crate) fn pieces(&self) -> Vec<Piece> {
        let (fore, aft) = self.body;
        let (outer, inner) = (self.outer.max(0.0), self.inner.clamp(0.0, self.outer.max(0.0)));
        let (holes, hole_r2) = match self.cluster {
            Some((n, r2)) if inner > 0.0 => (n.max(1), r2),
            _ => (u8::from(inner > 0.0), 0.0),
        };
        let ring = |od: f64, t: f64| self.density * PI / 4.0 * (od * od - f64::from(holes) * inner * inner) * t;
        let offset = if inner > 0.0 && self.cup.is_none() { (outer + inner) / 4.0 } else { 0.0 };
        let cap = self.cap.filter(|_| self.disc.cap > 0.0);
        let body_side = self.name_body.then_some(self.face);
        let body = Piece::plain(PieceKind::Disc, body_side, fore, aft, outer, ring(outer, aft - fore), self.material);
        let mut out = vec![Piece { inner, holes, hole_r2, ..body }];
        if let Some((depth, mount)) = self.cup.filter(|c| c.0 > 0.0) {
            let mount = mount.clamp(0.0, outer);
            let mass = self.density * PI / 4.0 * (outer * outer - mount * mount) * depth;
            out.push(Piece { inner: mount, ..Piece::plain(PieceKind::Wall, None, aft, aft + depth, outer, mass, self.material) });
        }
        if let Some((side, od)) = cap {
            let t = self.disc.cap;
            let (cf, ca) = if side == Face::Fore { (fore - t, fore) } else { (aft, aft + t) };
            out.push(Piece { inner, holes, hole_r2, ..Piece::plain(PieceKind::Cap, Some(side), cf, ca, od, ring(od, t), self.material) });
        }
        if self.disc.hardware != Hardware::None {
            let wire = hardware_wire(outer);
            let capped = cap.filter(|c| c.0 == self.face).map_or(0.0, |_| self.disc.cap);
            let through = (aft - fore) + capped + THREAD_PAST * wire;
            let stand = LOOP_HEIGHT * wire;
            let (mass, kind) = match self.disc.hardware {
                Hardware::UBolt => {
                    // Two legs through the disc and a half-round loop between them, a nut on each leg.
                    let arc = PI * (LOOP_WIDTH - 1.0) * wire / 2.0;
                    let straight = 2.0 * (stand - (LOOP_WIDTH - 1.0) * wire / 2.0).max(0.0);
                    (wire_mass(wire, arc + straight + 2.0 * through) + 2.0 * nut_mass(wire), PieceKind::UBolt)
                }
                _ => {
                    // A shaft through the disc and a round eye, a nut on the shaft.
                    let eye = PI * (LOOP_WIDTH - 1.0) * wire;
                    (wire_mass(wire, eye + through) + nut_mass(wire), PieceKind::Eyebolt)
                }
            };
            let (hf, ha) = match self.face {
                Face::Fore => {
                    let face = fore - cap.filter(|c| c.0 == Face::Fore).map_or(0.0, |_| self.disc.cap);
                    (face - stand, face)
                }
                Face::Aft => {
                    let face = aft + cap.filter(|c| c.0 == Face::Aft).map_or(0.0, |_| self.disc.cap);
                    (face, face + stand)
                }
            };
            out.push(Piece { axis_offset: offset, ..Piece::plain(kind, Some(self.face), hf, ha, LOOP_WIDTH * wire, mass, MaterialId::STEEL) });
        }
        out
    }
}
