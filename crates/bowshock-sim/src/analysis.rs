//! Parametric analyses: sweeps vs Mach and angle of attack, Monte Carlo dispersion. Fin flutter is [`crate::flutter`].

use crate::aero::calibration::Calibration;
use crate::aero::{Aero, AeroDraw, AeroUncertainty, DragBreakdown};
use crate::atmosphere::Atmosphere;
use crate::flight::{build_aeros, run, run_with_bodies, Deploy, Launch, RecoveryDevice, SimInput, Summary, Tweaks, WindPoint};
use crate::rng::Rng;
use crate::vehicle::Vehicle;
use std::sync::atomic::{AtomicUsize, Ordering};

/// One point of a Mach sweep.
#[derive(Clone, Debug, PartialEq)]
pub struct MachPoint {
    /// Mach number.
    pub mach: f64,
    /// Static margin (cal) for the supplied CG.
    pub margin_cal: f64,
    /// CP station from the tip (m).
    pub cp: f64,
    /// Normal force slope per radian.
    pub cn_alpha: f64,
    /// Pitch damping derivative `Cmq` per radian of `q d / (2 V)` about the supplied CG (negative opposes pitch).
    pub cmq: f64,
    /// Drag build-up at this Mach (motor off).
    pub drag: DragBreakdown,
}

fn lerp_range(range: (f64, f64), i: usize, n: usize) -> f64 {
    if n < 2 {
        range.0
    } else {
        range.0 + (range.1 - range.0) * i as f64 / (n - 1) as f64
    }
}

/// Aerodynamics against Mach: `n` evenly spaced points over `mach_range` at angle of attack `alpha` (rad), with the air at `altitude` metres above the site
/// of `atmosphere`. Drag is motor-off (full base area).
pub fn vs_mach(vehicle: &Vehicle, cg: f64, mach_range: (f64, f64), n: usize, alpha: f64, atmosphere: &Atmosphere, altitude: f64) -> Vec<MachPoint> {
    let machs: Vec<f64> = (0..n).map(|i| lerp_range(mach_range, i, n)).collect();
    vs_machs(vehicle, cg, &machs, alpha, atmosphere, altitude)
}

/// [`vs_mach`] at the listed Mach numbers (negative ones are taken as zero), the aerodynamic model built once for all of them.
pub fn vs_machs(vehicle: &Vehicle, cg: f64, machs: &[f64], alpha: f64, atmosphere: &Atmosphere, altitude: f64) -> Vec<MachPoint> {
    let aero = Aero::new(vehicle);
    machs.iter().map(|&m| mach_point(&aero, cg, m, alpha, atmosphere, altitude)).collect()
}

/// The point of a Mach sweep at `mach` (negative taken as zero) of an already built model.
pub fn mach_point(aero: &Aero, cg: f64, mach: f64, alpha: f64, atmosphere: &Atmosphere, altitude: f64) -> MachPoint {
    let air = atmosphere.at_agl(altitude);
    let mach = mach.max(0.0);
    let re = mach * air.speed_of_sound / air.kinematic_viscosity();
    let (nf, d) = (aero.normal_force(mach, re, alpha), aero.reference_diameter());
    let (cmq, drag) = (-2.0 * nf.damping_sum(cg) / (d * d), aero.drag_at_alpha(mach, re, None, alpha));
    MachPoint { mach, margin_cal: (nf.cp - cg) / d, cp: nf.cp, cn_alpha: nf.cn_alpha, cmq, drag }
}

/// One point of an angle-of-attack sweep.
#[derive(Clone, Debug, PartialEq)]
pub struct AlphaPoint {
    /// Angle of attack (rad).
    pub alpha: f64,
    /// Static margin (cal).
    pub margin_cal: f64,
    /// CP station (m).
    pub cp: f64,
    /// `CN/alpha` per radian at this angle (includes nonlinear body lift).
    pub cn_alpha: f64,
    /// Normal force coefficient `CN = cn_alpha * alpha`.
    pub cn: f64,
    /// Drag coefficient `CD = CA cos(alpha) + CN sin(alpha)` (along the wind), each category scaled by `CD/CA0` from the zero-alpha build-up
    /// (`CA` is the axial force [`Aero::drag_at_alpha`] resolves in body axes).
    pub drag: DragBreakdown,
}

/// The drag along the wind: `CA cos(alpha) + CN sin(alpha)` for zero-alpha build-up `ca0`, axial force `ca` and normal force `cn`, with categories scaled in proportion.
fn wind_axis_drag(ca0: DragBreakdown, ca: f64, cn: f64, alpha: f64) -> DragBreakdown {
    if ca0.total.abs() < 1e-12 {
        return ca0;
    }
    ca0.scaled((ca * alpha.cos() + cn * alpha.sin()) / ca0.total)
}

