//! Builds the 3-D grid: the revolved meridian grid with the fin layers in `k`, solid parts marked, or the finless grid on the base-wake meridian grid.

use crate::engine::axisymmetric::body_grid::{axial_nodes, base_axial_nodes, base_domain_grid, base_rows_below, radial_fractions, BaseGridParams};
use crate::engine::three_d::grid::fin_rows::{shape_fin_layer, FinShape};
use crate::engine::three_d::grid::layers::{fill_theta, layers, sector_layers, stacked_layers};
use crate::engine::three_d::grid::params::{Domain3, Grid3Params};
use crate::engine::three_d::grid::plan::{plan_fins, wide_swept_flat, Host, SWEPT_FLAT_ACROSS};
use crate::error::Error;
use crate::solver::three_d::grid::{polygon_scale_where, revolve, AxisRun, Grid3, Part, SolidBox, Symmetry};
use std::f64::consts::PI;

/// Azimuth span and symmetry of the domain of `p`.
fn domain_span(p: &Grid3Params) -> Result<(f64, Symmetry), Error> {
    Ok(match (p.domain, &p.fins) {
        (Domain3::Half { .. }, _) => (PI, Symmetry::Half),
        (Domain3::Sector, Some(f)) if f.count >= 1 => (PI / f64::from(f.count), Symmetry::Sector { n: f.count }),
        (Domain3::Sector, _) => return Err(Error::InvalidInput("a sector needs fins".to_string())),
        (Domain3::Wedge { dtheta }, None) if dtheta > 0.0 && dtheta < PI => (dtheta, Symmetry::Wedge),
        (Domain3::Wedge { .. }, _) => return Err(Error::InvalidInput("a wedge needs 0 < dtheta < pi and no fins".to_string())),
    })
}

/// Build the 3D grid: with fins, the meridian grid's axial count changes by the rebuilt fin segment and a node row lies on the fin tip. On the base-wake grid the fins stand on the rows
/// above the body surface; a flush trailing edge ends on the base plane (coplanar with the base face) and the layer behind it tapers to the nominal width, keeping its surface angle below the base radius.
pub fn body_grid3(p: &Grid3Params) -> Result<Grid3, Error> {
    let first = body_grid3_inner(p);
    let Err(Error::Grid(m)) = &first else { return first };
    if !(m.starts_with("negative cell volume") || m.starts_with("non-positive fluid cell volume")) || p.fins.is_none() || p.fin_stack.is_some() || p.nk < 2 {
        return first;
    }
    // uniform azimuthal cells beside a fin that fold: name the cause and the smallest `nk` that does not (a negative volume is never the reason the caller sees)
    let (span, _) = domain_span(p)?;
    let cell = span.to_degrees() / p.nk as f64;
    let f = p.fins.as_ref().expect("fins");
    let valid = (p.nk + 1..=(3 * p.nk).max(p.nk + 8)).find(|&nk| body_grid3_inner(&Grid3Params { nk, ..p.clone() }).is_ok());
    Err(Error::Grid(format!(
        "the {} azimuthal cells of the domain are {cell:.1} degrees wide, too wide for the fins ({:.3} d thick, {:.2} d exposed span): a cell beside a fin folds ({m}): the gap cells on the two sides of the fin differ in width (the counts are rounded), so the polygon scale puts its two faces at different radii and shears the thin layer{}",
        p.nk,
        f.thickness,
        f.span,
        valid.map_or(", and no nk up to three times as large builds either: check the fins".to_string(), |n| format!("; use nk >= {n} ({:.1} degree cells)", span.to_degrees() / n as f64))
    )))
}

