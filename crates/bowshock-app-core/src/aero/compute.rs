//! Runs one analysis request: the sweeps and the Monte Carlo.

use std::sync::Arc;

use super::sweep::{mach_grid, ALPHA_POINTS};
use super::{
    dispersion, AltitudeCurve, Analysis, BodyScatter, Conditions, ConfigJob, Data, FinishChoice, Method, Output, Request, Run, Scatter, Spread, ALTITUDES,
    SITE_ALTITUDE_TOLERANCE, SITE_TEMPERATURE_TOLERANCE,
};
use crate::flutter::FlutterAnalysis;
use bowshock_sim::{mach_point, monte_carlo, simulate, vs_alpha, Aero, AlphaPoint, Atmosphere, FlightResult, MachPoint, SimInput, Vehicle};

fn apply_finish(vehicle: &mut Vehicle, finish: FinishChoice) {
    if let FinishChoice::All(f) = finish {
        let r = f.roughness();
        vehicle.body.iter_mut().for_each(|b| b.roughness = r);
        vehicle.fin_sets.iter_mut().for_each(|s| s.roughness = r);
    }
}

fn run_of(job: &ConfigJob, vehicle: &Vehicle, data: Data) -> Run {
    Run {
        id: job.id,
        name: job.name.clone(),
        cg_liftoff: job.cg_liftoff,
        cg_burnout: job.cg_burnout,
        reference_diameter: vehicle.reference_diameter,
        max_mach: None,
        data,
    }
}

/// Barrowman's numbers at each angle of the sweep (his theory is linear): `points` supplies the angles.
fn barrowman_alpha(points: Vec<AlphaPoint>, vehicle: &Vehicle, cg: f64, mach: f64) -> Vec<AlphaPoint> {
    let air = Atmosphere::standard().at_agl(0.0);
    let b = bowshock_sim::barrowman::point(vehicle, cg, mach, mach * air.speed_of_sound / air.kinematic_viscosity());
    points.into_iter().map(|p| AlphaPoint { margin_cal: b.margin_cal, cp: b.cp, cn_alpha: b.cn_alpha, cn: b.cn_alpha * p.alpha, drag: b.drag, ..p }).collect()
}

/// The flights [`flown`] kept, newest last.
static FLOWN: std::sync::Mutex<Vec<(SimInput, Arc<FlightResult>)>> = std::sync::Mutex::new(Vec::new());
/// How many flights [`flown`] keeps: the active configuration's and the other two of a typical design, with one to spare.
const FLOWN_KEPT: usize = 4;

/// [`simulate`] of `input`, remembering the last few flights: re-asking with a new angle or Mach range changes nothing the flight
/// depends on, and a flight is a pure function of its input.
fn flown(input: &SimInput) -> Arc<FlightResult> {
    let lock = || FLOWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, hit)) = lock().iter().find(|(known, _)| known == input) {
        return hit.clone();
    }
    let result = Arc::new(simulate(input));
    let mut kept = lock();
    if kept.len() >= FLOWN_KEPT {
        kept.remove(0);
    }
    kept.push((input.clone(), result.clone()));
    result
}

/// The first stage's average thrust over its burn (N), for the Altitude power-on drag; `None` without a motor.
fn average_thrust(vehicle: &Vehicle) -> Option<f64> {
    let curve = &vehicle.stages.first()?.motor.as_ref()?.curve;
    let burn = curve.burn_time();
    (burn > 0.0).then(|| curve.total_impulse() / burn).filter(|f| *f > 0.0)
}

/// Total Cd at `mach` in `air` with the motor burning at `thrust` (N), exhausting into the local static pressure.
fn power_on_cd(aero: &Aero, air: &bowshock_sim::AirState, mach: f64, alpha: f64, thrust: f64) -> f64 {
    let re = mach * air.speed_of_sound / air.kinematic_viscosity();
    aero.drag_at_alpha(mach, re, Some(bowshock_sim::Exhaust { thrust, pressure: air.pressure }), alpha).total
}

/// The Mach sweep of `cond.mach` at each of [`ALTITUDES`] and at `cond.site`, with one [`Aero`] for all. Only the Reynolds number
/// changes (skin friction and Cd rise aloft); wave drag, power-off base drag and the Mach-only normal force do not.
fn altitude_curves(job: &ConfigJob, vehicle: &Vehicle, cond: &Conditions) -> Vec<AltitudeCurve> {
    let aero = Aero::new(vehicle);
    let cg = job.cg(cond.burnout);
    let machs = mach_grid(cond.mach);
    let thrust = average_thrust(vehicle);
    let standard = Atmosphere::standard();
    let mut days: Vec<(f64, bool, Atmosphere)> = ALTITUDES.iter().map(|&h| (h, false, standard)).collect();
    if let Some((altitude, temperature)) = cond.site {
        let day = Atmosphere::new(altitude, temperature);
        let same = ALTITUDES.iter().any(|h| (h - altitude).abs() < SITE_ALTITUDE_TOLERANCE) && day.temperature_offset.abs() < SITE_TEMPERATURE_TOLERANCE;
        if !same {
            days.push((altitude, true, day));
        }
    }
    days.sort_by(|a, b| a.0.total_cmp(&b.0));
    days.into_iter()
        .map(|(altitude, site, day)| {
            // The standard curves are measured from sea level, the site's from its own ground.
            let agl = if site { 0.0 } else { altitude };
            let points: Vec<MachPoint> = machs.iter().map(|&m| mach_point(&aero, cg, m, cond.alpha, &day, agl)).collect();
            let air = day.at_agl(agl);
            let cd_power_on = thrust.map(|f| machs.iter().map(|&m| power_on_cd(&aero, &air, m, cond.alpha, f)).collect());
            AltitudeCurve { altitude, site, points, cd_power_on }
        })
        .collect()
}

