//! Builds the simulation [`Vehicle`] and [`SimInput`] from a rocket.

use bowshock_model as model;
use bowshock_model::{EventKind, PartId, RadialKind, Rocket};
use bowshock_motors::MotorDb;

use super::geometry::{add_radial, body_segment, part_label, pod_whole_label};
use super::stage_motor::{stage_motor, timing};
use super::{descent, BridgeError, Phase};
use crate::flight::{Launch, SimInput};
use crate::vehicle::{BodyKind, BodySegment, Label, Labels, MassProps, StageMass, TubeFinSet, Vehicle};

fn sim_mass(m: model::MassProps) -> MassProps {
    MassProps { mass: m.mass, cg: m.cg, i_long: m.i_long, i_rot: m.i_rot }
}

/// Builds the simulation [`Vehicle`] of `rocket` flying `phase` with the active configuration's motors.
/// Errors: [`BridgeError`] for no parts, a missing stage or a motor absent from `motors`.
pub fn vehicle(rocket: &Rocket, motors: &MotorDb, phase: Phase) -> Result<Vehicle, BridgeError> {
    if rocket.parts().is_empty() {
        return Err(BridgeError::EmptyRocket);
    }
    let stages = rocket.stages();
    let first = phase.first_stage();
    if first > stages.len() {
        return Err(BridgeError::NoSuchStage(first));
    }

    let stations = rocket.stations();
    let body: Vec<BodySegment> = rocket.parts().iter().zip(&stations).map(|(p, &z)| body_segment(p, z)).collect();
    let mut labels = Labels { body: rocket.parts().iter().map(|p| part_label(p, 1.0)).collect(), ..Labels::default() };
    let (mut fin_sets, mut protuberances) = (Vec::new(), Vec::new());
    for r in rocket.radials() {
        add_radial(rocket, r, &[0.0], None, &mut fin_sets, &mut protuberances, &mut labels);
    }

    let (config, mounts) = (rocket.active_configuration(), rocket.motor_mounts());
    let mut owned: Vec<(usize, model::MassProps)> = rocket.component_masses().into_iter().filter_map(|(id, m)| Some((stage_of_any(rocket, id)?, m))).collect();
    if let Some(b) = config.ballast {
        // The stage whose span holds the ballast's station (the nearest end otherwise).
        let holder = stages.iter().find(|s| b.station >= s.fore_station && b.station <= s.aft_station).or_else(|| stages.last());
        owned.extend(holder.map(|s| (s.index, model::MassProps::point(b.mass, b.station))));
    }
    let mut sim_stages = Vec::new();
    for stage in stages.iter().filter(|s| s.index >= first) {
        let mut dry = sim_mass(model::MassProps::combine(owned.iter().filter(|(s, _)| *s == stage.index).map(|(_, m)| *m)));
        if dry.mass <= 0.0 {
            dry.cg = 0.5 * (stage.fore_station + stage.aft_station);
        }
        sim_stages.push(StageMass {
            dry,
            fore_station: stage.fore_station,
            aft_station: stage.aft_station,
            motor: stage_motor(rocket, config, motors, stage, &mounts, stage.index == first)?,
            separation: timing(config, stage.index, EventKind::Separation),
        });
    }

    let mut v = Vehicle { reference_diameter: 0.0, body, fin_sets, tube_fins: Vec::new(), protuberances, stages: sim_stages, labels };
    if first > 1 {
        v = v.truncated(stages[first - 1].aft_station);
    }
    // The reference is the core's: the pods are off-axis bodies referred to it.
    v.reference_diameter = 2.0 * v.body.iter().map(|b| b.fore_radius.max(b.aft_radius)).fold(0.0, f64::max);
    add_pods(rocket, first, &mut v);
    Ok(v)
}

/// The stage (index from 1) of part `id`, a part of a pod included: it flies with the stage of the core part its pod stands on.
pub(super) fn stage_of_any(rocket: &Rocket, id: PartId) -> Option<usize> {
    match rocket.pod_of(id) {
        Some(pod) => rocket.stage_of(pod.parent),
        None => rocket.stage_of(id),
    }
}

/// A zero-size tube between two bodies: it ends each neighbour in a point so a pod's aft end has its own base and the next segment no forward face.
fn separator(station: f64) -> BodySegment {
    BodySegment { station, length: 0.0, fore_radius: 0.0, aft_radius: 0.0, kind: BodyKind::Tube, tip_radius: 0.0, roughness: 0.0, aft_bore_radius: 0.0 }
}

