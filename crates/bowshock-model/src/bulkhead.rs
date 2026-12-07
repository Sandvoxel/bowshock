//! The bulkhead: one internal part for a solid disc, a centering ring and the stepped closure of an avionics bay.
//!
//! A [`Bulkhead`] is a disc with a [`Hole`] (a ring when it has one), an optional step (a cap one size up, [`Stepped`]) and
//! optional hardware (a U-bolt or an eyebolt on one [`Face`]). Its settings that an avionics bay's ends also have are the [`Disc`]:
//! [`Bay`](crate::Bay) ends reuse it, so a closure and a bulkhead make their solids by the same rule ([`Piece`]s). Rocket queries
//! ([`Rocket::bulkhead_pieces`], [`Rocket::bulkhead_span`], [`Rocket::bulkhead_step`]) read the rocket the disc sits in:
//!
//! - an auto hole is the outer diameter of the inner tube passing through the disc, else none (a solid disc);
//! - an auto step is a cap at the coupler's outer diameter when the disc sits flush inside an end of a coupler (the disc then
//!   fills the coupler's bore), else none; [`Stepped::On`] steps it anywhere, [`Stepped::Off`] never.
//!
//! The cap stands outside the disc's span: [`InternalKind::extent`] stays the disc's thickness.

use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::internal::InternalKind;
use crate::material::{MaterialId, MaterialKind};
use crate::rocket::{Resolved, Rocket};
use crate::PartId;

/// Thickness of a new disc, metres (a quarter inch).
pub const DEFAULT_THICKNESS: f64 = 0.00635;
/// Thickness of the cap of a new disc, metres (an eighth of an inch).
pub const DEFAULT_CAP: f64 = 0.0032;
/// The thinnest disc, metres.
pub const MIN_THICKNESS: f64 = 0.0005;
/// How close (metres) a disc's face must be to a coupler's end to sit flush with it.
const FLUSH: f64 = 1e-6;
/// A nut is as thick as this many rod diameters; its flats are [`NUT_FLATS`] diameters across.
pub(crate) const NUT_THICKNESS: f64 = 0.8;
const NUT_FLATS: f64 = 1.8;
/// Hardware wire is this fraction of the disc's diameter, limited to [`WIRE_MIN`]..[`WIRE_MAX`] metres.
const WIRE_FRACTION: f64 = 0.08;
const WIRE_MIN: f64 = 0.003;
const WIRE_MAX: f64 = 0.012;
/// Threads stand this many wire diameters past the nut.
const THREAD_PAST: f64 = 2.0;
/// A loop stands this many wire diameters out of the disc, and is this many wide (outside).
const LOOP_HEIGHT: f64 = 6.0;
const LOOP_WIDTH: f64 = 6.0;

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
    /// The settings made valid: finite thicknesses, the disc at least [`MIN_THICKNESS`] thick and the cap not negative.
    pub fn sanitized(self) -> Disc {
        let finite = |v: f64| if v.is_finite() { v.max(0.0) } else { 0.0 };
        Disc { thickness: finite(self.thickness).max(MIN_THICKNESS), cap: finite(self.cap), ..self }
    }

    /// The disc scaled by `f` in every length.
    pub fn scaled(self, f: f64) -> Disc {
        Disc { thickness: self.thickness * f, cap: self.cap * f, ..self }
    }
}

/// An internal part that is a disc: a bulkhead, or with a hole a centering ring.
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
}

