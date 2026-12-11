//! The particles and constraints of one step of the rig's timeline: islands of sticks, cords and canopy cloth.

use std::ops::Range;
use std::sync::Arc;

use super::mesh::CanopyMesh;
use super::{
    RigSim, AXIAL_CD, CLOTH_PAD, CLOTH_SHARE, CORD_DENSITY, CORD_SEGMENTS, CORD_WIDTH, CROSS_CD, FIN_ALLOWANCE, LINE_DENSITY, LINE_WIDTH, MIN_LENGTH, MIN_MASS,
    ROPE_CD, ROPE_PAD,
};
use crate::simulate::rig::{Rig, Src, Step};

/// A point the constraints act on: a particle, or a point on a stick (its fore particle, and how far towards the aft one).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum End {
    /// A particle.
    P(u32),
    /// The point a share `k` of the way from stick particle `a` to `a + 1`.
    S(u32, f64),
}

/// An opened block of sections, as two particles.
#[derive(Debug, Clone)]
pub(super) struct Stick {
    /// First section.
    pub(super) first: usize,
    /// Last section.
    pub(super) last: usize,
    /// Station of the fore end as a separate piece (m): its first section's `rig::Section::extent`.
    pub(super) fore: f64,
    /// Station of the aft end as a separate piece (m).
    pub(super) aft: f64,
    /// Fore particle; the aft one follows it.
    pub(super) p: u32,
    /// Dry mass (kg).
    pub(super) mass: f64,
    /// Radius (m) of its collision capsule: the body's, and a little of its fins.
    pub(super) radius: f64,
    /// End-on drag area `Cd A` (m^2).
    pub(super) frontal: f64,
    /// Side-on drag areas `Cd A` (m^2) of its body halves and fins, each with how far it lies from the fore end to the aft one
    /// (0 to 1).
    pub(super) lumps: Vec<(f64, f64)>,
}

/// A tethered joint's shock cord.
#[derive(Debug, Clone)]
pub(super) struct Cord {
    /// The joint.
    pub(super) joint: usize,
    /// The fore section's end.
    pub(super) a: End,
    /// The aft section's end.
    pub(super) b: End,
    /// First inner particle; [`CORD_SEGMENTS`]` - 1` of them follow.
    pub(super) start: u32,
    /// Segment length (m).
    pub(super) seg: f64,
    /// Island.
    pub(super) island: usize,
}

/// A canopy's lines and fabric.
#[derive(Debug, Clone)]
pub(super) struct Cloth {
    /// The canopy.
    pub(super) canopy: usize,
    /// Where the lines meet.
    pub(super) confluence: End,
    /// First inner line particle: line `l`'s particles follow at `l * (LINE_SEGMENTS - 1)`.
    pub(super) lines: u32,
    /// First fabric vertex (its apex for a dome).
    pub(super) fabric: u32,
    /// Its triangles in [`Topology::tris`].
    pub(super) tris: Range<usize>,
    /// Island.
    pub(super) island: usize,
    /// When it came out, and the trajectory it filled on.
    pub(super) deployed: (f64, Src),
}

/// A group's particles, anchored to its trajectory.
#[derive(Debug, Clone)]
pub(super) struct Island {
    /// The trajectory.
    pub(super) src: Src,
    /// Its index in [`RigSim::tracks`].
    pub(super) track: usize,
    /// Its particles.
    pub(super) particles: Range<usize>,
    /// Its sticks in [`Topology::sticks`]; their particles start its range.
    pub(super) sticks: Range<usize>,
}

/// A distance constraint between two particles.
#[derive(Debug, Clone, Copy)]
pub(super) struct Edge {
    /// One particle.
    pub(super) a: u32,
    /// The other.
    pub(super) b: u32,
    /// Rest length (m).
    pub(super) rest: f64,
}

