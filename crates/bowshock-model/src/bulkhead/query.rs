use super::pieces::{hardware_wire, DiscBuild, NUT_THICKNESS, THREAD_PAST};
use super::{Bulkhead, Cup, CupShape, Disc, Face, Hardware, Hole, Piece, PieceKind, Step, Stepped};
use crate::geometry::PartKind;
use crate::internal::InternalKind;
use crate::material::MaterialKind;
use crate::rocket::Rocket;
use crate::PartId;

/// How close (metres) a disc's face must be to a coupler's end to sit flush with it.
const FLUSH: f64 = 1e-6;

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
            InternalKind::Bulkhead(_) if self.bulkhead_cup(id).is_some() => "Cup",
            InternalKind::Bulkhead(_) if self.is_ring(id) => "Centering ring",
            InternalKind::Bulkhead(_) => "Bulkhead",
            _ => p.kind.name(),
        })
    }

    /// How bulkhead `id` steps (a cap one size up), if it does: `None` for a plain disc or a non-bulkhead. A cup's aft face is on
    /// its mount, so only a cap on its fore face fits.
    pub fn bulkhead_step(&self, id: PartId) -> Option<Step> {
        let p = self.internal(id)?;
        let InternalKind::Bulkhead(b) = &p.kind else { return None };
        if b.disc.stepped == Stepped::Off {
            return None;
        }
        let cupped = self.bulkhead_cup(id).is_some();
        if let Some(step) = self.coupler_end_of(id) {
            return Some(step).filter(|s| s.outward == Face::Fore || !cupped);
        }
        (b.disc.stepped == Stepped::On).then(|| {
            let bore = self.inner_diameter_at(p.parent, p.offset + p.kind.extent() / 2.0).unwrap_or(0.0);
            Step { bore, outer_diameter: bore, outward: if cupped { Face::Fore } else { b.face } }
        })
    }

    /// The cup bulkhead `id` is, auto settings resolved: its aft face on the fore end of a motor mount in its tube. `None` for a
    /// plain disc, a disc not on a mount, or a non-bulkhead.
    pub fn bulkhead_cup(&self, id: PartId) -> Option<CupShape> {
        let p = self.internal(id)?;
        let InternalKind::Bulkhead(b) = &p.kind else { return None };
        if b.cup == Cup::Off {
            return None;
        }
        let aft = p.offset + b.disc.thickness;
        let (mount, outer_diameter, length) = self.internals_of(p.parent).find_map(|t| match t.kind {
            InternalKind::InnerTube { outer_diameter, length, motor_mount: true, .. } if (t.offset - aft).abs() < FLUSH => Some((t.id, outer_diameter, length)),
            _ => None,
        })?;
        let depth = match b.cup {
            Cup::Depth(d) if d.is_finite() => d,
            _ => outer_diameter,
        };
        Some(CupShape { mount, mount_diameter: outer_diameter, depth: depth.clamp(0.0, length), reach: length })
    }

    /// Where a bulkhead of `kind` stands as a cup on motor mount `mount`: (its tube, the offset of its fore edge). `None` unless
    /// `kind` is a bulkhead and `mount` a core motor mount with at least the bulkhead's thickness of tube ahead of it.
    pub fn cup_place(&self, mount: PartId, kind: &InternalKind) -> Option<(PartId, f64)> {
        let (InternalKind::Bulkhead(_), Some(m)) = (kind, self.internals().iter().find(|p| p.id == mount)) else { return None };
        (m.kind.is_motor_mount() && m.offset >= kind.extent()).then(|| (m.parent, m.offset - kind.extent()))
    }

    /// Where Shift sets a bulkhead of `kind` in `parent` as a cup: its aft face on the fore end of each motor mount there (offsets of
    /// its fore edge).
    pub fn cup_snaps(&self, parent: PartId, kind: &InternalKind) -> Vec<f64> {
        self.internals_of(parent).filter_map(|m| self.cup_place(m.id, kind)).map(|(_, offset)| offset).collect()
    }

    /// How far the hardware of bulkhead `id` reaches aft of its aft face, into the bore of the motor mount it caps: the nut on the
    /// shaft and the thread standing past it. 0 for a bulkhead that is not a cup or has no hardware.
    pub fn cup_intrusion(&self, id: PartId) -> f64 {
        let (Some(b), Some(_), Some(size)) = (self.bulkhead(id), self.bulkhead_cup(id), self.resolved(id)) else { return 0.0 };
        if b.disc.hardware == Hardware::None {
            return 0.0;
        }
        (NUT_THICKNESS + THREAD_PAST) * hardware_wire(size.outer_diameter)
    }

    /// How much of the fore end of the bore of motor mount `mount` the hardware of the cups on it takes up, metres: the most of
    /// [`cup_intrusion`](Self::cup_intrusion) among them, 0 where there is none. A motor is as long as the mount's room less this.
    pub fn mount_blocked(&self, mount: PartId) -> f64 {
        let Some(tube) = self.internal(mount) else { return 0.0 };
        self.internals_of(tube.parent)
            .filter(|c| self.bulkhead_cup(c.id).is_some_and(|cup| cup.mount == mount))
            .map(|c| self.cup_intrusion(c.id))
            .fold(0.0, f64::max)
    }

    /// Clear length ahead of motor mount `mount`'s fore end, m: how far a motor can stick out of the top of the tube before it meets
    /// a bulkhead or ring with a hole narrower than the bore, an avionics bay, or an axial part narrower than the bore (a nose, a
    /// narrowing transition). Nothing for a capped mount or one in a pod.
    pub fn mount_ahead(&self, mount: PartId) -> f64 {
        const EPS: f64 = 1e-6;
        let Some(tube) = self.internal(mount) else { return 0.0 };
        let InternalKind::InnerTube { outer_diameter, thickness, .. } = tube.kind else { return 0.0 };
        let Some(index) = self.index_of(tube.parent) else { return 0.0 };
        if self.mount_blocked(mount) > 0.0 {
            return 0.0;
        }
        let bore = (outer_diameter - 2.0 * thickness).max(0.0);
        let stations = self.stations();
        let fore = stations[index] + tube.offset;
        // The aft end of the first axial part ahead (or the mount's own) whose inside is narrower than the bore.
        let mut limit = 0.0;
        for i in (0..=index).rev() {
            let part = &self.parts[i];
            let narrow = !matches!(part.kind, PartKind::BodyTube { .. }) || part.inner_diameter_at(0.0) < bore - EPS;
            if narrow && i < index {
                limit = stations[i + 1];
                break;
            }
        }
        // Bulkheads and rings the motor cannot pass, and avionics bays, between that and the tube.
        for p in self.internals.iter().filter(|p| self.index_of(p.parent).is_some_and(|j| j <= index)) {
            let stop = match p.kind {
                InternalKind::Bulkhead(_) => self.resolved(p.id).is_some_and(|s| s.inner_diameter < bore - EPS),
                _ => p.kind.bay().is_some(),
            };
            if !stop {
                continue;
            }
            if let Some((_, aft)) = self.part_span(p.id).filter(|(_, aft)| *aft <= fore + EPS) {
                limit = f64::max(limit, aft);
            }
        }
        (fore - limit).max(0.0)
    }

    /// The step of bulkhead `id` against the coupler it sits flush inside the end of: its fore face on the coupler's fore end (the cap
    /// stands outside the fore end), or its aft face on the coupler's aft end.
    fn coupler_end_of(&self, id: PartId) -> Option<Step> {
        let (fore, aft) = self.part_span(id)?;
        let pod = self.pod_index(id);
        let couplers = self.internals().iter().chain(self.pod_internals()).filter(|c| c.kind.is_coupler() && self.pod_index(c.id) == pod);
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

    /// Every solid of bulkhead `id`: body, a cup's sides, cap, hardware; metres from the disc's fore face (fore-side caps and bolts
    /// negative, a cup's sides past the disc). The one list mass, rendering, templates and sourcing read. Empty for a non-bulkhead.
    pub fn bulkhead_pieces(&self, id: PartId) -> Vec<Piece> {
        let (Some(p), Some(size)) = (self.internal(id), self.resolved(id)) else { return Vec::new() };
        let InternalKind::Bulkhead(b) = &p.kind else { return Vec::new() };
        let (step, cup) = (self.bulkhead_step(id), self.bulkhead_cup(id));
        DiscBuild {
            disc: Disc { cap: b.disc.cap.max(0.0), ..b.disc },
            body: (0.0, b.disc.thickness.max(0.0)),
            outer: size.outer_diameter,
            inner: size.inner_diameter,
            cap: step.map(|s| (s.outward, s.outer_diameter)),
            face: if cup.is_some() { Face::Fore } else { b.face },
            name_body: false,
            density: p.material.density_as(MaterialKind::Bulk, p.kind.default_material()),
            material: p.material,
            cup: cup.map(|c| (c.depth, c.mount_diameter)),
            cluster: self.ring_cluster(id).map(|(c, od)| (c.count, c.mean_radius_squared(od))),
        }
        .pieces()
    }

    /// The cluster whose tubes pass through bulkhead `id` and one tube's outer diameter: a holed disc (not a cup's top) wider than a
    /// clustered inner tube is drilled once per tube. `None` for a lone tube, a solid disc or a non-bulkhead.
    pub fn ring_cluster(&self, id: PartId) -> Option<(crate::MotorCluster, f64)> {
        let (p, b) = (self.internal(id)?, self.bulkhead(id)?);
        if matches!(b.hole, Hole::Solid) || self.bulkhead_cup(id).is_some() {
            return None;
        }
        let tube = self.inner_tube_at(p.parent, p.offset + p.kind.extent() / 2.0, id)?;
        let InternalKind::InnerTube { outer_diameter, .. } = tube.kind else { return None };
        // A disc that fits inside a tube (an engine block) is one of the tube's own parts, not drilled for it.
        if self.resolved(id)?.outer_diameter <= outer_diameter {
            return None;
        }
        tube.cluster_of().map(|c| (c, outer_diameter))
    }

    /// Where the holes of bulkhead `id` stand across the axis, `(x, y)` in metres (the axes of [`MotorCluster::offsets`](crate::MotorCluster::offsets)):
    /// one at the middle for a ring, one per tube where a clustered tube passes through it, none for a solid disc or a part that is not a bulkhead.
    pub fn ring_holes(&self, id: PartId) -> Vec<(f64, f64)> {
        if self.bulkhead(id).is_none() || self.resolved(id).is_none_or(|r| r.inner_diameter <= 0.0) {
            return Vec::new();
        }
        match self.ring_cluster(id) {
            Some((c, od)) => c.offsets(od),
            None => vec![(0.0, 0.0)],
        }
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
