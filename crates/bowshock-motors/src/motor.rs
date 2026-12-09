//! The [`Motor`] type: a thrust curve plus mass and dimension data, and its identity ([`Motor::id`]).

use serde::{Deserialize, Serialize};

/// Impulse-class upper bounds start at 2.5 N·s (class A) and double per letter, up to class O.
const CLASS_A_MAX_NS: f64 = 2.5;

/// Largest difference between a data file's integrated impulse and the listed (certified) total impulse that [`Motor::certified_scale`] treats as a
/// test-to-test difference: 15 %, a little over twice the 6.7 % standard deviation NFPA 1125 allows among the firings of one certification.
pub const CERTIFIED_SCALE_LIMIT: f64 = 0.15;

/// Prefix of [`Motor::id`] for motors that came from ThrustCurve.org (the catalogue or a download): `tc:` + its motorId.
pub const THRUSTCURVE_ID_PREFIX: &str = "tc:";
/// Prefix of [`Motor::id`] for motors read from a RASP file of unknown origin: `eng:` + [`Motor::content_hash`] in hex.
pub const FILE_ID_PREFIX: &str = "eng:";

/// What ThrustCurve.org says about a motor beyond its data file. Present on catalogue and downloaded motors.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ThrustCurveInfo {
    /// ThrustCurve.org's unique motor identifier (24 hex digits), e.g. `5f4294d20002310000000083` for the AeroTech H128W. It is the
    /// motor's [`id`](Motor::id) without its prefix, so the sidecar file does not repeat it.
    #[serde(skip)]
    pub motor_id: String,
    /// Identifier of the data file the curve was taken from.
    pub simfile_id: String,
    /// Manufacturer's full name, e.g. `Cesaroni Technology` ([`Motor::manufacturer`] holds the short name).
    pub manufacturer_name: String,
    /// ThrustCurve's common name: impulse class and average thrust, e.g. `H128`.
    pub common_name: String,
    /// `SU` (single use), `reload` or `hybrid`.
    pub motor_type: String,
    /// Certifying organisation, e.g. `Tripoli Rocketry Association, Inc.`.
    pub cert_org: String,
    /// `regular`, `occasional` or `OOP` (out of production).
    pub availability: String,
    /// Where the curve data came from: `cert` (certification test), `mfr` (manufacturer) or `user`.
    pub data_source: String,
    /// Reload case, e.g. `RMS-29/180` (empty for single-use motors).
    pub case_info: String,
    /// ThrustCurve's `delayAdjustable` flag: the listed [`Motor::delays`] are one supplied delay element drilled shorter (an
    /// AeroTech DMS or a Cesaroni Pro-X reload) rather than separate products. Note [`Motor::delay_adjustable`] also covers
    /// the AeroTech RMS reloads, which ThrustCurve does not flag.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub delay_adjustable: bool,
    /// Propellant, e.g. `White Lightning`.
    pub propellant: String,
    /// Listed (certified) total impulse, N·s. The data file's own integral can differ ([`Motor::file_impulse`]); the motor flies this one
    /// ([`Motor::certified_scale`]).
    pub listed_impulse: f64,
    /// Listed average thrust, N.
    pub listed_average_thrust: f64,
    /// Listed burn time, s.
    pub listed_burn_time: f64,
    /// Date ThrustCurve last updated the motor's information, `YYYY-MM-DD`.
    pub updated_on: String,
}

impl ThrustCurveInfo {
    /// Whether ThrustCurve lists the motor as out of production.
    pub fn out_of_production(&self) -> bool {
        self.availability.eq_ignore_ascii_case("oop")
    }
}

/// One shop's listing of a motor: a row of the parts pipeline's catalogue that names this motor.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    /// The shop's key in the parts catalogue, e.g. `wildman`.
    pub vendor: String,
    /// The product page.
    pub url: String,
    /// The price of one purchase (of [`pack_qty`](Self::pack_qty) motors), US dollars, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_usd: Option<f64>,
    /// Motors per purchase.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub pack_qty: u32,
    /// Whether the shop lists it as in stock, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available: Option<bool>,
    /// When the listing was taken from the shop (ISO-8601).
    pub fetched: String,
}