/// A maximum distance between a particle and a stick point.
#[derive(Debug, Clone, Copy)]
pub(super) struct Pin {
    /// The particle.
    pub(super) p: u32,
    /// The stick's fore particle.
    pub(super) a: u32,
    /// Share of the way to the aft particle.
    pub(super) k: f64,
    /// The distance (m).
    pub(super) rest: f64,
}

/// The particles and constraints of one step of the rig's timeline.
#[derive(Debug, Clone, Default)]
pub(super) struct Topology {
    /// The islands; their particle ranges cover every particle in order.
    pub(super) islands: Vec<Island>,
    /// Sticks, island by island.
    pub(super) sticks: Vec<Stick>,
    /// Cords.
    pub(super) cords: Vec<Cord>,
    /// Canopies.
    pub(super) cloths: Vec<Cloth>,
    /// By particle: inverse mass.
    pub(super) w: Vec<f64>,
    /// By particle: mass counted in its island's anchoring (the sticks' dry mass, zero elsewhere).
    pub(super) anchor: Vec<f64>,
    /// By particle: the lowest it may go (m).
    pub(super) floor: Vec<f64>,
    /// By particle: isotropic drag area (m^2).
    pub(super) iso: Vec<f64>,
    /// By particle: how far it keeps off a section's surface (m); zero for a stick's own ends.
    pub(super) pad: Vec<f64>,
    /// By particle: one more than the index of the stick it does not collide with (its rope's attachment is right there), or 0.
    pub(super) exempt: Vec<u32>,
    /// Rigid sticks.
    pub(super) rigid: Vec<Edge>,
    /// Attachments and long-range tethers.
    pub(super) pins: Vec<Pin>,
    /// Long-range tethers from a confluence that is a cord particle (stretch only).
    pub(super) tethers: Vec<Edge>,
    /// Ropes and fabric (stretch only).
    pub(super) soft: Vec<Edge>,
    /// Canopy triangles (particle indices) and their rest areas.
    pub(super) tris: Vec<([u32; 3], f64)>,
}

impl Island {
    /// The particles of its sticks (two each), which start its range.
    pub(super) fn stick_particles(&self) -> Range<usize> {
        self.particles.start..self.particles.start + 2 * self.sticks.len()
    }

    /// The rope and fabric particles, which follow its sticks'.
    pub(super) fn loose_particles(&self) -> Range<usize> {
        self.stick_particles().end..self.particles.end
    }
}

impl Cloth {
    /// Its fabric's particles.
    pub(super) fn vertices(&self, mesh: &CanopyMesh) -> Range<usize> {
        self.fabric as usize..self.fabric as usize + mesh.rest.len()
    }
}

impl Topology {
    /// Adds a particle of `mass` (counted in its island's anchoring by `anchor`), kept `floor` above the ground and `pad` off a
    /// section's surface, with isotropic drag area `iso`; returns its index.
    fn particle(&mut self, mass: f64, anchor: f64, floor: f64, pad: f64, iso: f64) -> u32 {
        self.w.push(1.0 / mass.max(1e-6));
        self.anchor.push(anchor);
        self.floor.push(floor);
        self.pad.push(pad);
        self.iso.push(iso);
        self.exempt.push(0);
        (self.w.len() - 1) as u32
    }

    /// Keeps particle `p` from colliding with the stick of `root` when its rest path to `root`, `path`, keeps it within the
    /// stick's capsule's end around the attachment (twice its radius).
    fn exempt_near(&mut self, p: u32, root: End, path: f64) {
        let End::S(a, _) = root else { return };
        if let Some(i) = self.sticks.iter().position(|s| s.p == a).filter(|&i| path < 2.0 * self.sticks[i].radius) {
            self.exempt[p as usize] = i as u32 + 1;
        }
    }
}

