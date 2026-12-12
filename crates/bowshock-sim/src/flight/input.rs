use std::sync::Arc;

use crate::drag_table::DragTable;
use crate::terrain::Terrain;
use crate::vehicle::Vehicle;

/// Gust intensity setting (standard deviation as a fraction of the mean wind speed).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turbulence {
    /// No gusts.
    #[default]
    Off,
    /// 5 % of mean wind.
    Low,
    /// 10 % of mean wind.
    Med,
    /// 20 % of mean wind.
    High,
}

impl Turbulence {
    /// Gust standard deviation as a fraction of mean wind speed.
    pub fn intensity(self) -> f64 {
        match self {
            Turbulence::Off => 0.0,
            Turbulence::Low => 0.05,
            Turbulence::Med => 0.10,
            Turbulence::High => 0.20,
        }
    }
}

/// One point of a wind profile (see [`Launch::wind_levels`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindPoint {
    /// Altitude above the site (m).
    pub altitude: f64,
    /// Wind speed (m/s).
    pub speed: f64,
    /// Direction the wind blows *from*, clockwise from north (rad).
    pub from: f64,
}

/// Launch site and conditions.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    /// Launch rail length (m).
    pub rail_length: f64,
    /// Rail tilt from vertical (rad).
    pub angle_from_vertical: f64,
    /// Azimuth the rail leans towards, clockwise from north (rad).
    pub direction: f64,
    /// Site altitude above sea level (m).
    pub site_altitude: f64,
    /// Ground temperature at the site (K).
    pub ground_temperature: f64,
    /// Mean wind speed at the ground (m/s).
    pub wind_speed: f64,
    /// Direction the ground wind blows *from*, clockwise from north (rad), meteorological convention.
    pub wind_from: f64,
    /// The wind above the ground, ascending in altitude: linear in east and north between points, held above the top one (see [`Launch::wind_at`]).
    /// Empty for a wind that is the same at every altitude.
    pub wind_levels: Vec<WindPoint>,
    /// Gust intensity.
    pub turbulence: Turbulence,
    /// Seed for the gust generator.
    pub seed: u64,
    /// Geodetic latitude of the site (rad): with one, gravity follows the latitude and the Coriolis acceleration of the
    /// rotating Earth acts (see the module docs); `None` is a flat, non-rotating Earth with standard gravity.
    pub latitude: Option<f64>,
    /// Start in the air instead of on the rail: `(altitude above the site m, speed m/s along the launch direction)`.
    pub air_start: Option<(f64, f64)>,
}

impl Default for Launch {
    fn default() -> Self {
        Self {
            rail_length: 1.5,
            angle_from_vertical: 0.0,
            direction: 0.0,
            site_altitude: 0.0,
            ground_temperature: 288.15,
            wind_speed: 0.0,
            wind_from: 0.0,
            wind_levels: Vec::new(),
            turbulence: Turbulence::Off,
            seed: 1,
            latitude: None,
            air_start: None,
        }
    }
}

/// The wind vector `[east, north]` (m/s) of `speed` blowing from `from` (rad clockwise from north).
fn wind_vector(speed: f64, from: f64) -> [f64; 2] {
    [-speed * from.sin(), -speed * from.cos()]
}

/// The wind of `profile` (`(altitude, [east, north])`, ascending, the ground first) at altitude `h`: linear between points,
/// held below the first and above the last.
pub(super) fn wind_in(profile: &[(f64, [f64; 2])], h: f64) -> [f64; 2] {
    let Some(&(_, first)) = profile.first() else { return [0.0; 2] };
    let i = profile.partition_point(|p| p.0 <= h);
    if i == 0 {
        return first;
    }
    if i >= profile.len() {
        return profile[profile.len() - 1].1;
    }
    let ((h0, a), (h1, b)) = (profile[i - 1], profile[i]);
    let f = if h1 > h0 { (h - h0) / (h1 - h0) } else { 1.0 };
    [a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1])]
}