/// Aerodynamics against angle of attack at fixed `mach`: `n` points over `alpha_range` (rad),
/// Reynolds number from the standard atmosphere at sea level.
pub fn vs_alpha(vehicle: &Vehicle, cg: f64, mach: f64, alpha_range: (f64, f64), n: usize) -> Vec<AlphaPoint> {
    let aero = Aero::new(vehicle);
    let air = Atmosphere::standard().at_agl(0.0);
    let re = mach * air.speed_of_sound / air.kinematic_viscosity();
    let ca0 = aero.drag(mach, re, None);
    (0..n)
        .map(|i| {
            let alpha = lerp_range(alpha_range, i, n);
            let st = aero.stability(mach, re, alpha);
            let cn = st.cn_alpha * alpha;
            let ca = ca0.total + aero.axial_increment(mach, alpha, ca0.total);
            AlphaPoint {
                alpha,
                margin_cal: (st.cp - cg) / aero.reference_diameter(),
                cp: st.cp,
                cn_alpha: st.cn_alpha,
                cn,
                drag: wind_axis_drag(ca0, ca, cn, alpha),
            }
        })
        .collect()
}

/// How far a delivered total impulse lies from the certified one (fraction): the centre of the Monte Carlo thrust draw ([`Dispersion::thrust_bias`]).
/// **A prior from published repeat tests (Tripoli TMT 2001-04: median -2.65 %; Lecomte et al. 2025: -3.06 %), not a fit to flights**; dispersed flights only.
pub const DELIVERED_IMPULSE_BIAS: f64 = -0.027;

/// The one-sigma fractional spread of a parachute's drag area `Cd A` as flown: 20 %, the default of [`Dispersion::canopy_cda`].
/// **Sized from published descent data (Firth 2025; Knacke 1991), not fitted to any scorecard flight**; see `docs/aero-calibration.md`.
pub const CANOPY_CDA_SIGMA: f64 = 0.20;

/// The factor on a canopy's drag area for the normal draw `z` at fractional spread `sigma`: `1 + sigma z`, never below 0.3 (a canopy does not lose
/// 70 % of its drag; the floor is 3.5 sigma at [`CANOPY_CDA_SIGMA`]).
pub fn canopy_scale(sigma: f64, z: f64) -> f64 {
    (1.0 + sigma * z).max(0.3)
}

/// Default vertical correlation length (m) for height-correlated Monte Carlo wind perturbations (Box, Bishop & Hunt 2011).
pub const WIND_CORRELATION_LENGTH: f64 = 750.0;

/// Smooth height-correlated Gaussian process for vertical wind perturbations using a Matérn 3/2 kernel.
#[derive(Clone, Debug)]
pub struct WindProfileGp {
    altitudes: Vec<f64>,
    correlation_length: f64,
    /// Row-major lower-triangular Cholesky factor `L` of the correlation matrix (`L L^T = C`).
    chol: Vec<f64>,
}

impl WindProfileGp {
    /// Matérn 3/2 vertical correlation kernel `k(dz) = (1 + sqrt(3)|dz|/L) exp(-sqrt(3)|dz|/L)`.
    pub fn kernel(dz: f64, correlation_length: f64) -> f64 {
        if correlation_length <= 0.0 || !correlation_length.is_finite() {
            return if dz == 0.0 { 1.0 } else { 0.0 };
        }
        let r = 3.0_f64.sqrt() * dz.abs() / correlation_length;
        (1.0 + r) * (-r).exp()
    }

    /// Builds the Cholesky factor for `altitudes` (m) with vertical correlation length `correlation_length` (m).
    pub fn new(altitudes: &[f64], correlation_length: f64) -> Self {
        let n = altitudes.len();
        let mut chol = vec![0.0; n * n];
        for i in 0..n {
            for j in 0..=i {
                let mut sum = 0.0;
                for k in 0..j {
                    sum += chol[i * n + k] * chol[j * n + k];
                }
                let c = Self::kernel(altitudes[i] - altitudes[j], correlation_length);
                if i == j {
                    chol[i * n + j] = (c - sum).max(0.0).sqrt();
                } else {
                    let diag = chol[j * n + j];
                    chol[i * n + j] = if diag > 1e-12 { (c - sum) / diag } else { 0.0 };
                }
            }
        }
        Self { altitudes: altitudes.to_vec(), correlation_length, chol }
    }

    /// Number of altitude levels.
    pub fn len(&self) -> usize {
        self.altitudes.len()
    }

    /// Whether the profile has no altitude levels.
    pub fn is_empty(&self) -> bool {
        self.altitudes.is_empty()
    }

    /// Altitude levels (m).
    pub fn altitudes(&self) -> &[f64] {
        &self.altitudes
    }

    /// Vertical correlation length (m).
    pub fn correlation_length(&self) -> f64 {
        self.correlation_length
    }

