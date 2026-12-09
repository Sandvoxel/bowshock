//! Wing-body interference charts of NACA Rep. 1307 (Pitts, Nielsen and Kaattari, 1957): the lift the wing carries onto the body `K_B(W)` of the
//! supersonic planar model (Charts 4(a) and 4(b)) and where the carried lift acts (Chart 14).
//!
//! The values are read from the report's charts (scans of NTRS 19930091008, digitised at 300 dpi; +-2 %, +-5 % for `X <= 0.3`), not computed.
//! Chart 4 plots `Y = K_B(W) beta (C_L,alpha)_W (1 + lambda)(s/r - 1)` against `X = 2 beta r/c_r` for the curves of `beta m`, `m = cot(Lambda_LE)`
//! (`beta m` infinite is an unswept leading edge). The report charts only the two limits, no afterbody (4(b): the body ends at the wing trailing edge) and a
//! long afterbody (4(a)); the interpolation in between is [`afterbody_weight`], an own estimate.

// Chart 4(b), no afterbody, and 4(a), long afterbody: `Y` for the curves of `beta m` (columns, ascending) at the `X` of the rows.
const NO_AFTERBODY_BM: [f64; 8] = [0.2, 0.4, 0.6, 0.8, 1.0, 2.0, 4.0, f64::INFINITY];
const NO_AFTERBODY_X: [f64; 22] = [0.2, 0.3, 0.4, 0.5, 0.6, 0.8, 1.0, 1.2, 1.4, 1.6, 1.8, 2.0, 2.2, 2.4, 2.6, 2.8, 3.0, 3.2, 3.4, 3.6, 3.8, 3.9];
#[rustfmt::skip]
const NO_AFTERBODY_Y: [[f64; 8]; 22] = [
    [0.948, 1.853, 2.576, 3.099, 3.612, 4.549, 5.23, 6.142],
    [0.819, 1.612, 2.238, 2.679, 3.189, 4.028, 4.644, 5.464],
    [0.711, 1.412, 1.948, 2.32, 2.817, 3.571, 4.115, 4.85],
    [0.621, 1.246, 1.703, 2.019, 2.493, 3.175, 3.646, 4.304],
    [0.531, 1.076, 1.465, 1.726, 2.155, 2.761, 3.154, 3.736],
    [0.435, 0.89, 1.22, 1.424, 1.787, 2.29, 2.607, 3.1],
    [0.359, 0.73, 1.013, 1.173, 1.474, 1.867, 2.135, 2.537],
    [0.31, 0.612, 0.858, 0.985, 1.24, 1.551, 1.79, 2.119],
    [0.274, 0.525, 0.74, 0.841, 1.062, 1.325, 1.538, 1.815],
    [0.245, 0.456, 0.646, 0.734, 0.929, 1.162, 1.349, 1.59],
    [0.218, 0.402, 0.568, 0.653, 0.827, 1.036, 1.202, 1.419],
    [0.194, 0.36, 0.503, 0.589, 0.748, 0.933, 1.083, 1.284],
    [0.172, 0.329, 0.451, 0.533, 0.685, 0.846, 0.985, 1.172],
    [0.153, 0.303, 0.41, 0.488, 0.632, 0.773, 0.906, 1.072],
    [0.138, 0.28, 0.379, 0.455, 0.586, 0.712, 0.838, 0.984],
    [0.124, 0.257, 0.351, 0.426, 0.547, 0.662, 0.775, 0.907],
    [0.111, 0.236, 0.327, 0.398, 0.51, 0.618, 0.72, 0.84],
    [0.101, 0.218, 0.307, 0.372, 0.472, 0.576, 0.673, 0.785],
    [0.093, 0.201, 0.291, 0.347, 0.437, 0.543, 0.632, 0.739],
    [0.087, 0.187, 0.278, 0.326, 0.407, 0.514, 0.594, 0.698],
    [0.085, 0.175, 0.27, 0.309, 0.382, 0.486, 0.565, 0.664],
    [0.084, 0.168, 0.268, 0.298, 0.367, 0.47, 0.546, 0.643],
];

