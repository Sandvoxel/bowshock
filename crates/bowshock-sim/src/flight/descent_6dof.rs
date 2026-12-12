//! 6-DOF rotational dynamics for separated bodies and dropped stages under recovery:
//! pendulum restoring torque and riser damping under a canopy (White & Wolf 1968; Cockrell AGARD-AG-295)
//! and Munk slender-body / crossflow aerodynamic tumble damping in free fall (Munk 1924; Allen & Perkins 1951).

use super::Body;
use crate::attitude::{dot, rotate, rotate_inv, Vec3};
use crate::flight::{Ctx, Descent, Diag, Props, State};
use std::f64::consts::PI;

/// Sub-critical canopy-riser pendulum damping ratio (Cockrell AGARD-AG-295; White & Wolf 1968).
const PENDULUM_ZETA: f64 = 0.25;
/// Slender-body Munk apparent-mass factor `k_2 - k_1` driving broadside tumble in free fall (Munk 1924; Allen & Perkins 1951).
const MUNK_FACTOR: f64 = 0.8;

/// Rigid-body inertia and geometry used for 6-DOF separated-body descent rotational dynamics.
#[derive(Clone, Copy, Debug)]
pub(in crate::flight) struct BodyInertia {
    pub i_long: f64,
    pub i_rot: f64,
    pub length: f64,
    pub radius: f64,
    pub tumble_cda: f64,
    pub frontal_area: f64,
}

impl BodyInertia {
    /// Inertia and characteristic dimensions of a separated body from its sections and current mass.
    pub(in crate::flight) fn for_sections(ctx: &Ctx<'_>, desc: &Descent, sections: &[usize], body: &Body, mass: f64, props: Props) -> Self {
        let frontal = sections.iter().map(|&s| desc.sections[s].frontal_area).fold(0.0_f64, f64::max);
        let frontal_area = if frontal > 1e-9 { frontal } else { ctx.a_ref };
        let radius = (frontal_area / PI).sqrt().max(1e-3);
        let diameter = 2.0 * radius;
        let stack_len = ctx.stack_length(0).max(diameter);
        let length = if body.whole { stack_len } else { (body.tumble / (0.56 * diameter)).clamp(diameter, stack_len) };
        let (i_long, i_rot) = if body.whole {
            (props.i_long.max(1e-6), props.i_rot.max(1e-7))
        } else {
            let m = mass.max(1e-4);
            ((m * (length * length / 12.0 + 0.25 * radius * radius)).max(1e-6), (0.5 * m * radius * radius).max(1e-7))
        };
        Self { i_long, i_rot, length, radius, tumble_cda: body.tumble, frontal_area }
    }

    /// Inertia and characteristic dimensions of an intact dropped stage under recovery.
    pub(in crate::flight) fn for_stage(ctx: &Ctx<'_>, props: Props) -> Self {
        let frontal_area = ctx.a_ref;
        let radius = (frontal_area / PI).sqrt().max(1e-3);
        let length = ctx.stack_length(0).max(2.0 * radius);
        Self { i_long: props.i_long.max(1e-6), i_rot: props.i_rot.max(1e-7), length, radius, tumble_cda: ctx.tumble_cda, frontal_area }
    }
}

/// Instantaneous mass (kg) of `body` (or the whole stack when `body` is `None` or whole).
pub(in crate::flight) fn body_mass(ctx: &Ctx<'_>, t: f64, body: Option<&Body>) -> f64 {
    let p = ctx.mass_props(t, 0);
    match body {
        Some(b) if !b.whole => {
            let motors = (p.mass - ctx.dry_total(0)).max(0.0);
            b.dry * ctx.tw.mass + if b.motor { motors } else { 0.0 }
        }
        _ => p.mass,
    }
}

