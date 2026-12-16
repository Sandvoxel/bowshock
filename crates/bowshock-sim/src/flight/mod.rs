//! Flight simulation (x east, y north, z up) with two equations of motion ([`FlightModel`]): a 3-DOF point mass and, by default, a rigid body.
//! Both integrate with RK4 (Niskanen 2009, section 4.2); recovery, staging and branches are in `descent.rs`, `branch.rs` and [`Timeline`].

mod branch;
mod descent;
mod dynamics;
mod input;
mod record;
mod result;
mod run;
#[cfg(test)]
mod tests;

pub use input::*;
pub use result::*;
pub(crate) use run::{run, run_with_bodies};
pub use run::{simulate, simulate_summary};

use crate::aero::{Aero, AeroDraw, DragBreakdown};
use crate::atmosphere::{AirState, Atmosphere};
use crate::attitude::{normalize, rate, Quat, Vec3};
use crate::staging::Timeline;
use crate::vehicle::{ThrustCurve, Vehicle};
use std::cell::Cell;

/// Perturbations used by Monte Carlo (all 1.0 = nominal).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tweaks<'a> {
    pub thrust: f64,
    pub cd: f64,
    pub mass: f64,
    /// The flight's draw of the aerodynamic model-form error (see [`crate::aero::AeroDraw`]), applied on top of `cd`; `None` is the
    /// aerodynamics as built.
    pub aero: Option<&'a AeroDraw>,
}

impl Tweaks<'_> {
    pub(crate) const NOMINAL: Tweaks<'static> = Tweaks { thrust: 1.0, cd: 1.0, mass: 1.0, aero: None };
}

/// How a flight is flown and what of it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fidelity {
    /// The flight [`simulate`] reports: the step rules of the module docs and the samples of the trajectory.
    Full,
    /// What a Monte Carlo run or the staging timeline needs: the summary, the events and the landings, without the samples. A motor
    /// burns at no less than [`SUMMARY_BURN_DT`] off the rail and a steady descent takes the long step of [`steady`].
    Summary,
}

impl Fidelity {
    /// The step while a motor burns off the rail, away from the events, for an input step of `dt`.
    fn burn_dt(self, dt: f64) -> f64 {
        match self {
            Fidelity::Full => dt,
            Fidelity::Summary => dt.max(SUMMARY_BURN_DT),
        }
    }
}

/// The shortest step of a summary flight while a motor burns (s), the step of the staging timeline's own flight;
/// it moves the apogee and top speed by about 1e-5 of themselves.
const SUMMARY_BURN_DT: f64 = 0.005;

/// The longest step of a steady descent flown for its summary alone (s); see [`steady`]. Gusts are held over a step, as at every
/// step; against their 1.5 s correlation time a hold this long changes the drift they cause by a fraction of a percent.
const STEADY_DT: f64 = 0.25;

/// The long step a summary flight may take through a steady descent (`None` when the usual rules apply): [`STEADY_DT`] or `1 / lambda`, `lambda = 2 D / (m v)`,
/// kept inside the RK4 stability limit (`lambda dt < 2.8`); the last three long steps above the ground or a pending deployment altitude use the usual step.
#[allow(clippy::too_many_arguments)]
fn steady<'d>(
    fidelity: Fidelity,
    mode: Mode,
    t: f64,
    alt: f64,
    clearance: f64,
    vz: f64,
    rise: f64,
    descending: bool,
    d: &Diag,
    chutes: &[Chute],
    pending: impl IntoIterator<Item = &'d Deploy>,
) -> Option<f64> {
    if fidelity != Fidelity::Summary || mode != Mode::Point || !descending || vz >= 0.0 || d.thrust > 0.0 || d.air_speed < 1e-9 {
        return None;
    }
    if chutes.iter().any(|c| c.inflating_at(t)) {
        return None;
    }
    let lambda = 2.0 * d.drag / (d.mass * d.air_speed);
    let step = STEADY_DT.min(1.0 / lambda);
    let margin = 3.0 * -vz * step + 1.0;
    let clear = clearance > margin + 3.0 * rise * step
        && pending.into_iter().all(|p| match p {
            Deploy::Altitude(h) => alt - h > margin,
            Deploy::SpeedBelow(_) | Deploy::TiltAbove(_) => false,
            _ => true,
        });
    // Below the usual descent step there is nothing to gain.
    (clear && step > 0.02).then_some(step)
}