fn one() -> u32 {
    1
}

fn is_one(n: &u32) -> bool {
    *n == 1
}

/// A single rocket motor: one thrust curve with its masses and dimensions. All quantities are SI (m, kg, s, N).
#[derive(Debug, Clone, PartialEq)]
pub struct Motor {
    /// Stable identity, unique within a [`MotorDb`](crate::MotorDb): `tc:<motorId>` for a ThrustCurve.org motor, `eng:<hash>`
    /// (of the curve, see [`Motor::content_hash`]) for one read from a file. Two motors with the same designation but
    /// different curves have different ids, so both can be chosen and flown.
    pub id: String,
    /// ThrustCurve.org metadata, when the motor came from there.
    pub thrustcurve: Option<ThrustCurveInfo>,
    /// Designation as the manufacturer gives it, e.g. `H128W`, `B6-0`, `163H133-14A`.
    pub designation: String,
    /// Manufacturer's short name, with the common RASP abbreviations expanded (`AT` → `AeroTech`, `CTI` → `Cesaroni`, `E` →
    /// `Estes`).
    pub manufacturer: String,
    /// Designation without a delay suffix and without Cesaroni's leading total-impulse number, e.g. `H128W`, `H133`, `B6`.
    pub common_name: String,
    /// Motor outer diameter, m.
    pub diameter: f64,
    /// Motor length, m.
    pub length: f64,
    /// Available ejection delays, s. Empty means the motor is plugged (no ejection charge, header delay `P`).
    pub delays: Vec<f64>,
    /// Propellant mass, kg.
    pub propellant_mass: f64,
    /// Total (loaded) motor mass, kg.
    pub total_mass: f64,
    /// Thrust curve as `(time s, thrust N)` points with non-decreasing time. Thrust is taken as rising linearly from zero at
    /// `t = 0` to the first point when that point is later than `t = 0`.
    pub points: Vec<(f64, f64)>,
    /// `true` when the curve was hand-entered from manufacturer totals rather than measured data (file comment `APPROXIMATED`).
    pub approximated: bool,
    /// Comment lines that preceded the motor in the file (source and attribution), without the leading `;`. Not kept in the
    /// binary catalogue or download cache (their [`MotorFile`](crate::MotorFile) carries the attribution).
    pub comments: Vec<String>,
    /// Where shops sell it, as the parts pipeline lists them (see [`Offer`]); empty for a motor of a user's own file. Packed into
    /// the catalogue and the download cache.
    pub offers: Vec<Offer>,
}

impl Motor {
    /// The ThrustCurve.org motorId, when the motor came from there.
    pub fn thrustcurve_id(&self) -> Option<&str> {
        self.id.strip_prefix(THRUSTCURVE_ID_PREFIX)
    }

    /// A 64-bit FNV-1a hash of what makes the curve this curve: the designation (case-insensitive), dimensions, masses and
    /// every point, each number at `f32` precision (the precision of the binary catalogue, so a catalogue motor and the same
    /// data read from a file hash alike). Equal for the same data read from two files, whatever the comments or manufacturer
    /// spelling; stable across runs and builds (it names file motors in saved documents).
    pub fn content_hash(&self) -> u64 {
        const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
        const PRIME: u64 = 0x0000_0100_0000_01b3;
        let mut h = OFFSET;
        let mut eat = |bytes: &[u8]| {
            for &b in bytes {
                h = (h ^ u64::from(b)).wrapping_mul(PRIME);
            }
        };
        let number = |v: f64| (v as f32).to_bits().to_le_bytes();
        eat(self.designation.trim().to_ascii_uppercase().as_bytes());
        for v in [self.diameter, self.length, self.propellant_mass, self.total_mass] {
            eat(&number(v));
        }
        for &(t, f) in &self.points {
            eat(&number(t));
            eat(&number(f));
        }
        h
    }

    /// The id a motor read from a file gets: [`FILE_ID_PREFIX`] and the [`content_hash`](Self::content_hash) in hex.
    pub fn file_id(&self) -> String {
        format!("{FILE_ID_PREFIX}{:016x}", self.content_hash())
    }