const AFTERBODY_BM: [f64; 18] = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.2, 1.6, 2.0, 3.0, 4.0, 7.0, 10.0, f64::INFINITY];
const AFTERBODY_X: [f64; 15] = [0.2, 0.4, 0.6, 0.8, 1.0, 1.2, 1.4, 1.6, 1.8, 2.0, 2.4, 2.8, 3.2, 3.6, 3.9];
#[rustfmt::skip]
const AFTERBODY_Y: [[f64; 18]; 15] = [
    [0.54, 1.09, 1.64, 2.09, 2.52, 2.93, 3.28, 3.38, 3.63, 3.89, 4.35, 4.72, 5.04, 5.42, 5.46, 5.74, 5.88, 6.42],
    [0.42, 0.92, 1.39, 1.83, 2.22, 2.57, 2.89, 3.15, 3.41, 3.59, 3.9, 4.27, 4.55, 4.96, 5.21, 5.59, 5.74, 6.2],
    [0.34, 0.8, 1.23, 1.63, 1.99, 2.3, 2.61, 2.84, 3.08, 3.26, 3.55, 3.92, 4.17, 4.57, 4.82, 5.17, 5.33, 5.74],
    [0.31, 0.74, 1.14, 1.51, 1.86, 2.16, 2.44, 2.67, 2.89, 3.06, 3.34, 3.71, 3.95, 4.33, 4.57, 4.91, 5.06, 5.46],
    [0.28, 0.68, 1.06, 1.41, 1.74, 2.03, 2.29, 2.52, 2.72, 2.87, 3.15, 3.51, 3.74, 4.11, 4.34, 4.65, 4.8, 5.19],
    [0.27, 0.63, 1.0, 1.32, 1.65, 1.92, 2.17, 2.39, 2.59, 2.73, 2.99, 3.34, 3.56, 3.92, 4.14, 4.45, 4.58, 4.97],
    [0.25, 0.6, 0.95, 1.26, 1.56, 1.83, 2.07, 2.28, 2.47, 2.61, 2.86, 3.19, 3.41, 3.75, 3.97, 4.27, 4.4, 4.77],
    [0.24, 0.57, 0.9, 1.2, 1.49, 1.75, 1.98, 2.18, 2.37, 2.5, 2.73, 3.06, 3.27, 3.61, 3.82, 4.11, 4.25, 4.6],
    [0.23, 0.54, 0.85, 1.15, 1.42, 1.67, 1.91, 2.09, 2.29, 2.41, 2.63, 2.94, 3.15, 3.48, 3.69, 3.97, 4.11, 4.45],
    [0.22, 0.51, 0.81, 1.1, 1.36, 1.61, 1.84, 2.01, 2.2, 2.33, 2.54, 2.84, 3.04, 3.37, 3.58, 3.85, 3.99, 4.31],
    [0.21, 0.47, 0.75, 1.02, 1.27, 1.5, 1.73, 1.88, 2.06, 2.19, 2.38, 2.67, 2.86, 3.17, 3.37, 3.64, 3.77, 4.08],
    [0.2, 0.44, 0.7, 0.95, 1.2, 1.41, 1.63, 1.77, 1.95, 2.08, 2.25, 2.53, 2.72, 3.02, 3.2, 3.46, 3.59, 3.89],
    [0.19, 0.42, 0.67, 0.92, 1.14, 1.34, 1.55, 1.69, 1.86, 1.98, 2.15, 2.41, 2.6, 2.89, 3.06, 3.31, 3.44, 3.72],
    [0.18, 0.4, 0.65, 0.89, 1.1, 1.29, 1.48, 1.63, 1.79, 1.9, 2.08, 2.33, 2.5, 2.79, 2.95, 3.19, 3.31, 3.58],
    [0.16, 0.4, 0.64, 0.89, 1.09, 1.26, 1.43, 1.58, 1.74, 1.86, 2.04, 2.28, 2.44, 2.73, 2.89, 3.12, 3.23, 3.48],
];

/// The interval `[i, i + 1]` of the `n` ascending nodes (`node(k)` the `k`-th) that `x` lies in (clamped to the ends) and the fraction along it.
fn locate(n: usize, node: impl Fn(usize) -> f64, x: f64) -> (usize, f64) {
    // the first node above `x`
    let (mut lo, mut hi) = (0, n);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if node(mid) <= x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    let i = lo.clamp(1, n - 1) - 1;
    let f = ((x - node(i)) / (node(i + 1) - node(i))).clamp(0.0, 1.0);
    (i, f)
}