impl Launch {
    /// The wind profile as `(altitude, [east, north])` points: the ground wind at 0 m, then the levels above it.
    pub(super) fn wind_profile(&self) -> Vec<(f64, [f64; 2])> {
        let mut out = vec![(0.0, wind_vector(self.wind_speed, self.wind_from))];
        out.extend(self.wind_levels.iter().filter(|l| l.altitude > 0.0).map(|l| (l.altitude, wind_vector(l.speed, l.from))));
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    /// The mean wind `[east, north]` (m/s) at `altitude_agl` above the site (see [`Launch::wind_levels`]).
    pub fn wind_at(&self, altitude_agl: f64) -> [f64; 2] {
        wind_in(&self.wind_profile(), altitude_agl)
    }
}

/// Standard WMO anemometer reference height (m AGL).
pub const WIND_REF_HEIGHT: f64 = 10.0;

/// Default neutral open-terrain power-law exponent (1/7; Stull 1988).
pub const POWER_LAW_EXPONENT: f64 = 1.0 / 7.0;

/// Aerodynamic roughness length z0 (m) for open flat terrain / desert (Stull 1988, Table 9.1).
pub const ROUGHNESS_OPEN: f64 = 0.03;

/// Aerodynamic roughness length z0 (m) for crops / tall grass (Stull 1988, Table 9.1).
pub const ROUGHNESS_GRASS: f64 = 0.10;

/// Aerodynamic roughness length z0 (m) for wooded / suburban terrain (Stull 1988, Table 9.1).
pub const ROUGHNESS_SUBURBAN: f64 = 0.30;

/// Neutral atmospheric surface-layer wind profile referenced to [`WIND_REF_HEIGHT`] (10 m AGL).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SurfaceLayer {
    /// Logarithmic profile `u(z) = u10 * ln(z / z0) / ln(10 / z0)` (Stull 1988; Kaimal & Finnigan 1994).
    /// Falls back to the 1/7 power law if `roughness_m` is not in `(0, 10)`.
    LogLaw { roughness_m: f64 },
    /// Power-law profile `u(z) = u10 * (z / 10)^exponent` (default 1/7 for neutral open terrain).
    PowerLaw { exponent: f64 },
}

impl Default for SurfaceLayer {
    fn default() -> Self {
        Self::LogLaw { roughness_m: ROUGHNESS_OPEN }
    }
}

impl SurfaceLayer {
    /// Wind speed (m/s) at `altitude_m` AGL given the 10 m reference wind `u10` (m/s).
    /// Clamped cleanly to 0 at or below the ground / roughness height.
    pub fn speed_at(self, u10: f64, altitude_m: f64) -> f64 {
        if !u10.is_finite() || u10 <= 0.0 || !altitude_m.is_finite() || altitude_m <= 0.0 {
            return 0.0;
        }
        match self {
            Self::LogLaw { roughness_m } if roughness_m.is_finite() && roughness_m > 0.0 && roughness_m < WIND_REF_HEIGHT => {
                if altitude_m <= roughness_m {
                    0.0
                } else {
                    u10 * (altitude_m / roughness_m).ln() / (WIND_REF_HEIGHT / roughness_m).ln()
                }
            }
            Self::LogLaw { .. } => u10 * (altitude_m / WIND_REF_HEIGHT).powf(POWER_LAW_EXPONENT),
            Self::PowerLaw { exponent } => {
                let alpha = if exponent.is_finite() && exponent > 0.0 { exponent } else { POWER_LAW_EXPONENT };
                u10 * (altitude_m / WIND_REF_HEIGHT).powf(alpha)
            }
        }
    }

    /// Builds an ascending wind profile at `altitudes` (m AGL) from a 10 m wind `(u10, from_rad)`.
    pub fn profile(self, u10: f64, from_rad: f64, altitudes: &[f64]) -> Vec<WindPoint> {
        let mut pts: Vec<WindPoint> = altitudes
            .iter()
            .copied()
            .filter(|z| z.is_finite() && *z > 0.0)
            .map(|z| WindPoint { altitude: z, speed: self.speed_at(u10, z), from: from_rad })
            .collect();
        pts.sort_by(|a, b| a.altitude.total_cmp(&b.altitude));
        pts
    }
}

/// Convenience wrapper: 10 m reference-height wind speed at `altitude_m` AGL.
/// Uses the log law when `roughness_m` is `Some(z0)` (with 1/7 power-law fallback if out of `(0, 10)`), or the 1/7 power law when `None`.
pub fn surface_layer_speed(u10: f64, altitude_m: f64, roughness_m: Option<f64>) -> f64 {
    match roughness_m {
        Some(z0) => SurfaceLayer::LogLaw { roughness_m: z0 }.speed_at(u10, altitude_m),
        None => SurfaceLayer::PowerLaw { exponent: POWER_LAW_EXPONENT }.speed_at(u10, altitude_m),
    }
}

