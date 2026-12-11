//! Azimuthal layer structure of the fins: fin angles, cells per gap, stacks growing from the fin sides and the node azimuths of a column.

use crate::engine::three_d::grid::params::{FinPhase, FinStack};
use crate::error::Error;
use std::f64::consts::PI;

/// Azimuthal layer structure: fin angles, the number of cells in each gap and where the nodes of a gap lie.
pub(super) struct Layers {
    pub(super) theta_f: Vec<f64>,
    /// The first / last layer is a half fin on the `theta = 0` / end plane: it owns only its own half thickness and has no gap before / after it.
    pub(super) half_first: bool,
    pub(super) half_last: bool,
    /// Cells of the gap before each layer (0 before a half first layer) and one trailing gap behind the last (0 behind a half last layer).
    pub(super) gaps: Vec<usize>,
    /// Node positions of each gap as fractions of its width, `gaps[s] + 1` of them from 0 to 1 (empty for an absent gap).
    pub(super) gap_frac: Vec<Vec<f64>>,
    /// First `k` of the cells owned by each layer.
    pub(super) k_f: Vec<usize>,
    /// Cells owned by each layer: [`Grid3Params::fin_cells_across`], half of them (at least one) for a half fin on a symmetry plane.
    pub(super) n_f: Vec<usize>,
    /// Azimuth width of the cells next to a layer: what a layer cell relaxes to away from the fin.
    pub(super) cell_ang: f64,
}

/// Fin azimuths of a half domain `[0, pi]` with `count` fins at `phase`, and whether the first / last is a half fin on the `theta = 0` / `pi` plane.
pub(super) fn fin_angles(count: u32, phase: FinPhase) -> (Vec<f64>, bool, bool) {
    let n = f64::from(count);
    let phi0 = match phase {
        FinPhase::Between => PI / n,
        FinPhase::InPlane => 0.0,
    };
    let mut theta_f = Vec::new();
    for m in 0..count {
        let th = phi0 + 2.0 * PI * f64::from(m) / n;
        if th <= PI + 1e-9 {
            theta_f.push(if th < 1e-9 {
                0.0
            } else if (PI - th).abs() < 1e-9 {
                PI
            } else {
                th
            });
        }
    }
    let (first, last) = (theta_f[0], theta_f[theta_f.len() - 1]);
    (theta_f, first == 0.0, last == PI)
}

/// Cells owned by each of `nl` layers for `n` cells across a fin: half of them (at least one) for the half fins on the symmetry planes.
pub(super) fn layer_counts(n: usize, nl: usize, half_first: bool, half_last: bool) -> Vec<usize> {
    (0..nl).map(|l| if (half_first && l == 0) || (half_last && l + 1 == nl) { (n / 2).max(1) } else { n }).collect()
}

/// First `k` of the cells owned by each layer (`n_f` cells), for the cells of every gap.
pub(super) fn layer_cells(gaps: &[usize], n_f: &[usize]) -> Vec<usize> {
    let mut k = 0;
    (0..gaps.len() - 1)
        .map(|l| {
            k += gaps[l];
            let first = k;
            k += n_f[l];
            first
        })
        .collect()
}

pub(super) fn uniform_fractions(gaps: &[usize]) -> Vec<Vec<f64>> {
    gaps.iter().map(|&n| if n == 0 { Vec::new() } else { (0..=n).map(|m| m as f64 / n as f64).collect() }).collect()
}