impl Default for Bulkhead {
    fn default() -> Self {
        Bulkhead { outer_diameter: None, hole: Hole::Auto, disc: Disc::default(), face: Face::Aft }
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

/// What a [`Piece`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PieceKind {
    /// A disc: a bulkhead's body, a ring when it has a hole, or the plug of a bay end.
    Disc,
    /// A disc one size up against the outside of a disc's face.
    Cap,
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
    /// Mass, kg.
    pub mass: f64,
    /// What it is made of.
    pub material: MaterialId,
}

impl Piece {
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

/// The wire diameter of the hardware in a disc of `diameter` metres: [`WIRE_FRACTION`] of it, limited to 3 to 12 mm.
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
}

impl DiscBuild {
    /// The solids of the disc, fore to aft by kind: the body, its cap, its hardware.
    pub(crate) fn pieces(&self) -> Vec<Piece> {
        let (fore, aft) = self.body;
        let (outer, inner) = (self.outer.max(0.0), self.inner.clamp(0.0, self.outer.max(0.0)));
        let ring = |od: f64, t: f64| self.density * PI / 4.0 * (od * od - inner * inner) * t;
        let offset = if inner > 0.0 { (outer + inner) / 4.0 } else { 0.0 };
        let cap = self.cap.filter(|_| self.disc.cap > 0.0);
        let mut out = vec![Piece {
            kind: PieceKind::Disc,
            side: self.name_body.then_some(self.face),
            fore,
            aft,
            diameter: outer,
            inner,
            axis_offset: 0.0,
            angle: 0.0,
            mass: ring(outer, aft - fore),
            material: self.material,
        }];
        if let Some((side, od)) = cap {
            let t = self.disc.cap;
            let (cf, ca) = if side == Face::Fore { (fore - t, fore) } else { (aft, aft + t) };
            out.push(Piece {
                kind: PieceKind::Cap,
                side: Some(side),
                fore: cf,
                aft: ca,
                diameter: od,
                inner,
                axis_offset: 0.0,
                angle: 0.0,
                mass: ring(od, t),
                material: self.material,
            });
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
            out.push(Piece {
                kind,
                side: Some(self.face),
                fore: hf,
                aft: ha,
                diameter: LOOP_WIDTH * wire,
                inner: 0.0,
                axis_offset: offset,
                angle: 0.0,
                mass,
                material: MaterialId::STEEL,
            });
        }
        out
    }
}

impl Rocket {
    /// The bulkhead settings of part `id`; `None` if it is not a bulkhead.
    pub fn bulkhead(&self, id: PartId) -> Option<&Bulkhead> {
        match &self.internal(id)?.kind {
            InternalKind::Bulkhead(b) => Some(b),
            _ => None,
        }
    }

    /// Whether bulkhead `id` has a hole once its auto settings are resolved: it is a centering ring. `false` for a solid disc and
    /// for any part that is not a bulkhead.
    pub fn is_ring(&self, id: PartId) -> bool {
        self.bulkhead(id).is_some() && self.resolved(id).is_some_and(|s| s.inner_diameter > 0.0)
    }

    /// The name of part `id` of any class as the user sees it: as [`internal_label`](Self::internal_label) for an internal part, else the
    /// part's own name or its kind's. `None` if `id` is not in the rocket.
    pub fn part_label(&self, id: PartId) -> Option<String> {
        self.internal_label(id).or_else(|| self.kind_of(id).map(|p| p.name()))
    }

    /// The kind name of part `id` of any class as the user sees it ("Centering ring" for a bulkhead with a hole). `None` if `id` is
    /// not in the rocket.
    pub fn part_kind_label(&self, id: PartId) -> Option<&'static str> {
        self.internal_kind_label(id).or_else(|| self.kind_of(id).map(|p| p.kind_name()))
    }

    /// The name of internal part `id` as the user sees it: their own, else its kind's, where a bulkhead is called a "Centering ring"
    /// when it has a hole and a "Bulkhead" when it is solid. `None` if `id` is not an internal part.
    pub fn internal_label(&self, id: PartId) -> Option<String> {
        let p = self.internal(id)?;
        Some(p.name.clone().unwrap_or_else(|| self.internal_kind_label(id).unwrap_or_else(|| p.kind.name()).to_string()))
    }

