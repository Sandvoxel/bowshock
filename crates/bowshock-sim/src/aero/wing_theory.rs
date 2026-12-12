//! Finite-span supersonic linear lifting-surface theory for a flat fin planform (Mach-box method, Lomax et al. NACA Rep. 1077): lift slope and chordwise CP
//! at small angle of attack; valid for `beta` above ~0.3 (Mach 1.05), the transonic band is the caller's.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

/// A fin planform of the pair of exposed panels joined at the roots, root chord `cr` along the stream at `y = 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Planform {
    /// Root chord (m).
    pub cr: f64,
    /// Tip chord (m); for an elliptical planform the root chord is the only chord length.
    pub ct: f64,
    /// Leading-edge offset of the tip from the root leading edge, downstream positive (m).
    pub sweep: f64,
    /// Semispan: the exposed span of one panel (m).
    pub span: f64,
    /// Elliptical chord distribution `c(y) = c_r sqrt(1 - (y/s)^2)` with the mid-chord line straight, instead of a trapezoid.
    pub elliptical: bool,
}

impl Planform {
    /// `(leading edge, trailing edge)` stations at `y` in `[0, span]`, from the root leading edge, in units of `cr`.
    fn edges(&self, y: f64) -> (f64, f64) {
        let t = (y / self.span).clamp(0.0, 1.0);
        if self.elliptical {
            let half = 0.5 * (1.0 - t * t).max(0.0).sqrt();
            (0.5 - half, 0.5 + half)
        } else {
            (self.sweep / self.cr * t, 1.0 + (self.sweep + self.ct - self.cr) / self.cr * t)
        }
    }

    /// Area of the joined pair, in units of `cr^2`.
    fn pair_area(&self) -> f64 {
        let s = self.span / self.cr;
        if self.elliptical {
            0.5 * std::f64::consts::PI * s
        } else {
            s * (1.0 + self.ct / self.cr)
        }
    }
}

/// Lift slope and centre of pressure of the joined wing at one Mach number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct WingLoad {
    /// `CL_alpha` per radian on the planform area of the pair.
    pub cl_alpha: f64,
    /// Centre of pressure from the root leading edge as a fraction of the root chord.
    pub x_cp: f64,
}

/// Box counts per root chord of the two solutions that are extrapolated.
const COARSE: usize = 12;
const FINE: usize = 24;
/// Sample points per side of a box that decide how much of it the planform covers.
const SAMPLES: i32 = 5;
/// Rows across the scaled semispan at least (slender planforms need a finer lattice).
const MIN_ROWS: f64 = 8.0;
/// The lattice is never finer than this many boxes per chord (the cost grows with its square).
const MAX_PER_CHORD: usize = 60;

/// Mach-box solution of the lifting problem for `plan` at `beta`, one box size. Returns `(L, M)`: the lift and the moment
/// about the root leading edge of `Delta Cp` over the pair, per unit angle of attack, in units of `cr^2`, `cr^3`.
fn mach_box(plan: &Planform, beta: f64, per_chord: usize) -> (f64, f64, f64) {
    let (lift, moment, h, _) = mach_box_general(plan, 0.0, beta, per_chord, 1.0, false);
    (lift, moment, h)
}