/// Evaluates physically-driven 6-DOF rotational dynamics for a separated body while keeping the validated translational `base` forces.
pub(in crate::flight) fn eval_body_6dof(base: Diag, st: &State, rel: Vec3, inertia: BodyInertia, has_canopy: bool) -> Diag {
    let rho = base.air.density;
    let s = base.air_speed;
    let q = 0.5 * rho * s * s;
    let axis = rotate(st.q, [1.0, 0.0, 0.0]);
    let rd = if s > 1e-9 { [rel[0] / s, rel[1] / s, rel[2] / s] } else { [0.0; 3] };
    let alpha = if s > 1e-9 { dot(axis, rd).clamp(-1.0, 1.0).acos() } else { 0.0 };

    let (l, r, cda) = (inertia.length, inertia.radius, inertia.tumble_cda);
    let wl = st.w[1].hypot(st.w[2]);
    let c_aero = rho * cda * l * l * (s / 12.0 + wl * l / 32.0);
    let c_roll = 0.25 * rho * cda * r * r * (s + st.w[0].abs() * r);

    let (mut tau_y, mut tau_z, mut c_pend, mut c_pend_roll, mut omega_p, mut omega_m) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    if has_canopy {
        let f_chute = q * base.open;
        if f_chute > 0.0 {
            let u = if s > 1e-3 { [-rd[0], -rd[1], -rd[2]] } else { [0.0, 0.0, 1.0] };
            let fb = rotate_inv(st.q, [f_chute * u[0], f_chute * u[1], f_chute * u[2]]);
            let arm = 0.5 * l;
            tau_y = -arm * fb[2];
            tau_z = arm * fb[1];
            omega_p = (arm * f_chute / inertia.i_long).sqrt();
            c_pend = 2.0 * PENDULUM_ZETA * inertia.i_long * omega_p;
            c_pend_roll = 0.2 * PENDULUM_ZETA * inertia.i_rot * omega_p;
        }
    } else if s > 1e-6 && inertia.frontal_area > 0.0 {
        let vb = rotate_inv(st.q, rel);
        let (ux, uy, uz) = (vb[0] / s, vb[1] / s, vb[2] / s);
        let k_munk = MUNK_FACTOR * q * inertia.frontal_area * l;
        tau_y = k_munk * ux * uz;
        tau_z = -k_munk * ux * uy;
        omega_m = (k_munk / inertia.i_long).sqrt();
    }

    let damp_long = c_aero + c_pend;
    let damp_rot = c_roll + c_pend_roll;
    let (i, ix) = (inertia.i_long, inertia.i_rot);
    let mx = -damp_rot * st.w[0];
    let my = tau_y - damp_long * st.w[1];
    let mz = tau_z - damp_long * st.w[2];
    let ang_acc = [mx / ix, (my + (i - ix) * st.w[2] * st.w[0]) / i, (mz + (ix - i) * st.w[0] * st.w[1]) / i];
    let stiff = omega_p.max(omega_m).max(damp_long / i).max(damp_rot / ix).max(dot(st.w, st.w).sqrt());
    Diag { ang_acc, alpha, axis, omega: st.w, stiff, pitch_freq: omega_p, q: st.q, ..base }
}

#[cfg(test)]
mod tests {
    use super::super::{fly_body, BodyStart};
    use crate::flight::{
        build_aeros, pflanz_x1, Chute, Deploy, Descent, DescentSection, EventKind, Fidelity, Launch, OpeningShock, RecoveryDevice, Sample, SimInput, Tweaks,
        KNACKE_CX_SOLID,
    };
    use crate::staging::{Hits, Timeline};
    use crate::{BodyKind, BodySegment, MassProps, NoseShape, StageMass, Timing, Vehicle};

    fn test_vehicle() -> Vehicle {
        Vehicle {
            reference_diameter: 0.0762,
            body: vec![
                BodySegment {
                    station: 0.0,
                    length: 0.25,
                    fore_radius: 0.0,
                    aft_radius: 0.0381,
                    kind: BodyKind::Nose(NoseShape::TangentOgive),
                    tip_radius: 0.0,
                    roughness: 30e-6,
                    aft_bore_radius: 0.0,
                },
                BodySegment {
                    station: 0.25,
                    length: 0.50,
                    fore_radius: 0.0381,
                    aft_radius: 0.0381,
                    kind: BodyKind::Tube,
                    tip_radius: 0.0,
                    roughness: 30e-6,
                    aft_bore_radius: 0.0,
                },
            ],
            fin_sets: Vec::new(),
            tube_fins: Vec::new(),
            protuberances: Vec::new(),
            labels: Default::default(),
            stages: vec![StageMass {
                dry: MassProps { mass: 0.6, cg: 0.4, i_long: 0.02, i_rot: 0.0005 },
                fore_station: 0.0,
                aft_station: 0.75,
                motor: None,
                separation: Timing::BURNOUT,
            }],
        }
    }

