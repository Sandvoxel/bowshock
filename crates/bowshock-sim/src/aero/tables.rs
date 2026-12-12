use super::nose::{nose_cd, Profile};
use crate::vehicle::NoseShape;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
// Tabulated data: zero-lift nose pressure drag of fineness-3 noses, NASA TR R-100 (Stoney 1961), Fig. 12.

type Pts = &'static [(f64, f64)];

// **Digitised from the printed figure** (TR R-100 Fig. 12(a), (b)): nose pressure drag `CD,N` on the base area against Mach number for fineness-3 noses, read
// at 600 dpi; reading uncertainty 0.004 in `CD,N` (0.02 on the rise at Mach 0.9-1.05); the same readings are in `tests/data/stoney_r100_fig12.csv`.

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
/// middle panel, configuration 59 (solid curve).
const STONEY_PARABOLA: Pts = &[
    (0.80, 0.000),
    (0.90, 0.000),
    (0.95, 0.002),
    (0.975, 0.010),
    (1.00, 0.036),
    (1.025, 0.068),
    (1.05, 0.088),
    (1.10, 0.106),
    (1.15, 0.115),
    (1.20, 0.117),
    (1.30, 0.114),
    (1.40, 0.111),
    (1.60, 0.107),
    (1.80, 0.107),
    (2.00, 0.108),
];
/// `1/2` parabola `r/R = (2 eta - eta^2/2)/(3/2)`, Fig. 12(a) middle panel, configuration 57 (long-dash curve).
const STONEY_HALF_PARABOLA: Pts = &[
    (0.80, 0.000),
    (0.85, 0.006),
    (0.90, 0.016),
    (0.95, 0.039),
    (0.975, 0.064),
    (1.00, 0.095),
    (1.025, 0.114),
    (1.05, 0.123),
    (1.07, 0.125),
    (1.10, 0.124),
    (1.15, 0.115),
    (1.20, 0.108),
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
/// Mach number up to which an ellipsoid keeps its low-speed pressure drag ([`ellipsoid_subsonic_cd`]; round-head critical Mach 0.65-0.7); to the first datum
/// of [`STONEY_ELLIPSOID`] (Mach 1.2) a straight-line rise (**own bridge**).
const ELLIPSOID_SUBSONIC_TOP: f64 = 0.8;

/// Subsonic forebody pressure drag of an elliptical head of fineness `f` on the cylinder's area (Hoerner 1965, p. 3-12, Fig. 20): hemisphere 0.01, `f = 1`
/// -0.05 (held at 0), flat face 0.8, blunter heads interpolated as Niskanen eq. B.9 (**own interpolation**).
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

/// Nose and shoulder pressure-drag table (Cd on `|A_aft - A_fore|` vs Mach): Taylor-Maccoll cones, second-order shock expansion (NACA Rep. 1328,
/// `nose::nose_cd`) where it applies, else TR R-100 fineness-3 data with an own fineness shift; `sinphi` the cone half-angle sine (`shape = None`).
pub(super) fn pressure_table(shape: Option<NoseShape>, fineness: f64, sinphi: f64) -> Table {
    memoised_table(shape, fineness, sinphi, false)
}

/// [`pressure_table`], or with `cap` the table of the cap of a blunted tip ([`hemisphere_table`]), which keeps the power law below Mach 1.2: Hoerner's
/// whole-head forebody drag ([`ellipsoid_subsonic_cd`]) does not apply to the cap of a cone that ends at its tangent point.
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
            let mut pts: Vec<(f64, f64)> = if profile == Some(Profile::Cone) && m_t > 1.15 {
                // A steeper cone stays detached past the 9.46 deg cone's M 1.07 peak: map STONEY_CONE's `[0.80, 1.07]` rise onto `[cd_80, cd_t]`
                // so it never drops below `0.8 sin^2(theta)` subsonically and never overshoots `cd_t` at M 1.07.
                const PEAK_M: f64 = 1.07;
                const V0: f64 = 0.020;
                const PEAK_CD: f64 = 0.164;
                let cd_80 = (0.8 * sinphi * sinphi).max(V0 * cd_t / PEAK_CD).min(cd_t);
                rise.iter()
                    .filter(|p| p.0 <= PEAK_M + 1e-9)
                    .map(|&(m, v)| {
                        let f = ((v - V0) / (PEAK_CD - V0)).clamp(0.0, 1.0);
                        (m, cd_80 + f * (cd_t - cd_80))
                    })
                    .collect()
            } else {
                let data = static_table(rise);
                let scale = cd_t / data.at(m_t).max(1e-9);
                rise.iter().filter(|p| p.0 < m_t - 1e-9).map(|&(m, v)| (m, v * scale)).collect()
            };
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

// Spherically blunted nose tips (**own estimate**, see `docs/aero-references.md`): the sharp profile's drag and a hemispherical cap's drag on its own frontal
// area, weighted by the areas they act on.

/// Stagnation pressure coefficient behind a normal shock, `Cp_max = (2 / (gamma M^2)) (p02/p1 - 1)` with the Rayleigh pitot ratio `p02/p1` (Anderson eq.
/// 3.16-3.18; NACA Rep. 1135 eq. 100). Valid for `M >= 1` (1.2756 at Mach 1, 1.839 as `M` tends to infinity).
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

/// Drag coefficient of a hemispherical cap on its own frontal area at Mach `m`: modified Newtonian `Cp_max / 2` at `M >= 1` (Lees; Anderson eq. 3.15); below
/// Mach 0.95 the hemisphere table ([`hemisphere_table`]), linearly joined across 0.95-1.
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

// Skin friction: Blasius laminar and Prandtl-Schlichting turbulent flat-plate laws (Schlichting; Niskanen 2009 section 3.4.2).

/// Flat-plate skin friction coefficient at length-Reynolds number `re` with compressibility correction (Barrowman 1967 s. 4.12-4.13 after Hoerner; linear in
/// Mach 0.9-1.1). `perfect_finish` models transition (laminar below Re 5.39e5, factor blended over Re 1e6-3e6), else fully turbulent.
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