    /// This motor under another name: `designation` and `manufacturer` replaced, [`common_name`](Self::common_name) and
    /// [`id`](Self::id) (the [`file_id`](Self::file_id) of the renamed curve) following. How a design's own name for a curve
    /// stored in its file (OpenRocket names it by digest, with whatever designation the user typed) becomes a motor.
    pub fn renamed(&self, designation: &str, manufacturer: &str) -> Motor {
        let designation = designation.trim().to_string();
        let mut motor = Motor { common_name: common_name(&designation), designation, manufacturer: manufacturer.trim().to_string(), ..self.clone() };
        motor.id = motor.file_id();
        motor
    }

    /// Whether `other` holds the same curve data (see [`content_hash`](Self::content_hash)), whatever its id.
    pub fn same_data(&self, other: &Motor) -> bool {
        self.content_hash() == other.content_hash()
    }

    /// Whether ThrustCurve.org lists the motor as out of production (a user's own file never is).
    pub fn discontinued(&self) -> bool {
        self.thrustcurve.as_ref().is_some_and(ThrustCurveInfo::out_of_production)
    }

    /// Time of the last curve point, s (zero for an empty curve).
    pub fn burn_time(&self) -> f64 {
        self.points.last().map_or(0.0, |p| p.0)
    }

    /// Whether the motor's ejection delay can be drilled shorter than supplied, so that [`delays`](Self::delays) are the
    /// delays one supplied element can be cut down to (the longest is the as-supplied one, [`shipped_delay`](Self::shipped_delay)).
    ///
    /// True for a motor ThrustCurve flags `delayAdjustable` (AeroTech DMS "adjustable delay" single-use motors, whose
    /// universal drilling tool removes 4 or 8 s, or 2 or 6 s with its washer; Cesaroni Pro-X reloads, whose ProDAT tool
    /// removes fixed amounts on Pro38 and a vernier 0 to 10 s on Pro54) and for any AeroTech RMS reload, which the RMS delay
    /// drilling tool shortens in the same 2 s steps (never below 4 s) but which ThrustCurve leaves unflagged. A motor read
    /// from a file carries no such information and is not adjustable, and neither is one with no listed delay (plugged only).
    ///
    /// Sources: AeroTech DMS instructions (<https://www.rocketryworks.com/content/PDF/DMS%20Delay%20Adjustment%20Instructions.pdf>);
    /// RMS Delay Drilling Tool (<https://www.rocketarium.com/RMS/Accessories/Delay-Drilling-Tool-18-38>); Cesaroni ProDAT
    /// (<https://pro38.com/frequently-asked-questions>); ThrustCurve `delayAdjustable` (<https://www.thrustcurve.org/info/api.html>).
    pub fn delay_adjustable(&self) -> bool {
        let Some(info) = &self.thrustcurve else {
            return false;
        };
        let rms = info.motor_type.eq_ignore_ascii_case("reload") && self.manufacturer.eq_ignore_ascii_case("AeroTech");
        !self.delays.is_empty() && (info.delay_adjustable || rms)
    }

    /// The delay the motor is supplied with when it is [`delay_adjustable`](Self::delay_adjustable): the longest listed
    /// one, s. `None` for any other motor.
    pub fn shipped_delay(&self) -> Option<f64> {
        self.delay_adjustable().then(|| self.delays.iter().copied().fold(f64::NEG_INFINITY, f64::max)).filter(|d| d.is_finite())
    }

    /// Impulse of the data file as it is, N·s: the trapezoidal integral of [`points`](Self::points) from `t = 0`. What the motor delivers in a flight is
    /// [`total_impulse`](Self::total_impulse).
    pub fn file_impulse(&self) -> f64 {
        self.file_impulse_to(f64::INFINITY)
    }

