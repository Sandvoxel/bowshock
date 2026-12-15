//! Building, stepping and snapshotting the simulation.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use bowshock_sim::rng::Rng;
use bowshock_sim::FlightResult;
use glam::{DQuat, DVec3};

use super::air::Track;
use super::constraints::{collide, end_pos, lift_to_floor, project_edge, project_pin, project_rigid, weighted_mean};
use super::forces::{body_air, canopy_moments};
use super::mesh::canopy_mesh;
use super::topology::{self, Topology};
use super::{
    Baked, RigSim, Snapshot, State, BREATH, BREATH_RATE, DAMPING, DT, GRAVITY, ITERATIONS, LANDED_FADE, MAX_GUST, MAX_RELATIVE, NEXT_BAKE, NORMAL_CD,
    SNAP_EVERY, TAIL,
};
use crate::simulate::rig::{self, Rig, Src};

impl RigSim {
    /// Simulates the rig of `result` over the whole flight, to [`TAIL`] seconds past its last landing.
    pub fn bake(rig: &Rig, result: &Arc<FlightResult>) -> Baked {
        RigSim::new(rig, result).run()
    }

    /// Runs the whole flight once, keeping a snapshot every [`SNAP_EVERY`] steps.
    pub(super) fn run(self) -> Baked {
        let mut snapshots = Vec::new();
        let mut s = State::default();
        loop {
            if s.n.is_multiple_of(SNAP_EVERY) {
                let snap = self.snapshot(&s);
                s = self.restore(&snap);
                snapshots.push(snap);
            }
            if s.n >= self.end {
                break;
            }
            self.advance(&mut s);
        }
        Baked { sim: self, snapshots, id: NEXT_BAKE.fetch_add(1, Ordering::Relaxed) }
    }

    /// The static part of the simulation of `rig` over `result`.
    pub(super) fn new(rig: &Rig, result: &Arc<FlightResult>) -> Self {
        let meshes = rig.canopies.iter().map(|c| Arc::new(canopy_mesh(c))).collect();
        let mut sim =
            RigSim { rig: rig.clone(), result: result.clone(), steps: Vec::new(), tracks: Vec::new(), meshes, topologies: Vec::new(), end: 0, body_drag: true };
        if result.trajectory.samples.is_empty() || rig.sections.is_empty() {
            return sim;
        }
        let srcs = std::iter::once(Src::Main).chain((0..result.branches.len()).map(Src::Branch));
        // The gusts are seeded by the flight, so a bake is the same every time and two flights differ.
        let seed = result.summary.apogee.to_bits() ^ result.trajectory.samples.len() as u64;
        sim.tracks = srcs
            .enumerate()
            .map(|(i, src)| Track::new(rig::trajectory(result, src), rig::landed_at(result, src), Rng::new(seed.wrapping_add(i as u64)).next_u64()))
            .collect();
        sim.steps = rig::timeline(rig, result).steps;
        sim.topologies = sim.steps.iter().map(|step| topology::build(rig, step, &sim.meshes)).collect();
        let last = sim.tracks.iter().map(|t| t.land).filter(|t| t.is_finite()).fold(0.0, f64::max);
        sim.end = ((last + TAIL) / DT).ceil() as u64;
        sim
    }

    /// The topology of timeline step `k`, if anything is simulated then.
    pub(super) fn topology(&self, k: usize) -> Option<&Topology> {
        self.topologies.get(k).and_then(Option::as_ref)
    }

    /// Fills `s.low` for `top`: by particle, its floor above the ground. Over terrain each island stands on the ground's plane
    /// under its sections' anchor (three height lookups per island), good across the few metres it spans.
    fn lows(&self, top: &Topology, s: &mut State) {
        s.low.clone_from(&top.floor);
        let ground = &self.rig.ground;
        if ground.is_flat() {
            return;
        }
        for island in &top.islands {
            let range = island.particles.clone();
            let sticks = island.stick_particles();
            let c = if sticks.is_empty() { s.x[range.start] } else { weighted_mean(&top.anchor[sticks.clone()], &s.x[sticks]) };
            let g0 = ground.at(c.x, c.y);
            let gx = (ground.at(c.x + 1.0, c.y) - ground.at(c.x - 1.0, c.y)) / 2.0;
            let gy = (ground.at(c.x, c.y + 1.0) - ground.at(c.x, c.y - 1.0)) / 2.0;
            for i in range {
                s.low[i] += g0 + gx * (s.x[i].x - c.x) + gy * (s.x[i].y - c.y);
            }
        }
    }

