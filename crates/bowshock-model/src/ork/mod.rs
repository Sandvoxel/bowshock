//! OpenRocket `.ork` designs: [`import`] reads a ZIP, gzip or bare XML file into a [`Rocket`] and [`export`] writes OpenRocket 1.9 XML in a ZIP.
//! What the document model cannot hold is reported in [`OrkImport::warnings`] / [`OrkExport::warnings`]; Niskanen (2013) defines the components.

mod builder;
mod cluster;
mod container;
mod export;
#[cfg(test)]
mod export_tests;
mod import;
#[cfg(test)]
mod tests;
mod xml;
mod zip;

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use roxmltree::Document;

use crate::config::{ConfigId, MotorRef};
use crate::internal::Deployment;
use crate::rocket::Rocket;
use crate::PartId;

use container::unpack;
pub use export::{export, ExportOptions, MotorInfo, OrkExport};
use xml::child;

/// Why a file could not be imported.
#[derive(Debug)]
pub enum OrkError {
    /// The file could not be read.
    Io(String),
    /// The ZIP or gzip container is damaged or unsupported.
    Archive(String),
    /// The XML is malformed.
    Xml(String),
    /// The XML is not an OpenRocket document, or has no `<rocket>`.
    NotOpenRocket,
}

impl fmt::Display for OrkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OrkError::Io(e) => write!(f, "cannot read the file: {e}"),
            OrkError::Archive(e) => write!(f, "damaged .ork archive: {e}"),
            OrkError::Xml(e) => write!(f, "malformed .ork XML: {e}"),
            OrkError::NotOpenRocket => f.write_str("not an OpenRocket design"),
        }
    }
}

impl std::error::Error for OrkError {}

/// OpenRocket's stored result summary of a simulation (the `<flightdata>` attributes), SI.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrkStored {
    /// Apogee above the launch site, m.
    pub max_altitude: Option<f64>,
    /// Peak speed, m/s.
    pub max_velocity: Option<f64>,
    /// Peak acceleration, m/s².
    pub max_acceleration: Option<f64>,
    /// Peak Mach number.
    pub max_mach: Option<f64>,
    /// Time to apogee, s.
    pub time_to_apogee: Option<f64>,
    /// Total flight time, s.
    pub flight_time: Option<f64>,
    /// Speed at ground hit, m/s.
    pub ground_hit_velocity: Option<f64>,
    /// Speed when leaving the launch rod, m/s.
    pub launch_rod_velocity: Option<f64>,
}

/// One stored OpenRocket simulation: its conditions in full.
#[derive(Clone, Debug, PartialEq)]
pub struct OrkSimulation {
    /// Name in OpenRocket.
    pub name: String,
    /// The model configuration it flies (`None` if the file's configuration id is unknown).
    pub config: Option<ConfigId>,
    /// Launch rod length, m.
    pub rod_length: f64,
    /// Rod tilt from vertical, rad.
    pub rod_angle: f64,
    /// Rod azimuth, rad (OpenRocket launches into the wind by default, as the app does).
    pub rod_direction: f64,
    /// Mean wind speed, m/s.
    pub wind_average: f64,
    /// Turbulence intensity (standard deviation as a fraction of the mean wind).
    pub wind_turbulence: f64,
    /// Launch site altitude above sea level, m.
    pub altitude: f64,
    /// Launch latitude, degrees.
    pub latitude: f64,
    /// Whether the atmosphere is the standard one (`isa`) rather than the extended one with a given temperature and pressure.
    pub isa: bool,
    /// Ground temperature, K (the ISA value at the site for the standard atmosphere).
    pub temperature: f64,
    /// Ground pressure, Pa (`None` for the standard atmosphere).
    pub pressure: Option<f64>,
    /// Integration time step, s.
    pub time_step: f64,
    /// OpenRocket's own result, if the file stored one.
    pub stored: Option<OrkStored>,
}

/// A thrust curve stored inside the `.ork` ZIP (`thrustcurves/<digest>.rse`, newer OpenRocket versions): the user-defined motors
/// of the design, in RockSim engine format (parse it with `bowshock_motors::parse_rse`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbeddedCurve {
    /// The file name without its extension: the digest OpenRocket identifies the motor by (a motor's `<digest>` element).
    pub digest: String,
    /// The file's text.
    pub rse: String,
}

