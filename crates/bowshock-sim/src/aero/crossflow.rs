//! Viscous crossflow drag of a body at angle of attack: the crossflow drag coefficient of Jorgensen's method and the finite-length
//! correction.
//!
//! A slender body at angle of attack `alpha` carries, besides the potential (slender-body) normal force, the force of the flow
//! separating from its sides. Allen & Perkins (NACA TR 1048, 1951) model it as the drag of the circular cylinder in the crossflow
//! `V sin(alpha)`, and Jorgensen made the model quantitative for bodies of revolution from `alpha = 0` to 90 degrees
//! (NASA TN D-7228, 1973, eqs. 1-3; NASA TR R-474, 1977, eq. 2.12):
//!
//! ```text
//! CN_viscous = eta * Cd_n * (A_plan / A_ref) * sin^2(alpha)
//! ```
//!
//! `A_plan` is the planform area, `Cd_n` the drag coefficient of the infinite circular cylinder at the crossflow Mach number
//! `M_n = M sin(alpha)` and crossflow Reynolds number `Re_n = Re_d sin(alpha)` ([`crossflow_drag`]), and `eta` the ratio of the
//! drag coefficient of a finite cylinder to that of the infinite one ([`finite_cylinder_ratio`]). The sources give these as
//! plots; every number below is digitised from the plots of NASA TR R-474 (PDF pages 85-88, report pages 75-78, figures 1-6),
//! rendered at 300 dpi. Each figure's axes were calibrated on its printed grid lines (pixel positions of the 0.2-spaced Mach / drag
//! lines and of the logarithmic decades), and each curve read at the tabulated abscissae against an overlaid grid. The reading
//! error is about one tenth of a minor grid division (0.01 in `Cd_n`, 0.5 in `L/D`); the scatter of the measurements the
//! curves were drawn through is far larger and is stated per table.
//!
//! ## What is physics and what is data
//!
//! * **`Cd_n` below crossflow Mach 0.4** depends on `Re_n` (R-474 figures 2 and 3): the cylinder's drag crisis. `Cd_n` is 1.2 up
//!   to `Re_n` about 1.8e5, falls to 0.3 within `Re_n` 3.5e5-4.4e5 and then rises slowly through the supercritical range
//!   (0.5 at 2e6, 0.6 at 5e6). The supercritical values scatter by +-0.1 (shaded band of figure 2) and the report says so
//!   (section 2.3.1: "there is still considerable uncertainty in the magnitude and trend of Cd_n with Re_n and M_n").
//! * **`Cd_n` above crossflow Mach 0.5** does not depend on `Re_n`: compressibility triggers separation (the right branch of the
//!   Stack data in figure 1, `Cd_n` rising from 0.3 at `M_n` 0.4 to the subcritical curve at 0.5) and the curve of figure 1 applies:
//!   1.2 at low `M_n`, 1.5 at 0.7, the transonic maximum near `M_n` 1, 1.4 at 2 and 1.25 beyond 5.
//! * **`eta`** is the finite-length correction, 0.53 for a body one diameter long and 0.85 for 40 (figure 4, measured at very low
//!   crossflow Mach number, `Re_n` 88 000), with the Mach dependence of figure 6 for the two fineness-10 and 12 bodies of figure 5; in a
//!   supersonic free stream the sources take it as 1 (TN D-7228; TR R-474 section 2.3.2).
//!
//! ## Not covered by the source
//!
//! * `Cd_n` of rough or turbulent-stream cylinders: the data of figures 2 and 3 are for smooth cylinders in quiet tunnels. A painted
//!   rocket body has an earlier, shallower crisis; the supercritical level is then higher than tabulated. The model has no data
//!   for that and uses the smooth-cylinder curves.
//! * `eta` for fineness above 40 (held at its value at 40) and below 1 (held at its value at 1).
//! * The combination of figure 4 (`L/D`) and figure 6 (`M_n`) into `eta(L/D, M_n)` and its blend into the supersonic 1 between free-stream
//!   Mach 1.0 and 1.4 are this module's ([`finite_cylinder_ratio`]).

