//! Layers 2 and 3 of Bowshock's own algorithm: the calibration of named published terms and the model-form uncertainty that is left.
//!
//! * **Layer 2.** A few multiplicative factors on the terms [`Aero`](super::Aero) is built from (skin friction, base drag, fin drag,
//!   body and fin normal force) and additive shifts of the centre of pressure, each blended over Mach bands by a C2 partition of unity
//!   ([`band_weights`]), fitted to the measured configurations of `tests/data/validation/` by the harness (`scorecard --calibrate`,
//!   method and evidence in `docs/aero-calibration.md`). The fit writes `data/aero-calibration.json`, which this module embeds. A
//!   factor the data do not support keeps the value 0 (no correction): when none does, [`Calibration::shipped`] is the physics-only
//!   model and `enabled_by_default` is false.
//! * **Layer 3.** The residual error of the physics for a configuration the fit has not seen: a per-quantity, per-band scale `tau`
//!   (zero-lift drag and normal-force slope in log space, centre of pressure in calibres), estimated from leave-one-configuration-out
//!   residuals, the length scales of the Gibbs kernel that makes it a smooth function of Mach, and the inflation outside the
//!   validated domain ([`Calibration::inflation`]). `AeroUncertainty` draws from it.
//!
//! Terms, priors and bounds are the single list [`FACTORS`]; the JSON stores the fitted values in that order and the loader refuses a
//! file whose list differs.

use super::nose::smootherstep;
use crate::vehicle::{BodyKind, Vehicle};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

/// Number of Mach bands: below 0.6, 0.6-0.9, 0.9-1.3 (transonic), 1.3-2.5, 2.5-4 and above 4 (no free factor, uncertainty only).
pub const BANDS: usize = 6;
/// Band centres. Between two centres the weights cross over by a smootherstep; below the first and above the last the band keeps weight 1.
pub const BAND_CENTRES: [f64; BANDS] = [0.45, 0.75, 1.1, 1.9, 3.25, 5.0];
/// Band names for the tables.
pub const BAND_NAMES: [&str; BANDS] = ["M < 0.6", "0.6-0.9", "0.9-1.3", "1.3-2.5", "2.5-4", "> 4"];

/// The weight of each band at `mach`: non-negative, sums to 1 and is C2 in `mach` (cubic-spline-like hats built from smootherstep, so a
/// factor never steps and Monte Carlo draws of it cannot either).
pub fn band_weights(mach: f64) -> [f64; BANDS] {
    let mut w = [0.0; BANDS];
    let c = &BAND_CENTRES;
    if mach <= c[0] {
        w[0] = 1.0;
    } else if mach >= c[BANDS - 1] {
        w[BANDS - 1] = 1.0;
    } else {
        let k = (0..BANDS - 1).find(|&k| mach < c[k + 1]).unwrap_or(BANDS - 2);
        let up = smootherstep(c[k], c[k + 1], mach);
        w[k] = (1.0 - up).max(0.0);
        w[k + 1] = up.clamp(0.0, 1.0);
    }
    w
}

/// The published term a factor scales.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Term {
    /// Body skin friction (the `friction` category of the drag breakdown).
    Friction,
    /// Base drag (the `base` category, power-on base included).
    Base,
    /// Fins: skin friction, leading and trailing edges and wave drag (the `fins` category).
    FinDrag,
    /// Normal-force slope of the bodies (nose, shoulders, cylinder, crossflow lift).
    BodyCna,
    /// Normal-force slope of the fin sets.
    FinCna,
    /// Centre of pressure of the bodies, calibres of the reference diameter.
    BodyCp,
    /// Centre of pressure of the fin sets, fraction of the mean aerodynamic chord.
    FinCp,
}

impl Term {
    /// The quantity the term feeds: `0` zero-lift drag, `1` normal-force slope, `2` centre of pressure.
    pub fn quantity(self) -> usize {
        match self {
            Term::Friction | Term::Base | Term::FinDrag => 0,
            Term::BodyCna | Term::FinCna => 1,
            Term::BodyCp | Term::FinCp => 2,
        }
    }
}