/// Bilinear value of a chart at `x` and `beta_m`, in the curve variable `beta m/(1 + beta m)` (0 to 1, so the unswept edge is a finite
/// node); below the lowest curve proportional to `beta m` (the curves are, at the left edge). Beyond the last `X` of the chart (**own extrapolation**; the
/// value was held constant, 54 % above the asymptote at `X = 6`) it falls as `(X_last/X)^p`: `p = 1` where given (Chart 4(b): the product `X Y` of its unswept curve is 2.57,
/// 2.52, 2.51 at `X` = 2, 3, 3.9, the planar model's carried lift tending to a constant), else the power the chart's own last two rows fall with (Chart 4(a), whose
/// product keeps rising: its ordinate falls like `X^-0.35` over the last rows).
fn chart<const N: usize, const C: usize>(xs: &[f64; N], bms: &[f64; C], y: &[[f64; C]; N], x: f64, beta_m: f64, power: Option<f64>) -> f64 {
    let u = |b: f64| if b.is_finite() { b / (1.0 + b) } else { 1.0 };
    let (i, fx) = locate(N, |k| xs[k], x);
    let at = |row: &[f64; C]| {
        if beta_m < bms[0] {
            return row[0] * beta_m.max(0.0) / bms[0];
        }
        let (j, fu) = locate(C, |k| u(bms[k]), u(beta_m));
        row[j] + (row[j + 1] - row[j]) * fu
    };
    let (a, b) = (at(&y[i]), at(&y[i + 1]));
    let value = a + (b - a) * fx;
    let last = xs[N - 1];
    if x <= last {
        return value;
    }
    let p = power.unwrap_or_else(|| {
        let (prev, now) = (at(&y[N - 2]), at(&y[N - 1]));
        if prev > now && now > 0.0 {
            (prev / now).ln() / (last / xs[N - 2]).ln()
        } else {
            0.0
        }
    });
    value * (last / x).powf(p)
}

/// `Y` of Chart 4(b) (`afterbody` false) or 4(a) (true) at `X = 2 beta r/c_r` and `beta m`.
pub(super) fn carry_over_ordinate(afterbody: bool, x: f64, beta_m: f64) -> f64 {
    if afterbody {
        chart(&AFTERBODY_X, &AFTERBODY_BM, &AFTERBODY_Y, x, beta_m, None)
    } else {
        chart(&NO_AFTERBODY_X, &NO_AFTERBODY_BM, &NO_AFTERBODY_Y, x, beta_m, Some(1.0))
    }
}

/// Linear interpolation in sorted `(x, value)` nodes, held constant beyond them.
fn table(nodes: &[(f64, f64)], x: f64) -> f64 {
    let (i, f) = locate(nodes.len(), |k| nodes[k].0, x);
    nodes[i].1 + (nodes[i + 1].1 - nodes[i].1) * f
}

/// Centre `(x/c_r)_B(W)` of the carried-over lift at supersonic speeds, in root chords behind the root leading edge, against `X = beta d/c_r`
/// (Chart 14(b) without and 14(a) with afterbody; the curves of `beta m` lie within 0.01-0.03 of each other and are averaged). Chart 14(b) is 0.5 at `X = 0`,
/// rises to 0.667 by `X = 1` and stays; 14(a) keeps rising behind the trailing edge (1.43 at `X = 2`).
pub(super) fn carry_centre_supersonic(afterbody: bool, x: f64) -> f64 {
    const NO_AFTERBODY: [(f64, f64); 11] = [
        (0.0, 0.497),
        (0.1, 0.55),
        (0.2, 0.583),
        (0.3, 0.611),
        (0.4, 0.637),
        (0.5, 0.65),
        (0.6, 0.657),
        (0.7, 0.662),
        (0.8, 0.665),
        (1.0, 0.667),
        (10.0, 0.667),
    ];
    const AFTERBODY: [(f64, f64); 16] = [
        (0.0, 0.51),
        (0.1, 0.56),
        (0.2, 0.62),
        (0.3, 0.67),
        (0.4, 0.73),
        (0.5, 0.79),
        (0.6, 0.83),
        (0.7, 0.88),
        (0.8, 0.93),
        (1.0, 1.02),
        (1.2, 1.11),
        (1.4, 1.18),
        (1.6, 1.27),
        (1.8, 1.35),
        (2.0, 1.43),
        (2.2, 1.51),
    ];
    if afterbody {
        let last = AFTERBODY[AFTERBODY.len() - 1];
        // beyond the last node the chart is read as about 1.7-1.9 at 2.8, held at 1.8 from there
        if x > 2.8 {
            1.8
        } else if x > last.0 {
            last.1 + (1.8 - last.1) * (x - last.0) / (2.8 - last.0)
        } else {
            table(&AFTERBODY, x)
        }
    } else {
        table(&NO_AFTERBODY, x)
    }
}