/// Tangent at node `k` of the monotone C1 piecewise-cubic (Fritsch & Butland 1984) interpolant of the table `(xs, ys)`: the weighted harmonic mean of
/// the neighbouring secants (zero at a turning point and at both ends, so the table's end values continue flat with a continuous slope).
fn tangent(xs: &[f64], ys: &[f64], k: usize) -> f64 {
    let n = xs.len();
    let secant = |k: usize| (ys[k + 1] - ys[k]) / (xs[k + 1] - xs[k]);
    if k == 0 || k == n - 1 {
        return 0.0;
    }
    let (d0, d1) = (secant(k - 1), secant(k));
    if d0 * d1 <= 0.0 {
        return 0.0;
    }
    let (h0, h1) = (xs[k] - xs[k - 1], xs[k + 1] - xs[k]);
    let (w0, w1) = (2.0 * h1 + h0, h1 + 2.0 * h0);
    (w0 + w1) / (w0 / d0 + w1 / d1)
}

/// The tangents of every node of the table `(xs, ys)`, for [`interpolate_with`].
fn tangents(xs: &[f64], ys: &[f64]) -> Vec<f64> {
    (0..xs.len()).map(|k| tangent(xs, ys, k)).collect()
}

/// Monotone C1 piecewise-cubic (Fritsch & Butland 1984) interpolation of the table `(xs, ys)` at `x`, held at the end values
/// outside the table; no allocation, so the flight model can call it every step.
#[cfg(test)]
fn interpolate(xs: &[f64], ys: &[f64], x: f64) -> f64 {
    interpolate_with(xs, ys, |k| tangent(xs, ys, k), x)
}

/// [`interpolate`] with the tangent of node `k` given by `tan(k)` (precomputed, see [`tangents`]).
fn interpolate_with(xs: &[f64], ys: &[f64], tan: impl Fn(usize) -> f64, x: f64) -> f64 {
    let n = xs.len();
    if x <= xs[0] {
        return ys[0];
    }
    if x >= xs[n - 1] {
        return ys[n - 1];
    }
    let i = xs.partition_point(|&v| v <= x) - 1;
    let h = xs[i + 1] - xs[i];
    let t = (x - xs[i]) / h;
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * ys[i] + (t3 - 2.0 * t2 + t) * h * tan(i) + (-2.0 * t3 + 3.0 * t2) * ys[i + 1] + (t3 - t2) * h * tan(i + 1)
}

/// `interpolate(&$xs, &$ys, $x)` with the table's tangents worked out once.
macro_rules! lookup {
    ($xs:expr, $ys:expr, $x:expr) => {{
        static TANGENTS: std::sync::LazyLock<Vec<f64>> = std::sync::LazyLock::new(|| tangents(&$xs, &$ys));
        interpolate_with(&$xs, &$ys, |k| TANGENTS[k], $x)
    }};
}

/// Crossflow Mach number of the table [`CD_N_MACH`] (NASA TR R-474, figure 1; the abscissa is `M_n`, 0 to 4.8 plus the inset to 8).
const MACH_N: [f64; 25] = [0.0, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.8, 2.0, 2.4, 2.8, 3.2, 4.0, 4.8, 5.5, 8.0];

/// Drag coefficient of the circular cylinder in crossflow, outside the critical Reynolds range, against crossflow Mach number
/// (NASA TR R-474 figure 1; calibration: `M_n` 0 at pixel 696.5 and 4.8 at 3077, `Cd_n` 0 at 1827.5 and 2.4 at 623.5 of the
/// rotated 300 dpi page).
///
/// Sources of each stretch (the figure's legend): `M_n` <= 0.5, Lindsey (ref. 44), Stack (ref. 45), Gowen & Perkins (ref. 46); 0.6-1.3 the
/// filled symbols, data extrapolated to zero cylinder diameter from the Ames 2 x 2 ft transonic tunnel (the report: they "agree well
/// with the rocket flight-test results obtained in 1953 by Welsh", ref. 49); beyond 1.4 the solid curve through Welsh's flight data and
/// the supersonic tunnel points of Gowen & Perkins and Walter & Lange (ref. 47), and the inset of figure 1 to 8 (Penland, ref. 48).
/// The figure also draws a dashed curve through the transonic points that peaks at 2.1 near `M_n` 0.97 and dips to 1.42 at 0.82; the
/// table follows the points instead: the product `eta Cd_n` of figure 5, computed from force measurements, has no such spike (it is
/// 1.52 at `M_n` 1.0, the points' 1.97 times the `eta` of 0.77 of figure 6) and the spike is dashed in the report.
///
/// Uncertainty: +-0.03 for `M_n` <= 0.5 and above 1.4 (scatter of the data about the curve); +-0.1 for 0.6-1.3, where the
/// values come from extrapolated tunnel data and the point values at `M_n` 0.6-0.9 differ by that much between the experimenters
/// (Gowen & Perkins' diamonds lie 0.1 above the table at 0.65 and 0.72).
const CD_N_MACH: [f64; 25] = [
    1.20, 1.20, 1.22, 1.26, 1.38, 1.46, 1.52, 1.52, 1.55, 1.97, 1.78, 1.68, 1.60, 1.56, 1.51, 1.49, 1.445, 1.41, 1.365, 1.338, 1.318, 1.29, 1.265, 1.255, 1.25,
];

