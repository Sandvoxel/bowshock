use crate::bulkhead::Face;
use crate::rocket::Rocket;
use crate::PartId;

/// An open end of an avionics bay that faces the compartment of an ejection charge: the charge's gas goes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenBayEnd {
    /// The bay coupler.
    pub bay: PartId,
    /// Which of its ends is open to the charge.
    pub end: Face,
    /// The charge part whose compartment the end faces (the first, in part order, if several do).
    pub charge: PartId,
}

/// How close a bay's end must be to the edge of a compartment to be that edge, metres.
const FACE_TOL: f64 = 1e-6;

impl Rocket {
    /// The nose cone or transition whose aft shoulder houses coupler `id`: mounted in the tube behind it, from at or ahead of the
    /// joint to within the shoulder's length. Such a coupler joins nothing itself; the shoulder already does.
    pub fn shoulder_housing(&self, id: PartId) -> Option<PartId> {
        let coupler = self.internal(id).filter(|p| p.kind.is_coupler())?;
        let i = self.index_of(coupler.parent).filter(|&i| i > 0)?;
        let host = self.parts[i - 1].id;
        let length = self.shoulder(host, true)?.length;
        let (fore, aft) = self.part_span(id)?;
        let joint = self.stations()[i];
        (length > 0.0 && fore <= joint + FACE_TOL && aft > joint + FACE_TOL && aft <= joint + length + FACE_TOL).then_some(host)
    }

    /// The open bay ends ([`BayEnd::closed`](super::BayEnd::closed) false) that bound the [`Compartment`](crate::Compartment) a charge
    /// fires into, at the gas's start or its closed end: the gas blows into such a bay. One entry per end, part order, fore first.
    pub fn open_bay_ends_at_charges(&self) -> Vec<OpenBayEnd> {
        let charges: Vec<_> = self
            .charge_parts()
            .into_iter()
            .filter_map(|id| {
                let compartment = self.charge(id)?.compartment;
                let (a, b) = self.part_span(id)?;
                let (lo, hi) = if compartment.fore {
                    (compartment.start - compartment.free_length, compartment.start)
                } else {
                    (compartment.start, compartment.start + compartment.free_length)
                };
                let mid = (a + b) / 2.0;
                (mid > lo - FACE_TOL && mid < hi + FACE_TOL).then_some((id, lo, hi))
            })
            .collect();
        let mut out = Vec::new();
        for bay in self.internals.iter() {
            let (Some(settings), Some((fore, aft))) = (bay.kind.bay(), self.part_span(bay.id)) else { continue };
            for (end, station) in [(Face::Fore, fore), (Face::Aft, aft)].into_iter().filter(|&(end, _)| !settings.end(end).closed) {
                // An open end faces fore or aft, so it bounds a compartment at the compartment's aft edge (`hi`) or fore edge (`lo`).
                let at = |&&(_, lo, hi): &&(PartId, f64, f64)| (station - if end == Face::Fore { hi } else { lo }).abs() <= FACE_TOL;
                if let Some(&(charge, ..)) = charges.iter().find(at) {
                    out.push(OpenBayEnd { bay: bay.id, end, charge });
                }
            }
        }
        out
    }
}
