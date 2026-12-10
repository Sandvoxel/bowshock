//! The data registry: one folder per configuration under `tests/data/validation/`, each with
//!
//! * `geometry.toml`: the vehicle(s) the data were measured on and the split (`training`, `holdout` or `sealed`);
//! * `data.csv`: `quantity,mach,alpha_deg,value,uncertainty,reynolds,notes`, one measured value per row;
//! * `source.md`: where the numbers come from, how they were read, what is uncertain, and the line `**Split:** training|holdout|sealed`.
//!
//! The schema is documented in `docs/validation.md` ("The registry").

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bowshock_sim::vehicle::{BodyKind, BodySegment, FinCrossSection, FinPlanform, FinSet, NoseShape, Protuberance, Vehicle};

/// The registry root.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/validation")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Split {
    Training,
    Holdout,
    /// Never part of a normal scorecard run (headline, groups, `docs/validation.md`, `baseline.json`, the calibration, the JSON): it is loaded only by
    /// [`load_sealed`] for `scorecard --sealed`, which evaluates it once (`sealed::run`). `--check-geometry` loads it too: geometry is not an error.
    Sealed,
}

impl Split {
    pub fn name(self) -> &'static str {
        match self {
            Split::Training => "training",
            Split::Holdout => "holdout",
            Split::Sealed => "sealed",
        }
    }

    pub fn parse(s: &str) -> Option<Split> {
        match s.trim().to_ascii_lowercase().as_str() {
            "training" => Some(Split::Training),
            "holdout" => Some(Split::Holdout),
            "sealed" => Some(Split::Sealed),
            _ => None,
        }
    }
}

/// What a data row measures and how the model's number for it is taken (see `stats::evaluate`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Quantity {
    /// Normal-force slope `C_N/alpha` at `alpha_deg` (secant, `C_N(0) = 0`), per radian, on the body cross-section.
    Cna,
    /// Centre of pressure at `alpha_deg`, calibres of the reference diameter from the nose tip.
    XcpCal,
    /// Zero-lift drag coefficient, base drag included (reference area: the body cross-section).
    Cd0,
    /// Zero-lift axial force with the base-annulus pressure force removed (model: `total - base`).
    CaNoBase,
    /// Pressure drag of a nose on its base area (model: `DragBreakdown::pressure` of a nose-only vehicle).
    CdNose,
    /// Drag of the vehicle's protuberances on their own frontal area and the free stream's dynamic pressure: `height x diameter` of a rail button, the disc of a launch lug's outer
    /// diameter (model: `DragBreakdown::protuberances` times the reference area over that frontal area).
    CdProt,
    /// Pitch-damping derivative `Cmq (+ Cm_alphadot)` per radian of `q d / 2V` about the moment point `cg_cal` of the geometry (model: the strip-theory damping of the
    /// lifting components, `-2 sum(CN_alpha_i (x_i - cg)^2) / d^2`).
    Cmq,
    /// Roll-damping derivative `Clp` per radian of `p d / 2V` (model: the fins' strip-theory roll damping, `2 damping / (A_ref d^2)`).
    Clp,
}

impl Quantity {
    pub const ALL: [Quantity; 8] =
        [Quantity::Cna, Quantity::XcpCal, Quantity::Cd0, Quantity::CaNoBase, Quantity::CdNose, Quantity::CdProt, Quantity::Cmq, Quantity::Clp];

    pub fn name(self) -> &'static str {
        match self {
            Quantity::Cna => "CNa",
            Quantity::XcpCal => "Xcp_cal",
            Quantity::Cd0 => "CD0",
            Quantity::CaNoBase => "CA_nobase",
            Quantity::CdNose => "CD_nose",
            Quantity::CdProt => "CD_prot",
            Quantity::Cmq => "Cmq",
            Quantity::Clp => "Clp",
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Quantity::Cna => "/rad",
            Quantity::XcpCal => "cal",
            Quantity::Cmq | Quantity::Clp => "/rad",
            _ => "",
        }
    }

    fn parse(s: &str) -> Option<Quantity> {
        Quantity::ALL.into_iter().find(|q| q.name() == s.trim())
    }
}

