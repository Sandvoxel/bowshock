use super::nose::{nose_cd, Profile};
use crate::vehicle::NoseShape;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
// ---------------------------------------------------------------------------------------------
// Tabulated data: zero-lift nose pressure drag of fineness-3 noses, NASA TR R-100 (Stoney 1961), Fig. 12.
// ---------------------------------------------------------------------------------------------

type Pts = &'static [(f64, f64)];

// **Digitised from the printed figure** (the report gives the nose pressure drag only as curves): `CD,N`, the pressure drag
// coefficient of the nose on its base area, against Mach number for noses of fineness ratio `l_N/d = 3`. Fig. 12(a) (page 16,
// Mach 0.8 to 2.0) shows the free-flight models (configurations 56 to 63, the curves) with wind-tunnel and second-order-theory
// points; Fig. 12(b) (Mach 0.8 to 3.6) shows wind-tunnel data of NACA RM A53 (ref. 30 of the report). The pages were rendered at
// 600 dpi, the axes calibrated on the printed grid and each curve read at the Mach numbers below against a drawn 0.005 grid.
// Reading uncertainty: 0.004 in `CD,N` and 0.01 in Mach where the curve is flat, up to 0.02 in `CD,N` on the steep rise between
// Mach 0.9 and 1.05 (the free-flight total drag minus friction and base drag the report itself calls accurate to 0.01, 0.01).
// The same readings, with the wind-tunnel and theory points, are in `tests/data/stoney_r100_fig12.csv`.

/// Cone, `r = x tan(9.46 deg)`, Fig. 12(a) top panel, configuration 56.
const STONEY_CONE: Pts = &[
    (0.80, 0.020),
    (0.90, 0.036),
    (0.95, 0.066),
    (1.00, 0.114),
    (1.04, 0.145),
    (1.07, 0.164),
    (1.10, 0.157),
    (1.20, 0.139),
    (1.30, 0.127),
    (1.40, 0.120),
    (1.50, 0.114),
    (1.60, 0.111),
    (1.80, 0.105),
    (2.00, 0.100),
];
/// Parabola `r/R = 2 eta - eta^2` (tangent to the cylinder, the nearest of the eight shapes to a tangent ogive), Fig. 12(a)
/// middle panel, configuration 57.
const STONEY_PARABOLA: Pts = &[
    (0.80, 0.000),
    (0.90, 0.015),
    (0.95, 0.060),
    (1.00, 0.105),
    (1.05, 0.122),
    (1.07, 0.124),
    (1.20, 0.117),
    (1.30, 0.113),
    (1.40, 0.111),
    (1.60, 0.107),
    (1.80, 0.107),
    (2.00, 0.108),
];
/// `1/2` parabola `r/R = (2 eta - eta^2/2)/(3/2)`, Fig. 12(a) middle panel, configuration 59.
const STONEY_HALF_PARABOLA: Pts = &[
    (0.80, 0.000),
    (0.90, 0.003),
    (0.95, 0.020),
    (1.00, 0.040),
    (1.05, 0.080),
    (1.10, 0.100),
    (1.15, 0.103),
    (1.20, 0.102),
    (1.30, 0.096),
    (1.40, 0.090),
    (1.50, 0.086),
    (1.60, 0.085),
    (1.80, 0.085),
    (2.00, 0.084),
];
/// Von Karman (Haack LD, `C = 0`) nose: Fig. 12(a) bottom panel, configuration 60, to Mach 1.8, and Fig. 12(b) (wind tunnel) above.
const STONEY_VON_KARMAN: Pts = &[
    (0.80, 0.000),
    (0.90, 0.003),
    (0.95, 0.010),
    (1.00, 0.028),
    (1.03, 0.052),
    (1.05, 0.066),
    (1.10, 0.069),
    (1.20, 0.0755),
    (1.30, 0.083),
    (1.40, 0.088),
    (1.50, 0.089),
    (1.80, 0.089),
    (2.00, 0.088),
    (2.40, 0.087),
    (2.80, 0.084),
    (3.20, 0.082),
    (3.60, 0.082),
];
/// Mach number up to which an ellipsoid keeps its low-speed pressure drag ([`ellipsoid_subsonic_cd`]), the critical Mach number of a round head being
/// 0.65-0.7: from there to the first datum of [`STONEY_ELLIPSOID`] (Mach 1.2) the drag rises in a straight line (**own bridge**, like the ramps of the other noses).
const ELLIPSOID_SUBSONIC_TOP: f64 = 0.8;