    /// The index in [`tracks`](Self::tracks) of trajectory `src`.
    pub(super) fn track_of(src: Src) -> usize {
        src.branch().map_or(0, |i| i + 1)
    }

    /// Advances `s` by one step: applies the rig's changes up to the step's end, then gravity and air forces, the constraints and
    /// contacts, and finally shifts each island onto its trajectory.
    pub(super) fn advance(&self, s: &mut State) {
        let t0 = s.n as f64 * DT;
        let t1 = (s.n + 1) as f64 * DT;
        while s.k + 1 < self.steps.len() && self.steps[s.k + 1].t <= t1 {
            let at = self.steps[s.k + 1].t;
            self.transition(s, s.k + 1, at);
        }
        s.n += 1;
        let Some(top) = self.topology(s.k) else { return };
        self.lows(top, s);
        let State { x, v, q, prev, parted, low, .. } = s;

        for (ii, island) in top.islands.iter().enumerate() {
            let track = &self.tracks[island.track];
            let air = track.at(t0);
            let fade = if t0 < track.land { 1.0 } else { (-(t0 - track.land) / LANDED_FADE).exp() };
            let rho = air.rho * fade;
            let range = island.particles.clone();
            for i in range.clone() {
                v[i].z -= GRAVITY * DT;
                let iso = top.iso[i];
                if iso > 0.0 {
                    let rel = v[i] - air.wind;
                    let k = (0.5 * rho * iso * top.w[i] * rel.length() * DT).min(1.0);
                    v[i] -= rel * k;
                }
            }
            if self.body_drag {
                for stick in &top.sticks[island.sticks.clone()] {
                    // Each section in the gust where it is: pieces metres apart are pushed at different times and rates.
                    let middle = (x[stick.p as usize] + x[stick.p as usize + 1]) / 2.0;
                    body_air(stick, x, v, &top.w, air.wind + track.gusts.at(middle) * fade, rho);
                }
            }
            for cloth in top.cloths.iter().filter(|c| c.island == ii) {
                let share = rig::inflation(&self.result, cloth.deployed.1, cloth.deployed.0, t0);
                if share <= 0.0 {
                    continue;
                }
                let mesh = &self.meshes[cloth.canopy];
                let canopy = &self.rig.canopies[cloth.canopy];
                let tris = &top.tris[cloth.tris.clone()];
                let verts = cloth.vertices(mesh);
                let centre = x[verts.clone()].iter().sum::<DVec3>() / verts.len() as f64;
                let wind = air.wind + track.gusts.at(centre) * fade;
                let through = v[verts.clone()].iter().sum::<DVec3>() / verts.len() as f64 - wind;
                let speed = through.length();
                // The canopy's axis, from where its lines meet to its apex (a crumpled or streaming canopy still faces the way
                // its apex trails).
                let axis = (x[cloth.fabric as usize] - end_pos(x, cloth.confluence)).normalize_or_zero();
                // The air fills the canopy only as far as it blows into the mouth along the axis (none when turned over), and a
                // filled canopy breathes: its mouth pressure swells and slackens at its shedding frequency.
                let pressure = if mesh.pressure > 0.0 {
                    let inflow = (-through.dot(axis)).max(0.0);
                    let breath = 1.0 + BREATH * (std::f64::consts::TAU * BREATH_RATE / canopy.diameter.max(0.05).sqrt() * t0 + cloth.canopy as f64).sin();
                    mesh.pressure * 0.5 * rho * inflow * inflow * share * breath
                } else {
                    0.0
                };
                let drag = 0.5 * rho * NORMAL_CD * share;
                for &(tri, rest) in tris {
                    let [a, b, c] = tri.map(|i| i as usize);
                    let cross = (x[b] - x[a]).cross(x[c] - x[a]);
                    let len = cross.length();
                    if len < 1e-12 {
                        continue;
                    }
                    let n = cross / len;
                    let rel = (v[a] + v[b] + v[c]) / 3.0 - wind;
                    let vn = rel.dot(n);
                    let area = (len / 2.0).min(2.0 * rest);
                    let impulse = n * (area / 3.0 * (pressure - drag * vn * vn.abs()) * DT);
                    for i in [a, b, c] {
                        v[i] += (impulse * top.w[i]).clamp_length_max(MAX_GUST);
                    }
                }
                if mesh.pressure > 0.0 && speed > 1e-6 {
                    canopy_moments(x, v, &top.w, verts, axis, -through / speed, 0.5 * rho * speed * speed * canopy.cd_area * share, centre, cloth.canopy);
                }
            }
            let sticks = island.stick_particles();
            let mean = weighted_mean(&top.anchor[sticks.clone()], &v[sticks.clone()]);
            let keep = 1.0 - (DAMPING * DT).min(1.0);
            for vi in &mut v[island.loose_particles()] {
                let rel = (*vi - mean) * keep;
                *vi = mean + rel.clamp_length_max(MAX_RELATIVE);
            }
        }

        prev.clear();
        prev.extend_from_slice(x);
        for (xi, vi) in x.iter_mut().zip(v.iter()) {
            *xi += *vi * DT;
        }
        for _ in 0..ITERATIONS {
            project_rigid(top, x);
            for e in &top.soft {
                project_edge(x, &top.w, e, false);
            }
            for e in &top.tethers {
                project_edge(x, &top.w, e, false);
            }
            for p in &top.pins {
                project_pin(x, &top.w, p);
            }
        }
        lift_to_floor(x, prev, low);
        collide(top, low, x, prev, parted, true);
        project_rigid(top, x);
        collide(top, low, x, prev, parted, true);
        // Keeping the sticks their length, and lifting them off the ground, can push one back into another (a pile on landing):
        // the sections again, the ground holding what it supports.
        project_rigid(top, x);
        lift_to_floor(x, prev, low);
        collide(top, low, x, prev, parted, false);
        for ((vi, xi), pi) in v.iter_mut().zip(x.iter()).zip(prev.iter()) {
            *vi = (*xi - *pi) / DT;
        }

        for island in &top.islands {
            let range = island.particles.clone();
            let sticks = island.stick_particles();
            let mean = weighted_mean(&top.anchor[sticks.clone()], &v[sticks.clone()]);
            for vi in &mut v[island.loose_particles()] {
                *vi = mean + (*vi - mean).clamp_length_max(MAX_RELATIVE);
            }
            let track = &self.tracks[island.track];
            if t1 >= track.land {
                continue;
            }
            let target = track.at(t1);
            let mut dx = target.pos - weighted_mean(&top.anchor[sticks.clone()], &x[sticks.clone()]);
            // Near the ground the island stops short as one, so its sections stay clear of its ropes and fabric.
            dx.z += sticks.map(|i| low[i] - (x[i].z + dx.z)).fold(0.0, f64::max);
            let dv = target.vel - mean;
            for i in range {
                x[i] += dx;
                v[i] += dv;
                if x[i].z < low[i] {
                    x[i].z = low[i];
                    v[i].z = v[i].z.max(0.0);
                }
            }
        }

        for (qi, stick) in q.iter_mut().zip(&top.sticks) {
            let p = stick.p as usize;
            if let Some(nose) = (x[p] - x[p + 1]).try_normalize() {
                *qi = (DQuat::from_rotation_arc(*qi * DVec3::X, nose) * *qi).normalize();
            }
        }
    }

