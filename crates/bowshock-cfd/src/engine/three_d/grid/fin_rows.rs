//! Shaping of the fin layer on the meridian lines: the swept and tapered fin outline as a row-wise remap of the axial nodes, the radial bend to the tip's cylinder and the layer half-angle at every node.

use crate::engine::three_d::grid::params::Fins3;
use crate::engine::three_d::grid::plan::{half_thickness, FinPlan, ZONE_REACH};
use crate::error::Error;

/// How much longer, in largest moves of the leading edge, the fade of the tip's radial bending ahead of the edge is when the zone is widened.
const RAMP_REACH: f64 = 0.3;

/// Slope of the node rows beside a fin edge (bent to meet the tip's cylinder) as a fraction of the slope of the edge the rows are sheared along.
const RAMP_SLOPE: f64 = 0.5;

/// Smallest angle between the edges of the cells beside a trailing edge that overhangs the root's, and the least row slope the fade may ask for to keep it.
const OVERHANG_EDGE_ANGLE_DEG: f64 = 25.0;
const OVERHANG_MIN_SLOPE: f64 = 0.25;

/// A zone that is not widened still fades the move over more than four rows above the tip when four rows lift less than this many moves above it (a shear steeper than 59 degrees).
const FADE_TRIGGER: f64 = 0.6;

/// A zone is widened when the move of an edge is more than this fraction of the room the segment has for it.
const ZONE_TRIGGER: f64 = 0.5;

/// Height over the tip row, in largest moves of the edges, over which the move fades away above the fin (at least four rows).
const FADE_REACH: f64 = 1.5;

/// Columns over which the layer ahead of a wide swept flat face tapers from the fin's thickness to the nominal width (otherwise 4).
const SWEPT_FLAT_LE_COLUMNS: f64 = 12.0;

/// Columns over which the layer behind a flush trailing edge tapers from the fin's thickness to the nominal cell width: fewer tilt the faces of the cell behind the edge too much.
const TE_TAPER_COLUMNS: f64 = 8.0;

fn smoothstep(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// The meridian grid and fin plan the fin layer is shaped on.
pub(super) struct FinShape<'a> {
    pub plan: &'a FinPlan,
    pub fins: &'a Fins3,
    /// Axial nodes (with the rebuilt fin segment) and the body radius under each.
    pub xs: &'a [f64],
    pub r_in: &'a [f64],
    pub r_far: f64,
    pub ni: usize,
    pub nj: usize,
    /// First row above the body surface.
    pub j_off: usize,
    /// Nominal angular width of a layer cell away from the fin: one uniform cell of the domain, or the first cell of a stack.
    pub cell_ang: f64,
    pub n_fin: usize,
    pub wide_flat: bool,
}