/// [`mach_box`] with body-radius extension `r_cr` (in units of `cr`), mirror sign `sigma` (1 symmetric, -1 antisymmetric) and, when `arm`,
/// linear rolling upwash `-y` over the full wing `[0, r_cr + s]`, else uniform `-1` on the exposed panel `[r_cr, r_cr + s]`.
/// The last result is `(l0, l1)` of one exposed panel (`y >= r_cr`), in units of `cr^2`, `cr^3` (or `cr^3`, `cr^4` under linear upwash).
fn mach_box_general(plan: &Planform, r_cr: f64, beta: f64, per_chord: usize, sigma: f64, arm: bool) -> (f64, f64, f64, (f64, f64)) {
    let s_exp = plan.span / plan.cr;
    let s = r_cr + s_exp;
    let sp = beta * s;
    // box size at most `1/per_chord`, such that the tips fall exactly on a row of the lattice (rows are `h/2` apart in the
    // scaled span): the lift then does not jump when a row crosses the tip as the Mach number changes
    let rows = (2.0 * sp * per_chord as f64).ceil().max(1.0);
    let h = 2.0 * sp / rows;
    // Planform extent: leading edges can sweep forward of the root.
    let (mut xmin, mut xmax): (f64, f64) = (0.0, 1.0);
    for k in 0..=16 {
        let (le, te) = plan.edges(plan.span * f64::from(k) / 16.0);
        xmin = xmin.min(le);
        xmax = xmax.max(te);
    }
    let shift = -xmin;
    let xmax = xmax + shift;
    let edges = |y: f64| {
        if y < r_cr {
            (shift, 1.0 + shift)
        } else {
            let (le, te) = plan.edges((y - r_cr) * plan.cr);
            (le + shift, te + shift)
        }
    };
    // corner at `(i, j)` and its centre at `x = (i + j - 1) h/2`, `y' = (j - i) h/2`. Half plane `j >= i`.
    let ymax = sp + xmax;
    let dmax = (2.0 * ymax / h).floor() as i64;
    let smax = (2.0 * xmax / h).floor() as i64 + 2;
    let imin = (1 - dmax).div_euclid(2) - 1;
    let imax = smax / 2 + 1;
    let jmax = (smax + dmax) / 2 + 1;
    let nj = (jmax - imin + 1) as usize;
    let ni = (imax - imin + 1) as usize;
    let at = |i: i64, j: i64| (i - imin) as usize * nj + (j - imin) as usize;
    let at_t = |i: i64, j: i64| (j - imin) as usize * ni + (i - imin) as usize;
    let wk: Vec<f64> = (0..nj.max(ni) + 2).map(|k| ((k + 1) as f64).sqrt() - (k as f64).sqrt()).collect();
    // fraction of the box with downstream corner `(i, j)` inside the planform, by `SAMPLES x SAMPLES` points
    let coverage = |i: i64, j: i64| {
        let mut inside = 0;
        for a in 0..SAMPLES {
            for b in 0..SAMPLES {
                let u = (i as f64 - 1.0 + (f64::from(a) + 0.5) / f64::from(SAMPLES)) * h;
                let v = (j as f64 - 1.0 + (f64::from(b) + 0.5) / f64::from(SAMPLES)) * h;
                let (x, y) = (0.5 * (u + v), 0.5 * (v - u).abs() / beta);
                let (le, te) = edges(y.min(s + 1.0));
                if y <= s && x >= le && x <= te {
                    inside += 1;
                }
            }
        }
        f64::from(inside) / (SAMPLES * SAMPLES) as f64
    };
    let mut w = vec![0.0f64; ni * nj];
    let mut wt = vec![0.0f64; ni * nj];
    let c = 2.0 * h / (std::f64::consts::PI * beta);
    // `phi` of the last wing box of each row `d = j - i`, and the wing vertices of each row.
    let mut rows: Vec<Vec<(f64, f64)>> = vec![Vec::new(); dmax as usize + 1];
    let mut last: Vec<f64> = vec![0.0; dmax as usize + 1];
    for i in imin..=imax {
        let jlo = i.max(1 - i);
        let jhi = (i + dmax).min(smax - i);
        for j in jlo..=jhi {
            let d = (j - i) as usize;
            // upstream sum over the boxes of the half plane and their mirror images
            let mut sum = 0.0;
            for ip in imin..=i {
                let lo = ip.max(1 - ip);
                let hi = j.min((ip + dmax).min(smax - ip));
                if lo > hi {
                    continue;
                }
                let row = &w[at(ip, lo)..=at(ip, hi)];
                let mut inner = 0.0;
                for (t, &wv) in row.iter().enumerate() {
                    inner += wv * wk[(j - (lo + t as i64)) as usize];
                }
                sum += wk[(i - ip) as usize] * inner;
            }
            for jp in imin..=i {
                // mirror images: box (ip, jp) with ip < jp <= i stands at (jp, ip) in the (u, v) of the lower half plane
                let lo = (jp - dmax).max(1 - jp).max(imin);
                let hi = (jp - 1).min(j).min(smax - jp);
                if lo > hi {
                    continue;
                }
                let col = &wt[at_t(lo, jp)..=at_t(hi, jp)];
                let mut inner = 0.0;
                for (t, &wv) in col.iter().enumerate() {
                    inner += wv * wk[(j - (lo + t as i64)) as usize];
                }
                sum += sigma * wk[(i - jp) as usize] * inner;
            }
            let xc = f64::from((i + j - 1) as i32) * h / 2.0;
            let yc = f64::from((j - i) as i32) * h / 2.0;
            let y = yc / beta;
            let (le, te) = edges(y);
            let on_span = y <= s;
            let centre_in = on_span && xc >= le && xc <= te;
            // the fraction of the box (a square of the `u, v` lattice) the planform covers: the box carries that fraction of the
            // upwash, so that an edge crossing boxes at any angle is represented in area and not as a staircase
            let cover = if centre_in { 1.0 } else { coverage(i, j) };
            // upwash of a wing box: linear `-y` for roll damping across the full wing (AP09 s. 2.5), uniform `-1` on the exposed panel for cant/pitch
            let incidence = if arm {
                y
            } else if (r_cr > 0.0 && y < r_cr) || (sigma < 0.0 && d == 0) {
                0.0
            } else {
                1.0
            };
            let (wv, phi, wing) = if cover > 0.0 {
                (-cover * incidence, -c * (-cover * incidence + sum), true)
            } else if on_span && xc > te {
                // wake: the trailing-edge potential continues along the stream line, the upwash follows
                let phi = last[d];
                (-phi / c - sum, phi, false)
            } else {
                (-sum, 0.0, false)
            };
            w[at(i, j)] = wv;
            wt[at_t(i, j)] = wv;
            if wing && centre_in {
                last[d] = phi;
                rows[d].push((f64::from((i + j) as i32) * h / 2.0, phi));
            }
        }
    }
    // Integrate the loading over the half plane (twice for the pair).
    let dy = h / (2.0 * beta);
    let (mut lift, mut moment) = (0.0, 0.0);
    let (mut l0, mut l1) = (0.0, 0.0);
    for (d, row) in rows.iter().enumerate() {
        if row.is_empty() {
            continue;
        }
        let y = d as f64 * dy;
        let (le, te) = edges(y);
        let n = row.len();
        let phi_te = if n >= 2 && row[n - 1].0 > row[n - 2].0 {
            let (x1, p1) = row[n - 2];
            let (x2, p2) = row[n - 1];
            (p2 + (p2 - p1) * (te - x2) / (x2 - x1)).max(0.0)
        } else {
            let (x1, p1) = row[n - 1];
            p1 * ((te - le) / (x1 - le).max(1e-9)).min(2.0)
        };
        let mut area = 0.0;
        let (mut xp, mut pp) = (le, 0.0);
        for &(x, p) in row.iter().filter(|&&(x, _)| x > le && x < te) {
            area += 0.5 * (pp + p) * (x - xp);
            (xp, pp) = (x, p);
        }
        area += 0.5 * (pp + phi_te) * (te - xp);
        // the strip of this row: half a box row each side, clipped at the tip; the root row is its own mirror image
        let len = if d == 0 { dy } else { 2.0 * ((y + 0.5 * dy).min(s) - (y - 0.5 * dy)).max(0.0) };
        lift += 4.0 * phi_te * len;
        moment += 4.0 * (te * phi_te - area) * len;
        if r_cr <= 0.0 {
            l0 += 2.0 * phi_te * len;
            l1 += 2.0 * phi_te * y * len;
        } else {
            let exp_len = 2.0 * ((y + 0.5 * dy).min(s) - (y - 0.5 * dy).max(r_cr)).max(0.0);
            l0 += 2.0 * phi_te * exp_len;
            l1 += 2.0 * phi_te * y * exp_len;
        }
    }
    (lift, moment - shift * lift, h, (l0, l1))
}

