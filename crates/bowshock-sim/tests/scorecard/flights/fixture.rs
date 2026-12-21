//! Fixture JSON to vehicle: units, nose, motor and roughness.

use std::path::PathBuf;

use bowshock_motors::{Motor, MotorDb};
use bowshock_sim::{
    BodyKind, BodySegment, FinCrossSection, FinPlanform, FinSet, Labels, MassProps, NoseShape, Protuberance, StageMass, StageMotor, ThrustCurve, Timing,
    Vehicle,
};
use serde_json::Value;

use super::run::rasp_motor;
use super::{dir, IN, LB};

pub(super) fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

pub(super) fn need(v: &Value, key: &str, what: &str) -> Result<f64, String> {
    num(v, key).ok_or_else(|| format!("{what}: missing number `{key}`"))
}

pub(super) fn nose_shape(s: &str) -> Result<NoseShape, String> {
    Ok(match s {
        "tangent-ogive" | "ogive" => NoseShape::TangentOgive,
        "conical" | "cone" => NoseShape::Conical,
        "von-karman" | "haack" => NoseShape::VonKarman,
        "elliptical" | "ellipsoid" => NoseShape::Elliptical,
        "parabolic" => NoseShape::Parabolic,
        s => return Err(format!("nose shape `{s}`")),
    })
}

pub(super) fn find_motor<'a>(db: &'a MotorDb, designation: &str, manufacturer: &str) -> Result<&'a Motor, String> {
    let want = manufacturer.to_lowercase();
    db.motors
        .iter()
        .find(|x| {
            // the RASP header names the maker by its abbreviation (`AMW`); the listing by its full name (`Animal Motor Works`)
            let maker = x.manufacturer.to_lowercase().contains(&want)
                || x.thrustcurve.as_ref().is_some_and(|i| i.manufacturer_name.to_lowercase().contains(&want));
            x.common_name.to_lowercase().starts_with(&designation.to_lowercase()) && maker
        })
        .ok_or_else(|| format!("no motor {manufacturer} {designation} in the catalogue"))
}

/// The roughness of the headline flight, metres: the default finish, or the rocket's real skin when the fixture's source states it (`skin_roughness_in`, a
/// `Finish::Custom`). One rule for every fixture kind, `ork` ones included (their design program's own finishes are the extra flight, [`Setting::Design`]).
pub(super) fn headline_roughness(f: &Value) -> f64 {
    match num(f, "skin_roughness_in") {
        Some(r) => bowshock_model::Finish::custom(r * IN).roughness(),
        None => bowshock_model::Finish::default().roughness(),
    }
}

/// Which finish a flight flies: the headline rule ([`headline_roughness`]) or the design file's own setting (`roughness_in`, a
/// setting of the team's design file, 0 for a zero-roughness run; an `ork` fixture's own per-part finishes), which is the extra column only.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Setting {
    Headline,
    Design,
}

/// The design file's roughness setting of a fixture, metres; `None` when it has none (an `ork` fixture's setting is its parts' finishes, not one number).
pub(super) fn design_roughness(f: &Value) -> Option<f64> {
    if f["kind"] == "ork" {
        return None;
    }
    Some(bowshock_model::Finish::custom(num(f, "roughness_in")? * IN).roughness())
}

