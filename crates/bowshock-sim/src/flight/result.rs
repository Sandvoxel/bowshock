use crate::roll::RollResonance;

/// Flight event kinds.
#[derive(Clone, Debug, PartialEq)]
pub enum EventKind {
    /// A motor ignited (see [`Event::stage`]).
    Ignition,
    /// A motor's ignition came while the rocket leaned past its tilt lockout: it never lights (see [`Event::stage`]).
    IgnitionInhibited,
    /// The rocket left the rail.
    RailExit,
    /// A motor burned out.
    Burnout,
    /// A stage separated (the dropped stage is [`Event::stage`]).
    Separation,
    /// Apogee.
    Apogee,
    /// A recovery device deployed (its name).
    Deploy(String),
    /// Ground contact.
    Landing,
}

/// A timed flight event.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Time (s).
    pub t: f64,
    /// What happened.
    pub kind: EventKind,
    /// Altitude above ground (m).
    pub altitude: f64,
    /// Stage involved for ignition/burnout/separation.
    pub stage: Option<usize>,
}

/// One recorded instant of the flight. All values are SI (m, s, kg, N, Pa, K, rad); stations are from the nose tip.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    /// Time (s).
    pub t: f64,
    /// Position (m): x east, y north, z up above the pad.
    pub position: [f64; 3],
    /// Ground-relative velocity (m/s).
    pub velocity: [f64; 3],
    /// Altitude above ground (m).
    pub altitude: f64,
    /// Altitude above sea level (m): the ground altitude of the site plus [`altitude`](Self::altitude).
    pub altitude_msl: f64,
    /// Vertical velocity (m/s).
    pub vertical_velocity: f64,
    /// Horizontal ground speed (m/s).
    pub horizontal_velocity: f64,
    /// Ground speed magnitude (m/s).
    pub speed: f64,
    /// Speed relative to the air, wind and gusts included (m/s).
    pub air_speed: f64,
    /// Distance from the pad measured along the ground (m).
    pub ground_distance: f64,
    /// Flight-path angle above the horizontal (rad): `+pi/2` straight up, `-pi/2` straight down.
    pub flight_path_angle: f64,
    /// Mach number relative to the air.
    pub mach: f64,
    /// Magnitude of the kinematic acceleration (m/s^2).
    pub acceleration: f64,
    /// Signed vertical acceleration (m/s^2).
    pub vertical_acceleration: f64,
    /// Thrust (N).
    pub thrust: f64,
    /// Drag force (N).
    pub drag: f64,
    /// Total airframe drag coefficient (reference-area based): the sum of the parts below, faded out as canopies fill. The
    /// recovery devices' share (`recovery_cd_area / A_ref`) is kept apart because it is hundreds of times larger.
    pub cd: f64,
    /// Airframe skin-friction drag coefficient.
    pub cd_friction: f64,
    /// Airframe pressure (wave) drag coefficient.
    pub cd_pressure: f64,
    /// Airframe base drag coefficient.
    pub cd_base: f64,
    /// Fin drag coefficient.
    pub cd_fins: f64,
    /// Launch lug and rail button drag coefficient.
    pub cd_protuberances: f64,
    /// Drag area `Cd A` of the deployed recovery devices, canopy inflation included (m^2).
    pub recovery_cd_area: f64,
    /// Total mass (kg).
    pub mass: f64,
    /// Propellant mass remaining in the motors of the stages still flying (kg).
    pub propellant_mass: f64,
    /// Centre of gravity station (m).
    pub cg: f64,
    /// Centre of pressure station at the current Mach and angle of attack in rigid-body flight, or at zero angle of attack on the rail, under recovery, or in the point-mass model (m).
    pub cp: f64,
    /// Static margin in calibers `(cp - cg) / d_ref` at the current Mach, angle of attack (in rigid-body flight; zero otherwise) and current CG.
    pub stability_margin: f64,
    /// Angle between the rocket's axis and the air velocity (rad), 0 nose first, `pi` tail first. Zero in free point-mass flight
    /// (perfect weathercocking); non-zero there only on the rail and below 1 m/s of air speed.
    pub angle_of_attack: f64,
    /// Horizontal wind speed at the rocket, gusts included (m/s).
    pub wind_speed: f64,
    /// Dynamic pressure `q = 1/2 rho v^2` of the air-relative flow (Pa).
    pub dynamic_pressure: f64,
    /// Air density (kg/m^3).
    pub air_density: f64,
    /// Air temperature (K).
    pub air_temperature: f64,
    /// Static air pressure (Pa).
    pub air_pressure: f64,
    /// Speed of sound (m/s).
    pub speed_of_sound: f64,
    /// Reynolds number based on the length of the flying stack (`rho v L / mu`).
    pub reynolds: f64,
    /// Rate of turn of the rocket's axis, the magnitude of the pitch and yaw rates (rad/s). Zero in the point-mass model, on the
    /// rail and under a parachute.
    pub pitch_rate: f64,
    /// Roll rate about the axis (rad/s), positive clockwise seen from behind (the way a fin's roll angle and positive cant turn the rocket).
    /// Zero without cant, in the point-mass model, on the rail and under a parachute.
    pub roll_rate: f64,
    /// Elevation of the rocket's axis above the horizontal (rad): `+pi/2` nose straight up, `-pi/2` nose straight down. It lags the
    /// flight-path angle by the angle of attack.
    pub attitude_angle: f64,
    /// Attitude quaternion `[w, x, y, z]` rotating body vectors (x along the nose) into x east, y north, z up.
    pub attitude: [f64; 4],
    /// Natural frequency of the pitch oscillation at this instant (rad/s), see [`crate::roll::pitch_frequency`]; zero in the point-mass model, on the rail,
    /// under a parachute, or when the CP is not aft of the CG. Compared with [`roll_rate`](Self::roll_rate) for [`Summary::roll_resonance`].
    pub pitch_frequency: f64,
}