/// One measured value.
#[derive(Clone, Debug)]
pub struct Point {
    pub quantity: Quantity,
    pub mach: f64,
    pub alpha_deg: f64,
    pub value: f64,
    /// Stated measurement uncertainty (one sigma, same unit as `value`).
    pub uncertainty: f64,
    /// Reynolds number per metre of the experiment; `None` is sea-level standard air at the Mach number.
    pub reynolds: Option<f64>,
    pub notes: String,
    /// Name of the vehicle (`[variant.<name>]` of `geometry.toml`) this row was measured on; empty is the default vehicle.
    pub vehicle: String,
    /// Printed and in the JSON but left out of every statistic (theory, a sting-mounted tunnel, a pooled fit of mixed cants).
    pub reference_only: bool,
    pub line: usize,
}

/// One configuration of the registry.
pub struct Config {
    pub name: String,
    pub split: Split,
    pub description: String,
    pub vehicles: BTreeMap<String, Vehicle>,
    /// Moment reference point (calibres from the nose tip) of each vehicle, for `Cmq`.
    pub cg_cal: BTreeMap<String, f64>,
    pub points: Vec<Point>,
    /// Whether the default vehicle (or any variant) has fins.
    pub finned: bool,
    /// Largest Mach number of the scored data: `>= 1.2` counts for the supersonic coverage of the split, `< 1.2` subsonic/transonic.
    pub scored_mach: (f64, f64),
}

fn num(v: &toml::Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
}

fn field(t: &toml::Table, key: &str) -> Option<f64> {
    t.get(key).and_then(num)
}

fn required(t: &toml::Table, key: &str, what: &str) -> Result<f64, String> {
    field(t, key).ok_or_else(|| format!("{what}: missing number `{key}`"))
}

fn text<'a>(t: &'a toml::Table, key: &str) -> Option<&'a str> {
    t.get(key).and_then(toml::Value::as_str)
}

fn tables<'a>(t: &'a toml::Table, key: &str) -> Vec<&'a toml::Table> {
    t.get(key).and_then(toml::Value::as_array).map(|a| a.iter().filter_map(toml::Value::as_table).collect()).unwrap_or_default()
}

fn nose_shape(s: &str) -> Option<NoseShape> {
    Some(match s {
        "conical" => NoseShape::Conical,
        "tangent_ogive" => NoseShape::TangentOgive,
        "von_karman" => NoseShape::VonKarman,
        "elliptical" => NoseShape::Elliptical,
        "parabolic" => NoseShape::Parabolic,
        _ => return None,
    })
}

fn fin_section(t: &toml::Table) -> Result<FinCrossSection, String> {
    Ok(match text(t, "section").unwrap_or("double_wedge") {
        "square" => FinCrossSection::Square,
        "rounded" => FinCrossSection::Rounded,
        "airfoil" => FinCrossSection::Airfoil,
        "double_wedge" => FinCrossSection::DoubleWedge,
        "biconvex" => FinCrossSection::Biconvex,
        "le_wedge" => FinCrossSection::LeWedge(field(t, "wedge_fraction").unwrap_or(1.0)),
        "hexagonal" => FinCrossSection::Hexagonal(field(t, "hexagonal_fraction").unwrap_or(0.25)),
        other => return Err(format!("unknown fin section `{other}`")),
    })
}

/// Length unit in metres.
fn unit_m(t: &toml::Table) -> Result<f64, String> {
    Ok(match text(t, "units").unwrap_or("m") {
        "m" => 1.0,
        "cm" => 0.01,
        "mm" => 0.001,
        "in" => 0.0254,
        "cal" => required(t, "caliber_m", "units = \"cal\"")?,
        other => return Err(format!("unknown units `{other}` (m, cm, mm, in, cal)")),
    })
}