/// Boxes (of the half plane) the finer lattice may have: tall planforms at high Mach number get a coarser one, their
/// loading being nearly two-dimensional away from the tips.
const BOX_BUDGET: f64 = 20_000.0;

/// Box counts per root chord `(coarse, fine)` of the two solutions that are extrapolated.
fn lattice(plan: &Planform, r_cr: f64, beta: f64) -> (usize, usize) {
    let s = r_cr + plan.span / plan.cr;
    let sp = beta * s;
    let (mut xmin, mut xmax): (f64, f64) = (0.0, 1.0);
    for k in 0..=16 {
        let (le, te) = plan.edges(plan.span * f64::from(k) / 16.0);
        xmin = xmin.min(le);
        xmax = xmax.max(te);
    }
    let xlen = xmax - xmin;
    // finer lattice for slender planforms (few rows across the scaled span), coarser for tall ones (cost)
    let slender = (MIN_ROWS * 0.5 / (sp * COARSE as f64)).max(1.0).min(MAX_PER_CHORD as f64 / FINE as f64);
    let fine = ((FINE as f64 * slender).round() as usize).min((BOX_BUDGET / (4.0 * xlen * (sp + xlen))).sqrt().floor() as usize).max(12);
    (fine / 2, fine)
}

/// Scaled semispans `beta span/c_r` between which the lattice solution of [`solve`] gives way (smootherstep) to the slender-wing closed form (Jones; Ward
/// 1955): below ~0.1 the lattice has too few rows across the span (Richardson `0/0` NaN, results move by tens of percent).
const SLENDER_BLEND: (f64, f64) = (0.1, 0.2);

/// The slender-wing limit of the lifting-surface solution: `CL_alpha = 2 pi s^2/S` on the area of the pair (`pi A/2`), with the lift of each cross section
/// generated where the span grows, so the centre of pressure is `2 integral t x_LE(t) dt` (the leading edge at spanwise fraction `t`, in units of `c_r`).
fn slender(plan: &Planform) -> WingLoad {
    const N: usize = 256;
    let s = plan.span / plan.cr;
    let x_cp = (0..N)
        .map(|k| {
            let t = (k as f64 + 0.5) / N as f64;
            2.0 * t * plan.edges(t * plan.span).0 / N as f64
        })
        .sum();
    WingLoad { cl_alpha: 2.0 * std::f64::consts::PI * s * s / plan.pair_area(), x_cp }
}

/// Smallest scaled semispan the roll integrals are solved at ([`solve_roll`]); smaller planforms are span-stretched by `k` and scaled back by the
/// slender-wing law (lift by `k^2`, first and second moments about the root line by `k^3`, `k^4`).
const SLENDER_ROLL_SP: f64 = 0.153;

/// Richardson extrapolation of `f(h)` from two box sizes, first order in `h` (`f(h) = f0 + c h`); the finer value when the sizes coincide.
fn extrapolate(h1: f64, f1: f64, h2: f64, f2: f64) -> f64 {
    if (h1 - h2).abs() <= 1e-12 * h1.abs().max(h2.abs()) {
        f2
    } else {
        (h1 * f2 - h2 * f1) / (h1 - h2)
    }
}

/// Weight of the lattice against the slender-wing form at `mach` (a smootherstep over [`SLENDER_BLEND`] of `beta span/c_r`).
fn lattice_weight(plan: &Planform, mach: f64) -> f64 {
    let beta = (mach * mach - 1.0).sqrt();
    let w = ((beta * plan.span / plan.cr - SLENDER_BLEND.0) / (SLENDER_BLEND.1 - SLENDER_BLEND.0)).clamp(0.0, 1.0);
    w * w * w * (10.0 + w * (6.0 * w - 15.0))
}

