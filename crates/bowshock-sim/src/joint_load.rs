//! The load a flight puts on a joint that has to hold until a recovery device opens it, for sizing its shear pins (see
//! `bowshock_model::pins_for`): the force that tries to pull the two sides apart, and when it peaks.
//!
//! # Drag separation
//!
//! Take the whole stack with thrust `Th`, drag `D` and mass `m`, and the part forward of the joint (the nose side) with mass
//! `m_F` and the drag `D_F` that acts on its own exposed surfaces (the nose, the tube skin, its fins; not the base, which is
//! covered by whatever is aft of it). Along the axis the stack accelerates at `a = (Th - D) / m + g_axial`, and the forward part
//! at the same `a`, because the joint holds them together:
//!
//! ```text
//! m_F a = J - D_F + m_F g_axial          J: what the aft part pushes the forward part forward with (compression is positive)
//! J = m_F (Th - D) / m + D_F
//! tension = -J = m_F (D - Th) / m - D_F
//! ```
//!
//! Gravity drops out: it acts on every part in proportion to its mass. `m_F (D - Th) / m` is the share of the stack's deceleration
//! the forward part would not have on its own, and `D_F` the drag it would have: a forward part that is heavy for its drag
//! (a payload bay, a heavy nose) wants to coast on past the draggier tail and is pulled back by it, which is what drag
//! separation is. `tension` positive is separating, negative is the joint squeezed. It is the same as
//! `m_F (a_free - a_stack)` with both accelerations signed along the nose, `a_free = -D_F / m_F`, `a_stack = (Th - D) / m` less
//! gravity. The load is evaluated at every sample up to the first deployment (after it the pieces fly separately and the stack's
//! `D` and `m` are no longer theirs).
//!
//! `D_F` comes from the aero build-up of the vehicle cut at the joint ([`ForwardDrag`]): friction, pressure (wave) drag, fins and
//! protuberances forward of it, at the flight's Mach number and Reynolds number, on the reference area, with the base drag left
//! out. The drag is taken along the axis (the angle of attack is small before apogee).
//!
//! # Trapped air
//!
//! The air in the compartment behind a joint's charge keeps the pressure of the ground while the air outside thins with
//! altitude, unless something lets it out. Its bulkhead feels `(P_bay - P_ambient(h)) A`, pushing the joint open (Northwest
//! Rocketry and the Rocket to the Edge of Space shear pin notes describe nose cones popping this way). Vent holes bleed it, and
//! so does the joint itself: no fit is airtight, so the equivalent leak area of its fit (`bowshock_model::Ejection::leak_area`,
//! an estimate by how snug the fit is) is added to the area of the holes. [`crate::bay_pressure`] integrates the bay's pressure
//! along the flight through that area (orifice flow), so a bay with a leak and no holes still climbs slowly, an undersized one
//! leaves a part of the over-pressure and big holes leave almost none. It adds to the drag separation.
//!
//! # Burnout and staging
//!
//! When a motor stops pushing, the stack's acceleration drops at once and the part forward of the joint is jerked by the change.
//! The Imperial College Rocketry shear pin notes (wiki.imperialrocketry.com, *Shear pin calculations*) estimate it for a booster
//! as the drop in acceleration times the mass "with a 0.5 factor to account for net force" (their example: 100 to 15 m/s^2).
//! Here, at each burnout or separation at `tb` while the joint is still whole, `da = (Th_before - Th_after) / m` with `Th_before`
//! the largest thrust in the 0.1 s up to `tb` and `Th_after` the thrust of the first sample after it, and the transient is
//! `0.5 m_F da`. It is added to the static tension of that instant as a candidate for the peak.
//!
//! # Hanging and opening shock
//!
//! Once a canopy is out on one side of a joint, the whole tied body decelerates under its drag `D(t)` and the joint holds the far
//! side (the pieces on the side away from the canopy) of mass `m_far`: `tension = m_far D(t) / m(t)`, the aft sections' own drag
//! neglected, which is conservative. The flight's samples carry the canopy's inflation (its drag area grows as `Cd A tau^2` over
//! a few tenths of a second, Knacke 1992), so the shock is read off them: its peak over the inflation window, the first
//! [`INFLATION_WINDOW`] seconds after the canopy opens (the longest the flight model inflates for) or until the joint opens,
//! whichever is first. A canopy fore of the joint has the aft sections hang (`m_far = m - m_F`, motors are aft), a canopy aft of
//! it has the forward sections (`m_far = m_F`). At terminal speed the tension settles to the weight `m_far g`, which is the
//! steady hanging load; the cause is the opening shock when it exceeds that by more than 5 %.
//!
//! Hobby references for sizing against drag separation: B. Fetter, *Using Black Powder for Parachute Deployment* (2025, shear
//! pins "to prevent drag separation"), HARA's "How To Size Ejection Charge" (pin your recovery joints against drag and inertial
//! separation), the NASA Student Launch recovery notes (drag separation by "fin drag, or the base drag effects").