/// Subsonic forebody pressure drag of an elliptical head of fineness `f` (length over diameter) on its cylinder, on the cylinder's area, friction not included:
/// S. F. Hoerner, *Fluid-Dynamic Drag* (1965), p. 3-12 and Fig. 20, "evaluated from pressure distribution": a hemisphere 0.01 (Niskanen 2009 p. 47 quotes it), a round head
/// about one diameter long -0.05, a flat face 0.8 ("the phenomenon of zero or negative forebody drag is also found to some extent in real and viscous fluid flow"). From the hemisphere
/// (`f = 1/2`) the straight line through 0.01 and -0.05 at `f = 1`, held at 0 where it reaches it (`f = 7/12`; the coefficient is not allowed below 0, as a tangent joint is
/// charged nothing by Niskanen's eq. 3.86). Blunter than a hemisphere Fig. 20 measures no ellipsoid, and `C0 (0.01/C0)^(ln(f + 1)/ln 1.5)` interpolates, in the form of Niskanen's eq. B.9,
/// between the flat face's `0.85 q_stag/q` (`C0`, Mach 0) and the hemisphere (**own interpolation**). Hoerner's figure gives no Reynolds number and is low-speed: the value is
/// held to [`ELLIPSOID_SUBSONIC_TOP`].
fn ellipsoid_subsonic_cd(f: f64) -> f64 {
    if f >= 0.5 {
        (0.01 - 0.12 * (f - 0.5)).max(0.0)
    } else {
        let flat = stagnation_cd(0.0);
        flat * (0.01 / flat).powf((f.max(0.0) + 1.0).ln() / 1.5f64.ln())
    }
}

/// Ellipsoid (half ellipse, rounded tip): Fig. 12(b), wind tunnel; no data below Mach 1.2.
const STONEY_ELLIPSOID: Pts = &[(1.2, 0.115), (1.3, 0.140), (1.4, 0.148), (1.5, 0.150), (1.6, 0.153), (1.8, 0.158), (2.0, 0.160), (2.4, 0.162), (3.6, 0.162)];

/// Piecewise-linear table, clamped outside its range.
#[derive(Clone, Debug)]
pub(super) struct Table(Vec<(f64, f64)>);

impl Table {
    pub(super) fn new(points: Vec<(f64, f64)>) -> Table {
        Table(points)
    }

    pub(super) fn at(&self, x: f64) -> f64 {
        let p = &self.0;
        if x <= p[0].0 {
            return p[0].1;
        }
        let last = p[p.len() - 1];
        if x >= last.0 {
            return last.1;
        }
        let i = p.partition_point(|q| q.0 <= x);
        let (x0, y0) = p[i - 1];
        let (x1, y1) = p[i];
        y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    }
}

pub(super) fn static_table(p: Pts) -> Table {
    Table(p.to_vec())
}

/// Stagnation-pressure drag coefficient of a flat face: the isentropic stagnation pressure ratio
/// (series below Mach 1, Rayleigh pitot form above; Niskanen 2009 eq. B.1-B.2) with Hoerner's 0.85 factor.
pub(super) fn stagnation_cd(m: f64) -> f64 {
    let pressure = if m <= 1.0 { 1.0 + m * m / 4.0 + m.powi(4) / 40.0 } else { 1.84 - 0.76 / (m * m) + 0.166 / m.powi(4) + 0.035 / m.powi(6) };
    0.85 * pressure
}

/// Fleeman's base drag coefficient on the base area (*Tactical Missile Design*; Niskanen 2009 eq. 3.94): the coefficient that Niskanen's
/// boat-tail (eq. 3.88), launch-lug (section 3.4.6) and tube-fin formulae are written with. The base of a body is [`super::base`].
pub(super) fn fleeman_base_cd(m: f64) -> f64 {
    if m <= 1.0 {
        0.12 + 0.13 * m * m
    } else {
        0.25 / m
    }
}