    /// The factor on the file's thrust that makes the motor deliver its certified total impulse: `listed_impulse / file_impulse()`.
    ///
    /// The listing is the certifier's measured mean (NFPA 1125: the printed total impulse is the mean measured value); the data file is one trace, and for
    /// some motors a trace of an older test (the bundled AeroTech J570W file is Tripoli's 1998 test, 1033.8 N·s; the motor was re-tested in 2003 at
    /// 973.1 N·s with 3.5 % less propellant, and that is what has been sold since). The motor is therefore the file's shape at the certified impulse:
    /// every figure of this type but [`points`](Self::points) and [`file_impulse`](Self::file_impulse) is scaled by it, so what is shown is what flies.
    /// `1.0` when the motor has no listing (a motor read from a user's file), or when file and listing differ by more than [`CERTIFIED_SCALE_LIMIT`]:
    /// beyond that one of the two is a data error (`data/motors/AUDIT.md`), not a test-to-test difference, and the file is flown as it is.
    pub fn certified_scale(&self) -> f64 {
        let (listed, file) = (self.thrustcurve.as_ref().map_or(0.0, |i| i.listed_impulse), self.file_impulse());
        if listed <= 0.0 || file <= 0.0 {
            return 1.0;
        }
        let k = listed / file;
        if (k - 1.0).abs() <= CERTIFIED_SCALE_LIMIT {
            k
        } else {
            1.0
        }
    }

    /// The thrust curve the motor flies, `(s since ignition, N)`: the file's samples at the certified impulse ([`certified_scale`](Self::certified_scale)),
    /// from `(0, 0)` (a RASP table starts at its first thrust sample; the thrust is zero before it).
    pub fn flown_points(&self) -> Vec<(f64, f64)> {
        let k = self.certified_scale();
        let mut points = Vec::with_capacity(self.points.len() + 1);
        if self.points.first().is_some_and(|p| p.0 > 0.0) {
            points.push((0.0, 0.0));
        }
        points.extend(self.points.iter().map(|&(t, f)| (t, f * k)));
        points
    }

    /// Total impulse the motor delivers, N·s: the certified impulse where the motor has one ([`certified_scale`](Self::certified_scale)), else the
    /// integral of the file.
    pub fn total_impulse(&self) -> f64 {
        self.certified_scale() * self.file_impulse()
    }

    /// Average thrust over the burn, N (`total_impulse / burn_time`).
    pub fn average_thrust(&self) -> f64 {
        let tb = self.burn_time();
        if tb > 0.0 {
            self.total_impulse() / tb
        } else {
            0.0
        }
    }

    /// Peak thrust, N.
    pub fn max_thrust(&self) -> f64 {
        self.certified_scale() * self.points.iter().map(|p| p.1).fold(0.0, f64::max)
    }

    /// NAR/Tripoli impulse class letter, `'A'` (≤ 2.5 N·s, including the fractional A classes) through `'O'`.
    /// Each class spans a doubling of total impulse: B ≤ 5 N·s, C ≤ 10 N·s, D ≤ 20 N·s, ...
    pub fn impulse_class(&self) -> char {
        let impulse = self.total_impulse();
        let mut upper = CLASS_A_MAX_NS;
        for letter in 'A'..='N' {
            if impulse <= upper {
                return letter;
            }
            upper *= 2.0;
        }
        'O'
    }

    /// Thrust at time `t` (s since ignition) by linear interpolation, N. Zero before ignition and after burnout.
    pub fn thrust(&self, t: f64) -> f64 {
        if t < 0.0 || t > self.burn_time() {
            return 0.0;
        }
        let idx = self.points.partition_point(|p| p.0 < t);
        let (t0, f0) = if idx == 0 { (0.0, 0.0) } else { self.points[idx - 1] };
        let (t1, f1) = self.points[idx];
        let file = if t1 <= t0 { f1 } else { f0 + (f1 - f0) * (t - t0) / (t1 - t0) };
        self.certified_scale() * file
    }

    /// Impulse delivered between ignition and time `t`, N·s (piecewise-quadratic, exact for the linear thrust model).
    pub fn impulse_to(&self, t: f64) -> f64 {
        self.certified_scale() * self.file_impulse_to(t)
    }

