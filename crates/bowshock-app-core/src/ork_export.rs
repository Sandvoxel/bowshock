//! File > Export OpenRocket (`.ork`): the document written for OpenRocket, with each motor's case size from the motor database.

use bowshock_model::ork::{self, ExportOptions, MotorInfo, OrkExport};
use bowshock_model::Rocket;
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::find_motor;

/// `rocket` as an `.ork` file (see [`bowshock_model::ork::export`]); `db` gives the motors' diameter and length, which OpenRocket matches a motor by.
pub fn export(rocket: &Rocket, db: &MotorDb) -> OrkExport {
    let info = |m: &bowshock_model::MotorRef| find_motor(db, m).map(|m| MotorInfo { diameter: m.diameter, length: m.length, digest: None });
    ork::export(rocket, &ExportOptions { motor_info: Some(&info), creator: format!("Bowshock {}", env!("CARGO_PKG_VERSION")), ..ExportOptions::default() })
}

/// The status line after an export: the file's name, then how many things OpenRocket could not hold and the first of them.
pub fn notice(path: &std::path::Path, warnings: &[String]) -> String {
    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    match warnings.first() {
        None => format!("Wrote {name}"),
        Some(first) => format!("Wrote {name}; {} not carried over to OpenRocket: {first}", warnings.len()),
    }
}