/// [`body_grid3`] without the explanation of a fold.
fn body_grid3_inner(p: &Grid3Params) -> Result<Grid3, Error> {
    if let (Some(bp), None) = (&p.base, &p.fins) {
        return base_grid3(p, bp);
    }
    let (span, sym) = domain_span(p)?;
    let wedge = sym == Symmetry::Wedge;
    let nk_req = if wedge { 1 } else { p.nk };
    if nk_req < 2 && !wedge && p.fin_stack.is_none() {
        return Err(Error::Grid("nk >= 2 is required".to_string()));
    }
    let n_fin = p.fin_cells_across;
    if n_fin == 0 && p.fins.is_some() {
        return Err(Error::InvalidInput("fin_cells_across >= 1 is required".to_string()));
    }
    // the meridian grid the fins stand on: its axial nodes, the host data of `plan_fins`, the first row above the body surface
    let (mut xs, host, j_off) = match &p.base {
        None => {
            let sp = &p.sting;
            if !(sp.nj >= 1 && sp.dr_wall > 0.0 && sp.r_far > 0.0) {
                return Err(Error::Grid("nj >= 1, dr_wall > 0 and r_far > 0 are required".to_string()));
            }
            let host = Host {
                body: &sp.body,
                n_up: sp.n_up,
                n_nose: sp.n_nose,
                n_seg: &sp.n_seg,
                r_far: sp.r_far,
                sj0: radial_fractions(sp.dr_wall, sp.r_far, sp.nj),
                keep_wake: false,
            };
            (axial_nodes(sp)?, host, 0)
        }
        Some(bp) => {
            let host = Host {
                body: &bp.body,
                n_up: bp.n_up,
                n_nose: bp.n_nose,
                n_seg: &bp.n_seg,
                r_far: bp.r_far,
                sj0: radial_fractions(bp.dr_wall, bp.r_far - bp.body.base_radius(), bp.nj_out),
                keep_wake: true,
            };
            (base_axial_nodes(bp)?.0, host, bp.n_sting + bp.n_gap)
        }
    };
    let r_far = host.r_far;
    let plan = match &p.fins {
        Some(f) => Some((plan_fins(p, f, &mut xs, &host)?, f)),
        None => None,
    };
    // a wide flat face on a swept edge gets more cells across and a longer needle ahead of it; the grids of every other fin are unchanged
    let wide_flat = p.fin_across_swept && plan.as_ref().is_some_and(|(pl, f)| wide_swept_flat(f, pl.edge));
    let n_fin = if wide_flat { n_fin.max(SWEPT_FLAT_ACROSS) } else { n_fin };
    let root = plan.as_ref().map(|(pl, f)| (pl.r_t, 0.5 * f.thickness));
    let lay = match (p.domain, &p.fins, &p.fin_stack, root) {
        (Domain3::Half { phase }, Some(f), None, _) => Some(layers(f.count, nk_req, phase, n_fin)?),
        (Domain3::Sector, Some(_), None, _) => Some(sector_layers(nk_req, span, n_fin)?),
        (Domain3::Half { phase }, Some(f), Some(st), Some((r, h))) => Some(stacked_layers(Some((f.count, phase)), st, r, h, span, n_fin)?),
        (Domain3::Sector, Some(_), Some(st), Some((r, h))) => Some(stacked_layers(None, st, r, h, span, n_fin)?),
        _ => None,
    };
    // with a stack the cells of the gaps, not `nk`, set the azimuthal count
    let nk = match (&lay, &p.fin_stack) {
        (Some(l), Some(_)) => l.n_f.iter().sum::<usize>() + l.gaps.iter().sum::<usize>(),
        _ => nk_req,
    };
    let ni = xs.len() - 1;
    // the base plane among the nodes (the rebuilt fin segment keeps it)
    let i_end = p.base.as_ref().map(|bp| {
        let xb = bp.body.x_base();
        xs.partition_point(|&v| v < xb - 1e-9 * (1.0 + xb.abs()))
    });
    let sj = match &plan {
        Some((pl, _)) => pl.sj.clone(),
        None => host.sj0.clone(),
    };
    let nj = j_off + sj.len() - 1;
    let n2 = (ni + 1) * (nj + 1);
    let below = match (&p.base, i_end) {
        (Some(bp), Some(ie)) => base_rows_below(bp, &xs, ie)?,
        _ => Vec::new(),
    };

    // (x, r) of every (i, j) node
    let mut xn = vec![0.0; n2];
    let mut rn = vec![0.0; n2];
    let r_in: Vec<f64> = xs.iter().map(|&x| host.body.r(x)).collect();
    for j in 0..=nj {
        for i in 0..=ni {
            xn[j * (ni + 1) + i] = xs[i];
            rn[j * (ni + 1) + i] = if j < j_off { below[j * (ni + 1) + i] } else { r_in[i] + sj[j - j_off] * (r_far - r_in[i]) };
        }
    }
    let (alpha, half_w) = match &plan {
        Some((pl, f)) => {
            let cell_ang = lay.as_ref().map_or(span / nk as f64, |l| l.cell_ang);
            let shape = FinShape { plan: pl, fins: f, xs: &xs, r_in: &r_in, r_far, ni, nj, j_off, cell_ang, n_fin, wide_flat };
            shape_fin_layer(&shape, &mut xn, &mut rn)?
        }
        None => (Vec::new(), Vec::new()),
    };

    let nn = (ni + 1) * (nj + 1) * (nk + 1);
    let (mut x, mut y, mut z) = (vec![0.0; nn], vec![0.0; nn], vec![0.0; nn]);
    let mut theta = vec![0.0; nk + 1];
    // nodes across the fin layers (not the symmetry planes) as `(k, azimuth of the layer, place between the faces)`: the place is -1 / +1 at the two faces, uniform between,
    // as a fraction of the half-thickness from the mid-plane
    let mut sides: Vec<(usize, f64, f64)> = Vec::new();
    if let Some(l) = &lay {
        let nl = l.theta_f.len();
        for m in 0..nl {
            let (hf, hl) = (l.half_first && m == 0, l.half_last && m + 1 == nl);
            let c = l.n_f[m];
            let (f_lo, f_hi) = (if hf { 0.0 } else { -1.0 }, if hl { 0.0 } else { 1.0 });
            for q in 0..=c {
                if (q == 0 && hf) || (q == c && hl) {
                    continue;
                }
                let frac = if q == 0 {
                    f_lo
                } else if q == c {
                    f_hi
                } else {
                    f_lo + (f_hi - f_lo) * q as f64 / c as f64
                };
                sides.push((l.k_f[m] + q, l.theta_f[m], frac));
            }
        }
    }
    // cells of the fin layers, solid inside the planform: they do not set the scale of the lines at their sides
    let mut layer_cell = vec![false; nk];
    if let Some(l) = &lay {
        for (&kf, &c) in l.k_f.iter().zip(&l.n_f) {
            layer_cell[kf..kf + c].fill(true);
        }
    }
    for j in 0..=nj {
        for i in 0..=ni {
            let c = j * (ni + 1) + i;
            // rows below the body surface (the solid body block; behind the base the wake rows down to the axis) take the node angles and scales of the surface row `j_off`:
            // the lines are planes through the axis there, so no cell shears where the layer is wide and the layer tapering behind the trailing edge is a thin sector to the axis
            let cr = if plan.is_some() && j < j_off { j_off * (ni + 1) + i } else { c };
            // the rows of the body block upstream of the nose tip lie below the axis: clamped onto it as in `revolve`, their cells are dead
            let (xc, r, r_ref) = (xn[c], rn[c].max(0.0), rn[cr].max(0.0));
            let in_plan = plan.as_ref().is_some_and(|(pl, _)| (pl.i_le..=pl.i_te).contains(&i) && cr >= j_off * (ni + 1) && cr / (ni + 1) - j_off <= pl.j_tip);
            let scale_of = |theta: &[f64]| polygon_scale_where(theta, |k| !(in_plan && layer_cell[k]));
            match &lay {
                Some(l) => {
                    fill_theta(&mut theta, l, alpha[cr], span);
                    if !half_w[cr].is_nan() {
                        // the nodes of a line are scaled by `polygon_scale` (the rings keep the circle's area), which moves the fin faces out: put every side node
                        // where its scaled offset is the half-thickness (the scale depends on the neighbouring angles: a few passes)
                        for _ in 0..8 {
                            let s = scale_of(&theta);
                            for &(k, th, frac) in &sides {
                                theta[k] = th + frac.signum() * (frac.abs() * half_w[cr] / (r_ref * s[k])).min(0.99).asin();
                            }
                        }
                    }
                }
                None => {
                    for (k, t) in theta.iter_mut().enumerate() {
                        *t = span * k as f64 / nk as f64;
                    }
                }
            }
            let scale = scale_of(&theta);
            for k in 0..=nk {
                let id = (k * (nj + 1) + j) * (ni + 1) + i;
                x[id] = xc;
                y[id] = r * scale[k] * theta[k].sin();
                z[id] = r * scale[k] * theta[k].cos();
            }
        }
    }
    let mut g = Grid3::try_from_nodes(ni, nj, nk, x, y, z).map_err(Error::Grid)?;
    g.sym = sym;
    g.theta_span = span;
    g.roughness = p.roughness;
    let col = |x: f64| xs.partition_point(|&v| v < x - 1e-9 * (1.0 + x.abs())).min(ni);
    let bb = host.body;
    match (&p.base, i_end) {
        (Some(bp), Some(ie)) => {
            // the body is a solid block under row `j_off` from the nose tip to the base plane (its cells upstream of the tip are dead, see `revolve`), split by segment,
            // with the sting block behind the base; the axis rows are the line `j_off` upstream and the rows `j = 0` in the wake
            let n_up = bp.n_up;
            g.axis.push(AxisRun { j: j_off, i: 0..n_up });
            if bp.n_sting == 0 {
                g.axis.push(AxisRun { j: 0, i: ie..ni });
            }
            let (rows, ks) = (0..j_off, 0..nk);
            g.mark_solid(SolidBox { i: 0..n_up, j: rows.clone(), k: ks.clone() }, None);
            let mut i0 = n_up;
            for s in 0..=bb.segments.len() {
                let x_end = if s == 0 { bb.body.nose_length() } else { bb.station(s).0 };
                let i1 = col(x_end).max(i0);
                g.mark_solid(SolidBox { i: i0..i1, j: rows.clone(), k: ks.clone() }, Some(Part::Body(s as u16)));
                i0 = i1;
            }
            if i0 != ie {
                return Err(Error::Grid(format!("the body block ends at {i0} but the base plane is node {ie}")));
            }
            if bp.n_sting > 0 {
                g.mark_solid(SolidBox { i: ie..ni, j: 0..bp.n_sting, k: ks }, Some(Part::Sting));
            }
            mark_jet(&mut g, bp, ie, nk);
        }
        _ => {
            g.axis = vec![AxisRun { j: 0, i: 0..host.n_up }];
            // the body is the `j = 0` wall: its runs by body segment (the nose, each aft segment, then the sting extension)
            let mut i0 = host.n_up;
            for s in 0..=bb.segments.len() {
                let x_end = if s == 0 { bb.body.nose_length() } else { bb.station(s).0 };
                let i1 = col(x_end).max(i0);
                g.wall_j0.push((i0..i1, Part::Body(s as u16)));
                i0 = i1;
            }
            g.wall_j0.push((i0..ni, Part::Sting));
        }
    }
    if let (Some((pl, _)), Some(l)) = (&plan, &lay) {
        for (&kf, &c) in l.k_f.iter().zip(&l.n_f) {
            g.mark_solid(SolidBox { i: pl.i_le..pl.i_te, j: j_off..j_off + pl.j_tip, k: kf..kf + c }, Some(Part::Fin(0)));
        }
    }
    for k in 0..nk {
        for j in 0..nj {
            for i in 0..ni {
                if !g.is_solid(i, j, k) && g.vol[g.cell(i, j, k)] <= 0.0 && (p.base.is_some() || i >= host.n_up) {
                    return Err(Error::Grid(format!("non-positive fluid cell volume at ({i},{j},{k})")));
                }
            }
        }
    }
    Ok(g)
}

