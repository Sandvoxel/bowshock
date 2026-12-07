//! The avionics bay: a coupler that knows it is a bay (see [`Bay`], carried by [`InternalKind::Coupler`](crate::InternalKind)).
//!
//! A bay is one part with typed settings. The switch band it sits in stays an ordinary body tube, and every coupler rule
//! (overhang, joints, recovery, ejection start, vents, snap, scale) keeps working on the coupler. [`Bay::pieces`] is the single
//! list of the solids the settings make (closure discs, rods, hardware): mass, ejection, rendering, templates and sourcing all read it.
//!
//! Geometry matches the bay the parts bin has always built: a [`Closure::Stepped`] end is a plug at the coupler's bore inside the
//! coupler end, flush with it, and a cap at the coupler's outer diameter against the outside of that end; a [`Closure::Flat`] end is
//! one disc at the coupler's bore, flush inside. The caps stand outside the coupler's span: [`InternalKind::extent`](crate::InternalKind::extent)
//! stays the coupler's length, and [`Rocket::bay_span`] gives the outer faces.

use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::handles::Dim;
use crate::internal::InternalKind;
use crate::material::{MaterialId, MaterialKind};
use crate::rocket::{Resolved, Rocket};
use crate::PartId;

/// Thickness of the plug of a new stepped end, metres (a quarter inch).
pub const DEFAULT_PLUG: f64 = 0.00635;
/// Thickness of the cap of a new stepped end, metres (an eighth of an inch).
pub const DEFAULT_CAP: f64 = 0.0032;
/// The smallest bore, metres, whose default bay carries two 1/4-20 rods; a narrower bore gets one #8 rod.
pub const TWO_ROD_BORE: f64 = 0.054;
/// Diameter of a default rod in a bore of [`TWO_ROD_BORE`] or more: 1/4-20 all-thread, metres.
pub const ROD_QUARTER_INCH: f64 = 0.00635;
/// Diameter of the default rod in a narrower bore: #8 all-thread, metres.
pub const ROD_NUMBER_8: f64 = 0.0042;
/// The most rods a bay carries.
pub const MAX_RODS: u8 = 8;
/// Rods stand on a circle of this fraction of the bore radius.
const ROD_CIRCLE: f64 = 0.6;
/// A nut is as thick as this many rod diameters; its flats are [`NUT_FLATS`] diameters across.
const NUT_THICKNESS: f64 = 0.8;
const NUT_FLATS: f64 = 1.8;
/// Hardware wire is this fraction of the bore, limited to [`WIRE_MIN`]..[`WIRE_MAX`] metres.
const WIRE_FRACTION: f64 = 0.08;
const WIRE_MIN: f64 = 0.003;
const WIRE_MAX: f64 = 0.012;
/// Threads stand this many wire diameters past the nut.
const THREAD_PAST: f64 = 2.0;
/// A loop stands this many wire diameters out of the closure, and is this many wide (outside).
const LOOP_HEIGHT: f64 = 6.0;
const LOOP_WIDTH: f64 = 6.0;

/// One end of the bay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BaySide {
    /// The end toward the nose.
    Fore,
    /// The end toward the tail.
    Aft,
}

/// What closes an end of the bay.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Closure {
    /// Nothing: the end behaves like a plain coupler's.
    Open,
    /// One disc at the coupler's bore, flush inside the end.
    Flat {
        /// Thickness along the axis.
        thickness: f64,
    },
    /// A plug at the coupler's bore, flush inside the end, and a cap at the coupler's outer diameter against the outside of the end.
    Stepped {
        /// Thickness of the plug.
        plug: f64,
        /// Thickness of the cap.
        cap: f64,
    },
}

impl Closure {
    /// Whether the end is closed.
    pub fn is_closed(self) -> bool {
        !matches!(self, Closure::Open)
    }

    /// Thickness of the disc inside the coupler (the plug), 0 when open.
    pub fn plug(self) -> f64 {
        match self {
            Closure::Open => 0.0,
            Closure::Flat { thickness } => thickness.max(0.0),
            Closure::Stepped { plug, .. } => plug.max(0.0),
        }
    }

    /// Thickness of the cap outside the coupler end, 0 unless stepped.
    pub fn cap(self) -> f64 {
        match self {
            Closure::Stepped { cap, .. } => cap.max(0.0),
            _ => 0.0,
        }
    }
}

/// What the harness hangs from at an end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Hardware {
    /// Nothing.
    None,
    /// A U-bolt through the closure, its loop outside.
    UBolt,
    /// An eyebolt through the closure, its eye outside.
    Eyebolt,
}

/// Steel all-thread between the closures (or from the one closure to the open end), a nut on each closed end included in the mass.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rods {
    /// How many, evenly spaced around the axis.
    pub count: u8,
    /// Thread diameter.
    pub diameter: f64,
}

/// One end of a bay.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BayEnd {
    /// What closes it.
    pub closure: Closure,
    /// What is bolted to the closure; an open end has nothing to bolt to and makes no piece.
    pub hardware: Hardware,
}

/// The settings of an avionics bay.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bay {
    /// The end toward the nose.
    pub fore: BayEnd,
    /// The end toward the tail.
    pub aft: BayEnd,
    /// Rods off the closures; they make pieces only while at least one end is closed.
    pub rods: Option<Rods>,
    /// What the closure discs are made of (the coupler keeps its own material).
    pub bulkhead_material: MaterialId,
}

/// What a [`BayPiece`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BayPieceKind {
    /// A disc at the coupler's bore, inside the end.
    Plug,
    /// A disc at the coupler's outer diameter, outside the end.
    Cap,
    /// One rod, nuts included.
    Rod,
    /// A U-bolt.
    UBolt,
    /// An eyebolt.
    Eyebolt,
}

