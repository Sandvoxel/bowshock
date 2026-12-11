//! The sinks a mesh is built into, and the cutaway caps cut across the solids as they are emitted.

use glam::{Vec2, Vec3};

use super::{Cut, Leader, PartBox};
use crate::render::solids::{Sink, Tag, LAYER_CAP, LAYER_FILL};
use bowshock_model::PartId;

/// The shape of an internal part's cross-section, for cutting it open.
#[derive(Debug, Clone, Copy)]
pub(super) enum Section {
    Tube { outer: f32, inner: f32 },
    Cylinder(f32),
    Box { half_w: f32, half_h: f32 },
}

impl Section {
    /// Radial extent `(from, to)` of the section along the unit direction `e` in the cut plane.
    fn range(self, e: Vec2) -> (f32, f32) {
        match self {
            Section::Tube { outer, inner } => (inner.min(outer).max(0.0), outer),
            Section::Cylinder(r) => (0.0, r),
            Section::Box { half_w, half_h } => (0.0, (half_w / e.x.abs().max(1e-6)).min(half_h / e.y.abs().max(1e-6))),
        }
    }
}

/// Accumulates the three sinks, the per-part bounds and the leaders.
pub(super) struct Builder {
    pub inner: Sink,
    pub caps: Sink,
    pub outer: Sink,
    pub parts: Vec<PartBox>,
    pub leaders: Vec<Leader>,
    pub cut: Cut,
    /// The part that settles into place and how far above it still is (metres, along +Y).
    pub lift: Option<(PartId, f32)>,
}

impl Builder {
    pub fn new(cut: Cut, lift: Option<(PartId, f32)>) -> Builder {
        Builder { inner: Sink::default(), caps: Sink::default(), outer: Sink::default(), parts: Vec::new(), leaders: Vec::new(), cut, lift }
    }

    /// Records the bounds of what was emitted since `from` (see [`Builder::marks`]) as part `id`'s, first lifting it if it is settling.
    pub fn bound(&mut self, id: Option<PartId>, from: (usize, usize, usize), explode: Vec3) {
        let Some(id) = id else {
            return;
        };
        // A part that was just released settles from above its place: lift what it just emitted.
        if let Some((_, lift)) = self.lift.filter(|&(lifted, _)| lifted == id) {
            for v in self.inner.vertices[from.0..].iter_mut().chain(&mut self.outer.vertices[from.1..]).chain(&mut self.caps.vertices[from.2..]) {
                v.position[1] += lift;
            }
        }
        let (mut min, mut max) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for v in self.inner.vertices[from.0..].iter().chain(&self.outer.vertices[from.1..]) {
            let p = Vec3::from(v.position);
            min = min.min(p);
            max = max.max(p);
        }
        if min.x > max.x {
            return;
        }
        match self.parts.iter_mut().find(|b| b.id == id) {
            Some(b) => {
                b.min = b.min.min(min);
                b.max = b.max.max(max);
            }
            None => self.parts.push(PartBox { id, min, max, explode }),
        }
    }

    /// The vertex counts `(inner, outer, caps)` now: what [`Builder::bound`] takes as `from`.
    pub fn marks(&self) -> (usize, usize, usize) {
        (self.inner.vertices.len(), self.outer.vertices.len(), self.caps.vertices.len())
    }

    /// Tags the cap sink for a part of `system` (0 is structure): structure caps are cut wall, the rest filled section.
    fn set_cap_tag(&mut self, system: f32, state: f32) {
        let old = self.caps.tag;
        self.caps.tag = Some(Tag {
            state,
            material: 0.0,
            system,
            layer: if system == 0.0 { LAYER_CAP } else { LAYER_FILL },
            explode: old.map_or(Vec3::ZERO, |t| t.explode),
            owner: old.map_or(0.0, |t| t.owner),
        });
    }

    /// One cap rectangle from `z0` to `z1` between `t0` and `t1` out along half-plane `(e, n)`; none if it is thinner than a micron.
    fn cap_quad(&mut self, (e, n): (Vec2, Vec2), (z0, z1): (f32, f32), (t0, t1): (f32, f32)) {
        if t1 - t0 < 1e-6 {
            return;
        }
        let p = |z: f32, t: f32| Vec3::new(e.x * t, e.y * t, z);
        self.caps.fan(&[p(z0, t0), p(z1, t0), p(z1, t1), p(z0, t1)], n.extend(0.0));
    }

