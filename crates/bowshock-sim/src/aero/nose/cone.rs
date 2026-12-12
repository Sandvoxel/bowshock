//! The exact Taylor-Maccoll cone: surface pressure, CP and the largest attached cone angle.

use std::f64::consts::FRAC_PI_2;

/// Ratio of specific heats of air.
pub(super) const GAMMA: f64 = 1.4;
pub(super) const GM1: f64 = GAMMA - 1.0;
/// `gamma / (gamma - 1)`.
pub(super) const G_RATIO: f64 = GAMMA / GM1;

/// Taylor-Maccoll solution at the surface of a cone.
#[derive(Clone, Copy, Debug)]
pub(super) struct ConeFlow {
    /// Shock wave angle `beta` (rad).
    pub(super) shock_angle: f64,
    /// Mach number at the cone surface.
    pub surface_mach: f64,
    /// Surface pressure over the free-stream static pressure.
    pub p_ratio: f64,
}

impl ConeFlow {
    /// Surface pressure coefficient at free-stream Mach `m`.
    pub(super) fn cp(&self, m: f64) -> f64 {
        2.0 * (self.p_ratio - 1.0) / (GAMMA * m * m)
    }
}

/// Oblique-shock flow behind a shock of angle `beta`: (deflection, Mach number, `p2/p1`).
pub(super) fn oblique(m: f64, beta: f64) -> (f64, f64, f64) {
    let mn1 = m * beta.sin();
    let delta = (2.0 / beta.tan() * (mn1 * mn1 - 1.0) / (m * m * (GAMMA + (2.0 * beta).cos()) + 2.0)).atan();
    let mn2sq = (1.0 + 0.5 * GM1 * mn1 * mn1) / (GAMMA * mn1 * mn1 - 0.5 * GM1);
    (delta, mn2sq.sqrt() / (beta - delta).sin(), 1.0 + 2.0 * GAMMA / (GAMMA + 1.0) * (mn1 * mn1 - 1.0))
}

pub(super) fn rhs(th: f64, vr: f64, vt: f64) -> (f64, f64) {
    let k = 0.5 * GM1 * (1.0 - vr * vr - vt * vt);
    (vt, (vt * vt * vr - k * (2.0 * vr + vt / th.tan())) / (k - vt * vt))
}

pub(super) fn rk4(th: f64, y: (f64, f64), h: f64) -> (f64, f64) {
    let k1 = rhs(th, y.0, y.1);
    let k2 = rhs(th + 0.5 * h, y.0 + 0.5 * h * k1.0, y.1 + 0.5 * h * k1.1);
    let k3 = rhs(th + 0.5 * h, y.0 + 0.5 * h * k2.0, y.1 + 0.5 * h * k2.1);
    let k4 = rhs(th + h, y.0 + h * k3.0, y.1 + h * k3.1);
    (y.0 + h / 6.0 * (k1.0 + 2.0 * k2.0 + 2.0 * k3.0 + k4.0), y.1 + h / 6.0 * (k1.1 + 2.0 * k2.1 + 2.0 * k3.1 + k4.1))
}

/// Largest RK4 step (rad); the cone angle is located to a Newton-refined last step.
pub(super) const STEP: f64 = 0.012;

/// Integrates the conical flow behind a shock of angle `beta` to the surface: `(cone half angle, Vr at the surface,
/// oblique-shock p2/p1, oblique-shock M2)`. `None` when the integration meets a sonic line or does not reach the axis.
pub(super) fn integrate(m: f64, beta: f64) -> Option<(f64, f64, f64, f64)> {
    let (d, m2, p21) = oblique(m, beta);
    let a = 0.5 * GM1 * m2 * m2;
    let v = (a / (1.0 + a)).sqrt();
    let mut y = (v * (beta - d).cos(), -v * (beta - d).sin());
    let mut th = beta;
    // Near the Mach wave `k - Vt^2` is small, so the step grows from the distance to the shock (plus its offset from the Mach cone) up to `STEP`.
    let scale = (beta - (1.0 / m).asin()).max(1e-12);
    while th > 2e-3 {
        let h = -STEP.min(0.05 * (scale + beta - th));
        let yn = rk4(th, y, h);
        if !(yn.0.is_finite() && yn.1.is_finite()) {
            return None;
        }
        if yn.1 >= 0.0 {
            // Newton on the step length to the zero of Vt (secant start)
            let mut hs = h * y.1 / (y.1 - yn.1);
            let mut yf = rk4(th, y, hs);
            for _ in 0..3 {
                let r = rhs(th + hs, yf.0, yf.1);
                hs -= yf.1 / r.1;
                yf = rk4(th, y, hs);
            }
            return Some((th + hs, yf.0, p21, m2));
        }
        y = yn;
        th += h;
    }
    None
}