/// One solid of a bay. Axial positions are measured from the coupler's fore end, so a cap lies at a negative `fore`, or past the
/// coupler's length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BayPiece {
    /// What it is.
    pub kind: BayPieceKind,
    /// The end it belongs to; `None` for a rod, which spans both.
    pub side: Option<BaySide>,
    /// Fore face, metres from the coupler's fore end (negative: in front of it).
    pub fore: f64,
    /// Aft face, same measure.
    pub aft: f64,
    /// Outer diameter of a disc; thread diameter of a rod; width of a hardware loop.
    pub diameter: f64,
    /// Distance of its axis from the coupler's axis (a rod's circle; 0 for the rest).
    pub axis_offset: f64,
    /// Angle around the axis of a rod's centre, radians (0 for the rest).
    pub angle: f64,
    /// Mass, kg.
    pub mass: f64,
    /// What it is made of.
    pub material: MaterialId,
}

impl BayPiece {
    /// Length along the axis.
    pub fn length(&self) -> f64 {
        self.aft - self.fore
    }
}

fn steel() -> f64 {
    MaterialId::STEEL.density_as(MaterialKind::Bulk, MaterialId::STEEL)
}

/// Mass of one hex nut for thread diameter `d`.
fn nut_mass(d: f64) -> f64 {
    let flats = NUT_FLATS * d;
    steel() * ((3.0_f64.sqrt() / 2.0) * flats * flats - PI / 4.0 * d * d) * NUT_THICKNESS * d
}

/// Mass of steel wire of diameter `d` and length `len`.
fn wire_mass(d: f64, len: f64) -> f64 {
    steel() * PI / 4.0 * d * d * len
}

/// The wire diameter of the hardware in a bore of `bore` metres: [`WIRE_FRACTION`] of it, limited to 3 to 12 mm.
pub fn hardware_wire(bore: f64) -> f64 {
    (WIRE_FRACTION * bore).clamp(WIRE_MIN, WIRE_MAX)
}

/// The diameter of the default rod in a bore of `bore` metres.
pub fn default_rod_diameter(bore: f64) -> f64 {
    if bore >= TWO_ROD_BORE {
        ROD_QUARTER_INCH
    } else {
        ROD_NUMBER_8
    }
}

/// The tube a bay's closures sit in: a coupler's own size, or the shoulder of a nose cone. All metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BayHost {
    /// Length along the axis, from its fore end to its aft end.
    pub length: f64,
    /// Inner diameter: what a closure's plug fills.
    pub bore: f64,
    /// Outer diameter: what a closure's cap fills.
    pub outer_diameter: f64,
}

impl BayHost {
    /// The host of a coupler of resolved size `size`.
    pub fn of(size: &Resolved) -> BayHost {
        BayHost { length: size.length, bore: size.inner_diameter, outer_diameter: size.outer_diameter }
    }
}

impl Bay {
    /// The bay a new coupler of bore `bore` (metres) gets: both ends closed with a stepped closure ([`DEFAULT_PLUG`] plug,
    /// [`DEFAULT_CAP`] cap), a U-bolt on each, birch plywood closures, and rods of all-thread: two 1/4-20 ([`ROD_QUARTER_INCH`]) in a
    /// bore of [`TWO_ROD_BORE`] or more, else one #8 ([`ROD_NUMBER_8`]). This is the bay the parts bin has always built.
    pub fn default_for(bore: f64) -> Bay {
        let end = BayEnd { closure: Closure::Stepped { plug: DEFAULT_PLUG, cap: DEFAULT_CAP }, hardware: Hardware::UBolt };
        Bay {
            fore: end,
            aft: end,
            rods: Some(Rods { count: if bore >= TWO_ROD_BORE { 2 } else { 1 }, diameter: default_rod_diameter(bore) }),
            bulkhead_material: MaterialId::BIRCH_PLYWOOD,
        }
    }

    /// The settings made valid: no negative or non-finite thickness (a closed end keeps at least a plug of 0.5 mm), and rods only
    /// with a count above zero (at most [`MAX_RODS`]) and a diameter above zero. Hardware and rods of an end that is open are kept
    /// but make no [`BayPiece`] until the end closes.
    pub fn sanitized(mut self) -> Bay {
        for end in [&mut self.fore, &mut self.aft] {
            let t = |v: f64| if v.is_finite() { v.max(0.0) } else { 0.0 };
            end.closure = match end.closure {
                Closure::Open => Closure::Open,
                Closure::Flat { thickness } => Closure::Flat { thickness: t(thickness).max(0.0005) },
                Closure::Stepped { plug, cap } => Closure::Stepped { plug: t(plug).max(0.0005), cap: t(cap) },
            };
        }
        self.rods = self.rods.filter(|r| r.count > 0 && r.diameter.is_finite() && r.diameter > 0.0).map(|r| Rods { count: r.count.min(MAX_RODS), ..r });
        self
    }

    /// The end `side`.
    pub fn end(&self, side: BaySide) -> &BayEnd {
        match side {
            BaySide::Fore => &self.fore,
            BaySide::Aft => &self.aft,
        }
    }

    /// The end `side`, mutably.
    pub fn end_mut(&mut self, side: BaySide) -> &mut BayEnd {
        match side {
            BaySide::Fore => &mut self.fore,
            BaySide::Aft => &mut self.aft,
        }
    }

    /// The outer faces of the bay, metres from the coupler's fore end for a coupler `length` long: the fore cap's outer face
    /// (negative) and the aft cap's. An end without a cap (open or flat) is at the coupler's end.
    pub fn outer_span(&self, length: f64) -> (f64, f64) {
        (-self.fore.closure.cap(), length + self.aft.closure.cap())
    }