/// Recorded flight.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trajectory {
    /// Decimated samples (about 2000), always including the start, end and event instants.
    pub samples: Vec<Sample>,
    /// Events in time order.
    pub events: Vec<Event>,
}

/// Flight summary values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    /// Apogee altitude above ground (m).
    pub apogee: f64,
    /// Time of apogee (s).
    pub time_to_apogee: f64,
    /// Apogee time minus final burnout time (s): the ideal ejection delay.
    pub optimum_delay: f64,
    /// Maximum ground speed before apogee (m/s).
    pub max_velocity: f64,
    /// Maximum Mach number before apogee.
    pub max_mach: f64,
    /// Largest angle between the rocket's axis and the air velocity (rad) from rail exit to apogee while the air speed is at least 30 m/s:
    /// tens of degrees mean it turned over (lost stability), a few degrees a wind or gust.
    pub peak_angle_of_attack: f64,
    /// Maximum kinematic acceleration before apogee (in g).
    pub max_acceleration_g: f64,
    /// Speed at rail exit (m/s); 0 if the rocket never left the rail.
    pub rail_exit_velocity: f64,
    /// Static margin at rail exit (cal), at the angle of attack the rocket has there in the rigid-body model (the CP moves forward
    /// with it, so wind lowers it) and at zero in the point-mass model.
    pub stability_off_rail_cal: f64,
    /// `(device name, descent rate m/s)`: vertical speed just before the next device deploys or the ground is hit.
    pub descent_rates: Vec<(String, f64)>,
    /// Speed at ground contact (m/s).
    pub ground_hit_velocity: f64,
    /// Time from ignition to landing (s).
    pub flight_time: f64,
    /// `(distance m, bearing deg clockwise from north)` of the landing point from the pad.
    pub landing: (f64, f64),
    /// Landing point `[east, north]` (m).
    pub landing_position: [f64; 2],
    /// Roll rate of the largest magnitude over the flight (rad/s), positive clockwise seen from behind, the way positive fin cant
    /// turns the rocket; 0 for a rocket without canted fins or in the point-mass model.
    pub max_roll_rate: f64,
    /// Roll rate at the last burnout (rad/s, same sense).
    pub roll_rate_at_burnout: f64,
    /// Roll rate at apogee (rad/s, same sense).
    pub roll_rate_at_apogee: f64,
    /// Where the spin rate meets the pitch natural frequency, if it does (see [`crate::roll`]); `None` when it keeps clear.
    pub roll_resonance: Option<RollResonance>,
    /// The piece of the rocket this track follows to the ground, named by its sections and its canopies (`Nose cone + Main`);
    /// the whole `Rocket` when nothing separates (see [`crate::flight::Descent`]).
    pub body: String,
    /// The canopies (parachutes and streamers) open on it at ground contact, in deployment order.
    pub canopies: Vec<String>,
    /// Its mass at ground contact (kg).
    pub landing_mass: f64,
    /// Knacke (1992) opening-shock loads recorded for each canopy deployed on this track.
    pub opening_shocks: Vec<OpeningShock>,
    /// Largest opening-shock load experienced on this track, if any canopy deployed.
    pub peak_opening_shock: Option<OpeningShock>,
}

