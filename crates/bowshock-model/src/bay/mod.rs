//! The avionics bay: a coupler that knows it is a bay ([`Bay`], carried by [`InternalKind::Coupler`](crate::InternalKind)).
//! [`Bay::pieces`] is the one list of solids its settings make (end discs, rods, hardware); a closed end carries a bulkhead's [`Disc`].

mod dims;
mod open_ends;

#[cfg(test)]
mod tests;

pub use open_ends::OpenBayEnd;

use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::bulkhead::{nut_mass, wire_mass, Disc, DiscBuild, Face, Hardware, Housing, Piece, PieceKind, Stepped, NUT_THICKNESS};
use crate::internal::InternalKind;
use crate::material::{MaterialId, MaterialKind};
use crate::rocket::Rocket;
use crate::PartId;

/// The smallest bore, metres, whose default bay carries two 1/4-20 rods; a narrower bore gets one #8 rod.
pub const TWO_ROD_BORE: f64 = 0.054;
/// Diameter of a default rod in a bore of `TWO_ROD_BORE` or more: 1/4-20 all-thread, metres.
pub const ROD_QUARTER_INCH: f64 = 0.00635;
/// Diameter of the default rod in a narrower bore: #8 all-thread, metres.
pub const ROD_NUMBER_8: f64 = 0.0042;
/// The most rods a bay carries.
pub const MAX_RODS: u8 = 8;
/// Rods stand on a circle of this fraction of the bore radius.
const ROD_CIRCLE: f64 = 0.6;

/// Steel all-thread between the end discs (or from the one disc to the open end), a nut on each closed end included in the mass.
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
    /// Whether the end is closed; an open end behaves like a plain coupler's and makes no piece.
    pub closed: bool,
    /// The disc that closes it, kept while the end is open: thickness, cap and the hardware bolted through it.
    pub disc: Disc,
}

impl BayEnd {
    /// An end of a new bay: closed with a stepped disc and a U-bolt.
    pub fn new() -> BayEnd {
        BayEnd { closed: true, disc: Disc { stepped: Stepped::On, hardware: Hardware::UBolt, ..Disc::default() } }
    }

    /// Thickness of the disc inside the coupler, 0 when the end is open.
    pub fn plug(&self) -> f64 {
        if self.closed {
            self.disc.thickness.max(0.0)
        } else {
            0.0
        }
    }

    /// Whether the end has a cap, which stands outside the coupler's end. A bay's end is always at a coupler's end, so an auto
    /// step is on.
    pub fn is_stepped(&self) -> bool {
        self.closed && self.disc.stepped != Stepped::Off
    }

    /// Thickness of the cap outside the coupler end, 0 unless the end is stepped.
    pub fn cap(&self) -> f64 {
        if self.is_stepped() {
            self.disc.cap.max(0.0)
        } else {
            0.0
        }
    }
}

impl Default for BayEnd {
    fn default() -> Self {
        BayEnd::new()
    }
}

/// The settings of an avionics bay.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bay {
    /// The end toward the nose.
    pub fore: BayEnd,
    /// The end toward the tail.
    pub aft: BayEnd,
    /// Rods off the end discs; they make pieces only while at least one end is closed.
    pub rods: Option<Rods>,
    /// What the end discs are made of (the coupler keeps its own material).
    pub bulkhead_material: MaterialId,
}

/// The diameter of the default rod in a bore of `bore` metres.
pub fn default_rod_diameter(bore: f64) -> f64 {
    if bore >= TWO_ROD_BORE {
        ROD_QUARTER_INCH
    } else {
        ROD_NUMBER_8
    }
}

impl Bay {
    /// The bay a new coupler of bore `bore` (metres) gets: both ends closed with a stepped birch plywood disc and a U-bolt, and
    /// all-thread rods: two 1/4-20 ([`ROD_QUARTER_INCH`]) in a bore of `TWO_ROD_BORE` or more, else one #8 ([`ROD_NUMBER_8`]).
    pub fn default_for(bore: f64) -> Bay {
        Bay {
            fore: BayEnd::new(),
            aft: BayEnd::new(),
            rods: Some(Rods { count: if bore >= TWO_ROD_BORE { 2 } else { 1 }, diameter: default_rod_diameter(bore) }),
            bulkhead_material: MaterialId::BIRCH_PLYWOOD,
        }
    }

