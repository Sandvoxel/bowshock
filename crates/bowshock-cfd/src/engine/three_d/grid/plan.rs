//! Node-index layout of the fins on the axial and radial lines: the rebuilt tube segment, the chord nodes and the radial remap.

use crate::engine::axisymmetric::body_grid::{two_sided_nodes, BaseBody};
use crate::engine::planform::Planform;
use crate::engine::three_d::grid::params::{Fins3, Grid3Params, TIP_CHORD_FLOOR};
use crate::error::Error;
use crate::fins::normalised;
use crate::solver::axisymmetric::grid::geometric_offsets;
use crate::spec::FinProfile;

/// Width of the zone that absorbs the move of the leading edge along the rows of a swept or tapered fin, in largest moves: its cells stretch by at most `1 + 1 / ZONE_REACH`.
pub(super) const ZONE_REACH: f64 = 3.0;

/// Cells over the radius of a round fin edge: the first chord cell is at most this fraction of it.
const LE_RADIUS_CELLS: f64 = 4.0;

/// A flat leading-edge face on a fin swept by more than this tangent (`sweep / span`) is wide for its cells when its half thickness exceeds [`SWEPT_FLAT_FACE`] first chord cells;
/// the stagnation flow then squeezes sideways out of the thick layer into the far smaller wall cells beside it and they collapse to vacuum.
const SWEPT_FLAT_TAN: f64 = 1.73;

/// Half thickness of a swept flat face, in first chord cells at the edge, from which a face is wide.
const SWEPT_FLAT_FACE: f64 = 1.5;

/// Cells across a fin with a wide swept flat leading-edge face (a half fin owns half): the face is then two cells wide on a half fin, as long as the first chord cell.
pub(super) const SWEPT_FLAT_ACROSS: usize = 4;

/// Is the leading edge of `f` a flat face that is wide for its cells and swept ([`SWEPT_FLAT_TAN`], [`SWEPT_FLAT_FACE`]); `edge` is the first chord cell at the edge.
pub(super) fn wide_swept_flat(f: &Fins3, edge: f64) -> bool {
    matches!(f.profile, FinProfile::Square) && f.sweep > SWEPT_FLAT_TAN * f.span && 0.5 * f.thickness > SWEPT_FLAT_FACE * edge
}

/// Smallest half thickness of a blunt fin edge as a fraction of `t/2`.
pub(super) const BLUNT_EDGE_FLOOR: f64 = 0.1;

/// Half thickness of the fin section at the chordwise fraction `xi` (chord `chord`, maximum thickness `t`), floored at 2 % of `t/2` at an end that is really sharp (a needle the nodes follow)
/// and at [`BLUNT_EDGE_FLOOR`] of `t/2` at a blunt one.
pub(crate) fn half_thickness(profile: &FinProfile, t: f64, chord: f64, xi: f64) -> f64 {
    let r = 0.5 * t;
    let raw = |xi: f64| -> f64 {
        let xi = xi.clamp(0.0, 1.0);
        match profile {
            FinProfile::Square => r,
            FinProfile::Rounded => {
                let s = (xi * chord).min((1.0 - xi) * chord);
                if s >= r {
                    r
                } else {
                    (r * r - (r - s) * (r - s)).max(0.0).sqrt()
                }
            }
            FinProfile::Airfoil => 5.0 * t * (0.2969 * xi.sqrt() - 0.1260 * xi - 0.3516 * xi * xi + 0.2843 * xi.powi(3) - 0.1015 * xi.powi(4)).max(0.0),
            FinProfile::DoubleWedge => t * xi.min(1.0 - xi),
            FinProfile::Hexagonal { wedge_fraction } => r * (xi / wedge_fraction).min((1.0 - xi) / wedge_fraction).min(1.0),
            FinProfile::Biconvex => r * 4.0 * xi * (1.0 - xi),
            FinProfile::Custom { section } => {
                let z: Vec<[f64; 2]> = normalised(section).collect();
                let mut v = z[z.len() - 1][1];
                for w in z.windows(2) {
                    if xi <= w[1][0] {
                        let d = w[1][0] - w[0][0];
                        let f = if d > 0.0 { ((xi - w[0][0]) / d).clamp(0.0, 1.0) } else { 1.0 };
                        v = w[0][1] + f * (w[1][1] - w[0][1]);
                        break;
                    }
                }
                r * v
            }
        }
    };
    let xi = xi.clamp(0.0, 1.0);
    let sharp_end = raw(if xi < 0.5 { 0.0 } else { 1.0 }) < 0.05 * r;
    raw(xi).max(if sharp_end { 0.02 * r } else { BLUNT_EDGE_FLOOR * r })
}