/// How far (m) a body at `pos` moving at `vel` is above the ground of `input` under it, and how fast (m/s) that ground can rise
/// towards it as it drifts (horizontal speed, a 45° slope, over terrain; zero over flat ground).
fn clearance(input: &SimInput, pos: [f64; 3], vel: [f64; 3]) -> (f64, f64) {
    match &input.terrain {
        None => (pos[2], 0.0),
        Some(t) => (pos[2] - t.height(pos[0], pos[1]), vel[0].hypot(vel[1])),
    }
}

/// Whether the step from `pos0` to `pos` met the ground of `input`, and the share of the step at which it did
/// (linear interpolation of the height above the ground at both ends).
fn touchdown(input: &SimInput, pos0: [f64; 3], pos: [f64; 3]) -> Option<f64> {
    let after = pos[2] - input.ground(pos[0], pos[1]);
    if after > 0.0 {
        return None;
    }
    let before = pos0[2] - input.ground(pos0[0], pos0[1]);
    Some(if before > after { before / (before - after) } else { 1.0 })
}

/// One aerodynamic model per separation level (0 = full stack, k = lowest k stages dropped).
pub(crate) fn build_aeros(input: &SimInput) -> Vec<Aero> {
    let v = &input.vehicle;
    let n = v.stages.len().max(1);
    (0..n)
        .map(|k| {
            let aero = if k == 0 { Aero::new(v) } else { Aero::new(&v.truncated(v.stages[k].aft_station)) };
            if input.jet_base_drag {
                aero
            } else {
                aero.without_jet()
            }
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Raw {
    t: f64,
    pos: [f64; 3],
    vel: [f64; 3],
    nsep: usize,
    d: Diag,
}

/// Solid-canopy opening-load overshoot factor `C_X` (Knacke 1992, NWC TP 6575 Table 5-4: conical/hemispherical canopies 1.3-1.5).
const OPENING_OVERSHOOT: f64 = 1.4;
/// Rebound duration after peak inflation as a fraction of `t_inflate`, over which `CdA` settles from `C_X` to steady `1.0`.
const REBOUND_FRACTION: f64 = 0.4;

/// A deployed recovery device with finite canopy inflation and Knacke opening overshoot: `CdA` rises smoothly to `OPENING_OVERSHOOT * CdA`
/// at `t_inflate = (8 D / v).clamp(0.2, 1.5)` and settles back to `CdA` over `REBOUND_FRACTION * t_inflate` (Knacke 1992 s. 5.4).
#[derive(Clone, Copy)]
struct Chute {
    cd_area: f64,
    t_deploy: f64,
    t_inflate: f64,
    /// Opened by a drogue-class trigger ([`Deploy::drogue_class`]).
    drogue: bool,
}

impl Chute {
    fn new(cd_area: f64, t_deploy: f64, deploy_speed: f64, drogue: bool) -> Self {
        let diameter = (4.0 * cd_area / (std::f64::consts::PI * 0.75)).sqrt();
        Self { cd_area, t_deploy, t_inflate: (8.0 * diameter / deploy_speed.max(1.0)).clamp(0.2, 1.5), drogue }
    }

    /// Whether the canopy is still inside its filling and rebound transient at time `t`.
    fn inflating_at(&self, t: f64) -> bool {
        self.cd_area > 0.0 && t < self.t_deploy + (1.0 + REBOUND_FRACTION) * self.t_inflate
    }

    /// Effective drag area at time `t`.
    fn area_at(&self, t: f64) -> f64 {
        let tau = (t - self.t_deploy) / self.t_inflate;
        if tau <= 0.0 {
            0.0
        } else if tau < 1.0 {
            self.cd_area * OPENING_OVERSHOOT * tau * tau * (3.0 - 2.0 * tau)
        } else if tau < 1.0 + REBOUND_FRACTION {
            let u = (tau - 1.0) / REBOUND_FRACTION;
            self.cd_area * (1.0 + (OPENING_OVERSHOOT - 1.0) * (1.0 - u * u * (3.0 - 2.0 * u)))
        } else {
            self.cd_area
        }
    }
}

/// A motor's impulse delivered up to each point of its thrust curve, so the propellant burnt by any instant is a binary search
/// (same trapezoids and summing order as [`ThrustCurve::impulse_until`], so the masses are bit-identical).
#[derive(Clone, Debug, Default)]
struct Burn {
    /// Impulse delivered up to each point of the curve (N s); empty without a motor.
    cum: Vec<f64>,
    /// Total impulse (N s).
    total: f64,
}

impl Burn {
    /// The cumulative impulse of `curve`.
    fn of(curve: &ThrustCurve) -> Burn {
        let mut cum = vec![0.0];
        for w in curve.points.windows(2) {
            cum.push(cum[cum.len() - 1] + Burn::trapezoid(w[0], w[1], w[1].0));
        }
        Burn { total: cum[cum.len() - 1], cum }
    }

    /// The burns of the motors of `vehicle`'s stages, one per stage (empty for a stage without a motor).
    fn of_stages(vehicle: &Vehicle) -> Vec<Burn> {
        vehicle.stages.iter().map(|st| st.motor.as_ref().map(|m| Burn::of(&m.curve)).unwrap_or_default()).collect()
    }

    /// The impulse of the curve segment between the points `(t0, f0)` and `(t1, f1)` up to time `te` (its trapezoid as
    /// [`ThrustCurve::impulse_until`] takes it).
    fn trapezoid((t0, f0): (f64, f64), (t1, f1): (f64, f64), te: f64) -> f64 {
        let fe = if t1 > t0 { f0 + (f1 - f0) * (te - t0) / (t1 - t0) } else { f1 };
        0.5 * (f0 + fe) * (te - t0)
    }

    /// The mass of the motor of `curve` (whose burn this is) `t` seconds after ignition, as [`ThrustCurve::mass`].
    fn mass(&self, curve: &ThrustCurve, t: f64) -> f64 {
        if self.total <= 0.0 || t <= 0.0 {
            return curve.total_mass;
        }
        let p = &curve.points;
        let j = p.partition_point(|q| q.0 < t);
        let impulse = if j == 0 {
            0.0
        } else if j >= p.len() {
            self.total
        } else {
            self.cum[j - 1] + Burn::trapezoid(p[j - 1], p[j], t)
        };
        let burned = (impulse / self.total).clamp(0.0, 1.0);
        curve.total_mass - curve.propellant_mass * burned
    }
}

struct Ctx<'a> {
    input: &'a SimInput,
    launch: &'a Launch,
    tw: Tweaks<'a>,
    aeros: &'a [Aero],
    atm: Atmosphere,
    sched: Timeline,
    /// The mean wind profile (see [`Launch::wind_at`]).
    wind: Vec<(f64, [f64; 2])>,
    axis: [f64; 3],
    a_ref: f64,
    /// Gravity at the site's surface (m/s^2): standard, or the normal gravity of the latitude.
    g_surface: f64,
    /// The Earth's rotation in the local east-north-up frame (rad/s), with a latitude.
    omega: Option<[f64; 3]>,
    /// The cumulative impulse of each stage's motor ([`Burn`]), by stage.
    burns: Vec<Burn>,
    /// The last crossflow strip sum asked for, as `(aero index, CG bits, sum)`: the CG only moves while a motor burns, and the stages of a
    /// Runge-Kutta step share half of their evaluations.
    cross: Cell<Option<(usize, u64, f64)>>,
    /// The vehicle's airframe drag area lying broadside (m^2), see [`airframe_tumble_cda`]: what a flight with no [`Descent`] hangs
    /// under its drogue-class canopies.
    tumble_cda: f64,
}

/// The drag area of the whole airframe lying broadside, `Cd A = 0.56 A_profile + 1.42 A_fin` (Niskanen 2013), for a flight with no [`Descent`];
/// the same formula as the plan's sections (`bowshock_model::tumble_drag_area`).
pub fn airframe_tumble_cda(v: &crate::Vehicle) -> f64 {
    // A nose by its own outline, 33 points along its length like the model's `PartKind::profile`, a tube or transition by its two ends.
    let outline = |b: &crate::BodySegment| -> Vec<(f64, f64)> {
        match b.kind {
            crate::vehicle::BodyKind::Nose(_) => (0..=32).map(|i| (b.length * f64::from(i) / 32.0, b.radius_at(b.length * f64::from(i) / 32.0))).collect(),
            _ => vec![(0.0, b.fore_radius), (b.length, b.aft_radius)],
        }
    };
    let profile: f64 = v.body.iter().map(|b| bowshock_model::outline_area(&outline(b))).sum();
    let fins: f64 = v.fin_sets.iter().map(|f| f64::from(f.count) * 0.5 * (f.root_chord + f.tip_chord) * f.span).sum();
    bowshock_model::tumble_drag_area(profile, fins)
}

impl<'a> Ctx<'a> {
    /// The context of a flight of `input` under `launch` with the staging timeline `sched`.
    pub(super) fn build(input: &'a SimInput, launch: &'a Launch, tw: Tweaks<'a>, aeros: &'a [Aero], sched: Timeline) -> Ctx<'a> {
        let th = launch.angle_from_vertical;
        let (g_surface, omega) = match launch.latitude {
            Some(lat) => (normal_gravity(lat), Some([0.0, EARTH_RATE * lat.cos(), EARTH_RATE * lat.sin()])),
            None => (crate::G0, None),
        };
        Ctx {
            input,
            launch,
            tw,
            aeros,
            atm: Atmosphere::new(launch.site_altitude, launch.ground_temperature),
            sched,
            wind: launch.wind_profile(),
            axis: [th.sin() * launch.direction.sin(), th.sin() * launch.direction.cos(), th.cos()],
            a_ref: input.vehicle.reference_area().max(1e-12),
            g_surface,
            omega,
            burns: Burn::of_stages(&input.vehicle),
            cross: Cell::new(None),
            tumble_cda: airframe_tumble_cda(&input.vehicle),
        }
    }
}

/// Angular rate of the Earth's rotation (rad/s), WGS 84 (NIMA TR8350.2).
pub const EARTH_RATE: f64 = 7.292_115e-5;

/// Normal gravity on the WGS 84 ellipsoid at geodetic latitude `lat` (rad), Somigliana's closed form (NIMA TR8350.2, eq. 4-1):
/// `γ = γe (1 + k sin²φ) / sqrt(1 − e² sin²φ)`.
pub fn normal_gravity(lat: f64) -> f64 {
    let s2 = lat.sin().powi(2);
    9.780_325_335_9 * (1.0 + 0.001_931_852_652_41 * s2) / (1.0 - 0.006_694_379_990_13 * s2).sqrt()
}

/// How a step's equations of motion treat the attitude.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// On the rail: the rocket slides along the axis and does not rotate.
    Rail,
    /// Point mass: the axis follows the relative wind.
    Point,
    /// Rigid body: the attitude is part of the state.
    Rigid,
}

