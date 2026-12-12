//! Second-order shock-expansion pressure drag of curved nose profiles (Syvertson and Dennis, NACA Rep. 1328).

use std::f64::consts::PI;

use super::carry_over::cone_cna;
use super::cone::{cone_cp, cone_flow, max_cone_angle, ConeCurve, GAMMA, GM1, G_RATIO};

/// Prandtl-Meyer angle (rad).
pub(super) fn prandtl_meyer(m: f64) -> f64 {
    let k = ((GAMMA + 1.0) / GM1).sqrt();
    let b = (m * m - 1.0).max(0.0).sqrt();
    k * (b / k).atan() - b.atan()
}

/// Mach number of Prandtl-Meyer angle `nu`, Newton from the Mach number `from` at or below it; `None` beyond the vacuum limit.
pub(super) fn mach_from_prandtl_meyer(nu: f64, from: f64) -> Option<f64> {
    if nu >= 0.5 * PI * (((GAMMA + 1.0) / GM1).sqrt() - 1.0) - 1e-9 {
        return None;
    }
    let mut m = from.max(1.0 + 1e-6);
    for _ in 0..40 {
        let d = (m * m - 1.0).sqrt() / (m * (1.0 + 0.5 * GM1 * m * m));
        let next = (m - (prandtl_meyer(m) - nu) / d).max(1.0 + 1e-9);
        if (next - m).abs() < 1e-12 * m {
            return Some(next);
        }
        m = next;
    }
    Some(m)
}

/// Stagnation-to-static pressure ratio at Mach `m`.
pub(super) fn total_over_static(m: f64) -> f64 {
    (1.0 + 0.5 * GM1 * m * m).powf(G_RATIO)
}

/// One-dimensional area ratio `Omega(M)` (NACA Report 1328 eq. B17).
pub(super) fn omega(m: f64) -> f64 {
    ((1.0 + 0.5 * GM1 * m * m) / (0.5 * (GAMMA + 1.0))).powf((GAMMA + 1.0) / (2.0 * GM1)) / m
}

/// Sharp-nose profile families of the second-order method.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::aero) enum Profile {
    Cone,
    TangentOgive,
    /// Von Karman (Haack LD, `C = 0`).
    VonKarman,
    /// Parabolic series `r/R = (2 u - k u^2)/(2 - k)`.
    Parabolic(f64),
}

/// Profile in body diameters (`D = 1`, base radius 1/2, length `f`) as a function of a parameter `p` in `(0, 1]`.
pub(super) struct Shape {
    pub(super) profile: Profile,
    pub(super) len: f64,
    /// Tangent-ogive radius.
    pub(super) rho: f64,
}

impl Shape {
    pub(super) fn new(profile: Profile, fineness: f64) -> Shape {
        let (r, l) = (0.5, fineness);
        Shape { profile, len: l, rho: (r * r + l * l) / (2.0 * r) }
    }

    /// `(x, r, slope dr/dx)` at parameter `p`.
    pub(super) fn at(&self, p: f64) -> (f64, f64, f64) {
        let (r_b, l) = (0.5, self.len);
        match self.profile {
            Profile::Cone => (p * l, p * r_b, r_b / l),
            Profile::TangentOgive => {
                let x = p * l;
                let c = (self.rho * self.rho - (l - x) * (l - x)).max(0.0).sqrt();
                (x, c + r_b - self.rho, (l - x) / c.max(1e-300))
            }
            Profile::VonKarman => {
                let th = PI * p;
                let g = (th - 0.5 * (2.0 * th).sin()).max(0.0);
                (0.5 * l * (1.0 - th.cos()), r_b * (g / PI).sqrt(), 2.0 * r_b / (l * PI.sqrt()) * th.sin() / g.sqrt().max(1e-300))
            }
            Profile::Parabolic(k) => (p * l, r_b * (2.0 * p - k * p * p) / (2.0 - k), r_b / l * (2.0 - 2.0 * k * p) / (2.0 - k)),
        }
    }