    /// Fills `out` with a zero-mean correlated Gaussian draw of marginal standard deviation `sigma`, using `z_buf` as scratch.
    fn draw_into(&self, rng: &mut Rng, sigma: f64, z_buf: &mut [f64], out: &mut [f64]) {
        let n = self.altitudes.len();
        if sigma == 0.0 || n == 0 {
            out.fill(0.0);
            return;
        }
        for z in z_buf.iter_mut() {
            *z = rng.normal();
        }
        for i in 0..n {
            let row = &self.chol[i * n..i * n + i + 1];
            let mut acc = 0.0;
            for (l, z) in row.iter().zip(z_buf.iter()) {
                acc += l * z;
            }
            out[i] = sigma * acc;
        }
    }

    /// Draws a zero-mean height-correlated Gaussian profile with marginal standard deviation `sigma`.
    pub fn draw(&self, rng: &mut Rng, sigma: f64) -> Vec<f64> {
        let n = self.altitudes.len();
        let mut z = vec![0.0; n];
        let mut out = vec![0.0; n];
        self.draw_into(rng, sigma, &mut z, &mut out);
        out
    }

    /// Draws independent height-correlated `[east, north]` wind perturbations.
    pub fn draw_vectors(&self, rng: &mut Rng, sigma_east: f64, sigma_north: f64) -> Vec<[f64; 2]> {
        let east = self.draw(rng, sigma_east);
        let north = self.draw(rng, sigma_north);
        east.into_iter().zip(north).map(|(e, n)| [e, n]).collect()
    }
}
/// Default vertical grid (m AGL) used for height-correlated wind perturbations when `Launch::wind_levels` is empty.
const DEFAULT_WIND_GP_ALTITUDES: &[f64] = &[0.0, 250.0, 500.0, 1000.0, 1500.0, 2000.0, 3000.0];

/// Adds a `[east, north]` wind perturbation (m/s) to `(speed, from)` and converts back to `(speed, from)`.
fn add_wind_vector(speed: f64, from: f64, delta: [f64; 2]) -> (f64, f64) {
    let east = -speed * from.sin() + delta[0];
    let north = -speed * from.cos() + delta[1];
    let new_speed = east.hypot(north);
    let new_from = if new_speed > 1e-12 { (-east).atan2(-north).rem_euclid(std::f64::consts::TAU) } else { from };
    (new_speed, new_from)
}
/// One-sigma dispersions applied by [`monte_carlo`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dispersion {
    /// Wind speed standard deviation (m/s).
    pub wind_speed: f64,
    /// Wind direction standard deviation (rad).
    pub wind_dir: f64,
    /// Launch rail angle standard deviation (rad), applied in both horizontal tilt components.
    pub launch_angle: f64,
    /// Fractional thrust (impulse) standard deviation.
    pub thrust_scale: f64,
    /// Mean of the thrust (impulse) factor less one: the draw is `1 + thrust_bias + thrust_scale * N(0, 1)`. 0 centres the draws on the curve as flown
    /// (the certified impulse); [`DELIVERED_IMPULSE_BIAS`] is the published shortfall of a production motor against its certification.
    pub thrust_bias: f64,
    /// Fractional drag coefficient standard deviation: one scalar per flight. Ignored (the normal sample is still consumed, so no
    /// other draw shifts) when `aero_model_form` is on: the model-form draw of the drag replaces it, so the drag is not counted twice.
    pub cd_scale: f64,
    /// Fractional dry-mass standard deviation.
    pub mass: f64,
    /// Fractional standard deviation of each canopy's drag area `Cd A`, drawn independently per device ([`CANOPY_CDA_SIGMA`] is the app's value and how it
    /// was sized; Box, Bishop & Hunt 2011 use 0.1 on the parachute `Cd`).
    pub canopy_cda: f64,
    /// Standard deviation (m) of the altitude at which an altitude-triggered device deploys, drawn independently per device
    /// (a barometric altimeter is good to about 10-15 m).
    pub deploy_altitude: f64,
    /// The model-form uncertainty of the aerodynamics: 0 is off, 1 draws (once per flight, own stream) smooth Mach functions of zero-lift drag, normal-force
    /// slope and CP ([`AeroUncertainty`]); other values scale it. When on, this draw replaces the `cd_scale` draw, which stays at its nominal 1.
    pub aero_model_form: f64,
    /// One-sigma per-tube ignition delay jitter (s) for clustered motors: draws `|N(0, sigma)|` per tube with the earliest tube
    /// anchored at 0 so liftoff time is unchanged. 0 is simultaneous ignition.
    pub cluster_ignition_jitter: f64,
}