/// The result of an import.
#[derive(Clone, Debug)]
pub struct OrkImport {
    /// The imported document. Its flights are the file's simulations (or the default flight if it has none).
    pub rocket: Rocket,
    /// Everything that could not be carried over exactly, one line each.
    pub warnings: Vec<String>,
    /// Every motor the configurations use, without duplicates.
    pub motors: Vec<MotorRef>,
    /// The stored simulations, in file order, parallel to the rocket's flights when the file has any.
    pub simulations: Vec<OrkSimulation>,
    /// OpenRocket configuration ids (`configid` attributes) in the order of the rocket's configurations.
    pub config_ids: Vec<String>,
    /// The digest (`<digest>`) of every motor in [`motors`](Self::motors) that has one, once per distinct reference and digest.
    /// OpenRocket names a motor by its digest: one digest can carry several names (the same curve as `J33N` and `I32N`).
    pub motor_digests: Vec<(MotorRef, String)>,
    /// The thrust curves stored in the file, in archive order. Empty for bare-XML and gzip files.
    pub embedded_curves: Vec<EmbeddedCurve>,
}

/// Imports the `.ork` file at `path`.
pub fn import_file(path: impl AsRef<Path>) -> Result<OrkImport, OrkError> {
    let bytes = std::fs::read(path.as_ref()).map_err(|e| OrkError::Io(e.to_string()))?;
    import(&bytes)
}

/// Imports an `.ork` held in memory: a ZIP archive with a `rocket.ork` entry, a gzip stream or bare XML.
pub fn import(bytes: &[u8]) -> Result<OrkImport, OrkError> {
    let mut warnings = Vec::new();
    let (xml, embedded_curves) = unpack(bytes, &mut warnings)?;
    let doc = Document::parse(&xml).map_err(|e| OrkError::Xml(e.to_string()))?;
    let root = doc.root_element();
    if root.tag_name().name() != "openrocket" {
        return Err(OrkError::NotOpenRocket);
    }
    let rocket_node = child(root, "rocket").ok_or(OrkError::NotOpenRocket)?;
    let mut ctx = Import::new(&mut warnings);
    ctx.rocket_node(rocket_node);
    ctx.simulations(child(root, "simulations"));
    let Import { b, config_ids, simulations, motors, motor_digests, .. } = ctx;
    let mut rocket = b.r;
    rocket.repair_flights();
    Ok(OrkImport { rocket, warnings, motors, simulations, config_ids, motor_digests, embedded_curves })
}

/// Where a component's children are placed: the axial part that holds them in the model, and the span of the OpenRocket parent.
#[derive(Clone, Copy, Debug)]
struct Parent {
    /// The axial part the model parts are attached to.
    axial: PartId,
    /// Station of that part's fore face.
    axial_station: f64,
    /// Station of the OpenRocket parent's top.
    top: f64,
    /// Length of the OpenRocket parent.
    len: f64,
    /// Inner diameter of the OpenRocket parent (what `auto` diameters follow).
    bore: f64,
    /// Whether the OpenRocket parent is itself an internal part (an inner tube or coupler) rather than an airframe part.
    internal: bool,
}

/// A motor in a mount for one OpenRocket configuration.
#[derive(Clone, Debug)]
struct MotorSpec {
    config: String,
    motor: MotorRef,
    /// The motor's `<digest>` (empty when the file has none).
    digest: String,
    /// Ejection delay (infinite: plugged).
    delay: f64,
}

/// An ignition event of a mount for one configuration (`config` empty: the mount's default).
#[derive(Clone, Debug)]
struct IgnitionSpec {
    config: String,
    event: String,
    delay: f64,
}

/// A motor mount found in the file.
#[derive(Clone, Debug)]
struct MountRec {
    part: PartId,
    /// OpenRocket stage index (from the top, 0) of the stage it is in.
    stage: usize,
    motors: Vec<MotorSpec>,
    ignition: Vec<IgnitionSpec>,
}

/// A recovery device with the deployment each configuration gives it.
#[derive(Clone, Debug)]
struct RecoveryRec {
    part: PartId,
    per_config: Vec<(String, Deployment)>,
}

/// Builds one stack (the rocket, or one pod's body) of model parts.
struct Builder<'w> {
    r: Rocket,
    w: &'w mut Vec<String>,
    mounts: Vec<MountRec>,
    recovery: Vec<RecoveryRec>,
    /// OpenRocket stage index of what is being added.
    stage: usize,
    /// Station of the next axial part's fore face.
    x: f64,
    /// Resolved `(fore, aft)` radii of the axial components, by XML node (see [`Builder::plan_radii`]).
    radii: HashMap<roxmltree::NodeId, (f64, f64)>,
    /// Materials already reported as approximated.
    reported: Vec<String>,
}

/// State of one import.
struct Import<'w> {
    b: Builder<'w>,
    /// OpenRocket configuration ids in file order.
    config_ids: Vec<String>,
    config_map: HashMap<String, ConfigId>,
    simulations: Vec<OrkSimulation>,
    motors: Vec<MotorRef>,
    motor_digests: Vec<(MotorRef, String)>,
    /// `(stage separation default, per-config)` of every OpenRocket stage, by stage index.
    separations: Vec<SeparationRec>,
}

#[derive(Clone, Debug, Default)]
struct SeparationRec {
    default: Option<(String, f64)>,
    per_config: Vec<(String, String, f64)>,
}