/// Adds the pods that fly from model stage `first` to `v`: each copy is a body of its own ahead of the core's, closed by a [`separator`].
/// A pod part's drag override is shared over the copies; a pod's own override goes whole on its first component.
fn add_pods(rocket: &Rocket, first: usize, v: &mut Vehicle) {
    let mut bodies: Vec<BodySegment> = Vec::new();
    let mut body_labels: Vec<Label> = Vec::new();
    for pod in rocket.pods() {
        if rocket.stage_of(pod.parent).is_some_and(|s| s < first) {
            continue;
        }
        let (Some(frame), Some(sub), Some(content)) = (rocket.pod_frame(pod), rocket.pod_rocket(pod.id), pod.kind.pod_body()) else {
            continue;
        };
        let whole = pod_whole_label(pod);
        let pod_label = || whole.clone().unwrap_or_else(|| Label { name: pod.display_name(), part: Some(pod.id), ..Label::default() });
        let starts = (body_labels.len(), v.labels.tube_fins.len(), v.labels.fin_sets.len(), v.labels.protuberances.len());
        let copies = u32::from(pod.count.max(1));
        if content.is_open_tube() {
            let RadialKind::Pod { gap, .. } = pod.kind else { continue };
            let body_radius = rocket.radial_base_radius(pod).unwrap_or(0.0);
            let before = v.tube_fins.len();
            tube_fin_sets(&sub, frame.station, copies, body_radius, gap, &mut v.tube_fins);
            v.labels.tube_fins.extend((before..v.tube_fins.len()).map(|_| pod_label()));
        } else {
            let segments: Vec<BodySegment> = sub.parts().iter().zip(sub.stations()).map(|(p, z)| body_segment(p, frame.station + z)).collect();
            if !segments.is_empty() {
                let share = 1.0 / f64::from(copies);
                for _ in 0..copies {
                    bodies.extend(segments.iter().cloned());
                    bodies.push(separator(frame.station));
                    body_labels.extend(sub.parts().iter().map(|p| whole.clone().unwrap_or_else(|| part_label(p, share))));
                    body_labels.push(pod_label());
                }
            }
        }
        for r in content.radials() {
            add_radial(rocket, r, &frame.angles, whole.as_ref(), &mut v.fin_sets, &mut v.protuberances, &mut v.labels);
        }
        // The pod's own override goes on its first component.
        if let Some(c) = pod.cd_override {
            let first_label = body_labels
                .get_mut(starts.0)
                .or(v.labels.tube_fins.get_mut(starts.1))
                .or(v.labels.fin_sets.get_mut(starts.2))
                .or(v.labels.protuberances.get_mut(starts.3));
            if let Some(l) = first_label {
                l.cd_override = Some(c);
            }
        }
    }
    bodies.append(&mut v.body);
    v.body = bodies;
    body_labels.append(&mut v.labels.body);
    v.labels.body = body_labels;
}

/// The tube fin sets of an open pod: one per run of butted same-diameter tubes, `copies` tubes each, against a body of radius `body_radius` with `gap` between.
fn tube_fin_sets(pod: &Rocket, station: f64, copies: u32, body_radius: f64, gap: f64, out: &mut Vec<TubeFinSet>) {
    let stations = pod.stations();
    let end = *stations.last().unwrap_or(&0.0);
    let mut runs: Vec<(f64, &model::Part)> = Vec::new(); // (fore station in the pod, first part)
    let mut last_diameter = f64::NAN;
    for (part, &z) in pod.parts().iter().zip(&stations) {
        let diameter = part.kind.aft_diameter();
        if runs.is_empty() || (diameter - last_diameter).abs() > 1e-6 {
            runs.push((z, part));
        }
        last_diameter = diameter;
    }
    for (i, &(z, part)) in runs.iter().enumerate() {
        let aft = runs.get(i + 1).map_or(end, |next| next.0);
        let outer = part.kind.aft_diameter() / 2.0;
        out.push(TubeFinSet {
            count: copies,
            station: station + z,
            length: aft - z,
            outer_radius: outer,
            inner_radius: (outer - part.thickness).max(0.0),
            body_radius,
            gap,
            roughness: part.finish.roughness(),
        });
    }
}

/// The whole simulation input for `phase`: [`vehicle`], [`recovery`] with its [`descent`], and `launch`, with the default step
/// and time limit.
pub fn sim_input(rocket: &Rocket, motors: &MotorDb, phase: Phase, launch: Launch) -> Result<SimInput, BridgeError> {
    let vehicle = vehicle(rocket, motors, phase)?;
    let (recovery, descent) = descent(rocket, &vehicle, phase);
    Ok(SimInput { descent, ..SimInput::new(vehicle, launch, recovery) })
}