/// Outcome of one dispersed flight.
#[derive(Clone, Debug, PartialEq)]
pub struct MonteCarloRun {
    /// Landing point `[east, north]` (m).
    pub landing: [f64; 2],
    /// Apogee altitude (m).
    pub apogee: f64,
    /// Maximum speed (m/s).
    pub max_velocity: f64,
    /// Highest Mach number of the flight.
    pub max_mach: f64,
    /// Largest angle of attack between rail exit and apogee at 30 m/s or more (rad), [`crate::Summary::peak_angle_of_attack`].
    pub peak_angle_of_attack: f64,
    /// Flight time (s).
    pub flight_time: f64,
    /// Ground-hit speed (m/s).
    pub ground_hit_velocity: f64,
    /// Where every other piece landed, by its name: each dropped stage ([`crate::flight::BranchKind::Stage`]) and each body
    /// released under recovery ([`crate::flight::BranchKind::Body`]), `[east, north]` (m).
    pub bodies: Vec<(String, [f64; 2])>,
    /// `(device name, descent rate m/s)` of the flight, as [`crate::Summary::descent_rates`]: the dispersed canopies' rates.
    pub descent_rates: Vec<(String, f64)>,
}

/// Aggregate statistics.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MonteCarloStats {
    /// Mean apogee (m).
    pub apogee_mean: f64,
    /// Apogee standard deviation (m).
    pub apogee_std: f64,
    /// Minimum apogee (m).
    pub apogee_min: f64,
    /// Maximum apogee (m).
    pub apogee_max: f64,
    /// Mean landing point `[east, north]` (m).
    pub landing_mean: [f64; 2],
    /// Landing standard deviations `[east, north]` (m).
    pub landing_std: [f64; 2],
    /// 1-sigma landing ellipse semi-major axis (m).
    pub ellipse_major: f64,
    /// 1-sigma landing ellipse semi-minor axis (m).
    pub ellipse_minor: f64,
    /// Median distance of the landings from their mean (m), the circular error probable.
    pub cep50: f64,
}

/// Monte Carlo result.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MonteCarlo {
    /// Every run, in order.
    pub runs: Vec<MonteCarloRun>,
    /// Statistics over the runs.
    pub stats: MonteCarloStats,
}

/// Flies `input` `runs` times with Gaussian dispersions `sigma` around the nominal conditions;
/// the random stream derives from `input.launch.seed` (reproducible) and the runs execute on all available cores.
pub fn monte_carlo(input: &SimInput, runs: usize, sigma: &Dispersion) -> MonteCarlo {
    let aeros = build_aeros(input);
    let cases = draw_cases(input, runs, sigma);
    // The runs are handed out one at a time, so the cores that finish first (the performance cores of a mixed CPU, or runs that
    // land sooner) take more of them; every run is fixed by its case, so the result does not depend on who flew it.
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(cases.len().max(1));
    let next = AtomicUsize::new(0);
    let mut flown: Vec<(usize, MonteCarloRun)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                let (aeros, cases, next) = (&aeros, &cases, &next);
                s.spawn(move || {
                    let (mut done, mut varied) = (Vec::new(), input.clone());
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(case) = cases.get(i) else { break };
                        let (launch, tweaks) = apply_case(&mut varied, case);
                        let r = run_with_bodies(&varied, launch, tweaks, aeros);
                        done.push((
                            i,
                            MonteCarloRun {
                                bodies: r.branches.iter().map(|b| (b.name.clone(), b.summary.landing_position)).collect(),
                                landing: r.summary.landing_position,
                                apogee: r.summary.apogee,
                                max_velocity: r.summary.max_velocity,
                                max_mach: r.summary.max_mach,
                                peak_angle_of_attack: r.summary.peak_angle_of_attack,
                                flight_time: r.summary.flight_time,
                                ground_hit_velocity: r.summary.ground_hit_velocity,
                                descent_rates: r.summary.descent_rates.clone(),
                            },
                        ));
                    }
                    done
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().expect("monte carlo worker panicked")).collect()
    });
    flown.sort_by_key(|(i, _)| *i);
    let results: Vec<MonteCarloRun> = flown.into_iter().map(|(_, r)| r).collect();
    let stats = statistics(&results);
    MonteCarlo { runs: results, stats }
}

/// The dispersed flights of one input: the cases [`monte_carlo`] draws (same streams), ready to fly one at a time from any thread,
/// for scoring designs under dispersion.
pub struct DispersedFlights {
    input: SimInput,
    aeros: Vec<Aero>,
    cases: Vec<Case>,
}

impl DispersedFlights {
    /// Draws the `runs` cases of `input` under `sigma` and builds its aerodynamics once.
    pub fn new(input: &SimInput, runs: usize, sigma: &Dispersion) -> Self {
        Self { input: input.clone(), aeros: build_aeros(input), cases: draw_cases(input, runs, sigma) }
    }

    /// The number of cases.
    pub fn len(&self) -> usize {
        self.cases.len()
    }

    /// Whether there are no cases.
    pub fn is_empty(&self) -> bool {
        self.cases.is_empty()
    }

    /// Flies case `i` for its summary alone (the upper stack, as [`crate::simulate_summary`] does).
    pub fn fly(&self, i: usize) -> Summary {
        let mut varied = self.input.clone();
        let (launch, tweaks) = apply_case(&mut varied, &self.cases[i]);
        run(&varied, launch, tweaks, &self.aeros).summary
    }
}