use crate::aero::Aero;
use crate::atmosphere::Atmosphere;
use crate::bay_pressure::{self, overpressure, Bay};
use crate::flight::Sample;
use crate::vehicle::Vehicle;
use crate::G0;

/// What the peak load on a joint is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoadCause {
    /// Drag separation of the stack (see the [module](self)).
    #[default]
    Drag,
    /// The push of the air trapped in a bay with no vent holes.
    TrappedAir,
    /// The transient when a motor's thrust stops (burnout or staging).
    Burnout,
    /// The snatch of an earlier canopy opening.
    OpeningShock,
    /// The weight hanging from the joint under a canopy.
    Hanging,
}

/// The load on a joint up to the moment it opens (see the [module](self)).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct JointLoad {
    /// The largest force trying to pull the two sides apart (N); zero when the joint is only ever squeezed.
    pub peak: f64,
    /// When it peaks (s).
    pub time: f64,
    /// What the peak is made of.
    pub cause: LoadCause,
    /// Drag separation at that instant (N), positive pulling apart.
    pub drag: f64,
    /// The bay's push on the bulkhead at that instant (N); zero for a bay that has bled down.
    pub trapped_air: f64,
    /// The weight of what hangs from the joint under a canopy (N); zero when nothing does.
    pub hang: f64,
    /// The largest pull of an earlier canopy's opening on what is on the far side of the joint (N); zero when no canopy opens
    /// ahead of it.
    pub opening_shock: f64,
    /// The peak deceleration of the opening canopy (m/s^2) the shock comes from.
    pub opening_decel: f64,
    /// The transient of the thrust stopping (N), zero when no motor burns out while the joint is whole.
    pub burnout: f64,
}

/// How long after a canopy opens its inflation transient is searched for the opening shock (s): the longest inflation time of the
/// flight model (`flight`'s `Chute`).
pub const INFLATION_WINDOW: f64 = 1.5;

/// What hangs from a joint under a canopy, and from when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hang {
    /// The dry mass on the far side of the joint from the canopy (kg): what it carries at rest.
    pub mass: f64,
    /// When the canopy opens (s).
    pub from: f64,
    /// When the joint opens (s): the end of the window the canopy and the whole joint are both out.
    pub to: f64,
    /// Whether the canopy is aft of the joint (the forward sections are then the far side), not fore of it.
    pub canopy_aft: bool,
}

/// The drag (N) the part of a vehicle forward of a joint has on its own exposed surfaces, along the flight's samples.
#[derive(Clone, Debug)]
pub struct ForwardDrag {
    /// Aero build-up of the vehicle cut at the joint.
    aero: Aero,
    /// Reference area (m^2).
    a_ref: f64,
}

impl ForwardDrag {
    /// The part of `vehicle` forward of `station` (m from the nose tip).
    pub fn new(vehicle: &Vehicle, station: f64) -> Self {
        let cut = vehicle.truncated(station);
        ForwardDrag { a_ref: cut.reference_area().max(1e-12), aero: Aero::new(&cut) }
    }

    /// Its drag at `s` (N): the build-up's coefficient without the base, on the dynamic pressure and the reference area.
    pub fn at(&self, s: &Sample) -> f64 {
        let air = Atmosphere::standard().at_msl(s.altitude_msl);
        let re_per_m = s.air_speed * s.air_density / air.viscosity.max(1e-9);
        let cd = self.aero.drag(s.mach.max(0.0), re_per_m, None);
        s.dynamic_pressure * self.a_ref * (cd.total - cd.base).max(0.0)
    }
}

