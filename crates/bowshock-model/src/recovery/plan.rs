//! Recovery plan construction: opened joints, cut airframe sections, shock-cord tethers, and deployment state timeline.

use std::collections::{BTreeMap, BTreeSet};

use super::{outline_area, DeviceKind, OpenedJoint, RecoveryBody, RecoveryDevice, RecoveryIssue, RecoveryJoint, RecoveryPlan, RecoverySection, RecoveryState};
use crate::internal::{DeployEvent, Deployment, InternalKind, InternalPart};
use crate::mass::MassProps;
use crate::rocket::Rocket;
use crate::PartId;

/// Stations closer than this (1 µm) are the same station.
const TOL: f64 = 1e-6;

/// The order events happen in: early triggers first, altitudes last (a higher one first).
fn order_key(d: Deployment) -> (u8, f64, f64) {
    let (rank, sub) = match d.event {
        DeployEvent::TimeFromLaunch => (0, 0.0),
        DeployEvent::TiltAbove(_) => (1, 0.0),
        DeployEvent::Ejection => (2, 0.0),
        DeployEvent::Apogee => (3, 0.0),
        DeployEvent::SpeedBelow(v) => (4, -v),
        DeployEvent::Altitude(h) => (5, -h),
    };
    (rank, sub, d.delay)
}

fn cmp_deploy(a: Deployment, b: Deployment) -> std::cmp::Ordering {
    let (x, y) = (order_key(a), order_key(b));
    x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)).then(x.2.total_cmp(&y.2))
}

/// A device as found in the rocket.
pub(crate) struct Found<'a> {
    pub(crate) part: &'a InternalPart,
    kind: DeviceKind,
    deploy: Deployment,
}

impl Rocket {
    /// Every junction of two consecutive airframe parts, fore to aft.
    pub fn recovery_joints(&self) -> Vec<RecoveryJoint> {
        let stations = self.stations();
        let bays = self.avionics_bays();
        let separations: Vec<(PartId, PartId)> = self.stages().iter().filter_map(|s| s.separation.map(|x| x.joint_between)).collect();
        let couplers: Vec<(f64, f64)> = self.internals.iter().filter(|p| p.kind.is_coupler()).filter_map(|p| self.part_span(p.id)).collect();
        (1..self.parts.len())
            .map(|j| {
                let (fore, aft, station) = (self.parts[j - 1].id, self.parts[j].id, stations[j]);
                RecoveryJoint {
                    station,
                    between: (fore, aft),
                    coupled: !(bays[j - 1] || bays[j]) && couplers.iter().any(|&(a, b)| a < station - TOL && b > station + TOL),
                    in_assembly: self.instances.iter().any(|i| i.members.values().any(|&m| m == fore) && i.members.values().any(|&m| m == aft)),
                    stage_separation: separations.contains(&(fore, aft)),
                }
            })
            .collect()
    }

    /// By airframe part: whether it is an avionics bay, holding a bay coupler or a coupler with flight electronics
    /// ([`MassRole::is_avionics`](crate::MassRole::is_avionics)) placed in the part or inside that coupler.
    pub(crate) fn avionics_bays(&self) -> Vec<bool> {
        let electronics: Vec<&InternalPart> =
            self.internals.iter().filter(|p| matches!(p.kind, InternalKind::MassComponent { role, .. } if role.is_avionics())).collect();
        let mut out = vec![false; self.parts.len()];
        for c in self.internals.iter().filter(|p| p.kind.is_coupler()) {
            let (Some(i), Some((a, b))) = (self.index_of(c.parent), self.part_span(c.id)) else { continue };
            let inside = |m: &InternalPart| {
                self.part_span(m.id).is_some_and(|(x, y)| {
                    let mid = (x + y) / 2.0;
                    mid > a - TOL && mid < b + TOL
                })
            };
            const LEGACY_BAY: &str = "avionics bay";
            let legacy_bay = c.name.as_deref().and_then(|n| n.get(..LEGACY_BAY.len())).is_some_and(|p| p.eq_ignore_ascii_case(LEGACY_BAY));
            if c.kind.bay().is_some() || legacy_bay || electronics.iter().any(|m| m.parent == c.parent || inside(m)) {
                out[i] = true;
            }
        }
        out
    }

