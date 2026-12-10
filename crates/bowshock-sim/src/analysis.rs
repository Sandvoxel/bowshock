//! Parametric analyses: sweeps vs Mach and angle of attack, Monte Carlo dispersion. Fin flutter is [`crate::flutter`].

use crate::aero::calibration::Calibration;
use crate::aero::{Aero, AeroDraw, AeroUncertainty, DragBreakdown};
use crate::atmosphere::Atmosphere;
use crate::flight::{build_aeros, run_with_bodies, Deploy, Launch, RecoveryDevice, SimInput, Tweaks, WindPoint};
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

/// Aerodynamics against Mach: `n` evenly spaced points over `mach_range` at angle of attack
/// `alpha` (rad). Reynolds number follows from the Mach number's velocity and the air at
/// `altitude` metres above the site of `atmosphere`. Drag is for motor-off (full base area).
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
    let st = aero.stability(mach, re, alpha);
    MachPoint { mach, margin_cal: (st.cp - cg) / aero.reference_diameter(), cp: st.cp, cn_alpha: st.cn_alpha, drag: aero.drag_at_alpha(mach, re, None, alpha) }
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
    /// Drag coefficient `CD = CA cos(alpha) + CN sin(alpha)` (along the wind), each category scaled by the same factor `CD/CA` from the
    /// zero-alpha build-up times [`crate::aero::axial_drag_multiplier`] (`CA`, the axial force the flight resolves in body axes). It was `CA` itself,
    /// labelled drag in the sweep: at 10 degrees with `CN_alpha` 10 and `CD0` 0.5, 0.60 shown against 0.89.
    pub drag: DragBreakdown,
}

/// The drag along the wind: `CA cos(alpha) + CN sin(alpha)` for the axial-force build-up `axial` and normal force `cn`, with the categories scaled in proportion.
fn wind_axis_drag(axial: DragBreakdown, cn: f64, alpha: f64) -> DragBreakdown {
    if axial.total.abs() < 1e-12 {
        return axial;
    }
    axial.scaled((axial.total * alpha.cos() + cn * alpha.sin()) / axial.total)
}

/// Aerodynamics against angle of attack at fixed `mach`: `n` points over `alpha_range` (rad),
/// Reynolds number from the standard atmosphere at sea level.
pub fn vs_alpha(vehicle: &Vehicle, cg: f64, mach: f64, alpha_range: (f64, f64), n: usize) -> Vec<AlphaPoint> {
    let aero = Aero::new(vehicle);
    let air = Atmosphere::standard().at_agl(0.0);
    let re = mach * air.speed_of_sound / air.kinematic_viscosity();
    (0..n)
        .map(|i| {
            let alpha = lerp_range(alpha_range, i, n);
            let st = aero.stability(mach, re, alpha);
            let cn = st.cn_alpha * alpha;
            AlphaPoint {
                alpha,
                margin_cal: (st.cp - cg) / aero.reference_diameter(),
                cp: st.cp,
                cn_alpha: st.cn_alpha,
                cn,
                drag: wind_axis_drag(aero.drag_at_alpha(mach, re, None, alpha), cn, alpha),
            }
        })
        .collect()
}