/// Parses an upper-air sounding / winds-aloft table (`altitude_m`, `speed_ms`, `direction_deg`) into ascending [`WindPoint`] levels.
/// Accepts comma-, tab-, or whitespace-separated columns; skips blank lines, comment lines (`#`, `//`, `;`), inline comments, and non-numeric headers.
/// Duplicate altitudes keep the last entry.
pub fn parse_sounding_table(text: &str) -> Result<Vec<WindPoint>, String> {
    let mut out = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        // Strip inline comments (`#`, `//`, `;`).
        let stripped = raw.split('#').next().unwrap_or("");
        let stripped = stripped.split("//").next().unwrap_or("");
        let stripped = stripped.split(';').next().unwrap_or("").trim();
        if stripped.is_empty() {
            continue;
        }
        let cols: Vec<&str> = stripped.split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty()).collect();
        if cols.is_empty() {
            continue;
        }
        // Non-numeric leading token indicates a header / units / separator row.
        let Ok(altitude) = cols[0].parse::<f64>() else {
            continue;
        };
        if cols.len() < 3 {
            return Err(format!("line {line_no}: expected 3 columns (altitude_m, speed_ms, direction_deg), got {}", cols.len()));
        }
        let speed = cols[1].parse::<f64>().map_err(|_| format!("line {line_no}: invalid wind speed '{}'", cols[1]))?;
        let dir_deg = cols[2].parse::<f64>().map_err(|_| format!("line {line_no}: invalid wind direction '{}'", cols[2]))?;
        if !altitude.is_finite() || altitude < 0.0 {
            return Err(format!("line {line_no}: altitude must be finite and >= 0, got {altitude}"));
        }
        if !speed.is_finite() || speed < 0.0 {
            return Err(format!("line {line_no}: wind speed must be finite and >= 0, got {speed}"));
        }
        if !dir_deg.is_finite() {
            return Err(format!("line {line_no}: wind direction must be finite, got {dir_deg}"));
        }
        let from = dir_deg.to_radians().rem_euclid(std::f64::consts::TAU);
        out.push(WindPoint { altitude, speed, from });
    }
    out.sort_by(|a, b| a.altitude.total_cmp(&b.altitude));
    // Deduplicate identical altitudes, keeping the last entry (matching `sanitized_levels`).
    let mut deduped: Vec<WindPoint> = Vec::with_capacity(out.len());
    for pt in out {
        if let Some(last) = deduped.last_mut() {
            if (last.altitude - pt.altitude).abs() == 0.0 {
                *last = pt;
                continue;
            }
        }
        deduped.push(pt);
    }
    Ok(deduped)
}

/// When a recovery device deploys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deploy {
    /// At apogee.
    Apogee,
    /// Descending through this altitude above the pad (m). It is measured from the launch
    /// site's level, not from the ground under the rocket when it flies over [`SimInput::terrain`].
    Altitude(f64),
    /// At the ejection charge of the motor in the device's stage.
    Ejection,
    /// `delay` seconds after launch (the delay field of the device is the time from launch).
    Launch,
    /// On descent (after apogee), once the air speed is below this (m/s).
    SpeedBelow(f64),
    /// Once the rocket tilts more than this from vertical after leaving the rail (rad): the body axis in the rigid-body model,
    /// the velocity in the point-mass model.
    TiltAbove(f64),
}

impl Deploy {
    /// Whether the trigger makes a drogue (apogee or ejection, before any main): under drogue-class canopies alone the airframe hangs broadside,
    /// `0.56 A_profile + 1.42 A_fin` (Niskanen 2013); with any other canopy open it hangs end-on at [`HANGING_CD`].
    pub fn drogue_class(&self) -> bool {
        matches!(self, Deploy::Apogee | Deploy::Ejection)
    }
}

/// Parachute or other recovery device.
#[derive(Clone, Debug, PartialEq)]
pub struct RecoveryDevice {
    /// Name used for the deploy event and descent-rate summary.
    pub name: String,
    /// Stage index (firing order) that carries the device.
    pub stage: usize,
    /// Drag coefficient times area (m^2).
    pub cd_area: f64,
    /// Deployment trigger.
    pub deploy: Deploy,
    /// Delay after the trigger (s).
    pub delay: f64,
}

