//! Evaluating `Aero` at the data points and summarising the errors.

use std::collections::BTreeMap;

use bowshock_sim::vehicle::Protuberance;
use bowshock_sim::{Aero, Atmosphere, Vehicle};

use super::registry::{Config, Quantity, Split};

/// Mach bands of the tables: subsonic below 0.8, transonic 0.8 to 1.2, supersonic 1.2 to 2.5, high 2.5 to 5, hypersonic from 5 (the nose
/// data of Sims go to Mach 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Band {
    Subsonic,
    Transonic,
    Supersonic,
    High,
    Hypersonic,
}

impl Band {
    pub const ALL: [Band; 5] = [Band::Subsonic, Band::Transonic, Band::Supersonic, Band::High, Band::Hypersonic];

    pub fn of(mach: f64) -> Band {
        match mach {
            m if m < 0.8 => Band::Subsonic,
            m if m < 1.2 => Band::Transonic,
            m if m < 2.5 => Band::Supersonic,
            m if m < 5.0 => Band::High,
            _ => Band::Hypersonic,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Band::Subsonic => "subsonic",
            Band::Transonic => "transonic",
            Band::Supersonic => "supersonic",
            Band::High => "high",
            Band::Hypersonic => "hypersonic",
        }
    }

    pub fn range(self) -> &'static str {
        match self {
            Band::Subsonic => "< 0.8",
            Band::Transonic => "0.8-1.2",
            Band::Supersonic => "1.2-2.5",
            Band::High => "2.5-5",
            Band::Hypersonic => ">= 5",
        }
    }
}

/// The headline quantities: `(name, the data quantities pooled in it)`. The two drag quantities are one headline because both are the zero-lift
/// axial force on the body cross-section, one with and one without the base-annulus force.
pub const HEADLINES: [(&str, &[Quantity]); 7] = [
    ("CNa", &[Quantity::Cna]),
    ("Xcp_cal", &[Quantity::XcpCal]),
    ("CD", &[Quantity::Cd0, Quantity::CaNoBase]),
    ("CD_nose", &[Quantity::CdNose]),
    ("CD_prot", &[Quantity::CdProt]),
    ("Cmq", &[Quantity::Cmq]),
    ("Clp", &[Quantity::Clp]),
];

/// One evaluated data point.
#[derive(Clone, Debug)]
pub struct Scored {
    pub config: String,
    pub split: Split,
    pub vehicle: String,
    pub quantity: Quantity,
    pub mach: f64,
    pub alpha_deg: f64,
    pub data: f64,
    pub model: f64,
    pub uncertainty: f64,
    pub reference_only: bool,
    pub notes: String,
}

impl Scored {
    pub fn error(&self) -> f64 {
        self.model - self.data
    }

    /// Error in units of the stated measurement uncertainty.
    pub fn z(&self) -> f64 {
        self.error() / self.uncertainty
    }

    pub fn band(&self) -> Band {
        Band::of(self.mach)
    }
}

/// Reynolds number per metre of sea-level standard air at `mach`.
pub fn sea_level_re(mach: f64) -> f64 {
    let air = Atmosphere::standard().at_msl(0.0);
    air.density * air.speed_of_sound * mach / air.viscosity
}

/// Builds every vehicle of the configuration once (`Aero::new`, the model as the app builds it) and evaluates its data points.
pub fn evaluate(config: &Config) -> Vec<Scored> {
    evaluate_with(config, &Aero::new)
}

/// [`evaluate`] with the aerodynamic model `make` builds for each vehicle (the calibration harness evaluates the physics-only and the calibrated model).
pub fn evaluate_with(config: &Config, make: &dyn Fn(&Vehicle) -> Aero) -> Vec<Scored> {
    evaluate_where(config, make, &|_| true)
}