/// Taylor-Maccoll flow at the surface of a cone of half angle `half_angle` (rad) at Mach `m`, weak-shock branch. `None` when no
/// attached shock exists.
pub(super) fn cone_flow(m: f64, half_angle: f64) -> Option<ConeFlow> {
    if m <= 1.0 || half_angle <= 0.0 {
        return None;
    }
    let mu = (1.0 / m).asin();
    // Secant iteration on w = ln(beta - mu) against 1 / theta_c^2 (nearly linear in w); lo/hi bracket the target on the weak branch below detachment.
    let target = 1.0 / (half_angle * half_angle);
    let w_max = (FRAC_PI_2 - 1e-3 - mu).ln();
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    let mut w = (((mu * mu + (1.25 * half_angle).powi(2)).sqrt() - mu).max(1e-12).ln()).min(w_max);
    let mut last: Option<(f64, f64)> = None;
    let mut sol = None;
    for _ in 0..60 {
        let beta = mu + w.exp();
        let Some((th, vr, p21, m2)) = integrate(m, beta) else {
            // beyond the weak branch (sonic line): shrink the bracket from above
            hi = hi.min(w);
            w = if lo.is_finite() { 0.5 * (lo + hi) } else { w - 1.0 };
            continue;
        };
        let err = th - half_angle;
        if err.abs() < 1e-9 {
            sol = Some((beta, vr, p21, m2));
            break;
        }
        if err < 0.0 {
            lo = lo.max(w);
        } else {
            hi = hi.min(w);
        }
        // past the maximum: the cone angle falls while the shock angle rises
        if let Some((wp, tp)) = last {
            if w > wp && th < tp && err < 0.0 {
                return None;
            }
        }
        let g = 1.0 / (th * th) - target;
        let mut next = match last {
            Some((wp, tp)) if (th - tp).abs() > 1e-15 && (w - wp).abs() > 1e-15 => {
                let gp = 1.0 / (tp * tp) - target;
                w - g * (w - wp) / (g - gp)
            }
            _ => w + g / 65.0,
        };
        last = Some((w, th));
        if !(next > lo && next < hi) || !next.is_finite() {
            next = if lo.is_finite() && hi.is_finite() {
                0.5 * (lo + hi)
            } else if hi.is_finite() {
                hi - 1.0
            } else {
                lo + 0.5
            };
        }
        if next >= w_max {
            return None;
        }
        w = next;
    }
    let (beta, vr, p21, m2) = sol?;
    let t_t0 = 1.0 - vr * vr;
    let p02_p1 = p21 * (1.0 + 0.5 * GM1 * m2 * m2).powf(G_RATIO);
    Some(ConeFlow { shock_angle: beta, surface_mach: (vr * vr / (0.5 * GM1 * t_t0)).sqrt(), p_ratio: p02_p1 * t_t0.powf(G_RATIO) })
}

/// Cone angles (rad) below which `ln(beta - mu)` < about -20 and shooting loses precision; the slender-cone relation scaled to the smallest exact cone applies.
pub(super) const SLENDER: f64 = 0.07;

/// Surface pressure coefficient of a cone at Mach `m`; `None` when the shock is detached. Cones too slender for the shooting use the slender-cone
/// `Cp = theta^2 (2 ln(2/(B theta)) - 1)` (Hayes and Probstein), scaled to join the smallest exact angle continuously.
pub(super) fn cone_cp(m: f64, half_angle: f64) -> Option<f64> {
    if let Some(c) = cone_flow(m, half_angle) {
        return Some(c.cp(m));
    }
    if half_angle >= SLENDER {
        return None;
    }
    let b = (m * m - 1.0).sqrt();
    let slender = |t: f64| t * t * (2.0 * (2.0 / (b * t)).ln() - 1.0);
    let mut t = half_angle;
    while t < 2.0 * SLENDER {
        t *= 1.5;
        if let Some(c) = cone_flow(m, t) {
            return Some(c.cp(m) * slender(half_angle) / slender(t));
        }
    }
    None
}

