//! The rig of a rocket: sections and joints from its recovery plan or stages, their geometry, motor sections, devices and canopies.

use bowshock_model::{InternalKind, Rocket};

use super::{Canopy, Device, Ground, Joint, Rig, Section, TOL};

/// Diameter (m) assumed for a rocket with no airframe, for puffs and the flame.
const FALLBACK_DIAMETER: f64 = 0.05;

/// The rig of `rocket` (see the [module](self) for which sections and joints it has).
pub fn rig(rocket: &Rocket) -> Rig {
    let length = rocket.length();
    let diameter = rocket.reference_diameter().filter(|d| *d > 0.0).unwrap_or(FALLBACK_DIAMETER);
    let plan = rocket.recovery_plan();
    let mut stages = rocket.stages();
    stages.sort_by(|a, b| a.fore_station.total_cmp(&b.fore_station));
    // Dry mass and CG of the plan's sections whose middle lies in `[fore, aft)` (the last one up to and including `aft`).
    let mass_in = |fore: f64, aft: f64| {
        let items = plan.sections.iter().filter(|s| {
            let mid = (s.fore_station + s.aft_station) / 2.0;
            mid >= fore - TOL && (mid < aft - TOL || aft >= length - TOL)
        });
        let m = bowshock_model::MassProps::combine(items.map(|s| s.mass));
        (m.mass, if m.mass > 0.0 { m.cg } else { (fore + aft) / 2.0 })
    };
    // The plan's sections stop at every stage separation; a stage with no separation joint has no cut there to stop at.
    let split = !plan.devices.is_empty() && !plan.sections.is_empty() && stages.iter().all(|s| s.issue.is_none());
    let (mut sections, joints): (Vec<Section>, Vec<Joint>) = if split {
        let sections: Vec<Section> = plan
            .sections
            .iter()
            .map(|s| Section {
                name: s.name.clone(),
                stage: s.stage.saturating_sub(1),
                fore: s.fore_station,
                aft: s.aft_station,
                parts: (s.parts.first().and_then(|id| rocket.index_of(*id)).unwrap_or(1), s.parts.last().and_then(|id| rocket.index_of(*id)).unwrap_or(0)),
                extent: (s.extent_fore, s.extent_aft),
                mass: s.mass.mass,
                cg: s.mass.cg,
                ..Section::default()
            })
            .collect();
        // Between two sections: the opened joint of the plan, or the separation of the stage aft of it.
        let joints = (1..sections.len())
            .map(|i| match plan.joints.iter().find(|j| j.aft_section == i) {
                Some(j) => {
                    let cord: f64 = j
                        .cords
                        .iter()
                        .filter_map(|id| match rocket.internal(*id).map(|p| &p.kind) {
                            Some(InternalKind::ShockCord { length, .. }) => Some(*length),
                            _ => None,
                        })
                        .sum();
                    // A joint the user tied with no cord in the model hangs on a cord as long as the rocket.
                    let cord = if j.tethered && cord <= 0.0 {
                        length
                    } else if j.tethered {
                        cord
                    } else {
                        0.0
                    };
                    let ejection = rocket.joint_ejection(j.joint.between.1).map(|e| e.energy);
                    Joint { station: j.joint.station, tethered: j.tethered, cord, stage: None, ejection }
                }
                None => Joint { station: sections[i].fore, tethered: false, cord: 0.0, stage: Some(sections[i].stage), ejection: None },
            })
            .collect();
        (sections, joints)
    } else if stages.len() > 1 {
        let sections = stages
            .iter()
            .map(|s| {
                let (mass, cg) = mass_in(s.fore_station, s.aft_station);
                Section { name: s.name.clone(), stage: s.index.saturating_sub(1), fore: s.fore_station, aft: s.aft_station, mass, cg, ..Section::default() }
            })
            .collect();
        let joints = stages
            .windows(2)
            .map(|w| Joint { station: w[1].fore_station, tethered: false, cord: 0.0, stage: Some(w[1].index.saturating_sub(1)), ejection: None })
            .collect();
        (sections, joints)
    } else {
        let (mass, cg) = mass_in(0.0, length);
        (vec![Section { name: "Rocket".to_string(), fore: 0.0, aft: length, mass, cg, ..Section::default() }], Vec::new())
    };
    let stations = rocket.stations();
    let inside = |s: &Section, mid: f64| mid >= s.fore - TOL && mid <= s.aft + TOL;
    for s in &mut sections {
        if !split {
            // A stage or the whole rocket: the airframe parts whose middle lies in it, reaching as far as the plan's sections in it.
            let mut inner = stations.windows(2).enumerate().filter(|(_, w)| inside(s, (w[0] + w[1]) / 2.0)).map(|(i, _)| i);
            let first = inner.next();
            s.parts = first.map_or((1, 0), |a| (a, inner.next_back().unwrap_or(a)));
            let plans = plan.sections.iter().filter(|p| inside(s, (p.fore_station + p.aft_station) / 2.0));
            s.extent = plans.fold((s.fore, s.aft), |(f, a), p| (f.min(p.extent_fore), a.max(p.extent_aft)));
        }
        let radius = rocket
            .parts()
            .iter()
            .zip(stations.windows(2))
            .filter(|(_, w)| inside(s, (w[0] + w[1]) / 2.0))
            .map(|(p, _)| p.kind.fore_diameter().max(p.kind.aft_diameter()) / 2.0)
            .fold(0.0, f64::max);
        let fins = rocket
            .radials()
            .iter()
            .filter(|r| rocket.part_span(r.parent).is_some_and(|(a, b)| inside(s, (a + b) / 2.0)))
            .filter_map(|r| r.kind.fin_span())
            .fold(0.0, f64::max);
        s.reach = if radius > 0.0 { radius + fins } else { diameter / 2.0 + fins };
        s.radius = if radius > 0.0 { radius } else { diameter / 2.0 };
        let middle = (s.fore + s.aft) / 2.0;
        // By half: area and its first moment about the nose tip.
        let mut side = [(0.0, 0.0); 2];
        for (p, w) in rocket.parts().iter().zip(stations.windows(2)).filter(|(_, w)| inside(s, (w[0] + w[1]) / 2.0)) {
            for seg in p.kind.profile().windows(2) {
                let ((z0, r0), (z1, r1)) = (seg[0], seg[1]);
                let (area, at) = ((z1 - z0) * (r0 + r1), w[0] + (z0 + z1) / 2.0);
                let half = &mut side[usize::from(at > middle)];
                half.0 += area;
                half.1 += area * at;
            }
        }
        s.side = side.map(|(area, moment)| (area, if area > 0.0 { moment / area } else { middle }));
        let (mut area, mut moment) = (0.0, 0.0);
        for r in rocket.radials() {
            let Some((fore, aft)) = rocket.part_span(r.parent) else { continue };
            let (Some(one), Some((z, _))) = (r.kind.fin_area(), r.kind.fin_centroid()) else { continue };
            if inside(s, (fore + aft) / 2.0) {
                let a = one * f64::from(r.count);
                area += a;
                moment += a * (fore + r.offset + z);
            }
        }
        s.fins = (area, if area > 0.0 { moment / area } else { s.aft });
    }
    let section_at = |station: f64| sections.iter().position(|s| station < s.aft - TOL).unwrap_or(sections.len().saturating_sub(1));

    // By stage, in firing order: the section holding the aft end of its motor mounts, else its aft-most section.
    let motor_sections: Vec<usize> = (0..stages.len().max(1))
        .map(|k| {
            let stage = stages.iter().find(|s| s.index == k + 1);
            let mount_aft = stage
                .and_then(|s| s.mounts.iter().filter_map(|id| rocket.part_span(*id)).map(|(_, aft)| aft).reduce(f64::max))
                .or(stage.map(|s| s.aft_station))
                .unwrap_or(length);
            sections.iter().rposition(|s| s.stage == k && s.fore < mount_aft - TOL).or_else(|| sections.iter().rposition(|s| s.stage == k)).unwrap_or(0)
        })
        .collect();

    let mut devices = Vec::new();
    let mut canopies = Vec::new();
    for d in &plan.devices {
        let section = if split {
            d.hangs_from.min(sections.len().saturating_sub(1))
        } else {
            plan.sections.get(d.hangs_from).map_or(0, |s| section_at((s.fore_station + s.aft_station) / 2.0))
        };
        let joint = if split { d.opens.and_then(|o| plan.joints.iter().find(|j| j.joint.between == o.between)).map(|j| j.fore_section) } else { None };
        let shape = match rocket.internal(d.id).map(|p| &p.kind) {
            Some(&InternalKind::Parachute { diameter, line_count, line_length, .. }) => Some((diameter, line_count, line_length, None)),
            Some(&InternalKind::Streamer { length, width, .. }) => Some((width, 0, 0.0, Some(length))),
            _ => None,
        };
        let canopy = shape.filter(|_| d.cda > 0.0).map(|(diameter, lines, line_length, streamer)| {
            let s = &sections[section];
            let packed = rocket.part_span(d.id).map_or((s.fore + s.aft) / 2.0, |(a, b)| (a + b) / 2.0);
            let near = d.opens.map_or(packed, |o| o.station);
            // Tied at that end of the section as a piece: an avionics bay's eye bolt is on its coupler's bulkhead.
            let attach = if (near - s.fore).abs() <= (s.aft - near).abs() { s.extent.0 } else { s.extent.1 };
            canopies.push(Canopy { name: d.name.clone(), section, attach, diameter, cd_area: d.cda, lines, line_length, streamer });
            canopies.len() - 1
        });
        devices.push(Device { name: d.name.clone(), joint, home: section, canopy });
    }
    if split {
        // A joint with its own separation charge deploys a drag-free device the simulation calls "Separation", on the track of
        // its stage's motor section (it hangs from that section there).
        for oj in plan.joints.iter().filter(|oj| oj.separation.is_some()) {
            let home = motor_sections.get(sections[oj.fore_section].stage).copied().unwrap_or(0);
            devices.push(Device { name: "Separation".to_string(), joint: Some(oj.fore_section), home, canopy: None });
        }
    }
    Rig { sections, joints, devices, canopies, motor_sections, length, diameter, ground: Ground::default() }
}
