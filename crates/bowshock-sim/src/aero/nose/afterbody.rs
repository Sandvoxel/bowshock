//! Method-of-characteristics pressure drag of converging afterbody frustums.

use super::cone::GAMMA;
use super::shock_expansion::{mach_from_prandtl_meyer, prandtl_meyer, total_over_static, MIN_FAN_MACH};

/// Free-stream Mach numbers of the afterbody pressure tables ([`afterbody_pressure_cd`]).
pub(super) const AFTERBODY_MACH: &[f64] = &[1.2, 1.3, 1.4, 1.5, 1.75, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0, 6.0, 8.0, 10.0];

/// `(M, each frustum's drag)` of [`afterbody_pressure_cd`] at the Mach numbers of [`AFTERBODY_MACH`] where it applies, kept by the shape of the run
/// (scaled by its fore radius: the solution is the same for a run of any size).
pub(in crate::aero) fn afterbody_tables(run: &[(f64, f64, f64)]) -> Vec<(f64, Vec<f64>)> {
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

/// Pressure drag of a converging afterbody, a run of frusta `(fore radius, aft radius, length)` behind a long cylinder in supersonic flow: axisymmetric
/// method of characteristics (Zucrow & Hoffman vol. 2 ch. 16). Each frustum's `Cd` on the run's fore area; `None` below Mach 1.15 or where the mesh fails.
pub(in crate::aero) fn afterbody_pressure_cd(run: &[(f64, f64, f64)], m: f64) -> Option<Vec<f64>> {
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