/// Layers of a half domain `[0, pi]` with `count` fins at `phase` of `n` cells across, `nk` cells in all, uniform in every gap.
pub(super) fn layers(count: u32, nk: usize, phase: FinPhase, n: usize) -> Result<Layers, Error> {
    let (theta_f, half_first, half_last) = fin_angles(count, phase);
    let nl = theta_f.len();
    let n_f = layer_counts(n, nl, half_first, half_last);
    let owned: usize = n_f.iter().sum();
    let nh = n as f64 * PI / (2.0 * nk as f64);
    // gap `s` (before layer `s`, `s = nl`: behind the last) between the end of the previous layer and the start of the next
    let present: Vec<bool> = (0..=nl).map(|s| !(s == 0 && half_first) && !(s == nl && half_last)).collect();
    let mut widths = vec![0.0; nl + 1];
    let mut prev = 0.0;
    for (l, &th) in theta_f.iter().enumerate() {
        let (hf, hl) = (half_first && l == 0, half_last && l + 1 == nl);
        let lo = if hl {
            PI - nh
        } else if hf {
            0.0
        } else {
            th - nh
        };
        widths[l] = if hf { 0.0 } else { lo - prev };
        prev = if hl {
            PI
        } else if hf {
            nh
        } else {
            th + nh
        };
    }
    widths[nl] = if half_last { 0.0 } else { PI - prev };
    let slots = present.iter().filter(|p| **p).count();
    let too_close = || Error::Grid("fins too close for nk cells".to_string());
    if nk < owned || (0..=nl).any(|s| present[s] && widths[s] <= 0.0) || nk - owned < 2 * slots {
        return Err(too_close());
    }
    let remaining = nk - owned;
    let total: f64 = widths.iter().sum();
    let q: Vec<f64> = widths.iter().map(|w| remaining as f64 * w / total).collect();
    let mut gaps: Vec<usize> = (0..=nl).map(|s| if present[s] { (q[s].round() as usize).max(2) } else { 0 }).collect();
    while gaps.iter().sum::<usize>() != remaining {
        if gaps.iter().sum::<usize>() > remaining {
            let i = (0..=nl).filter(|&i| present[i] && gaps[i] > 2).max_by(|&a, &b| (gaps[a] as f64 - q[a]).total_cmp(&(gaps[b] as f64 - q[b])));
            gaps[i.ok_or_else(too_close)?] -= 1;
        } else {
            let i = (0..=nl).filter(|&i| present[i]).max_by(|&a, &b| (q[a] - gaps[a] as f64).total_cmp(&(q[b] - gaps[b] as f64))).unwrap();
            gaps[i] += 1;
        }
    }
    let k_f = layer_cells(&gaps, &n_f);
    let gap_frac = uniform_fractions(&gaps);
    Ok(Layers { theta_f, half_first, half_last, gaps, gap_frac, k_f, n_f, cell_ang: PI / nk as f64 })
}

/// Layers of a sector `[0, big]`, `big = pi/n`: a half fin on the `theta = 0` plane (`n` cells across a whole fin, half of them here) and the other cells of the `nk`
/// as the gap to the mid-gap plane.
pub(super) fn sector_layers(nk: usize, big: f64, n: usize) -> Result<Layers, Error> {
    let c = (n / 2).max(1);
    if nk < c + 2 {
        return Err(Error::Grid(format!("a sector needs nk >= {}", c + 2)));
    }
    let gaps = vec![0, nk - c];
    Ok(Layers {
        theta_f: vec![0.0],
        half_first: true,
        half_last: false,
        gap_frac: uniform_fractions(&gaps),
        gaps,
        k_f: vec![0],
        n_f: vec![c],
        cell_ang: big / nk as f64,
    })
}