/// Node-index layout of the fins on the axial/radial lines.
pub(super) struct FinPlan {
    /// Node range `a..=b` of the rebuilt segments under the fin root (one tube, or several segments).
    pub(super) i_seg0: usize,
    pub(super) i_seg1: usize,
    /// The node where the nose ends: the farthest the sweep zone ([`ZONE_REACH`]) reaches upstream.
    pub(super) i_floor: usize,
    pub(super) i_le: usize,
    pub(super) i_te: usize,
    pub(super) j_tip: usize,
    pub(super) x_le_root: f64,
    pub(super) x_te_root: f64,
    /// The largest body radius under the root (the reference of the stack and of the span), and the tip radius `r_t + span`: the tip stands on one cylinder
    /// whatever the body radius under the root does.
    pub(super) r_t: f64,
    pub(super) r_tip: f64,
    /// The span the grid meshes: the planform's, cut where the chord of a pointed or elliptical outline falls to [`TIP_CHORD_FLOOR`] of the root chord.
    pub(super) span: f64,
    /// The outline (`None`: the trapezoid of the four numbers of `Fins3`).
    pub(super) planform: Option<Planform>,
    /// Radial fractions of the node rows, including the extra rows of `span_cells` (`nj + 1`).
    pub(super) sj: Vec<f64>,
    /// The chord nodes of the root row (offsets from the root leading edge, `nf + 1`), the first cell the clustering aimed at and whether the rows above the root keep it
    /// (a rounded section: [`FinPlan::row_offsets`]).
    pub(super) fin_offs: Vec<f64>,
    pub(super) edge: f64,
    pub(super) round_rows: bool,
}

impl FinPlan {
    /// Radial fraction (of the way from the body surface to the outer boundary) of the node row `jj` above the surface in a column whose tip row sits at the
    /// fraction `target` (`(r_tip - r_body) / (r_far - r_body)`): the rows below the tip scale with it, the rows above it fan to the boundary.
    pub(super) fn remap(&self, jj: usize, target: f64) -> f64 {
        let tip = self.sj[self.j_tip];
        if jj <= self.j_tip {
            self.sj[jj] * target / tip
        } else {
            target + (self.sj[jj] - tip) * (1.0 - target) / (1.0 - tip)
        }
    }

    /// Fraction of the span (from the body surface to the tip) of the node row `jj`.
    pub(super) fn span_fraction(&self, jj: usize) -> f64 {
        self.sj[jj.min(self.j_tip)] / self.sj[self.j_tip]
    }

    /// Chord nodes (offsets from the leading edge of the row) of a row of chord `chord`: a rounded section keeps the root's first cell down the span until the chord itself gives
    /// `0.3 chord / nf`; the root row and any row of the root's chord are the root's nodes.
    pub(super) fn row_offsets(&self, chord: f64) -> Vec<f64> {
        let nf = self.fin_offs.len() - 1;
        let c_root = self.fin_offs[nf];
        if !self.round_rows || chord <= 1e-12 || (chord - c_root).abs() <= 1e-12 * c_root {
            return self.fin_offs.iter().map(|o| o * chord / c_root).collect();
        }
        let edge = (0.3 * chord / nf as f64).min(self.edge);
        let fresh = two_sided_nodes(chord, nf, edge);
        // the nodes of the root row that sit on a body station stay where they were, scaled
        let root = two_sided_nodes(c_root, nf, self.edge);
        fresh.iter().zip(self.fin_offs.iter().zip(&root)).map(|(f, (o, r))| f + (o - r) * chord / c_root).collect()
    }
}

/// What the fins sit on: the body of the meridian grid, the cell counts that find its segments among the axial nodes, and the radial fractions of the rows above
/// the body surface (`sj0`, `0` at the surface, `1` at the outer boundary, first cell `dr_wall` of the grid).
pub(super) struct Host<'a> {
    pub(super) body: &'a BaseBody,
    pub(super) n_up: usize,
    pub(super) n_nose: usize,
    pub(super) n_seg: &'a [usize],
    pub(super) r_far: f64,
    pub(super) sj0: Vec<f64>,
    /// The nodes behind the base are the wake grid's and stay as the finless grids have them (the inviscid base drag depends on the first wake cells); on the sting grid the fan may use the body behind the base.
    pub(super) keep_wake: bool,
}