/// Builds one vehicle from the `body`, `fins` and `protuberances` arrays of `t` (lengths in `u` metres per unit).
fn vehicle(t: &toml::Table, u: f64, reference: Option<f64>) -> Result<Vehicle, String> {
    let mut body: Vec<BodySegment> = Vec::new();
    for (i, b) in tables(t, "body").into_iter().enumerate() {
        let what = format!("body[{i}]");
        let kind = text(b, "kind").ok_or_else(|| format!("{what}: missing `kind`"))?;
        let station = body.last().map_or(0.0, BodySegment::aft_station);
        let fore_default = body.last().map_or(0.0, |s| s.aft_radius);
        let aft_radius = 0.5 * required(b, "diameter", &what)? * u;
        let fore_radius = match field(b, "fore_diameter") {
            Some(d) => 0.5 * d * u,
            None if kind == "nose" => 0.0,
            None => fore_default,
        };
        let length = if let Some(l) = field(b, "length") {
            l * u
        } else if let Some(f) = field(b, "fineness") {
            f * 2.0 * aft_radius
        } else if let Some(a) = field(b, "half_angle_deg") {
            (aft_radius - fore_radius) / a.to_radians().tan()
        } else {
            return Err(format!("{what}: needs `length`, `fineness` or `half_angle_deg`"));
        };
        let kind = match kind {
            "nose" => {
                let shape = text(b, "shape").ok_or_else(|| format!("{what}: a nose needs `shape`"))?;
                BodyKind::Nose(nose_shape(shape).ok_or_else(|| format!("{what}: unknown nose shape `{shape}`"))?)
            }
            "tube" => BodyKind::Tube,
            "transition" => BodyKind::Transition,
            other => return Err(format!("{what}: unknown kind `{other}`")),
        };
        body.push(BodySegment {
            station,
            length,
            fore_radius,
            aft_radius,
            kind,
            tip_radius: field(b, "tip_radius").unwrap_or(0.0) * u,
            roughness: field(b, "roughness_um").unwrap_or(0.0) * 1e-6,
            aft_bore_radius: field(b, "bore_diameter").map_or(0.0, |d| 0.5 * d * u),
        });
    }
    if body.is_empty() {
        return Err("no `[[body]]`".into());
    }
    let length = body.last().map_or(0.0, BodySegment::aft_station);
    let max_diameter = 2.0 * body.iter().map(|s| s.fore_radius.max(s.aft_radius)).fold(0.0, f64::max);
    let reference_diameter = reference.unwrap_or(max_diameter);

    let mut fin_sets = Vec::new();
    for (i, f) in tables(t, "fins").into_iter().enumerate() {
        let what = format!("fins[{i}]");
        let root = required(f, "root_chord", &what)? * u;
        let station = match (field(f, "station"), field(f, "le_to_base")) {
            (Some(s), None) => s * u,
            (None, Some(b)) => length - b * u,
            _ => return Err(format!("{what}: give exactly one of `station` and `le_to_base`")),
        };
        let radius_here = |x: f64| {
            let s = body.iter().find(|s| x <= s.aft_station() + 1e-12).or(body.last()).expect("non-empty");
            s.radius_at((x - s.station).clamp(0.0, s.length))
        };
        fin_sets.push(FinSet {
            count: required(f, "count", &what)? as u32,
            station,
            body_radius: field(f, "body_diameter").map_or_else(|| radius_here(station), |d| 0.5 * d * u),
            root_chord: root,
            tip_chord: required(f, "tip_chord", &what)? * u,
            span: required(f, "span", &what)? * u,
            sweep: required(f, "sweep", &what)? * u,
            thickness: required(f, "thickness", &what)? * u,
            cross_section: fin_section(f).map_err(|e| format!("{what}: {e}"))?,
            cant: field(f, "cant_deg").unwrap_or(0.0).to_radians(),
            roughness: field(f, "roughness_um").unwrap_or(0.0) * 1e-6,
            planform: match text(f, "planform").unwrap_or("trapezoidal") {
                "trapezoidal" => FinPlanform::Trapezoidal,
                "elliptical" => FinPlanform::Elliptical,
                other => return Err(format!("{what}: unknown planform `{other}`")),
            },
            angles: f.get("angles_deg").and_then(toml::Value::as_array).map_or_else(Vec::new, |a| a.iter().filter_map(num).map(f64::to_radians).collect()),
            parent: 0,
            bodies: 1,
            mid_chord_cos: None,
            root_extent: None,
        });
    }

    let mut protuberances = Vec::new();
    for (i, p) in tables(t, "protuberances").into_iter().enumerate() {
        let what = format!("protuberances[{i}]");
        let station = required(p, "station", &what)? * u;
        protuberances.push(match text(p, "kind") {
            Some("launch_lug") => Protuberance::LaunchLug {
                station,
                length: required(p, "length", &what)? * u,
                outer_diameter: required(p, "outer_diameter", &what)? * u,
                inner_diameter: required(p, "inner_diameter", &what)? * u,
            },
            Some("rail_button") => {
                Protuberance::RailButton { station, height: required(p, "height", &what)? * u, diameter: required(p, "diameter", &what)? * u }
            }
            other => return Err(format!("{what}: unknown kind {other:?} (launch_lug, rail_button)")),
        });
    }

    Ok(Vehicle { reference_diameter, body, tube_fins: vec![], fin_sets, protuberances, stages: vec![], labels: Default::default() })
}