/// Stagnation drag sampled every 0.05 Mach and linearly interpolated (`bluntInterpolator`).
fn blunt_cd(m: f64) -> f64 {
    let m = m.clamp(0.0, 2.95);
    let i = (m / 0.05).floor();
    let (m0, m1) = (i * 0.05, (i + 1.0) * 0.05);
    let (c0, c1) = (stagnation_cd(m0), stagnation_cd(m1.min(2.95)));
    if m1 > 2.95 {
        return c0;
    }
    c0 + (c1 - c0) * (m - m0) / 0.05
}

/// Free-stream Mach numbers at which the theoretical nose drag is evaluated: Taylor-Maccoll and the second-order shock-expansion
/// method are smooth in Mach number above Mach 1.3 or so; the table interpolates them linearly.
const THEORY_MACH: &[f64] =
    &[1.02, 1.04, 1.06, 1.08, 1.1, 1.15, 1.2, 1.25, 1.3, 1.35, 1.4, 1.5, 1.6, 1.7, 1.8, 2.0, 2.25, 2.5, 2.75, 3.0, 3.5, 4.0, 4.5, 5.0, 6.0, 7.0, 8.0, 10.0];

/// Lowest ratio of Mach number to nose fineness ratio for which Syvertson and Dennis (NACA Report 1328) state their second-order
/// shock-expansion method applicable (0.4 to 2).
const MIN_MACH_OVER_FINENESS: f64 = 0.4;

/// Nose and shoulder pressure-drag table (Cd on the frontal area `|A_aft - A_fore|` vs Mach number).
///
/// * Cones and conical transitions: the exact Taylor-Maccoll surface pressure (`nose::cone_cp`, NACA Report 1135, Kopal, Sims
///   NASA SP-3004) wherever the shock is attached.
/// * Tangent ogive, von Karman and parabolic noses: the second-order shock-expansion method of Syvertson and Dennis (NACA Report
///   1328, `nose::nose_cd`) where it applies, that is, above `0.4` Mach per unit fineness (the lower bound the report gives) and
///   where the vertex cone has supersonic surface flow.
/// * Below that Mach number, and for the half-ellipse (a blunt tip, no attached vertex cone), the TR R-100 data of fineness-3
///   noses (Fig. 12, digitised above): for the shapes with a theory the data give the drag rise towards Mach 1 as a *ratio* to
///   the data at the lowest theory Mach number, applied to the theory value there; the ellipsoid keeps the data and the
///   extrapolation to the fineness ratio of the nose (an own estimate: `stag (Cd_3 / stag)^(ln(f + 1)/ln 4)`).
///   The data are for fineness 3; the drag rise of a more slender body of revolution comes later (Nelson & Stoney, NACA RM L53I22c: drag-rise Mach number 0.95-0.98 for
///   fineness 3.5-5.5 against 0.90 of the fineness-3 curves), so the rise of a noses with a theory is moved up in Mach number by 0.05 times `(fineness - 3)/2`, kept within 0 to 0.05
///   (own estimate of the shape of the shift; the 0.05 is the published difference of the drag-rise Mach numbers).
/// * Below the first data point: the subsonic ramp `a M^b + 0.8 sin^2(phi)` joined to the first value (Niskanen 2009 app. B).
///
/// `shape = None` is a conical transition; `sinphi` the sine of the cone half angle.
pub(super) fn pressure_table(shape: Option<NoseShape>, fineness: f64, sinphi: f64) -> Table {
    memoised_table(shape, fineness, sinphi, false)
}

/// [`pressure_table`], or with `cap` the table of the cap of a blunted tip ([`hemisphere_table`]), which keeps the power law below Mach 1.2: Hoerner's low-speed
/// forebody drag of an ellipsoid ([`ellipsoid_subsonic_cd`]) is that of a whole head on a cylinder, whose pressure recovers over the rear of the head, and not of the
/// cap of a cone that ends at its tangent point (the blunted 22 degree cone of NASA TN D-1958 is flown below Mach 1.03 in the scorecard and its axial force is 4 error
/// units worse with Hoerner's value in the cap).
fn memoised_table(shape: Option<NoseShape>, fineness: f64, sinphi: f64, cap: bool) -> Table {
    // The table is a pure function of its three inputs and costs a millisecond or so (a few hundred cone flows); a sweep or Monte
    // Carlo run that rebuilds the same nose gets it from the memo.
    static MEMO: OnceLock<Mutex<HashMap<(u8, u64, u64), Table>>> = OnceLock::new();
    let key = (if cap { u8::MAX - 1 } else { shape.map_or(u8::MAX, |s| s as u8) }, fineness.to_bits(), sinphi.to_bits());
    let memo = MEMO.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(t) = memo.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return t.clone();
    }
    let table = build_pressure_table(shape, fineness, sinphi, cap);
    let mut m = memo.lock().unwrap_or_else(PoisonError::into_inner);
    if m.len() >= MEMO_LIMIT {
        m.clear();
    }
    m.insert(key, table.clone());
    table
}