    /// `s` stored compactly.
    fn snapshot(&self, s: &State) -> Snapshot {
        let mut x = Vec::with_capacity(s.x.len());
        if let Some(top) = self.topology(s.k) {
            let t = s.n as f64 * DT;
            for island in &top.islands {
                let at = self.tracks[island.track].at(t).pos;
                x.extend(s.x[island.particles.clone()].iter().map(|p| (*p - at).as_vec3().to_array()));
            }
        }
        Snapshot {
            n: s.n,
            k: s.k,
            x,
            v: s.v.iter().map(|v| v.as_vec3().to_array()).collect(),
            q: s.q.iter().map(|q| q.as_quat().to_array()).collect(),
            parted: s.parted.clone(),
        }
    }

    /// The state `snap` stores.
    pub(super) fn restore(&self, snap: &Snapshot) -> State {
        let mut x = Vec::with_capacity(snap.x.len());
        if let Some(top) = self.topology(snap.k) {
            let t = snap.n as f64 * DT;
            for island in &top.islands {
                let at = self.tracks[island.track].at(t).pos;
                x.extend(snap.x[island.particles.clone()].iter().map(|p| at + glam::Vec3::from_array(*p).as_dvec3()));
            }
        }
        State {
            n: snap.n,
            k: snap.k,
            x,
            v: snap.v.iter().map(|v| glam::Vec3::from_array(*v).as_dvec3()).collect(),
            q: snap.q.iter().map(|q| glam::Quat::from_array(*q).as_dquat()).collect(),
            prev: Vec::new(),
            parted: snap.parted.clone(),
            low: Vec::new(),
        }
    }
}