    /// The file's own impulse between ignition and time `t`, N·s.
    fn file_impulse_to(&self, t: f64) -> f64 {
        let mut total = 0.0;
        let (mut t0, mut f0) = (0.0, 0.0);
        for &(t1, f1) in &self.points {
            if t <= t0 {
                break;
            }
            if t1 > t0 {
                let te = t.min(t1);
                let fe = f0 + (f1 - f0) * (te - t0) / (t1 - t0);
                total += 0.5 * (f0 + fe) * (te - t0);
            }
            (t0, f0) = (t1, f1);
        }
        total
    }

    /// Propellant mass still in the motor at time `t`, kg. Burn-off is proportional to impulse delivered.
    pub fn propellant_remaining(&self, t: f64) -> f64 {
        let total = self.file_impulse();
        if total <= 0.0 {
            return self.propellant_mass;
        }
        let burned = (self.file_impulse_to(t) / total).clamp(0.0, 1.0);
        self.propellant_mass * (1.0 - burned)
    }

    /// Motor mass at time `t`, kg: the empty case plus the remaining propellant.
    pub fn mass(&self, t: f64) -> f64 {
        self.total_mass - self.propellant_mass + self.propellant_remaining(t)
    }

    /// `true` if `query` names this motor, ignoring case and any delay suffix: `H128W`, `h128w-14a`, `B6-4` and `163H133-14A` /
    /// `H133` all match their motors.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim();
        if self.designation.eq_ignore_ascii_case(q) {
            return true;
        }
        let q = strip_delay(q);
        strip_delay(&self.designation).eq_ignore_ascii_case(q) || self.common_name.eq_ignore_ascii_case(q)
    }
}

/// Designation up to (not including) the first `-` (the delay suffix).
fn strip_delay(s: &str) -> &str {
    s.split('-').next().unwrap_or(s)
}