/// Crossflow Mach number of the recovery table [`CRISIS_KEPT`].
const MACH_RECOVERY: [f64; 5] = [0.395, 0.414, 0.462, 0.482, 0.506];

/// Fraction of the supercritical drag reduction (the gap between `Cd_n` at a supercritical Reynolds number and the curve of figure 1)
/// that is left at the crossflow Mach number: the right branch of Stack's data in figure 1 (ref. 45), the squares from `Cd_n` 0.32 at
/// `M_n` 0.398 through 0.55 at 0.414, 0.97 at 0.462 and 1.21 at 0.482 to the curve at about 0.506, written as
/// `(Cd_n,curve - Cd_n,data) / (Cd_n,curve - 0.3)` (0.3 the supercritical `Cd_n` of those data, figure 1's flat bottom).
/// Compressibility restores the subcritical separation between `M_n` 0.4 and 0.5, whatever the Reynolds number.
const CRISIS_KEPT: [f64; 5] = [1.0, 0.74, 0.35, 0.14, 0.0];

/// log10 of the crossflow Reynolds number of the table [`CD_N_RE`] (NASA TR R-474 figure 2; calibration: 1e4 at pixel 955 and 1e7 at 3085 of the
/// rotated 300 dpi page, 710 pixels per decade, `Cd_n` 0 at 1956.5 and 1.4 at 458.5).
const LOG_RE_N: [f64; 30] = [
    4.0, 4.176, 4.301, 4.699, 5.0, 5.204, 5.255, 5.301, 5.342, 5.373, 5.404, 5.456, 5.486, 5.517, 5.551, 5.602, 5.613, 5.623, 5.639, 5.699, 5.778, 5.845,
    5.903, 6.0, 6.176, 6.301, 6.477, 6.699, 6.845, 7.0,
];

/// `Cd_n` of the circular cylinder against crossflow Reynolds number at crossflow Mach number up to 0.4 (NASA TR R-474 figure 2, with figure 3),
/// the plateau value 1.222 before the crisis ([`CD_N_PLATEAU`]).
///
/// Subcritical rise and plateau (`Re_n` 1e4 to 1.7e5): Wieselsberger (ref. 39, NACA TN 84), the dashed curve: 1.12 at 1e4, 1.2 from 1.8e4, 1.22 from
/// 1e5 (the report's text quotes 1.2 for laminar separation before the critical Reynolds number). The drop (1.8e5 to 4.4e5): the circles of Stack
/// (ref. 45), 1.2 at 1.8e5 falling to 0.74 at 3.56e5, and the near-vertical fall to 0.3, where the table takes the mean of the report's two curves
/// (solid, 3.9e5-4.0e5, and dashed, 4.1e5-4.5e5, at `Cd_n` 0.6-0.3): the position of the crisis is uncertain by about +-8 % in `Re_n`.
/// Supercritical range: the centre of the shaded band of figure 2 (Jones, Cincotta & Walker, NASA TR R-300, ref. 54; Schmidt, ref. 53; Roshko,
/// ref. 52; Polhamus, ref. 43), whose half-width is 0.1-0.2 (0.17-0.38 at 1e6, 0.35-0.60 at 2e6, 0.50-0.75 at 1e7); the table is uncertain by that
/// much. Figure 3 (Jones et al. at `M_n` 0.25-0.5, `Re_n` 1e6 to 1.6e7) shows 0.5-0.62 over the same range, within the band. The curve is held at
/// its end values outside `Re_n` 1e4 (where the report's plot starts) and 1e7.
const CD_N_RE: [f64; 30] = [
    1.124, 1.185, 1.200, 1.210, 1.222, 1.222, 1.200, 1.136, 1.103, 1.092, 1.049, 0.984, 0.901, 0.843, 0.739, 0.60, 0.50, 0.40, 0.30, 0.27, 0.265, 0.275, 0.295,
    0.33, 0.44, 0.49, 0.54, 0.60, 0.615, 0.62,
];

/// Subcritical plateau of [`CD_N_RE`] (at `Re_n` 1e5): the value the Reynolds effect is measured against.
const CD_N_PLATEAU: f64 = 1.222;

