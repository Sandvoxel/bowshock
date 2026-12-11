//! Recovery devices and the descent model of a rocket.

use std::f64::consts::PI;

use bowshock_model::{DeployEvent, InternalKind, PartId, Rocket};

use super::vehicle::stage_of_any;
use super::Phase;

use crate::flight::{Deploy, Descent, DescentJoint, DescentSection, RecoveryDevice};
use crate::vehicle::Vehicle;

/// The parachutes and streamers that fly in `phase` (sim stage 0 = first flown stage), deploying as the active configuration says.
/// `cd_area` is `cd * pi d^2 / 4` for a parachute, `cd * length * width` for a streamer.
pub fn recovery(rocket: &Rocket, phase: Phase) -> Vec<RecoveryDevice> {
    devices(rocket, phase).into_iter().map(|(_, d)| d).collect()
}

/// The devices of [`recovery`] with the model part each is (`None` for one in a pod).
fn devices(rocket: &Rocket, phase: Phase) -> Vec<(Option<PartId>, RecoveryDevice)> {
    let first = phase.first_stage();
    // A device in a pod is one per pod copy.
    let in_pods = rocket.pods().flat_map(|pod| {
        let copies = f64::from(pod.count.max(1));
        pod.kind.pod_body().into_iter().flat_map(|b| b.internals()).map(move |p| (p, copies, true))
    });
    rocket
        .internals()
        .iter()
        .map(|p| (p, 1.0, false))
        .chain(in_pods)
        .filter_map(|(p, copies, in_pod)| {
            let cd_area = copies
                * match p.kind {
                    InternalKind::Parachute { diameter, cd, .. } => cd * PI * diameter * diameter / 4.0,
                    InternalKind::Streamer { length, width, cd, .. } => cd * length * width,
                    _ => return None,
                };
            let deployment = rocket.active_deployment(p.id)?;
            let stage = stage_of_any(rocket, p.id)?;
            let deploy = deploy_of(deployment.event);
            (stage >= first).then(|| {
                ((!in_pod).then_some(p.id), RecoveryDevice { name: p.display_name(), stage: stage - first, cd_area, deploy, delay: deployment.delay.max(0.0) })
            })
        })
        .collect()
}

fn deploy_of(event: DeployEvent) -> Deploy {
    match event {
        DeployEvent::Apogee => Deploy::Apogee,
        DeployEvent::Altitude(h) => Deploy::Altitude(h),
        DeployEvent::Ejection => Deploy::Ejection,
        DeployEvent::TimeFromLaunch => Deploy::Launch,
        DeployEvent::SpeedBelow(v) => Deploy::SpeedBelow(v),
        DeployEvent::TiltAbove(a) => Deploy::TiltAbove(a),
    }
}

/// The recovery devices of `phase` and how the airframe comes apart under them ([`Descent`]); `None` for a rocket with no device.
/// Sections use the tumble drag ([`bowshock_model::TUMBLE_CD_BODY`]) and never cross a stage separation.
pub fn descent(rocket: &Rocket, vehicle: &Vehicle, phase: Phase) -> (Vec<RecoveryDevice>, Option<Descent>) {
    let mut entries = devices(rocket, phase);
    if entries.is_empty() {
        return (entries.into_iter().map(|(_, d)| d).collect(), None);
    }
    let plan = rocket.recovery_plan();
    let first = phase.first_stage();
    // The flown stages' sections are the fore-most ones (stages are numbered from the aft end).
    let flown = plan.sections.iter().take_while(|s| s.stage >= first).count();
    if flown == 0 {
        return (entries.into_iter().map(|(_, d)| d).collect(), None);
    }
    let local = |s: usize| (s < flown).then_some(s);
    // A joint that separates at its own event (an ejection charge, no canopy) is a device that drags nothing.
    let mut joints: Vec<DescentJoint> = Vec::new();
    for oj in plan.joints.iter().filter(|oj| oj.aft_section < flown) {
        let mut opened_by: Vec<usize> = oj.opened_by.iter().filter_map(|id| entries.iter().position(|(p, _)| *p == Some(*id))).collect();
        if let Some(event) = oj.separation {
            let stage = plan.sections[oj.fore_section].stage - first;
            opened_by.push(entries.len());
            entries.push((None, RecoveryDevice { name: "Separation".to_string(), stage, cd_area: 0.0, deploy: deploy_of(event), delay: 0.0 }));
        }
        joints.push(DescentJoint { fore: oj.fore_section, opened_by, tethered: oj.tethered });
    }
    let sections: Vec<DescentSection> = plan.sections[..flown]
        .iter()
        .map(|s| DescentSection { name: s.name.clone(), stage: s.stage - first, mass: s.mass.mass, tumble_cda: s.tumble_cda(), frontal_area: s.frontal_area() })
        .collect();
    // By stage: the section holding the motor mount's aft end (the stage's aft-most section when it flies no motor).
    let motor_sections: Vec<usize> = vehicle
        .stages
        .iter()
        .enumerate()
        .map(|(k, st)| {
            let mount_aft = st.motor.as_ref().map_or(st.aft_station, |m| m.mount_aft_station);
            let mine = |s: &&DescentSection| s.stage == k;
            let last = sections.iter().rposition(|s| mine(&s)).unwrap_or(0);
            plan.sections[..flown].iter().zip(&sections).rposition(|(p, s)| mine(&s) && p.fore_station < mount_aft - 1e-6).unwrap_or(last)
        })
        .collect();
    // A device not in the plan (in a pod) hangs from its stage's motor section.
    let hangs = entries
        .iter()
        .map(|(id, d)| id.and_then(|id| plan.device(id)).and_then(|p| local(p.hangs_from)).or_else(|| motor_sections.get(d.stage).copied()))
        .collect();
    let desc = Descent { sections, joints, hangs, motor_sections };
    (entries.into_iter().map(|(_, d)| d).collect(), Some(desc))
}