/// Common name of a designation: delay suffix and leading digits (Cesaroni's total impulse prefix) removed.
pub(crate) fn common_name(designation: &str) -> String {
    strip_delay(designation).trim_start_matches(|c: char| c.is_ascii_digit()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(thrust: f64, burn: f64) -> Motor {
        Motor {
            id: "eng:test".into(),
            thrustcurve: None,
            designation: "X10-3".into(),
            manufacturer: "Test".into(),
            common_name: "X10".into(),
            diameter: 0.029,
            length: 0.1,
            delays: vec![3.0],
            propellant_mass: 0.02,
            total_mass: 0.05,
            points: vec![(0.0, thrust), (burn, thrust), (burn, 0.0)],
            approximated: false,
            comments: vec![],
            offers: vec![],
        }
    }

    #[test]
    fn adjustable_delays_are_thrustcurves_flag_or_an_aerotech_rms_reload() {
        let with = |manufacturer: &str, motor_type: &str, flag: bool, delays: &[f64]| {
            let info = ThrustCurveInfo { motor_type: motor_type.into(), delay_adjustable: flag, ..Default::default() };
            Motor { manufacturer: manufacturer.into(), delays: delays.to_vec(), thrustcurve: Some(info), ..square(10.0, 2.0) }
        };
        let dms = with("AeroTech", "SU", true, &[6.0, 8.0, 10.0, 12.0, 14.0]);
        assert!(dms.delay_adjustable());
        assert_eq!(dms.shipped_delay(), Some(14.0));
        // An RMS reload is drilled with the RMS tool though ThrustCurve does not flag it.
        let rms = with("AeroTech", "reload", false, &[4.0, 6.0, 8.0, 10.0]);
        assert_eq!(rms.shipped_delay(), Some(10.0));
        // A fixed-delay single-use motor, another maker's reload, a plugged-only motor and a motor from a file are not.
        assert!(!with("AeroTech", "SU", false, &[5.0, 7.0]).delay_adjustable());
        assert!(!with("Loki", "reload", false, &[6.0, 10.0]).delay_adjustable());
        assert_eq!(with("AeroTech", "reload", false, &[]).shipped_delay(), None);
        assert!(!square(10.0, 2.0).delay_adjustable());
        // Cesaroni's flag stands on its own.
        assert_eq!(with("Cesaroni", "reload", true, &[3.0, 5.0, 7.0, 9.0, 12.0]).shipped_delay(), Some(12.0));
    }

    #[test]
    fn content_hash_names_the_curve_not_the_file() {
        let a = square(10.0, 2.0);
        let renamed = Motor { manufacturer: "Other".into(), comments: vec!["note".into()], designation: "x10-3".into(), ..a.clone() };
        assert_eq!(a.content_hash(), renamed.content_hash());
        assert!(a.same_data(&renamed));
        assert_ne!(a.content_hash(), square(10.0, 2.1).content_hash());
        assert_ne!(a.content_hash(), Motor { total_mass: 0.051, ..a.clone() }.content_hash());
        // FNV-1a is fixed: the id is part of saved documents and must not change between builds.
        assert_eq!(a.file_id(), format!("eng:{:016x}", a.content_hash()));
        assert_eq!(a.file_id().len(), 4 + 16);
        assert_eq!(a.thrustcurve_id(), None);
        assert_eq!(Motor { id: "tc:abc".into(), ..a }.thrustcurve_id(), Some("abc"));
    }

    #[test]
    fn constant_thrust_integrates_exactly() {
        let m = square(10.0, 2.0);
        assert!((m.total_impulse() - 20.0).abs() < 1e-12);
        assert!((m.average_thrust() - 10.0).abs() < 1e-12);
        assert_eq!(m.max_thrust(), 10.0);
        assert_eq!(m.impulse_class(), 'D');
        assert!((m.impulse_to(0.5) - 5.0).abs() < 1e-12);
    }

    #[test]
    fn interpolation_and_edges() {
        let m = Motor { points: vec![(0.1, 10.0), (0.3, 30.0), (0.5, 0.0)], ..square(1.0, 1.0) };
        // Ramp from (0, 0) to the first point.
        assert!((m.thrust(0.05) - 5.0).abs() < 1e-12);
        assert!((m.thrust(0.2) - 20.0).abs() < 1e-12);
        assert!((m.thrust(0.4) - 15.0).abs() < 1e-12);
        assert_eq!(m.thrust(-1.0), 0.0);
        assert_eq!(m.thrust(0.6), 0.0);
        // 0.5*0.1*10 + 0.5*(10+30)*0.2 + 0.5*30*0.2
        assert!((m.total_impulse() - (0.5 + 4.0 + 3.0)).abs() < 1e-12);
    }

    #[test]
    fn mass_burns_with_impulse() {
        let m = square(10.0, 2.0);
        assert!((m.mass(-1.0) - 0.05).abs() < 1e-12);
        assert!((m.mass(1.0) - 0.04).abs() < 1e-12);
        assert!((m.mass(2.0) - 0.03).abs() < 1e-12);
        assert!((m.mass(99.0) - 0.03).abs() < 1e-12);
        assert!((m.propellant_remaining(0.5) - 0.015).abs() < 1e-12);
    }

    #[test]
    fn impulse_class_boundaries() {
        let class_of = |ns: f64| square(ns, 1.0).impulse_class();
        assert_eq!(class_of(1.0), 'A');
        assert_eq!(class_of(2.5), 'A');
        assert_eq!(class_of(2.6), 'B');
        assert_eq!(class_of(10.0), 'C');
        assert_eq!(class_of(172.9), 'H');
        assert_eq!(class_of(640.0), 'I');
        assert_eq!(class_of(700.0), 'J');
        assert_eq!(class_of(15000.0), 'N');
        assert_eq!(class_of(30000.0), 'O');
    }

    #[test]
    fn designation_matching() {
        let h = Motor { designation: "163H133-14A".into(), common_name: "H133".into(), ..square(1.0, 1.0) };
        assert!(h.matches("163h133-14a") && h.matches("H133") && h.matches("H133-14A") && h.matches("163H133"));
        assert!(!h.matches("H13"));
        let b = Motor { designation: "B6-0".into(), common_name: "B6".into(), ..square(1.0, 1.0) };
        assert!(b.matches("B6-4") && b.matches("b6"));
        assert_eq!(common_name("163H133-14A"), "H133");
        assert_eq!(common_name("H128W"), "H128W");
        assert_eq!(common_name("J350W-L"), "J350W");
    }
}