/// The integrated state: position, ground-relative velocity, attitude (body to inertial) and body angular rate.
#[derive(Clone, Copy)]
struct State {
    pos: Vec3,
    vel: Vec3,
    q: Quat,
    w: Vec3,
}

/// Time derivatives of a [`State`].
#[derive(Clone, Copy)]
struct Slope {
    dp: Vec3,
    dv: Vec3,
    dq: Quat,
    dw: Vec3,
}

impl Slope {
    fn of(st: &State, d: &Diag) -> Slope {
        Slope { dp: st.vel, dv: d.acc, dq: rate(st.q, st.w), dw: d.ang_acc }
    }

    /// The RK4 weighted mean `(k1 + 2 k2 + 2 k3 + k4) / 6`.
    fn rk4(k: [&Slope; 4]) -> Slope {
        let mut s = Slope { dp: [0.0; 3], dv: [0.0; 3], dq: [0.0; 4], dw: [0.0; 3] };
        for (j, kj) in k.iter().enumerate() {
            let c = if j == 0 || j == 3 { 1.0 / 6.0 } else { 1.0 / 3.0 };
            for i in 0..3 {
                s.dp[i] += c * kj.dp[i];
                s.dv[i] += c * kj.dv[i];
                s.dw[i] += c * kj.dw[i];
            }
            for i in 0..4 {
                s.dq[i] += c * kj.dq[i];
            }
        }
        s
    }
}