/// What a [`Branch`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BranchKind {
    /// A stage dropped at a staging separation, with its own motor and recovery devices.
    #[default]
    Stage,
    /// A piece of the airframe that came off under recovery and is not tied to the primary track (see
    /// [`crate::flight::Descent`]): a nose cone released by its own canopy, say.
    Body,
}

/// A stage dropped at a separation, or a body released under recovery, flown on its own from the separation state to the ground (see [`crate::flight`]).
/// Times are from launch and stations (`cg`, `cp`) from the nose tip of the whole rocket, like the primary track's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Branch {
    /// A dropped stage or a released body.
    pub kind: BranchKind,
    /// `Booster` for the lower stage of a two-stage rocket; `Stage 1`, `Stage 2`, ... (the model's names) otherwise; a
    /// released body is named by its sections and canopies, `Nose cone + Main`.
    pub name: String,
    /// The canopies open at ground contact.
    pub canopies: Vec<String>,
    /// The dropped stage, in firing order (0 is the aft-most): the `stage` of its [`EventKind::Separation`]; zero for a body.
    pub stage: usize,
    /// Time of the separation (s): the first sample and the first event.
    pub start: f64,
    /// Samples (decimated like the primary track, always including the start, the end and the event instants) and events: the
    /// separation, a burnout that comes after it, the recovery deployments and the landing.
    pub trajectory: Trajectory,
    /// Headline numbers.
    pub summary: BranchSummary,
}

/// Infinite-mass opening-force factor `C_x` for solid-cloth canopies (Knacke 1992, NWC TP 6575 Table 5-4).
pub const KNACKE_CX_SOLID: f64 = super::OPENING_OVERSHOOT;

/// Pflanz (1942) / Knacke (1992, Fig. 5-50) finite-mass opening-force reduction factor `X_1(A)`
/// for quadratic solid-cloth inflation, with ballistic parameter `A = 2 m / (rho CdS v t_f)`.
pub fn pflanz_x1(ballistic_param: f64) -> f64 {
    if ballistic_param.is_nan() || ballistic_param <= 0.0 {
        return 0.0;
    }
    if !ballistic_param.is_finite() {
        return 1.0;
    }
    if ballistic_param < 2.0 / 3.0 {
        (4.0 / 9.0) * (1.5 * ballistic_param).powf(2.0 / 3.0)
    } else {
        let denom = 1.0 + 1.0 / (3.0 * ballistic_param);
        1.0 / (denom * denom)
    }
}