/// A single-cell wedge of angle `dtheta` on a 2D grid whose `j = 0` boundary is the body wall behind `n_axis` columns on the axis (the cone and ogive validation grids):
/// area-preserving nodes, the axis run, the wall a body part.
pub fn wedge_of_meridian(g2: &crate::solver::axisymmetric::grid::Grid, dtheta: f64, n_axis: usize) -> Result<Grid3, Error> {
    let mut g = revolve(g2, 1, &[0.0, dtheta]).map_err(Error::Grid)?;
    g.axis = vec![AxisRun { j: 0, i: 0..n_axis }];
    g.sym = Symmetry::Wedge;
    g.theta_span = dtheta;
    g.wall_j0.push((n_axis..g.ni, Part::Body(0)));
    Ok(g)
}

/// Motor-on grids: the nozzle rows of the 2D base grid as a face patch on the base: the two body-block cell columns ahead of the base plane in those rows become `Part::Jet`,
/// their `+i` faces the exit (`Wall::Jet`); the rest of the base stays `Wall::Base`.
fn mark_jet(g: &mut Grid3, bp: &BaseGridParams, i_end: usize, nk: usize) {
    if let Some(nz) = &bp.nozzle {
        g.mark_solid(SolidBox { i: i_end - 2..i_end, j: 0..nz.n_jet, k: 0..nk }, Some(Part::Jet));
    }
}