/// Crossflow drag coefficient `Cd_n` of the circular cylinder (infinite length) at crossflow Mach number `mach_n = M sin(alpha)` and
/// crossflow Reynolds number `re_n = Re_d sin(alpha)`, `Re_d` based on the body diameter: Jorgensen's `Cd_n`
/// (NASA TR R-474 figures 1-3, see the module docs).
///
/// The Reynolds number only acts below crossflow Mach number 0.4-0.5 (the drag crisis of the cylinder); there the curve of figure 1 is scaled
/// by the ratio of figure 2's `Cd_n(Re_n)` to its subcritical plateau. At `re_n` below the critical range, or above `M_n` 0.5, the result is the
/// curve of figure 1.
pub(crate) fn crossflow_drag(mach_n: f64, re_n: f64) -> f64 {
    let base = lookup!(MACH_N, CD_N_MACH, mach_n.max(0.0));
    let kept = lookup!(MACH_RECOVERY, CRISIS_KEPT, mach_n.max(0.0));
    if kept <= 0.0 {
        return base;
    }
    let at_re = lookup!(LOG_RE_N, CD_N_RE, re_n.max(1.0).log10());
    base * (1.0 + kept * (at_re / CD_N_PLATEAU - 1.0))
}

/// `L/D` of the table [`ETA_FINENESS`].
const ETA_LD: [f64; 12] = [1.0, 2.0, 4.0, 8.0, 12.0, 16.0, 20.0, 24.0, 28.0, 32.0, 36.0, 40.0];

/// Ratio `eta` of the crossflow drag coefficient of a finite circular cylinder to that of the infinite one against its length-to-diameter
/// ratio (NASA TR R-474 figure 4, the solid curve, after Goldstein, ref. 56: circular cylinders at `Re_n` 88 000 and very low Mach number; calibration: `L/D` 0 at pixel
/// 105 and 40 at 1385, `eta` 0 at 720 and 1.0 at 90 of the 300 dpi crop). The data points of the figure are 0.53 at `L/D` 1, 0.58 at 2,
/// 0.62 at 3, 0.63 at 5, 0.69 at 10, 0.77 at 20 and 0.846 at 40; the curve passes within 0.03 of them (the scatter of the points about
/// the curve, which the curve smooths). Flat plates (dashed) lie 0.02-0.06 lower.
const ETA_FINENESS: [f64; 12] = [0.53, 0.575, 0.613, 0.667, 0.711, 0.743, 0.775, 0.794, 0.81, 0.822, 0.834, 0.846];

/// `M_n` of the table [`ETA_MACH`].
const ETA_MN: [f64; 18] = [0.0, 0.2, 0.4, 0.5, 0.6, 0.7, 0.8, 0.85, 0.9, 0.95, 1.0, 1.05, 1.1, 1.2, 1.3, 1.4, 1.6, 1.8];

/// `eta` against crossflow Mach number for the two bodies of fineness 10 and 12 (NASA TR R-474 figure 6, the solid curve through
/// the open circles; calibration: `M_n` 0 at pixel 95 and 1.6 at 1432, `eta` 0.6 at 540 and 1.0 at 205 of the 300 dpi crop). The circles
/// are `eta = (eta Cd_n)_{figure 5} / Cd_n,{figure 1}` at `M_n` 0.4-1.6 and `eta` of figure 4 at `M_n` 0 (0.70 for `L/D` 12, 0.69 for 10):
/// 0.72, 0.80, 0.82, 0.845, 0.99, 0.98, 0.77, 0.91, 0.94, 0.985, 0.985 at `M_n` 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.4, 1.6; the
/// curve passes within 0.04 of them (0.04 at 0.5 and 0.7, where the circles scatter 0.03-0.05 above the curve). The report's text
/// (section 2.3.2) takes `eta` as 1 for "most supersonic and hypersonic values of `M_n`", and the table reaches 1 at `M_n` 1.8 from the
/// 0.985-0.99 of the figure (inside the reading error).
const ETA_MACH: [f64; 18] = [0.700, 0.705, 0.730, 0.770, 0.820, 0.885, 0.975, 0.990, 0.975, 0.900, 0.775, 0.840, 0.900, 0.950, 0.975, 0.985, 0.990, 1.0];

/// `eta` of the table [`ETA_MACH`] at `M_n` 0: the body of fineness 10-12 that figure 6 describes.
const ETA_MACH_ZERO: f64 = 0.700;