    /// Every solid of the bay in `host`, fore to aft: per closed end the plug, cap and hardware, then the rods. Positions are
    /// measured from the host's fore end. The one list mass, rendering, templates and sourcing read. An open end makes no piece;
    /// rods need at least one closed end and run from it (or between the two) to the host's end where the other end is open,
    /// with a nut on each closed end only.
    pub fn pieces(&self, host: BayHost) -> Vec<BayPiece> {
        let bay = self.clone().sanitized();
        let (length, od, bore) = (host.length, host.outer_diameter, host.bore);
        let rho = self.bulkhead_material.density_as(MaterialKind::Bulk, MaterialId::BIRCH_PLYWOOD);
        let disc = |d: f64, t: f64| rho * PI / 4.0 * d * d * t;
        let mut out = Vec::new();
        let (face_fore, face_aft) = bay.outer_span(length);
        for side in [BaySide::Fore, BaySide::Aft] {
            let end = bay.end(side);
            let (plug, cap) = (end.closure.plug(), end.closure.cap());
            if !end.closure.is_closed() {
                continue;
            }
            let fore_side = side == BaySide::Fore;
            // The plug's span: flush inside the end.
            let (pf, pa) = if fore_side { (0.0, plug) } else { (length - plug, length) };
            out.push(BayPiece {
                kind: BayPieceKind::Plug,
                side: Some(side),
                fore: pf,
                aft: pa,
                diameter: bore,
                axis_offset: 0.0,
                angle: 0.0,
                mass: disc(bore, plug),
                material: bay.bulkhead_material,
            });
            if cap > 0.0 {
                let (cf, ca) = if fore_side { (-cap, 0.0) } else { (length, length + cap) };
                out.push(BayPiece {
                    kind: BayPieceKind::Cap,
                    side: Some(side),
                    fore: cf,
                    aft: ca,
                    diameter: od,
                    axis_offset: 0.0,
                    angle: 0.0,
                    mass: disc(od, cap),
                    material: bay.bulkhead_material,
                });
            }
            if end.hardware != Hardware::None {
                let wire = hardware_wire(bore);
                let through = plug + cap + THREAD_PAST * wire;
                let stand = LOOP_HEIGHT * wire;
                let (mass, kind) = match end.hardware {
                    Hardware::UBolt => {
                        // Two legs through the closure and a half-round loop between them, a nut on each leg.
                        let arc = PI * (LOOP_WIDTH - 1.0) * wire / 2.0;
                        let straight = 2.0 * (stand - (LOOP_WIDTH - 1.0) * wire / 2.0).max(0.0);
                        (wire_mass(wire, arc + straight + 2.0 * through) + 2.0 * nut_mass(wire), BayPieceKind::UBolt)
                    }
                    _ => {
                        // A shaft through the closure and a round eye, a nut on the shaft.
                        let eye = PI * (LOOP_WIDTH - 1.0) * wire;
                        (wire_mass(wire, eye + through) + nut_mass(wire), BayPieceKind::Eyebolt)
                    }
                };
                let (hf, ha) = if fore_side { (face_fore - stand, face_fore) } else { (face_aft, face_aft + stand) };
                out.push(BayPiece {
                    kind,
                    side: Some(side),
                    fore: hf,
                    aft: ha,
                    diameter: LOOP_WIDTH * wire,
                    axis_offset: 0.0,
                    angle: 0.0,
                    mass,
                    material: MaterialId::STEEL,
                });
            }
        }
        if let Some(rods) = bay.rods.filter(|_| bay.fore.closure.is_closed() || bay.aft.closure.is_closed()) {
            // Each rod runs between the outer faces (the host's end where an end is open) and stands a nut's thickness out of every closed one.
            let nut = NUT_THICKNESS * rods.diameter;
            let nuts = u8::from(bay.fore.closure.is_closed()) + u8::from(bay.aft.closure.is_closed());
            let rf = face_fore - if bay.fore.closure.is_closed() { nut } else { 0.0 };
            let ra = face_aft + if bay.aft.closure.is_closed() { nut } else { 0.0 };
            let mass = wire_mass(rods.diameter, ra - rf) + f64::from(nuts) * nut_mass(rods.diameter);
            for i in 0..rods.count {
                out.push(BayPiece {
                    kind: BayPieceKind::Rod,
                    side: None,
                    fore: rf,
                    aft: ra,
                    diameter: rods.diameter,
                    axis_offset: ROD_CIRCLE * bore / 2.0,
                    angle: 2.0 * PI * f64::from(i) / f64::from(rods.count),
                    mass,
                    material: MaterialId::STEEL,
                });
            }
        }
        out
    }
}

/// How far the closure at an end sticks out of the coupler's end (the cap), for a coupler of kind `kind`.
fn cap_out(kind: &InternalKind, side: BaySide) -> f64 {
    match kind {
        InternalKind::Coupler { bay: Some(bay), .. } => bay.end(side).closure.cap(),
        _ => 0.0,
    }
}

impl InternalKind {
    /// The bay settings of a coupler that is an avionics bay.
    pub fn bay(&self) -> Option<&Bay> {
        match self {
            InternalKind::Coupler { bay, .. } => bay.as_deref(),
            _ => None,
        }
    }

    /// How far the bay's closure at `side` stands outside the coupler's end (0 for a plain coupler, an open or flat end).
    pub fn bay_cap(&self, side: BaySide) -> f64 {
        cap_out(self, side)
    }
}

impl Rocket {
    /// The bay settings of coupler `id`; `None` if it is not a bay coupler.
    pub fn bay(&self, id: PartId) -> Option<&Bay> {
        self.internal(id)?.kind.bay()
    }

    /// The bay coupler placed in axial part `parent` (the first one; a switch band, or any tube or cone), if it has one.
    pub fn bay_in(&self, parent: PartId) -> Option<PartId> {
        self.internals.iter().find(|p| p.parent == parent && p.kind.bay().is_some()).map(|p| p.id)
    }

    /// Every solid of the bay coupler `id` (see [`Bay::pieces`]); empty if `id` is not a bay.
    pub fn bay_pieces(&self, id: PartId) -> Vec<BayPiece> {
        match (self.bay(id), self.resolved(id)) {
            (Some(bay), Some(size)) => bay.pieces(BayHost::of(&size)),
            _ => Vec::new(),
        }
    }

    /// The short switch band coupler `id` sits in: its parent when that is a body tube no longer than it is wide. `None` for a
    /// coupler in a longer tube or a nose cone's shoulder.
    pub fn bay_band(&self, id: PartId) -> Option<PartId> {
        let parent = self.internal(id)?.parent;
        let part = self.part(parent)?;
        matches!(part.kind, crate::geometry::PartKind::BodyTube { length, diameter } if length <= diameter).then_some(parent)
    }

    /// The stations of the bay's outer faces: the fore cap's outer face and the aft cap's. `None` if `id` is not a bay coupler.
    pub fn bay_span(&self, id: PartId) -> Option<(f64, f64)> {
        let bay = self.bay(id)?;
        let (fore, aft) = self.part_span(id)?;
        let (a, b) = bay.outer_span(aft - fore);
        Some((fore + a, fore + b))
    }