    /// The kind name of internal part `id` as the user sees it: as [`internal_label`](Self::internal_label) without a name of their own.
    pub fn internal_kind_label(&self, id: PartId) -> Option<&'static str> {
        let p = self.internal(id)?;
        Some(match p.kind {
            InternalKind::Bulkhead(_) if self.is_ring(id) => "Centering ring",
            InternalKind::Bulkhead(_) => "Bulkhead",
            _ => p.kind.name(),
        })
    }

    /// How bulkhead `id` steps, if it does (see the module notes). `None` for a plain disc and for any part that is not a bulkhead.
    pub fn bulkhead_step(&self, id: PartId) -> Option<Step> {
        let p = self.internal(id)?;
        let InternalKind::Bulkhead(b) = &p.kind else { return None };
        if b.disc.stepped == Stepped::Off {
            return None;
        }
        if let Some(step) = self.coupler_end_of(id) {
            return Some(step);
        }
        (b.disc.stepped == Stepped::On).then(|| {
            let bore = self.inner_diameter_at(p.parent, p.offset + p.kind.extent() / 2.0).unwrap_or(0.0);
            Step { bore, outer_diameter: bore, outward: b.face }
        })
    }

    /// The step of bulkhead `id` against the coupler it sits flush inside the end of: its fore face on the coupler's fore end (the cap
    /// stands outside the fore end), or its aft face on the coupler's aft end.
    fn coupler_end_of(&self, id: PartId) -> Option<Step> {
        let (fore, aft) = self.part_span(id)?;
        let pod = self.pod_index(id);
        let couplers = self.internals().iter().chain(self.pod_internals()).filter(|c| matches!(c.kind, InternalKind::Coupler { .. }) && self.pod_index(c.id) == pod);
        couplers.into_iter().find_map(|c| {
            let (c_fore, c_aft) = self.part_span(c.id)?;
            let outward = if (fore - c_fore).abs() < FLUSH && aft <= c_aft + FLUSH {
                Face::Fore
            } else if (aft - c_aft).abs() < FLUSH && fore >= c_fore - FLUSH {
                Face::Aft
            } else {
                return None;
            };
            let size = self.resolved(c.id)?;
            Some(Step { bore: size.inner_diameter, outer_diameter: size.outer_diameter, outward })
        })
    }

    /// Every solid of bulkhead `id`, body first, then cap and hardware, positions in metres from the disc's fore face (a cap or a
    /// bolt on the fore side lies at a negative `fore`). The one list mass, rendering, templates and sourcing read. Empty if `id` is
    /// not a bulkhead.
    pub fn bulkhead_pieces(&self, id: PartId) -> Vec<Piece> {
        let (Some(p), Some(size)) = (self.internal(id), self.resolved(id)) else { return Vec::new() };
        let InternalKind::Bulkhead(b) = &p.kind else { return Vec::new() };
        let step = self.bulkhead_step(id);
        DiscBuild {
            disc: Disc { cap: b.disc.cap.max(0.0), ..b.disc },
            body: (0.0, b.disc.thickness.max(0.0)),
            outer: size.outer_diameter,
            inner: size.inner_diameter,
            cap: step.map(|s| (s.outward, s.outer_diameter)),
            face: b.face,
            name_body: false,
            density: p.material.density_as(MaterialKind::Bulk, p.kind.default_material()),
            material: p.material,
        }
        .pieces()
    }

    /// The stations of the outer faces of bulkhead `id`, caps included, hardware not. `None` if `id` is not a bulkhead.
    pub fn bulkhead_span(&self, id: PartId) -> Option<(f64, f64)> {
        self.bulkhead(id)?;
        let (fore, _) = self.part_span(id)?;
        let pieces = self.bulkhead_pieces(id);
        let discs = pieces.iter().filter(|p| matches!(p.kind, PieceKind::Disc | PieceKind::Cap));
        Some((fore + discs.clone().map(|p| p.fore).fold(f64::INFINITY, f64::min), fore + discs.map(|p| p.aft).fold(f64::NEG_INFINITY, f64::max)))
    }

    /// The stations of the outer faces of part `id`: a bay's caps, a bulkhead's cap, else the part's own faces. Where a stack of
    /// parts closes the tube, this is where the closure begins.
    pub fn closure_span(&self, id: PartId) -> Option<(f64, f64)> {
        self.bay_span(id).or_else(|| self.bulkhead_span(id)).or_else(|| self.part_span(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{NoseShape, PartKind};
    use crate::handles::Dim;

    const D: f64 = 0.0762;
    const WALL: f64 = 0.0016;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * b.abs().max(1e-9)
    }

    /// A nose cone over a 0.6 m tube; returns the tube.
    fn tube_rocket() -> (Rocket, PartId) {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: D, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: D }).unwrap();
        (r, tube)
    }

    /// A coupler `length` long with its fore end `offset` behind the fore face of `tube`.
    fn coupler_at(r: &mut Rocket, tube: PartId, offset: f64, length: f64) -> PartId {
        let id = r.attach_internal(tube, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: WALL, length, bay: None }).unwrap();
        r.move_internal(id, tube, offset).unwrap();
        id
    }

    fn pieces_of(r: &Rocket, id: PartId) -> Vec<PieceKind> {
        r.bulkhead_pieces(id).iter().map(|p| p.kind).collect()
    }

    #[test]
    fn a_disc_around_a_motor_tube_is_a_ring_and_a_solid_elsewhere() {
        let (mut r, tube) = tube_rocket();
        let mount = r.attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.3, motor_mount: true, overhang: 0.0 }).unwrap();
        let ring = r.attach_internal(tube, 0.4, Bulkhead::new(0.006).into()).unwrap();
        let solid = r.attach_internal(tube, 0.1, Bulkhead::new(0.006).into()).unwrap();
        let size = r.resolved(ring).unwrap();
        assert!(r.is_ring(ring) && close(size.inner_diameter, 0.054) && size.inner_auto);
        assert!(close(size.outer_diameter, r.inner_diameter_at(tube, 0.4).unwrap()) && size.outer_auto);
        assert_eq!(r.internal_label(ring).as_deref(), Some("Centering ring"));
        let size = r.resolved(solid).unwrap();
        assert!(!r.is_ring(solid) && size.inner_diameter == 0.0);
        assert_eq!(r.internal_label(solid).as_deref(), Some("Bulkhead"));
        // The ring weighs the annulus, the solid disc the full disc.
        let rho = MaterialId::BIRCH_PLYWOOD.density_as(MaterialKind::Bulk, MaterialId::BIRCH_PLYWOOD);
        let bore = r.inner_diameter_at(tube, 0.1).unwrap();
        assert!(close(r.component_mass(solid).unwrap().mass, rho * PI / 4.0 * bore * bore * 0.006));
        assert!(close(r.component_mass(ring).unwrap().mass, rho * PI / 4.0 * (bore * bore - 0.054 * 0.054) * 0.006));
        // A ring away from the tube's span is solid again.
        let off = r.attach_internal(tube, 0.05, Bulkhead::new(0.006).into()).unwrap();
        assert!(!r.is_ring(off));
        let _ = mount;
    }

    #[test]
    fn the_hole_can_be_forced() {
        let (mut r, tube) = tube_rocket();
        r.attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.3, motor_mount: true, overhang: 0.0 }).unwrap();
        let id = r.attach_internal(tube, 0.4, Bulkhead::new(0.006).with_hole(Hole::Solid).into()).unwrap();
        assert!(!r.is_ring(id) && r.resolved(id).unwrap().inner_diameter == 0.0, "a solid disc stays solid around a tube");
        let custom = r.attach_internal(tube, 0.1, Bulkhead::new(0.006).with_hole(Hole::Custom(0.02)).into()).unwrap();
        let size = r.resolved(custom).unwrap();
        assert!(r.is_ring(custom) && close(size.inner_diameter, 0.02) && !size.inner_auto);
        assert_eq!(r.internal_kind_label(custom), Some("Centering ring"));
    }

    #[test]
    fn a_disc_flush_inside_a_coupler_end_steps_only_on_auto() {
        let (mut r, tube) = tube_rocket();
        let c = coupler_at(&mut r, tube, 0.2, 0.2);
        let bore = r.resolved(c).unwrap();
        let t = 0.006;
        // Flush at the fore end and at the aft end of the coupler; one in the middle of it.
        let fore = r.attach_internal(tube, 0.2, Bulkhead::new(t).into()).unwrap();
        let aft = r.attach_internal(tube, 0.4 - t, Bulkhead::new(t).into()).unwrap();
        let mid = r.attach_internal(tube, 0.3, Bulkhead::new(t).into()).unwrap();
        for (id, outward) in [(fore, Face::Fore), (aft, Face::Aft)] {
            let step = r.bulkhead_step(id).expect("steps at a coupler end");
            assert_eq!((step.outward, close(step.bore, bore.inner_diameter), close(step.outer_diameter, bore.outer_diameter)), (outward, true, true));
            // The body fills the coupler's bore, the cap its outer diameter.
            assert!(close(r.resolved(id).unwrap().outer_diameter, bore.inner_diameter));
            assert_eq!(pieces_of(&r, id), [PieceKind::Disc, PieceKind::Cap]);
            let cap = r.bulkhead_pieces(id)[1];
            assert!(close(cap.diameter, bore.outer_diameter) && close(cap.length(), DEFAULT_CAP));
            assert!(if outward == Face::Fore { close(cap.aft, 0.0) } else { close(cap.fore, t) });
        }
        assert!(r.bulkhead_step(mid).is_none() && pieces_of(&r, mid) == [PieceKind::Disc]);
        // The extent stays the disc's; the outer span takes in the cap.
        let (f, a) = r.bulkhead_span(fore).unwrap();
        assert!(close(f, r.part_station(fore).unwrap() - DEFAULT_CAP) && close(a, r.part_station(fore).unwrap() + t));
        assert!(close(r.part_span(fore).unwrap().1 - r.part_span(fore).unwrap().0, t));
        // Off stops it, On forces it anywhere.
        let set = |r: &mut Rocket, id: PartId, stepped: Stepped| {
            let b = Bulkhead { disc: Disc { stepped, ..r.bulkhead(id).unwrap().disc }, ..*r.bulkhead(id).unwrap() };
            assert!(r.set_internal_kind(id, b.into()));
        };
        set(&mut r, fore, Stepped::Off);
        assert!(r.bulkhead_step(fore).is_none() && pieces_of(&r, fore) == [PieceKind::Disc]);
        assert!(close(r.resolved(fore).unwrap().outer_diameter, r.inner_diameter_at(tube, 0.2).unwrap()), "an unstepped disc fills the tube's bore");
        set(&mut r, mid, Stepped::On);
        let step = r.bulkhead_step(mid).expect("forced on");
        assert_eq!(step.outward, Face::Aft);
        assert_eq!(pieces_of(&r, mid), [PieceKind::Disc, PieceKind::Cap]);
        // Forced on at a coupler end it steps against the coupler.
        set(&mut r, fore, Stepped::On);
        assert!(close(r.bulkhead_step(fore).unwrap().outer_diameter, bore.outer_diameter));
    }

    #[test]
    fn hardware_stands_on_the_chosen_face_beyond_any_cap() {
        let (mut r, tube) = tube_rocket();
        coupler_at(&mut r, tube, 0.2, 0.2);
        let id = r.attach_internal(tube, 0.4 - 0.006, Bulkhead::new(0.006).with_hardware(Hardware::UBolt, Face::Aft).into()).unwrap();
        let pieces = r.bulkhead_pieces(id);
        assert_eq!(pieces.iter().map(|p| p.kind).collect::<Vec<_>>(), [PieceKind::Disc, PieceKind::Cap, PieceKind::UBolt]);
        let (cap, bolt) = (pieces[1], pieces[2]);
        assert!(close(bolt.fore, cap.aft) && bolt.axis_offset == 0.0 && bolt.side == Some(Face::Aft), "on axis, past the cap");
        // On the other face it stands against the disc, fore of it.
        let b = r.bulkhead(id).unwrap().with_hardware(Hardware::Eyebolt, Face::Fore);
        assert!(r.set_internal_kind(id, b.into()));
        let pieces = r.bulkhead_pieces(id);
        assert_eq!(pieces[2].kind, PieceKind::Eyebolt);
        assert!(close(pieces[2].aft, 0.0) && pieces[2].fore < 0.0);
        let rho = 7850.0;
        assert!(pieces[2].mass > rho * PI / 4.0 * 0.003_f64.powi(2) * 0.01, "an eyebolt weighs a few grams of steel");
        // The mass of the part includes it.
        let total: f64 = r.bulkhead_pieces(id).iter().map(|p| p.mass).sum();
        assert!(close(r.component_mass(id).unwrap().mass, total));
    }

    #[test]
    fn hardware_on_a_ring_stands_off_the_axis_in_the_middle_of_its_width() {
        let (mut r, tube) = tube_rocket();
        r.attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.3, motor_mount: true, overhang: 0.0 }).unwrap();
        let ring = r.attach_internal(tube, 0.4, Bulkhead::new(0.006).with_hardware(Hardware::Eyebolt, Face::Fore).into()).unwrap();
        assert!(r.is_ring(ring));
        let pieces = r.bulkhead_pieces(ring);
        let (disc, bolt) = (pieces[0], pieces[1]);
        assert!(close(disc.inner, 0.054) && bolt.kind == PieceKind::Eyebolt);
        assert!(close(bolt.axis_offset, (disc.diameter + 0.054) / 4.0), "{}", bolt.axis_offset);
        assert!(bolt.axis_offset > 0.054 / 2.0 && bolt.axis_offset < disc.diameter / 2.0, "within the ring's width");
        // On a solid disc it is on the axis.
        let solid = r.attach_internal(tube, 0.1, Bulkhead::new(0.006).with_hardware(Hardware::Eyebolt, Face::Fore).into()).unwrap();
        assert_eq!(r.bulkhead_pieces(solid)[1].axis_offset, 0.0);
        // A bolt off the axis adds m a^2 to the long-axis inertia: the ring is heavier in rotation than its disc and bolt on the axis.
        let on_axis: f64 = pieces.iter().map(|p| p.mass * p.diameter * p.diameter / 8.0).sum();
        assert!(r.component_mass(ring).unwrap().i_rot > on_axis);
    }

    #[test]
    fn a_stepped_ring_keeps_its_hole_through_the_cap() {
        let (mut r, tube) = tube_rocket();
        coupler_at(&mut r, tube, 0.1, 0.2);
        let id = r.attach_internal(tube, 0.1, Bulkhead::new(0.006).with_hole(Hole::Custom(0.03)).into()).unwrap();
        let pieces = r.bulkhead_pieces(id);
        assert_eq!(pieces.iter().map(|p| p.kind).collect::<Vec<_>>(), [PieceKind::Disc, PieceKind::Cap]);
        assert!(pieces.iter().all(|p| close(p.inner, 0.03)));
        assert!(pieces[1].mass > 0.0 && pieces[1].mass < pieces[0].mass * 2.0);
    }

    #[test]
    fn the_hole_the_cap_and_the_thickness_are_dimensions_and_a_ring_alone_has_a_hole_handle() {
        use crate::handles::HandleView;
        let (mut r, tube) = tube_rocket();
        r.attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.3, motor_mount: true, overhang: 0.0 }).unwrap();
        let ring = r.attach_internal(tube, 0.4, Bulkhead::new(0.006).into()).unwrap();
        let solid = r.attach_internal(tube, 0.1, Bulkhead::new(0.006).into()).unwrap();
        let has_hole_handle = |r: &Rocket, id| r.handle_specs(id).iter().any(|h| h.dim == Dim::InnerDiameter && h.view == HandleView::Inside);
        assert!(has_hole_handle(&r, ring) && !has_hole_handle(&r, solid));
        // The hole follows the tube until set; set, it is Custom; a hole of nothing is solid.
        assert!((r.dim(ring, Dim::InnerDiameter).unwrap() - 0.054).abs() < 1e-12);
        r.set_dim(ring, Dim::InnerDiameter, 0.03).unwrap();
        assert_eq!(r.bulkhead(ring).unwrap().hole, Hole::Custom(0.03));
        r.set_dim(ring, Dim::InnerDiameter, 0.0).unwrap();
        assert_eq!(r.bulkhead(ring).unwrap().hole, Hole::Solid);
        // The cap is a length of a stepped disc only.
        assert_eq!(r.dim(solid, Dim::Cap), Some(DEFAULT_CAP));
        r.set_dim(solid, Dim::Cap, 0.005).unwrap();
        assert_eq!(r.bulkhead(solid).unwrap().disc.cap, 0.005);
        assert_eq!(r.set_dim(solid, Dim::Cap, 1.0).unwrap().limited, Some("MAXIMUM THICKNESS"));
        let mut off = *r.bulkhead(solid).unwrap();
        off.disc.stepped = Stepped::Off;
        assert!(r.set_internal_kind(solid, off.into()));
        assert!(r.dim(solid, Dim::Cap).is_none() && r.set_dim(solid, Dim::Cap, 0.003).is_none());
        // Keys round-trip, and the dimension is a length.
        assert_eq!(crate::dim_from_key(&crate::dim_key(Dim::Cap)), Some(Dim::Cap));
        assert_eq!(crate::dim_kind(Dim::Cap), crate::Kind::Length);
        // Formulas can drive the thickness of one disc from another.
        r.set_formula(solid, Dim::Thickness, crate::Expr::Ref(crate::FieldRef::new(ring, Dim::Thickness))).unwrap();
        r.set_dim(ring, Dim::Thickness, 0.009).unwrap();
        r.apply_formulas();
        assert!(close(r.dim(solid, Dim::Thickness).unwrap(), 0.009));
    }

    #[test]
    fn scaling_scales_every_length_of_a_bulkhead_and_a_document_round_trips_it() {
        use crate::scale::ScaleScope;
        let (mut r, tube) = tube_rocket();
        let disc = Bulkhead::new(0.006).with_outer(0.05).with_hole(Hole::Custom(0.02)).with_hardware(Hardware::UBolt, Face::Fore);
        let id = r.attach_internal(tube, 0.1, disc.into()).unwrap();
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back.bulkhead(id), Some(&disc), "settings survive the file");
        assert_eq!(back, r);
        let before = r.component_mass(id).unwrap().mass;
        r.scale(1.5, &ScaleScope::Whole, false);
        let b = r.bulkhead(id).unwrap();
        assert!(close(b.disc.thickness, 0.009) && close(b.disc.cap, DEFAULT_CAP * 1.5));
        assert!(b.outer_diameter.is_some_and(|d| close(d, 0.075)) && matches!(b.hole, Hole::Custom(d) if close(d, 0.03)));
        assert_eq!((b.disc.hardware, b.face, b.disc.stepped), (Hardware::UBolt, Face::Fore, Stepped::Auto));
        // Everything scales as a length, so the mass goes as the cube (the wire of a bolt too: it is clamped, so only the disc is exact).
        assert!(r.component_mass(id).unwrap().mass > before);
    }

    #[test]
    fn a_solid_disc_closes_the_ejection_chamber_and_a_ring_does_not() {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: D, tip_radius: 0.0 }).unwrap();
        let upper = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: D }).unwrap();
        let main = r.insert(2, PartKind::BodyTube { length: 0.4, diameter: D }).unwrap();
        let charge = r.attach_internal(upper, 0.5, InternalKind::EjectionCharge { setup: crate::ejection::ChargeSetup { joint: Some(main), ..Default::default() } }).unwrap();
        let start = r.charge(charge).unwrap().compartment.free_length;
        let ring = r.attach_internal(upper, 0.1, Bulkhead::new(0.01).with_hole(Hole::Custom(0.03)).into()).unwrap();
        assert_eq!(r.charge(charge).unwrap().compartment.free_length, start, "a hole leaves the gas a way through");
        let solid = r.attach_internal(upper, 0.1, Bulkhead::new(0.01).with_hole(Hole::Solid).into()).unwrap();
        assert!(r.charge(charge).unwrap().compartment.free_length < start, "a solid disc ends the chamber");
        // The disc a tube passes through (auto hole) is a ring; the same disc where nothing passes is solid.
        r.remove_internal(ring);
        r.remove_internal(solid);
        r.attach_internal(upper, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 }).unwrap();
        r.attach_internal(upper, 0.35, Bulkhead::new(0.01).into()).unwrap();
        assert_eq!(r.charge(charge).unwrap().compartment.free_length, start, "a ring around a tube is open");
        r.attach_internal(upper, 0.1, Bulkhead::new(0.01).into()).unwrap();
        assert!(r.charge(charge).unwrap().compartment.free_length < start, "an auto disc where no tube passes is solid");
    }

    #[test]
    fn a_stepped_discs_cap_and_hardware_are_sourced_under_ids_of_their_own() {
        use crate::sourcing::{bay_closure_id, bay_fitting_id, BayFitting, Choice};
        let (mut r, tube) = tube_rocket();
        coupler_at(&mut r, tube, 0.2, 0.2);
        let disc = Bulkhead::new(0.006).with_hole(Hole::Solid).with_hardware(Hardware::Eyebolt, Face::Aft);
        let id = r.attach_internal(tube, 0.2, disc.into()).unwrap();
        let (cap, bolt) = (bay_closure_id(id, Face::Fore, true), bay_fitting_id(id, BayFitting::Hardware(Face::Aft)));
        assert_eq!(r.bay_closure(cap).map(|p| p.kind), Some(PieceKind::Cap));
        assert_eq!(r.bay_fitting(bolt).len(), 1);
        // The face with no cap or the other face has nothing to source.
        assert!(r.bay_closure(bay_closure_id(id, Face::Aft, true)).is_none());
        assert!(r.bay_fitting(bay_fitting_id(id, BayFitting::Hardware(Face::Fore))).is_empty());
        let choice = Choice::default();
        assert!(r.set_sourcing(cap, Some(choice.clone())) && r.set_sourcing(bolt, Some(choice)));
        // They go with the part.
        r.remove_internal(id);
        assert!(r.sourcing().is_empty(), "{:?}", r.sourcing());
    }
}