/// Ratio `eta` of the crossflow drag of a finite body of fineness (length over diameter) `fineness` to that of the infinite cylinder, at
/// crossflow Mach number `mach_n`, as NASA TR R-474 gives it.
///
/// At `M_n` 0 it is the curve of figure 4 against `L/D`. Its Mach dependence is that of figure 6, measured on bodies of fineness 10
/// and 12 and for `eta` falling from 1 to the value of figure 4 as `M_n` goes to 0: the part of the finite-length reduction that is left at
/// `M_n` is `(1 - eta_6(M_n)) / (1 - eta_6(0))`, applied to the reduction `1 - eta_4(L/D)` of the body in question (this module's own scaling,
/// exact for the bodies of figure 6; the report gives `eta` for other fineness only at low Mach number).
fn finite_cylinder_ratio_in_crossflow(fineness: f64, mach_n: f64) -> f64 {
    let eta_low = lookup!(ETA_LD, ETA_FINENESS, fineness);
    let left = (1.0 - lookup!(ETA_MN, ETA_MACH, mach_n.max(0.0))) / (1.0 - ETA_MACH_ZERO);
    1.0 - (1.0 - eta_low) * left.max(0.0)
}

/// Free-stream Mach numbers between which `eta` goes from the finite-length value of the report's figures 4 and 6 to the supersonic 1 (see [`finite_cylinder_ratio`]).
const ETA_SUPERSONIC_FROM: f64 = 1.0;
const ETA_SUPERSONIC_TO: f64 = 1.4;

/// Ratio `eta` of the crossflow drag of a finite body to that of the infinite cylinder, at free-stream Mach number `mach` and crossflow Mach number
/// `mach_n = mach sin(alpha)`.
///
/// In a subsonic free stream it is that of NASA TR R-474 (figures 4 and 6, [`finite_cylinder_ratio_in_crossflow`]): the crossflow past the cylinder's free ends
/// relieves its drag, by 0.30 at `L/D` 10 and 0.15 at 40. In a supersonic free stream the report takes `eta = 1`: NASA TN D-7228 (method for circular bodies) "for bodies at
/// supersonic and hypersonic free-stream Mach numbers, experience to date has shown that it is best to assume that eta = 1", and the TR (section 2.3.2)
/// "for most supersonic and hypersonic values of M_n, eta probably can be assumed to be unity ... the greatest uncertainty appears to be within the
/// transonic M_n range". The figure-6 data (`M_n` 0.4-1.7) come from free-stream Mach numbers 0.6-2.0 at `alpha` 45-60 degrees, so a supersonic
/// free stream and a subsonic crossflow are not in them: the free-stream Mach number is the variable of the TN's rule and this function follows it, going from
/// the report's value at `mach` 1.0 to 1 at 1.4 with a smoothstep (this module's own blend; inside it the data of figure 6 at `M_n` 1.0-1.2, free-stream Mach
/// 1.2-1.5, are reproduced by `eta` within 0.12, the largest miss being the dip of figure 6 at `M_n` 1.0, which rests on the extrapolated peak of figure 1).
pub(crate) fn finite_cylinder_ratio(fineness: f64, mach_n: f64, mach: f64) -> f64 {
    let t = ((mach - ETA_SUPERSONIC_FROM) / (ETA_SUPERSONIC_TO - ETA_SUPERSONIC_FROM)).clamp(0.0, 1.0);
    let supersonic = t * t * (3.0 - 2.0 * t);
    1.0 - (1.0 - finite_cylinder_ratio_in_crossflow(fineness, mach_n)) * (1.0 - supersonic)
}

/// Crossflow Reynolds number at which the rotation of a body, `omega (x - cg)` at its stations, is taken to act ([`rotation_crossflow_cd`]).
const ROTATION_RE_N: f64 = 1e5;

/// `eta Cd_n` of the strips of a body turning about its centre of gravity at free-stream Mach number `mach` (the crossflow damping of
/// [`super::Aero::crossflow_damping`]): the crossflow is `omega (x - cg)`, at most a few tens of metres per second, which is crossflow Mach number below 0.15
/// and, at body diameters of the rockets here, `Re_n` well below the critical 1.8e5, so `Cd_n` is the subcritical 1.2 of figures 1 and 2 and `eta` that of
/// [`finite_cylinder_ratio`] at crossflow Mach number 0. (A faster turn or a very large body would enter the drag crisis, where the report's data show a
/// decrease of `Cd_n` to 0.3; the model does not follow it, which keeps the damping an upper estimate.)
#[cfg(test)]
pub(crate) fn rotation_crossflow_cd(fineness: f64, mach: f64) -> f64 {
    RotationCd::new(fineness).at(mach)
}