    /// Makes coupler `id` an avionics bay with `bay` (sanitized, see [`Bay::sanitized`]), or changes its settings. Returns whether
    /// `id` is a coupler.
    pub fn set_bay(&mut self, id: PartId, bay: Bay) -> bool {
        let Some(InternalKind::Coupler { outer_diameter, thickness, length, .. }) = self.internal(id).map(|p| p.kind.clone()) else { return false };
        self.set_internal_kind(id, InternalKind::Coupler { outer_diameter, thickness, length, bay: Some(Box::new(bay.sanitized())) })
    }

    /// Turns bay coupler `id` back into a plain coupler. Returns whether it was a bay.
    pub fn clear_bay(&mut self, id: PartId) -> bool {
        let Some(InternalKind::Coupler { outer_diameter, thickness, length, bay: Some(_) }) = self.internal(id).map(|p| p.kind.clone()) else { return false };
        self.set_internal_kind(id, InternalKind::Coupler { outer_diameter, thickness, length, bay: None })
    }

    /// How far bay coupler `id` reaches out of the front of its parent band (negative: starts inside it), and out of the back.
    pub fn bay_reach(&self, id: PartId) -> Option<(f64, f64)> {
        let p = self.internal(id).filter(|p| p.kind.bay().is_some())?;
        let band = self.part(p.parent)?.kind.length();
        Some((-p.offset, p.offset + p.kind.extent() - band))
    }

    /// Sets how far bay coupler `id` reaches out of the front (`fore`) or back of its band, moving its offset and length so the
    /// other end stays put. Limited as a coupler's offset and length are. Returns whether it was applied.
    pub(crate) fn set_bay_reach(&mut self, id: PartId, side: BaySide, reach: f64) -> bool {
        let Some((fore, aft)) = self.bay_reach(id) else { return false };
        let Some(p) = self.internal(id) else { return false };
        let (parent, offset, length) = (p.parent, p.offset, p.kind.extent());
        let (offset, length) = match side {
            BaySide::Fore => (-reach, length + (reach - fore)),
            BaySide::Aft => (offset, length + (reach - aft)),
        };
        let mut kind = p.kind.clone();
        if let InternalKind::Coupler { length: l, .. } = &mut kind {
            *l = length;
        }
        // Written directly: `set_internal_kind` would keep a centred coupler centred and undo the offset.
        let offset = self.internal_offset(parent, offset, &kind).unwrap_or(0.0);
        let Some(part) = self.internals.iter_mut().find(|q| q.id == id) else { return false };
        (part.kind, part.offset) = (kind, offset);
        self.prune_configs();
        true
    }
}

/// Whether `dim` is one of the bay's own.
fn bay_dim_side(dim: Dim) -> Option<BaySide> {
    match dim {
        Dim::BayReachFore | Dim::BayForeThickness | Dim::BayForeCap => Some(BaySide::Fore),
        Dim::BayReachAft | Dim::BayAftThickness | Dim::BayAftCap => Some(BaySide::Aft),
        _ => None,
    }
}

impl Rocket {
    /// The value of bay dimension `dim` on coupler `id`; `None` if `id` is not a bay or the dimension is absent from its setup
    /// (a thickness of an open end, the cap of an end that is not stepped).
    pub(crate) fn bay_dim(&self, id: PartId, dim: Dim) -> Option<f64> {
        let bay = self.bay(id)?;
        let (fore, aft) = self.bay_reach(id)?;
        let end = |side| bay.end(side).closure;
        match dim {
            Dim::BayReachFore => Some(fore),
            Dim::BayReachAft => Some(aft),
            Dim::BayForeThickness | Dim::BayAftThickness => {
                let closure = end(bay_dim_side(dim)?);
                closure.is_closed().then(|| closure.plug())
            }
            Dim::BayForeCap | Dim::BayAftCap => match end(bay_dim_side(dim)?) {
                Closure::Stepped { cap, .. } => Some(cap),
                _ => None,
            },
            Dim::BayRods => Some(bay.rods.map_or(0.0, |r| f64::from(r.count))),
            Dim::BayRodDiameter => Some(bay.rods.map_or_else(|| default_rod_diameter(self.resolved(id).map_or(0.0, |s| s.inner_diameter)), |r| r.diameter)),
            _ => None,
        }
    }

    /// `(min, max, reason at min, reason at max)` of bay dimension `dim` on coupler `id`.
    pub(crate) fn bay_dim_limits(&self, id: PartId, dim: Dim) -> Option<(f64, f64, &'static str, &'static str)> {
        let p = self.internal(id)?;
        let extent = p.kind.extent();
        Some(match dim {
            Dim::BayReachFore | Dim::BayReachAft => {
                let (fore, aft) = self.bay_reach(id)?;
                // The rest of the coupler (what is not this reach) keeps a tenth of the part inside its band, and the part stays short enough.
                let rest = (extent - if dim == Dim::BayReachFore { fore } else { aft }).max(0.0);
                (0.0, (9.0 * rest).min(3.0 - rest).max(0.0), "NO REACH", "MAXIMUM REACH")
            }
            Dim::BayForeThickness | Dim::BayAftThickness => (0.0005, 0.05, "MINIMUM THICKNESS", "MAXIMUM THICKNESS"),
            Dim::BayForeCap | Dim::BayAftCap => (0.0, 0.05, "NO CAP", "MAXIMUM THICKNESS"),
            Dim::BayRods => (0.0, f64::from(MAX_RODS), "NO RODS", "MAXIMUM RODS"),
            Dim::BayRodDiameter => (0.002, (self.resolved(id)?.inner_diameter / 4.0).clamp(0.002, 0.02), "MINIMUM DIAMETER", "MAXIMUM DIAMETER"),
            _ => return None,
        })
    }