/// The two Mach-box solutions of `plan` at `mach` that [`extrapolate_load`] combines: `(coarse, fine)`, each `(L, M, h)`. None is run where the slender-wing
/// form alone is used ([`SLENDER_BLEND`]: the lattice there has one row across the span, the cost of its solve grows like `1/h^4`).
fn load_solutions(plan: &Planform, mach: f64, fine: bool) -> (f64, f64, f64) {
    if lattice_weight(plan, mach) <= 0.0 {
        return (0.0, 0.0, 1.0);
    }
    let beta = (mach * mach - 1.0).sqrt();
    let (coarse_n, fine_n) = lattice(plan, 0.0, beta);
    mach_box(plan, beta, if fine { fine_n } else { coarse_n })
}

/// `CL_alpha` and the centre of pressure at `mach` from the coarse and the fine solution (first order in the box size: `f(h) = f0 + c h`), joined to the
/// slender-wing limit ([`slender`]) below a scaled semispan of 0.2 (see [`SLENDER_BLEND`]).
fn extrapolate_load(plan: &Planform, mach: f64, coarse: (f64, f64, f64), fine: (f64, f64, f64)) -> WingLoad {
    let w = lattice_weight(plan, mach);
    if w <= 0.0 {
        return slender(plan);
    }
    let ((l1, m1, h1), (l2, m2, h2)) = (coarse, fine);
    let (l, m) = (extrapolate(h1, l1, h2, l2), extrapolate(h1, m1, h2, m2));
    let lattice = WingLoad { cl_alpha: l / plan.pair_area(), x_cp: m / l };
    if w >= 1.0 {
        return lattice;
    }
    let sl = slender(plan);
    WingLoad { cl_alpha: sl.cl_alpha + w * (lattice.cl_alpha - sl.cl_alpha), x_cp: sl.x_cp + w * (lattice.x_cp - sl.x_cp) }
}
/// `CL_alpha` and the centre of pressure of `plan` at Mach `mach` (above 1).
#[cfg(test)]
pub(super) fn solve(plan: &Planform, mach: f64) -> WingLoad {
    extrapolate_load(plan, mach, load_solutions(plan, mach, false), load_solutions(plan, mach, true))
}

/// Roll forcing and damping `(L0, F, D)` of one exposed panel mounted on a body of radius `r_cr` (in units of `cr`) at Mach `mach` (above 1),
/// per unit cant / roll rate `p/V`, in units of `cr^2`, `cr^3`, `cr^4`: antisymmetric (`sigma = -1`) full-span wing extended to the centerline (AP09 s. 2.5 eq. 8).
#[cfg(test)]
fn solve_roll(plan: &Planform, mach: f64) -> [f64; 3] {
    let run = |fine: bool| roll_runs(std::array::from_fn(|k| roll_variant(plan, 0.0, mach, fine, k)));
    combine_roll(plan, 0.0, mach, run(false), run(true))
}

/// The two Mach-box solutions for roll forcing (`k = 0`) and roll damping (`k = 1`) on one lattice (`sigma = -1`, full span `r_cr + s`).
fn roll_variant(plan: &Planform, r_cr: f64, mach: f64, fine: bool, k: usize) -> ([f64; 2], f64) {
    let (plan, r_cr, _) = roll_plan(plan, r_cr, mach);
    let beta = (mach * mach - 1.0).sqrt();
    let (coarse_n, fine_n) = lattice(&plan, r_cr, beta);
    let arm = k == 1;
    let (_, _, h, (l0, l1)) = mach_box_general(&plan, r_cr, beta, if fine { fine_n } else { coarse_n }, -1.0, arm);
    ([l0, l1], h)
}

/// The two variants of one lattice combined: `([L0, forcing/L1, damping/L2], h)`.
fn roll_runs(v: [([f64; 2], f64); 2]) -> ([f64; 3], f64) {
    let (uniform, linear) = (v[0].0, v[1].0);
    let h = v[1].1;
    ([uniform[0], uniform[1], linear[1]], h)
}

/// The planform and body radius the roll integrals are solved on at `mach` and the stretch factor `k >= 1` (a panel under [`SLENDER_ROLL_SP`] is span-stretched to it),
/// scaled back by the slender-wing law ([`combine_roll`]).
fn roll_plan(plan: &Planform, r_cr: f64, mach: f64) -> (Planform, f64, f64) {
    let sp = (mach * mach - 1.0).sqrt() * (r_cr + plan.span / plan.cr);
    if sp < SLENDER_ROLL_SP {
        let k = SLENDER_ROLL_SP / sp.max(1e-12);
        (Planform { span: plan.span * k, ..*plan }, r_cr * k, k)
    } else {
        (*plan, r_cr, 1.0)
    }
}