/// Cell heights of a stack starting with `h1` at a wall, growing by `growth_bl` until it is `delta` high and by `growth_out` beyond, over a gap of height `total`: the fewest cells that
/// reach it, with the growth increments scaled down together (`lam <= 1`) so the stack closes the gap exactly; the first cell stays `h1`.
pub(super) fn stack_sizes(total: f64, st: &FinStack, h1: f64, delta: f64) -> Vec<f64> {
    let sizes_at = |n: usize, lam: f64| -> Vec<f64> {
        let (qb, qo) = (1.0 + lam * (st.growth_bl - 1.0), 1.0 + lam * (st.growth_out - 1.0));
        let (mut sum, mut h) = (0.0, h1);
        (0..n)
            .map(|_| {
                let s = h;
                sum += s;
                h *= if sum < delta { qb } else { qo };
                s
            })
            .collect()
    };
    let mut n = 1;
    while sizes_at(n, 1.0).iter().sum::<f64>() < total && n < 1000 {
        n += 1;
    }
    if n == 1 {
        return vec![total];
    }
    if n as f64 * h1 >= total {
        return vec![total / n as f64; n];
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if sizes_at(n, mid).iter().sum::<f64>() < total {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let mut sizes = sizes_at(n, hi);
    let scale = total / sizes.iter().sum::<f64>();
    sizes.iter_mut().for_each(|s| *s *= scale);
    sizes
}

/// Node positions (fractions of `width`) of a gap with a fin wall at its low end (`wall_lo`), at its high end (`wall_hi`) or at both (the stacks meet in the
/// middle); `y1` and `delta` are the first cell and the boundary layer in azimuth.
pub(super) fn stack_fractions(width: f64, wall_lo: bool, wall_hi: bool, st: &FinStack, y1: f64, delta: f64) -> Vec<f64> {
    let mut sizes = match (wall_lo, wall_hi) {
        (true, true) => {
            let half = stack_sizes(0.5 * width, st, y1, delta);
            half.iter().chain(half.iter().rev()).copied().collect()
        }
        (true, false) => stack_sizes(width, st, y1, delta),
        (false, true) => {
            let mut s = stack_sizes(width, st, y1, delta);
            s.reverse();
            s
        }
        (false, false) => vec![0.5 * width; 2],
    };
    if sizes.len() < 2 {
        sizes = vec![0.5 * sizes[0]; 2];
    }
    let mut acc = 0.0;
    let mut frac = vec![0.0];
    for s in &sizes {
        acc += s;
        frac.push(acc / width);
    }
    *frac.last_mut().expect("nodes") = 1.0;
    frac
}

/// Layers whose gaps are stacked from the fin sides: `fins` is `Some((count, phase))` for a half domain, `None` for a sector `[0, big]` with its half fin on `theta = 0`;
/// `r_root` and `h_max` are the fin's root radius and largest half-thickness (the nominal angle of the fin side).
pub(super) fn stacked_layers(fins: Option<(u32, FinPhase)>, st: &FinStack, r_root: f64, h_max: f64, big: f64, n: usize) -> Result<Layers, Error> {
    let (theta_f, half_first, half_last) = match fins {
        Some((count, phase)) => fin_angles(count, phase),
        None => (vec![0.0], true, false),
    };
    let nl = theta_f.len();
    let alpha_ref = (h_max / r_root).min(0.99).asin();
    let (y1, delta) = (st.y1 / r_root, st.delta / r_root);
    let mut gaps = vec![0; nl + 1];
    let mut gap_frac = vec![Vec::new(); nl + 1];
    for s in 0..=nl {
        if (s == 0 && half_first) || (s == nl && half_last) {
            continue;
        }
        // the gap between the previous fin side (or the plane at 0) and the next one (or the end plane)
        let lo = if s == 0 { 0.0 } else { theta_f[s - 1] + alpha_ref };
        let hi = if s == nl { big } else { theta_f[s] - alpha_ref };
        if hi - lo <= 2.0 * y1 {
            return Err(Error::Grid("fins too close for the wall-resolved stack".to_string()));
        }
        let frac = stack_fractions(hi - lo, s > 0, s < nl, st, y1, delta);
        gaps[s] = frac.len() - 1;
        gap_frac[s] = frac;
    }
    let n_f = layer_counts(n, nl, half_first, half_last);
    let k_f = layer_cells(&gaps, &n_f);
    Ok(Layers { theta_f, half_first, half_last, gaps, gap_frac, k_f, n_f, cell_ang: y1 })
}

/// Azimuth of the nodes `k = 0..=nk` of one `(i, j)` column for the layer half-angle `alpha` in the domain `[0, big]`.
pub(super) fn fill_theta(theta: &mut [f64], lay: &Layers, alpha: f64, big: f64) {
    let nk = theta.len() - 1;
    theta[0] = 0.0;
    let (mut k, mut prev) = (0usize, 0.0f64);
    let nl = lay.theta_f.len();
    for (l, &th) in lay.theta_f.iter().enumerate() {
        let (hf, hl) = (lay.half_first && l == 0, lay.half_last && l + 1 == nl);
        let lo = if hl {
            big - alpha
        } else if hf {
            0.0
        } else {
            th - alpha
        };
        let hi = if hl {
            big
        } else if hf {
            alpha
        } else {
            th + alpha
        };
        let ng = lay.gaps[l];
        for m in 1..=ng {
            theta[k + m] = prev + (lo - prev) * lay.gap_frac[l][m];
        }
        k += ng;
        // the nodes across the layer: uniform between its two faces
        let c = lay.n_f[l];
        for m in 1..c {
            theta[k + m] = lo + (hi - lo) * m as f64 / c as f64;
        }
        theta[k + c] = hi;
        k += c;
        prev = hi;
    }
    let ng = lay.gaps[nl];
    for m in 1..=ng {
        theta[k + m] = prev + (big - prev) * lay.gap_frac[nl][m];
    }
    theta[nk] = big;
}