/// One drawn flight: launch, tweaks, recovery devices, aero draw and per-stage cluster tube delays (empty when not jittered).
type Case = (Launch, Tweaks<'static>, Vec<RecoveryDevice>, Option<AeroDraw>, Vec<Vec<f64>>);

/// Applies a case's recovery and cluster delays to `varied` (a clone of the input) and returns the launch and tweaks to fly it with.
fn apply_case<'a>(varied: &mut SimInput, case: &'a Case) -> (&'a Launch, Tweaks<'a>) {
    let (launch, tw, recovery, draw, cluster_delays) = case;
    varied.recovery.clone_from(recovery);
    if !cluster_delays.is_empty() {
        for (stage, delays) in varied.vehicle.stages.iter_mut().zip(cluster_delays) {
            if let Some(mo) = &mut stage.motor {
                for (tube, &delay) in mo.cluster.iter_mut().zip(delays) {
                    tube.delay = delay;
                }
            }
        }
    }
    (launch, Tweaks { aero: draw.as_ref(), ..*tw })
}

/// Draws the `runs` dispersed cases of [`monte_carlo`]; the random streams derive from `input.launch.seed`.
fn draw_cases(input: &SimInput, runs: usize, sigma: &Dispersion) -> Vec<Case> {
    let base = &input.launch;
    let mut rng = Rng::new(base.seed ^ 0x5EED_0000_0000_0001);
    let nominal_tilt = [base.angle_from_vertical * base.direction.sin(), base.angle_from_vertical * base.direction.cos()];
    // The aerodynamic draws come from a stream of their own, so every other draw is the same with the model form on or off.
    let field = (sigma.aero_model_form > 0.0).then(|| AeroUncertainty::new(Calibration::shipped(), &input.vehicle, sigma.aero_model_form));
    let mut aero_rng = Rng::new(base.seed ^ 0xAE20_F0F0_0000_0002);
    // Wind GP draws come from their own stream so toggling wind dispersion or level count does not shift motor/mass/canopy draws.
    let mut wind_rng = Rng::new(base.seed ^ 0x5749_4E44_0000_0003);
    // Cluster ignition jitter draws come from their own stream so toggling it does not shift any other dispersion draw.
    let mut cluster_rng = Rng::new(base.seed ^ 0xC105_7E20_0000_0004);
    let jitter_clusters = sigma.cluster_ignition_jitter > 0.0 && input.vehicle.stages.iter().any(|s| s.motor.as_ref().is_some_and(|m| m.cluster.len() >= 2));
    let perturb_winds = sigma.wind_speed > 0.0 || sigma.wind_dir > 0.0;
    let wind_gp = perturb_winds.then(|| {
        if base.wind_levels.is_empty() {
            WindProfileGp::new(DEFAULT_WIND_GP_ALTITUDES, WIND_CORRELATION_LENGTH)
        } else {
            let mut altitudes = Vec::with_capacity(1 + base.wind_levels.len());
            altitudes.push(0.0);
            altitudes.extend(base.wind_levels.iter().map(|l| l.altitude));
            WindProfileGp::new(&altitudes, WIND_CORRELATION_LENGTH)
        }
    });
    (0..runs)
        .map(|i| {
            let tx = nominal_tilt[0] + sigma.launch_angle * rng.normal();
            let ty = nominal_tilt[1] + sigma.launch_angle * rng.normal();
            let (wind_speed, wind_from, wind_levels) = if let Some(gp) = &wind_gp {
                let unit = gp.draw_vectors(&mut wind_rng, 1.0, 1.0);
                let s0 = sigma.wind_speed.hypot(base.wind_speed * sigma.wind_dir);
                let (ws, wf) = add_wind_vector(base.wind_speed, base.wind_from, [s0 * unit[0][0], s0 * unit[0][1]]);
                let levels = if base.wind_levels.is_empty() {
                    DEFAULT_WIND_GP_ALTITUDES[1..]
                        .iter()
                        .enumerate()
                        .map(|(k, &altitude)| {
                            let (speed, from) = add_wind_vector(base.wind_speed, base.wind_from, [s0 * unit[k + 1][0], s0 * unit[k + 1][1]]);
                            WindPoint { altitude, speed, from }
                        })
                        .collect()
                } else {
                    base.wind_levels
                        .iter()
                        .enumerate()
                        .map(|(k, l)| {
                            let sk = sigma.wind_speed.hypot(l.speed * sigma.wind_dir);
                            let (speed, from) = add_wind_vector(l.speed, l.from, [sk * unit[k + 1][0], sk * unit[k + 1][1]]);
                            WindPoint { speed, from, ..*l }
                        })
                        .collect()
                };
                (ws, wf, levels)
            } else {
                (base.wind_speed, base.wind_from, base.wind_levels.clone())
            };
            let launch = Launch {
                wind_speed,
                wind_from,
                wind_levels,
                angle_from_vertical: tx.hypot(ty).min(1.2),
                direction: if tx == 0.0 && ty == 0.0 { base.direction } else { tx.atan2(ty) },
                seed: base.seed.wrapping_add(i as u64 + 1),
                ..base.clone()
            };
            let draw = field.as_ref().map(|f| f.draw(&mut aero_rng));
            let thrust = (1.0 + sigma.thrust_bias + sigma.thrust_scale * rng.normal()).max(0.1);
            // The sample is drawn either way; the model-form draw replaces the scalar.
            let cd_sample = (1.0 + sigma.cd_scale * rng.normal()).max(0.1);
            let tw = Tweaks { thrust, cd: if draw.is_some() { 1.0 } else { cd_sample }, mass: (1.0 + sigma.mass * rng.normal()).max(0.1), aero: None };
            // Each canopy's drag area and each altitude trigger vary on their own.
            let recovery = input
                .recovery
                .iter()
                .map(|d| {
                    let mut d = d.clone();
                    if d.cd_area > 0.0 && sigma.canopy_cda > 0.0 {
                        d.cd_area *= canopy_scale(sigma.canopy_cda, rng.normal());
                    }
                    if let (Deploy::Altitude(h), true) = (d.deploy, sigma.deploy_altitude > 0.0) {
                        d.deploy = Deploy::Altitude((h + sigma.deploy_altitude * rng.normal()).max(1.0));
                    }
                    d
                })
                .collect();
            let cluster_delays = if jitter_clusters {
                input
                    .vehicle
                    .stages
                    .iter()
                    .map(|s| {
                        let Some(mo) = s.motor.as_ref().filter(|m| m.cluster.len() >= 2) else {
                            return Vec::new();
                        };
                        let raw: Vec<f64> = mo
                            .cluster
                            .iter()
                            .map(|t| if t.delay.is_finite() { (sigma.cluster_ignition_jitter * cluster_rng.normal()).abs() } else { f64::INFINITY })
                            .collect();
                        let min_raw = raw.iter().copied().filter(|d| d.is_finite()).fold(f64::INFINITY, f64::min);
                        let anchor = if min_raw.is_finite() { min_raw } else { 0.0 };
                        mo.cluster.iter().zip(raw).map(|(t, r)| if t.delay.is_finite() { t.delay + (r - anchor) } else { t.delay }).collect()
                    })
                    .collect()
            } else {
                Vec::new()
            };
            (launch, tw, recovery, draw, cluster_delays)
        })
        .collect()
}

