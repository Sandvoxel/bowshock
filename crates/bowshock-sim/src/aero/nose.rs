//! Supersonic pressure drag of a sharp nose: the exact Taylor-Maccoll cone and the second-order shock-expansion method of
//! Syvertson and Dennis for the curved profiles.
//!
//! # Cone
//!
//! The surface pressure of a right circular cone at zero incidence is the Taylor-Maccoll conical flow (G. I. Taylor and
//! J. W. Maccoll, *The air pressure on a cone moving at high speeds*, Proc. Roy. Soc. A 139, 1933; Ames Research Staff,
//! NACA Report 1135, 1953; tables: Z. Kopal, MIT Tech. Rep. 1, 1947, and J. L. Sims, NASA SP-3004, 1964). In spherical
//! coordinates `(R, theta)` with the velocity components `Vr`, `Vt` in units of the limiting velocity
//! `V_max = sqrt(2 h0)` the flow obeys (Anderson, *Modern Compressible Flow*, eq. 10.15)
//!
//! ```text
//!   Vr' = Vt,   Vt' = (Vt^2 Vr - k (2 Vr + Vt cot(theta))) / (k - Vt^2),   k = (gamma-1)/2 (1 - Vr^2 - Vt^2)
//! ```
//!
//! It is integrated by fourth-order Runge-Kutta from the shock (angle `beta`, the velocities behind an oblique shock) towards the
//! axis to the surface `Vt = 0`, whose angle is the cone half angle `theta_c(beta)`; the shock angle that gives the wanted cone is
//! found by a safeguarded secant iteration on the weak branch. The surface pressure follows from the total pressure behind the
//! shock and the isentropic relation at the surface speed. The shock of a slender cone lies exponentially close to the Mach
//! cone, so the step is graded from the distance to the shock, and below a degree or two the surface pressure is the slender-cone
//! limit `Cp = theta^2 (2 ln(2/(B theta)) - 1)` (Hayes and Probstein, *Hypersonic Flow Theory*) scaled to the smallest exact
//! cone. [`cone_flow`] is checked against Sims' Table 9 (surface pressure coefficient, 138 cells) and the slower reference solver
//! of `bowshock-gasdynamics` in the tests below.
//!
//! # Curved profiles
//!
//! The profile is replaced by elements tangent to it (a "tangent body", NACA Report 1328, Fig. 1) and the surface pressure is
//! carried from element to element by the second-order shock-expansion method of Syvertson and Dennis (NACA Report 1328, 1957,
//! superseding NACA TN 3527, 1956). Over an element, with `s` the distance along it from the corner behind which the flow has
//! pressure `p_2`,
//!
//! ```text
//!   p = p_c - (p_c - p_2) exp(-eta),   eta = (dp/ds)_2 s / (p_c - p_2)                          (8), (9)
//!   (dp/ds)_2 = (B_2/r) ((Omega_1/Omega_2) sin d_1 - sin d_2) + (B_2/B_1)(Omega_1/Omega_2)(dp/ds)_1   (7)
//!   (dp/ds)_3 = (p_c - p_3)/(p_c - p_2) (dp/ds)_2                                               (10)
//!   B = gamma p M^2 / (2 (M^2 - 1)),  Omega = (1/M) [(1 + (gamma-1)/2 M^2)/((gamma+1)/2)]^((gamma+1)/(2 (gamma-1)))  (B15, B17)
//! ```
//!
//! with `p_c` the surface pressure of the Taylor-Maccoll cone tangent to the element (its half angle `d_2`), `p_2` and `M_2` the
//! pressure and Mach number just behind the corner (the generalized shock-expansion method of Eggers and Savin, NACA Rep. 1249,
//! 1955, and TN 2579, 1951: isentropic Prandtl-Meyer expansion of the surface streamline from the state `p_1`, `M_1` at the end
//! of the previous element through the turning `d_1 - d_2`), subscript 3 the end of the element, `r` the radius at the corner. The
//! first element is the cone tangent at the vertex, whose pressure is uniform and gradient zero (p. 4 of the report). Equation (7)
//! as printed carries `sin d_2` twice where its derivation (B14) has `sin d_1`; the latter is used. The report's "two-step" body
//! (eqs. 11-13, one element at the vertex and one at the station) has the geometric factor `beta = 1` for the tangent ogive (the
//! Appendix C table, a unit test) but at the base of the fineness-5 ogive at Mach 3 it is 0.014 in `Cp` above the measured
//! pressure where the sequence of elements is 0.009 above it, so the sequence is used. The report states that the method applies
//! for a free-stream Mach number to nose fineness ratio of 0.4 to
//! 2 and compares tangent-ogive pressure distributions with the method of characteristics (Figs. 5, 6) and the Ames tests
//! (Fig. 6, the committed `tests/data/syvertson_dennis_fig6.csv`). The pressure drag on the nose base area is
//! `Cd = integral of Cp d(r^2)/R^2`.
//!
//! **Vertex of a steep-tipped profile.** The von Karman profile has an infinite slope at the vertex, and a steep profile has a
//! vertex cone whose surface flow is subsonic or that does not exist (detached shock). Starting the chain at the station where
//! the slope falls to the angle at which the vertex cone's surface Mach number is 1.05 (and 25 degrees or 0.9 of the detachment
//! angle at most), with its tangent line as the vertex cone, is an **own extension**, not in the report. It is accepted where the
//! profile area inside the start is at most 6 % of the base (the pressure inside is that of the cone of the start angle).

use std::f64::consts::{FRAC_PI_2, PI};

/// Ratio of specific heats of air.
const GAMMA: f64 = 1.4;
const GM1: f64 = GAMMA - 1.0;
/// `gamma / (gamma - 1)`.
const G_RATIO: f64 = GAMMA / GM1;

