//! Export to RASAero II (`.CDX1`): an XML document in inches whose element names and strings follow RASAero II 1.0.2.0 and its Users Manual (2019).
//! Parts RASAero II cannot hold are approximated or left out and listed in [`Export::warnings`].

mod airframe;
mod surface;
#[cfg(test)]
mod tests;
mod write;

use crate::geometry::PartKind;
use crate::rocket::Rocket;
use airframe::{booster, sustainer, Component};
use surface::surface;

/// Metres per inch.
const M: f64 = 0.0254;
/// Inches per metre.
const IN: f64 = 1.0 / M;
/// Metres per foot.
const FT: f64 = 0.3048;
/// Kilograms per pound.
const LB: f64 = 0.453_592_37;
/// Metres per second per mile per hour.
const MPH: f64 = 0.447_04;
/// Stations closer than this (m) are the same station.
const TOL: f64 = 1e-6;
/// Diameters closer than this (m) are equal.
const DIA_TOL: f64 = 1e-4;
/// RASAero II holds a sustainer and two boosters.
const MAX_STAGES: usize = 3;

/// What the export needs besides the airframe.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Nozzle exit diameter of each stage's motor (m), the top stage first; missing entries are 0 (RASAero II then flies power-on like
    /// power-off drag plus no exhaust credit). Only the power-on drag and its flights use them.
    pub nozzle_exit: Vec<f64>,
    /// The launch site of the file; `None` writes RASAero II's own default (sea level, 59 F, no wind, a vertical 12 ft rail).
    pub launch_site: Option<LaunchSite>,
    /// One flight for the file's simulation list; `None` leaves the list empty (the user chooses motors in RASAero II).
    pub simulation: Option<Simulation>,
}

/// Where RASAero II launches the rocket (the file holds feet, degrees F, degrees and mph); the barometric pressure is written 0 (not given).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaunchSite {
    /// Elevation above mean sea level, m.
    pub altitude: f64,
    /// Air temperature at the site, K.
    pub temperature: f64,
    /// Length of the launch rail, m.
    pub rod_length: f64,
    /// Launch angle from the vertical, rad.
    pub rod_angle: f64,
    /// Wind speed, m/s.
    pub wind_speed: f64,
}

/// One flight of a single-stage rocket in the file's `SimulationList` (pounds and inches in the file); its nozzle exit is the first of
/// [`Options::nozzle_exit`].
#[derive(Clone, Debug, PartialEq)]
pub struct Simulation {
    /// The motor as RASAero II's motor list names it: the name in its motor file, two spaces, the maker's code in brackets (`M2505  (CTI)`).
    /// RASAero II flies its own thrust curve of that name; a name it does not have leaves the flight without a motor.
    pub motor: String,
    /// Mass on the pad with the loaded motor, kg.
    pub launch_mass: f64,
    /// Centre of gravity on the pad, from the nose tip, m.
    pub cg: f64,
}

/// The file and what could not be carried over.
#[derive(Clone, Debug)]
pub struct Export {
    /// The `.CDX1` document (CRLF line ends, as RASAero II writes it).
    pub xml: String,
    /// One line per thing RASAero II cannot represent or that was approximated; empty when the export is exact.
    pub warnings: Vec<String>,
    /// The surface finish written (`Surface`) and its sand roughness (m), for running the same roughness in another program.
    pub surface: &'static str,
    /// Sand roughness of [`surface`](Self::surface), metres.
    pub roughness: f64,
}