/// Surface pressure and Mach number of the cones of one free-stream Mach number against half angle, from one shock-angle sweep (cubic Hermite in `Cp / theta^2`)
/// for the tangent cones of a curved nose; below the smallest exact cone, the slender relation of [`cone_cp`].
pub(super) struct ConeCurve {
    pub(super) m: f64,
    /// `(theta, Cp / theta^2, surface Mach, shock_angle, p_ratio)` by increasing angle.
    pub(super) knots: Vec<(f64, f64, f64, f64, f64)>,
    /// Slope of `Cp / theta^2` and of the surface Mach number against theta at each knot.
    pub(super) slopes: Vec<(f64, f64)>,
}

impl ConeCurve {
    /// Sweep covering the cone angles up to `theta_max`; `None` if the shock of that cone is detached.
    pub(super) fn new(m: f64, theta_max: f64) -> Option<ConeCurve> {
        let mu = (1.0 / m).asin();
        let beta_of = |w: f64| mu + w.exp();
        let w_max = (FRAC_PI_2 - 1e-3 - mu).ln();
        let mut w = (((mu * mu + (1.25 * theta_max).powi(2)).sqrt() - mu).max(1e-12).ln()).min(w_max);
        // the first w whose cone is at least theta_max, stepping up from the estimate (or down if it is already past it)
        let mut prev: Option<(f64, f64)> = None;
        let mut w_hi = None;
        for _ in 0..40 {
            let th = integrate(m, beta_of(w)).map(|r| r.0);
            match th {
                Some(t) if t >= theta_max => {
                    // refine downwards while the cone is still large enough: the knots then reach theta_max from just above it
                    if prev.is_some() || t < 1.15 * theta_max {
                        w_hi = Some(w);
                        break;
                    }
                    w -= 0.25;
                }
                Some(t) => {
                    if let Some((wp, tp)) = prev {
                        if w > wp && t < tp {
                            return None;
                        }
                    }
                    prev = Some((w, t));
                    w += 0.25;
                }
                None => return None,
            }
            if w >= w_max {
                return None;
            }
        }
        let w_hi = w_hi?;
        let mut knots: Vec<(f64, f64, f64, f64, f64)> = Vec::with_capacity(10);
        for k in 0..10 {
            let beta = beta_of(w_hi - 0.55 * f64::from(k));
            let (th, vr, p21, m2) = integrate(m, beta)?;
            let t_t0 = 1.0 - vr * vr;
            let p_ratio = p21 * (1.0 + 0.5 * GM1 * m2 * m2).powf(G_RATIO) * t_t0.powf(G_RATIO);
            let cp = 2.0 * (p_ratio - 1.0) / (GAMMA * m * m);
            knots.push((th, cp / (th * th), (vr * vr / (0.5 * GM1 * t_t0)).sqrt(), beta, p_ratio));
        }
        knots.reverse();
        if knots.windows(2).any(|k| k[1].0 <= k[0].0 + 1e-6) {
            return None;
        }
        // centred slopes (one-sided at the ends)
        let n = knots.len();
        let slopes = (0..n)
            .map(|i| {
                let (a, b) = (knots[i.saturating_sub(1)], knots[(i + 1).min(n - 1)]);
                ((b.1 - a.1) / (b.0 - a.0), (b.2 - a.2) / (b.0 - a.0))
            })
            .collect();
        Some(ConeCurve { m, knots, slopes })
    }

    /// Largest cone angle whose surface Mach number is at least `mach` (the surface Mach number falls with the angle); `None`
    /// when even the largest cone of the sweep keeps it above `mach`.
    pub(super) fn angle_at_surface_mach(&self, mach: f64) -> Option<f64> {
        let i = self.knots.iter().position(|k| k.2 < mach)?;
        if i == 0 {
            return Some(self.knots[0].0);
        }
        let (a, b) = (self.knots[i - 1], self.knots[i]);
        Some(a.0 + (b.0 - a.0) * (a.2 - mach) / (a.2 - b.2))
    }