/// [`rotation_crossflow_cd`] of one body: everything in it but the Mach blend to the supersonic `eta` of 1 is a constant of the body's fineness, so it is
/// worked out once.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RotationCd {
    /// `eta` of the finite body at crossflow Mach number 0 ([`finite_cylinder_ratio_in_crossflow`]).
    eta: f64,
    /// `Cd_n` of the infinite cylinder at the crossflow of a turning body.
    cd_n: f64,
}

impl RotationCd {
    pub(crate) fn new(fineness: f64) -> Self {
        Self { eta: finite_cylinder_ratio_in_crossflow(fineness, 0.0), cd_n: crossflow_drag(0.0, ROTATION_RE_N) }
    }

    /// `eta Cd_n` at free-stream Mach number `mach`: [`finite_cylinder_ratio`] at crossflow Mach number 0 times `Cd_n`.
    pub(crate) fn at(&self, mach: f64) -> f64 {
        let t = ((mach - ETA_SUPERSONIC_FROM) / (ETA_SUPERSONIC_TO - ETA_SUPERSONIC_FROM)).clamp(0.0, 1.0);
        let supersonic = t * t * (3.0 - 2.0 * t);
        (1.0 - (1.0 - self.eta) * (1.0 - supersonic)) * self.cd_n
    }
}