    /// Parameter at which the slope falls to `tan(angle)` (slopes fall monotonically with `p`); 0 if the vertex slope is below.
    pub(super) fn slope_parameter(&self, angle: f64) -> f64 {
        let t = angle.tan();
        if self.at(1e-9).2 <= t {
            return 0.0;
        }
        let (mut lo, mut hi) = (1e-9, 1.0);
        for _ in 0..50 {
            let mid = 0.5 * (lo + hi);
            if self.at(mid).2 > t {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    }
}

/// Number of strips of the pressure integral.
pub(super) const STRIPS: usize = 16;
/// Largest vertex-cone angle used as a fraction of the detachment angle.
pub(super) const CAP_FRACTION: f64 = 0.9;
/// Largest vertex-cone angle (rad): a steeper tip (the von Karman and low-fineness profiles) is started at the station of this slope.
pub(super) const MAX_VERTEX_ANGLE: f64 = 0.44;
/// Smallest surface Mach number of the vertex cone, and of an uncapped one; below it the expansion starts nearly sonic and misses Stoney's Mach 1.2-1.3 data by 10-20 %.
pub(super) const MIN_VERTEX_MACH: f64 = 1.05;
pub(super) const MIN_FAN_MACH: f64 = 1.15;
/// Largest share of the base area allowed inside a capped start (where the vertex cone stands in for the steep tip).
pub(super) const MAX_TIP_AREA: f64 = 0.06;
/// Surface slopes below this (rad) carry the free-stream pressure of the tangent cone.
pub(super) const FLAT: f64 = 2e-4;

/// Surface pressure of a sharp nose by the second-order shock-expansion method: the pressure coefficient of the vertex cone
/// inside the starting station and `(x / L, Cp, r^2 / R^2 at the aft end of the strip)` of each strip of the profile.
pub(super) struct Distribution {
    /// `r0^2 / R^2` of the part inside the start and its (vertex cone) pressure coefficient.
    pub(super) tip: (f64, f64),
    pub(super) strips: Vec<(f64, f64, f64)>,
    /// The carry-over `(a, g2)` of [`carry_over`] for a cylinder behind this nose, from the loading carried down the same elements; `None` where the
    /// expansion onto the cylinder does not come below the free-stream pressure.
    pub(super) carry: Option<(f64, f64)>,
}

/// Mach number at which the isentropic static pressure is `p` for the total pressure `p_t`.
pub(super) fn mach_from_pressure(p_t: f64, p: f64) -> f64 {
    (((p_t / p).powf(1.0 / G_RATIO) - 1.0) / (0.5 * GM1)).max(0.0).sqrt()
}

/// The pressure distribution of [`nose_cd`]; `None` when no attached supersonic vertex cone exists.
/// Tangent elements (NACA Rep. 1328, Fig. 1): `p = p_c - (p_c - p_2) exp(-eta)`, eqs. 7-10.
/// When `with_carry` is false only the zero-alpha pressure strips are computed (skipping yawing-cone lift solves).
pub(super) fn distribution(profile: Profile, fineness: f64, m: f64, with_carry: bool) -> Option<Distribution> {
    let shape = Shape::new(profile, fineness);
    // vertex cone: the tangent at the vertex, capped where the surface flow of the cone stops being supersonic by a margin (the
    // expansion fan needs a Mach number above one) or the cone is near detachment
    let vertex_slope = shape.at(1e-9).2.atan();
    let ceiling = if vertex_slope > 0.2 { vertex_slope.min(MAX_VERTEX_ANGLE).min(CAP_FRACTION * max_cone_angle(m)) } else { vertex_slope };
    let cones = ConeCurve::new(m, ceiling)?;
    let cap = cones.angle_at_surface_mach(MIN_VERTEX_MACH).map_or(ceiling, |a| a.min(ceiling));
    let p0 = shape.slope_parameter(cap);
    let (x0, r0, slope0) = shape.at(p0.max(1e-9));
    let d_v = if p0 > 0.0 { slope0.atan() } else { cap };
    let (p_v, m_v) = cones.at(d_v);
    let r_base = 0.5;
    let t0 = (r0 / r_base) * (r0 / r_base);
    // a profile that starts at its vertex needs a vertex cone with supersonic surface flow; a steep one is started further down,
    // which is only acceptable where the part inside the start is small
    let capped = d_v < vertex_slope - 1e-6;
    if m_v < MIN_VERTEX_MACH - 1e-3 || (!capped && m_v < MIN_FAN_MACH) || (capped && t0 > MAX_TIP_AREA) {
        return None;
    }
    let cp_of = |p: f64| 2.0 * (p - 1.0) / (GAMMA * m * m);
    // the surface streamline passes the shock at the vertex: its total pressure is that of the vertex cone surface
    let p_t = p_v * total_over_static(m_v);
    // tangent points: the vertex, then the middle of each strip (strips graded towards the vertex, where the profile changes fastest)
    let q = |j: f64| p0 + (1.0 - p0) * (j / STRIPS as f64).powf(1.4);
    let mut tangents: Vec<(f64, f64, f64)> = vec![(x0, r0, d_v)];
    for i in 0..STRIPS {
        let (x, r, slope) = shape.at(0.5 * (q(i as f64) + q(i as f64 + 1.0)));
        tangents.push((x, r, slope.atan().min(d_v)));
    }
    // corner k joins the tangent lines of elements k - 1 and k
    let corner = |k: usize| {
        let ((xa, ra, da), (xb, rb, db)) = (tangents[k - 1], tangents[k]);
        let (ta, tb) = (da.tan(), db.tan());
        let x = if (ta - tb).abs() < 1e-12 { 0.5 * (xa + xb) } else { ((rb - ra) + ta * xa - tb * xb) / (ta - tb) };
        (x, ra + ta * (x - xa))
    };
    let mut out = Distribution { tip: (t0, cp_of(p_v)), strips: Vec::with_capacity(STRIPS), carry: None };
    // the loading of the inclined body (eq. 19): `tan d (dCN/dalpha)|tcx` of the tangent cone, relaxing from the value behind each corner with the
    let cna_pts = if with_carry { cones.cna_table() } else { Vec::new() };
    let cone_loading = |d: f64| {
        if !with_carry {
            return 0.0;
        }
        let cna = if let Some(&(t0, c0)) = cna_pts.first() {
            if d <= t0 {
                let r = d / t0;
                2.0 - (2.0 - c0) * r * r
            } else {
                let i = cna_pts.partition_point(|p| p.0 <= d).clamp(1, cna_pts.len() - 1);
                let ((a, ca), (b, cb)) = (cna_pts[i - 1], cna_pts[i]);
                ca + (cb - ca) * ((d - a) / (b - a)).clamp(0.0, 1.0)
            }
        } else {
            cone_cna(m, d)
        };
        d.tan() * cna
    };
    let lambda = |p: f64, mach: f64| GAMMA * p * mach * mach / (mach * mach - 1.0).sqrt();
    let b = |p: f64, mach: f64| GAMMA * p * mach * mach / (2.0 * (mach * mach - 1.0));
    // end-of-element state: pressure, gradient dp/ds, loading
    let (mut p_end, mut g_end, mut lam_end) = (p_v, 0.0, cone_loading(d_v));
    let mut d_prev = d_v;
    for k in 1..tangents.len() {
        let (xt, _, d) = tangents[k];
        let (xc, rc) = corner(k);
        // behind the corner
        let m_1 = mach_from_pressure(p_t, p_end);
        let nu_2 = prandtl_meyer(m_1) + (d_prev - d).max(0.0);
        let m_2 = mach_from_prandtl_meyer(nu_2, m_1)?;
        let p_2 = p_t / total_over_static(m_2);
        let (b_1, b_2, o_1, o_2) = (b(p_end, m_1), b(p_2, m_2), omega(m_1), omega(m_2));
        let g_2 = b_2 / rc * (o_1 / o_2 * d_prev.sin() - d.sin()) + b_2 / b_1 * (o_1 / o_2) * g_end;
        let lam_2 = if with_carry { lambda(p_2, m_2) / lambda(p_end, m_1) * lam_end } else { 0.0 };
        let p_c = if d < FLAT { 1.0 } else { cones.at(d).0 };
        // the last element runs to the base
        let x_end = if k + 1 < tangents.len() { corner(k + 1).0 } else { fineness };
        let s_t = ((xt - xc) / d.cos()).max(0.0);
        let s_e = ((x_end - xc) / d.cos()).max(0.0);
        let (p_t_k, p_e, g_e, decay) = if p_c > p_2 && g_2 > 0.0 {
            let rate = g_2 / (p_c - p_2);
            let decay = (-rate * s_e).exp();
            (p_c - (p_c - p_2) * (-rate * s_t).exp(), p_c - (p_c - p_2) * decay, g_2 * decay, decay)
        } else {
            (p_2, p_2, 0.0, 1.0)
        };
        let (_, r_b, _) = shape.at(q(k as f64));
        out.strips.push((xt / fineness, cp_of(p_t_k), (r_b / r_base) * (r_b / r_base)));
        let next_lam = if with_carry { (1.0 - decay) * cone_loading(d) + decay * lam_2 } else { 0.0 };
        (p_end, g_end, lam_end, d_prev) = (p_e, g_e, next_lam, d);
    }
    if with_carry {
        // Cylinder behind: one more corner onto `d = 0`, loading decays as `exp(-eta)`; per calibre `(2 pi/A_B) Lambda r = 4 Lambda`, so `a g2 exp(-g2 s)` with `a = 4 Lambda/g2`.
        let m_1 = mach_from_pressure(p_t, p_end);
        out.carry = mach_from_prandtl_meyer(prandtl_meyer(m_1) + d_prev, m_1).and_then(|m_2| {
            let p_2 = p_t / total_over_static(m_2);
            let g_2 = b(p_2, m_2) / r_base * (omega(m_1) / omega(m_2) * d_prev.sin()) + b(p_2, m_2) / b(p_end, m_1) * (omega(m_1) / omega(m_2)) * g_end;
            let rate = g_2 / (1.0 - p_2);
            let lam = lambda(p_2, m_2) / lambda(p_end, m_1) * lam_end;
            (p_2 < 0.999 && rate > 0.0 && rate.is_finite() && lam.is_finite()).then_some((4.0 * lam / rate, rate))
        });
    }
    Some(out)
}

/// Pressure drag coefficient of the sharp nose on its base area, `integral of Cp d(r^2)/R^2`, by second-order shock expansion (cone: exact Taylor-Maccoll).
/// `None` with no attached vertex cone with supersonic surface flow.
pub(in crate::aero) fn nose_cd(profile: Profile, fineness: f64, m: f64) -> Option<f64> {
    if profile == Profile::Cone {
        // Exact Taylor-Maccoll where the cone flow is fully supersonic (Sims' Table 1 minimum Mach); between there and detachment the pressure rises steeply and the drag-rise data take over.
        let half_angle = (0.5 / fineness).atan();
        return match cone_flow(m, half_angle) {
            Some(c) => (c.surface_mach >= 1.0).then(|| c.cp(m)),
            None => cone_cp(m, half_angle),
        };
    }
    let d = distribution(profile, fineness, m, false)?;
    let mut prev = d.tip.0;
    let mut cd = d.tip.0 * d.tip.1;
    for &(_, cp, t) in &d.strips {
        cd += cp * (t - prev);
        prev = t;
    }
    Some(cd)
}