/// The value of a `key=value` tag of a notes cell (tags are separated by `;`, everything else is free text).
pub fn tag<'a>(notes: &'a str, key: &str) -> Option<&'a str> {
    notes.split(';').filter_map(|t| t.trim().split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim())
}

fn parse_points(csv: &str, what: &str) -> Result<Vec<Point>, String> {
    let mut points = Vec::new();
    let mut header = false;
    for (n, line) in csv.lines().enumerate() {
        let (n, line) = (n + 1, line.trim());
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !header {
            if !line.starts_with("quantity,mach,alpha_deg,value,uncertainty,reynolds,notes") {
                return Err(format!("{what}:{n}: header must be quantity,mach,alpha_deg,value,uncertainty,reynolds,notes"));
            }
            header = true;
            continue;
        }
        let cells: Vec<&str> = line.splitn(7, ',').collect();
        if cells.len() < 6 {
            return Err(format!("{what}:{n}: expected 7 columns"));
        }
        let float = |i: usize, name: &str| cells[i].trim().parse::<f64>().map_err(|_| format!("{what}:{n}: bad {name} `{}`", cells[i]));
        let quantity = Quantity::parse(cells[0]).ok_or_else(|| format!("{what}:{n}: unknown quantity `{}`", cells[0]))?;
        let notes = cells.get(6).copied().unwrap_or("").trim().trim_matches('"').to_string();
        let uncertainty = float(4, "uncertainty")?;
        if !uncertainty.is_finite() || uncertainty <= 0.0 {
            return Err(format!("{what}:{n}: uncertainty must be positive"));
        }
        points.push(Point {
            quantity,
            mach: float(1, "mach")?,
            alpha_deg: float(2, "alpha_deg")?,
            value: float(3, "value")?,
            uncertainty,
            reynolds: match cells[5].trim() {
                "" => None,
                s => Some(s.parse::<f64>().map_err(|_| format!("{what}:{n}: bad reynolds `{s}`"))?),
            },
            vehicle: tag(&notes, "vehicle").unwrap_or("").to_string(),
            reference_only: tag(&notes, "use") == Some("reference"),
            notes,
            line: n,
        });
    }
    Ok(points)
}