impl State {
    /// The state after `h` seconds at the rates `k`, with the attitude renormalised.
    fn advanced(&self, k: &Slope, h: f64) -> State {
        let mut s = *self;
        for i in 0..3 {
            s.pos[i] += h * k.dp[i];
            s.vel[i] += h * k.dv[i];
            s.w[i] += h * k.dw[i];
        }
        for i in 0..4 {
            s.q[i] += h * k.dq[i];
        }
        s.q = normalize(s.q);
        s
    }
}

/// Mass, balance, inertia and thrust of the flying stack at one instant.
#[derive(Clone, Copy)]
struct Props {
    mass: f64,
    /// Centre of gravity station (m).
    cg: f64,
    thrust: f64,
    burning: bool,
    /// Pitch/yaw moment of inertia about the CG (kg m^2).
    i_long: f64,
    /// Roll moment of inertia (kg m^2).
    i_rot: f64,
    /// Jet damping coefficient `sum mdot (x_exit - x_cg)^2` (kg m^2/s).
    jet: f64,
    /// Propellant left in the motors (kg).
    propellant: f64,
}

impl Props {
    /// The exhaust of the burning motors in air of static pressure `pressure` (Pa); `None` when no motor burns.
    fn exhaust(&self, pressure: f64) -> Option<crate::aero::Exhaust> {
        self.burning.then_some(crate::aero::Exhaust { thrust: self.thrust, pressure })
    }
}

