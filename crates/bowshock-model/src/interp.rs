//! Linear interpolation in a table of `(x, y)` points.

/// `y` at `x` in `points` (ascending `x`, not empty) by linear interpolation, held at the first and last `y` beyond the ends.
pub fn lerp_table(points: &[(f64, f64)], x: f64) -> f64 {
    let (first, last) = (points[0], points[points.len() - 1]);
    if x <= first.0 {
        return first.1;
    }
    if x >= last.0 {
        return last.1;
    }
    let i = points.partition_point(|q| q.0 <= x);
    let ((x0, y0), (x1, y1)) = (points[i - 1], points[i]);
    y0 + (y1 - y0) * (x - x0) / (x1 - x0)
}

/// How [`pchip_slopes`] sets the two end slopes.
#[derive(Clone, Copy)]
pub enum PchipEnds {
    /// Zero, so the end values continue flat.
    Flat,
    /// The secant of the end interval.
    Secant,
    /// The shape-preserving three-point formula.
    Shape,
}

/// Slopes at the nodes of the monotone cubic (Fritsch & Butland weights inside, zero at a turning point) through `(x, y)`, at least 3 nodes.
pub fn pchip_slopes(x: &[f64], y: &[f64], ends: PchipEnds) -> Vec<f64> {
    let n = x.len();
    let h: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
    let del: Vec<f64> = (0..n - 1).map(|k| (y[k + 1] - y[k]) / h[k]).collect();
    let mut d = vec![0.0; n];
    for k in 1..n - 1 {
        if del[k - 1] * del[k] > 0.0 {
            let (w1, w2) = (2.0 * h[k] + h[k - 1], h[k] + 2.0 * h[k - 1]);
            d[k] = (w1 + w2) / (w1 / del[k - 1] + w2 / del[k]);
        }
    }
    let end = |h0: f64, h1: f64, d0: f64, d1: f64| {
        let s = ((2.0 * h0 + h1) * d0 - h0 * d1) / (h0 + h1);
        if s * d0 <= 0.0 {
            0.0
        } else if d0 * d1 <= 0.0 && s.abs() > 3.0 * d0.abs() {
            3.0 * d0
        } else {
            s
        }
    };
    match ends {
        PchipEnds::Flat => {}
        PchipEnds::Secant => (d[0], d[n - 1]) = (del[0], del[n - 2]),
        PchipEnds::Shape => (d[0], d[n - 1]) = (end(h[0], h[1], del[0], del[1]), end(h[n - 2], h[n - 3], del[n - 2], del[n - 3])),
    }
    d
}

/// The cubic Hermite value at `t` in `[0, 1]` across an interval of width `h` with end values `y0`, `y1` and slopes `d0`, `d1`.
pub fn hermite(y0: f64, y1: f64, d0: f64, d1: f64, h: f64, t: f64) -> f64 {
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * y0 + (t3 - 2.0 * t2 + t) * h * d0 + (-2.0 * t3 + 3.0 * t2) * y1 + (t3 - t2) * h * d1
}