/// The load on a joint over `samples` up to time `until` (the first deployment, after which the stack is no longer whole), with
/// `forward_mass` the dry mass of everything forward of it (kg, motors are aft), `forward_drag` the drag of that part on its own
/// ([`ForwardDrag::at`]), `trapped` the bulkhead area (m^2) of the compartment and its over-pressure at each sample (Pa,
/// [`crate::bay_pressure::overpressure`]; `None` for a joint with no compartment), `hang` what hangs from it under a canopy and
/// `burnouts` the times of the burnouts and separations of the flight (s). See the [module](self).
pub fn joint_load(
    samples: &[Sample],
    until: f64,
    forward_mass: f64,
    forward_drag: impl Fn(&Sample) -> f64,
    trapped: Option<(f64, &[f64])>,
    hang: Option<Hang>,
    burnouts: &[f64],
) -> JointLoad {
    // The drag separation and the bay's push at a sample.
    let statics = |i: usize, s: &Sample| {
        let share = forward_mass.min(s.mass) / s.mass;
        let drag = share * (s.drag - s.thrust) - forward_drag(s);
        let trapped = trapped.map_or(0.0, |(area, delta)| delta.get(i).copied().unwrap_or(0.0).max(0.0) * area);
        (drag, trapped)
    };
    let mut best = JointLoad::default();
    let mut best_total = f64::NEG_INFINITY;
    for (i, s) in samples.iter().enumerate().filter(|(_, s)| s.t <= until && s.mass > 0.0) {
        let (drag, trapped) = statics(i, s);
        if drag + trapped > best_total {
            best_total = drag + trapped;
            best = JointLoad {
                time: s.t,
                cause: if trapped > drag.max(0.0) { LoadCause::TrappedAir } else { LoadCause::Drag },
                drag,
                trapped_air: trapped,
                ..JointLoad::default()
            };
        }
    }
    // The thrust stopping: the drop in acceleration it causes times the forward mass, halved.
    let mut burnout = 0.0_f64;
    for &tb in burnouts.iter().filter(|&&tb| tb <= until) {
        let Some((i, after)) = samples.iter().enumerate().find(|(_, s)| s.t > tb && s.mass > 0.0) else { continue };
        let before = samples.iter().filter(|s| s.t >= tb - BURNOUT_WINDOW && s.t <= tb).fold(0.0_f64, |m, s| m.max(s.thrust));
        let transient = 0.5 * forward_mass * ((before - after.thrust) / after.mass).max(0.0);
        burnout = burnout.max(transient);
        let (drag, trapped) = statics(i, after);
        if transient > 0.0 && drag + trapped + transient > best_total {
            best_total = drag + trapped + transient;
            best = JointLoad { time: tb, cause: LoadCause::Burnout, drag, trapped_air: trapped, ..JointLoad::default() };
        }
    }
    best.peak = best_total.max(0.0);
    if best_total <= 0.0 {
        best = JointLoad { time: if best_total.is_finite() { best.time } else { 0.0 }, ..JointLoad::default() };
    }
    best.burnout = burnout;
    if let Some(h) = hang.filter(|h| h.mass > 0.0) {
        let weight = h.mass * G0;
        best.hang = weight;
        let (mut shock, mut shock_at) = (0.0_f64, h.from);
        for s in samples.iter().filter(|s| s.t >= h.from && s.t <= h.to.min(h.from + INFLATION_WINDOW) && s.mass > 0.0) {
            let far = if h.canopy_aft { forward_mass.min(s.mass) } else { (s.mass - forward_mass).max(0.0) };
            best.opening_decel = best.opening_decel.max(s.drag / s.mass);
            if far * s.drag / s.mass > shock {
                shock = far * s.drag / s.mass;
                shock_at = s.t;
            }
        }
        best.opening_shock = shock;
        let (held, at) = if shock > weight { (shock, shock_at) } else { (weight, h.from) };
        if held > best.peak {
            best.peak = held;
            best.time = at;
            best.cause = if shock > OPENING_SHOCK_DOMINANCE * weight { LoadCause::OpeningShock } else { LoadCause::Hanging };
        }
    }
    best
}

/// How far before a burnout the thrust is read for the drop it causes (s).
const BURNOUT_WINDOW: f64 = 0.1;

/// How much the opening shock has to exceed the steady hanging weight to be named the cause of the peak.
const OPENING_SHOCK_DOMINANCE: f64 = 1.05;