/// The air-relative flow and the mass state at one evaluation.
struct Flow {
    p: Props,
    air: AirState,
    /// Horizontal wind magnitude, gusts included (m/s).
    wind: f64,
    /// Velocity relative to the air (m/s).
    rel: Vec3,
    /// Air speed (m/s).
    s: f64,
    mach: f64,
    re_per_m: f64,
    /// Gravity (m/s^2).
    g: f64,
}

/// Everything one evaluation of the equations of motion produces: the accelerations and the state they were computed from.
#[derive(Clone, Copy)]
struct Diag {
    acc: [f64; 3],
    /// Body-frame angular acceleration (rad/s^2).
    ang_acc: [f64; 3],
    thrust: f64,
    drag: f64,
    mass: f64,
    cg: f64,
    /// Centre of pressure station (m) from rigid-body evaluation; `None` outside rigid-body mode.
    cp: Option<f64>,
    mach: f64,
    air: AirState,
    /// Speed relative to the air (m/s).
    air_speed: f64,
    /// Angle between the rocket axis and the air velocity (rad).
    alpha: f64,
    /// Airframe drag coefficients as flown: scaled by the Monte Carlo factor and faded out as the canopies fill.
    cd: DragBreakdown,
    /// `Cd A` of the deployed devices (m^2).
    open: f64,
    /// Horizontal wind (mean plus gust) magnitude (m/s).
    wind: f64,
    /// Propellant left (kg).
    propellant: f64,
    /// Reynolds number on the stack length.
    reynolds: f64,
    /// Unit vector along the nose direction.
    axis: [f64; 3],
    /// Body angular rate (rad/s); zero unless the rigid body is flying.
    omega: [f64; 3],
    /// Fastest rate of the rotational dynamics (1/s), which limits the RK4 step; zero outside the rigid-body mode.
    stiff: f64,
    /// Natural frequency of the pitch oscillation (rad/s); zero outside the rigid-body mode or without a restoring moment.
    pitch_freq: f64,
    /// Attitude quaternion `[w, x, y, z]` rotating body vectors (x along the nose) into the inertial frame.
    q: Quat,
}