    #[test]
    fn opening_shock_matches_knacke_formula_and_scales_with_q_and_cds() {
        let (v, rho, cda, tf, m) = (25.0, 1.225, 0.5, 0.4, 1.5);
        let q = 0.5 * rho * v * v;
        let a = 2.0 * m / (rho * cda * v * tf);
        let s = OpeningShock::knacke("Main".into(), 10.0, 200.0, v, rho, cda, tf, m);
        let expected = KNACKE_CX_SOLID * pflanz_x1(a) * q * cda;
        assert!((s.peak_force - expected).abs() < 1e-12, "{} vs {expected}", s.peak_force);
        assert!((s.peak_decel_g - expected / (m * crate::G0)).abs() < 1e-12);
        assert!(s.x1 > 0.0 && s.x1 < 1.0);

        // Infinite-mass regime: X_1 -> 1 and F_open scales linearly with q * CdS.
        let s1 = OpeningShock::knacke("Main".into(), 0.0, 0.0, 20.0, 1.225, 0.4, 0.3, 1e9);
        let s2 = OpeningShock::knacke("Main".into(), 0.0, 0.0, 40.0, 1.225, 0.8, 0.3, 1e9);
        assert!((s1.x1 - 1.0).abs() < 1e-6 && (s2.x1 - 1.0).abs() < 1e-6);
        let q_cds_ratio = (s2.dynamic_pressure * s2.cd_area) / (s1.dynamic_pressure * s1.cd_area);
        assert!((s2.peak_force / s1.peak_force - q_cds_ratio).abs() < 1e-5);

        // Mid-flight deployment on a separated body records opening shock on BranchSummary.
        let mut input = SimInput::new(
            test_vehicle(),
            Launch::default(),
            vec![RecoveryDevice { name: "Main".into(), stage: 0, cd_area: 0.6, deploy: Deploy::Altitude(150.0), delay: 0.0 }],
        );
        input.descent = Some(Descent {
            sections: vec![
                DescentSection { name: "Payload".into(), stage: 0, mass: 0.25, tumble_cda: 0.02, frontal_area: 0.0045 },
                DescentSection { name: "Booster".into(), stage: 0, mass: 0.35, tumble_cda: 0.03, frontal_area: 0.0045 },
            ],
            joints: Vec::new(),
            hangs: vec![Some(0)],
            motor_sections: vec![1],
        });
        let aeros = build_aeros(&input);
        let start = BodyStart {
            t: 0.0,
            pos: [0.0, 0.0, 200.0],
            vel: [0.0, 0.0, -25.0],
            att: crate::attitude::from_axis([0.0, 0.0, 1.0]),
            spin: [0.0; 3],
            gust: [0.0; 3],
            sched: Timeline::resolve(&input.vehicle, &Hits::none(1)),
            sections: vec![0],
            chutes: Vec::new(),
            deployed: vec![false],
            deploy_at: vec![None],
            step_times: Vec::new(),
            apogee: Some(0.0),
            label: Some("Tumble".into()),
        };
        let mut out = Vec::new();
        fly_body(&input, &input.launch, Tweaks::NOMINAL, &aeros, start, Fidelity::Full, &mut out);
        assert_eq!(out.len(), 1);
        let shocks = &out[0].summary.opening_shocks;
        assert_eq!(shocks.len(), 1);
        assert_eq!(shocks[0].device, "Main");
        assert!(shocks[0].peak_force > 0.0);
        assert!((out[0].summary.peak_opening_shock - shocks[0].peak_force).abs() < 1e-12);
        let check = KNACKE_CX_SOLID * shocks[0].x1 * shocks[0].dynamic_pressure * shocks[0].cd_area;
        assert!((shocks[0].peak_force - check).abs() < 1e-12);
    }