/// The particles and constraints of timeline `step`: an island for each group that is not rigid; `None` when every group is.
pub(super) fn build(rig: &Rig, step: &Step, meshes: &[Arc<CanopyMesh>]) -> Option<Topology> {
    let mut top = Topology::default();
    for g in step.groups.iter().filter(|g| !rig.is_rigid(step, g)) {
        let island = top.islands.len();
        let start = top.w.len();
        let first_stick = top.sticks.len();
        for (first, last) in rig.blocks(step, g) {
            let sections = &rig.sections[first..=last];
            // The block as a separate piece: an avionics bay with its coupler's shoulders, which start inside the tubes beside it.
            let (fore, aft) = (sections[0].extent.0, sections[sections.len() - 1].extent.1);
            let mass = sections.iter().map(|s| s.mass).sum::<f64>().max(MIN_MASS);
            let length = (aft - fore).max(MIN_LENGTH);
            let back = ((rig.dry_cg(first, last) - fore) / length).clamp(0.1, 0.9);
            let reach = sections.iter().map(|s| s.reach).fold(0.0, f64::max);
            let body = sections.iter().map(|s| s.radius).fold(0.0, f64::max);
            let radius = sections.iter().map(|s| s.radius + FIN_ALLOWANCE * (s.reach - s.radius).max(0.0)).fold(0.0, f64::max);
            let share = |station: f64| ((station - fore) / length).clamp(0.0, 1.0);
            let lumps = sections
                .iter()
                .flat_map(|s| [s.side[0], s.side[1], s.fins])
                .filter(|&(area, _)| area > 0.0)
                .map(|(area, at)| (CROSS_CD * area, share(at)))
                .collect();
            let frontal = AXIAL_CD * std::f64::consts::PI * body * body;
            let p = top.particle(mass * (1.0 - back), mass * (1.0 - back), reach, 0.0, 0.0);
            top.particle(mass * back, mass * back, reach, 0.0, 0.0);
            top.sticks.push(Stick { first, last, fore, aft: fore + length, p, mass, radius, frontal, lumps });
        }
        let sticks = first_stick..top.sticks.len();
        let island_mass: f64 = top.sticks[sticks.clone()].iter().map(|s| s.mass).sum();
        let stick_at = |top: &Topology, section: usize, station: f64| {
            let s = top.sticks[sticks.clone()].iter().find(|s| (s.first..=s.last).contains(&section)).unwrap_or(&top.sticks[sticks.start]);
            End::S(s.p, ((station - s.fore) / (s.aft - s.fore)).clamp(0.0, 1.0))
        };

        for j in (g.first..g.last).filter(|&j| step.open[j].is_some() && rig.joints[j].tethered) {
            let joint = &rig.joints[j];
            let seg = joint.cord.max(0.05) / CORD_SEGMENTS as f64;
            let (a, b) = (stick_at(&top, j, rig.eye(j, j)), stick_at(&top, j + 1, rig.eye(j + 1, j)));
            let first = top.w.len() as u32;
            for _ in 1..CORD_SEGMENTS {
                top.particle(CORD_DENSITY * seg, 0.0, 0.0, ROPE_PAD, ROPE_CD * CORD_WIDTH * seg);
            }
            top.cords.push(Cord { joint: j, a, b, start: first, seg, island });
            for i in 1..CORD_SEGMENTS {
                let p = first + i as u32 - 1;
                for (end, rest) in [(a, i as f64 * seg), (b, (CORD_SEGMENTS - i) as f64 * seg)] {
                    if let End::S(s, k) = end {
                        top.pins.push(Pin { p, a: s, k, rest });
                    }
                    top.exempt_near(p, end, rest);
                }
                if i + 1 < CORD_SEGMENTS {
                    top.soft.push(Edge { a: p, b: p + 1, rest: seg });
                }
            }
        }

        let hung = rig.hung(step, g);
        let drag_area: f64 = hung.iter().map(|&c| rig.canopies[c].cd_area).sum();
        for c in hung {
            let canopy = &rig.canopies[c];
            let mesh = &meshes[c];
            let tie = top.cords.iter().filter(|cd| cd.island == island).find_map(|cd| rig.tie(c, cd.joint).map(|share| (cd, share)));
            // The stick points the canopy hangs from, and the rest path from each to the confluence: on a cord, the cord particle
            // at its tie (see `rig::TIE`).
            let (confluence, roots) = match tie {
                Some((cd, share)) => {
                    let i = ((share * CORD_SEGMENTS as f64).round() as usize).clamp(1, CORD_SEGMENTS - 1);
                    let roots = [(cd.a, i as f64 * cd.seg), (cd.b, (CORD_SEGMENTS - i) as f64 * cd.seg)];
                    (End::P(cd.start + i as u32 - 1), roots.to_vec())
                }
                None => {
                    let at = stick_at(&top, canopy.section, canopy.attach);
                    (at, vec![(at, 0.0)])
                }
            };
            let tether = |top: &mut Topology, p: u32, rest: f64| {
                for &(root, extra) in &roots {
                    if let End::S(s, k) = root {
                        top.pins.push(Pin { p, a: s, k, rest: extra + rest });
                    }
                    top.exempt_near(p, root, extra + rest);
                }
                if let End::P(c) = confluence {
                    top.tethers.push(Edge { a: c, b: p, rest });
                }
            };
            let per_line = mesh.line_segments - 1;
            let lines = top.w.len() as u32;
            for &length in &mesh.line_lengths {
                let seg = length / mesh.line_segments as f64;
                for _ in 0..per_line {
                    top.particle(LINE_DENSITY * seg, 0.0, 0.0, ROPE_PAD, ROPE_CD * LINE_WIDTH * seg);
                }
            }
            let cloth = top.w.len() as u32;
            // Its share of the island's least fabric mass goes by its drag area, as its fabric's area does: every canopy's
            // weight is then the same small part of its own drag, and a drogue under a main still streams above its tie.
            let floor = CLOTH_SHARE * island_mass * canopy.cd_area / drag_area.max(1e-12);
            let mass = mesh.mass.max(floor / mesh.rest.len() as f64);
            for &iso in &mesh.iso {
                top.particle(mass, 0.0, 0.0, CLOTH_PAD, iso);
            }
            for (l, (&length, &vertex)) in mesh.line_lengths.iter().zip(&mesh.lines).enumerate() {
                let seg = length / mesh.line_segments as f64;
                // The line's points from the confluence out, the confluence itself first when it is a particle.
                let mut chain: Vec<u32> = Vec::with_capacity(mesh.line_segments + 1);
                if let End::P(p) = confluence {
                    chain.push(p);
                }
                for s in 0..per_line {
                    let p = lines + (l * per_line + s) as u32;
                    tether(&mut top, p, (s + 1) as f64 * seg);
                    // And from the canopy's end, so a taut line runs straight.
                    top.tethers.push(Edge { a: cloth + vertex, b: p, rest: (per_line - s) as f64 * seg });
                    chain.push(p);
                }
                chain.push(cloth + vertex);
                for w in chain.windows(2) {
                    top.soft.push(Edge { a: w[0], b: w[1], rest: seg });
                }
            }
            for &i in &mesh.spine {
                tether(&mut top, cloth + i, mesh.reach[i as usize]);
            }
            top.soft.extend(mesh.edges.iter().map(|&(a, b, rest)| Edge { a: cloth + a, b: cloth + b, rest }));
            let tris = top.tris.len();
            top.tris.extend(mesh.indices.as_chunks::<3>().0.iter().zip(&mesh.areas).map(|(t, &area)| (t.map(|i| cloth + i), area)));
            let deployed = step.deployed[c].unwrap_or((step.t, g.src));
            top.cloths.push(Cloth { canopy: c, confluence, lines, fabric: cloth, tris: tris..top.tris.len(), island, deployed });
        }

        top.rigid.extend(top.sticks[sticks.clone()].iter().map(|s| Edge { a: s.p, b: s.p + 1, rest: s.aft - s.fore }));
        top.islands.push(Island { src: g.src, track: RigSim::track_of(g.src), particles: start..top.w.len(), sticks });
    }
    (!top.islands.is_empty()).then_some(top)
}