/// The coarse and the fine lattice's integrals, extrapolated to a vanishing box size, scaled back from a stretched planform (`L0 k^-2`, `F k^-3`, `D k^-4`).
fn combine_roll(plan: &Planform, r_cr: f64, mach: f64, coarse: ([f64; 3], f64), fine: ([f64; 3], f64)) -> [f64; 3] {
    let ((a, h1), (b, h2)) = (coarse, fine);
    let k = roll_plan(plan, r_cr, mach).2;
    [0, 1, 2].map(|i| extrapolate(h1, a[i], h2, b[i]) / k.powi(2 + i as i32))
}

/// A monotone piecewise-cubic (Fritsch-Carlson) interpolant of values at the [`NODE_MACH`] nodes, with the slope at each node worked out once.
#[derive(Clone, Debug)]
struct Curve {
    ys: Vec<f64>,
    slopes: Vec<f64>,
}

impl Curve {
    fn new(ys: Vec<f64>) -> Self {
        let xs = &NODE_MACH;
        let n = xs.len();
        let secant = |i: usize| (ys[i + 1] - ys[i]) / (xs[i + 1] - xs[i]);
        let slope = |i: usize| {
            if i == 0 || i == n - 1 {
                let j = i.min(n - 2);
                return secant(j);
            }
            let (a, b) = (secant(i - 1), secant(i));
            if a * b <= 0.0 {
                0.0
            } else {
                let (ha, hb) = (xs[i] - xs[i - 1], xs[i + 1] - xs[i]);
                let (w1, w2) = (2.0 * hb + ha, hb + 2.0 * ha);
                (w1 + w2) / (w1 / a + w2 / b)
            }
        };
        let slopes = (0..n).map(slope).collect();
        Self { ys, slopes }
    }

    /// `(value, slope)` at `mach`, held at the end values.
    fn at(&self, mach: f64) -> (f64, f64) {
        let xs = &NODE_MACH;
        let n = xs.len();
        let m = mach.clamp(xs[0], xs[n - 1]);
        let k = xs.partition_point(|&x| x <= m).clamp(1, n - 1);
        let (x0, x1) = (xs[k - 1], xs[k]);
        let (y0, y1, d0, d1) = (self.ys[k - 1], self.ys[k], self.slopes[k - 1], self.slopes[k]);
        let hh = x1 - x0;
        let t = (m - x0) / hh;
        let (t2, t3) = (t * t, t * t * t);
        let v = (2.0 * t3 - 3.0 * t2 + 1.0) * y0 + (t3 - 2.0 * t2 + t) * hh * d0 + (-2.0 * t3 + 3.0 * t2) * y1 + (t3 - t2) * hh * d1;
        let dv = ((6.0 * t2 - 6.0 * t) * y0 + (3.0 * t2 - 4.0 * t + 1.0) * hh * d0 + (-6.0 * t2 + 6.0 * t) * y1 + (3.0 * t2 - 2.0 * t) * hh * d1) / hh;
        (v, dv)
    }
}

/// `f(0), f(1), .. f(n - 1)`, the calls spread over the cores (each is independent of the others, so the result is the sequential one).
fn par_map<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(n);
    if threads < 2 {
        return (0..n).map(f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut done: Vec<(usize, T)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= n {
                            return mine;
                        }
                        mine.push((i, f(i)));
                    }
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().expect("a Mach-box solve panicked")).collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// Lift slope and centre of pressure of a planform against Mach number: the Mach-box solution at the nodes of
/// [`NODE_MACH`], interpolated monotonically in between, and the tip-loss scaling of linear theory beyond the last node.
#[derive(Debug)]
pub(super) struct WingTable {
    /// `beta CL_alpha` at the nodes (the Ackeret limit of the infinite wing is 4).
    g: Curve,
    /// `x_cp` at the nodes.
    xcp: Curve,
    /// The planform, for the roll integrals ([`WingTable::roll_integrals`]), solved on first use.
    plan: Planform,
    /// Cached roll-integral curves keyed by quantised `r_cr = r_body / c_r` bits.
    roll: Mutex<HashMap<u64, Arc<[Curve; 3]>>>,
}

/// Mach numbers of the nodes.
pub(super) const NODE_MACH: [f64; 13] = [1.05, 1.1, 1.15, 1.2, 1.3, 1.4, 1.5, 1.7, 2.0, 2.5, 3.0, 4.0, 5.0];

impl WingTable {
    fn build(plan: &Planform) -> Self {
        // one job per node and lattice, the finest nodes (the dearest) first
        let n = NODE_MACH.len();
        let runs = par_map(2 * n, |i| load_solutions(plan, NODE_MACH[n - 1 - i / 2], i % 2 == 1));
        let sol: Vec<WingLoad> = (0..n).map(|k| extrapolate_load(plan, NODE_MACH[k], runs[2 * (n - 1 - k)], runs[2 * (n - 1 - k) + 1])).collect();
        let g = NODE_MACH.iter().zip(&sol).map(|(&m, l)| (m * m - 1.0).sqrt() * l.cl_alpha).collect();
        Self { g: Curve::new(g), xcp: Curve::new(sol.iter().map(|l| l.x_cp).collect()), plan: *plan, roll: Mutex::new(HashMap::new()) }
    }