/// Noses kept in the memo of [`pressure_table`] (a table is about a kilobyte).
const MEMO_LIMIT: usize = 512;

fn build_pressure_table(shape: Option<NoseShape>, fineness: f64, sinphi: f64, cap: bool) -> Table {
    let extrapolate = |t: Table| {
        let log4 = (fineness + 1.0).ln() / 4f64.ln();
        Table(
            t.0.iter()
                .map(|&(m, v)| {
                    let stag = blunt_cd(m);
                    (m, stag * (v / stag).powf(log4))
                })
                .collect(),
        )
    };
    let half_angle = sinphi.clamp(0.0, 1.0).asin();
    let (profile, rise) = match shape {
        None | Some(NoseShape::Conical) => (Some(Profile::Cone), STONEY_CONE),
        Some(NoseShape::TangentOgive) => (Some(Profile::TangentOgive), STONEY_PARABOLA),
        Some(NoseShape::Parabolic) => (Some(Profile::Parabolic(0.5)), STONEY_HALF_PARABOLA),
        Some(NoseShape::VonKarman) => (Some(Profile::VonKarman), STONEY_VON_KARMAN),
        Some(NoseShape::Elliptical) => (None, STONEY_ELLIPSOID),
    };
    let theory = |m: f64| match profile? {
        Profile::Cone => nose_cd(Profile::Cone, 0.5 / half_angle.tan().max(1e-9), m),
        p => nose_cd(p, fineness, m),
    };
    let floor = if profile == Some(Profile::Cone) { 0.0 } else { MIN_MACH_OVER_FINENESS * fineness };
    // the theory values from the highest Mach number down to the first one at which it does not apply (or falls below the floor)
    let mut valid: Vec<(f64, f64)> = Vec::new();
    for &m in THEORY_MACH.iter().rev().filter(|&&m| m >= floor) {
        match theory(m).filter(|v| v.is_finite()) {
            Some(v) => valid.push((m, v)),
            None => break,
        }
    }
    valid.reverse();
    let mut table = match valid.first() {
        Some(&(m_t, cd_t)) => {
            let data = static_table(rise);
            let scale = cd_t / data.at(m_t).max(1e-9);
            let shift = if profile == Some(Profile::Cone) { 0.0 } else { 0.05 * ((fineness - 3.0) / 2.0).clamp(0.0, 1.0) };
            let mut pts: Vec<(f64, f64)> = rise.iter().filter(|p| p.0 + shift < m_t - 1e-9).map(|&(m, v)| (m + shift, v * scale)).collect();
            pts.extend(valid);
            Table(pts)
        }
        None => extrapolate(static_table(rise)),
    };
    if shape == Some(NoseShape::Elliptical) && !cap {
        // An ellipsoid has no data below Mach 1.2 and the power law fitted to it ran from Mach 0 (`a M^b`, 0.24 at Mach 0.5 for a hemisphere, 0.02-0.1 for
        // the commonest plastic noses): the subsonic value is Hoerner's measurement instead, a straight line to Stoney's curve at Mach 1.2.
        let first = table.0[0];
        let c0 = ellipsoid_subsonic_cd(fineness).max(0.8 * sinphi * sinphi);
        let mut pts = vec![(0.0, c0), (ELLIPSOID_SUBSONIC_TOP, c0)];
        pts.extend(table.0.into_iter().filter(|p| p.0 >= first.0));
        return Table(pts);
    }
    // Subsonic region: Cd = a M^b + Cd(0) when the first tabulated value is not ~0.
    let (min, min_v) = table.0[0];
    if min_v >= 0.001 {
        let cd0 = 0.8 * sinphi * sinphi;
        let min_deriv = (table.at(min + 0.01) - min_v) / 0.01;
        if cd0 < min_v - 0.01 && min_deriv > 0.01 {
            let b = min * min_deriv / (min_v - cd0);
            let a = (min_v - cd0) / min.powf(b);
            let mut sub = Vec::new();
            let mut i = 0;
            while f64::from(i) * 0.05 < min {
                let m = f64::from(i) * 0.05;
                sub.push((m, a * m.powf(b) + cd0));
                i += 1;
            }
            sub.extend(table.0);
            table = Table(sub);
        }
    }
    table
}