/// Loads one configuration folder.
pub fn load_config(dir: &Path) -> Result<Config, String> {
    let name = dir.file_name().and_then(|s| s.to_str()).unwrap_or("?").to_string();
    let read = |file: &str| std::fs::read_to_string(dir.join(file)).map_err(|e| format!("{name}/{file}: {e}"));
    let geometry: toml::Table = read("geometry.toml")?.parse().map_err(|e| format!("{name}/geometry.toml: {e}"))?;
    let u = unit_m(&geometry).map_err(|e| format!("{name}/geometry.toml: {e}"))?;
    let reference = field(&geometry, "reference_diameter").map(|d| d * u);
    let split = text(&geometry, "split")
        .and_then(Split::parse)
        .ok_or_else(|| format!("{name}/geometry.toml: `split` must be \"training\", \"holdout\" or \"sealed\""))?;
    let source = read("source.md")?;
    let declared = source
        .lines()
        .find_map(|l| l.trim().strip_prefix("**Split:**"))
        .and_then(Split::parse)
        .ok_or_else(|| format!("{name}/source.md: no `**Split:** training|holdout|sealed` line"))?;
    if declared != split {
        return Err(format!("{name}: source.md says {} but geometry.toml says {}", declared.name(), split.name()));
    }

    let mut vehicles = BTreeMap::new();
    let mut cg_cal = BTreeMap::new();
    if geometry.contains_key("body") {
        vehicles.insert(String::new(), vehicle(&geometry, u, reference).map_err(|e| format!("{name}/geometry.toml: {e}"))?);
    }
    if let Some(cg) = field(&geometry, "cg_cal") {
        cg_cal.insert(String::new(), cg);
    }
    if let Some(variants) = geometry.get("variant").and_then(toml::Value::as_table) {
        for (vname, v) in variants {
            let v = v.as_table().ok_or_else(|| format!("{name}/geometry.toml: variant.{vname} is not a table"))?;
            vehicles.insert(vname.clone(), vehicle(v, u, reference).map_err(|e| format!("{name}/geometry.toml: variant.{vname}: {e}"))?);
            if let Some(cg) = field(v, "cg_cal").or_else(|| field(&geometry, "cg_cal")) {
                cg_cal.insert(vname.clone(), cg);
            }
        }
    }
    let points = parse_points(&read("data.csv")?, &format!("{name}/data.csv"))?;
    for p in &points {
        if !vehicles.contains_key(&p.vehicle) {
            return Err(format!("{name}/data.csv:{}: no vehicle `{}` in geometry.toml", p.line, p.vehicle));
        }
        if p.quantity == Quantity::Cmq && !cg_cal.contains_key(&p.vehicle) {
            return Err(format!("{name}/data.csv:{}: a Cmq row needs `cg_cal` (moment point, calibres from the nose) in geometry.toml", p.line));
        }
    }
    let scored: Vec<f64> = points.iter().filter(|p| !p.reference_only).map(|p| p.mach).collect();
    let scored_mach = (scored.iter().copied().fold(f64::INFINITY, f64::min), scored.iter().copied().fold(0.0, f64::max));
    let finned = vehicles.values().any(|v| !v.fin_sets.is_empty());
    Ok(Config { description: text(&geometry, "description").unwrap_or("").to_string(), name, split, vehicles, cg_cal, points, finned, scored_mach })
}

/// The configuration folders of `root` in name order. A folder without `geometry.toml` (the flights registry, notes) is skipped.
fn config_dirs(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root)
        .map_err(|e| format!("{}: {e}", root.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.join("geometry.toml").exists())
        .collect();
    dirs.sort();
    Ok(dirs)
}

/// Whether the folder's `geometry.toml` declares `split = "sealed"`, read without building the configuration (the calibration hashes skip such folders).
pub fn is_sealed(dir: &Path) -> bool {
    let Ok(source) = std::fs::read_to_string(dir.join("geometry.toml")) else { return false };
    let Ok(table) = source.parse::<toml::Table>() else { return false };
    text(&table, "split").and_then(Split::parse) == Some(Split::Sealed)
}

/// Every configuration of `root` that is not sealed: what every normal scorecard output is built from.
pub fn load_all_in(root: &Path) -> Result<Vec<Config>, String> {
    Ok(load_each(root)?.into_iter().filter(|c| c.split != Split::Sealed).collect())
}

/// The sealed configurations of `root` only (`scorecard --sealed`).
pub fn load_sealed_in(root: &Path) -> Result<Vec<Config>, String> {
    Ok(load_each(root)?.into_iter().filter(|c| c.split == Split::Sealed).collect())
}

fn load_each(root: &Path) -> Result<Vec<Config>, String> {
    config_dirs(root)?.iter().map(|d| load_config(d)).collect()
}

/// Every training and holdout configuration of the registry, in name order. Sealed configurations are NOT returned (see [`Split::Sealed`]).
pub fn load_all() -> Result<Vec<Config>, String> {
    load_all_in(&root())
}

/// The sealed configurations of the registry, in name order.
pub fn load_sealed() -> Result<Vec<Config>, String> {
    load_sealed_in(&root())
}