/// First candidate `(node, distance, outer cell width)` that a geometric fan of `m` cells starting at `dx` with growth `q <= 1.2` reaches with a last cell within `join` of the outer width;
/// returns `(node, m, q)` (the best compromise if none does).
fn fan(dx: f64, cands: &[(usize, f64, f64)], join: f64) -> Option<(usize, usize, f64)> {
    let growth = |m: usize, d: f64| -> f64 {
        // dx (q^m - 1)/(q - 1) = d
        let (mut lo, mut hi) = (0.2f64, 3.0f64);
        for _ in 0..80 {
            let q = 0.5 * (lo + hi);
            let sum = if (q - 1.0).abs() < 1e-12 { dx * m as f64 } else { dx * (q.powi(m as i32) - 1.0) / (q - 1.0) };
            if sum < d {
                lo = q;
            } else {
                hi = q;
            }
        }
        0.5 * (lo + hi)
    };
    let mut best: Option<(f64, usize, usize, f64)> = None;
    for &(o, d, w) in cands {
        for m in 1..=200usize {
            let q = growth(m, d);
            let last = dx * q.powi(m as i32 - 1);
            let score = (q.max(1.0 / q) / 1.2).max((last / w).max(w / last) / join);
            if score <= 1.0 {
                return Some((o, m, q));
            }
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, o, m, q));
            }
        }
    }
    best.map(|b| (b.1, b.2, b.3))
}