/// A joint's load over a flight: which joint, when it opened and the load up to then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointReport {
    /// The joint, by the airframe part just aft of it (as the model's stored recovery choices name it).
    pub aft: bowshock_model::PartId,
    /// When it opened (s): the first deployment of a device that opens it, or its own separation.
    pub open_at: f64,
    /// Altitude above ground when it opened (m).
    pub altitude: f64,
    /// The load up to then.
    pub load: JointLoad,
    /// The air pressure of the bay behind the joint's charge, when the joint has one.
    pub bay: Option<BayReport>,
}

/// The most over-pressure a vented bay should carry (Pa): half a psi.
pub const BAY_LIMIT: f64 = 0.5 * 6_894.757;

/// The pressure of the bay of a joint's charge over the flight (see [`crate::bay_pressure`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BayReport {
    /// The largest over-pressure of the bay against the air outside before the joint opens (Pa); zero when it is never over.
    pub peak: f64,
    /// When it peaks (s).
    pub time: f64,
    /// The diameter of the tube's holes, or the rule's for the holes it would have (m).
    pub hole_diameter: f64,
    /// The fewest holes of that diameter that keep the over-pressure under [`BAY_LIMIT`]; `None` when no count up to the most a
    /// tube takes does.
    pub holes_for_limit: Option<u32>,
}