/// A run of airframe of one stage that stays in one piece through the whole descent (see [`Descent`]).
#[derive(Clone, Debug, PartialEq)]
pub struct DescentSection {
    /// Display name (the part's, or "first to last").
    pub name: String,
    /// The stage it belongs to, in firing order (0 is the aft-most stage flown), like [`RecoveryDevice::stage`]. The sections
    /// run fore to aft, so their stages never increase.
    pub stage: usize,
    /// Dry mass of everything on it and in it, no motors (kg).
    pub mass: f64,
    /// Drag area of the section tumbling on its own, `Cd A` summed over its body profile and fins (m^2):
    /// `0.56 A_profile + 1.42 A_fin` (`bowshock_model::TUMBLE_CD_BODY`).
    pub tumble_cda: f64,
    /// The largest cross-section of the section, seen end-on (m^2): what it presents hanging in line under a canopy.
    pub frontal_area: f64,
}

/// A junction of two consecutive sections `fore` and `fore + 1` of one stage that opens during the descent.
#[derive(Clone, Debug, PartialEq)]
pub struct DescentJoint {
    /// Index of the section fore of the joint.
    pub fore: usize,
    /// The recovery devices (indices into [`SimInput::recovery`]) whose deployment opens it: a canopy, or a separation with
    /// no canopy (a device of zero drag area).
    pub opened_by: Vec<usize>,
    /// The sections either side stay tied by a shock cord once it is open.
    pub tethered: bool,
}

/// How the airframe comes apart under recovery (`bowshock_model::Rocket::recovery_plan`): sections, the joints a device opens, and where each device hangs.
/// Without one ([`SimInput::descent`] `None`) the rocket stays one body and its airframe drag fades out as a canopy fills.
#[derive(Clone, Debug, PartialEq)]
pub struct Descent {
    /// The sections, fore to aft.
    pub sections: Vec<DescentSection>,
    /// The joints that open, fore to aft.
    pub joints: Vec<DescentJoint>,
    /// By recovery device: the section it hangs from; `None` for the section holding stage 0's motor mount.
    pub hangs: Vec<Option<usize>>,
    /// By stage (firing order): the section holding its motor mount. The body holding the motor section of the aft-most stage
    /// still flying is the primary track, and it carries the motors.
    pub motor_sections: Vec<usize>,
}

/// Axial drag coefficient, on its cross-section, of a section hanging in line under a canopy: an own estimate, a little under the 0.55
/// that the zero-lift build-up gives the bundled example at 10-40 m/s.
pub const HANGING_CD: f64 = 0.5;

/// Which equations of motion fly the rocket.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlightModel {
    /// Three degrees of freedom: a point mass whose axis always points into the relative wind (perfect weathercocking, no angle
    /// of attack), Niskanen (2009) section 4.2. Kept for regression and fast sweeps.
    PointMass,
    /// Rigid body with quaternion attitude: pitch, yaw and roll dynamics, aerodynamic, crossflow and jet damping, inertias of the parts and burning propellant.
    /// Under a deployed parachute the descent reverts to the point-mass model.
    #[default]
    RigidBody,
}

/// Everything needed to fly a vehicle.
#[derive(Clone, Debug, PartialEq)]
pub struct SimInput {
    /// The vehicle.
    pub vehicle: Vehicle,
    /// Launch conditions.
    pub launch: Launch,
    /// Recovery devices.
    pub recovery: Vec<RecoveryDevice>,
    /// Fine time step used on the rail and under thrust (s); default 0.001. The rigid-body model shortens it whenever the
    /// pitch dynamics need it.
    pub dt: f64,
    /// Hard stop (s); default 600.
    pub max_time: f64,
    /// Equations of motion; default [`FlightModel::RigidBody`].
    pub model: FlightModel,
    /// CFD drag tables, index `k` for the stack with the lowest `k` stages dropped; missing or `None` flies the build-up.
    pub drag_tables: Vec<Option<DragTable>>,
    /// How the airframe comes apart under recovery; `None` keeps the rocket one body (see [`Descent`]).
    pub descent: Option<Descent>,
    /// The ground round the pad: everything that comes down lands where it meets it. `None` is flat ground at the pad's level.
    /// Altitudes (apogee, deployments, wind profile) stay measured from the pad.
    pub terrain: Option<Arc<Terrain>>,
    /// Whether the motor exhaust takes drag off the base while a motor burns (the jet model); default `true`. `false` is a diagnostic for comparison
    /// tools: the base keeps its power-off drag, and the thrust, including its rise with altitude, is unchanged.
    pub jet_base_drag: bool,
}