/// [`evaluate_with`] for the points `keep` selects only.
pub fn evaluate_where(config: &Config, make: &dyn Fn(&Vehicle) -> Aero, keep: &dyn Fn(&super::registry::Point) -> bool) -> Vec<Scored> {
    let aeros: BTreeMap<&str, Aero> = config.vehicles.iter().map(|(n, v)| (n.as_str(), make(v))).collect();
    config
        .points
        .iter()
        .filter(|p| keep(p))
        .map(|p| {
            let aero = &aeros[p.vehicle.as_str()];
            let re = p.reynolds.unwrap_or_else(|| sea_level_re(p.mach));
            let alpha = p.alpha_deg.to_radians();
            let drag = || if alpha == 0.0 { aero.drag(p.mach, re, None) } else { aero.drag_at_alpha(p.mach, re, None, alpha) };
            let model = match p.quantity {
                Quantity::Cna => aero.stability(p.mach, re, alpha).cn_alpha,
                Quantity::XcpCal => aero.stability(p.mach, re, alpha).cp / aero.reference_diameter(),
                Quantity::Cd0 => drag().total,
                Quantity::CaNoBase => {
                    let d = drag();
                    d.total - d.base
                }
                Quantity::CdNose => drag().pressure,
                Quantity::CdProt => {
                    let vehicle = &config.vehicles[p.vehicle.as_str()];
                    let frontal: f64 = vehicle
                        .protuberances
                        .iter()
                        .map(|q| match *q {
                            Protuberance::RailButton { height, diameter, .. } => height * diameter,
                            Protuberance::LaunchLug { outer_diameter, .. } => std::f64::consts::FRAC_PI_4 * outer_diameter * outer_diameter,
                        })
                        .sum();
                    drag().protuberances * vehicle.reference_area() / frontal
                }
                Quantity::Cmq => {
                    let d = aero.reference_diameter();
                    -2.0 * aero.normal_force(p.mach, re, alpha).damping_sum(config.cg_cal[p.vehicle.as_str()] * d) / (d * d)
                }
                Quantity::Clp => {
                    let d = aero.reference_diameter();
                    2.0 * aero.roll(p.mach).damping / (std::f64::consts::FRAC_PI_4 * d * d * d * d)
                }
            };
            Scored {
                config: config.name.clone(),
                split: config.split,
                vehicle: p.vehicle.clone(),
                quantity: p.quantity,
                mach: p.mach,
                alpha_deg: p.alpha_deg,
                data: p.value,
                model,
                uncertainty: p.uncertainty,
                reference_only: p.reference_only,
                notes: p.notes.clone(),
            }
        })
        .collect()
}

/// Error statistics of a set of points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub n: usize,
    /// Mean and worst absolute error, in the unit of the quantity.
    pub mean_abs: f64,
    pub worst_abs: f64,
    /// Mean signed error (model minus data).
    pub bias: f64,
    /// Mean of `|error| / |data|`, percent.
    pub mean_rel_pct: f64,
    /// Fractions of the points within 1 and 2 stated standard uncertainties.
    pub within_1: f64,
    pub within_2: f64,
    /// Root mean square of the error normalised by the stated uncertainty.
    pub rms_z: f64,
}

pub fn summarise<'a>(points: impl IntoIterator<Item = &'a Scored>) -> Option<Summary> {
    let pts: Vec<&Scored> = points.into_iter().collect();
    if pts.is_empty() {
        return None;
    }
    let n = pts.len() as f64;
    let frac = |k: f64| pts.iter().filter(|p| p.z().abs() <= k).count() as f64 / n;
    Some(Summary {
        n: pts.len(),
        mean_abs: pts.iter().map(|p| p.error().abs()).sum::<f64>() / n,
        worst_abs: pts.iter().map(|p| p.error().abs()).fold(0.0, f64::max),
        bias: pts.iter().map(|p| p.error()).sum::<f64>() / n,
        mean_rel_pct: 100.0 * pts.iter().map(|p| p.error().abs() / p.data.abs().max(1e-12)).sum::<f64>() / n,
        within_1: frac(1.0),
        within_2: frac(2.0),
        rms_z: (pts.iter().map(|p| p.z() * p.z()).sum::<f64>() / n).sqrt(),
    })
}

/// The whole scorecard: every scored point and its summaries.
pub struct Scorecard {
    pub points: Vec<Scored>,
}

impl Scorecard {
    pub fn run(configs: &[Config]) -> Scorecard {
        Scorecard { points: super::par_map(configs, evaluate).into_iter().flatten().collect() }
    }

    /// The scorecard of the model `make` builds for each vehicle.
    pub fn run_with(configs: &[Config], make: &dyn Fn(&Vehicle) -> Aero) -> Scorecard {
        Scorecard { points: configs.iter().flat_map(|c| evaluate_with(c, make)).collect() }
    }

    /// The points that enter the statistics.
    pub fn scored(&self) -> impl Iterator<Item = &Scored> {
        self.points.iter().filter(|p| !p.reference_only)
    }

    /// Headline of `split`: RMS of the normalised error over every scored point of the headline's quantities.
    pub fn headline(&self, split: Split, quantities: &[Quantity]) -> Option<Summary> {
        summarise(self.scored().filter(|p| p.split == split && quantities.contains(&p.quantity)))
    }

    pub fn group(&self, split: Split, quantity: Quantity, band: Option<Band>) -> Option<Summary> {
        summarise(self.scored().filter(|p| p.split == split && p.quantity == quantity && band.is_none_or(|b| p.band() == b)))
    }