/// Centre `(x/c_r)_B(W)` of the lift the wing carries onto the body at subsonic speeds, from the leading-edge root juncture in root chords
/// (Chart 16, lifting-line image vortices; read from the chart, +-0.005), against `beta A` of the exposed wing alone, the taper ratio `lambda` and
/// `tau = r/s`. A rectangular wing (`lambda = 1`) has one curve for every `tau`; for a taper of 0 and 1/2 only the plateau for `beta A >= 4` is read, 0.25 at
/// `tau = 0` and 0.195/0.173/0.163 (`lambda = 0`) and 0.222/0.211/0.204 (`lambda = 1/2`) at `tau = 0.2/0.4/0.6`; below `beta A = 4` those curves are taken
/// to fall like the rectangular one (own assumption, the chart is not read there).
pub(super) fn carry_centre_subsonic(beta_a: f64, plateau: f64) -> f64 {
    const RECT: [(f64, f64); 8] = [(0.0, 0.04), (0.5, 0.100), (1.0, 0.158), (1.5, 0.192), (2.0, 0.212), (3.0, 0.232), (4.0, 0.244), (5.0, 0.249)];
    let rect = table(&RECT, beta_a.max(0.0));
    rect * plateau / 0.249
}

/// The plateau (`beta A >= 4`) of the curve of [`carry_centre_subsonic`] for the taper ratio `taper` and `tau`: it belongs to the fin and not to the flight
/// condition, so it is worked out once.
pub(super) fn carry_plateau(taper: f64, tau: f64) -> f64 {
    let zero = table(&[(0.0, 0.25), (0.2, 0.195), (0.4, 0.173), (0.6, 0.163)], tau);
    let half = table(&[(0.0, 0.25), (0.2, 0.222), (0.4, 0.211), (0.6, 0.204)], tau);
    if taper >= 0.5 {
        half + (0.249 - half) * (taper - 0.5) / 0.5
    } else {
        zero + (half - zero) * taper / 0.5
    }
}