/// The RASAero II document of `rocket`, or why there is none (no parts, or no nose cone first: RASAero II starts every rocket with one).
pub fn export(rocket: &Rocket, options: &Options) -> Result<Export, String> {
    let parts = rocket.parts();
    if parts.is_empty() {
        return Err("The rocket has no parts to export".to_string());
    }
    if !matches!(parts[0].kind, PartKind::NoseCone { .. }) {
        return Err("RASAero II starts every rocket with a nose cone; this one has none".to_string());
    }
    let mut warnings: Vec<String> = Vec::new();
    let stations = rocket.stations();
    let stages = rocket.stages();
    let stage_count = stages.len();
    let ranks = stage_count.min(MAX_STAGES);
    if stage_count > MAX_STAGES {
        warnings.push(format!(
            "RASAero II holds a sustainer and two boosters; the {} stage(s) aft of the third are left out, so the airframe is shorter by {:.1} in",
            stage_count - MAX_STAGES,
            (rocket.length() - stages[stage_count - MAX_STAGES - 1..].iter().map(|s| s.fore_station).fold(f64::INFINITY, f64::min)) * IN
        ));
    }
    // The parts of each stage, the top stage (rank 0, RASAero's sustainer) first.
    let mut by_rank: Vec<Vec<usize>> = vec![Vec::new(); stage_count];
    for (i, p) in parts.iter().enumerate() {
        let stage = rocket.stage_of(p.id).unwrap_or(1).clamp(1, stage_count);
        by_rank[stage_count - stage].push(i);
    }

    warn_unsupported(rocket, &mut warnings);

    let mut components: Vec<Component> = Vec::new();
    let mut cur = 0.0_f64;
    for (rank, idxs) in by_rank.iter().enumerate().take(ranks) {
        let last = rank + 1 == ranks;
        if rank == 0 {
            sustainer(rocket, &stations, idxs, last, &mut cur, &mut components, &mut warnings);
        } else {
            booster(rocket, &stations, idxs, last, &mut cur, &mut components, &mut warnings);
        }
    }

    let (finish, roughness) = surface(rocket, &mut warnings);
    let boosters = components.iter().filter(|c| matches!(c, Component::Booster { .. })).count();
    let simulation = options.simulation.as_ref().filter(|_| boosters == 0);
    if options.simulation.is_some() && simulation.is_none() {
        warnings.push("the flight is written for single-stage rockets only; this one has boosters, so the simulation list is empty".to_string());
    }
    let name = if rocket.name.is_empty() { "Bowshock rocket" } else { rocket.name.as_str() };
    let mut comments = format!("Exported from Bowshock: {name}.");
    if !warnings.is_empty() {
        comments.push_str("\nNot carried over:");
        for w in &warnings {
            comments.push_str("\n- ");
            comments.push_str(w);
        }
    }
    let xml = write::document(&components, finish, &comments, options, simulation, boosters);
    Ok(Export { xml, warnings, surface: finish, roughness })
}

/// Warnings for the parts, radial parts and motor mounts RASAero II has no equivalent for.
fn warn_unsupported(rocket: &Rocket, warnings: &mut Vec<String>) {
    for p in rocket.parts() {
        if p.cd_override.is_some() {
            warnings.push(format!("{}: a drag coefficient override has no RASAero II equivalent and is ignored", p.display_name()));
        }
        if p.open_aft {
            warnings.push(format!("{}: an open aft end has no RASAero II equivalent and is exported closed", p.display_name()));
        }
    }
    for r in rocket.radials() {
        if r.kind.is_pod() {
            warnings.push(format!(
                "{}: pods, strap-on boosters and tube fins have no RASAero II equivalent ({} copies left out)",
                r.name.clone().unwrap_or_else(|| "Pod set".to_string()),
                r.count
            ));
        } else if r.cd_override.is_some() {
            warnings.push(format!(
                "{}: a drag coefficient override has no RASAero II equivalent and is ignored",
                r.name.clone().unwrap_or_else(|| r.kind.name().to_string())
            ));
        }
    }
    for mount in rocket.motor_mounts() {
        if let Some(c) = mount.cluster {
            warnings.push(format!(
                "{}: a cluster of {} motors ({}) has no RASAero II equivalent (it flies one motor and one nozzle per stage), so the file's flight is not this rocket's",
                rocket.internal(mount.id).map_or_else(|| "motor mount".to_string(), |p| p.display_name()),
                c.count,
                c.label().to_lowercase()
            ));
        }
    }
}