/// Parachute opening-shock load at a canopy deployment, Knacke (1992) s. 5.4:
/// `F_open = C_x * X_1 * q * (Cd S)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OpeningShock {
    /// Name of the recovery device that deployed.
    pub device: String,
    /// Deployment time (s).
    pub t: f64,
    /// Altitude above ground at deployment (m).
    pub altitude: f64,
    /// Air-relative speed at deployment (m/s).
    pub air_speed: f64,
    /// Dynamic pressure `q = 1/2 rho v^2` at deployment (Pa).
    pub dynamic_pressure: f64,
    /// Steady canopy drag area `Cd S` (m^2).
    pub cd_area: f64,
    /// Canopy fill time `t_f` (s).
    pub fill_time: f64,
    /// Infinite-mass opening-force factor `C_x` (Knacke Table 5-4).
    pub cx: f64,
    /// Pflanz finite-mass reduction factor `X_1` in `(0, 1]`.
    pub x1: f64,
    /// Peak opening-shock force `F_open = C_x X_1 q (Cd S)` (N).
    pub peak_force: f64,
    /// Peak opening deceleration `F_open / (m g_0)` (g).
    pub peak_decel_g: f64,
}

impl OpeningShock {
    /// Knacke (1992, s. 5.4) peak opening-shock load using [`KNACKE_CX_SOLID`].
    #[allow(clippy::too_many_arguments)]
    pub fn knacke(device: String, t: f64, altitude: f64, air_speed: f64, air_density: f64, cd_area: f64, fill_time: f64, mass: f64) -> Self {
        Self::knacke_with_cx(device, t, altitude, air_speed, air_density, cd_area, fill_time, mass, KNACKE_CX_SOLID)
    }

    /// Knacke (1992, s. 5.4) peak opening-shock load with explicit infinite-mass factor `cx`.
    #[allow(clippy::too_many_arguments)]
    pub fn knacke_with_cx(device: String, t: f64, altitude: f64, air_speed: f64, air_density: f64, cd_area: f64, fill_time: f64, mass: f64, cx: f64) -> Self {
        let v = air_speed.max(0.0);
        let rho = air_density.max(0.0);
        let cda = cd_area.max(0.0);
        let tf = fill_time.max(0.0);
        let q = 0.5 * rho * v * v;
        let denom = rho * cda * v * tf;
        let x1 = if denom <= 1e-30 { 1.0 } else { pflanz_x1(2.0 * mass.max(0.0) / denom) };
        let cx = cx.max(0.0);
        let peak_force = cx * x1 * q * cda;
        let peak_decel_g = if mass > 0.0 { peak_force / (mass * crate::G0) } else { 0.0 };
        Self { device, t, altitude, air_speed: v, dynamic_pressure: q, cd_area: cda, fill_time: tf, cx, x1, peak_force, peak_decel_g }
    }
}
/// Headline numbers of a [`Branch`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BranchSummary {
    /// Maximum ground speed after the separation (m/s).
    pub max_velocity: f64,
    /// `(device name, descent rate m/s)`, as [`Summary::descent_rates`]: empty for a stage without a recovery device.
    pub descent_rates: Vec<(String, f64)>,
    /// Vertical speed at ground contact (m/s, positive down): the descent rate of a tumbling stage with no device, the canopy's
    /// at the end of a descent under one.
    pub descent_rate: f64,
    /// Speed at ground contact (m/s).
    pub ground_hit_velocity: f64,
    /// Mass at ground contact (kg).
    pub landing_mass: f64,
    /// Time from launch to ground contact (s).
    pub flight_time: f64,
    /// `(distance m, bearing deg clockwise from north)` of the landing point from the pad.
    pub landing: (f64, f64),
    /// Landing point `[east, north]` (m).
    pub landing_position: [f64; 2],
    /// Opening-shock load for each canopy deployed on this branch (Knacke 1992 s. 5.4).
    pub opening_shocks: Vec<OpeningShock>,
    /// Largest peak opening-shock force across deployments on this branch (N); zero without a canopy.
    pub peak_opening_shock: f64,
}

/// Result of [`simulate`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlightResult {
    /// Time history and events.
    pub trajectory: Trajectory,
    /// Headline numbers.
    pub summary: Summary,
    /// The stages dropped on the way, one per separation, in firing order: each flown on its own from the separation to the
    /// ground. Empty for a rocket of one stage. The primary track above is the upper stack only and does not depend on them.
    pub branches: Vec<Branch>,
}