/// Share of the extra lift of a long afterbody (Chart 4(a) over 4(b)) that an afterbody of `length` behind the wing trailing edge gives, for a body of
/// radius `r` at `beta`: the planar model's afterbody reaches the Mach line from the trailing-edge root juncture, `beta r` behind the trailing edge at the
/// body-wing junction, so a longer afterbody changes nothing more. Behind the trailing edge the first stretch is the most effective (Lagerstrom and Graham,
/// Douglas SM-13743, 1950, as summarised by Nielsen and Kaattari, NACA RM A51J04: "the first few body diameters of afterbody length are the most
/// effective"): the share is `l (2 - l)` of `l = length/(beta r)`. **Own estimate**: Rep. 1307 charts only the two limits.
pub(super) fn afterbody_weight(length: f64, beta: f64, r: f64) -> f64 {
    let l = (length / (beta * r).max(1e-12)).clamp(0.0, 1.0);
    l * (2.0 - l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_charts_return_their_digitised_nodes_and_interpolate_between_them() {
        // nodes: Chart 4(b) X = 1.0, beta m = 1 and infinity; Chart 4(a) X = 2.0, beta m = 4
        assert!((carry_over_ordinate(false, 1.0, 1.0) - 1.474).abs() < 1e-9);
        assert!((carry_over_ordinate(false, 1.0, f64::INFINITY) - 2.537).abs() < 1e-9);
        assert!((carry_over_ordinate(true, 2.0, 4.0) - 3.58).abs() < 1e-9);
        // between X nodes and between curves: monotone, bracketed by the neighbours
        let y = carry_over_ordinate(false, 1.1, 1.5);
        assert!(y > carry_over_ordinate(false, 1.2, 1.0) && y < carry_over_ordinate(false, 1.0, 2.0));
        // an unswept edge (infinite beta m) is the largest, ordinates fall with X and rise with beta m
        for afterbody in [false, true] {
            let mut last = f64::INFINITY;
            for x in [0.2, 0.5, 1.0, 2.0, 3.9] {
                let v = carry_over_ordinate(afterbody, x, 2.0);
                assert!(v < last, "afterbody {afterbody} X {x}: {v} after {last}");
                last = v;
                assert!(carry_over_ordinate(afterbody, x, 1.0) < v && v < carry_over_ordinate(afterbody, x, f64::INFINITY));
            }
        }
        // the curves fall to zero with beta m (a highly swept edge carries nothing), proportionally below the lowest curve
        assert!(carry_over_ordinate(false, 1.0, 0.1) < 0.5 * carry_over_ordinate(false, 1.0, 0.2) + 1e-12);
        // the afterbody always adds, and by little where the body is small
        for x in [0.2, 1.0, 3.0] {
            assert!(carry_over_ordinate(true, x, f64::INFINITY) > carry_over_ordinate(false, x, f64::INFINITY));
        }
        assert!(carry_over_ordinate(true, 0.2, f64::INFINITY) < 1.06 * carry_over_ordinate(false, 0.2, f64::INFINITY));
    }

    #[test]
    fn the_chart_ordinate_falls_beyond_the_last_x_instead_of_holding() {
        // C7: Chart 4(b), unswept edge: X Y is flat (2.57, 2.52, 2.51) so Y(X) = Y(3.9) 3.9/X beyond the chart
        let y39 = carry_over_ordinate(false, 3.9, f64::INFINITY);
        assert!((y39 - 0.643).abs() < 1e-12);
        for x in [4.0, 6.0, 8.0] {
            assert!((carry_over_ordinate(false, x, f64::INFINITY) - y39 * 3.9 / x).abs() < 1e-12, "X {x}");
        }
        // 4(a) continues with its own last slope and keeps falling, continuously
        let (a39, a6, a8) = (carry_over_ordinate(true, 3.9, 2.0), carry_over_ordinate(true, 6.0, 2.0), carry_over_ordinate(true, 8.0, 2.0));
        assert!(a39 > a6 && a6 > a8 && a8 > 0.0);
        assert!((carry_over_ordinate(true, 3.9 + 1e-9, 2.0) - a39).abs() < 1e-6);
    }

    #[test]
    fn the_carry_over_centres_follow_charts_14_and_16() {
        // 14(b): half the root chord at X = 0, two thirds from X = 1
        assert!((carry_centre_supersonic(false, 0.0) - 0.5).abs() < 0.01 && (carry_centre_supersonic(false, 1.0) - 0.667).abs() < 1e-9);
        assert!((carry_centre_supersonic(false, 5.0) - 0.667).abs() < 1e-9);
        // 14(a): 1.02 at X = 1, 1.43 at 2, held at 1.8 from 2.8
        assert!((carry_centre_supersonic(true, 1.0) - 1.02).abs() < 1e-9 && (carry_centre_supersonic(true, 2.0) - 1.43).abs() < 1e-9);
        assert!((carry_centre_supersonic(true, 2.8) - 1.8).abs() < 1e-9 && (carry_centre_supersonic(true, 9.0) - 1.8).abs() < 1e-9);
        // the afterbody always puts the lift further back
        for x in [0.1, 0.5, 1.0, 2.0] {
            assert!(carry_centre_supersonic(true, x) > carry_centre_supersonic(false, x));
        }
    }

    #[test]
    fn the_afterbody_weight_is_front_loaded_and_saturates_at_the_mach_line_reach() {
        assert_eq!(afterbody_weight(0.0, 1.5, 0.02), 0.0);
        let reach = 1.5 * 0.02;
        assert_eq!(afterbody_weight(reach, 1.5, 0.02), 1.0);
        assert_eq!(afterbody_weight(10.0 * reach, 1.5, 0.02), 1.0);
        // half the reach gives three quarters of the increment: the first stretch is the most effective
        assert!((afterbody_weight(0.5 * reach, 1.5, 0.02) - 0.75).abs() < 1e-12);
    }
}