    /// The settings made valid: discs as [`Disc::sanitized`], rods only with a count above zero (at most `MAX_RODS`) and a
    /// positive diameter. Parts of an open end are kept but make no [`Piece`] until it closes.
    pub fn sanitized(mut self) -> Bay {
        for end in [&mut self.fore, &mut self.aft] {
            end.disc = end.disc.sanitized();
        }
        self.rods = self.rods.filter(|r| r.count > 0 && r.diameter.is_finite() && r.diameter > 0.0).map(|r| Rods { count: r.count.min(MAX_RODS), ..r });
        self
    }

    /// The end `side`.
    pub fn end(&self, side: Face) -> &BayEnd {
        match side {
            Face::Fore => &self.fore,
            Face::Aft => &self.aft,
        }
    }

    /// The end `side`, mutably.
    pub fn end_mut(&mut self, side: Face) -> &mut BayEnd {
        match side {
            Face::Fore => &mut self.fore,
            Face::Aft => &mut self.aft,
        }
    }

    /// The outer faces of the bay, metres from the coupler's fore end for a coupler `length` long: the fore cap's outer face
    /// (negative) and the aft cap's. An end without a cap (open or unstepped) is at the coupler's end.
    pub fn outer_span(&self, length: f64) -> (f64, f64) {
        (-self.fore.cap(), length + self.aft.cap())
    }

    /// Every solid of the bay in `host`, fore to aft, metres from the host's fore end: per closed end the disc, cap and hardware,
    /// then the rods (needing a closed end; a nut on each closed end only). The one list mass, rendering, templates and sourcing read.
    pub fn pieces(&self, host: Housing) -> Vec<Piece> {
        let bay = self.clone().sanitized();
        let (length, bore) = (host.length, host.bore);
        let density = self.bulkhead_material.density_as(MaterialKind::Bulk, MaterialId::BIRCH_PLYWOOD);
        let mut out = Vec::new();
        let (face_fore, face_aft) = bay.outer_span(length);
        for side in Face::ALL {
            let end = bay.end(side);
            if !end.closed {
                continue;
            }
            let plug = end.plug();
            // The disc's span: flush inside the end.
            let body = if side == Face::Fore { (0.0, plug) } else { (length - plug, length) };
            out.extend(
                DiscBuild {
                    disc: end.disc,
                    body,
                    outer: bore,
                    inner: 0.0,
                    cap: end.is_stepped().then_some((side, host.outer_diameter)),
                    face: side,
                    name_body: true,
                    density,
                    material: bay.bulkhead_material,
                    cluster: None,
                    cup: None,
                }
                .pieces(),
            );
        }
        if let Some(rods) = bay.rods.filter(|_| bay.fore.closed || bay.aft.closed) {
            // Rods run between the outer faces (the host's end where open), a nut's thickness out of every closed one.
            let nut = NUT_THICKNESS * rods.diameter;
            let nuts = u8::from(bay.fore.closed) + u8::from(bay.aft.closed);
            let rf = face_fore - if bay.fore.closed { nut } else { 0.0 };
            let ra = face_aft + if bay.aft.closed { nut } else { 0.0 };
            let mass = wire_mass(rods.diameter, ra - rf) + f64::from(nuts) * nut_mass(rods.diameter);
            for i in 0..rods.count {
                let angle = 2.0 * PI * f64::from(i) / f64::from(rods.count);
                let rod = Piece::plain(PieceKind::Rod, None, rf, ra, rods.diameter, mass, MaterialId::STEEL);
                out.push(Piece { axis_offset: ROD_CIRCLE * bore / 2.0, angle, ..rod });
            }
        }
        out
    }
}

/// How far the disc at an end sticks out of the coupler's end (the cap), for a coupler of kind `kind`.
fn cap_out(kind: &InternalKind, side: Face) -> f64 {
    match kind {
        InternalKind::Coupler { bay: Some(bay), .. } => bay.end(side).cap(),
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

    /// How far the bay's disc at `side` stands outside the coupler's end (0 for a plain coupler, an open or unstepped end).
    pub fn bay_cap(&self, side: Face) -> f64 {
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
    pub fn bay_pieces(&self, id: PartId) -> Vec<Piece> {
        match (self.bay(id), self.resolved(id)) {
            (Some(bay), Some(size)) => bay.pieces(Housing::of(&size)),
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
    pub(crate) fn set_bay_reach(&mut self, id: PartId, side: Face, reach: f64) -> bool {
        let Some((fore, aft)) = self.bay_reach(id) else { return false };
        let Some(p) = self.internal(id) else { return false };
        let (parent, offset, length) = (p.parent, p.offset, p.kind.extent());
        let (offset, length) = match side {
            Face::Fore => (-reach, length + (reach - fore)),
            Face::Aft => (offset, length + (reach - aft)),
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