    /// Sets bay dimension `dim` of coupler `id` to `value` (already limited): the reaches move the coupler's offset and length so the
    /// other end stays put; the thicknesses and the rods change the [`Bay`]. Returns whether it was applied.
    pub(crate) fn set_bay_dim(&mut self, id: PartId, dim: Dim, value: f64) -> bool {
        let Some(mut bay) = self.bay(id).cloned() else { return false };
        match dim {
            Dim::BayReachFore => return self.set_bay_reach(id, BaySide::Fore, value),
            Dim::BayReachAft => return self.set_bay_reach(id, BaySide::Aft, value),
            Dim::BayForeThickness | Dim::BayAftThickness | Dim::BayForeCap | Dim::BayAftCap => {
                let Some(side) = bay_dim_side(dim) else { return false };
                let cap = matches!(dim, Dim::BayForeCap | Dim::BayAftCap);
                let end = bay.end_mut(side);
                end.closure = match (end.closure, cap) {
                    (Closure::Flat { .. }, false) => Closure::Flat { thickness: value },
                    (Closure::Stepped { cap, .. }, false) => Closure::Stepped { plug: value, cap },
                    (Closure::Stepped { plug, .. }, true) => Closure::Stepped { plug, cap: value },
                    _ => return false,
                };
            }
            Dim::BayRods => {
                let count = value.round().clamp(0.0, f64::from(MAX_RODS)) as u8;
                let diameter = bay.rods.map_or_else(|| default_rod_diameter(self.resolved(id).map_or(0.0, |s| s.inner_diameter)), |r| r.diameter);
                bay.rods = (count > 0).then_some(Rods { count, diameter });
            }
            Dim::BayRodDiameter => {
                let count = bay.rods.map_or(1, |r| r.count);
                bay.rods = Some(Rods { count, diameter: value });
            }
            _ => return false,
        }
        self.set_bay(id, bay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::{Expr, FieldRef};
    use crate::geometry::{NoseShape, PartKind};
    use crate::mass::MassProps;
    use crate::scale::ScaleScope;

    const BAND: f64 = 0.0254;
    const D: f64 = 0.0762;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * b.abs().max(1e-9)
    }

    fn plain(length: f64) -> InternalKind {
        InternalKind::Coupler { outer_diameter: None, thickness: 0.0016, length, bay: None }
    }

    /// Nose, upper tube, a one-inch switch band and a lower tube; returns the band and `kind` placed through it, reaching one body
    /// diameter each side (the way the parts bin makes a bay).
    fn rocket_with(kind: impl FnOnce(f64) -> InternalKind) -> (Rocket, PartId, PartId) {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: D, tip_radius: 0.0 }).unwrap();
        r.insert(1, PartKind::BodyTube { length: 0.4, diameter: D }).unwrap();
        let band = r.insert(2, PartKind::BodyTube { length: BAND, diameter: D }).unwrap();
        r.insert(3, PartKind::BodyTube { length: 0.4, diameter: D }).unwrap();
        let bore = r.inner_diameter_at(band, 0.0).unwrap() - 2.0 * 0.0016;
        let coupler = r.attach_internal(band, 0.0, kind(bore)).unwrap();
        r.move_internal(coupler, band, -D).unwrap();
        (r, band, coupler)
    }

    fn bay_rocket() -> (Rocket, PartId, PartId) {
        rocket_with(|bore| InternalKind::Coupler { outer_diameter: None, thickness: 0.0016, length: BAND + 2.0 * D, bay: Some(Box::new(Bay::default_for(bore))) })
    }

    #[test]
    fn defaults_follow_the_bin_bay() {
        let bay = Bay::default_for(0.0746);
        let end = BayEnd { closure: Closure::Stepped { plug: 0.00635, cap: 0.0032 }, hardware: Hardware::UBolt };
        assert_eq!((bay.fore, bay.aft), (end, end));
        assert_eq!(bay.rods, Some(Rods { count: 2, diameter: 0.00635 }));
        assert_eq!(bay.bulkhead_material, MaterialId::BIRCH_PLYWOOD);
        // A narrow bore gets one #8 rod.
        assert_eq!(Bay::default_for(0.04).rods, Some(Rods { count: 1, diameter: 0.0042 }));
        assert_eq!(Bay::default_for(TWO_ROD_BORE).rods.unwrap().count, 2);
    }

    #[test]
    fn pieces_list_every_solid_once() {
        let (r, _, bay) = bay_rocket();
        let len = BAND + 2.0 * D;
        let pieces = r.bay_pieces(bay);
        let kinds: Vec<BayPieceKind> = pieces.iter().map(|p| p.kind).collect();
        use BayPieceKind::{Cap, Plug, Rod, UBolt};
        assert_eq!(kinds, [Plug, Cap, UBolt, Plug, Cap, UBolt, Rod, Rod]);
        let size = r.resolved(bay).unwrap();
        // Fore: the plug inside the end at the bore, the cap outside it at the outer diameter.
        assert!(close(pieces[0].aft - pieces[0].fore, 0.00635) && pieces[0].fore == 0.0 && close(pieces[0].diameter, size.inner_diameter));
        assert!(close(pieces[1].fore, -0.0032) && pieces[1].aft == 0.0 && close(pieces[1].diameter, size.outer_diameter));
        // Aft.
        assert!(close(pieces[3].fore, len - 0.00635) && close(pieces[3].aft, len));
        assert!(close(pieces[4].fore, len) && close(pieces[4].aft, len + 0.0032));
        // Hardware stands outside the caps; rods run past both outer faces.
        assert!(pieces[2].aft <= pieces[1].fore + 1e-12 && pieces[5].fore >= pieces[4].aft - 1e-12);
        assert!(pieces[6].fore < pieces[1].fore && pieces[6].aft > pieces[4].aft);
        assert!(pieces.iter().all(|p| p.mass > 0.0 && p.length() > 0.0));
        assert!(close(pieces[6].angle, 0.0) && close(pieces[7].angle, PI));
        // The outer faces.
        let (fore, aft) = r.bay_span(bay).unwrap();
        let (c_fore, c_aft) = r.part_span(bay).unwrap();
        assert!(close(fore, c_fore - 0.0032) && close(aft, c_aft + 0.0032));
        // A coupler that is no bay has none of this.
        let (r2, _, plain_id) = rocket_with(|_| plain(0.2));
        assert!(r2.bay_pieces(plain_id).is_empty() && r2.bay_span(plain_id).is_none() && r2.bay(plain_id).is_none());
    }

    #[test]
    fn an_open_end_makes_no_pieces_and_the_rods_run_to_the_coupler_end() {
        let (mut r, _, bay) = bay_rocket();
        let mut b = r.bay(bay).unwrap().clone();
        b.aft.closure = Closure::Open;
        assert!(r.set_bay(bay, b.clone()));
        let kinds: Vec<BayPieceKind> = r.bay_pieces(bay).iter().map(|p| p.kind).collect();
        assert_eq!(kinds, [BayPieceKind::Plug, BayPieceKind::Cap, BayPieceKind::UBolt, BayPieceKind::Rod, BayPieceKind::Rod], "nothing aft but the rods");
        let len = BAND + 2.0 * D;
        let rod = r.bay_pieces(bay)[3];
        assert!(close(rod.aft, len) && rod.fore < -0.0032, "off the fore closure to the open end's coupler face");
        // The choices survive: close the end again and they are back.
        b.aft.closure = Closure::Flat { thickness: 0.006 };
        assert!(r.set_bay(bay, b));
        assert_eq!(r.bay_pieces(bay).len(), 7);
        let (_, aft) = r.bay_span(bay).unwrap();
        assert!(close(aft, r.part_span(bay).unwrap().1), "a flat end sits inside the coupler");
    }

    #[test]
    fn a_bay_round_trips_through_the_file_and_a_plain_coupler_writes_nothing_new() {
        let (mut r, _, bay) = bay_rocket();
        let mut b = r.bay(bay).unwrap().clone();
        b.fore.hardware = Hardware::Eyebolt;
        b.aft.closure = Closure::Flat { thickness: 0.009 };
        b.rods = Some(Rods { count: 3, diameter: 0.005 });
        b.bulkhead_material = MaterialId::AIRCRAFT_PLYWOOD;
        assert!(r.set_bay(bay, b.clone()));
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back.bay(bay), Some(&b));
        assert_eq!(back, r);

        // A plain coupler has no `bay` key, and a coupler written before the field existed reads as plain.
        let json = serde_json::to_value(plain(0.1)).unwrap();
        assert!(json["Coupler"].get("bay").is_none(), "{json}");
        let old = serde_json::json!({"Coupler": {"outer_diameter": null, "thickness": 0.002, "length": 0.1}});
        assert_eq!(serde_json::from_value::<InternalKind>(old).unwrap(), InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None });
        let (plain_rocket, _, id) = rocket_with(|_| plain(0.2));
        assert_eq!(Rocket::from_bytes(&plain_rocket.to_bytes()).unwrap().bay(id), None);
    }

    #[test]
    fn a_default_bay_weighs_the_coupler_two_stepped_bulkheads_rods_and_hardware() {
        // The bay in a 0.3 m tube: coupler 0.1 .. 0.3 from its fore face.
        let build = |bay: Option<Bay>| {
            let mut r = Rocket::default();
            r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: D, tip_radius: 0.0 }).unwrap();
            let tube = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: D }).unwrap();
            let bore = r.inner_diameter_at(tube, 0.1).unwrap() - 2.0 * 0.0016;
            let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.0016, length: 0.2, bay: bay.map(|_| Box::new(Bay::default_for(bore))) };
            let id = r.attach_internal(tube, 0.1, kind).unwrap();
            r.move_internal(id, tube, 0.1).unwrap();
            (r, tube, id)
        };
        let (with, _, bay) = build(Some(Bay::default_for(0.07)));
        let (mut without, tube, coupler) = build(None);
        let size = without.resolved(coupler).unwrap();
        // The bin's bay: plug at the bore and cap at the outer diameter, at each end of the coupler (offsets in the tube).
        let (plug, cap, c_fore, c_aft) = (0.00635, 0.0032, 0.1, 0.3);
        let mut parts = vec![without.component_mass(coupler).unwrap()];
        for (offset, thickness, diameter) in [(c_fore, plug, size.inner_diameter), (c_fore - cap, cap, size.outer_diameter), (c_aft - plug, plug, size.inner_diameter), (c_aft, cap, size.outer_diameter)] {
            let id = without.attach_internal(tube, offset, InternalKind::Bulkhead { diameter: Some(diameter), thickness }).unwrap();
            parts.push(without.component_mass(id).unwrap());
        }
        // Rods and hardware by hand: steel all-thread between the outer faces plus a nut thickness each side, two nuts each; U-bolts.
        let rho = 7850.0;
        let station = with.part_station(bay).unwrap();
        let pieces = with.bay_pieces(bay);
        let rods: Vec<&BayPiece> = pieces.iter().filter(|p| p.kind == BayPieceKind::Rod).collect();
        assert_eq!(rods.len(), 2);
        let d: f64 = 0.00635;
        let length = (0.2 + 2.0 * cap) + 2.0 * 0.8 * d;
        let nut = rho * ((3.0_f64.sqrt() / 2.0) * (1.8 * d).powi(2) - PI / 4.0 * d * d) * 0.8 * d;
        for rod in &rods {
            assert!(close(rod.mass, rho * PI / 4.0 * d * d * length + 2.0 * nut), "{}", rod.mass);
        }
        for p in pieces.iter().filter(|p| matches!(p.kind, BayPieceKind::Rod | BayPieceKind::UBolt)) {
            parts.push(MassProps::point(p.mass, station + (p.fore + p.aft) / 2.0));
        }
        let want = MassProps::combine(parts.iter().copied().map(|m| m.shifted(0.0)));
        let got = with.component_mass(bay).unwrap();
        assert!(close(got.mass, want.mass), "{} vs {}", got.mass, want.mass);
        assert!((got.cg - want.cg).abs() < 1e-9, "{} vs {}", got.cg, want.cg);
        // The pieces are heavier than the bare coupler and every one is counted.
        assert!(got.mass > parts[0].mass + pieces.iter().map(|p| p.mass).sum::<f64>() * 0.99);
        let hardware = pieces.iter().filter(|p| p.kind == BayPieceKind::UBolt).count();
        assert_eq!(hardware, 2);
    }

    #[test]
    fn reaches_are_read_from_the_offset_and_length_and_move_them() {
        let (mut r, band, bay) = bay_rocket();
        assert!(close(r.dim(bay, Dim::BayReachFore).unwrap(), D) && close(r.dim(bay, Dim::BayReachAft).unwrap(), D));
        let (fore, aft) = r.part_span(bay).unwrap();
        // Fore: the offset follows, the aft end stays.
        let e = r.set_dim(bay, Dim::BayReachFore, 0.05).unwrap();
        assert!(e.limited.is_none());
        let p = r.internal(bay).unwrap();
        assert!(close(p.offset, -0.05) && close(p.kind.extent(), BAND + 0.05 + D));
        assert!(close(r.part_span(bay).unwrap().1, aft) && close(r.part_span(bay).unwrap().0, fore + (D - 0.05)));
        // Aft: the fore end stays.
        let fore = r.part_span(bay).unwrap().0;
        r.set_dim(bay, Dim::BayReachAft, 0.1).unwrap();
        assert!(close(r.part_span(bay).unwrap().0, fore) && close(r.dim(bay, Dim::BayReachAft).unwrap(), 0.1));
        assert!(close(r.dim(bay, Dim::Length).unwrap(), BAND + 0.05 + 0.1));
        // A negative reach is limited to none, with the reason.
        let e = r.set_dim(bay, Dim::BayReachFore, -0.01).unwrap();
        assert_eq!((e.applied, e.limited), (0.0, Some("NO REACH")));
        assert!(close(r.internal(bay).unwrap().offset, 0.0));
        assert!(r.dim(band, Dim::Length).is_some());
    }

    #[test]
    fn thicknesses_and_rods_are_dimensions_and_formulas_can_drive_them() {
        let (mut r, _, bay) = bay_rocket();
        assert!(close(r.dim(bay, Dim::BayForeThickness).unwrap(), 0.00635) && close(r.dim(bay, Dim::BayAftCap).unwrap(), 0.0032));
        assert_eq!(r.dim(bay, Dim::BayRods), Some(2.0));
        assert!(close(r.dim(bay, Dim::BayRodDiameter).unwrap(), 0.00635));
        r.set_dim(bay, Dim::BayForeThickness, 0.01).unwrap();
        r.set_dim(bay, Dim::BayAftCap, 0.005).unwrap();
        r.set_dim(bay, Dim::BayRods, 3.4).unwrap();
        r.set_dim(bay, Dim::BayRodDiameter, 0.005).unwrap();
        let b = r.bay(bay).unwrap();
        assert_eq!(b.fore.closure, Closure::Stepped { plug: 0.01, cap: 0.0032 });
        assert_eq!(b.aft.closure, Closure::Stepped { plug: 0.00635, cap: 0.005 });
        assert_eq!(b.rods, Some(Rods { count: 3, diameter: 0.005 }));
        assert_eq!(r.set_dim(bay, Dim::BayRods, 99.0).unwrap().applied, f64::from(MAX_RODS));
        r.set_dim(bay, Dim::BayRods, 0.0).unwrap();
        assert_eq!(r.bay(bay).unwrap().rods, None);
        assert_eq!(r.dim(bay, Dim::BayRods), Some(0.0));
        // The aft closure follows the fore one by formula.
        r.set_formula(bay, Dim::BayAftThickness, Expr::Ref(FieldRef::new(bay, Dim::BayForeThickness))).unwrap();
        r.set_dim(bay, Dim::BayForeThickness, 0.012).unwrap();
        r.apply_formulas();
        assert!(close(r.dim(bay, Dim::BayAftThickness).unwrap(), 0.012));
        // A cap or thickness that the end has not is absent; so is everything on a plain coupler.
        let mut b = r.bay(bay).unwrap().clone();
        b.fore.closure = Closure::Flat { thickness: 0.006 };
        b.aft.closure = Closure::Open;
        r.set_bay(bay, b);
        assert_eq!((r.dim(bay, Dim::BayForeCap), r.dim(bay, Dim::BayAftThickness)), (None, None));
        assert!(r.set_dim(bay, Dim::BayAftCap, 0.003).is_none());
        let (r2, _, c) = rocket_with(|_| plain(0.2));
        assert!(r2.dim(c, Dim::BayReachFore).is_none() && r2.dim(c, Dim::BayRods).is_none());
        // Keys round-trip and the kinds are right.
        for dim in [Dim::BayReachFore, Dim::BayReachAft, Dim::BayForeThickness, Dim::BayAftThickness, Dim::BayForeCap, Dim::BayAftCap, Dim::BayRods, Dim::BayRodDiameter] {
            assert_eq!(crate::dim_from_key(&crate::dim_key(dim)), Some(dim));
            assert!(dim.is_bay());
        }
        assert_eq!(crate::dim_kind(Dim::BayRods), crate::Kind::Scalar);
        assert_eq!(crate::dim_kind(Dim::BayRodDiameter), crate::Kind::Length);
    }

    #[test]
    fn a_bay_is_an_avionics_bay_before_any_electronics() {
        let (r, band, _) = bay_rocket();
        assert!(r.avionics_bays()[r.index_of(band).unwrap()]);
        let (r, band, _) = rocket_with(|_| plain(BAND + 2.0 * D));
        assert!(!r.avionics_bays()[r.index_of(band).unwrap()]);
    }

    #[test]
    fn scaling_scales_the_bay_with_the_lengths() {
        let (mut r, _, bay) = bay_rocket();
        let before = r.component_mass(bay).unwrap().mass;
        r.scale(1.5, &ScaleScope::Whole, false);
        let b = r.bay(bay).unwrap();
        assert!(matches!(b.fore.closure, Closure::Stepped { plug, cap } if close(plug, 0.00635 * 1.5) && close(cap, 0.0032 * 1.5)));
        assert!(close(b.rods.unwrap().diameter, 0.00635 * 1.5) && b.rods.unwrap().count == 2);
        assert_eq!((b.fore.hardware, b.aft.hardware), (Hardware::UBolt, Hardware::UBolt));
        // Everything scales as a length, so the mass goes as the cube.
        assert!(close(r.component_mass(bay).unwrap().mass, before * 1.5_f64.powi(3)));
    }

    #[test]
    fn set_bay_needs_a_coupler_and_clear_bay_makes_it_plain() {
        let (mut r, band, bay) = bay_rocket();
        assert!(!r.set_bay(band, Bay::default_for(0.07)), "a tube is no coupler");
        assert_eq!(r.bay_in(band), Some(bay));
        assert!(r.clear_bay(bay) && r.bay(bay).is_none() && !r.clear_bay(bay));
        assert_eq!(r.bay_in(band), None);
        assert!(r.set_bay(bay, Bay::default_for(0.07)) && r.bay(bay).is_some());
        // Bad numbers are made valid.
        let mut b = Bay::default_for(0.07);
        b.fore.closure = Closure::Flat { thickness: f64::NAN };
        b.rods = Some(Rods { count: 200, diameter: 0.005 });
        assert!(r.set_bay(bay, b));
        let b = r.bay(bay).unwrap();
        assert!(matches!(b.fore.closure, Closure::Flat { thickness } if thickness >= 0.0005));
        assert_eq!(b.rods.unwrap().count, MAX_RODS);
    }

    #[test]
    fn every_end_combination_is_valid() {
        let len = BAND + 2.0 * D;
        let (mut r, _, bay) = bay_rocket();
        let full = r.bay(bay).unwrap().clone();
        let bare = {
            let mut r2 = r.clone();
            r2.clear_bay(bay);
            r2.component_mass(bay).unwrap().mass
        };
        let open = BayEnd { closure: Closure::Open, hardware: Hardware::UBolt };
        for (fore_open, aft_open) in [(true, false), (false, true), (true, true)] {
            let mut b = full.clone();
            if fore_open {
                b.fore = open;
            }
            if aft_open {
                b.aft = open;
            }
            assert!(r.set_bay(bay, b));
            let pieces = r.bay_pieces(bay);
            let closed = usize::from(!fore_open) + usize::from(!aft_open);
            // Plug, cap and hardware per closed end; the rods only with a closed end to hang off.
            let rods = if closed == 0 { 0 } else { 2 };
            assert_eq!(pieces.len(), 3 * closed + rods, "{fore_open} {aft_open}");
            assert!(pieces.iter().all(|p| p.side.is_none() || p.side == Some(if fore_open { BaySide::Aft } else { BaySide::Fore }) || closed == 2));
            for rod in pieces.iter().filter(|p| p.kind == BayPieceKind::Rod) {
                // From the closed face (plus its nut) to the open end's coupler face.
                if fore_open {
                    assert!(close(rod.fore, 0.0) && rod.aft > len + 0.0032);
                } else if aft_open {
                    assert!(rod.fore < -0.0032 && close(rod.aft, len));
                }
            }
            let (fore, aft) = r.bay_span(bay).unwrap();
            let (c_fore, c_aft) = r.part_span(bay).unwrap();
            assert!(close(fore, c_fore - if fore_open { 0.0 } else { 0.0032 }) && close(aft, c_aft + if aft_open { 0.0 } else { 0.0032 }));
            assert!(r.component_mass(bay).unwrap().mass >= bare - 1e-12);
            assert_eq!(r.component_mass(bay).unwrap().mass > bare, closed > 0);
        }
        // A rod weighs a nut at each closed end only.
        let mut b = full.clone();
        b.aft = open;
        r.set_bay(bay, b);
        let one = r.bay_pieces(bay).iter().find(|p| p.kind == BayPieceKind::Rod).unwrap().mass;
        r.set_bay(bay, full);
        let two = r.bay_pieces(bay).iter().find(|p| p.kind == BayPieceKind::Rod).unwrap().mass;
        assert!(two > one);
    }

    #[test]
    fn a_bay_coupler_at_the_nose_joint_works_with_an_open_fore_end() {
        let mut r = Rocket::default();
        let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: D, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: D }).unwrap();
        r.insert(2, PartKind::BodyTube { length: 0.5, diameter: D }).unwrap();
        let bore = r.inner_diameter_at(tube, 0.1).unwrap() - 2.0 * 0.0016;
        let mut bay = Bay::default_for(bore);
        bay.fore = BayEnd { closure: Closure::Open, hardware: Hardware::None };
        let plain_id = r.attach_internal(tube, 0.0, plain(0.2)).unwrap();
        let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.0016, length: 0.2, bay: Some(Box::new(bay)) };
        let id = r.attach_internal(tube, 0.0, kind).unwrap();
        for c in [plain_id, id] {
            // Straddling the nose joint: 0.05 in the tube's fore end... out the front.
            r.move_internal(c, tube, -0.05).unwrap();
        }
        let _ = nose;
        // Reach and pieces: the coupler is the bay's host, with no band under it.
        assert!(close(r.bay_reach(id).unwrap().0, 0.05));
        assert!(r.bay_pieces(id).iter().all(|p| p.side != Some(BaySide::Fore)));
        // Mass: heavier than the plain coupler by the aft closure, rod and hardware.
        let extra: f64 = r.bay_pieces(id).iter().map(|p| p.mass).sum();
        assert!(close(r.component_mass(id).unwrap().mass, r.component_mass(plain_id).unwrap().mass + extra));
        // Recovery: the tube holding it is an avionics bay; with only a plain coupler it is not.
        assert!(r.avionics_bays()[r.index_of(tube).unwrap()]);
        let mut plain_only = r.clone();
        plain_only.remove_internal(id);
        assert!(!plain_only.avionics_bays()[plain_only.index_of(tube).unwrap()]);
        // Ejection: behind the joint the gas starts at the closed aft end's cap; the open fore end is a plain coupler's.
        let mut bare = r.clone();
        bare.remove_internal(id);
        let mut with_bay = r.clone();
        with_bay.remove_internal(plain_id);
        let (with, without) = (with_bay.ejection_compartment(tube), bare.ejection_compartment(tube));
        let (with, without) = (with.expect("a compartment behind the nose joint"), without.expect("the same for a plain coupler"));
        assert!(!with.fore && close(with.start, without.start + 0.0032), "{} vs {}", with.start, without.start);
        assert!(close(with.stroke, without.stroke + 0.0032));
    }
}