/// How far a production high-power motor's delivered total impulse lies from its certified one, as a fraction: the centre of the Monte Carlo's thrust draw
/// ([`Dispersion::thrust_bias`]) in the app. **A prior from published repeat tests, not a fit to flights**, and applied to the dispersed flights only: the nominal flight
/// flies the certified impulse.
///
/// * Tripoli Motor Testing re-tested 22 AeroTech H-M motors in 2001-04: the impulse moved by a median of -2.65 % (mean -2.61 %, 17 of 22 lower, sample SD 4.4 points,
///   which is 2.5-3.1 % for one test: the 3 % of `thrust_scale`). Compiled from the archived TMT letters in
///   <https://github.com/nrdptel/fusionspace-eridanus/blob/main/docs/research/hpr-lot-impulse.md> section 2 (the letters themselves were not re-read here).
/// * Lecomte, Gelain, Di Matteo and Hendrick, "Experimental Investigation of Solid Rocket Motors for a Student Sounding Rocket", EUCASS 2025
///   (DOI 10.13009/EUCASS2025-024), table 3: four static firings of the Cesaroni Pro38 540I470 gave 523.6 N s against 540.1 (-3.06 %), with a burn 3.5 % longer.
/// * Thrust rebuilt from the flight accelerometers of the two fixtures whose flown mass is known (`docs/research/boost-speed.md`): -1.8 % +- 0.6 % on the weighed HMC
///   Adventurer (four flights, three motor types) and -2.3 % +- 1.2 % on Prometheus (two loggers), both against the certified impulse, with burns 2-5 % longer.
///
/// The bound the first source gives for today's production is 0 to -4 %. With this centre the measured apogee lies below the predicted median on 53 % of the 36 flight
/// fixtures (72 % without it), `scorecard --level3`.
pub const DELIVERED_IMPULSE_BIAS: f64 = -0.027;

/// The one-sigma fractional spread of a parachute's drag area `Cd A` as flown, against the area and `Cd` the designer entered: 20 %. The default of
/// [`Dispersion::canopy_cda`] in the app (`bowshock_app_core::aero::dispersion`). **Sized from published descent data, not fitted to any flight of the
/// scorecard**; `docs/aero-calibration.md` ("Parachute drag") and `docs/research/descent.md` carry the same derivation, and the scorecard's descent section
/// checks the resulting band against the logged descents (`docs/validation.md`).
///
/// In a steady descent the rate goes as `(Cd A)^-1/2`, so a fractional spread of the descent speed is half the spread of `Cd A`: a speed `e` above the
/// prediction is a drag area `(1 + e)^-2` of the entered one.
///
/// * Firth, "Drag Coefficient of a Model Rocket Recovery Parachute", *Peak of Flight* 662 (Apogee Components, 2025): 15 logged flights of one rocket under one 24 in
///   flat hexagon, whose descent speed lay between -15 % and +19 % of the maker's 0.75 prediction. `ln(1.19 / 0.85) = 0.336`. Read as the extremes of 15
///   draws (the expected range of 15 normal samples is 3.47 sigma) that is a speed sigma of 0.097; read as the 90 % edges (3.29 sigma) 0.102. Either way
///   the drag area has a sigma of about **0.20**, twice that.
/// * Knacke, *Parachute Recovery Systems Design Manual*, NWC TP 6575 (1991), Figures 5-18 and 5-24, as read by the third-party compilation
///   `hobby-parachute-cd.md` (github.com/nrdptel/fusionspace-eridanus; the figures were not re-read here): a solid flat canopy has `Cd0` 0.85 to 1.05 at the 15 to
///   20 ft/s of a hobby main, where 0.75 to 0.80 is what is usually entered, because an unstable canopy's drag rises as it slows from oscillation to glide
///   (p. 5-17). If the flown `Cd` lies anywhere in that range and 0.78 was entered, the root-mean-square deviation is
///   `sqrt((0.2 / sqrt 12)^2 + (0.95 - 0.78)^2) = 0.18`, or 23 % of the entered value. That is a bias of the entered number, not a spread of flights, so it
///   does not move the centre (the scorecard's mains are fast in 7 flights and slow in 3: no sign to correct); it says the 20 % above is not generous.
/// * Other spreads of one canopy against its maker's number (same compilation, section 4): two rooftop drops 13 % and 23 % slower than the 0.75 prediction,
///   29 balloon descents of a 7 ft Rocketman 10 to 25 % faster than its table, the Iris Ultra maker's own 16-row log -17 % to +3 % (median -7 %) of its rating.
///
/// The spread covers `Cd`, the area basis (a nominal against a projected diameter), the canopy's own variation and the speed dependence of `Cd`; what it
/// does not cover is the flown mass (the dry mass has its own 2 %), a wind's vertical component, or a drogue's airframe drag (`docs/research/descent.md`).
pub const CANOPY_CDA_SIGMA: f64 = 0.20;