/// One calibration factor: a named published term over a set of Mach bands, with its prior and physical bound.
#[derive(Clone, Copy, Debug)]
pub struct FactorDef {
    pub name: &'static str,
    pub term: Term,
    /// Bands (indices into [`BAND_CENTRES`]) the factor acts in; its weight at a Mach number is the sum of those bands' weights.
    pub bands: &'static [usize],
    /// Prior standard deviation of the factor (centred on "no correction"): relative for the multiplicative terms, calibres for
    /// `BodyCp`, fraction of the mean aerodynamic chord for `FinCp`.
    pub prior_sd: f64,
    /// Physical bound: the spread among the published methods for that term.
    pub bound: f64,
}

/// Every factor the model can carry, in the order of the JSON. Priors and bounds follow `docs/aero-calibration.md` (the design's
/// section 5.2; the split of one design factor into bands and the factors marked "own" there are the only additions).
pub const FACTORS: [FactorDef; 14] = [
    FactorDef { name: "kf", term: Term::Friction, bands: &[0, 1, 2, 3, 4], prior_sd: 0.08, bound: 0.25 },
    FactorDef { name: "kb_sub", term: Term::Base, bands: &[0, 1], prior_sd: 0.15, bound: 0.40 },
    FactorDef { name: "kb_trans", term: Term::Base, bands: &[2], prior_sd: 0.25, bound: 0.50 },
    FactorDef { name: "kb_sup", term: Term::Base, bands: &[3, 4], prior_sd: 0.15, bound: 0.40 },
    FactorDef { name: "kw_sub", term: Term::FinDrag, bands: &[0, 1], prior_sd: 0.10, bound: 0.30 },
    FactorDef { name: "kw_trans", term: Term::FinDrag, bands: &[2], prior_sd: 0.20, bound: 0.50 },
    FactorDef { name: "kw_sup", term: Term::FinDrag, bands: &[3, 4], prior_sd: 0.10, bound: 0.30 },
    FactorDef { name: "knb", term: Term::BodyCna, bands: &[0, 1, 2, 3, 4], prior_sd: 0.10, bound: 0.25 },
    FactorDef { name: "knf_sub", term: Term::FinCna, bands: &[0, 1], prior_sd: 0.07, bound: 0.20 },
    FactorDef { name: "knf_trans", term: Term::FinCna, bands: &[2], prior_sd: 0.10, bound: 0.30 },
    FactorDef { name: "knf_sup", term: Term::FinCna, bands: &[3, 4], prior_sd: 0.07, bound: 0.20 },
    FactorDef { name: "dcpn", term: Term::BodyCp, bands: &[0, 1, 2, 3, 4], prior_sd: 0.10, bound: 0.30 },
    FactorDef { name: "dcpf_sub", term: Term::FinCp, bands: &[0, 1, 2], prior_sd: 0.03, bound: 0.08 },
    FactorDef { name: "dcpf_sup", term: Term::FinCp, bands: &[3, 4], prior_sd: 0.03, bound: 0.08 },
];

impl FactorDef {
    /// The factor's weight at `w` (the band weights of a Mach number).
    pub fn weight(&self, w: &[f64; BANDS]) -> f64 {
        self.bands.iter().map(|&b| w[b]).sum()
    }
}

/// The multiplier of a term at a Mach number: `1 + sum_f weight_f theta_f` over the factors of the term.
fn term_sum(theta: &[f64], term: Term, w: &[f64; BANDS]) -> f64 {
    FACTORS.iter().zip(theta).filter(|(f, _)| f.term == term).map(|(f, t)| f.weight(w) * t).sum()
}

/// The factor values an [`Aero`](super::Aero) applies, in the order of [`FACTORS`].
#[derive(Clone, Debug, PartialEq)]
pub struct Factors {
    theta: [f64; FACTORS.len()],
}

/// The drag multipliers of one Mach number.
#[derive(Clone, Copy, Debug)]
pub(super) struct DragFactors {
    pub friction: f64,
    pub base: f64,
    pub fins: f64,
}