/// Remaps the `(x, r)` nodes `xn`, `rn` of the rows around the fin to its outline and returns the layer half-angle and half-thickness at every `(i, j)` node (`NaN` thickness on the axis).
pub(super) fn shape_fin_layer(s: &FinShape, xn: &mut [f64], rn: &mut [f64]) -> Result<(Vec<f64>, Vec<f64>), Error> {
    let (pl, f, xs, r_in) = (s.plan, s.fins, s.xs, s.r_in);
    let (r_far, ni, nj, j_off, n_fin, wide_flat, cell_ang) = (s.r_far, s.ni, s.nj, s.j_off, s.n_fin, s.wide_flat, s.cell_ang);
    let sj = &pl.sj;
    let n2 = (ni + 1) * (nj + 1);
    let row = |jj: usize| -> (f64, f64, f64) {
        let frac = pl.span_fraction(jj);
        match &pl.planform {
            Some(pf) => {
                let h = frac * pl.span;
                (frac, pl.x_le_root + pf.x_le(h), pf.chord(h))
            }
            None => (frac, pl.x_le_root + f.sweep * frac, f.root_chord + (f.tip_chord - f.root_chord) * frac),
        }
    };
    let mut up = 0.0f64;
    let row_offs: Vec<Vec<f64>> = if pl.round_rows { (0..=pl.j_tip).map(|jj| pl.row_offsets(row(jj).2)).collect() } else { Vec::new() };
    for jj in 0..=pl.j_tip {
        up = up.max((row(jj).1 - pl.x_le_root).abs());
    }
    // the zone is widened only where the leading edge's move exceeds `ZONE_TRIGGER` of the room the segment has for it (or of the one cell that absorbs it when it has none);
    // behind the trailing edge the one cell takes the taper's move unwidened
    let room_up = if pl.i_seg0 < pl.i_le { pl.x_le_root - xs[pl.i_seg0] } else { xs[pl.i_le] - xs[pl.i_le.saturating_sub(1)] };
    let widened = up > ZONE_TRIGGER * room_up;
    // the move fades over the rows above the tip: four, or as many as lift a row `FADE_REACH` moves above it (a steeper shear folds the cells beside the fin)
    let height = |jj: usize| (pl.sj[jj] - pl.sj[pl.j_tip]) * (r_far - pl.r_t);
    let nfade = if widened || (height((pl.j_tip + 4).min(nj - j_off)) < FADE_TRIGGER * up) {
        (4..=nj - j_off - pl.j_tip).find(|&n| height(pl.j_tip + n) >= FADE_REACH * up).unwrap_or(nj - j_off - pl.j_tip)
    } else {
        4
    };
    let vj_of = |jj: usize| if jj <= pl.j_tip { 1.0 } else { 1.0 - (jj - pl.j_tip) as f64 / nfade as f64 };
    // the tip row stands on one cylinder `r_tip`: its fraction of the way from the body surface under each column to the boundary
    let target_ref = pl.span / (r_far - pl.r_t);
    let tcol: Vec<f64> = r_in.iter().map(|&r| ((pl.r_tip - r) / (r_far - r)).max(0.2 * target_ref)).collect();
    // Length the fade of the rows' radial bend beside an edge must have: a cell folds where the bend's slope reaches the edge's `dr / shift`, and fading over `bend * shift / dr / RAMP_SLOPE`
    // keeps it at `RAMP_SLOPE` of the edge's. `x_edge(jj)` is where the edge of row `jj` ends up and `i_ref` the column of the bend.
    let ramp_need = |i_ref: usize, x_edge: &dyn Fn(usize) -> f64| -> f64 {
        let scale = r_far - r_in[i_ref];
        let mut need = 0.0f64;
        for jj in 0..(pl.j_tip + nfade).min(nj - j_off) {
            let bend = (pl.remap(jj, tcol[i_ref]) - sj[jj]).abs() * scale;
            let dr = (pl.remap(jj + 1, tcol[i_ref]) - pl.remap(jj, tcol[i_ref])) * scale;
            let shift = (x_edge(jj + 1) - x_edge(jj)).abs();
            if dr > 0.0 {
                need = need.max(bend * shift / dr / RAMP_SLOPE);
            }
        }
        need
    };
    // The same for a trailing edge that overhangs the root's: the rows bent to the tip's cylinder and the sheared column then lean one way and the edges of the cell between them go nearly
    // antiparallel; the fade is long enough that a row of slope `S` beside a column of lean `L` keeps the angle `asin((1 - S L) / sqrt((1 + S^2)(1 + L^2)))` above `OVERHANG_EDGE_ANGLE_DEG`.
    let overhang_need = |i_ref: usize, x_edge: &dyn Fn(usize) -> f64| -> f64 {
        // only a trailing edge aft of the root's somewhere along the span counts: other fins keep their grids
        if !(0..=pl.j_tip).any(|jj| x_edge(jj) > pl.x_te_root + 1e-9) {
            return 0.0;
        }
        let scale = r_far - r_in[i_ref];
        let sin_min = OVERHANG_EDGE_ANGLE_DEG.to_radians().sin();
        let bend = |jj: usize| (pl.remap(jj, tcol[i_ref]) - sj[jj]) * scale;
        let mut need = 0.0f64;
        for jj in 0..(pl.j_tip + nfade).min(nj - j_off) {
            let dr = (pl.remap(jj + 1, tcol[i_ref]) - pl.remap(jj, tcol[i_ref])) * scale;
            let shift = x_edge(jj + 1) - x_edge(jj);
            if dr <= 0.0 || shift == 0.0 {
                continue;
            }
            let lean = shift.abs() / dr;
            // the largest row slope that keeps the angle: (1 - S L) / sqrt((1 + S^2)(1 + L^2)) falls with S
            let angle_ok = |s: f64| (1.0 - s * lean) / ((1.0 + s * s) * (1.0 + lean * lean)).sqrt() >= sin_min;
            let s_max = if lean >= 1.0 || !angle_ok(0.0) {
                OVERHANG_MIN_SLOPE
            } else {
                let (mut lo, mut hi) = (0.0f64, 1.0 / lean);
                for _ in 0..60 {
                    let m = 0.5 * (lo + hi);
                    if angle_ok(m) {
                        lo = m;
                    } else {
                        hi = m;
                    }
                }
                lo.max(OVERHANG_MIN_SLOPE)
            };
            // the columns behind the edge are the segment's nodes remapped linearly: a row whose edge moved aft by `m` has them `1 - m / room` as far apart
            let squeeze = if pl.i_te == pl.i_seg1 { 1.0 } else { ((xs[pl.i_seg1] - x_edge(jj)) / (xs[pl.i_seg1] - pl.x_te_root)).max(0.05) };
            for b in [bend(jj), bend(jj + 1)] {
                // `b < 0`: the row rises going aft (squeezed toward the body); the column leans aft when `shift > 0`: antiparallel edges are a falling row beside
                // a forward lean or a rising row beside an aft lean
                if b * shift < 0.0 {
                    need = need.max(b.abs() / (s_max * squeeze));
                }
            }
        }
        need
    };
    let x_le_eff = |jj: usize| pl.x_le_root + vj_of(jj) * (row(jj).1 - pl.x_le_root);
    let x_te_eff = |jj: usize| pl.x_te_root + vj_of(jj) * (row(jj).1 + row(jj).2 - pl.x_te_root);
    let (need_le, need_te) = (ramp_need(pl.i_le, &x_le_eff), ramp_need(pl.i_te, &x_te_eff).max(overhang_need(pl.i_te, &x_te_eff)));
    // columns beside the edges: the rows follow the tip's cylinder at full weight over the 4 columns next to the edge and fade over the next 4; a widened zone (`ZONE_REACH`) shears them
    // by up to the edge's move, so the fade is `RAMP_REACH` times the move longer, and where the columns give less than `ramp_need` the fade is that long in x instead
    let wcol = |i: usize| -> f64 {
        let columns = |d: usize| if d <= 4 { 1.0 } else { (1.0 - (d as f64 - 4.0) / 4.0).max(0.0) };
        if i < pl.i_le {
            let dx = |n: usize| xs[pl.i_le] - xs[pl.i_le.saturating_sub(n)];
            let x8 = if widened { dx(8).max(dx(4) + RAMP_REACH * up) } else { dx(8) };
            if !widened && need_le <= x8 - dx(4) {
                return columns(pl.i_le - i);
            }
            let (x4, x8) = (dx(4), x8.max(dx(4) + need_le));
            return if xs[pl.i_le] - xs[i] <= x4 { 1.0 } else { (1.0 - (xs[pl.i_le] - xs[i] - x4) / (x8 - x4)).max(0.0) };
        }
        let ex = |n: usize| xs[(pl.i_te + n).min(ni)] - xs[pl.i_te];
        if i > pl.i_te && need_te > ex(8) - ex(4) {
            let (x4, x8) = (ex(4), ex(4) + need_te);
            return if xs[i] - xs[pl.i_te] <= x4 { 1.0 } else { (1.0 - (xs[i] - xs[pl.i_te] - x4) / (x8 - x4)).max(0.0) };
        }
        columns(i.saturating_sub(pl.i_te))
    };
    let exposed = (pl.i_le..=pl.i_te).map(|i| pl.r_tip - r_in[i]);
    // the tip stands `span` above the largest root radius, so the exposed span is at least `span` there
    let (h_min, h_max) = (exposed.clone().fold(f64::INFINITY, f64::min), exposed.fold(0.0, f64::max));
    if h_max > 3.0 * h_min {
        return Err(Error::Unsupported(format!(
            "the exposed span of the fin varies from {h_min:.3} d to {h_max:.3} d along its root (a steep boattail or flare under the fin): the grid rows cannot follow a fin whose exposed span changes by more than a factor 3"
        )));
    }
    for j in j_off..=nj {
        for i in 0..=ni {
            let s = sj[j - j_off] + wcol(i) * (pl.remap(j - j_off, tcol[i]) - sj[j - j_off]);
            rn[j * (ni + 1) + i] = r_in[i] + s * (r_far - r_in[i]);
        }
    }
    // sweep and taper: piecewise-linear remap of the segment nodes; the nodes ahead of the leading edge absorb its move over a zone `ZONE_REACH` largest moves wide, from the segment's start
    // node (or past it to the end of the nose when the segment has less room), so that no cell takes the whole sweep
    let i_up = if widened { (pl.i_floor..=pl.i_seg0).rev().find(|&i| pl.x_le_root - xs[i] >= ZONE_REACH * up).unwrap_or(pl.i_floor) } else { pl.i_seg0 };
    for jj in 0..(pl.j_tip + nfade).min(nj - j_off + 1) {
        let j = j_off + jj;
        let vj = vj_of(jj);
        let (_, x_le, chord) = row(jj);
        let mut knots = Vec::new();
        if i_up < pl.i_le {
            knots.push((i_up, xs[i_up], xs[i_up]));
        }
        knots.push((pl.i_le, pl.x_le_root, x_le));
        knots.push((pl.i_te, pl.x_te_root, x_le + chord));
        if pl.i_te != pl.i_seg1 {
            knots.push((pl.i_seg1, xs[pl.i_seg1], xs[pl.i_seg1]));
        }
        for w in knots.windows(2) {
            for i in w[0].0..=w[1].0 {
                let old = xs[i];
                let d = w[1].1 - w[0].1;
                let t = if d.abs() > 0.0 { (old - w[0].1) / d } else { 1.0 };
                let new = w[0].2 + t * (w[1].2 - w[0].2);
                xn[j * (ni + 1) + i] = old + vj * (new - old);
            }
        }
        if pl.round_rows && chord > 1e-12 {
            // a rounded section keeps the first chord cell of the root down the span ([`FinPlan::row_offsets`])
            for i in pl.i_le..=pl.i_te {
                let old = xs[i];
                xn[j * (ni + 1) + i] = old + vj * (x_le + row_offs[jj.min(pl.j_tip)][i - pl.i_le] - old);
            }
        }
    }
    // layer half-angle and half-thickness at every (i, j) node
    let mut alpha = vec![0.0; n2];
    let mut half_w = vec![f64::NAN; n2];
    let t = f.thickness;
    let h_at = |i: usize, jj: usize| -> f64 {
        let (_, _, chord) = row(jj);
        let xi = if pl.round_rows && chord > 1e-12 {
            row_offs[jj.min(pl.j_tip)][i.clamp(pl.i_le, pl.i_te) - pl.i_le] / chord
        } else {
            (xs[i] - pl.x_le_root) / f.root_chord
        };
        half_thickness(&f.profile, t, chord, xi)
    };
    for j in j_off..=nj {
        let jj = j - j_off;
        for i in 0..=ni {
            let r = rn[j * (ni + 1) + i];
            let di = if i < pl.i_le { pl.i_le - i } else { i.saturating_sub(pl.i_te) };
            let dj = jj.saturating_sub(pl.j_tip);
            let u_i = if i > pl.i_te {
                di as f64 / TE_TAPER_COLUMNS
            } else if wide_flat {
                di as f64 / SWEPT_FLAT_LE_COLUMNS
            } else {
                di as f64 / 4.0
            };
            let u = u_i.max(dj as f64 / 4.0);
            let (ic, jc) = (i.clamp(pl.i_le, pl.i_te), jj.min(pl.j_tip));
            let h_f = h_at(ic, jc);
            // a layer of `n_fin` cells across is as wide as that many neighbouring cells away from the fin (a half fin: half of it)
            let nominal = 0.5 * r * cell_ang * n_fin as f64;
            let w = if u == 0.0 { h_f } else { h_f + (nominal - h_f) * smoothstep(u) };
            alpha[j * (ni + 1) + i] = if r < 1e-12 { (0.5 * cell_ang).asin() } else { (w / r).min(0.99).asin() };
            if r >= 1e-12 {
                half_w[j * (ni + 1) + i] = w;
            }
        }
    }
    Ok((alpha, half_w))
}