    /// The roll integrals `[L0, forcing, damping]` of one exposed panel on a body of radius `r_cr` (in units of `cr`; integrals in units of `cr^2`, `cr^3`, `cr^4`),
    /// solved by antisymmetric (`sigma = -1`) Mach-box over the centerline-extended wing `b + 2R` (AP09 s. 2.5 eq. 8), interpolated monotonically across the nodes and scaled with `1/beta` above Mach 5.
    pub(super) fn roll_integrals(&self, mach: f64, r_cr: f64) -> [f64; 3] {
        let key = ((r_cr * 1e4).round() / 1e4).to_bits();
        let nodes = {
            let mut guard = self.roll.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            guard
                .entry(key)
                .or_insert_with(|| {
                    let n = NODE_MACH.len();
                    let runs = par_map(4 * n, |i| roll_variant(&self.plan, r_cr, NODE_MACH[n - 1 - i / 4], (i / 2) % 2 == 1, i % 2));
                    let solved: Vec<[f64; 3]> = (0..n)
                        .map(|k| {
                            let at = 4 * (n - 1 - k);
                            let run = |fine: usize| roll_runs(std::array::from_fn(|v| runs[at + 2 * fine + v]));
                            combine_roll(&self.plan, r_cr, NODE_MACH[k], run(0), run(1))
                        })
                        .collect();
                    Arc::new([0, 1, 2].map(|k| Curve::new(solved.iter().map(|n| n[k]).collect())))
                })
                .clone()
        };
        let last = NODE_MACH[NODE_MACH.len() - 1];
        let m = mach.clamp(NODE_MACH[0], last);
        let col = |k: usize| nodes[k].at(m).0;
        let scale = if mach > last { (last * last - 1.0).sqrt() / (mach * mach - 1.0).sqrt() } else { 1.0 };
        [col(0) * scale, col(1) * scale, col(2) * scale]
    }

    /// `CL_alpha` of the pair (per rad, on its planform area) and its derivative with respect to Mach number, at `mach >= 1.05`.
    pub(super) fn cl_alpha(&self, mach: f64) -> (f64, f64) {
        let last = NODE_MACH[NODE_MACH.len() - 1];
        let (g, dg) = if mach <= last {
            self.g.at(mach)
        } else {
            // beyond the table the loss against the two-dimensional value 4/beta of the tips scales with 1/beta
            let (g5, _) = self.g.at(last);
            let b5 = (last * last - 1.0).sqrt();
            let b = (mach * mach - 1.0).sqrt();
            let g = 4.0 - (4.0 - g5) * b5 / b;
            let dg = (4.0 - g5) * b5 / (b * b) * mach / b;
            (g, dg)
        };
        let b = (mach * mach - 1.0).sqrt();
        let cl = g / b;
        (cl, dg / b - g * mach / (b * b * b))
    }

    /// Centre of pressure of the pair from the root leading edge as a fraction of the root chord. Below the first node (Mach 1.05)
    /// the curve continues with its slope there, so the caller's blend to the subsonic value has no corner at the node.
    pub(super) fn x_cp(&self, mach: f64) -> f64 {
        if mach >= NODE_MACH[0] {
            return self.xcp.at(mach).0;
        }
        let (v, d) = self.xcp.at(NODE_MACH[0]);
        (v + d * (mach - NODE_MACH[0])).clamp(0.0, 1.0)
    }
}

/// Tables of the planforms met so far, shared by every [`Aero`](super::Aero) built on the same fin geometry. Each is solved once even when
/// several flights ask for it at the same time.
static CACHE: LazyLock<Mutex<HashMap<[u64; 5], Arc<OnceLock<Arc<WingTable>>>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// A planform whose table is computed when first needed (a subsonic flight never pays for it) and shared between clones.
#[derive(Clone, Debug)]
pub(super) struct LazyWing {
    plan: Planform,
    cell: Arc<OnceLock<Arc<WingTable>>>,
}

impl LazyWing {
    pub(super) fn new(plan: Planform) -> Self {
        Self { plan, cell: Arc::new(OnceLock::new()) }
    }