    /// `(p_surface / p_inf, surface Mach)` of the cone of half angle `theta` (rad), `theta <= theta_max`.
    pub(super) fn at(&self, theta: f64) -> (f64, f64) {
        let b = (self.m * self.m - 1.0).sqrt();
        let slender = |t: f64| 2.0 * (2.0 / (b * t)).ln() - 1.0;
        let first = self.knots[0];
        let (g, ms) = if theta < first.0 {
            (first.1 * slender(theta) / slender(first.0), first.2)
        } else {
            let i = self.knots.partition_point(|k| k.0 <= theta).clamp(1, self.knots.len() - 1);
            let (a, c) = (self.knots[i - 1], self.knots[i]);
            let h = c.0 - a.0;
            let t = (theta - a.0) / h;
            let (h00, h10, h01, h11) = ((1.0 + 2.0 * t) * (1.0 - t) * (1.0 - t), t * (1.0 - t) * (1.0 - t), t * t * (3.0 - 2.0 * t), t * t * (t - 1.0));
            let (sa, sc) = (self.slopes[i - 1], self.slopes[i]);
            (h00 * a.1 + h10 * h * sa.0 + h01 * c.1 + h11 * h * sc.0, h00 * a.2 + h10 * h * sa.1 + h01 * c.2 + h11 * h * sc.1)
        };
        (1.0 + 0.5 * GAMMA * self.m * self.m * g * theta * theta, ms)
    }

    /// Table of `(theta, yawing_cone_cna)` at each knot of this curve for O(1) lookup along tangent elements.
    pub(super) fn cna_table(&self) -> Vec<(f64, f64)> {
        self.knots.iter().filter_map(|&(th, _, _, beta, p_ratio)| yawing_cone_cna_from(self.m, th, beta, p_ratio).map(|c| (th, c))).collect()
    }
}

/// Largest half angle (rad) of a cone with an attached shock at Mach `m` (golden-section maximum of `theta_c(beta)`).
pub(super) fn max_cone_angle(m: f64) -> f64 {
    let mu = (1.0 / m).asin();
    let f = |b: f64| integrate(m, b).map_or(0.0, |r| r.0);
    let (mut a, mut c) = (mu + 1e-3, FRAC_PI_2 - 0.05);
    let phi = 0.5 * (5f64.sqrt() - 1.0);
    let (mut x1, mut x2) = (c - phi * (c - a), a + phi * (c - a));
    let (mut f1, mut f2) = (f(x1), f(x2));
    for _ in 0..22 {
        if f1 > f2 {
            c = x2;
            x2 = x1;
            f2 = f1;
            x1 = c - phi * (c - a);
            f1 = f(x1);
        } else {
            a = x1;
            x1 = x2;
            f1 = f2;
            x2 = a + phi * (c - a);
            f2 = f(x2);
        }
    }
    f1.max(f2)
}

/// Exact initial normal-force slope `(dCN/dalpha)|_{alpha=0}` per radian on the base area of a sharp cone of `half_angle` (rad) at Mach `m`
/// (Stone 1948; Sims, NASA SP-3007, 1964; NACA Rep. 1135 Chart 8); `None` when the conical shock is detached.
pub(super) fn yawing_cone_cna(m: f64, half_angle: f64) -> Option<f64> {
    if m <= 1.0 || half_angle <= 0.0 {
        return None;
    }
    if half_angle < SLENDER {
        let mut t = half_angle;
        while t < 2.0 * SLENDER {
            t *= 1.5;
            if let Some(c) = yawing_cone_cna_at(m, t) {
                let r = half_angle / t;
                return Some(2.0 - (2.0 - c) * r * r);
            }
        }
        return None;
    }
    yawing_cone_cna_at(m, half_angle)
}

fn yawing_cone_cna_at(m: f64, half_angle: f64) -> Option<f64> {
    let flow = cone_flow(m, half_angle)?;
    yawing_cone_cna_from(m, half_angle, flow.shock_angle, flow.p_ratio)
}

