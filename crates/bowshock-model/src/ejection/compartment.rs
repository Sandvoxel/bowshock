use super::Compartment;
use crate::bulkhead::Face;
use crate::internal::InternalKind;
use crate::recovery::RecoveryJoint;
use crate::rocket::Rocket;
use crate::PartId;

/// Stations closer than this (1 µm) are the same station.
const TOL: f64 = 1e-6;

impl Rocket {
    /// The compartment of the joint just fore of `aft` when no charge says which tube: the side the recovery device is packed in,
    /// else the longer. `None` for a joint that does not exist or is not eligible, or when neither side is a tube with a bore.
    pub fn ejection_compartment(&self, aft: PartId) -> Option<Compartment> {
        let joint = self.recovery_joints().into_iter().find(|j| j.between.1 == aft && j.eligible())?;
        let holders: Vec<PartId> = self.recovery_plan().joint_by_aft(aft).into_iter().flat_map(|j| j.opened_by.iter().copied()).collect();
        let packed_in = |id: PartId| self.internals.iter().any(|p| holders.contains(&p.id) && p.parent == id);
        let (fore, aft_side) = (self.compartment_on(&joint, true), self.compartment_on(&joint, false));
        match (fore, aft_side) {
            (Some(f), Some(a)) => {
                let (in_fore, in_aft) = (packed_in(f.part), packed_in(a.part));
                // The side the device is packed in; else the longer one.
                Some(if in_aft != in_fore {
                    if in_aft {
                        a
                    } else {
                        f
                    }
                } else if a.free_length > f.free_length {
                    a
                } else {
                    f
                })
            }
            (f, a) => f.or(a),
        }
    }

    /// The compartment on one side of `joint`: the tube there from where the gas starts to the nearest closed end.
    pub(super) fn compartment_on(&self, joint: &RecoveryJoint, fore: bool) -> Option<Compartment> {
        let (id, piston) = if fore { (joint.between.0, joint.between.1) } else { (joint.between.1, joint.between.0) };
        let i = self.index_of(id)?;
        let part = &self.parts[i];
        if !matches!(part.kind, crate::PartKind::BodyTube { .. }) {
            // Only a tube holds a charge; a cone or transition is the end of one.
            return None;
        }
        let stations = self.stations();
        let (tube_fore, tube_aft) = (stations[i], stations[i + 1]);
        let station = joint.station;
        let inner = part.inner_diameter_at(if fore { part.kind.length() } else { 0.0 });
        if inner <= 0.0 {
            return None;
        }

        // A coupler running through the joint is what the gas starts behind, and what slides out.
        let spanning = self
            .internals
            .iter()
            .filter(|p| p.kind.is_coupler())
            .filter_map(|p| self.part_span(p.id).map(|s| (p.id, s)))
            .find(|&(_, (a, b))| a < station - TOL && b > station + TOL);
        // A closed bay end's cap stands outside the coupler's end: the gas starts at its outer face, and the cap slides out too.
        let cap = |id: PartId, side: Face| self.internal(id).map_or(0.0, |p| p.kind.bay_cap(side));
        let (start, stroke) = match spanning {
            Some((id, (a, _))) if fore => {
                let a = a - cap(id, Face::Fore);
                (a.max(tube_fore), station - a)
            }
            Some((id, (_, b))) => {
                let b = b + cap(id, Face::Aft);
                (b.min(tube_aft), b - station)
            }
            None => (station, self.shoulder(piston, !fore).map_or(0.0, |s| s.length)),
        };

        // The nearest closed end beyond the start, in the tube.
        let mut end = if fore { tube_fore } else { tube_aft };
        for p in self.internals.iter().filter(|p| p.parent == id && Some(p.id) != spanning.map(|s| s.0)) {
            let closed = match p.kind {
                InternalKind::Coupler { .. } => true,
                // A bulkhead is closed unless it has a hole.
                InternalKind::Bulkhead(_) => !self.is_ring(p.id),
                _ => false,
            };
            // A bay or a stepped bulkhead is closed at its outer faces, where its caps are.
            let Some((a, b)) = self.closure_span(p.id).filter(|_| closed) else { continue };
            if fore && b <= start + TOL && b > end {
                end = b;
            } else if !fore && a >= start - TOL && a < end {
                end = a;
            }
        }
        let free_length = (start - end).abs();
        Some(Compartment { part: id, fore, inner_diameter: inner, free_length, start, stroke: stroke.max(0.0) })
    }
}