/// A finless grid on the base-wake meridian grid `bp` (`base_domain_grid`): the body block (nose tip to base plane) is solid, split by segment, its cells upstream of the nose tip are dead
/// (see `revolve`), a sting is its own part; axis runs: the line `j_end` upstream of the nose and, without a sting, the rows `j = 0` behind the base.
fn base_grid3(p: &Grid3Params, bp: &BaseGridParams) -> Result<Grid3, Error> {
    let (span, sym) = domain_span(p)?;
    let nk = if sym == Symmetry::Wedge { 1 } else { p.nk };
    if nk < 2 && sym != Symmetry::Wedge {
        return Err(Error::Grid("nk >= 2 is required".to_string()));
    }
    let (g2, blk) = base_domain_grid(bp)?;
    let theta: Vec<f64> = (0..=nk).map(|k| span * k as f64 / nk as f64).collect();
    let mut g = revolve(&g2, nk, &theta).map_err(Error::Grid)?;
    let (ni, n_up) = (g.ni, bp.n_up);
    g.axis.push(AxisRun { j: blk.j_end, i: 0..n_up });
    if blk.j_sting == 0 {
        g.axis.push(AxisRun { j: 0, i: blk.i_end..ni });
    }
    g.sym = sym;
    g.theta_span = span;
    g.roughness = p.roughness;
    let (rows, ks) = (0..blk.j_end, 0..nk);
    g.mark_solid(SolidBox { i: 0..n_up, j: rows.clone(), k: ks.clone() }, None);
    let mut i0 = n_up;
    for (s, n) in std::iter::once(bp.n_nose).chain(bp.n_seg.iter().copied()).enumerate() {
        g.mark_solid(SolidBox { i: i0..i0 + n, j: rows.clone(), k: ks.clone() }, Some(Part::Body(s as u16)));
        i0 += n;
    }
    if i0 != blk.i_end {
        return Err(Error::Grid(format!("the body block ends at {} but its segments at {i0}", blk.i_end)));
    }
    if blk.j_sting > 0 {
        g.mark_solid(SolidBox { i: blk.i_end..ni, j: 0..blk.j_sting, k: ks }, Some(Part::Sting));
    }
    mark_jet(&mut g, bp, blk.i_end, nk);
    for k in 0..nk {
        for j in 0..g.nj {
            for i in 0..ni {
                if !g.is_solid(i, j, k) && g.vol[g.cell(i, j, k)] <= 0.0 {
                    return Err(Error::Grid(format!("non-positive fluid cell volume at ({i},{j},{k})")));
                }
            }
        }
    }
    Ok(g)
}