fn statistics(runs: &[MonteCarloRun]) -> MonteCarloStats {
    let n = runs.len() as f64;
    if runs.is_empty() {
        return MonteCarloStats::default();
    }
    let mean = |f: &dyn Fn(&MonteCarloRun) -> f64| runs.iter().map(f).sum::<f64>() / n;
    let apogee_mean = mean(&|r| r.apogee);
    let apogee_std = (mean(&|r| (r.apogee - apogee_mean).powi(2))).sqrt();
    let mx = mean(&|r| r.landing[0]);
    let my = mean(&|r| r.landing[1]);
    let sxx = mean(&|r| (r.landing[0] - mx).powi(2));
    let syy = mean(&|r| (r.landing[1] - my).powi(2));
    let sxy = mean(&|r| (r.landing[0] - mx) * (r.landing[1] - my));
    let half = 0.5 * (sxx + syy);
    let rad = (0.25 * (sxx - syy).powi(2) + sxy * sxy).sqrt();
    let mut dists: Vec<f64> = runs.iter().map(|r| (r.landing[0] - mx).hypot(r.landing[1] - my)).collect();
    dists.sort_by(f64::total_cmp);
    MonteCarloStats {
        apogee_mean,
        apogee_std,
        apogee_min: runs.iter().map(|r| r.apogee).fold(f64::INFINITY, f64::min),
        apogee_max: runs.iter().map(|r| r.apogee).fold(f64::NEG_INFINITY, f64::max),
        landing_mean: [mx, my],
        landing_std: [sxx.sqrt(), syy.sqrt()],
        ellipse_major: (half + rad).max(0.0).sqrt(),
        ellipse_minor: (half - rad).max(0.0).sqrt(),
        cep50: dists[dists.len() / 2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::*;

    #[test]
    fn dispersed_summaries_match_the_monte_carlo_runs() {
        let rocket = bowshock_model::Rocket::from_bytes(include_bytes!("../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
        let input = crate::from_model::sim_input(&rocket, &bowshock_motors::MotorDb::bundled(), crate::from_model::Phase::Full, Launch::default()).unwrap();
        let sigma = Dispersion {
            wind_speed: 1.0,
            wind_dir: 10f64.to_radians(),
            launch_angle: 1f64.to_radians(),
            thrust_scale: 0.03,
            mass: 0.02,
            ..Dispersion::default()
        };
        let mc = monte_carlo(&input, 6, &sigma);
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<DispersedFlights>();
        let d = DispersedFlights::new(&input, 6, &sigma);
        let sums: Vec<Summary> = (0..d.len()).map(|i| d.fly(i)).collect();
        assert_eq!(sums.len(), 6);
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs().max(1.0);
        for (s, r) in sums.iter().zip(&mc.runs) {
            assert!(close(s.apogee, r.apogee), "{} vs {}", s.apogee, r.apogee);
            assert!(close(s.max_velocity, r.max_velocity));
            assert!(close(s.landing_position[0], r.landing[0]) && close(s.landing_position[1], r.landing[1]));
        }
    }

    #[test]
    fn the_alpha_sweep_reports_the_drag_along_the_wind() {
        // C6: CD = CA cos(alpha) + CN sin(alpha); the sweep reported CA
        let v = simple();
        let (mach, alpha) = (0.5, 10f64.to_radians());
        let pts = vs_alpha(&v, 0.2, mach, (0.0, alpha), 2);
        let aero = Aero::new(&v);
        let air = Atmosphere::standard().at_agl(0.0);
        let re = mach * air.speed_of_sound / air.kinematic_viscosity();
        let ca = aero.drag_at_alpha(mach, re, None, alpha);
        let st = aero.stability(mach, re, alpha);
        let cd = ca.total * alpha.cos() + st.cn_alpha * alpha * alpha.sin();
        assert!((pts[1].drag.total - cd).abs() < 1e-12 && cd > ca.total * alpha.cos());
        let sum = pts[1].drag.friction + pts[1].drag.pressure + pts[1].drag.base + pts[1].drag.fins + pts[1].drag.protuberances;
        assert!((sum - cd).abs() < 1e-12, "categories add up to the total");
        // at zero angle nothing changes
        assert!((pts[0].drag.total - aero.drag(mach, re, None).total).abs() < 1e-12);
    }

    fn simple() -> Vehicle {
        let r = 0.03;
        Vehicle {
            reference_diameter: 2.0 * r,
            body: vec![
                BodySegment {
                    station: 0.0,
                    length: 0.2,
                    fore_radius: 0.0,
                    aft_radius: r,
                    kind: BodyKind::Nose(NoseShape::VonKarman),
                    tip_radius: 0.0,
                    roughness: 0.0,
                    aft_bore_radius: 0.0,
                },
                BodySegment {
                    station: 0.2,
                    length: 0.6,
                    fore_radius: r,
                    aft_radius: r,
                    kind: BodyKind::Tube,
                    tip_radius: 0.0,
                    roughness: 0.0,
                    aft_bore_radius: 0.0,
                },
            ],
            tube_fins: vec![],
            fin_sets: vec![FinSet {
                count: 4,
                station: 0.65,
                body_radius: r,
                root_chord: 0.15,
                tip_chord: 0.06,
                span: 0.09,
                sweep: 0.07,
                thickness: 0.003,
                cross_section: FinCrossSection::Square,
                cant: 0.0,
                roughness: 0.0,
                planform: FinPlanform::Trapezoidal,
                angles: Vec::new(),
                parent: 0,
                bodies: 1,
                mid_chord_cos: None,
                root_extent: None,
                le_radius: 0.0,
            }],
            protuberances: vec![],
            stages: vec![],
            labels: Default::default(),
        }
    }

    #[test]
    fn sweeps_have_requested_shape() {
        let v = simple();
        let m = vs_mach(&v, 0.5, (0.1, 3.0), 30, 0.0, &Atmosphere::standard(), 0.0);
        assert_eq!(m.len(), 30);
        assert!(m.iter().all(|p| p.margin_cal > 0.0 && p.cmq < 0.0 && p.drag.total > 0.0));
        let a = vs_alpha(&v, 0.5, 0.3, (0.0, 0.3), 10);
        assert_eq!(a.len(), 10);
        // Body lift grows with alpha, pulling the CP forward of the alpha=0 value.
        assert!(a[9].cp < a[0].cp);
        assert!(a[9].drag.total > a[0].drag.total);
    }

    #[test]
    fn ellipse_of_known_covariance() {
        let runs: Vec<MonteCarloRun> = [[1.0, 0.0], [-1.0, 0.0], [0.0, 3.0], [0.0, -3.0]]
            .iter()
            .map(|&landing| MonteCarloRun {
                landing,
                apogee: 100.0,
                max_velocity: 0.0,
                max_mach: 0.0,
                peak_angle_of_attack: 0.0,
                flight_time: 0.0,
                ground_hit_velocity: 0.0,
                bodies: Vec::new(),
                descent_rates: Vec::new(),
            })
            .collect();
        let s = statistics(&runs);
        assert!((s.ellipse_major - 4.5f64.sqrt()).abs() < 1e-9);
        assert!((s.ellipse_minor - 0.5f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn wind_gp_has_zero_mean_target_variance_and_decaying_vertical_correlation() {
        let alts = [0.0, 250.0, 750.0, 1500.0, 3000.0];
        let sigma = 2.0;
        let gp = WindProfileGp::new(&alts, WIND_CORRELATION_LENGTH);
        let mut rng = Rng::new(0xC0FF_EE42);
        let n = 20_000usize;
        let m = alts.len();
        let mut sum = vec![0.0; m];
        let mut sum_sq = vec![0.0; m];
        let mut sum_0j = vec![0.0; m];

        for _ in 0..n {
            let draw = gp.draw(&mut rng, sigma);
            for j in 0..m {
                sum[j] += draw[j];
                sum_sq[j] += draw[j] * draw[j];
                sum_0j[j] += draw[0] * draw[j];
            }
        }
        let nf = n as f64;
        let means: Vec<f64> = sum.iter().map(|s| s / nf).collect();
        let vars: Vec<f64> = (0..m).map(|j| sum_sq[j] / nf - means[j] * means[j]).collect();
        let target_var = sigma * sigma;
        for j in 0..m {
            assert!(means[j].abs() < 0.06, "level {j} mean too far from 0: {}", means[j]);
            assert!((vars[j] - target_var).abs() < 0.25, "level {j} var {} vs {target_var}", vars[j]);
        }
        let corrs: Vec<f64> = (0..m).map(|j| (sum_0j[j] / nf - means[0] * means[j]) / (vars[0] * vars[j]).sqrt()).collect();
        for j in 1..m {
            let expected = WindProfileGp::kernel(alts[j] - alts[0], WIND_CORRELATION_LENGTH);
            assert!((corrs[j] - expected).abs() < 0.04, "level {j} corr {} vs expected {expected}", corrs[j]);
            assert!(corrs[j] > 0.0, "expected positive correlation at level {j}: {}", corrs[j]);
            assert!(corrs[j] < corrs[j - 1], "expected correlation to decay with dz: {corrs:?}");
        }

        // Duplicate altitudes stay finite and perfectly correlated.
        let dup = WindProfileGp::new(&[100.0, 100.0, 600.0], WIND_CORRELATION_LENGTH);
        let d = dup.draw(&mut rng, 1.5);
        assert!(d.iter().all(|v| v.is_finite()));
        assert!((d[0] - d[1]).abs() < 1e-12);
    }

    #[test]
    fn cluster_ignition_jitter_spreads_landing_and_apogee_reproducibly() {
        let mut v = simple();
        let r = 0.025;
        let cluster: Vec<ClusterTube> = (0..3)
            .map(|k| {
                let a = std::f64::consts::TAU * k as f64 / 3.0;
                ClusterTube { offset: [r * a.cos(), r * a.sin()], delay: 0.0 }
            })
            .collect();
        v.stages.push(StageMass {
            dry: MassProps { mass: 0.8, cg: 0.45, i_long: 0.06, i_rot: 0.001 },
            fore_station: 0.0,
            aft_station: 0.8,
            motor: Some(StageMotor {
                curve: ThrustCurve {
                    points: vec![(0.0, 0.0), (0.04, 180.0), (0.9, 180.0), (0.95, 0.0)],
                    propellant_mass: 0.15,
                    total_mass: 0.36,
                    length: 0.18,
                    diameter: 0.029,
                    nozzle_diameter: None,
                },
                mount_aft_station: 0.8,
                ignition: Timing::LAUNCH,
                ejection_delay: None,
                tilt_lockout: None,
                lateral_r2: r * r,
                cluster,
            }),
            separation: Timing::BURNOUT,
        });
        let launch = Launch { rail_length: 0.5, ..Launch::default() };
        let input = SimInput::new(v.clone(), launch.clone(), vec![]);
        let zero = monte_carlo(&input, 8, &Dispersion::default());
        assert!(zero.runs.windows(2).all(|w| w[0] == w[1]));
        assert!(zero.stats.apogee_std < 1e-12 && zero.stats.ellipse_major < 1e-12);

        let sigma = Dispersion { cluster_ignition_jitter: 0.08, ..Dispersion::default() };
        let a = monte_carlo(&input, 16, &sigma);
        let b = monte_carlo(&input, 16, &sigma);
        assert_eq!(a, b);
        assert!(a.stats.apogee_std > 0.1 && a.stats.ellipse_major > 0.5, "{:?}", a.stats);

        // Non-clustered vehicle is unaffected by cluster_ignition_jitter.
        v.stages[0].motor.as_mut().unwrap().cluster.clear();
        let single = SimInput::new(v, launch, vec![]);
        assert_eq!(monte_carlo(&single, 4, &sigma), monte_carlo(&single, 4, &Dispersion::default()));
    }
}