/// `eta Cd_n` of the body lift of a body of fineness `fineness` at free-stream Mach number `mach`, Reynolds number based on the body diameter
/// `re_d` and angle of attack `alpha` (rad, magnitude): the coefficient of `A_plan / A_ref sin^2(alpha)` in Jorgensen's viscous crossflow
/// normal force.
pub(crate) fn body_lift_cd(mach: f64, re_d: f64, alpha: f64, fineness: f64) -> f64 {
    let (mach_n, re_n) = (mach * alpha.sin(), re_d * alpha.sin());
    finite_cylinder_ratio(fineness, mach_n, mach) * crossflow_drag(mach_n, re_n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(xs: &[f64]) -> bool {
        xs.windows(2).all(|w| w[0] < w[1])
    }

    #[test]
    fn the_tables_are_well_formed() {
        assert!(sorted(&MACH_N) && sorted(&MACH_RECOVERY) && sorted(&LOG_RE_N) && sorted(&ETA_LD) && sorted(&ETA_MN));
        assert_eq!((MACH_N.len(), LOG_RE_N.len(), ETA_LD.len(), ETA_MN.len()), (CD_N_MACH.len(), CD_N_RE.len(), ETA_FINENESS.len(), ETA_MACH.len()));
    }

    #[test]
    fn interpolation_passes_through_the_nodes_is_monotone_and_holds_the_ends() {
        for (x, y) in MACH_N.iter().zip(CD_N_MACH) {
            assert!((interpolate(&MACH_N, &CD_N_MACH, *x) - y).abs() < 1e-12);
        }
        // monotone between two nodes of a monotone stretch: Cd_n rises 1.55 -> 1.97 over M_n 0.9-1.0 without overshoot
        let mut last = 1.55;
        for k in 0..=100 {
            let c = interpolate(&MACH_N, &CD_N_MACH, 0.9 + 0.001 * k as f64);
            assert!(c >= last - 1e-12 && c <= 1.97 + 1e-12, "{c}");
            last = c;
        }
        assert_eq!(interpolate(&MACH_N, &CD_N_MACH, -1.0), 1.20);
        assert_eq!(interpolate(&MACH_N, &CD_N_MACH, 100.0), 1.25);
        // C1 across a node: the slopes on either side agree to the finite-difference error
        for node in [0.7, 1.0, 1.4, 2.0] {
            let h = 1e-6;
            let left = (interpolate(&MACH_N, &CD_N_MACH, node) - interpolate(&MACH_N, &CD_N_MACH, node - h)) / h;
            let right = (interpolate(&MACH_N, &CD_N_MACH, node + h) - interpolate(&MACH_N, &CD_N_MACH, node)) / h;
            assert!((left - right).abs() < 1e-3 * (1.0 + left.abs()), "node {node}: {left} vs {right}");
        }
    }

    #[test]
    fn cd_n_has_the_limits_of_the_cylinder() {
        // the incompressible, subcritical cylinder: 1.2 (Wieselsberger; the report: "Cd_n = 1.2 for laminar boundary-layer flow")
        for re_n in [3e4, 1e5, 1.5e5] {
            assert!((crossflow_drag(0.05, re_n) - 1.2).abs() < 0.03, "Re {re_n}: {}", crossflow_drag(0.05, re_n));
        }
        // supercritical, the bottom of the drag crisis: 0.3
        assert!((crossflow_drag(0.2, 5e5) - 0.27).abs() < 0.03);
        // and rising through the supercritical range (figures 2 and 3): about 0.5 at 2e6 and 0.6 at 5e6
        assert!((crossflow_drag(0.2, 2e6) - 0.49).abs() < 0.06 && (crossflow_drag(0.2, 5e6) - 0.60).abs() < 0.06);
        // the supersonic plateau of figure 1: 1.41 at M_n 2 and 1.25 at the hypersonic end, independent of Re_n
        assert!((crossflow_drag(2.0, 1e3) - 1.41).abs() < 1e-9 && (crossflow_drag(2.0, 5e5) - 1.41).abs() < 1e-9);
        assert!((crossflow_drag(8.0, 1e6) - 1.25).abs() < 1e-9);
        // the Newtonian limit 4/3 (figure 1) lies above the supersonic data
        assert!(crossflow_drag(3.0, 1e6) < 4.0 / 3.0);
    }

    #[test]
    fn the_drag_crisis_is_a_decrease_then_a_slow_rise_and_ends_by_crossflow_mach_one_half() {
        let at = |re: f64| crossflow_drag(0.2, re);
        let (mut re, mut min, mut at_min) = (1e4, f64::MAX, 0.0);
        let mut previous = at(re);
        let mut fell = false;
        while re < 1e7 {
            re *= 1.02;
            let c = at(re);
            if c < previous - 1e-12 {
                fell = true;
            }
            // once past the minimum the curve never falls again
            if fell && re > 8e5 {
                assert!(c >= previous - 1e-9, "Re {re}: {c} < {previous}");
            }
            if c < min {
                (min, at_min) = (c, re);
            }
            previous = c;
        }
        assert!(fell && (min - 0.265).abs() < 0.02 && at_min > 4e5 && at_min < 7e5, "{min} at {at_min}");
        // the compressible stretch: the supercritical reduction goes away by crossflow Mach 0.5
        assert!(crossflow_drag(0.45, 1e6) > crossflow_drag(0.3, 1e6) * 2.0);
        assert!((crossflow_drag(0.51, 1e6) - crossflow_drag(0.51, 1e4)).abs() < 1e-9);
        assert!((crossflow_drag(0.6, 1e6) - crossflow_drag(0.6, 1e4)).abs() < 1e-9);
        // continuity in M_n at the end of the recovery
        assert!((crossflow_drag(0.505, 1e6) - crossflow_drag(0.507, 1e6)).abs() < 0.01);
    }

    #[test]
    fn eta_follows_the_published_curve_and_tends_to_one() {
        let published = finite_cylinder_ratio_in_crossflow;
        // figure 4, the measured points
        for (ld, eta) in [(1.0, 0.53), (2.0, 0.58), (3.0, 0.62), (5.0, 0.63), (10.0, 0.69), (20.0, 0.77), (40.0, 0.846)] {
            assert!((published(ld, 0.0) - eta).abs() < 0.04, "L/D {ld}: {} vs {eta}", published(ld, 0.0));
        }
        // increasing with fineness, held at the ends
        let mut last = 0.0;
        for k in 0..=60 {
            let e = published(1.0 + k as f64, 0.0);
            assert!(e >= last, "{e}");
            last = e;
        }
        assert_eq!(published(0.2, 0.0), published(1.0, 0.0));
        assert_eq!(published(100.0, 0.0), published(40.0, 0.0));
        // the report's supersonic crossflow: 1
        for ld in [3.0, 10.0, 30.0] {
            assert!((published(ld, 2.0) - 1.0).abs() < 1e-12);
        }
        // figure 6 at fineness 11 (between its two bodies): the circles, within the 0.045 the curve misses them by
        for (mn, eta) in
            [(0.0, 0.70), (0.4, 0.72), (0.5, 0.80), (0.6, 0.82), (0.7, 0.845), (0.8, 0.99), (0.9, 0.98), (1.0, 0.77), (1.1, 0.91), (1.2, 0.94), (1.4, 0.985)]
        {
            assert!((published(11.0, mn) - eta).abs() < 0.045, "M_n {mn}: {} vs {eta}", published(11.0, mn));
        }
    }

    #[test]
    fn eta_is_one_in_a_supersonic_free_stream_and_the_reports_value_in_a_subsonic_one() {
        // TN D-7228: eta = 1 for supersonic and hypersonic free-stream Mach numbers, whatever the crossflow Mach number
        for ld in [3.0, 10.0, 30.0] {
            for mn in [0.02, 0.1, 0.3] {
                assert!((finite_cylinder_ratio(ld, mn, 1.4) - 1.0).abs() < 1e-12 && (finite_cylinder_ratio(ld, mn, 3.0) - 1.0).abs() < 1e-12);
                // and the report's figures 4 and 6 below Mach 1
                assert_eq!(finite_cylinder_ratio(ld, mn, 0.5), finite_cylinder_ratio_in_crossflow(ld, mn));
            }
        }
        // the blend is monotone and C1 at both ends
        let mut last = 0.0;
        for k in 0..=200 {
            let e = finite_cylinder_ratio(10.0, 0.05, 0.9 + 0.003 * k as f64);
            assert!(e >= last - 1e-12, "{e}");
            last = e;
        }
        let h = 1e-6;
        for edge in [ETA_SUPERSONIC_FROM, ETA_SUPERSONIC_TO] {
            let (below, above) = (finite_cylinder_ratio(10.0, 0.05, edge - h), finite_cylinder_ratio(10.0, 0.05, edge + h));
            assert!(((above - below) / (2.0 * h)).abs() < 1e-3, "slope {} at {edge}", (above - below) / (2.0 * h));
        }
        // figure 6's circles at free-stream Mach 1.2-1.5 (alpha 45-60 degrees: M_n 1.0 and 1.2, the dip 0.77 and 0.94): within 0.12
        assert!((finite_cylinder_ratio(11.0, 1.0, 1.2) - 0.77).abs() < 0.12);
        assert!((finite_cylinder_ratio(11.0, 1.2, 1.5) - 0.94).abs() < 0.07);
    }

    #[test]
    fn eta_times_cd_n_reproduces_the_force_data_of_figure_5() {
        // the curve of figure 5 (eta Cd_n from the normal force of the two bodies, alpha 45-60 degrees), read at the same points;
        // the data scatter about it by 0.03-0.1
        for (mn, product) in [
            (0.5, 1.09),
            (0.6, 1.20),
            (0.7, 1.315),
            (0.8, 1.525),
            (0.9, 1.52),
            (1.0, 1.515),
            (1.1, 1.625),
            (1.2, 1.605),
            (1.3, 1.555),
            (1.4, 1.50),
            (1.6, 1.445),
            (1.8, 1.405),
        ] {
            // any Re_n: above crossflow Mach 0.5 there is no Reynolds effect
            let got = finite_cylinder_ratio_in_crossflow(11.0, mn) * crossflow_drag(mn, 3e5);
            assert!((got - product).abs() < 0.08, "M_n {mn}: {got} vs {product}");
        }
    }

    #[test]
    fn the_body_lift_coefficient_follows_the_flight_condition() {
        // the crossflow of a 4 degree body at Mach 3 is subsonic (M_n 0.21) and, at a body Reynolds number of 8e6, supercritical (Re_n 5.6e5)
        let a = 4f64.to_radians();
        let supercritical = body_lift_cd(3.0, 8e6, a, 20.0);
        let subcritical = body_lift_cd(3.0, 1e6, a, 20.0);
        assert!(supercritical < 0.25 * subcritical, "{supercritical} vs {subcritical}");
        // supersonic free stream and subcritical crossflow: eta 1 and Cd_n 1.2
        assert!((subcritical - 1.2).abs() < 0.03, "{subcritical}");
        // the same in a subsonic stream (Mach 0.3, 4 degrees, Re_n 4e4): the finite-length eta of figure 4, 0.775 at L/D 20
        assert!((body_lift_cd(0.3, 8e5, a, 20.0) - 0.775 * 1.2).abs() < 0.03);
        // a tumbling body at 90 degrees in a supersonic stream: the crossflow is the free stream, eta 1 and Cd_n of figure 1
        assert!((body_lift_cd(2.0, 1e6, std::f64::consts::FRAC_PI_2, 10.0) - 1.41).abs() < 1e-9);
        // rotation damping: figure 4's eta of the body times 1.2 below Mach 1, 1.2 above Mach 1.4
        assert!((rotation_crossflow_cd(10.0, 0.2) - 0.69 * 1.2).abs() < 0.05);
        assert!((rotation_crossflow_cd(10.0, 2.0) - 1.2).abs() < 1e-9);
    }
}