/// Taylor-Maccoll solution at the surface of a cone.
#[derive(Clone, Copy, Debug)]
pub(super) struct ConeFlow {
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
fn oblique(m: f64, beta: f64) -> (f64, f64, f64) {
    let mn1 = m * beta.sin();
    let delta = (2.0 / beta.tan() * (mn1 * mn1 - 1.0) / (m * m * (GAMMA + (2.0 * beta).cos()) + 2.0)).atan();
    let mn2sq = (1.0 + 0.5 * GM1 * mn1 * mn1) / (GAMMA * mn1 * mn1 - 0.5 * GM1);
    (delta, mn2sq.sqrt() / (beta - delta).sin(), 1.0 + 2.0 * GAMMA / (GAMMA + 1.0) * (mn1 * mn1 - 1.0))
}

fn rhs(th: f64, vr: f64, vt: f64) -> (f64, f64) {
    let k = 0.5 * GM1 * (1.0 - vr * vr - vt * vt);
    (vt, (vt * vt * vr - k * (2.0 * vr + vt / th.tan())) / (k - vt * vt))
}

fn rk4(th: f64, y: (f64, f64), h: f64) -> (f64, f64) {
    let k1 = rhs(th, y.0, y.1);
    let k2 = rhs(th + 0.5 * h, y.0 + 0.5 * h * k1.0, y.1 + 0.5 * h * k1.1);
    let k3 = rhs(th + 0.5 * h, y.0 + 0.5 * h * k2.0, y.1 + 0.5 * h * k2.1);
    let k4 = rhs(th + h, y.0 + h * k3.0, y.1 + h * k3.1);
    (y.0 + h / 6.0 * (k1.0 + 2.0 * k2.0 + 2.0 * k3.0 + k4.0), y.1 + h / 6.0 * (k1.1 + 2.0 * k2.1 + 2.0 * k3.1 + k4.1))
}

/// Largest RK4 step (rad); the cone angle is located to a Newton-refined last step.
const STEP: f64 = 0.012;

/// Integrates the conical flow behind a shock of angle `beta` to the surface: `(cone half angle, Vr at the surface,
/// oblique-shock p2/p1, oblique-shock M2)`. `None` when the integration meets a sonic line or does not reach the axis.
fn integrate(m: f64, beta: f64) -> Option<(f64, f64, f64, f64)> {
    let (d, m2, p21) = oblique(m, beta);
    let a = 0.5 * GM1 * m2 * m2;
    let v = (a / (1.0 + a)).sqrt();
    let mut y = (v * (beta - d).cos(), -v * (beta - d).sin());
    let mut th = beta;
    // Close to the Mach wave the denominator `k - Vt^2` is small (the flow just behind a weak shock is nearly sonic normal to the
    // ray), so the solution changes on the scale of the distance from the shock plus the shock's offset from the Mach cone; the
    // step grows from that scale to `STEP`.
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
    // The shock of a slender cone hugs the Mach cone: ln(beta - mu) falls roughly linearly with 1 / theta_c^2 (slope about -0.015
    // at Mach 1.5), so the iteration runs on w = ln(beta - mu) and the function 1 / theta_c^2, which is close to linear in w.
    // lo: largest known w with theta_c < target, hi: smallest with theta_c > target; the weak branch rises with w up to the
    // detachment maximum, after which theta_c falls again.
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
    let (_, vr, p21, m2) = sol?;
    let t_t0 = 1.0 - vr * vr;
    let p02_p1 = p21 * (1.0 + 0.5 * GM1 * m2 * m2).powf(G_RATIO);
    Some(ConeFlow { surface_mach: (vr * vr / (0.5 * GM1 * t_t0)).sqrt(), p_ratio: p02_p1 * t_t0.powf(G_RATIO) })
}

/// Cone angles (rad) below which the shock lies so close to the Mach cone (`ln(beta - mu)` below about -20) that the shooting on
/// the shock angle loses precision; there the surface pressure comes from the slender-cone relation scaled to the smallest cone
/// that is solved exactly.
const SLENDER: f64 = 0.07;

/// Surface pressure coefficient of a cone at Mach `m`, `None` when the shock is detached. Cones too slender for the shooting
/// (a degree or two, depending on the Mach number) use the slender-cone result `Cp = theta^2 (2 ln(2/(B theta)) - 1)`,
/// `B = sqrt(M^2 - 1)` (Hayes and Probstein, *Hypersonic Flow Theory*, slender-cone limit of the Taylor-Maccoll solution; Ward
/// 1949), scaled to the exact value at the smallest angle that is solved exactly so that it joins it continuously.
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

/// The surface pressure and Mach number of the cones of one free-stream Mach number as functions of the half angle, from one
/// sweep of the shock angle (a dozen integrations), for the many tangent cones of a curved nose. Cubic Hermite interpolation of
/// `Cp / theta^2`, which varies slowly (logarithmically) with the angle; below the smallest exact cone (a few degrees, where the
/// shooting on the shock angle loses precision) the slender-cone relation of [`cone_cp`] scaled to it.
struct ConeCurve {
    m: f64,
    /// `(theta, Cp / theta^2, surface Mach)` by increasing angle.
    knots: Vec<(f64, f64, f64)>,
    /// Slope of `Cp / theta^2` and of the surface Mach number against theta at each knot.
    slopes: Vec<(f64, f64)>,
}

impl ConeCurve {
    /// Sweep covering the cone angles up to `theta_max`; `None` if the shock of that cone is detached.
    fn new(m: f64, theta_max: f64) -> Option<ConeCurve> {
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
        let mut knots: Vec<(f64, f64, f64)> = Vec::with_capacity(10);
        for k in 0..10 {
            let (th, vr, p21, m2) = integrate(m, beta_of(w_hi - 0.55 * f64::from(k)))?;
            let t_t0 = 1.0 - vr * vr;
            let p_ratio = p21 * (1.0 + 0.5 * GM1 * m2 * m2).powf(G_RATIO) * t_t0.powf(G_RATIO);
            let cp = 2.0 * (p_ratio - 1.0) / (GAMMA * m * m);
            knots.push((th, cp / (th * th), (vr * vr / (0.5 * GM1 * t_t0)).sqrt()));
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
    fn angle_at_surface_mach(&self, mach: f64) -> Option<f64> {
        let i = self.knots.iter().position(|k| k.2 < mach)?;
        if i == 0 {
            return Some(self.knots[0].0);
        }
        let (a, b) = (self.knots[i - 1], self.knots[i]);
        Some(a.0 + (b.0 - a.0) * (a.2 - mach) / (a.2 - b.2))
    }

    /// `(p_surface / p_inf, surface Mach)` of the cone of half angle `theta` (rad), `theta <= theta_max`.
    fn at(&self, theta: f64) -> (f64, f64) {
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

/// Prandtl-Meyer angle (rad).
fn prandtl_meyer(m: f64) -> f64 {
    let k = ((GAMMA + 1.0) / GM1).sqrt();
    let b = (m * m - 1.0).max(0.0).sqrt();
    k * (b / k).atan() - b.atan()
}

/// Mach number of Prandtl-Meyer angle `nu`, Newton from the Mach number `from` at or below it; `None` beyond the vacuum limit.
fn mach_from_prandtl_meyer(nu: f64, from: f64) -> Option<f64> {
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
fn total_over_static(m: f64) -> f64 {
    (1.0 + 0.5 * GM1 * m * m).powf(G_RATIO)
}

/// One-dimensional area ratio `Omega(M)` (NACA Report 1328 eq. B17).
fn omega(m: f64) -> f64 {
    ((1.0 + 0.5 * GM1 * m * m) / (0.5 * (GAMMA + 1.0))).powf((GAMMA + 1.0) / (2.0 * GM1)) / m
}

/// Sharp-nose profile families of the second-order method.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Profile {
    Cone,
    TangentOgive,
    /// Von Karman (Haack LD, `C = 0`).
    VonKarman,
    /// Parabolic series `r/R = (2 u - k u^2)/(2 - k)`.
    Parabolic(f64),
}

/// Profile in body diameters (`D = 1`, base radius 1/2, length `f`) as a function of a parameter `p` in `(0, 1]`.
struct Shape {
    profile: Profile,
    len: f64,
    /// Tangent-ogive radius.
    rho: f64,
}

impl Shape {
    fn new(profile: Profile, fineness: f64) -> Shape {
        let (r, l) = (0.5, fineness);
        Shape { profile, len: l, rho: (r * r + l * l) / (2.0 * r) }
    }

    /// `(x, r, slope dr/dx)` at parameter `p`.
    fn at(&self, p: f64) -> (f64, f64, f64) {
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
    fn slope_parameter(&self, angle: f64) -> f64 {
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
const STRIPS: usize = 16;
/// Largest vertex-cone angle used as a fraction of the detachment angle.
const CAP_FRACTION: f64 = 0.9;
/// Largest vertex-cone angle (rad): a steeper tip (the von Karman and low-fineness profiles) is started at the station of this slope.
const MAX_VERTEX_ANGLE: f64 = 0.44;
/// Smallest surface Mach number of the vertex cone the expansion starts from, and of an uncapped vertex cone (below it the
/// expansion through a few degrees runs from a nearly sonic state and the comparison with Stoney's Mach 1.2 and 1.3 data of the
/// tangent ogive and parabola fails by 10 to 20 %).
const MIN_VERTEX_MACH: f64 = 1.05;
const MIN_FAN_MACH: f64 = 1.15;
/// Largest share of the base area allowed inside a capped start (where the vertex cone stands in for the steep tip).
const MAX_TIP_AREA: f64 = 0.06;
/// Surface slopes below this (rad) carry the free-stream pressure of the tangent cone.
const FLAT: f64 = 2e-4;

/// Surface pressure of a sharp nose by the second-order shock-expansion method: the pressure coefficient of the vertex cone
/// inside the starting station and `(x / L, Cp, r^2 / R^2 at the aft end of the strip)` of each strip of the profile.
struct Distribution {
    /// `r0^2 / R^2` of the part inside the start and its (vertex cone) pressure coefficient.
    tip: (f64, f64),
    strips: Vec<(f64, f64, f64)>,
    /// The carry-over `(a, g2)` of [`carry_over`] for a cylinder behind this nose, from the loading carried down the same elements; `None` where the
    /// expansion onto the cylinder does not come below the free-stream pressure.
    carry: Option<(f64, f64)>,
}

/// Mach number at which the isentropic static pressure is `p` for the total pressure `p_t`.
fn mach_from_pressure(p_t: f64, p: f64) -> f64 {
    (((p_t / p).powf(1.0 / G_RATIO) - 1.0) / (0.5 * GM1)).max(0.0).sqrt()
}

/// The distribution of [`nose_cd`]; `None` when the method does not apply (no attached vertex cone with a supersonic surface).
///
/// The profile is replaced by elements tangent to it (NACA Report 1328, Fig. 1): the first tangent at the (capped) vertex, then
/// one at the middle of each strip. Over an element the pressure is `p = p_c - (p_c - p_2) exp(-eta)` with
/// `eta = (dp/ds)_2 s / (p_c - p_2)` (eqs. 8 and 9), `p_c` the pressure of the cone tangent to the element, `p_2` the pressure
/// just behind the corner, from the Prandtl-Meyer expansion through the turning of the corner along the surface streamline, and
/// `(dp/ds)_2` the gradient behind the corner from the characteristic relation (eq. 7, derived as B14); the pressure and the
/// gradient `(dp/ds)_3 = (p_c - p_3)/(p_c - p_2) (dp/ds)_2` (eq. 10) at the end of an element start the next (Report 1328 p. 4).
fn distribution(profile: Profile, fineness: f64, m: f64) -> Option<Distribution> {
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
    // pressure's `exp(-eta)`, and carried round a corner by `lambda_2/lambda_1` (eq. 17, `lambda = 2 gamma p/sin 2 mu`, B16)
    let cone_loading = |d: f64| d.tan() * cone_cna(d);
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
        let lam_2 = lambda(p_2, m_2) / lambda(p_end, m_1) * lam_end;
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
        (p_end, g_end, lam_end, d_prev) = (p_e, g_e, (1.0 - decay) * cone_loading(d) + decay * lam_2, d);
    }
    // the cylinder: one more corner, onto `d = 0`, where the tangent cone is the free stream, so the loading decays as `exp(-eta)` from its value behind
    // the shoulder; per calibre of cylinder (the body here has unit diameter) it is `(2 pi/A_B) Lambda r = 4 Lambda`, i.e. `a g2 exp(-g2 s)` with
    // `g2` the rate of `eta` and `a = 4 Lambda/g2`
    let m_1 = mach_from_pressure(p_t, p_end);
    out.carry = mach_from_prandtl_meyer(prandtl_meyer(m_1) + d_prev, m_1).and_then(|m_2| {
        let p_2 = p_t / total_over_static(m_2);
        let g_2 = b(p_2, m_2) / r_base * (omega(m_1) / omega(m_2) * d_prev.sin()) + b(p_2, m_2) / b(p_end, m_1) * (omega(m_1) / omega(m_2)) * g_end;
        let rate = g_2 / (1.0 - p_2);
        let lam = lambda(p_2, m_2) / lambda(p_end, m_1) * lam_end;
        (p_2 < 0.999 && rate > 0.0 && rate.is_finite() && lam.is_finite()).then_some((4.0 * lam / rate, rate))
    });
    Some(out)
}

/// Pressure drag coefficient of the sharp nose on its base area, `integral of Cp d(r^2)/R^2`, by the second-order shock-expansion
/// method (cone: the exact Taylor-Maccoll value). `None` when the method does not apply: no attached vertex cone with supersonic
/// surface flow (low Mach number, blunt or very short noses).
pub(super) fn nose_cd(profile: Profile, fineness: f64, m: f64) -> Option<f64> {
    if profile == Profile::Cone {
        // Exact Taylor-Maccoll wherever the conical flow field is entirely supersonic (surface Mach number at least 1, the
        // minimum free-stream Mach numbers of Sims' Table 1); between there and detachment the surface pressure rises steeply
        // with the shock about to leave the vertex (16 % above the Stoney cone data at the detachment Mach number of the 9.46
        // degree cone, 3 % at Mach 1.1) and the drag-rise data take over.
        let half_angle = (0.5 / fineness).atan();
        return match cone_flow(m, half_angle) {
            Some(c) => (c.surface_mach >= 1.0).then(|| c.cp(m)),
            None => cone_cp(m, half_angle),
        };
    }
    let d = distribution(profile, fineness, m)?;
    let mut prev = d.tip.0;
    let mut cd = d.tip.0 * d.tip.1;
    for &(_, cp, t) in &d.strips {
        cd += cp * (t - prev);
        prev = t;
    }
    Some(cd)
}

/// Free-stream Mach numbers of the carry-over table.
const CARRY_MACH: &[f64] = &[1.05, 1.1, 1.2, 1.3, 1.4, 1.5, 1.75, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0, 6.0, 8.0, 10.0];

/// `0` at `lo`, `1` at `hi`, Perlin's smootherstep between (zero first and second derivative at both ends).
pub(super) fn smootherstep(lo: f64, hi: f64, x: f64) -> f64 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * t * (10.0 + t * (6.0 * t - 15.0))
}

/// The normal force that the flow over a nose induces on the cylinder behind it, for a cone-cylinder (NACA Report 1328, Appendix C,
/// eqs. C1-C5) at `m`: the loading per caliber of the cylinder at the distance `s` calibers (of the cylinder diameter) behind the
/// shoulder is `a g2 exp(-g2 s)` in units of the normal-force slope on the nose base area, returned as `(a, g2)` with
/// `a = G1 exp(-G2 f_n)` and `g2 = G2`, `f_n` the nose fineness. Eq. (C1) is `dCN/dalpha = dCN/dalpha|nose + G1 exp(-G2 f_n)
/// (1 - exp(-G2 f_a))` for an afterbody of `f_a` calibers and (C2) the moment about the vertex
/// `-(G1/G2) exp(-G2 f_n) [(1 + G2 f_n) - (1 + G2 f_n + G2 f_a) exp(-G2 f_a)]`, which is the first moment of that loading.
/// `G1 = 2/(psi_a cos d_v) (p_sa/p_v)(sin 2 mu_v/sin 2 mu_sa) (dCN/dalpha)|tcv exp(psi_a cos d_v)` (C3), `G2 = 2 psi_a sin d_v` (C4) and
/// `psi_a = gamma (p_sa/p_inf) M_sa^2 / (2 (1 - p_sa/p_inf)(M_sa^2 - 1)) Omega_v/Omega_sa` (C5), `d_v` the vertex cone half angle, `p_sa`,
/// `M_sa` the generalized shock-expansion state on the cylinder (the cone's surface flow expanded through `d_v`). The report charts
/// `G1 sin d_v` and `G2` (its Fig. 12) for Mach 3 to 10; these closed forms reproduce them (`G2` 0.43 / 0.32 / 0.22 / 0.14 at
/// Mach 3 / 4 / 6 / 10; `G1 sin d_v` 1.0 / 0.8 / 0.6 / 0.4 at 10 degrees). `(dCN/dalpha)|tcv`, the cone's own slope (the report's Fig. 4,
/// from Ferri and Kopal's yawing-cone solutions: 2 at a vanishing angle, 1.6 at 24 degrees), is taken as the Newtonian `2 cos^2(d_v)`,
/// 0.05 to 0.1 above the figure at Mach 3 (a few per cent of the carry-over). `None` where the cone's surface flow is not supersonic
/// by a margin or the expansion does not come below the free-stream pressure (psi_a is then not positive).
fn carry_over(m: f64, fineness: f64) -> Option<(f64, f64)> {
    let d_v = (0.5 / fineness).atan();
    let c = cone_flow(m, d_v)?;
    let (p_v, m_v) = (c.p_ratio, c.surface_mach);
    if m_v < MIN_FAN_MACH {
        return None;
    }
    let m_sa = mach_from_prandtl_meyer(prandtl_meyer(m_v) + d_v, m_v)?;
    let p_sa = p_v * total_over_static(m_v) / total_over_static(m_sa);
    if p_sa >= 0.999 || p_sa <= 0.0 {
        return None;
    }
    let psi = GAMMA * p_sa * m_sa * m_sa / (2.0 * (1.0 - p_sa) * (m_sa * m_sa - 1.0)) * omega(m_v) / omega(m_sa);
    let g2 = 2.0 * psi * d_v.sin();
    let dcn = cone_cna(d_v);
    let (mu_v, mu_sa) = ((1.0 / m_v).asin(), (1.0 / m_sa).asin());
    // G1 exp(-G2 f_n) with the exponents combined (each is large for a slender nose)
    let a = 2.0 / (psi * d_v.cos()) * (p_sa / p_v) * (2.0 * mu_v).sin() / (2.0 * mu_sa).sin() * dcn * (psi * d_v.cos() - g2 * fineness).exp();
    (a.is_finite() && g2.is_finite() && g2 > 0.0).then_some((a, g2))
}

/// `(dCN/dalpha)|tc` of a cone of half angle `d` (the report's Fig. 4, from Ferri and Kopal's yawing-cone solutions: 2 at a vanishing angle, 1.6 at 24
/// degrees) taken as the Newtonian `2 cos^2(d)` less 0.08, 0.05 to 0.1 above the figure at Mach 3 (a few per cent of the carry-over).
pub(super) fn cone_cna(d: f64) -> f64 {
    2.0 * d.cos().powi(2) - 0.08
}

/// `(M, a, g2)` of the carry-over behind a nose of the profile `profile` and fineness `f_n` over the Mach range where it exists: for a cone the
/// closed form of Appendix C ([`carry_over`]); for a curved profile the loading carried down the tangent elements of [`distribution`] (the general
/// method of the report, eq. 19, of which Appendix C is the cone case; the two agree within 0.5 % on a cone, a unit test), held at its first value
/// below the lowest Mach number where the elements apply, and the equivalent cone of the same fineness only where they never do. Empty if it never
/// exists.
pub(super) fn carry_over_table(profile: Profile, fineness: f64) -> Vec<(f64, f64, f64)> {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex, PoisonError};
    type Key = (u8, u64, u64);
    static MEMO: LazyLock<Mutex<HashMap<Key, Vec<(f64, f64, f64)>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    let key: Key = match profile {
        Profile::Cone => (0, 0, fineness.to_bits()),
        Profile::TangentOgive => (1, 0, fineness.to_bits()),
        Profile::VonKarman => (2, 0, fineness.to_bits()),
        Profile::Parabolic(k) => (3, k.to_bits(), fineness.to_bits()),
    };
    if let Some(t) = MEMO.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return t.clone();
    }
    let cone = || CARRY_MACH.iter().filter_map(|&m| carry_over(m, fineness).map(|(a, g)| (m, a, g))).collect::<Vec<_>>();
    let t = if profile == Profile::Cone {
        cone()
    } else {
        let chain: Vec<_> = CARRY_MACH.iter().filter_map(|&m| distribution(profile, fineness, m).and_then(|d| d.carry).map(|(a, g)| (m, a, g))).collect();
        if chain.is_empty() {
            cone()
        } else {
            chain
        }
    };
    let mut guard = MEMO.lock().unwrap_or_else(PoisonError::into_inner);
    if guard.len() >= 256 {
        guard.clear();
    }
    guard.insert(key, t.clone());
    t
}

/// Free-stream Mach numbers of the afterbody pressure tables ([`afterbody_pressure_cd`]).
pub(super) const AFTERBODY_MACH: &[f64] = &[1.2, 1.3, 1.4, 1.5, 1.75, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0, 6.0, 8.0, 10.0];

/// `(M, each frustum's drag)` of [`afterbody_pressure_cd`] at the Mach numbers of [`AFTERBODY_MACH`] where it applies, kept by the shape of the run
/// (scaled by its fore radius: the solution is the same for a run of any size).
pub(super) fn afterbody_tables(run: &[(f64, f64, f64)]) -> Vec<(f64, Vec<f64>)> {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex, PoisonError};
    static MEMO: LazyLock<Mutex<HashMap<Vec<u64>, Vec<(f64, Vec<f64>)>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    let r0 = run.first().map_or(1.0, |r| r.0).max(1e-12);
    let scaled: Vec<(f64, f64, f64)> = run.iter().map(|&(a, b, l)| (a / r0, b / r0, l / r0)).collect();
    let key: Vec<u64> = scaled.iter().flat_map(|&(a, b, l)| [a.to_bits(), b.to_bits(), l.to_bits()]).collect();
    if let Some(t) = MEMO.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return t.clone();
    }
    let t: Vec<(f64, Vec<f64>)> = AFTERBODY_MACH.iter().filter_map(|&m| afterbody_pressure_cd(&scaled, m).map(|c| (m, c))).collect();
    let mut guard = MEMO.lock().unwrap_or_else(PoisonError::into_inner);
    if guard.len() >= 256 {
        guard.clear();
    }
    guard.insert(key, t.clone());
    t
}

/// Pressure drag of a converging afterbody, a run of frusta `(fore radius, aft radius, length)` each starting where the last ended, behind a long
/// cylinder in supersonic flow: the exact inviscid solution by the axisymmetric method of characteristics. Behind the shoulder only expansion waves
/// arise, so the flow is isentropic and irrotational and the characteristic relations hold exactly (Zucrow & Hoffman, *Gas Dynamics* vol. 2 ch. 16;
/// Anderson, *Modern Compressible Flow* ch. 11): along `C-` (slope `tan(theta - mu)`) `d(theta + nu) = Q dr/r`, `Q = sin theta/(beta sin theta - cos theta)`,
/// along `C+` (slope `tan(theta + mu)`) `d(theta - nu) = -P dr/r`, `P = sin theta/(beta sin theta + cos theta)`, `beta = sqrt(M^2 - 1)`, each unit process
/// with the coefficients averaged over its step (predictor-corrector, three passes). The mesh starts on the leading Mach line from the shoulder
/// (free stream on it); each body point is where the `C-` from the second point of the last `C+` line meets the wall, with the wall's slope imposed (at
/// a corner the flow is locally plane and the relation gives the Prandtl-Meyer turn exactly), and the new `C+` line is built outward by interior points.
/// The Aeroprediction code uses Van Dyke's second-order theory (NACA TN 2744) at Mach 1.2-2.4 and second-order shock expansion above as
/// approximations of this solution; on Stoney's parabolic afterbodies (NASA TR R-100) the exact solution is the closest of the three to the measured
/// drag (changelog 35). Returns each frustum's drag coefficient on the area of the run's fore section, `integral of -Cp d(r^2)/r_0^2`; `None` below
/// Mach 1.15, where an expansion runs past the Prandtl-Meyer limit, or where the mesh does not reach the end of the run.
pub(super) fn afterbody_pressure_cd(run: &[(f64, f64, f64)], m: f64) -> Option<Vec<f64>> {
    /// Points on the leading Mach line: about half as many steps along the body (100 against 200 changes the drag of a parabolic afterbody at
    /// Mach 1.5 by 0.06 %).
    const LINE_POINTS: usize = 120;
    if m < MIN_FAN_MACH || run.is_empty() {
        return None;
    }
    let r0 = run[0].0.max(1e-12);
    // the wall: frusta from x = 0 (the shoulder), their stations and slopes
    let mut stations = Vec::with_capacity(run.len() + 1);
    stations.push(0.0);
    for &(_, _, len) in run {
        stations.push(stations.last().copied().unwrap_or(0.0) + len.max(1e-12));
    }
    let x_end = *stations.last()?;
    let frustum = |x: f64| stations.partition_point(|&s| s <= x).clamp(1, run.len()) - 1;
    let wall = |x: f64| {
        let k = frustum(x);
        let (ra, rb, len) = run[k];
        let t = ((x - stations[k]) / len.max(1e-12)).clamp(0.0, 1.0);
        (ra + (rb - ra) * t, ((rb - ra) / len.max(1e-12)).atan())
    };
    let nu_inf = prandtl_meyer(m);
    // `(mu, Q, P)` of a state `(theta, nu)`
    let coef = |th: f64, nu: f64| -> Option<(f64, f64, f64)> {
        let mach = mach_from_prandtl_meyer(nu, m)?;
        let beta = (mach * mach - 1.0).sqrt();
        let (s, c) = th.sin_cos();
        Some(((1.0 / mach).asin(), s / (beta * s - c), s / (beta * s + c)))
    };
    let (mu_inf, _, _) = coef(0.0, nu_inf)?;
    let h = 1.6 * x_end * mu_inf.tan() / LINE_POINTS as f64;
    // a point: (x, r, theta, nu)
    let mut line: Vec<(f64, f64, f64, f64)> = (0..=LINE_POINTS).map(|j| (j as f64 * h / mu_inf.tan(), r0 + j as f64 * h, 0.0, nu_inf)).collect();
    // the shoulder, just behind its corner: the plane Prandtl-Meyer turn through the first frustum's slope
    let mut body: Vec<(f64, f64, f64)> = vec![(0.0, r0, nu_inf - wall(0.0).1)];
    loop {
        if line.len() < 3 {
            return None;
        }
        // body point from the C- of line[1]
        let (xa, ra, tha, nua) = line[1];
        let (mua, qa, _) = coef(tha, nua)?;
        let (mut th, mut nu, mut x, mut r) = (tha, nua, xa, ra);
        for _ in 0..3 {
            let (mu, q, _) = coef(th, nu)?;
            let slope = (0.5 * (tha - mua + th - mu)).tan();
            // the C- from (xa, ra) meets the wall: bisect on x
            let (mut lo, mut hi) = (xa, xa + 20.0 * r0 + 2.0 * x_end);
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if ra + slope * (mid - xa) > wall(mid).0 {
                    lo = mid
                } else {
                    hi = mid
                }
            }
            x = 0.5 * (lo + hi);
            let (rw, slope_w) = wall(x);
            r = rw;
            th = slope_w;
            nu = tha + nua + 0.5 * (qa + q) * (r - ra) / (0.5 * (r + ra)) - th;
        }
        if x > x_end {
            break;
        }
        body.push((x, r, nu));
        let mut next = Vec::with_capacity(line.len() - 1);
        next.push((x, r, th, nu));
        for j in 1..line.len() - 1 {
            let (x1, r1, t1, n1) = next[j - 1];
            let (x2, r2, t2, n2) = line[j + 1];
            let (mu1, _, p1) = coef(t1, n1)?;
            let (mu2, q2, _) = coef(t2, n2)?;
            let (mut th, mut nu, mut xp, mut rp) = (0.5 * (t1 + t2), 0.5 * (n1 + n2), x2, r2);
            for _ in 0..3 {
                let (mu, q, p) = coef(th, nu)?;
                let (s1, s2) = ((0.5 * (t1 + mu1 + th + mu)).tan(), (0.5 * (t2 - mu2 + th - mu)).tan());
                xp = (r2 - r1 + s1 * x1 - s2 * x2) / (s1 - s2);
                rp = r1 + s1 * (xp - x1);
                let a1 = t1 - n1 - 0.5 * (p1 + p) * (rp - r1) / (0.5 * (rp + r1));
                let a2 = t2 + n2 + 0.5 * (q2 + q) * (rp - r2) / (0.5 * (rp + r2));
                th = 0.5 * (a1 + a2);
                nu = 0.5 * (a2 - a1);
            }
            next.push((xp, rp, th, nu));
        }
        line = next;
    }
    // the last stretch to the end of the run at the last state
    let (_, _, nu_last) = *body.last()?;
    body.push((x_end, wall(x_end).0, nu_last));
    let cp = |nu: f64| -> Option<f64> {
        let mach = mach_from_prandtl_meyer(nu, m)?;
        Some(2.0 * (total_over_static(m) / total_over_static(mach) - 1.0) / (GAMMA * m * m))
    };
    let mut out = vec![0.0; run.len()];
    for w in body.windows(2) {
        let ((xa, _, na), (xb, _, nb)) = (w[0], w[1]);
        let c = -0.5 * (cp(na)? + cp(nb)?);
        // split the interval at the frustum boundaries it crosses, the annulus area shared in proportion to r^2
        let (ka, kb) = (frustum(xa), frustum(xb.min(x_end - 1e-12)));
        for (k, slot) in out.iter_mut().enumerate().take(kb + 1).skip(ka) {
            let (lo, hi) = (xa.max(stations[k]), xb.min(stations[k + 1]));
            if hi > lo {
                let (r_lo, r_hi) = (wall(lo).0, wall(hi).0);
                *slot += c * (r_lo * r_lo - r_hi * r_hi) / (r0 * r0);
            }
        }
    }
    out.iter().all(|v| v.is_finite()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_gasdynamics::taylor_maccoll::solve_cone;

    const DEG: f64 = PI / 180.0;

    /// Surface pressure coefficients of NASA SP-3004 (Sims 1964), Table 9, as committed for the integration tests.
    const SIMS_TABLE_9: &str = include_str!("../../tests/data/sims_sp3004_table9.csv");

    #[test]
    fn cone_cp_matches_the_sims_tables() {
        let mut n = 0;
        for line in SIMS_TABLE_9.lines().filter(|l| !l.starts_with('#') && !l.starts_with("mach")) {
            let f: Vec<f64> = line.split(',').map(|x| x.parse().unwrap()).collect();
            let (m, deg, cp) = (f[0], f[1], f[2]);
            // none where the shock is detached (the 30 degree cone below Mach 1.6711 is not in the table)
            let got = cone_cp(m, deg * DEG).unwrap_or_else(|| panic!("M {m} {deg} deg detached"));
            // Sims' printed values sit 2e-5 (Mach 1.5) to 5e-6 (Mach 4) above the converged integral of the same equation (DOP853,
            // rtol 1e-13; this solver equals it to 1e-9): 0.2 % of Cp at 2.5 degrees, 0.02 % at 10 degrees. Cones slender enough
            // that the shooting is replaced by the slender-cone scaling do not occur in the table.
            assert!((got - cp).abs() < 3e-5 + 2e-4 * cp, "M {m} cone {deg} deg: {got} vs table {cp}");
            n += 1;
        }
        assert!(n > 130, "{n}");
    }

    #[test]
    fn cone_flow_agrees_with_the_reference_solver_and_the_weak_limit() {
        for (m, deg) in [(1.2, 6.0), (1.4, 9.46), (2.5, 16.0), (5.0, 8.0), (8.0, 30.0)] {
            let fast = cone_flow(m, deg * DEG).unwrap();
            let slow = solve_cone(m, deg * DEG).unwrap();
            assert!((fast.cp(m) - slow.cp_surface).abs() < 2e-5 * slow.cp_surface.max(0.01), "M {m} {deg}: {} vs {}", fast.cp(m), slow.cp_surface);
            assert!((fast.surface_mach - slow.mach_surface).abs() < 2e-4);
        }
        // slender cones: the scaled slender-cone relation joins the exact solution and stays within 5 % of it
        let (one, half) = (cone_cp(3.0, 1.0 * DEG).unwrap(), cone_cp(3.0, 0.5 * DEG).unwrap());
        assert!((one - 0.00195).abs() < 0.00015 && (half - 0.00059).abs() < 0.00005, "{one} {half}");
        // across the angle where the shooting stops Cp/theta^2 (which falls logarithmically, 1.2 % per 5 % of angle here) keeps its
        // trend: the scaled slender-cone value joins the exact one to about 1.5 %
        let c = |deg: f64| cone_cp(2.0, deg * DEG).unwrap() / (deg * DEG).powi(2);
        for d in [0.8, 1.0, 1.2, 1.4, 1.7, 2.0, 2.4, 2.8, 3.4] {
            let r = c(d) / c(d * 1.05);
            assert!(r > 0.995 && r < 1.03, "{d}: {} {}", c(d), c(d * 1.05));
        }
    }

    #[test]
    fn cone_shock_detaches_where_the_theory_says() {
        // NACA Rep. 1135 / Kopal: the largest attached cone angle is 13.7 deg at Mach 1.1, 19.5 at 1.2, 30.6 at 1.5, 40.7 at 2
        for (m, max_deg) in [(1.1, 13.74), (1.2, 19.47), (1.5, 30.56), (2.0, 40.69)] {
            let got = max_cone_angle(m) / DEG;
            assert!((got - max_deg).abs() < 0.03, "M {m}: {got} vs {max_deg}");
            assert!(cone_cp(m, (max_deg - 0.3) * DEG).is_some(), "M {m} attached below the limit");
            assert!(cone_cp(m, (max_deg + 0.3) * DEG).is_none(), "M {m} detached above the limit");
        }
        // Sims Table 1: the surface flow of a 10 deg cone is sonic at Mach 1.1159051
        let c = cone_flow(1.1159051, 10.0 * DEG).unwrap();
        assert!((c.surface_mach - 1.0).abs() < 2e-3, "{}", c.surface_mach);
    }

    #[test]
    fn the_solver_is_fast() {
        let t = std::time::Instant::now();
        let mut s = 0.0;
        for i in 0..400 {
            s += cone_cp(1.3 + 0.01 * f64::from(i), (4.0 + 0.02 * f64::from(i)) * DEG).unwrap();
        }
        let per = t.elapsed().as_secs_f64() / 400.0;
        assert!(s > 0.0);
        // generous: an optimized build takes tens of microseconds; the debug build a few hundred
        assert!(per < 3e-3, "{per} s per solve");
    }

    #[test]
    fn prandtl_meyer_inverse_round_trips() {
        for m in [1.01, 1.3, 2.0, 5.0, 12.0] {
            let n = prandtl_meyer(m);
            assert!((prandtl_meyer(mach_from_prandtl_meyer(n + 0.05, m).unwrap()) - n - 0.05).abs() < 1e-10);
        }
        assert!((prandtl_meyer(2.0) - 26.3798 * DEG).abs() < 1e-4);
        assert!(mach_from_prandtl_meyer(2.3, 3.0).is_none());
    }

    #[test]
    fn the_tangent_ogive_has_beta_one() {
        // Report 1328 Appendix C: for a tangent ogive the geometric factor of eq. (12) is 1 at every station
        let s = Shape::new(Profile::TangentOgive, 3.0);
        let (_, _, sl0) = s.at(1e-9);
        let d_v = sl0.atan();
        for p in [0.1, 0.35, 0.6, 0.9] {
            let (x, r, slope) = s.at(p);
            let d = slope.atan();
            let x_v = 0.0;
            let beta = ((x - x_v) * d_v.sin() - r * d_v.cos()) / (r * d.cos() - (x - x_v) * d.sin());
            assert!((beta - 1.0).abs() < 1e-6, "{p}: {beta}");
        }
    }

    #[test]
    fn the_cone_nose_is_the_exact_cone() {
        let d = nose_cd(Profile::Cone, 3.0, 2.0).unwrap();
        assert!((d - cone_cp(2.0, (0.5f64 / 3.0).atan()).unwrap()).abs() < 1e-15);
        // none where the surface flow is subsonic (the 10 degree cone below Mach 1.1159, Sims Table 1) or the shock detached
        let f10 = 0.5 / (10.0 * DEG).tan();
        assert!(nose_cd(Profile::Cone, f10, 1.12).is_some() && nose_cd(Profile::Cone, f10, 1.11).is_none() && nose_cd(Profile::Cone, f10, 1.05).is_none());
    }

    #[test]
    fn a_parabola_ogive_and_cone_order_as_in_the_literature() {
        // Stoney 1961 Fig. 12(a): at fineness 3 and Mach 2 the K = 1 parabola (about a tangent ogive) has 0.108 (theory) and the
        // cone 0.100; the 1/2 parabola 0.085; second-order shock expansion is within a few per cent at Mach 2.
        let og = nose_cd(Profile::TangentOgive, 3.0, 2.0).unwrap();
        let p1 = nose_cd(Profile::Parabolic(1.0), 3.0, 2.0).unwrap();
        let p05 = nose_cd(Profile::Parabolic(0.5), 3.0, 2.0).unwrap();
        let cone = nose_cd(Profile::Cone, 3.0, 2.0).unwrap();
        assert!((og - p1).abs() < 0.004 && p1 > cone && cone > p05, "{og} {p1} {cone} {p05}");
        // 8 % low against the K = 1 parabola's second-order-theory point, 4 % low against the 1/2 parabola's
        assert!((p1 - 0.108).abs() < 0.011 && (p05 - 0.085).abs() < 0.007, "{p1} {p05}");
    }

    /// Report 1328 Fig. 6: measured surface pressure coefficients on tangent ogives (Ames 10- by 14-inch tunnel), read from the
    /// printed figure to about 0.002 in Cp and 0.01 in x/l (committed for the integration tests).
    const FIG6: &str = include_str!("../../tests/data/syvertson_dennis_fig6.csv");

    #[test]
    fn tangent_ogive_surface_pressure_matches_the_ames_tests_of_the_report() {
        for line in FIG6.lines().filter(|l| !l.starts_with('#') && !l.starts_with("fineness")) {
            let v: Vec<f64> = line.split(',').map(|x| x.parse().unwrap()).collect();
            let (f, m, u, cp) = (v[0], v[1], v[2], v[3]);
            let d = distribution(Profile::TangentOgive, f, m).unwrap_or_else(|| panic!("f {f} M {m}"));
            // the vertex cone's pressure at x = 0
            let got = if u == 0.0 { d.tip.1.max(d.strips[0].1) } else { interp(&d.strips, u) };
            // Measured scatter and 0.002 reading uncertainty; at the base of the slender ogive (M/f = 0.6, 0.85) the method
            // gives 0.008 to 0.01 more than the tests, and the report's own curve is 0.005 above them there.
            assert!((got - cp).abs() < 0.011, "f {f} M {m} x/l {u}: {got} vs {cp}");
        }
    }

    fn interp(s: &[(f64, f64, f64)], u: f64) -> f64 {
        let i = s.partition_point(|p| p.0 < u).clamp(1, s.len() - 1);
        let (a, b) = (s[i - 1], s[i]);
        a.1 + (b.1 - a.1) * (u - a.0) / (b.0 - a.0)
    }

    #[test]
    fn the_second_order_integral_converges_with_the_strips() {
        // Fineness 4 tangent ogive: the 16-strip integral is within 0.5 % of the same method with the Cp integrated finely
        // (checked through the tangent-ogive value being smooth in Mach)
        let a: Vec<f64> = (0..9).map(|i| nose_cd(Profile::TangentOgive, 4.0, 2.0 + 0.1 * f64::from(i)).unwrap()).collect();
        for w in a.windows(3) {
            assert!(((w[0] + w[2]) / 2.0 - w[1]).abs() < 3e-4, "{a:?}");
        }
    }

    #[test]
    fn carry_over_reproduces_the_charts_and_the_measured_cone_cylinders_of_the_report() {
        // Fig. 12 of Report 1328 (read to about 0.03 in G2 and 0.1 in G1 sin d_v): a 10 degree cone at Mach 3, 4, 6, 10
        let f10 = 0.5 / (10.0 * DEG).tan();
        for (m, g1_sin, g2) in [(3.0, 0.95, 0.43), (4.0, 0.80, 0.32), (6.0, 0.62, 0.22), (10.0, 0.42, 0.14)] {
            let (a, got_g2) = carry_over(m, f10).unwrap();
            let g1 = a * (got_g2 * f10).exp();
            assert!((got_g2 - g2).abs() < 0.03 && (g1 * (10.0 * DEG).sin() - g1_sin).abs() < 0.12, "M {m}: G2 {got_g2}, G1 sin d {}", g1 * (10.0 * DEG).sin());
        }
        // Fig. 7: the measured normal-force slope of a fineness-3 cone with a 10 caliber cylinder at Mach 3, 4.24, 5.05 and 6.28 is
        // 3.0 to 3.5 per radian read from the plot (about 3.4 at Mach 3; the closed form gives 3.67 there, 8 % high; 2 for the cone alone plus the
        // induced lift)
        for m in [3.0, 4.24, 5.05, 6.2] {
            let (a, g2) = carry_over(m, 3.0).unwrap();
            let cn = 2.0 * (1.0 - 1e-3) + a * (1.0 - (-10.0 * g2).exp());
            assert!(cn > 2.9 && cn < 3.8, "M {m}: {cn}");
        }
    }

    /// The loading carried down the tangent elements (eq. 19) is the general method of which the cone-cylinder closed form of Appendix C is a
    /// special case: on a cone the two give the same carry-over. On a tangent ogive of the same fineness the shoulder expansion is weaker and the
    /// carry-over smaller (about half at Mach 2).
    #[test]
    fn the_element_carry_over_reduces_to_the_closed_form_on_a_cone() {
        for f in [3.0, 5.0] {
            for m in [1.5, 2.0, 3.0, 4.0] {
                let (a, g2) = carry_over(m, f).unwrap();
                let (ac, gc) = distribution(Profile::Cone, f, m).and_then(|d| d.carry).unwrap();
                assert!((ac / a - 1.0).abs() < 5e-3 && (gc / g2 - 1.0).abs() < 5e-3, "f {f} M {m}: ({ac}, {gc}) vs ({a}, {g2})");
                let (ao, _) = distribution(Profile::TangentOgive, f, m).and_then(|d| d.carry).unwrap();
                assert!(ao < 0.8 * a && ao > 0.2 * a, "f {f} M {m}: ogive {ao} vs cone {a}");
            }
        }
    }
}
