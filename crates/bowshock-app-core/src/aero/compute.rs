//! Runs one analysis request: the sweeps, the Monte Carlo and the CFD-table provenance.

use std::sync::Arc;

use super::sweep::{mach_grid, ALPHA_POINTS};
use super::{
    dispersion, AltitudeCurve, Analysis, BodyScatter, Conditions, ConfigJob, Data, FinishChoice, Method, Output, Request, Run, Scatter, Spread, ALTITUDES,
    SITE_ALTITUDE_TOLERANCE, SITE_TEMPERATURE_TOLERANCE,
};
#[cfg(feature = "cfd")]
use super::{CfdInfo, LiftInfo};
use crate::flutter::FlutterAnalysis;
#[cfg(feature = "cfd")]
use bowshock_model::CfdTable;
#[cfg(feature = "cfd")]
use bowshock_sim::DragTable;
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

fn scatter(job: &ConfigJob, vehicle: &Vehicle, cond: &Conditions, #[cfg(feature = "cfd")] drag_tables: &[Option<DragTable>]) -> Option<Scatter> {
    let input = job.input.as_ref()?;
    #[cfg_attr(not(feature = "cfd"), allow(unused_mut))]
    let mut input = SimInput { vehicle: vehicle.clone(), ..input.clone() };
    #[cfg(feature = "cfd")]
    if !drag_tables.is_empty() {
        input.drag_tables = drag_tables.to_vec();
    }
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
    // The CFD table method needs a table; without one the request is the Extended method (the caller says which it wanted).
    #[cfg(feature = "cfd")]
    let table = request.cfd.as_deref().filter(|_| request.method == Method::CfdTable);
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
                    // One model for the whole grid (and for the angle-0 sweep the CFD table's drag is corrected with).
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
                    #[cfg(feature = "cfd")]
                    let points = match table {
                        // Stability from the build-up method (or the 3D solve), drag from the table plus the build-up's change with the angle.
                        Some(t) => {
                            let zero = (alpha != 0.0).then(|| sweep(0.0));
                            let points = crate::cfd_interp::mach_points(t, sweep(alpha), zero.as_deref());
                            match t.lift.as_ref().filter(|l| crate::cfd_interp::lift_usable(l)) {
                                Some(l) => {
                                    crate::cfd_interp::lift_mach_points(l, points, cg, vehicle.reference_diameter, &extended_at_2(&vehicle, cg, cond.altitude))
                                }
                                None => points,
                            }
                        }
                        None => sweep(alpha),
                    };
                    #[cfg(not(feature = "cfd"))]
                    let points = sweep(alpha);
                    Data::Mach(points)
                }
                Analysis::Altitude => Data::Altitude(altitude_curves(job, &vehicle, &cond)),
                Analysis::Stability => {
                    let cg = job.cg(cond.burnout);
                    let points = vs_alpha(&vehicle, cg, cond.mach_fixed, (0.0, cond.alpha_max), ALPHA_POINTS);
                    #[cfg(feature = "cfd")]
                    let points = match table {
                        Some(t) => {
                            let points = crate::cfd_interp::alpha_points(t, cond.mach_fixed, points);
                            match t.lift.as_ref().filter(|l| crate::cfd_interp::lift_usable(l)) {
                                Some(l) => crate::cfd_interp::lift_alpha_points(
                                    l,
                                    cond.mach_fixed,
                                    points,
                                    cg,
                                    vehicle.reference_diameter,
                                    &extended_at_2(&vehicle, cg, 0.0),
                                ),
                                None => points,
                            }
                        }
                        None if request.method == Method::Barrowman => barrowman_alpha(points, &vehicle, cg, cond.mach_fixed),
                        None => points,
                    };
                    #[cfg(not(feature = "cfd"))]
                    let points = match request.method {
                        Method::Barrowman => barrowman_alpha(points, &vehicle, cg, cond.mach_fixed),
                        _ => points,
                    };
                    Data::Alpha(points)
                }
                Analysis::Flutter => Data::Flutter(flutter(job)),
                Analysis::Dispersion => {
                    #[cfg(feature = "cfd")]
                    let tables: &[Option<DragTable>] = if request.method == Method::CfdTable { &request.drag_tables } else { &[] };
                    Data::Dispersion(scatter(
                        job,
                        &vehicle,
                        &cond,
                        #[cfg(feature = "cfd")]
                        tables,
                    ))
                }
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
    Output {
        analysis: request.analysis,
        method: request.method,
        conditions: cond,
        runs,
        elapsed: started.elapsed(),
        bands: request.bands,
        #[cfg(feature = "cfd")]
        cfd: table.map(|t| cfd_info(t, request.analysis, &cond)),
    }
}

#[cfg(feature = "cfd")]
/// Extended's `CNα` and CP at 2° at any Mach number: what the 3D solve is scaled by below its first node. Built on first use.
fn extended_at_2<'a>(vehicle: &'a Vehicle, cg: f64, altitude: f64) -> impl Fn(f64) -> Option<crate::cfd_interp::ExtStab> + 'a {
    let aero = std::cell::OnceCell::new();
    move |m| {
        let aero = aero.get_or_init(|| Aero::new(vehicle));
        let p = mach_point(aero, cg, m, crate::cfd_plan::LIFT_ALPHAS[0].to_radians(), &Atmosphere::standard(), altitude);
        Some(crate::cfd_interp::ExtStab { cn_alpha: p.cn_alpha, cp: p.cp })
    }
}

/// What the screen says about the table an output was made with.
#[cfg(feature = "cfd")]
pub(super) fn cfd_info(table: &CfdTable, analysis: Analysis, cond: &Conditions) -> CfdInfo {
    let (first, last) = (table.points[0].mach, table.points[table.points.len() - 1].mach);
    let mut notes = table.notes.clone();
    let mut scaled_below = None;
    let nodes = match analysis {
        Analysis::Stability => {
            if cond.mach_fixed < first - 1e-9 || cond.mach_fixed > last + 1e-9 {
                notes.push(format!("Mach {:.2} is outside the solved range ({first:.2} to {last:.2}); the drag is held at the nearest end.", cond.mach_fixed));
            }
            table.points.len()
        }
        Analysis::Dispersion => table.points.len(),
        _ => {
            let (lo, hi) = (cond.mach.0.min(cond.mach.1), cond.mach.0.max(cond.mach.1));
            let high = hi > last + 1e-9;
            if lo < first - 1e-9 {
                scaled_below = Some(first);
                notes.push(format!("Below Mach {first:.2} the drag is the table's first point scaled by Extended's Mach trend (shaded)."));
            }
            if high {
                notes.push(format!("The table covers up to Mach {last:.2}; the plots stop there."));
            }
            table.points.iter().filter(|p| p.mach >= lo - 1e-9 && p.mach <= hi + 1e-9).count()
        }
    };
    CfdInfo {
        nodes,
        backend: table.backend.clone(),
        fallback: table.fallback.clone(),
        solved_at: table.solved_at,
        solve_seconds: table.solve_seconds,
        grid: table.grid,
        bands: table.bands,
        boattail: table.boattail,
        lift: table.lift.as_ref().filter(|l| crate::cfd_interp::lift_usable(l)).map(|l| LiftInfo {
            points: l.points.len(),
            backend: l.backend.clone(),
            solved_at: l.solved_at,
            bands: l.bands,
        }),
        scaled_below,
        notes,
    }
}