/// The normal-force multipliers and centre-of-pressure shifts of one Mach number.
#[derive(Clone, Copy, Debug)]
pub(super) struct LiftFactors {
    pub body_cna: f64,
    pub fin_cna: f64,
    /// Shift of the body components' centre of pressure, calibres.
    pub body_cp: f64,
    /// Shift of the fin sets' centre of pressure, fractions of the mean aerodynamic chord.
    pub fin_cp: f64,
}

impl Factors {
    /// Factors with these values (in the order of [`FACTORS`]); `None` when the slice has another length.
    pub fn new(theta: &[f64]) -> Option<Factors> {
        Some(Factors { theta: theta.try_into().ok()? })
    }

    /// No correction.
    pub fn zero() -> Factors {
        Factors { theta: [0.0; FACTORS.len()] }
    }

    /// The values, in the order of [`FACTORS`].
    pub fn values(&self) -> &[f64] {
        &self.theta
    }

    /// Whether every factor is 0 (the physics-only model).
    pub fn is_zero(&self) -> bool {
        self.theta.iter().all(|t| *t == 0.0)
    }

    pub(super) fn drag(&self, mach: f64) -> DragFactors {
        let w = band_weights(mach);
        DragFactors {
            friction: 1.0 + term_sum(&self.theta, Term::Friction, &w),
            base: 1.0 + term_sum(&self.theta, Term::Base, &w),
            fins: 1.0 + term_sum(&self.theta, Term::FinDrag, &w),
        }
    }

    pub(super) fn lift(&self, mach: f64) -> LiftFactors {
        let w = band_weights(mach);
        LiftFactors {
            body_cna: 1.0 + term_sum(&self.theta, Term::BodyCna, &w),
            fin_cna: 1.0 + term_sum(&self.theta, Term::FinCna, &w),
            body_cp: term_sum(&self.theta, Term::BodyCp, &w),
            fin_cp: term_sum(&self.theta, Term::FinCp, &w),
        }
    }
}

/// How a factor fared in the fit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FactorFit {
    pub name: String,
    pub term: Term,
    pub bands: Vec<usize>,
    pub prior_sd: f64,
    pub bound: f64,
    /// `"accepted"`, `"rejected"` or `"prior-only"` (the data do not identify it): only an accepted factor is applied.
    pub status: String,
    /// Why, in one line.
    pub reason: String,
    /// Posterior mean (0 unless accepted) and standard deviation (the prior's when not fitted).
    pub mean: f64,
    pub sd: f64,
    /// Training configurations that inform the factor.
    pub n_configs: usize,
}

/// The configurations of the fit, by split.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SplitNames {
    pub training: Vec<String>,
    pub holdout: Vec<String>,
}

/// Gibbs kernel length scales of the Mach-dependent model-form error (Rasmussen and Williams 2006, section 4.2.3).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gibbs {
    /// Length scale (in Mach) inside `transonic`, and outside it.
    pub ell_transonic: f64,
    pub ell_other: f64,
    /// The Mach range of the transonic length scale; the length scale blends over a smootherstep of this width at each end.
    pub transonic: [f64; 2],
}

impl Gibbs {
    /// The design's length scales: 0.25 in Mach 0.9-1.3, where the error changes fast, and 0.8 elsewhere.
    pub const DESIGN: Gibbs = Gibbs { ell_transonic: 0.25, ell_other: 0.8, transonic: [0.9, 1.3] };

    /// The length scale at `mach`: `ell_transonic` inside `transonic`, blended to `ell_other` over 0.1 of Mach at each end (smootherstep).
    pub fn length_scale(&self, mach: f64) -> f64 {
        let (lo, hi) = (self.transonic[0], self.transonic[1]);
        let inside = smootherstep(lo - 0.1, lo, mach) * (1.0 - smootherstep(hi, hi + 0.1, mach));
        self.ell_other + (self.ell_transonic - self.ell_other) * inside
    }

    /// The kernel `sqrt(2 l l' / (l^2 + l'^2)) exp(-(x - x')^2 / (l^2 + l'^2))` of the Mach numbers `a` and `b` (Rasmussen and Williams 2006, eq. 4.32).
    pub fn kernel(&self, a: f64, b: f64) -> f64 {
        let (la, lb) = (self.length_scale(a), self.length_scale(b));
        let s = la * la + lb * lb;
        (2.0 * la * lb / s).sqrt() * (-(a - b) * (a - b) / s).exp()
    }
}