    #[test]
    fn pendulum_restoring_torque_damps_sway_under_a_canopy() {
        let mut input = SimInput::new(
            test_vehicle(),
            Launch::default(),
            vec![RecoveryDevice { name: "Main".into(), stage: 0, cd_area: 0.8, deploy: Deploy::Apogee, delay: 0.0 }],
        );
        input.descent = Some(Descent {
            sections: vec![
                DescentSection { name: "Body".into(), stage: 0, mass: 0.25, tumble_cda: 0.025, frontal_area: 0.0045 },
                DescentSection { name: "Booster".into(), stage: 0, mass: 0.35, tumble_cda: 0.03, frontal_area: 0.0045 },
            ],
            joints: Vec::new(),
            hangs: vec![Some(0)],
            motor_sections: vec![1],
        });
        let aeros = build_aeros(&input);
        let tilted = [35f64.to_radians().sin(), 0.0, 35f64.to_radians().cos()];
        let chute = Chute::new(0.8, -5.0, 10.0, false);
        let start = BodyStart {
            t: 0.0,
            pos: [0.0, 0.0, 120.0],
            vel: [0.0, 0.0, -3.5],
            att: crate::attitude::from_axis(tilted),
            spin: [0.0, 1.5, 0.0],
            gust: [0.0; 3],
            sched: Timeline::resolve(&input.vehicle, &Hits::none(1)),
            sections: vec![0],
            chutes: vec![(0, chute)],
            deployed: vec![true],
            deploy_at: vec![Some(-5.0)],
            step_times: Vec::new(),
            apogee: Some(-5.0),
            label: Some("Main".into()),
        };
        let mut out = Vec::new();
        fly_body(&input, &input.launch, Tweaks::NOMINAL, &aeros, start, Fidelity::Full, &mut out);
        let samples = &out[0].trajectory.samples;
        let tilt_of = |s: &Sample| (std::f64::consts::FRAC_PI_2 - s.attitude_angle).abs();
        let early_tilt = tilt_of(&samples[0]);
        let late_tilt = samples.iter().rev().take(10).map(tilt_of).fold(0.0, f64::max);
        let late_rate = samples.iter().rev().take(10).map(|s| s.pitch_rate).fold(0.0, f64::max);
        assert!(early_tilt > 0.5, "starts tilted: {early_tilt}");
        assert!(late_tilt < 0.08, "pendulum sway damped near vertical: {late_tilt}");
        assert!(late_rate < 0.2, "angular rate damped: {late_rate}");
    }

    #[test]
    fn drogueless_body_tumbles_cleanly_to_touchdown() {
        let mut input = SimInput::new(test_vehicle(), Launch::default(), Vec::new());
        input.descent = Some(Descent {
            sections: vec![
                DescentSection { name: "Nose cone".into(), stage: 0, mass: 0.2, tumble_cda: 0.015, frontal_area: 0.0045 },
                DescentSection { name: "Booster".into(), stage: 0, mass: 0.4, tumble_cda: 0.03, frontal_area: 0.0045 },
            ],
            joints: Vec::new(),
            hangs: Vec::new(),
            motor_sections: vec![1],
        });
        let aeros = build_aeros(&input);
        let start = BodyStart {
            t: 0.0,
            pos: [0.0, 0.0, 200.0],
            vel: [3.0, 0.0, -5.0],
            att: crate::attitude::from_axis([0.4, 0.0, 0.916515138991168]),
            spin: [2.0, 8.0, -4.0],
            gust: [0.0; 3],
            sched: Timeline::resolve(&input.vehicle, &Hits::none(1)),
            sections: vec![0],
            chutes: Vec::new(),
            deployed: Vec::new(),
            deploy_at: Vec::new(),
            step_times: Vec::new(),
            apogee: Some(0.0),
            label: Some("Tumble".into()),
        };
        let mut out = Vec::new();
        fly_body(&input, &input.launch, Tweaks::NOMINAL, &aeros, start, Fidelity::Full, &mut out);
        let b = &out[0];
        assert_eq!(b.trajectory.events.last().map(|e| &e.kind), Some(&EventKind::Landing));
        assert!(b.summary.opening_shocks.is_empty() && b.summary.peak_opening_shock == 0.0);
        let samples = &b.trajectory.samples;
        assert!(samples.iter().all(|s| s.pitch_rate.is_finite() && s.roll_rate.is_finite() && s.attitude.iter().all(|c| c.is_finite())));
        let initial_rate = samples[0].pitch_rate;
        let final_rate = samples.last().unwrap().pitch_rate;
        assert!(final_rate < initial_rate, "aerodynamic crossflow damps high initial tumble: {final_rate} vs {initial_rate}");
        let rho = crate::Atmosphere::new(0.0, 288.15).at_agl(0.0).density;
        let want = (2.0 * 0.2 * crate::G0 / (rho * 0.015)).sqrt();
        assert!((b.summary.ground_hit_velocity / want - 1.0).abs() < 0.05, "{} vs {want}", b.summary.ground_hit_velocity);
    }
}