pub(super) fn flutter(job: &ConfigJob) -> Option<FlutterAnalysis> {
    if job.stocks.is_empty() {
        return None;
    }
    let input = SimInput { vehicle: job.vehicle.clone(), ..job.input.clone()? };
    let flight = flown(&input);
    if flight.summary.time_to_apogee <= 0.0 {
        return None;
    }
    FlutterAnalysis::of_flight(job.stocks.clone(), &input.launch, &flight)
}

fn scatter(job: &ConfigJob, vehicle: &Vehicle, cond: &Conditions) -> Option<Scatter> {
    let input = job.input.as_ref()?;
    let input = SimInput { vehicle: vehicle.clone(), ..input.clone() };
    let nominal = flown(&input);
    let mc = monte_carlo(&input, cond.runs.max(2), &dispersion());
    let track =
        |samples: &[bowshock_sim::Sample]| -> Vec<(f64, f64, f64, f64)> { samples.iter().map(|s| (s.t, s.position[0], s.position[1], s.altitude)).collect() };
    // Each other piece, grouped by name in the order the runs first name it.
    let mut bodies: Vec<BodyScatter> = Vec::new();
    for (name, landing) in mc.runs.iter().flat_map(|r| &r.bodies) {
        match bodies.iter_mut().find(|b| &b.name == name) {
            Some(b) => b.landings.push(*landing),
            None => bodies.push(BodyScatter {
                name: name.clone(),
                nominal: nominal.branches.iter().find(|b| &b.name == name).map_or_else(Vec::new, |b| track(&b.trajectory.samples)),
                landings: vec![*landing],
                spread: Spread::default(),
            }),
        }
    }
    for b in &mut bodies {
        b.spread = Spread::of(&b.landings);
    }
    Some(Scatter {
        nominal: track(&nominal.trajectory.samples),
        nominal_landing: nominal.summary.landing_position,
        landings: mc.runs.iter().map(|r| r.landing).collect(),
        apogees: mc.runs.iter().map(|r| r.apogee).collect(),
        stats: mc.stats,
        bodies,
    })
}

/// Runs the analysis of `request`: pure, CPU-bound, meant for a worker thread.
pub fn compute(request: &Request) -> Output {
    let started = std::time::Instant::now();
    let cond = request.conditions;
    let runs = request
        .jobs
        .iter()
        .map(|job| {
            let mut vehicle = job.vehicle.clone();
            apply_finish(&mut vehicle, cond.finish);
            let data = match request.analysis {
                Analysis::Aerodynamics | Analysis::Drag => {
                    let alpha = if request.method == Method::Barrowman { 0.0 } else { cond.alpha };
                    let cg = job.cg(cond.burnout);
                    let barrowman = request.method == Method::Barrowman;
                    // One model for the whole grid.
                    let aero = (!barrowman).then(|| Aero::new(&vehicle));
                    let sweep = |alpha: f64| -> Vec<MachPoint> {
                        let machs = mach_grid(cond.mach);
                        let air = Atmosphere::standard().at_agl(cond.altitude);
                        match &aero {
                            None => {
                                let at: Vec<(f64, f64)> = machs.iter().map(|&m| (m, m * air.speed_of_sound / air.kinematic_viscosity())).collect();
                                bowshock_sim::barrowman::points(&vehicle, cg, &at)
                            }
                            Some(aero) => machs.iter().map(|&m| mach_point(aero, cg, m, alpha, &Atmosphere::standard(), cond.altitude)).collect(),
                        }
                    };
                    Data::Mach(sweep(alpha))
                }
                Analysis::Altitude => Data::Altitude(altitude_curves(job, &vehicle, &cond)),
                Analysis::Stability => {
                    let cg = job.cg(cond.burnout);
                    let points = vs_alpha(&vehicle, cg, cond.mach_fixed, (0.0, cond.alpha_max), ALPHA_POINTS);
                    let points = match request.method {
                        Method::Barrowman => barrowman_alpha(points, &vehicle, cg, cond.mach_fixed),
                        _ => points,
                    };
                    Data::Alpha(points)
                }
                Analysis::Flutter => Data::Flutter(flutter(job)),
                Analysis::Dispersion => Data::Dispersion(scatter(job, &vehicle, &cond)),
                // The optimiser has its own worker and never asks for a computation.
                Analysis::Optimize => Data::Mach(Vec::new()),
            };
            let mut run = run_of(job, &vehicle, data);
            if matches!(request.analysis, Analysis::Aerodynamics | Analysis::Drag | Analysis::Altitude) {
                run.max_mach =
                    job.input.as_ref().map(|input| flown(&SimInput { vehicle: vehicle.clone(), ..input.clone() }).summary.max_mach).filter(|m| *m > 0.0);
            }
            run
        })
        .collect();
    Output { analysis: request.analysis, method: request.method, conditions: cond, runs, elapsed: started.elapsed(), bands: request.bands }
}