impl SimInput {
    /// Input with default step (1 ms), `max_time` (600 s), the rigid-body model and flat ground.
    pub fn new(vehicle: Vehicle, launch: Launch, recovery: Vec<RecoveryDevice>) -> Self {
        Self {
            vehicle,
            launch,
            recovery,
            dt: 0.001,
            max_time: 600.0,
            model: FlightModel::default(),
            drag_tables: Vec::new(),
            descent: None,
            terrain: None,
            jet_base_drag: true,
        }
    }

    /// The ground's height (m) above the pad at `east`, `north` metres from it: 0 on flat ground.
    pub fn ground(&self, east: f64, north: f64) -> f64 {
        self.terrain.as_ref().map_or(0.0, |t| t.height(east, north))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_law_reproduces_u10_and_increases_monotonically() {
        let u10 = 6.5;
        let layer = SurfaceLayer::LogLaw { roughness_m: ROUGHNESS_OPEN };
        assert!((layer.speed_at(u10, WIND_REF_HEIGHT) - u10).abs() < 1e-12);
        assert_eq!(layer.speed_at(u10, 0.0), 0.0);
        assert_eq!(layer.speed_at(u10, -5.0), 0.0);
        assert_eq!(layer.speed_at(u10, ROUGHNESS_OPEN), 0.0);

        let zs = [0.05, 1.0, 2.0, 5.0, 10.0, 30.0, 100.0, 300.0, 1000.0];
        let us: Vec<f64> = zs.iter().map(|&z| layer.speed_at(u10, z)).collect();
        for w in us.windows(2) {
            assert!(w[1] > w[0], "expected strictly increasing speed: {us:?}");
        }

        // Power-law fallback when z0 is out of (0, 10) and explicit PowerLaw both match u10 at 10 m.
        let fallback = SurfaceLayer::LogLaw { roughness_m: 15.0 };
        let power = SurfaceLayer::PowerLaw { exponent: POWER_LAW_EXPONENT };
        assert!((fallback.speed_at(u10, 10.0) - u10).abs() < 1e-12);
        assert!((fallback.speed_at(u10, 100.0) - power.speed_at(u10, 100.0)).abs() < 1e-12);
        assert!((surface_layer_speed(u10, 10.0, None) - u10).abs() < 1e-12);
        assert!((surface_layer_speed(u10, 10.0, Some(ROUGHNESS_GRASS)) - u10).abs() < 1e-12);

        // Profile helper sorts ascending and drops non-positive altitudes.
        let prof = layer.profile(u10, 1.0, &[300.0, 0.0, 10.0, 100.0]);
        assert_eq!(prof.len(), 3);
        assert_eq!(prof.iter().map(|p| p.altitude).collect::<Vec<_>>(), vec![10.0, 100.0, 300.0]);
        assert!((prof[0].speed - u10).abs() < 1e-12);
    }

    #[test]
    fn sounding_parser_handles_comments_headers_empty_lines_and_sorts() {
        let table = r#"
            # Upper-air sounding
            // Station: KBOI
            ; 12Z run

            ALT_M, SPEED_MS, DIR_DEG
            ---    ---       ---
            1500, 18.5, 270 # 850 hPa
            100   4.2   180
            500,  9.0,  225 // 950 hPa
            500   9.5   230 ; duplicate altitude, last wins
            0\t2.0\t360
        "#
        .replace("\\t", "\t");
        let pts = parse_sounding_table(&table).expect("valid sounding table");
        assert_eq!(pts.len(), 4);
        assert_eq!(pts.iter().map(|p| p.altitude).collect::<Vec<_>>(), vec![0.0, 100.0, 500.0, 1500.0]);
        assert!((pts[0].speed - 2.0).abs() < 1e-12);
        assert!((pts[0].from - 0.0).abs() < 1e-12);
        assert!((pts[1].speed - 4.2).abs() < 1e-12);
        assert!((pts[1].from - std::f64::consts::PI).abs() < 1e-12);
        assert!((pts[2].speed - 9.5).abs() < 1e-12);
        assert!((pts[2].from - 230.0_f64.to_radians()).abs() < 1e-12);
        assert!((pts[3].speed - 18.5).abs() < 1e-12);
        assert!((pts[3].from - 270.0_f64.to_radians()).abs() < 1e-12);

        // Malformed numeric rows return an error.
        assert!(parse_sounding_table("100 5.0").is_err());
        assert!(parse_sounding_table("100 -2.0 180").is_err());
        assert!(parse_sounding_table("100 bad 180").is_err());
    }
}
