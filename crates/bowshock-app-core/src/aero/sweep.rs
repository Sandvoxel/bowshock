//! Mach and angle sweep grids and their interpolation.

use bowshock_sim::{AlphaPoint, DragBreakdown, MachPoint};

/// Mach spacing of a sweep, and the finer spacing through the transonic range where drag and CP change fastest.
const MACH_STEP: f64 = 0.025;
const MACH_STEP_TRANSONIC: f64 = 0.01;
/// The transonic range sampled finely.
const TRANSONIC: (f64, f64) = (0.8, 1.3);
/// Samples of the angle-of-attack sweep.
pub(super) const ALPHA_POINTS: usize = 31;

/// The Mach numbers of a sweep over `range`: every 0.025, every 0.01 between 0.8 and 1.3, ascending, end points included.
pub(super) fn mach_grid(range: (f64, f64)) -> Vec<f64> {
    let (lo, hi) = (range.0.min(range.1), range.0.max(range.1));
    let steps = |from: f64, to: f64, step: f64| -> Vec<f64> {
        let n = ((to - from) / step + 1e-9).floor() as usize;
        (0..=n).map(|k| from + step * k as f64).collect()
    };
    let mut grid = steps(lo, hi, MACH_STEP);
    grid.push(hi);
    let (a, b) = (TRANSONIC.0.max(lo), TRANSONIC.1.min(hi));
    if b > a {
        grid.extend(steps(a, b, MACH_STEP_TRANSONIC));
    }
    grid.sort_by(f64::total_cmp);
    grid.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
    grid
}

fn lerp_drag(a: &DragBreakdown, b: &DragBreakdown, t: f64) -> DragBreakdown {
    let l = |x: f64, y: f64| x + (y - x) * t;
    DragBreakdown {
        friction: l(a.friction, b.friction),
        pressure: l(a.pressure, b.pressure),
        base: l(a.base, b.base),
        fins: l(a.fins, b.fins),
        protuberances: l(a.protuberances, b.protuberances),
        total: l(a.total, b.total),
    }
}

/// The Mach sweep interpolated at `mach` (clamped to the sweep's ends).
pub fn mach_at(points: &[MachPoint], mach: f64) -> Option<MachPoint> {
    let (first, last) = (points.first()?, points.last()?);
    if mach <= first.mach {
        return Some(first.clone());
    }
    if mach >= last.mach {
        return Some(last.clone());
    }
    let i = points.partition_point(|p| p.mach <= mach);
    let (a, b) = (&points[i - 1], &points[i]);
    let t = if b.mach > a.mach { (mach - a.mach) / (b.mach - a.mach) } else { 0.0 };
    let l = |x: f64, y: f64| x + (y - x) * t;
    Some(MachPoint {
        mach,
        margin_cal: l(a.margin_cal, b.margin_cal),
        cp: l(a.cp, b.cp),
        cn_alpha: l(a.cn_alpha, b.cn_alpha),
        cmq: l(a.cmq, b.cmq),
        drag: lerp_drag(&a.drag, &b.drag, t),
    })
}

/// The angle sweep interpolated at `alpha` (rad).
pub fn alpha_at(points: &[AlphaPoint], alpha: f64) -> Option<AlphaPoint> {
    let (first, last) = (points.first()?, points.last()?);
    if alpha <= first.alpha {
        return Some(first.clone());
    }
    if alpha >= last.alpha {
        return Some(last.clone());
    }
    let i = points.partition_point(|p| p.alpha <= alpha);
    let (a, b) = (&points[i - 1], &points[i]);
    let t = if b.alpha > a.alpha { (alpha - a.alpha) / (b.alpha - a.alpha) } else { 0.0 };
    let l = |x: f64, y: f64| x + (y - x) * t;
    Some(AlphaPoint {
        alpha,
        margin_cal: l(a.margin_cal, b.margin_cal),
        cp: l(a.cp, b.cp),
        cn_alpha: l(a.cn_alpha, b.cn_alpha),
        cn: l(a.cn, b.cn),
        drag: lerp_drag(&a.drag, &b.drag, t),
    })
}