/// The literature prior of `tau` (design section 5.5) for `cd0`, `cna`, `cp`, per band: the half-normal scale where the data cannot estimate it.
pub const TAU_PRIOR: [[f64; BANDS]; 3] = [[0.10, 0.10, 0.25, 0.12, 0.12, 0.20], [0.08, 0.08, 0.15, 0.10, 0.10, 0.15], [0.25, 0.25, 0.50, 0.35, 0.35, 0.60]];

/// The model-form error of one quantity: `tau` per band (log scale for drag and normal force, calibres for the centre of pressure).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuantityUncertainty {
    /// `"log"` or `"cal"`.
    pub unit: String,
    /// The scale of each band as used (estimated from the training residuals, or the literature prior, then inflated by `jackknife`).
    pub tau: [f64; BANDS],
    /// The literature prior of the design, per band.
    pub tau_prior: [f64; BANDS],
    /// Where each band's `tau` came from: `"loco"` or `"prior"`.
    pub tau_source: Vec<String>,
    /// The share of the error variance that is one value for the whole configuration (the random effect); the rest follows the Gibbs kernel.
    pub shared_fraction: f64,
    /// Jackknife+ style inflation of the interval scale, from the training residuals (1 when the empirical coverage holds).
    pub jackknife: f64,
}

/// Distance to the training set: the rule that widens `tau` outside the validated domain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Inflation {
    /// `tau -> tau (1 + gain min(d, cap))`.
    pub gain: f64,
    pub cap: f64,
    /// Multiplier of `tau` for a component with no validation data at all (tube fins, pods, strap-ons, boattail with fins, canards).
    pub unvalidated: f64,
    /// Feature names; mean and standard deviation of each over the training rows; the rows themselves.
    pub features: Vec<String>,
    pub sd: Vec<f64>,
    pub training: Vec<Vec<f64>>,
}

/// The model-form uncertainty layer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Uncertainty {
    pub gibbs: Gibbs,
    /// Keys `cd0`, `cna`, `cp`.
    pub quantities: BTreeMap<String, QuantityUncertainty>,
    /// Correlation of the configuration effects, in the order `cd0`, `cna`, `cp`.
    pub correlation: [[f64; 3]; 3],
    pub inflation: Inflation,
}

/// The calibration file `data/aero-calibration.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Calibration {
    pub schema: u32,
    /// Revision of the model the fit was made against and what it was.
    pub description: String,
    /// Whether `Aero::new` applies the factors without being asked.
    pub enabled_by_default: bool,
    pub split: SplitNames,
    /// SHA-256 of every `data.csv` and `geometry.toml` of the registry, by `folder/file`.
    pub data_hashes: BTreeMap<String, String>,
    /// Band centres and names.
    pub bands: Vec<(String, f64)>,
    pub factors: Vec<FactorFit>,
    /// Posterior covariance of the factors (in the order of `factors`; the prior variance on the diagonal for a factor not fitted).
    pub covariance: Vec<Vec<f64>>,
    pub uncertainty: Uncertainty,
    /// The numbers the decision rests on (leave-one-configuration-out scores, holdout, coverage): informational.
    pub evidence: Value,
}

/// The file, embedded.
const SHIPPED: &str = include_str!("../../data/aero-calibration.json");

static CALIBRATION: LazyLock<Calibration> = LazyLock::new(|| Calibration::from_json(SHIPPED).expect("data/aero-calibration.json"));

static DEFAULT_FACTORS: LazyLock<Applied> = LazyLock::new(|| {
    let c = Calibration::shipped();
    (c.enabled_by_default && !c.factors_in_use().is_zero()).then(|| Arc::new(c.factors_in_use()))
});

impl Calibration {
    /// Parses a calibration file and checks it against [`FACTORS`].
    pub fn from_json(text: &str) -> Result<Calibration, String> {
        let c: Calibration = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if c.factors.len() != FACTORS.len() || c.factors.iter().zip(&FACTORS).any(|(a, b)| a.name != b.name || a.term != b.term || a.bands != b.bands) {
            return Err("the factors of the calibration file are not the factors of the model".into());
        }
        let n = FACTORS.len();
        if c.covariance.len() != n || c.covariance.iter().any(|r| r.len() != n) {
            return Err("the covariance of the calibration file does not fit its factors".into());
        }
        Ok(c)
    }