/// The load on every joint of `rocket`'s recovery plan that opens during `result`, which `vehicle` flew (the whole stack: the
/// vehicle of [`crate::from_model::Phase::Full`]); joints whose device never deployed in the flight have no entry. The forward
/// mass is the plan's dry mass of the sections forward of the joint (of its own stage, for a stage that has dropped: that stage's
/// branch is the trajectory), the compartment's air is bled by the vent holes of the tube it lies in
/// ([`bowshock_model::Rocket::vent_report`], [`crate::bay_pressure`]), a canopy that opened on either side of the joint earlier on its trajectory has the far side hang from it
/// (with its opening shock), and the burnouts and separations before it are checked for the thrust-stop transient. See the
/// [module](self).
pub fn joint_loads(rocket: &bowshock_model::Rocket, vehicle: &Vehicle, result: &crate::flight::FlightResult) -> Vec<JointReport> {
    use crate::flight::{BranchKind, EventKind, Trajectory};
    let plan = rocket.recovery_plan();
    let deploys = |t: &Trajectory, name: &str| t.events.iter().find(|e| matches!(&e.kind, EventKind::Deploy(n) if n == name)).map(|e| e.t);
    let mut out = Vec::new();
    for oj in &plan.joints {
        let mut names: Vec<String> = oj.opened_by.iter().filter_map(|id| plan.device(*id)).map(|d| d.name.clone()).collect();
        if oj.separation.is_some() {
            names.push("Separation".to_string());
        }
        let stage = plan.sections[oj.fore_section].stage;
        // The trajectory it opens on: the primary one, else the dropped stage's.
        let open_on = |t: &Trajectory| names.iter().filter_map(|n| deploys(t, n)).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.min(x))));
        let (trajectory, branch) = match open_on(&result.trajectory) {
            Some(_) => (&result.trajectory, None),
            None => match result.branches.iter().find(|b| b.kind == BranchKind::Stage && open_on(&b.trajectory).is_some()) {
                Some(b) => (&b.trajectory, Some(b)),
                None => continue,
            },
        };
        let Some(open_at) = open_on(trajectory) else { continue };
        let (cut, station) = match branch {
            None => (vehicle.clone(), oj.joint.station),
            Some(b) => match (vehicle.dropped_stage(b.stage), vehicle.stages.get(b.stage + 1)) {
                (Some(v), Some(above)) => (v, oj.joint.station - above.aft_station),
                _ => continue,
            },
        };
        let forward_mass: f64 =
            plan.sections.iter().filter(|s| s.index <= oj.fore_section && (branch.is_none() || s.stage == stage)).map(|s| s.mass.mass).sum();
        let first = trajectory.events.iter().filter(|e| matches!(e.kind, EventKind::Deploy(_))).map(|e| e.t).fold(open_at, f64::min);
        // A canopy that opened on either side of the joint earlier: the far side hangs from it.
        let hung_from = plan
            .devices
            .iter()
            .filter(|d| plan.sections[d.hangs_from].stage == stage)
            .filter_map(|d| deploys(trajectory, &d.name).map(|t| (t, d.hangs_from > oj.fore_section)))
            .filter(|&(t, _)| t < open_at)
            .fold(None, |m: Option<(f64, bool)>, x| Some(m.map_or(x, |m| if x.0 < m.0 { x } else { m })));
        let hang = hung_from.map(|(from, canopy_aft)| {
            let far = |range: std::ops::Range<usize>| plan.sections[range].iter().filter(|s| s.stage == stage).map(|s| s.mass.mass).sum();
            let mass = if canopy_aft { forward_mass } else { far(oj.fore_section + 1..plan.sections.len()) };
            Hang { mass, from, to: open_at, canopy_aft }
        });
        let burnouts: Vec<f64> = trajectory.events.iter().filter(|e| matches!(e.kind, EventKind::Burnout | EventKind::Separation)).map(|e| e.t).collect();
        let bay = rocket.joint_ejection(oj.joint.between.1).map(|e| {
            let report = rocket.vent_report(e.compartment.part);
            (e, report)
        });
        let drag = ForwardDrag::new(&cut, station);
        // The bay's over-pressure along the flight up to the first deployment: bled by the tube's holes and the leak of the fit.
        let samples = &trajectory.samples;
        let delta = bay.as_ref().map(|(e, v)| overpressure(samples, first, Bay { volume: e.volume, vent_area: v.map_or(0.0, |v| v.area()) + e.leak_area }));
        let trapped = bay.as_ref().zip(delta.as_deref()).map(|((e, _), d)| (e.area, d));
        let load = joint_load(samples, first, forward_mass, |s| drag.at(s), trapped, hang, &burnouts);
        let altitude = samples.iter().find(|s| s.t >= open_at).map_or(0.0, |s| s.altitude);
        let bay = bay.zip(delta.as_deref()).map(|((e, v), d)| {
            let (peak, time) = bay_pressure::peak(samples, d);
            let hole_diameter = v.map_or(0.0, |v| v.diameter);
            let holes_for_limit =
                bay_pressure::holes_for_limit(samples, first, e.volume, e.leak_area, hole_diameter, BAY_LIMIT, bowshock_model::VENT_MAX_COUNT.into());
            BayReport { peak, time, hole_diameter, holes_for_limit }
        });
        out.push(JointReport { aft: oj.joint.between.1, open_at, altitude, load, bay });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A coasting stack at one instant: 10 kg with 40 N of drag and no thrust, the air at 90 kPa.
    fn coasting(t: f64) -> Sample {
        Sample { t, mass: 10.0, drag: 40.0, thrust: 0.0, air_pressure: 90_000.0, ..Sample::default() }
    }

    #[test]
    fn a_forward_part_that_drags_in_proportion_to_its_mass_feels_nothing() {
        // 3 kg of the 10 kg, with 12 N of the 40 N: the same deceleration, so the joint carries no load.
        let samples = [coasting(1.0), coasting(2.0)];
        let load = joint_load(&samples, 10.0, 3.0, |_| 12.0, None, None, &[]);
        assert_eq!(load.peak, 0.0);
    }

    #[test]
    fn a_heavy_slick_forward_part_is_pulled_back_by_the_draggy_tail() {
        // 3 kg with only 4 N of its own drag in a 10 kg stack with 40 N: it would decelerate at 1.33 m/s^2, the stack at 4 m/s^2.
        // The tail holds it back with 3 * 40 / 10 - 4 = 8 N.
        let samples = [coasting(1.0), coasting(2.0)];
        let load = joint_load(&samples, 10.0, 3.0, |_| 4.0, None, None, &[]);
        assert!((load.peak - 8.0).abs() < 1e-12, "{load:?}");
        assert!((load.drag - 8.0).abs() < 1e-12);
        assert_eq!(load.trapped_air, 0.0);
    }

    #[test]
    fn a_draggy_forward_part_squeezes_the_joint_and_thrust_takes_the_load_off() {
        // A forward part with more drag than its share is pushed back onto the tail: compression, no separating load.
        assert_eq!(joint_load(&[coasting(1.0)], 10.0, 3.0, |_| 30.0, None, None, &[]).peak, 0.0);
        // Under 100 N of thrust the whole stack accelerates and the forward part is pushed along: compression again.
        let burning = Sample { thrust: 100.0, ..coasting(1.0) };
        assert_eq!(joint_load(&[burning], 10.0, 3.0, |_| 4.0, None, None, &[]).peak, 0.0);
    }

    #[test]
    fn the_peak_is_found_in_time_and_stops_at_the_first_deployment() {
        let samples = [Sample { drag: 20.0, ..coasting(1.0) }, Sample { drag: 60.0, ..coasting(2.0) }, Sample { drag: 100.0, ..coasting(3.0) }];
        // Forward drag 0: tension = 0.3 * D.
        let all = joint_load(&samples, 10.0, 3.0, |_| 0.0, None, None, &[]);
        assert!((all.peak - 30.0).abs() < 1e-12 && all.time == 3.0, "{all:?}");
        let early = joint_load(&samples, 2.5, 3.0, |_| 0.0, None, None, &[]);
        assert!((early.peak - 18.0).abs() < 1e-12 && early.time == 2.0, "{early:?}");
    }

    #[test]
    fn a_sealed_bay_adds_the_pressure_difference_on_its_bulkhead_and_holes_take_it_away() {
        let climb = [Sample { air_pressure: 101_325.0, ..coasting(0.0) }, Sample { air_pressure: 71_325.0, ..coasting(5.0) }];
        // 30 kPa on 0.01 m^2 is 300 N, on top of the drag separation (0 here: the forward part's share equals its own drag).
        let sealed = overpressure(&climb, 10.0, Bay { volume: 0.005, vent_area: 0.0 });
        let load = joint_load(&climb, 10.0, 3.0, |_| 12.0, Some((0.01, &sealed)), None, &[]);
        assert!((load.trapped_air - 300.0).abs() < 1e-9, "{load:?}");
        assert!((load.peak - 300.0).abs() < 1e-9 && load.time == 5.0 && load.cause == LoadCause::TrappedAir);
        assert_eq!(joint_load(&climb, 10.0, 3.0, |_| 12.0, None, None, &[]).trapped_air, 0.0, "no compartment");
        // Holes bleed it: a partial load.
        let holed = overpressure(&climb, 10.0, Bay { volume: 0.005, vent_area: 1e-5 });
        let part = joint_load(&climb, 10.0, 3.0, |_| 12.0, Some((0.01, &holed)), None, &[]);
        assert!(part.trapped_air < load.trapped_air, "{part:?}");
    }

    #[test]
    fn the_leak_of_the_joints_fit_bleeds_a_sealed_bay_the_looser_the_more() {
        use bowshock_model::{leak_area, JointFit};
        // A slow climb: 10 kPa over 30 s, sampled every half second, into a 5 litre bay behind a 70 mm bore.
        let climb: Vec<Sample> =
            (0..=60).map(|i| Sample { air_pressure: 101_325.0 - 10_000.0 * f64::from(i) / 60.0, ..coasting(f64::from(i) * 0.5) }).collect();
        let peak_with = |area: f64| bay_pressure::peak(&climb, &overpressure(&climb, 30.0, Bay { volume: 0.005, vent_area: area })).0;
        let [tight, normal, loose] = JointFit::ALL.map(|f| peak_with(leak_area(0.07, f)));
        let sealed = peak_with(0.0);
        assert!((sealed - 10_000.0).abs() < 1e-6, "{sealed}");
        assert!(sealed > tight && tight > normal && normal > loose && loose > 0.0, "{sealed} {tight} {normal} {loose}");
        // On a slow climb a normal fit already takes most of it off.
        assert!(normal < 0.5 * sealed, "{normal}");
    }

    #[test]
    fn what_hangs_under_a_canopy_is_its_weight() {
        let load = joint_load(&[coasting(1.0)], 10.0, 3.0, |_| 12.0, None, Some(Hang { mass: 5.0, from: 40.0, to: 80.0, canopy_aft: false }), &[]);
        assert!((load.hang - 5.0 * G0).abs() < 1e-9);
        assert!((load.peak - 5.0 * G0).abs() < 1e-9 && load.time == 40.0);
        assert_eq!(load.cause, LoadCause::Hanging);
    }

    #[test]
    fn the_opening_shock_is_the_far_sides_share_of_the_canopys_drag() {
        // 10 kg stack, 3 kg forward, a canopy fore of the joint: the 7 kg aft side holds 7/10 of the drag, up to the inflation peak.
        let at = |t: f64, drag: f64| Sample { t, mass: 10.0, drag, ..Sample::default() };
        let samples = [at(10.0, 0.0), at(10.2, 300.0), at(10.4, 900.0), at(10.8, 400.0), at(14.0, 2000.0)];
        let hang = Hang { mass: 7.0, from: 10.0, to: 20.0, canopy_aft: false };
        let load = joint_load(&samples, 9.0, 3.0, |_| 0.0, None, Some(hang), &[]);
        // The sample at 14 s is past the inflation window.
        assert!((load.opening_shock - 0.7 * 900.0).abs() < 1e-9, "{load:?}");
        assert!((load.opening_decel - 90.0).abs() < 1e-9);
        assert_eq!((load.cause, load.time), (LoadCause::OpeningShock, 10.4));
        assert!((load.peak - 630.0).abs() < 1e-9 && (load.hang - 7.0 * G0).abs() < 1e-9);
        // A canopy aft of the joint: the 3 kg forward part is the far side.
        let aft = joint_load(&samples, 9.0, 3.0, |_| 0.0, None, Some(Hang { canopy_aft: true, mass: 3.0, ..hang }), &[]);
        assert!((aft.opening_shock - 0.3 * 900.0).abs() < 1e-9, "{aft:?}");
        // Ending the window early at the joint's opening leaves out the later samples.
        let early = joint_load(&samples, 9.0, 3.0, |_| 0.0, None, Some(Hang { to: 10.3, ..hang }), &[]);
        assert!((early.opening_shock - 0.7 * 300.0).abs() < 1e-9, "{early:?}");
        // A slow settle: only the weight is left, named hanging.
        let settled = [Sample { drag: 98.0665, ..at(10.0, 0.0) }];
        let load = joint_load(&settled, 9.0, 3.0, |_| 0.0, None, Some(hang), &[]);
        assert_eq!(load.cause, LoadCause::Hanging, "{load:?}");
    }

    #[test]
    fn the_thrust_stopping_loads_the_joint_by_the_iclr_rule() {
        // 4 kg forward of the joint in a 10 kg stack; 200 N of thrust ends at 5 s: da = 200 / 10 = 20 m/s^2, load 0.5 * 4 * 20 = 40 N.
        let at = |t: f64, thrust: f64| Sample { t, mass: 10.0, thrust, drag: 0.0, ..Sample::default() };
        let samples = [at(4.8, 200.0), at(4.95, 200.0), at(5.05, 0.0), at(6.0, 0.0)];
        let load = joint_load(&samples, 10.0, 4.0, |_| 0.0, None, None, &[5.0]);
        assert!((load.burnout - 40.0).abs() < 1e-9, "{load:?}");
        assert_eq!((load.cause, load.time), (LoadCause::Burnout, 5.0));
        assert!((load.peak - 40.0).abs() < 1e-9);
        // Not while the joint is no longer whole, nor without a thrust drop.
        assert_eq!(joint_load(&samples, 4.9, 4.0, |_| 0.0, None, None, &[5.0]).burnout, 0.0);
        assert_eq!(joint_load(&samples, 10.0, 4.0, |_| 0.0, None, None, &[]).burnout, 0.0);
    }

    #[test]
    fn the_part_forward_of_a_joint_has_the_drag_of_its_own_surfaces() {
        use crate::vehicle::{BodyKind, BodySegment, NoseShape};
        let body = |station: f64, length: f64, kind: BodyKind, fore: f64, aft: f64| BodySegment {
            station,
            length,
            fore_radius: fore,
            aft_radius: aft,
            kind,
            tip_radius: 0.0,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        };
        let vehicle = Vehicle {
            reference_diameter: 0.1,
            body: vec![body(0.0, 0.3, BodyKind::Nose(NoseShape::TangentOgive), 0.0, 0.05), body(0.3, 1.0, BodyKind::Tube, 0.05, 0.05)],
            fin_sets: Vec::new(),
            tube_fins: Vec::new(),
            protuberances: Vec::new(),
            stages: Vec::new(),
            labels: Default::default(),
        };
        let sample =
            Sample { air_speed: 200.0, mach: 0.6, air_density: 1.2, dynamic_pressure: 0.5 * 1.2 * 200.0 * 200.0, altitude_msl: 0.0, ..Sample::default() };
        let nose = ForwardDrag::new(&vehicle, 0.3).at(&sample);
        let longer = ForwardDrag::new(&vehicle, 1.3).at(&sample);
        assert!(nose > 0.0, "a nose has drag");
        assert!(longer > nose, "more skin forward of the joint, more drag: {longer} against {nose}");
    }
}