    pub(crate) fn devices_found(&self) -> Vec<Found<'_>> {
        self.internals
            .iter()
            .filter_map(|p| {
                let kind = match p.kind {
                    InternalKind::Parachute { .. } => DeviceKind::Parachute,
                    InternalKind::Streamer { .. } => DeviceKind::Streamer,
                    _ => return None,
                };
                self.index_of(p.parent)?;
                let deploy = self.active_deployment(p.id)?;
                Some(Found { part: p, kind, deploy })
            })
            .collect()
    }

    /// The parachute or streamer `device` as found in the rocket.
    pub(super) fn device_found(&self, device: PartId) -> Option<Found<'_>> {
        self.devices_found().into_iter().find(|d| d.part.id == device)
    }

    /// The joint (index into `joints`) the default rule gives `device`, with `bays` the avionics bays
    /// ([`avionics_bays`](Self::avionics_bays)).
    pub(crate) fn default_joint(&self, device: &InternalPart, joints: &[RecoveryJoint], bays: &[bool]) -> Option<usize> {
        let p = self.index_of(device.parent)?;
        let (here, there) = (self.part_span(device.id)?, self.part_span(device.parent)?);
        let fore_half = (here.0 + here.1) / 2.0 <= (there.0 + there.1) / 2.0;
        let fore = p.checked_sub(1);
        let aft = (p < joints.len()).then_some(p);
        let order = if fore_half { [fore, aft] } else { [aft, fore] };
        // The end of the tube on an avionics bay's side first: joint `k` lies between parts `k` and `k + 1`.
        let at_bay = |k: &usize| bays[if *k < p { *k } else { *k + 1 }];
        let usable = |k: &usize| (joints[*k].eligible() && !joints[*k].coupled) || self.exits_at_staging(device, joints, *k);
        order.into_iter().flatten().filter(at_bay).chain(order.into_iter().flatten()).find(usable)
    }

    /// Whether `device` comes out of the fore end of its own tube once the stage ahead separates at joint `k`: nothing solid (a
    /// bulkhead without a hole) stands between it and that end. Staging opens the joint, so it is no recovery cut.
    fn exits_at_staging(&self, device: &InternalPart, joints: &[RecoveryJoint], k: usize) -> bool {
        let j = &joints[k];
        if !j.stage_separation || j.in_assembly || j.between.1 != device.parent {
            return false;
        }
        let Some((fore, _)) = self.part_span(device.id) else { return false };
        !self.internals.iter().any(|b| {
            b.parent == device.parent
                && self.bulkhead(b.id).is_some()
                && !self.is_ring(b.id)
                && self.part_span(b.id).is_some_and(|(a, z)| z > j.station + TOL && a < fore - TOL)
        })
    }

    /// The joint (index into `joints`) device `part` opens, and whether the user chose it (a chosen joint that no longer fits is
    /// ignored, and so is its `chosen` flag).
    pub(crate) fn device_open_index(&self, part: &InternalPart, joints: &[RecoveryJoint], bays: &[bool]) -> (Option<usize>, bool) {
        match self.recovery.opens.get(&part.id) {
            Some(None) => (None, true),
            Some(&Some(aft)) => match self.valid_joint_index(joints, aft) {
                Some(k) => (Some(k), true),
                None => (self.default_joint(part, joints, bays), false),
            },
            None => (self.default_joint(part, joints, bays), false),
        }
    }

    pub(super) fn valid_joint_index(&self, joints: &[RecoveryJoint], aft: PartId) -> Option<usize> {
        joints.iter().position(|j| j.between.1 == aft && j.eligible())
    }

    /// The recovery of the rocket: joints that open, the sections they cut, what each device hangs from, and the states between.
    pub fn recovery_plan(&self) -> RecoveryPlan {
        let joints = self.recovery_joints();
        let bays = self.avionics_bays();
        let found = self.devices_found();
        let opens: Vec<(Option<usize>, bool)> = found.iter().map(|d| self.device_open_index(d.part, &joints, &bays)).collect();
        let separations: Vec<(usize, DeployEvent)> =
            self.recovery.separations.iter().filter_map(|(&aft, &e)| self.valid_joint_index(&joints, aft).map(|k| (k, e))).collect();

        let mut cuts: BTreeMap<usize, (Vec<usize>, Option<DeployEvent>)> = BTreeMap::new();
        // A stage separation is opened by staging, not by the device that comes out of it: no cut, no cord ties the stages.
        for (i, (k, _)) in opens.iter().enumerate() {
            if let Some(k) = k.filter(|&k| !joints[k].stage_separation) {
                cuts.entry(k).or_default().0.push(i);
            }
        }
        for &(k, e) in &separations {
            cuts.entry(k).or_default().1 = Some(e);
        }
        let cut_list: Vec<usize> = cuts.keys().copied().collect();

        let stations = self.stations();
        let ranges = self.section_ranges(&cut_list, &joints);
        let section_of = |i: usize| ranges.iter().position(|&(a, b)| i >= a && i <= b).unwrap_or(0);
        let sections = self.build_sections(&ranges, &stations, &section_of);
        let cords = self.assign_shock_cords(&joints, &bays, &cuts, &cut_list, &section_of);
        let devices = self.build_devices(&found, &opens, &joints, &section_of);
        let opened = self.build_opened_joints(&found, &joints, &cuts, &cut_list, &cords, &section_of);

        let mut plan = RecoveryPlan { devices, joints: opened, sections, states: Vec::new() };
        plan.states = self.recovery_states(&plan, &opens, &separations, &cut_list);
        plan
    }

    /// Index of the core airframe part owning `id` (axial, radial, internal, or pod member).
    fn core_index(&self, id: PartId) -> Option<usize> {
        self.index_of(id)
            .or_else(|| self.radial(id).and_then(|r| self.index_of(r.parent)))
            .or_else(|| self.internal(id).and_then(|p| self.index_of(p.parent)))
            .or_else(|| self.pod_of(id).and_then(|r| self.index_of(r.parent)))
    }

    /// Inclusive part-index ranges cut at every opened joint and stage separation.
    fn section_ranges(&self, cut_list: &[usize], joints: &[RecoveryJoint]) -> Vec<(usize, usize)> {
        if self.parts.is_empty() {
            return Vec::new();
        }
        let bounds: BTreeSet<usize> = cut_list.iter().copied().chain((0..joints.len()).filter(|&k| joints[k].stage_separation)).collect();
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        let mut start = 0;
        for &k in &bounds {
            ranges.push((start, k));
            start = k + 1;
        }
        ranges.push((start, self.parts.len().saturating_sub(1)));
        ranges
    }

    fn build_sections(&self, ranges: &[(usize, usize)], stations: &[f64], section_of: &impl Fn(usize) -> usize) -> Vec<RecoverySection> {
        let stages = self.stages();
        let stage_at = |i: usize| {
            let mid = (stations[i] + stations[i + 1]) / 2.0;
            stages.iter().find(|s| mid >= s.fore_station - TOL && mid < s.aft_station + TOL).or(stages.first()).map_or(1, |s| s.index)
        };
        let mut masses: Vec<Vec<MassProps>> = vec![Vec::new(); ranges.len()];
        for (id, m) in self.component_masses() {
            if let Some(i) = self.core_index(id) {
                masses[section_of(i)].push(m);
            }
        }
        if let Some(b) = self.active_configuration().ballast {
            if !ranges.is_empty() {
                let i = (0..self.parts.len()).rev().find(|&i| stations[i] <= b.station + TOL).unwrap_or(0);
                masses[section_of(i)].push(MassProps::point(b.mass, b.station));
            }
        }
        let mut contents: Vec<Vec<PartId>> = vec![Vec::new(); ranges.len()];
        let mut extents: Vec<(f64, f64)> = ranges.iter().map(|&(a, b)| (stations[a], stations[b + 1])).collect();
        for id in self.ids() {
            let Some(i) = self.core_index(id) else { continue };
            let s = section_of(i);
            if self.index_of(id).is_none() {
                contents[s].push(id);
            }
            if let Some((fore, aft)) = self.part_span(id) {
                extents[s] = (extents[s].0.min(fore), extents[s].1.max(aft));
            }
        }
        ranges
            .iter()
            .zip(contents)
            .enumerate()
            .map(|(index, (&(a, b), contents))| {
                let parts = &self.parts[a..=b];
                let names: Vec<String> = parts.iter().map(|p| p.display_name()).collect();
                let name = if names.len() == 1 { names[0].clone() } else { format!("{} to {}", names[0], names[names.len() - 1]) };
                let (mut max_d, mut profile) = (0.0f64, 0.0);
                for p in parts {
                    max_d = max_d.max(p.kind.fore_diameter()).max(p.kind.aft_diameter());
                    profile += outline_area(&p.kind.profile());
                }
                let ids: Vec<PartId> = parts.iter().map(|p| p.id).collect();
                let fin_area = self.radials.iter().filter(|r| ids.contains(&r.parent)).filter_map(|r| r.kind.fin_area().map(|a| a * f64::from(r.count))).sum();
                RecoverySection {
                    index,
                    stage: stage_at(a),
                    anchor: ids[0],
                    parts: ids,
                    contents,
                    name,
                    fore_station: stations[a],
                    aft_station: stations[b + 1],
                    length: stations[b + 1] - stations[a],
                    extent_fore: extents[index].0,
                    extent_aft: extents[index].1,
                    mass: MassProps::combine(masses[index].iter().copied()),
                    max_diameter: max_d,
                    profile_area: profile,
                    fin_area,
                }
            })
            .collect()
    }

    /// Assigns each shock cord to the opened joint at the bay end of its tube, else the nearest bounding opened joint.
    fn assign_shock_cords(
        &self,
        joints: &[RecoveryJoint],
        bays: &[bool],
        cuts: &BTreeMap<usize, (Vec<usize>, Option<DeployEvent>)>,
        cut_list: &[usize],
        section_of: &impl Fn(usize) -> usize,
    ) -> BTreeMap<usize, Vec<PartId>> {
        let mut cords: BTreeMap<usize, Vec<PartId>> = BTreeMap::new();
        for p in self.internals.iter().filter(|p| matches!(p.kind, InternalKind::ShockCord { .. })) {
            let (Some(i), Some((a, b))) = (self.index_of(p.parent), self.part_span(p.id)) else { continue };
            let s = section_of(i);
            let mid = (a + b) / 2.0;
            let nearest = |x: &usize, y: &usize| (joints[*x].station - mid).abs().total_cmp(&(joints[*y].station - mid).abs());
            let ends = [i.checked_sub(1), (i + 1 < self.parts.len()).then_some(i)];
            let at_bay = ends.into_iter().flatten().filter(|&k| cuts.contains_key(&k) && bays[if k < i { k } else { k + 1 }]).min_by(nearest);
            let bounding = cut_list.iter().copied().filter(|&k| section_of(k) == s || section_of(k + 1) == s);
            if let Some(k) = at_bay.or_else(|| bounding.min_by(nearest)) {
                cords.entry(k).or_default().push(p.id);
            }
        }
        cords
    }

    fn build_devices(
        &self,
        found: &[Found<'_>],
        opens: &[(Option<usize>, bool)],
        joints: &[RecoveryJoint],
        section_of: &impl Fn(usize) -> usize,
    ) -> Vec<RecoveryDevice> {
        found
            .iter()
            .zip(opens)
            .map(|(d, &(k, chosen))| {
                let own = section_of(self.index_of(d.part.parent).unwrap_or(0));
                let override_section = self.recovery.hangs_from.get(&d.part.id).and_then(|&a| self.index_of(a)).map(section_of);
                let cda = match d.part.kind {
                    InternalKind::Parachute { diameter, cd, .. } => cd * std::f64::consts::FRAC_PI_4 * diameter * diameter,
                    InternalKind::Streamer { length, width, cd, .. } => cd * length * width,
                    _ => 0.0,
                };
                RecoveryDevice {
                    id: d.part.id,
                    kind: d.kind,
                    name: d.part.display_name(),
                    parent: d.part.parent,
                    deploy: d.deploy,
                    cda,
                    opens: k.map(|k| joints[k]),
                    opens_chosen: chosen,
                    hangs_from: override_section.unwrap_or(own),
                    hang_chosen: override_section.is_some(),
                }
            })
            .collect()
    }

    fn build_opened_joints(
        &self,
        found: &[Found<'_>],
        joints: &[RecoveryJoint],
        cuts: &BTreeMap<usize, (Vec<usize>, Option<DeployEvent>)>,
        cut_list: &[usize],
        cords: &BTreeMap<usize, Vec<PartId>>,
        section_of: &impl Fn(usize) -> usize,
    ) -> Vec<OpenedJoint> {
        cut_list
            .iter()
            .map(|&k| {
                let (by, sep) = &cuts[&k];
                let triggers = by.iter().map(|&d| found[d].deploy).chain(sep.map(|e| Deployment { event: e, delay: 0.0 }));
                let trigger = triggers.min_by(|&a, &b| cmp_deploy(a, b)).unwrap_or_default();
                let cord_ids = cords.get(&k).cloned().unwrap_or_default();
                let stored = self.recovery.tethered.get(&joints[k].between.1).copied();
                OpenedJoint {
                    joint: joints[k],
                    opened_by: by.iter().map(|&d| found[d].part.id).collect(),
                    separation: *sep,
                    trigger,
                    tethered: stored.unwrap_or(!cord_ids.is_empty()),
                    tether_chosen: stored.is_some(),
                    cords: cord_ids,
                    fore_section: section_of(k),
                    aft_section: section_of(k + 1),
                }
            })
            .collect()
    }

    /// Every stage whole, then the state after each distinct trigger.
    fn recovery_states(
        &self,
        plan: &RecoveryPlan,
        opens: &[(Option<usize>, bool)],
        separations: &[(usize, DeployEvent)],
        cut_list: &[usize],
    ) -> Vec<RecoveryState> {
        // Triggers: (when, device or none, joint index into plan.joints).
        let joint_slot = |k: usize| cut_list.iter().position(|&c| c == k);
        let mut triggers: Vec<(Deployment, Option<PartId>, Option<usize>)> = plan
            .devices
            .iter()
            .zip(opens)
            .map(|(d, (k, _))| (d.deploy, Some(d.id), k.and_then(joint_slot)))
            .chain(separations.iter().map(|&(k, e)| (Deployment { event: e, delay: 0.0 }, None, joint_slot(k))))
            .collect();
        triggers.sort_by(|a, b| cmp_deploy(a.0, b.0));

        let bodies = |open: &BTreeSet<usize>, deployed: &[PartId]| -> Vec<RecoveryBody> {
            let n = plan.sections.len();
            let mut root: Vec<usize> = (0..n).collect();
            fn find(root: &mut [usize], mut i: usize) -> usize {
                while root[i] != i {
                    root[i] = root[root[i]];
                    i = root[i];
                }
                i
            }
            // A stage separation ties nothing: the stages come down apart.
            for (i, j) in plan.joints.iter().enumerate() {
                if !open.contains(&i) || j.tethered {
                    let (a, b) = (find(&mut root, j.fore_section), find(&mut root, j.aft_section));
                    root[b] = a;
                }
            }
            let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
            for s in 0..n {
                let r = find(&mut root, s);
                match groups.iter_mut().find(|g| g.0 == r) {
                    Some(g) => g.1.push(s),
                    None => groups.push((r, vec![s])),
                }
            }
            groups
                .into_iter()
                .map(|(_, sections)| RecoveryBody {
                    devices: deployed.iter().copied().filter(|d| plan.device(*d).is_some_and(|d| sections.contains(&d.hangs_from))).collect(),
                    mass: sections.iter().map(|&s| plan.sections[s].mass.mass).sum(),
                    sections,
                })
                .collect()
        };

        let mut states = vec![RecoveryState { trigger: None, deployed: Vec::new(), opened: Vec::new(), bodies: bodies(&BTreeSet::new(), &[]) }];
        let (mut open, mut deployed): (BTreeSet<usize>, Vec<PartId>) = (BTreeSet::new(), Vec::new());
        let mut i = 0;
        while i < triggers.len() {
            let when = triggers[i].0;
            let (mut now, mut opened) = (Vec::new(), Vec::new());
            while i < triggers.len() && cmp_deploy(triggers[i].0, when).is_eq() {
                if let Some(d) = triggers[i].1 {
                    now.push(d);
                }
                if let Some(j) = triggers[i].2 {
                    if open.insert(j) {
                        opened.push(j);
                    }
                }
                i += 1;
            }
            deployed.extend(&now);
            states.push(RecoveryState { trigger: Some(when), deployed: now, opened, bodies: bodies(&open, &deployed) });
        }
        states
    }

    /// What is wrong with the recovery plan; empty for a sound one. A rocket with no devices and no separations has none (a
    /// missing device is the health list's business).
    pub fn recovery_issues(&self) -> Vec<RecoveryIssue> {
        let plan = self.recovery_plan();
        let mut out = Vec::new();
        for d in &plan.devices {
            match d.opens {
                None if !d.opens_chosen => out.push(RecoveryIssue::NoJoint { device: d.id }),
                Some(j) => {
                    let own = plan.section_of(d.parent);
                    let at_end = if j.stage_separation {
                        own.is_some() && own == plan.section_of(j.between.1)
                    } else {
                        plan.joint_by_aft(j.between.1).is_some_and(|o| own == Some(o.fore_section) || own == Some(o.aft_section))
                    };
                    if !at_end {
                        out.push(RecoveryIssue::NotAtJoint { device: d.id, joint: j.between });
                    }
                }
                None => {}
            }
        }
        // A piece with no canopy is loose only when its stage comes apart: a stage that comes down whole tumbles by design.
        let last = plan.last_state();
        let stage = |b: &RecoveryBody| plan.sections[b.sections[0]].stage;
        for b in last.bodies.iter().filter(|b| b.devices.is_empty()) {
            if last.bodies.iter().filter(|o| stage(o) == stage(b)).count() > 1 {
                out.push(RecoveryIssue::FreeFall { part: plan.sections[b.sections[0]].anchor });
            }
        }
        out
    }
}