    pub(super) fn table(&self) -> &WingTable {
        self.cell.get_or_init(|| {
            // the load depends on the shape ratios only: key the cache on them, to the digits that matter
            let q = |x: f64| ((x * 1e6).round() / 1e6).to_bits();
            let p = &self.plan;
            let key = [q(p.span / p.cr), q(p.ct / p.cr), q(p.sweep / p.cr), u64::from(p.elliptical), 0];
            let slot = CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).entry(key).or_default().clone();
            slot.get_or_init(|| {
                Arc::new(WingTable::build(&Planform { cr: 1.0, ct: p.ct / p.cr, sweep: p.sweep / p.cr, span: p.span / p.cr, elliptical: p.elliptical }))
            })
            .clone()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    /// Complete elliptic integral of the second kind `E(k)` by the arithmetic-geometric mean.
    fn ellipe(k: f64) -> f64 {
        let (mut a, mut b) = (1.0, (1.0 - k * k).sqrt());
        let mut c2 = k * k;
        let mut sum = 0.5 * c2;
        let mut pow = 0.5;
        for _ in 0..30 {
            let an = 0.5 * (a + b);
            let c = 0.5 * (a - b);
            b = (a * b).sqrt();
            a = an;
            pow *= 2.0;
            c2 = c * c;
            sum += pow * c2;
        }
        PI / (2.0 * a) * (1.0 - sum)
    }

    fn rect(aspect_beta: f64, beta: f64) -> Planform {
        // `A = 2 s / c`
        Planform { cr: 1.0, ct: 1.0, sweep: 0.0, span: 0.5 * aspect_beta / beta, elliptical: false }
    }

    fn delta(n: f64) -> Planform {
        Planform { cr: 1.0, ct: 0.0, sweep: 1.0, span: 1.0 / n, elliptical: false }
    }

    fn mach_of(beta: f64) -> f64 {
        (1.0 + beta * beta).sqrt()
    }

    #[test]
    fn ellipe_known_values() {
        assert!((ellipe(0.0) - PI / 2.0).abs() < 1e-12);
        assert!((ellipe(1.0 - 1e-12) - 1.0).abs() < 1e-5);
        assert!((ellipe(0.5) - 1.467_462_209_3).abs() < 1e-8);
    }

    #[test]
    fn the_rectangular_wing_has_the_ackeret_slope_with_the_tip_loss() {
        // Ackeret / Busemann: CL_alpha = 4/beta (1 - 1/(2 A beta)) for A beta >= 1
        for ab in [1.5, 2.0, 4.0, 8.0] {
            let beta = 1.0;
            let l = solve(&rect(ab, beta), mach_of(beta));
            let exact = 4.0 / beta * (1.0 - 1.0 / (2.0 * ab));
            assert!((l.cl_alpha / exact - 1.0).abs() < 0.015, "A beta {ab}: {} vs {exact}", l.cl_alpha);
            if ab >= 2.0 {
                // the load at chord station x is 4/beta (2 s - x/beta) while the tip cones do not overlap: centre of pressure
                // of the rectangle `[s - 1/(3 beta)] / [2 s - 1/(2 beta)]` chords from the leading edge
                let s = 0.5 * ab / beta;
                let xcp = (s - 1.0 / (3.0 * beta)) / (2.0 * s - 1.0 / (2.0 * beta));
                assert!((l.x_cp - xcp).abs() < 0.01, "A beta {ab}: x_cp {} vs {xcp}", l.x_cp);
            }
        }
    }

    #[test]
    fn the_triangular_wing_with_supersonic_edges_is_two_dimensional() {
        // Lagerstrom / Brown: beta cot(Lambda) >= 1 gives CL_alpha = 4/beta, the wing does not know it is finite
        for (n, beta) in [(0.5, 1.0), (0.4, 1.3), (1.0, 1.0)] {
            let l = solve(&delta(n), mach_of(beta));
            assert!((l.cl_alpha * beta / 4.0 - 1.0).abs() < 0.015, "n {n} beta {beta}: {}", l.cl_alpha * beta / 4.0);
            assert!((l.x_cp - 2.0 / 3.0).abs() < 0.01, "centre of pressure {}", l.x_cp);
        }
    }

    #[test]
    fn the_triangular_wing_with_subsonic_edges_follows_lagerstrom() {
        // CL_alpha = 2 pi cot(Lambda) / E(sqrt(1 - m^2)), m = beta cot(Lambda), cot(Lambda) = 1/n
        for (n, beta, tol) in [(2.0, 1.0, 0.02), (1.0, 0.5, 0.02), (1.0, 0.6, 0.03), (1.0, 0.8, 0.04)] {
            let m = beta / n;
            let exact = 2.0 * PI / n / ellipe((1.0 - m * m).sqrt());
            let l = solve(&delta(n), mach_of(beta));
            assert!((l.cl_alpha / exact - 1.0).abs() < tol, "m {m}: {} vs {exact}", l.cl_alpha);
        }
    }

    #[test]
    fn a_slender_wing_tends_to_the_slender_body_slope() {
        // A beta -> 0: CL_alpha = pi A / 2 with A the aspect ratio of the pair (here a rectangle, A = 2 s / c); its
        // centre of pressure is at the leading edge (the lift of a constant-span slender wing is all generated there)
        for (s, beta) in [(0.1, 1.0), (0.5, 0.5)] {
            let p = Planform { cr: 1.0, ct: 1.0, sweep: 0.0, span: s, elliptical: false };
            let l = solve(&p, mach_of(beta));
            let slender = 0.5 * PI * (2.0 * s);
            assert!((l.cl_alpha / slender - 1.0).abs() < 0.04, "{} vs {slender}", l.cl_alpha);
            assert!(l.x_cp < 0.05, "centre of pressure {}", l.x_cp);
        }
    }

    #[test]
    fn a_slender_fin_of_any_span_has_a_finite_lift_that_follows_the_slender_law() {
        // C1: below `beta span/c_r` of about 0.026 the lattice had one row, the Richardson extrapolation was 0/0 and the table build took seconds.
        // Rectangular, swept and elliptical panels from 0.8 % to 20 % of the root chord at every node; slender-wing theory: CL_alpha = pi A/2 = 2 pi s^2/S
        let start = std::time::Instant::now();
        for ratio in [0.008, 0.026, 0.05, 0.2] {
            for plan in [
                Planform { cr: 1.0, ct: 1.0, sweep: 0.0, span: ratio, elliptical: false },
                Planform { cr: 1.0, ct: 0.4, sweep: 0.5, span: ratio, elliptical: false },
                Planform { cr: 1.0, ct: 0.0, sweep: 0.0, span: ratio, elliptical: true },
            ] {
                for m in NODE_MACH {
                    let l = solve(&plan, m);
                    let slender = 2.0 * PI * plan.span * plan.span / plan.pair_area();
                    assert!(l.cl_alpha.is_finite() && l.cl_alpha > 0.0 && l.x_cp.is_finite(), "{ratio} {m} {l:?} {plan:?}");
                    assert!(l.x_cp > -0.05 && l.x_cp < 1.5, "{ratio} {m} {l:?} {plan:?}");
                    if ratio * (m * m - 1.0f64).sqrt() < 0.1 {
                        assert!((l.cl_alpha / slender - 1.0).abs() < 1e-9, "{ratio} {m}");
                    }
                    if ratio <= 0.05 {
                        let r = solve_roll(&plan, m);
                        assert!(r.iter().all(|v| v.is_finite() && *v > 0.0), "{ratio} {m} {r:?}");
                    }
                }
            }
        }
        assert!(start.elapsed().as_secs_f64() < 30.0, "{:?}", start.elapsed());
        // the centre of pressure of the slender limit: leading edge for a rectangle, 2/3 of the sweep, 1/6 of the chord for the ellipse
        let (rect, swept, ell) = (
            solve(&Planform { cr: 1.0, ct: 1.0, sweep: 0.0, span: 0.01, elliptical: false }, 2.0),
            solve(&Planform { cr: 1.0, ct: 0.4, sweep: 0.5, span: 0.01, elliptical: false }, 2.0),
            solve(&Planform { cr: 1.0, ct: 0.0, sweep: 0.0, span: 0.01, elliptical: true }, 2.0),
        );
        assert!(rect.x_cp.abs() < 1e-3 && (swept.x_cp - 1.0 / 3.0).abs() < 1e-3 && (ell.x_cp - 1.0 / 6.0).abs() < 1e-3, "{rect:?} {swept:?} {ell:?}");
        // and joins the lattice without a jump across the blend
        let at = |sp: f64| solve(&Planform { cr: 1.0, ct: 0.4, sweep: 0.5, span: sp, elliptical: false }, mach_of(1.0));
        for sp in [0.1, 0.15, 0.2] {
            let (a, b) = (at(sp * 0.999), at(sp * 1.001));
            assert!((a.cl_alpha / b.cl_alpha - 1.0).abs() < 0.02 && (a.x_cp - b.x_cp).abs() < 0.02, "{sp}: {a:?} {b:?}");
        }
    }

    #[test]
    fn coinciding_box_sizes_do_not_extrapolate() {
        assert_eq!(extrapolate(0.02, 1.5, 0.02, 1.7), 1.7);
        assert!((extrapolate(0.04, 1.2, 0.02, 1.1) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn the_roll_integrals_of_a_panel_alone_are_reciprocal_and_tend_to_the_strip_values_of_a_tall_panel() {
        // a tall rectangle (A beta = 16) at beta = 1: antisymmetric across the root (`sigma = -1`), so the tip and root Mach cones
        // each remove lift from the two-dimensional value `4/beta` (`L0 -> 4 s - ~2`, `L1 -> 2 s^2`, `L2 -> 4 s^3 / 3`)
        let (s, beta) = (8.0, 1.0);
        let plan = Planform { cr: 1.0, ct: 1.0, sweep: 0.0, span: s, elliptical: false };
        let [l0, l1, l2] = solve_roll(&plan, mach_of(beta));
        assert!((l0 / (4.0 * s) - 1.0).abs() < 0.08, "L0 {l0}");
        assert!((l1 / (2.0 * s * s) - 1.0).abs() < 0.08, "L1 {l1}");
        assert!((l2 / (4.0 * s * s * s / 3.0) - 1.0).abs() < 0.10, "L2 {l2}");
        // the cones of the tip and antisymmetric root only take lift away
        assert!(l0 < 4.0 * s && l2 < 4.0 * s * s * s / 3.0);
        // (the two runs inside `solve_roll` agree on it to the accuracy of the Mach boxes)
        let (_, _, _, (a_l0, a_l1)) = mach_box_general(&plan, 0.0, beta, 24, 1.0, false);
        let (_, _, _, (b_l0, b_l1)) = mach_box_general(&plan, 0.0, beta, 24, 1.0, true);
        let _ = (a_l0, b_l1);
        assert!((a_l1 / b_l0 - 1.0).abs() < 0.03, "{a_l1} vs {b_l0}");
    }

    #[test]
    fn the_table_interpolates_and_extrapolates_continuously() {
        let t = WingTable::build(&rect(2.0, 1.0));
        let (a, _) = t.cl_alpha(5.0);
        let (b, _) = t.cl_alpha(5.0001);
        assert!((a - b).abs() < 1e-3);
        let (hi, _) = t.cl_alpha(10.0);
        assert!(hi > 0.0 && hi * (99f64).sqrt() < 4.0 + 1e-9);
        let (c, dc) = t.cl_alpha(2.2);
        let (c2, _) = t.cl_alpha(2.2001);
        assert!(((c2 - c) / 1e-4 - dc).abs() < 0.02 * dc.abs().max(0.1));
    }
}