/// Rebuild the tube segment that carries the fins in `xs` and compute the radial remap.
pub(super) fn plan_fins(p: &Grid3Params, f: &Fins3, xs: &mut Vec<f64>, host: &Host) -> Result<FinPlan, Error> {
    let (nj0, r_far) = (host.sj0.len() - 1, host.r_far);
    let bad = |m: &str| Err(Error::InvalidInput(m.to_string()));
    let ok = |v: f64| v.is_finite();
    let custom = f.planform.is_some();
    if let Some(pf) = &f.planform {
        if (pf.root_chord() - f.root_chord).abs() > 1e-9 * (1.0 + f.root_chord) {
            return bad("Fins3.root_chord disagrees with the planform: build the fins with Fins3::with_planform");
        }
    }
    if !(f.count >= 1 && ok(f.root_chord) && f.root_chord > 0.0 && (custom || (ok(f.tip_chord) && f.tip_chord >= 0.0 && ok(f.span) && f.span > 0.0)))
        || !(ok(f.sweep) && ok(f.thickness) && f.thickness > 0.0 && ok(f.te_to_base) && f.te_to_base >= 0.0)
    {
        return bad("3D fins need count >= 1, positive root chord, span and thickness, tip chord >= 0 and te_to_base >= 0");
    }
    let bb = host.body;
    let x_te_root = bb.x_base() - f.te_to_base;
    let x_le_root = x_te_root - f.root_chord;
    let nseg = bb.segments.len();
    let seg_end = |k: usize| bb.station(k).0 + bb.segments[k].length;
    // the aft segments under the root: the one that holds the leading edge to the one that holds the trailing edge (tubes, boattails, flares, any number)
    let k0 = (0..nseg).find(|&k| x_le_root >= bb.station(k).0 - 1e-9 && x_le_root < seg_end(k) - 1e-9).ok_or_else(|| {
        Error::Unsupported(format!(
            "the fin root leading edge (x = {x_le_root:.4} d) lies ahead of the aft body (the nose ends at {:.4} d) or behind its last segment: fins stand on the aft segments",
            bb.body.nose_length()
        ))
    })?;
    let k1 = (k0..nseg).find(|&k| x_te_root > bb.station(k).0 + 1e-9 && x_te_root <= seg_end(k) + 1e-9).ok_or_else(|| {
        Error::Unsupported(format!("the fin root trailing edge (x = {x_te_root:.4} d) lies behind the body base or ahead of its leading edge"))
    })?;
    if let Some(k) = (k0..=k1).find(|&k| bb.segments[k].is_step()) {
        return Err(Error::Unsupported(format!(
            "the fin root crosses a diameter step (segment {k}, x = {:.4} to {:.4} d): fins stand on tubes, boattails and flares",
            bb.station(k).0,
            seg_end(k)
        )));
    }
    let a = host.n_up + host.n_nose + host.n_seg[..k0].iter().sum::<usize>();
    let b_old = host.n_up + host.n_nose + host.n_seg[..=k1].iter().sum::<usize>();
    let (x_a, x_b) = (xs[a], xs[b_old]);
    let x_le_root = if x_le_root - x_a > 1e-9 { x_le_root } else { x_a };
    let x_te_root = if x_b - x_te_root > 1e-9 { x_te_root } else { x_b };
    let flush = x_te_root >= x_b;
    // the body radius under the root: piecewise linear, its largest value is at an end or a station between the segments; the tip stands `span` above it
    let r_ref = (k0 + 1..=k1).map(|k| bb.station(k).1).chain([bb.r(x_le_root), bb.r(x_te_root)]).fold(0.0, f64::max);
    let nf = p.fin_chord_cells.unwrap_or(32usize << p.level);
    if nf < 2 {
        return Err(Error::InvalidInput("3D fins need at least 2 cells over the root chord".to_string()));
    }
    // minimum chord spacing `0.3 c / nf` at the edges: 0.2 resolves a blunt leading edge like 48 cells at +1 % cells, 0.1 and below diverge on the example rocket
    let mut edge = 0.3 * f.root_chord / nf as f64;
    if matches!(f.profile, FinProfile::Rounded) {
        // a round edge of radius `t / 2` is a polygon of a few cells: a first cell as wide as the radius grew a vacuum at the leading edge of a swept thick fin;
        // a fourth of the radius (not below a tenth of the chord's cell) settles it
        edge = edge.min((0.5 * f.thickness / LE_RADIUS_CELLS).max(0.1 * f.root_chord / nf as f64));
    }
    let mut fin_offs = two_sided_nodes(f.root_chord, nf, edge);
    fin_offs[nf] = x_te_root - x_le_root;
    // the stations between the segments under the root stay nodes (the body parts are split there): the nearest chord node moves onto each
    for k in k0 + 1..=k1 {
        let off = bb.station(k).0 - x_le_root;
        if off > 1e-9 && off < fin_offs[nf] - 1e-9 {
            let m = (1..nf).min_by(|&p, &q| (fin_offs[p] - off).abs().total_cmp(&(fin_offs[q] - off).abs())).unwrap();
            fin_offs[m] = off;
        }
    }
    if fin_offs.windows(2).any(|w| w[1] - w[0] <= 1e-9) {
        return Err(Error::Unsupported(
            "two segment stations lie within one chord cell of each other under the fin root: use more cells over the root chord".to_string(),
        ));
    }
    let dx_f = fin_offs[1] - fin_offs[0];
    // Regrade: the fin piece replaces the original nodes over its chord; geometric fans (growth <= 1.2) lead from its end cells to the first original node where the spacing has caught up
    // (ratio <= 1.5). Candidates: `(node, distance from the fin edge, width of the original cell beyond the node)`.
    let up: Vec<(usize, f64, f64)> = (a..b_old).rev().filter(|&o| x_le_root - xs[o] > 1e-9).map(|o| (o, x_le_root - xs[o], xs[o] - xs[o - 1])).collect();
    let o_max = if flush { (b_old + 60).min(xs.len() - 1) } else { b_old };
    let down: Vec<(usize, f64, f64)> = (a..=o_max)
        .filter(|&o| xs[o] - x_te_root > 1e-9)
        .map(|o| (o, xs[o] - x_te_root, if o + 1 < xs.len() { xs[o + 1] - xs[o] } else { xs[o] - xs[o - 1] }))
        .collect();
    let mut new = xs[..=a].to_vec();
    if let Some((o, m, q)) = fan(dx_f, &up, 1.4) {
        new = xs[..=o].to_vec();
        let sizes: Vec<f64> = (0..m).rev().map(|i| dx_f * q.powi(i as i32)).collect();
        let mut s = xs[o];
        for w in &sizes[..m - 1] {
            s += w;
            new.push(s);
        }
        new.push(x_le_root);
    }
    let i_le = new.len() - 1;
    new.extend((1..=nf).map(|i| x_le_root + fin_offs[i]));
    let i_te = new.len() - 1;
    let (o_down, m_down) = match fan(dx_f, &down, if flush && host.keep_wake { 1.25 } else { 1.4 }) {
        Some((o, m, q)) => {
            let mut s = 0.0;
            for i in 0..m - 1 {
                s += dx_f * q.powi(i as i32);
                new.push(x_te_root + s);
            }
            new.push(xs[o]);
            (o, m)
        }
        None => (b_old, 0),
    };
    new.extend_from_slice(&xs[o_down + 1..]);
    let i_seg1 = if flush { i_te } else { i_te + m_down + (b_old - o_down) };
    *xs = new;

    let r_t = r_ref;
    // the grid cannot take a chord that goes to zero: a pointed or elliptical planform is cut where its chord has fallen to a few per cent of the root's
    let span = match &f.planform {
        Some(pf) => pf.height_with_chord_at_least(TIP_CHORD_FLOOR * f.root_chord),
        None => f.span,
    };
    if r_far.is_nan() || r_far <= r_t + span || nj0 < 6 {
        return Err(Error::Grid("the fin tip must lie inside the domain".to_string()));
    }
    let sj0 = host.sj0.clone();
    let target = span / (r_far - r_t);
    let j_tip0 = (1..=nj0).min_by(|&a, &b| (sj0[a] - target).abs().total_cmp(&(sj0[b] - target).abs())).unwrap();
    let (sj, s_remap, j_tip) = match p.span_cells {
        None => {
            let s_remap: Vec<f64> = (0..=nj0)
                .map(|j| {
                    if j == j_tip0 {
                        target
                    } else if j < j_tip0 {
                        sj0[j] * target / sj0[j_tip0]
                    } else {
                        target + (sj0[j] - sj0[j_tip0]) * (1.0 - target) / (1.0 - sj0[j_tip0])
                    }
                })
                .collect();
            (sj0, s_remap, j_tip0)
        }
        Some(n) => {
            if n < 2 {
                return Err(Error::InvalidInput("span_cells >= 2 is required".to_string()));
            }
            let first = sj0[1];
            let inner = if first * n as f64 >= target {
                (0..=n).map(|j| target * j as f64 / n as f64).collect::<Vec<_>>()
            } else {
                geometric_offsets(first, target, n)
            };
            let c_last = inner[n] - inner[n - 1];
            let outer = 1.0 - target;
            // growth q of `m` cells c_last q, c_last q^2, .. summing to `outer`
            let growth = |m: usize| -> f64 {
                let (mut lo, mut hi) = (0.2f64, 4.0f64);
                for _ in 0..200 {
                    let q = 0.5 * (lo + hi);
                    let (mut s, mut d) = (0.0, c_last);
                    for _ in 0..m {
                        d *= q;
                        s += d;
                    }
                    if s < outer {
                        lo = q;
                    } else {
                        hi = q;
                    }
                }
                0.5 * (lo + hi)
            };
            let mut m = (nj0 - j_tip0).max(4);
            while growth(m) > 1.2 {
                m += 1;
                if m > 2000 {
                    return Err(Error::Grid("span_cells: no outer fan with growth <= 1.2".to_string()));
                }
            }
            let q = growth(m);
            let mut s = inner;
            let (mut acc, mut d) = (target, c_last);
            for _ in 0..m {
                d *= q;
                acc += d;
                s.push(acc);
            }
            *s.last_mut().unwrap() = 1.0;
            (s.clone(), s, n)
        }
    };
    let nj = s_remap.len() - 1;
    if j_tip + 4 > nj {
        return Err(Error::Grid("the fin tip is too close to the outer boundary".to_string()));
    }
    // the outline must stay inside the rebuilt segment: not ahead of its start, not behind the root trailing edge room (flush: not behind the base)
    let room = if i_te == i_seg1 { 1e-9 } else { 0.5 * (x_b - x_te_root) };
    let (x_front, x_back) = match &f.planform {
        Some(pf) => pf.x_extent_up_to(span),
        None => (f.sweep.min(0.0), (f.sweep + f.tip_chord).max(f.root_chord)),
    };
    let x_floor = xs[host.n_up + host.n_nose];
    if x_le_root + x_front < x_floor + ZONE_REACH.recip() * (x_le_root - x_floor) {
        return Err(Error::Unsupported(format!(
            "the fin outline reaches {:.4} d ahead of its root leading edge, too close to the end of the nose ({:.4} d ahead of the root)",
            -x_front,
            x_le_root - x_floor
        )));
    }
    if x_le_root + x_back > x_te_root + room {
        return Err(Error::Unsupported(format!(
            "the fin outline reaches {:.4} d behind its root trailing edge{}: a fin may not overhang the base",
            x_le_root + x_back - x_te_root,
            if i_te == i_seg1 { " (flush with the base)" } else { "" }
        )));
    }
    Ok(FinPlan {
        i_seg0: a,
        i_seg1,
        i_floor: host.n_up + host.n_nose,
        i_le,
        i_te,
        j_tip,
        x_le_root,
        x_te_root,
        r_t,
        r_tip: r_ref + span,
        span,
        planform: f.planform.clone(),
        sj,
        fin_offs,
        edge,
        // a round edge keeps the root's first chord cell down the span when asked for, and always on a fin whose tip trailing edge is behind the root's
        round_rows: matches!(f.profile, FinProfile::Rounded) && (p.fin_le_rows || x_le_root + x_back > x_te_root + 1e-9),
    })
}