    /// The calibration embedded in the build.
    pub fn shipped() -> &'static Calibration {
        &CALIBRATION
    }

    /// The factors of the file: the posterior mean of each accepted factor, 0 for the others.
    pub fn factors_in_use(&self) -> Factors {
        let theta: Vec<f64> = self.factors.iter().map(|f| if f.status == "accepted" { f.mean } else { 0.0 }).collect();
        Factors::new(&theta).expect("one value per factor")
    }

    /// The uncertainty of `key` (`cd0`, `cna` or `cp`).
    pub fn quantity(&self, key: &str) -> &QuantityUncertainty {
        &self.uncertainty.quantities[key]
    }

    /// The Gibbs length scale at `mach`.
    pub fn length_scale(&self, mach: f64) -> f64 {
        self.uncertainty.gibbs.length_scale(mach)
    }

    /// The scale `tau` of `key` at `mach` before inflation: the bands' values blended by [`band_weights`] in variance.
    pub fn tau(&self, key: &str, mach: f64) -> f64 {
        let w = band_weights(mach);
        let q = self.quantity(key);
        w.iter().zip(&q.tau).map(|(w, t)| w * t * t).sum::<f64>().sqrt()
    }

    /// The factor by which `tau` grows for `vehicle` at `mach` and `re_per_m`: `1 + gain min(d, cap)`, `d` the standardised distance of its
    /// features to the nearest training row ([`features`]), RMS over the features; with `unvalidated` the factor of the unvalidated
    /// components on top.
    pub fn inflation(&self, vehicle: &Vehicle, mach: f64, re_per_m: f64) -> f64 {
        let i = &self.uncertainty.inflation;
        let d = distance(&i.training, &i.sd, &features(vehicle, mach, re_per_m));
        i.factor(d) * if unvalidated(vehicle).is_empty() { 1.0 } else { i.unvalidated }
    }
}

impl Inflation {
    /// `1 + gain min(d, cap)`.
    pub fn factor(&self, d: f64) -> f64 {
        1.0 + self.gain * d.min(self.cap)
    }
}

/// The standardised distance of the feature vector `f` to the nearest of the `rows` (each feature divided by its `sd`, root mean square over the features, so 1 is one
/// training standard deviation off in every feature); infinite without rows.
pub fn distance(rows: &[Vec<f64>], sd: &[f64], f: &[f64]) -> f64 {
    rows.iter()
        .map(|row| (row.iter().zip(f).zip(sd).map(|((t, x), s)| ((x - t) / s).powi(2)).sum::<f64>() / f.len() as f64).sqrt())
        .fold(f64::INFINITY, f64::min)
}

/// Names of the features of the distance to the training set.
pub const FEATURES: [&str; 8] = ["ln body fineness", "nose fineness", "fin AR beta", "span / d", "fin sweep", "boattail ratio", "ln Re_L", "Mach"];

/// The features of `vehicle` at `mach` and `re_per_m` (Reynolds number per metre; 0 takes sea-level standard air at the Mach number):
/// log body fineness, nose fineness, fin aspect ratio times `beta = max(|M^2 - 1|^0.5, 0.25)` (0 without fins), fin span over the reference
/// diameter, leading-edge sweep angle (rad), aft radius over the largest radius (the boattail), log Reynolds number on the length and Mach.
pub fn features(v: &Vehicle, mach: f64, re_per_m: f64) -> [f64; 8] {
    let length = v.length().max(1e-9);
    let max_r = v.body.iter().map(|s| s.fore_radius.max(s.aft_radius)).fold(0.0, f64::max).max(1e-9);
    let nose = super::model::core_segments(&v.body)
        .iter()
        .find_map(|s| matches!(s.kind, BodyKind::Nose(_)).then(|| s.sharp_length() / (2.0 * s.aft_radius.max(1e-9))))
        .unwrap_or(0.0);
    let aft = v.body.last().map_or(max_r, |s| s.aft_radius);
    let (mut ar_beta, mut span_d, mut sweep) = (0.0, 0.0, 0.0);
    if let Some(f) = v.fin_sets.iter().max_by(|a, b| (a.span * a.root_chord).total_cmp(&(b.span * b.root_chord))) {
        let area = (0.5 * (f.root_chord + f.tip_chord) * f.span).max(1e-12);
        let beta = (mach * mach - 1.0).abs().sqrt().max(0.25);
        ar_beta = 2.0 * f.span * f.span / area * beta;
        span_d = f.span / v.reference_diameter.max(1e-9);
        sweep = (f.sweep / f.span.max(1e-9)).atan();
    }
    let re = if re_per_m > 0.0 {
        re_per_m
    } else {
        let air = crate::atmosphere::Atmosphere::standard().at_msl(0.0);
        air.density * air.speed_of_sound * mach / air.viscosity
    };
    [(length / (2.0 * max_r)).ln(), nose, ar_beta, span_d, sweep, aft / max_r, (re * length).max(1.0).ln(), mach]
}