// ---------------------------------------------------------------------------------------------
// Spherically blunted nose tips. **Own estimate** (no published correlation was found for a blunt rocket-nose tip; see
// `docs/aero-references.md`): the nose's pressure drag on its base area is the sharp profile's drag and the drag of a
// hemispherical cap on its own frontal area, weighted by the areas they act on.
// ---------------------------------------------------------------------------------------------

/// Stagnation pressure coefficient behind a normal shock, `Cp_max = (2 / (gamma M^2)) (p02/p1 - 1)` with the Rayleigh pitot
/// ratio `p02/p1 = [(gamma+1)^2 M^2 / (4 gamma M^2 - 2 (gamma-1))]^(gamma/(gamma-1)) (1 - gamma + 2 gamma M^2)/(gamma+1)`
/// (Anderson, *Hypersonic and High-Temperature Gas Dynamics*, eq. 3.16-3.18; NACA Rep. 1135 eq. 100). Valid for `M >= 1`
/// (1.2756 at Mach 1, 1.8381 at Mach 25, 1.839 as `M` tends to infinity).
pub(super) fn cp_max(m: f64) -> f64 {
    const G: f64 = 1.4;
    let m2 = m * m;
    let pitot = ((G + 1.0).powi(2) * m2 / (4.0 * G * m2 - 2.0 * (G - 1.0))).powf(G / (G - 1.0)) * ((1.0 - G + 2.0 * G * m2) / (G + 1.0));
    2.0 / (G * m2) * (pitot - 1.0)
}

/// The nose table of a hemispherical nose (an elliptical nose of length `R`, `L/D = 1/2`) as the build-up gives it: the subsonic
/// drag of a hemisphere has the same provenance as every other nose's.
pub(super) fn hemisphere_table() -> Table {
    // `body_calc`'s sin(phi) for an elliptical nose at 0.99 L, in units of R = L.
    let r = (1.0 - (1.0 - 0.99f64).powi(2)).sqrt();
    let sinphi = (1.0 - r) / (1.0 - r).hypot(0.01);
    memoised_table(Some(NoseShape::Elliptical), 0.5, sinphi, true)
}

/// Drag coefficient of a hemispherical cap on its own frontal area at Mach `m`. At `M >= 1` the modified Newtonian value
/// `Cp_max / 2`: the pressure `Cp = Cp_max cos^2(phi)` (Lees; Anderson eq. 3.15) on the hemisphere, whose axial force on its
/// frontal area is `2 Cp_max integral of cos^3(phi) sin(phi) d phi = Cp_max / 2` (hemisphere `0..pi/2`). Below Mach 1 the table
/// of a hemispherical nose (`hemisphere`, see [`hemisphere_table`]) up to Mach 0.95; between 0.95 and 1 the two are joined by
/// linear interpolation over that 0.05 step, the way [`blunt_cd`] samples the stagnation drag every 0.05 Mach and interpolates.
pub(super) fn cap_cd(m: f64, hemisphere: &Table) -> f64 {
    const JOIN: f64 = 0.95;
    let newton = |m: f64| 0.5 * cp_max(m);
    if m >= 1.0 {
        newton(m)
    } else if m <= JOIN {
        hemisphere.at(m)
    } else {
        let below = hemisphere.at(JOIN);
        below + (m - JOIN) / (1.0 - JOIN) * (newton(1.0) - below)
    }
}

/// Pressure drag coefficient of a blunted nose on its base area: `CD_sharp (1 - k^2) + CD_cap k^2` with `k = r_n / R` the tip
/// radius over the base radius. The cap's own frontal area is `k^2` of the base area; the sharp profile's drag acts on the rest.
pub(super) fn blunt_nose_cd(sharp: f64, cap: f64, tip_ratio: f64) -> f64 {
    let w = tip_ratio * tip_ratio;
    sharp * (1.0 - w) + cap * w
}