/// Exact Stone-Sims yawing-cone `dCN/dalpha` given the already-solved shock angle `beta` and surface pressure ratio `p_ratio`.
pub(super) fn yawing_cone_cna_from(m: f64, half_angle: f64, beta: f64, p_ratio: f64) -> Option<f64> {
    let a = 0.5 * GM1 * m * m;
    let v_inf = (a / (1.0 + a)).sqrt();
    let mn1 = m * beta.sin();
    let u0 = v_inf * beta.cos();
    let v1n0 = v_inf * beta.sin();
    let v2n0 = (GM1 / (GAMMA + 1.0)) * (1.0 - u0 * u0) / v1n0;
    let v0 = -v2n0;
    let (_, v0p) = rhs(beta, u0, v0);
    let ds_dmn = (4.0 * GAMMA * mn1 / (2.0 * GAMMA * mn1 * mn1 - GM1) - GAMMA * (2.0 / mn1 - 2.0 * GM1 * mn1 / (GM1 * mn1 * mn1 + 2.0))) / GM1;
    let init = |eps: f64| {
        let om = 1.0 - eps;
        let u2_s = v_inf * om * beta.sin();
        let v1n_1 = -v_inf * om * beta.cos();
        let v2n_1 = (-(GM1 / (GAMMA + 1.0)) * 2.0 * u0 * u2_s - v2n0 * v1n_1) / v1n0;
        let x = u2_s - eps * v0;
        let y = -v2n_1 - eps * v0p;
        let z = -v_inf * om + (eps / beta.sin()) * v0;
        let sig = ds_dmn * (-m * om * beta.cos());
        ([x, y, z], sig)
    };
    let (mut p0, sig0) = init(0.0);
    let (mut p1, sig1) = init(1.0);
    let (mut u, mut v) = (u0, v0);
    let deriv = |th: f64, u: f64, v: f64, vp: f64, p: [f64; 3], sig: f64| -> [f64; 3] {
        let c0sq = 0.5 * GM1 * (1.0 - u * u - v * v);
        let (sin_t, cot_t) = (th.sin(), 1.0 / th.tan());
        let [x, y, z] = p;
        let zp = (-(u + v * cot_t) * z - (u * x + v * y + (c0sq / GAMMA) * sig) / sin_t) / v;
        let f0 = 2.0 * u + v * cot_t + vp;
        let c1 = -GM1 * (u * x + v * y);
        let yp = (-c0sq * (2.0 * x + y * cot_t + z / sin_t) - c1 * f0 + v * (2.0 * u + 2.0 * vp) * y + v * v * x) / (c0sq - v * v);
        [y, yp, zp]
    };
    let step_all = |th: f64, st: (f64, f64, [f64; 3], [f64; 3]), h: f64| {
        let f = |t: f64, s: (f64, f64, [f64; 3], [f64; 3])| {
            let (du, dv) = rhs(t, s.0, s.1);
            (du, dv, deriv(t, s.0, s.1, dv, s.2, sig0), deriv(t, s.0, s.1, dv, s.3, sig1))
        };
        let add = |s: (f64, f64, [f64; 3], [f64; 3]), k: (f64, f64, [f64; 3], [f64; 3]), w: f64| {
            (
                s.0 + w * k.0,
                s.1 + w * k.1,
                [s.2[0] + w * k.2[0], s.2[1] + w * k.2[1], s.2[2] + w * k.2[2]],
                [s.3[0] + w * k.3[0], s.3[1] + w * k.3[1], s.3[2] + w * k.3[2]],
            )
        };
        let k1 = f(th, st);
        let k2 = f(th + 0.5 * h, add(st, k1, 0.5 * h));
        let k3 = f(th + 0.5 * h, add(st, k2, 0.5 * h));
        let k4 = f(th + h, add(st, k3, h));
        (
            st.0 + h / 6.0 * (k1.0 + 2.0 * k2.0 + 2.0 * k3.0 + k4.0),
            st.1 + h / 6.0 * (k1.1 + 2.0 * k2.1 + 2.0 * k3.1 + k4.1),
            std::array::from_fn(|j| st.2[j] + h / 6.0 * (k1.2[j] + 2.0 * k2.2[j] + 2.0 * k3.2[j] + k4.2[j])),
            std::array::from_fn(|j| st.3[j] + h / 6.0 * (k1.3[j] + 2.0 * k2.3[j] + 2.0 * k3.3[j] + k4.3[j])),
        )
    };
    let n: usize = 48;
    let th_end = half_angle + 1e-5 * (beta - half_angle);
    let h = (th_end - beta) / n as f64;
    let mut th = beta;
    for _ in 0..n {
        (u, v, p0, p1) = step_all(th, (u, v, p0, p1), h);
        th += h;
    }
    let denom = p1[1] - p0[1];
    if !denom.is_finite() || denom.abs() < 1e-15 {
        return None;
    }
    let eps = -p0[1] / denom;
    let x_c = p0[0] + eps * (p1[0] - p0[0]);
    let sig_c = sig0 + eps * (sig1 - sig0);
    let tau_c = (1.0 - u * u).max(1e-12);
    let pc_pert = -(2.0 * GAMMA / GM1) * (u * x_c / tau_c) - sig_c;
    let cna = -(p_ratio * pc_pert / half_angle.tan()) / (GAMMA * m * m);
    (cna.is_finite() && cna > 0.0).then_some(cna)
}