    pub fn config(&self, name: &str, quantity: Quantity) -> Option<Summary> {
        summarise(self.scored().filter(|p| p.config == name && p.quantity == quantity))
    }
}

/// What building one vehicle of a configuration gave, and what is implausible about it.
pub struct GeometryRow {
    pub config: String,
    pub vehicle: String,
    pub length_cal: f64,
    /// `(count, root chord cal, span cal)` of the first fin set.
    pub fins: Option<(u32, f64, f64)>,
    /// Centre of pressure (calibres from the nose) of the body without fins and of the whole vehicle at Mach 2, alpha 0.
    pub cp_body_cal: f64,
    pub cp_full_cal: f64,
    pub problems: Vec<String>,
}

/// Plausibility of every vehicle of `config`: contiguous body, plausible proportions, fins on the body, and a sane centre of pressure of the body alone (between the nose
/// tip and the base) with the fins moving it aft.
pub fn check_geometry(config: &Config) -> Vec<GeometryRow> {
    let mut rows = Vec::new();
    for (name, v) in &config.vehicles {
        let d = v.reference_diameter;
        let length = v.body.last().map_or(0.0, |s| s.aft_station());
        let mut problems = Vec::new();
        if !(d > 0.0 && length > 0.0) {
            problems.push("empty body".to_string());
        }
        for w in v.body.windows(2) {
            if (w[1].station - w[0].aft_station()).abs() > 1e-9 || (w[1].fore_radius - w[0].aft_radius).abs() > 1e-9 {
                problems.push(format!("body not contiguous at station {:.4} m", w[1].station));
            }
        }
        if v.body.iter().any(|s| s.length <= 0.0 || s.aft_radius < 0.0 || s.fore_radius < 0.0) {
            problems.push("a body segment has a non-positive length or a negative radius".to_string());
        }
        let length_cal = length / d;
        if !(0.4..=45.0).contains(&length_cal) {
            problems.push(format!("length {length_cal:.2} cal is implausible"));
        }
        for f in &v.fin_sets {
            if !(f.count >= 1 && f.count <= 8)
                || !(f.span > 0.0 && f.span < 4.0 * d)
                || !(f.root_chord > 0.0 && f.tip_chord >= 0.0)
                || !(f.thickness > 0.0 && f.thickness < f.span)
            {
                problems.push(format!("fin set implausible (count {}, span {:.2} cal, thickness {:.3} cal)", f.count, f.span / d, f.thickness / d));
            }
            if f.station < 0.0 || f.station + f.root_chord > length + 1e-9 {
                problems.push(format!("fin root chord ({:.3} to {:.3} m) is not on the body (length {length:.3} m)", f.station, f.station + f.root_chord));
            }
            if f.body_radius <= 0.0 || f.body_radius > 0.5 * d * (1.0 + 1e-9) {
                problems.push(format!("fin body radius {:.4} m against the reference radius {:.4} m", f.body_radius, 0.5 * d));
            }
        }
        let re = sea_level_re(2.0);
        let bare = Vehicle { fin_sets: Vec::new(), ..v.clone() };
        let cp_body = Aero::new(&bare).stability(2.0, re, 0.0);
        let cp_full = Aero::new(v).stability(2.0, re, 0.0);
        let (cp_body_cal, cp_full_cal) = (cp_body.cp / d, cp_full.cp / d);
        // With a boattail the body's lift is the nose's less the boattail's (negative) and nearly cancels: the body-alone centre of pressure is then a ratio of
        // small numbers (negative cal is arithmetic, not a defect), so only the sign of the net lift is checked.
        let boattail = v.body.iter().any(|s| s.aft_radius < s.fore_radius - 1e-12);
        if cp_body.cn_alpha.is_nan() || cp_body.cn_alpha <= 0.0 {
            problems.push(format!("body-only normal-force slope {:.3} /rad is not positive", cp_body.cn_alpha));
        } else if !boattail && !(cp_body.cp > 0.0 && cp_body.cp < length) {
            problems.push(format!("body-only centre of pressure {cp_body_cal:.2} cal is outside the body (0 to {length_cal:.2} cal)"));
        }
        if !v.fin_sets.is_empty() && !(cp_full_cal >= cp_body_cal - 1e-9 && cp_full.cp <= length * 1.05) {
            problems.push(format!(
                "fins put the centre of pressure at {cp_full_cal:.2} cal against {cp_body_cal:.2} cal without them (length {length_cal:.2} cal)"
            ));
        }
        rows.push(GeometryRow {
            config: config.name.clone(),
            vehicle: name.clone(),
            length_cal,
            fins: v.fin_sets.first().map(|f| (f.count, f.root_chord / d, f.span / d)),
            cp_body_cal,
            cp_full_cal,
            problems,
        });
    }
    rows
}