// ---------------------------------------------------------------------------------------------
// Skin friction: Blasius laminar and Prandtl-Schlichting turbulent flat-plate laws (Schlichting; Niskanen 2009 section 3.4.2).
// ---------------------------------------------------------------------------------------------

/// Flat-plate skin friction coefficient at length-Reynolds number `re` including the
/// compressibility correction. With `perfect_finish` the laminar-to-turbulent transition is
/// modelled (laminar below Re 5.39e5, `1/(1.5 ln Re - 5.6)^2 - 1700/Re` above) and the
/// compressibility factor goes from the laminar one (Re <= 1e6) to the turbulent one (Re >= 3e6) linearly in Re;
/// otherwise the fully turbulent formula is used with the turbulent factor.
///
/// The factors are Barrowman's (1967, section 4.12-4.13) after Hoerner: laminar, unchanged in subsonic flow and `(1 + 0.045 M^2)^-1/4` in supersonic flow (eq. 4-11);
/// turbulent, `1 - 0.1 M^2` in subsonic flow (4-9, which prints 0.09) and `(1 + 0.15 M^2)^-0.58` in supersonic flow (4-12, no heat transfer); linear in Mach number between 0.9 and 1.1.
/// (Before the 2026-12 fix the smooth branch applied the *laminar* supersonic factor to the turbulent coefficient above Re 3e6, as OpenRocket's friction code does: 21, 34 and 44 %
/// too little friction at Mach 2, 3 and 4.)
#[cfg(test)]
pub(super) fn skin_cf(re: f64, mach: f64, perfect: bool) -> f64 {
    SkinMach::new(mach, perfect).cf(re)
}

/// The part of [`skin_cf`] that depends on the Mach number alone, worked out once for the several surfaces of one drag evaluation.
#[derive(Clone, Copy)]
pub(super) struct SkinMach {
    perfect: bool,
    turbulent_factor: f64,
    laminar_factor: f64,
}

impl SkinMach {
    pub(super) fn new(mach: f64, perfect: bool) -> Self {
        let blend = |subsonic: f64, supersonic: f64| {
            if mach < 0.9 {
                subsonic
            } else if mach < 1.1 {
                supersonic * (mach - 0.9) / 0.2 + subsonic * (1.1 - mach) / 0.2
            } else {
                supersonic
            }
        };
        let turbulent_factor = blend(1.0 - 0.1 * mach * mach, 1.0 / (1.0 + 0.15 * mach * mach).powf(0.58));
        let laminar_factor = if perfect { blend(1.0, 1.0 / (1.0 + 0.045 * mach * mach).powf(0.25)) } else { 0.0 };
        Self { perfect, turbulent_factor, laminar_factor }
    }

    /// The compressibility factor of the turbulent friction coefficient at this Mach number.
    pub(super) fn turbulent(&self) -> f64 {
        self.turbulent_factor
    }

    /// [`skin_cf`] at Reynolds number `re`.
    pub(super) fn cf(&self, re: f64) -> f64 {
        if !self.perfect {
            let cf = if re < 1e4 { 1.48e-2 } else { 1.0 / (1.5 * re.ln() - 5.6).powi(2) };
            return cf * self.turbulent_factor;
        }
        let cf = if re < 1e4 {
            1.33e-2
        } else if re < 5.39e5 {
            1.328 / re.sqrt()
        } else {
            1.0 / (1.5 * re.ln() - 5.6).powi(2) - 1700.0 / re
        };
        let turbulent = ((re - 1e6) / 2e6).clamp(0.0, 1.0);
        cf * (self.laminar_factor + (self.turbulent_factor - self.laminar_factor) * turbulent)
    }
}

/// Compressibility factor applied to the roughness-limited skin friction.
pub(super) fn roughness_correction(mach: f64) -> f64 {
    if mach < 0.9 {
        1.0 - 0.1 * mach * mach
    } else if mach > 1.1 {
        1.0 / (1.0 + 0.18 * mach * mach)
    } else {
        let c1 = 1.0 - 0.1 * 0.81;
        let c2 = 1.0 / (1.0 + 0.18 * 1.21);
        c2 * (mach - 0.9) / 0.2 + c1 * (1.1 - mach) / 0.2
    }
}