/// The vehicle of a fixture: nose, sections in order, one fin set, the motor at the base, dry mass and balance from the launch weight and CG, the rail guide as two
/// buttons at 55 % and 85 % of the length. It flies at the headline finish, or at every roughness the design file's setting (when the fixture has one) for [`Setting::Design`].
pub(super) fn vehicle(f: &Value, db: &MotorDb, rasp: Option<&str>, setting: Setting) -> Result<Vehicle, String> {
    let rough = match setting {
        Setting::Design => design_roughness(f).unwrap_or_else(|| headline_roughness(f)),
        Setting::Headline => headline_roughness(f),
    };
    let nose = &f["nose"];
    let nose_len = need(nose, "length", "nose")? * IN;
    let mut body = vec![BodySegment {
        station: 0.0,
        length: nose_len,
        fore_radius: 0.0,
        aft_radius: 0.5 * need(nose, "diameter", "nose")? * IN,
        kind: BodyKind::Nose(nose_shape(nose["shape"].as_str().unwrap_or(""))?),
        tip_radius: num(nose, "blunt_radius").unwrap_or(0.0) * IN,
        roughness: rough,
        aft_bore_radius: 0.0,
    }];
    let mut x = nose_len;
    for (i, s) in f["body"].as_array().ok_or("missing `body`")?.iter().enumerate() {
        let what = format!("body[{i}]");
        let (fore, aft) = (0.5 * need(s, "fore_diameter", &what)? * IN, 0.5 * need(s, "aft_diameter", &what)? * IN);
        let length = need(s, "length", &what)? * IN;
        let kind = if (fore - aft).abs() < 1e-9 { BodyKind::Tube } else { BodyKind::Transition };
        body.push(BodySegment { station: x, length, fore_radius: fore, aft_radius: aft, kind, tip_radius: 0.0, roughness: rough, aft_bore_radius: 0.0 });
        x += length;
    }
    let length = x;
    let radius_at = |station: f64| body.iter().find(|s| station < s.aft_station() + 1e-9).map_or(0.0, |s| s.radius_at(station - s.station));
    let fin = &f["fins"];
    let (root, te_to_base) = (need(fin, "root_chord", "fins")? * IN, need(fin, "te_to_base", "fins")? * IN);
    let (te, le) = (length - te_to_base, length - te_to_base - root);
    let wedge = num(fin, "wedge_fraction").unwrap_or(0.0);
    let fin_set = FinSet {
        count: need(fin, "count", "fins")? as u32,
        station: le,
        body_radius: radius_at(0.5 * (le + te)),
        root_chord: root,
        tip_chord: need(fin, "tip_chord", "fins")? * IN,
        span: need(fin, "span", "fins")? * IN,
        sweep: need(fin, "sweep", "fins")? * IN,
        thickness: need(fin, "thickness", "fins")? * IN,
        cross_section: match fin["section"].as_str().unwrap_or("") {
            "rounded" => FinCrossSection::Rounded,
            "square" => FinCrossSection::Square,
            "airfoil" => FinCrossSection::Airfoil,
            "hexagonal" => FinCrossSection::Hexagonal(wedge.clamp(0.01, 0.5)),
            s => return Err(format!("fin section `{s}`")),
        },
        cant: 0.0,
        roughness: rough,
        planform: FinPlanform::Trapezoidal,
        mid_chord_cos: None,
        root_extent: None,
        angles: Vec::new(),
        parent: 0,
        bodies: 1,
        le_radius: 0.0,
    };

    let m = &f["motor"];
    let (designation, manufacturer) = (m["designation"].as_str().unwrap_or(""), m["manufacturer"].as_str().unwrap_or(""));
    let own;
    let motor = match m["file"].as_str() {
        // the fixture's own curve where the repository has it (a `pending/` fixture too: `qu8k` flies the thrust reduced from its flight's accelerometer record)
        Some(file) if own_motor_file(f).is_some() => {
            let mut one = MotorDb::default();
            let text = std::fs::read_to_string(dir().join(file)).map_err(|e| format!("{file}: {e}"))?;
            one.add_eng_str(&text).map_err(|e| format!("{file}: {e:?}"))?;
            own = one;
            own.motors.first().ok_or_else(|| format!("{file}: no motor"))?
        }
        // a `pending/` fixture flown from the local RASP file: the motor by designation
        _ if rasp.is_some() => {
            own = rasp_motor(rasp.expect("checked"), designation, f["notes"].as_str().unwrap_or(""))?;
            own.motors.first().ok_or_else(|| format!("no motor {designation} in the local RASP file"))?
        }
        Some(file) => return Err(format!("{file}: not in the repository")),
        None => find_motor(db, designation, manufacturer)?,
    };
    // the file's shape at the certified total impulse, as the app flies it (`Motor::flown_points`; the file as it is for a motor from a fixture's own file or the local RASP file)
    let points = motor.flown_points();
    let nozzle_diameter = num(f, "nozzle_diameter_in").filter(|&d| d > 0.0).map(|d| d * IN);
    let curve = ThrustCurve {
        points,
        propellant_mass: motor.propellant_mass,
        total_mass: motor.total_mass,
        length: motor.length,
        diameter: motor.diameter,
        nozzle_diameter,
    };
    let (launch_mass, cg) = (need(f, "launch_weight_lb", "fixture")? * LB, need(f, "cg_in", "fixture")? * IN);
    let dry = launch_mass - motor.total_mass;
    if dry <= 0.0 {
        return Err(format!("the launch weight {launch_mass:.2} kg is below the motor's {:.2} kg", motor.total_mass));
    }
    let dry_cg = (launch_mass * cg - motor.total_mass * (length - 0.5 * motor.length)) / dry;
    let reference_diameter = body.iter().map(|s| 2.0 * s.fore_radius.max(s.aft_radius)).fold(0.0, f64::max);
    let protuberances = f
        .get("rail_guide")
        .filter(|r| r.is_object())
        .map(|r| {
            let (height, diameter) = (num(r, "height").unwrap_or(0.0) * IN, num(r, "diameter").unwrap_or(0.0) * IN);
            [0.55, 0.85].map(|s| Protuberance::RailButton { station: s * length, height, diameter }).to_vec()
        })
        .unwrap_or_default();
    Ok(Vehicle {
        reference_diameter,
        body,
        fin_sets: vec![fin_set],
        tube_fins: Vec::new(),
        protuberances,
        stages: vec![StageMass {
            dry: MassProps { mass: dry, cg: dry_cg, i_long: 0.0, i_rot: 0.0 },
            fore_station: 0.0,
            aft_station: length,
            motor: Some(StageMotor {
                curve,
                mount_aft_station: length,
                ignition: Timing::LAUNCH,
                ejection_delay: None,
                tilt_lockout: None,
                lateral_r2: 0.0,
                cluster: Vec::new(),
            }),
            separation: Timing::BURNOUT,
        }],
        labels: Labels::default(),
    })
}

/// The path of the fixture's own motor file (`motor.file`, relative to the flights folder) when the repository has it.
pub fn own_motor_file(f: &Value) -> Option<PathBuf> {
    f["motor"]["file"].as_str().map(|file| dir().join(file)).filter(|p| p.is_file())
}