/// Components of `vehicle` the registry has no measurement of: tube fins, fin sets off the core body (pods, strap-ons) and a boattail behind
/// fins. The model-form uncertainty of such a vehicle is the prior times [`Inflation::unvalidated`], and the UI marks it "unvalidated".
pub fn unvalidated(v: &Vehicle) -> Vec<&'static str> {
    let mut out = Vec::new();
    if !v.tube_fins.is_empty() {
        out.push("tube fins");
    }
    if v.fin_sets.iter().any(|f| f.bodies > 1) {
        out.push("fins on pods or strap-ons");
    }
    let max_r = v.body.iter().map(|s| s.fore_radius.max(s.aft_radius)).fold(0.0, f64::max);
    if !v.fin_sets.is_empty() && v.body.last().is_some_and(|s| s.aft_radius < 0.9 * max_r && s.kind == BodyKind::Transition) {
        out.push("boattail behind fins");
    }
    out
}

/// A handle on the factors a model applies.
pub(super) type Applied = Option<Arc<Factors>>;

/// The factors of the shipped calibration if it is on by default.
pub(super) fn default_factors() -> Applied {
    DEFAULT_FACTORS.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_weights_are_a_smooth_partition_of_unity() {
        let mut m = 0.0;
        while m < 8.0 {
            let w = band_weights(m);
            assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12 && w.iter().all(|x| *x >= 0.0), "{m} {w:?}");
            let (a, b) = (band_weights(m), band_weights(m + 1e-6));
            assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-4), "step at {m}");
            m += 0.013;
        }
        assert_eq!(band_weights(0.1)[0], 1.0);
        assert_eq!(band_weights(7.0)[BANDS - 1], 1.0);
    }

    #[test]
    fn the_shipped_file_matches_the_factor_list() {
        let c = Calibration::shipped();
        assert_eq!(c.factors.len(), FACTORS.len());
        for q in ["cd0", "cna", "cp"] {
            let u = c.quantity(q);
            assert!(u.tau.iter().all(|t| *t > 0.0), "{q}");
            assert!(c.tau(q, 1.0) > 0.0);
        }
        // the covariance is symmetric with a non-negative diagonal
        for i in 0..FACTORS.len() {
            assert!(c.covariance[i][i] >= 0.0);
            for j in 0..i {
                assert!((c.covariance[i][j] - c.covariance[j][i]).abs() < 1e-12);
            }
        }
        // a factor that is not accepted is not applied
        for (f, t) in c.factors.iter().zip(c.factors_in_use().values()) {
            if f.status != "accepted" {
                assert_eq!(*t, 0.0, "{}", f.name);
            }
        }
    }

    #[test]
    fn the_length_scale_is_short_only_in_the_transonic_band() {
        let c = Calibration::shipped();
        assert!((c.length_scale(1.1) - c.uncertainty.gibbs.ell_transonic).abs() < 1e-12);
        assert!((c.length_scale(0.4) - c.uncertainty.gibbs.ell_other).abs() < 1e-12);
        assert!((c.length_scale(3.0) - c.uncertainty.gibbs.ell_other).abs() < 1e-12);
    }
}