    /// Cap faces of a prism along Z (`z0` to `z1`) with cross-section `section` at both edges of the removed wedge.
    pub fn cap_section(&mut self, section: Section, z0: f32, z1: f32, system: f32, state: f32) {
        self.set_cap_tag(system, state);
        for plane in self.cap_planes() {
            self.cap_quad(plane, (z0, z1), section.range(plane.0));
        }
    }

    /// Cap faces of a tube along Z (`z0` to `z1`) whose axis stands at `centre` across the rocket's axis: the chord of its wall on
    /// each side of the cut, or of the whole disc when it has no bore. What lies behind the axis of a half-plane is not in it.
    pub fn cap_offset_tube(&mut self, centre: (f32, f32), outer: f32, inner: f32, z0: f32, z1: f32, system: f32, state: f32) {
        self.set_cap_tag(system, state);
        let c = Vec2::new(centre.0, centre.1);
        for plane in self.cap_planes() {
            let (e, n) = plane;
            // Along the half-plane (distance `t` from the axis) the tube is cut at `along` plus or minus the half-chord of each circle.
            let (along, across) = (c.dot(e), c.dot(n));
            let half = |r: f32| (r * r - across * across).max(0.0).sqrt();
            let (wo, wi) = (if across.abs() < outer { half(outer) } else { continue }, if inner > 0.0 && across.abs() < inner { half(inner) } else { 0.0 });
            let spans = if wi > 0.0 { vec![(along - wo, along - wi), (along + wi, along + wo)] } else { vec![(along - wo, along + wo)] };
            for (t0, t1) in spans {
                self.cap_quad(plane, (z0, z1), (t0.max(0.0), t1.max(0.0)));
            }
        }
    }

    /// Cap faces of a disc of radius `outer` on the rocket's axis (`z0` to `z1`) with a round hole of radius `inner` at each of
    /// `centres`: the chord of the disc on each side of the cut less the chords of the holes.
    pub fn cap_perforated(&mut self, outer: f32, (centres, inner): (&[(f32, f32)], f32), (z0, z1): (f32, f32), system: f32, state: f32) {
        self.set_cap_tag(system, state);
        for plane in self.cap_planes() {
            let (e, n) = plane;
            // Along the half-plane the disc is cut from the axis out to `outer`; each hole takes its chord out of that.
            let mut gaps: Vec<(f32, f32)> = centres
                .iter()
                .filter_map(|&(x, y)| {
                    let c = Vec2::new(x, y);
                    let (along, across) = (c.dot(e), c.dot(n));
                    (across.abs() < inner).then(|| {
                        let half = (inner * inner - across * across).sqrt();
                        (along - half, along + half)
                    })
                })
                .collect();
            gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut spans = Vec::new();
            let mut at = 0.0_f32;
            for (g0, g1) in gaps {
                if g0 > at {
                    spans.push((at, g0.min(outer)));
                }
                at = at.max(g1);
            }
            spans.push((at, outer));
            for span in spans {
                self.cap_quad(plane, (z0, z1), span);
            }
        }
    }

    /// Cap faces of a shell part: the wall between its outer and inner profile.
    pub fn cap_shell(&mut self, profile: &[(f32, f32)], inner: &[f32], state: f32) {
        self.set_cap_tag(0.0, state);
        for (e, n) in self.cap_planes() {
            let p = |z: f32, t: f32| Vec3::new(e.x * t, e.y * t, z);
            for i in 0..profile.len().saturating_sub(1) {
                let ((za, ra), (zb, rb)) = (profile[i], profile[i + 1]);
                if ra <= 0.0 && rb <= 0.0 {
                    continue;
                }
                let (ia, ib) = (inner[i].min(ra).max(0.0), inner[i + 1].min(rb).max(0.0));
                self.caps.fan(&[p(za, ia), p(zb, ib), p(zb, rb), p(za, ra)], n.extend(0.0));
            }
        }
    }

    /// The two half-planes bounding the wedge: the unit direction in the XY plane and the normal facing into the wedge.
    fn cap_planes(&self) -> [(Vec2, Vec2); 2] {
        let [lo, hi] = self.cut.edges();
        let dir = |a: f32| Vec2::new(a.cos(), a.sin());
        let (e0, e1) = (dir(lo), dir(hi));
        [(e0, Vec2::new(-e0.y, e0.x)), (e1, Vec2::new(e1.y, -e1.x))]
    }
}