/// The factor on a canopy's drag area for the normal draw `z` at fractional spread `sigma`: `1 + sigma z`, never below 0.3 (a canopy does not lose
/// 70 % of its drag; the floor is 3.5 sigma at [`CANOPY_CDA_SIGMA`]).
pub fn canopy_scale(sigma: f64, z: f64) -> f64 {
    (1.0 + sigma * z).max(0.3)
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
    /// The model-form uncertainty of the aerodynamics: 0 is off, 1 draws, once per flight and from a stream of its own (the other
    /// draws and the results at 0 do not change), the zero-lift drag, normal-force slope and centre of pressure as smooth functions
    /// of Mach with the uncertainty estimated for [`Calibration::shipped`](crate::aero::calibration::Calibration::shipped) and the
    /// vehicle ([`AeroUncertainty`]); other values scale it. When on, this draw replaces the `cd_scale` draw (both are the drag
    /// uncertainty): the drag scalar stays at its nominal 1.
    pub aero_model_form: f64,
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
    /// Angle of the major axis, counter-clockwise from east (rad).
    pub ellipse_angle: f64,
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

/// Flies `input` `runs` times with Gaussian dispersions `sigma` around the nominal conditions.
/// The random stream derives from `input.launch.seed`, so results are reproducible; the runs
/// execute on all available cores.
pub fn monte_carlo(input: &SimInput, runs: usize, sigma: &Dispersion) -> MonteCarlo {
    let aeros = build_aeros(input);
    let base = &input.launch;
    let mut rng = Rng::new(base.seed ^ 0x5EED_0000_0000_0001);
    let nominal_tilt = [base.angle_from_vertical * base.direction.sin(), base.angle_from_vertical * base.direction.cos()];
    // The aerodynamic draws come from a stream of their own, so every other draw is the same with the model form on or off.
    let field = (sigma.aero_model_form > 0.0).then(|| AeroUncertainty::new(Calibration::shipped(), &input.vehicle, sigma.aero_model_form));
    let mut aero_rng = Rng::new(base.seed ^ 0xAE20_F0F0_0000_0002);
    let cases: Vec<(Launch, Tweaks<'static>, Vec<RecoveryDevice>, Option<AeroDraw>)> = (0..runs)
        .map(|i| {
            let tx = nominal_tilt[0] + sigma.launch_angle * rng.normal();
            let ty = nominal_tilt[1] + sigma.launch_angle * rng.normal();
            let wind_speed = (base.wind_speed + sigma.wind_speed * rng.normal()).max(0.0);
            let wind_from = base.wind_from + sigma.wind_dir * rng.normal();
            // A wind profile moves with the ground wind: every level scaled by the same factor and turned by the same angle.
            let (scale, turn) = (if base.wind_speed < 1e-9 { None } else { Some(wind_speed / base.wind_speed) }, wind_from - base.wind_from);
            let wind_levels =
                base.wind_levels.iter().map(|l| WindPoint { speed: scale.map_or(wind_speed, |k| l.speed * k), from: l.from + turn, ..*l }).collect();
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
            (launch, tw, recovery, draw)
        })
        .collect();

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
                        let Some((launch, tw, recovery, draw)) = cases.get(i) else { break };
                        varied.recovery.clone_from(recovery);
                        let r = run_with_bodies(&varied, launch, Tweaks { aero: draw.as_ref(), ..*tw }, aeros);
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
        ellipse_angle: 0.5 * (2.0 * sxy).atan2(sxx - syy),
        cep50: dists[dists.len() / 2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::*;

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
        assert!(m.iter().all(|p| p.margin_cal > 0.0 && p.drag.total > 0.0));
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
}
