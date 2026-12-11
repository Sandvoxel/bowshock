//! Line-implicit pseudo-time stepping (Beam-Warming approximate factorisation): `(I/dt - dR/dU) dU = R` with the full limited residual on the right and
//! first-order Rusanov-linearised flux Jacobians on the left, solved as block-tridiagonal lines per direction; optional viscous and low-Mach terms.

use crate::solver::axisymmetric::gas::{cons_to_prim, prim_to_cons, sound_speed, Cons, Prim, GAMMA};
use crate::solver::axisymmetric::grid::Face;
use crate::solver::axisymmetric::solver::{pidx, Bc, Solver};
use crate::solver::axisymmetric::viscous::{self, wall_ghost};
use crate::solver::implicit_params::{DtMode, ImplicitParams, LOW_MACH_UINF_CUTOFF, LOW_MACH_UREF_EPS};
use crate::solver::limiter::shock_weight;
use rayon::prelude::*;

/// Row-major 4x4 block.
pub type M4 = [f64; 16];

pub(crate) const ZERO: M4 = [0.0; 16];
pub(crate) const EYE: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

impl Solver {
    /// Restart the CFL ramp of the implicit scheme (call at the start of a run / after a change of the free stream).
    pub fn restart_ramp(&mut self) {
        self.ramp_k = 0;
    }
}

/// Weiss-Smith low-Mach preconditioning of the implicit left-hand side (`ImplicitParams::low_mach_precond`): `P` replaces `I`, the dissipation is `P |P^-1 A|`
/// and the time step uses the preconditioned spectral radius; the right-hand side is untouched, so the converged state is unchanged.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LowMach {
    /// `max(LOW_MACH_UREF_EPS c_inf, LOW_MACH_UINF_CUTOFF |u_inf|)`: lower bound of the reference velocity.
    pub(crate) ur_min: f64,
}

/// Variant C of `P |P^-1 A|` at the face between `wl` and `wr` (Roe average): `|M|`, `M = P^-1 A`, is the quadratic polynomial through `|lambda|`
/// (entropy fix `eps_fix c`) at its three distinct eigenvalues (Newton form), multiplied by `P`.
pub(crate) fn abs_jacobian_pc(wl: &Prim, wr: &Prim, nx: f64, nr: f64, eps_fix: f64, lm: &LowMach) -> M4 {
    let (sl, sr) = (wl[0].sqrt(), wr[0].sqrt());
    let inv = 1.0 / (sl + sr);
    let (u, v) = ((sl * wl[1] + sr * wr[1]) * inv, (sl * wl[2] + sr * wr[2]) * inv);
    let hl = GAMMA * wl[3] / ((GAMMA - 1.0) * wl[0]) + 0.5 * (wl[1] * wl[1] + wl[2] * wl[2]);
    let hr = GAMMA * wr[3] / ((GAMMA - 1.0) * wr[0]) + 0.5 * (wr[1] * wr[1] + wr[2] * wr[2]);
    let h = (sl * hl + sr * hr) * inv;
    let c = ((GAMMA - 1.0) * (h - 0.5 * (u * u + v * v))).max(1e-300).sqrt();
    let ur = (u * u + v * v).sqrt().max(lm.ur_min).min(c);
    if ur >= c {
        return abs_jacobian(wl, wr, nx, nr, eps_fix);
    }
    let a = u * nx + v * nr;
    let wa: Prim = [1.0, u, v, (GAMMA - 1.0) / GAMMA * (h - 0.5 * (u * u + v * v))];
    let (am, p, pi) = (flux_jacobian(&wa, nx, nr), precond_matrix(&wa, ur), precond_inverse(&wa, ur));
    let m = mm(&pi, &am);
    let (u1, c1) = precond_speeds(a, c, ur);
    let (l2, l3) = (u1 + c1, u1 - c1);
    let eps = eps_fix * c;
    let fix = |l: f64| if l.abs() >= eps { l.abs() } else { 0.5 * (l * l / eps + eps) };
    let (e1, e2, e3) = (fix(a), fix(l2), fix(l3));
    let d1 = (e2 - e1) / (l2 - a);
    let d2 = ((e3 - e1) / (l3 - a) - d1) / (l3 - l2);
    let mut b1 = m;
    let mut b2 = m;
    for q in 0..4 {
        b1[5 * q] -= a;
        b2[5 * q] -= l2;
    }
    let prod = mm(&b1, &b2);
    let mut pm = [0.0; 16];
    for k in 0..16 {
        pm[k] = d1 * b1[k] + d2 * prod[k];
    }
    for q in 0..4 {
        pm[5 * q] += e1;
    }
    mm(&p, &pm)
}

impl LowMach {
    /// The preconditioning of the solver's free stream when `p.low_mach_precond` is set.
    pub(crate) fn of(s: &Solver, p: &ImplicitParams) -> Option<LowMach> {
        p.low_mach_precond.then(|| LowMach::for_freestream(&s.cfg.freestream))
    }

    /// `ur_min` of the free stream `fs`: `eps c_inf`, cut off at `|u_inf|` (so `P = I` in the free stream of a supersonic run).
    pub(crate) fn for_freestream(fs: &Prim) -> LowMach {
        LowMach { ur_min: (LOW_MACH_UREF_EPS * sound_speed(fs)).max(LOW_MACH_UINF_CUTOFF * (fs[1] * fs[1] + fs[2] * fs[2]).sqrt()) }
    }

    /// Reference velocity `U_r = clamp(|u|, eps c_inf, c)` of the state `w` with sound speed `c`.
    #[inline]
    pub(crate) fn u_ref(&self, w: &Prim, c: f64) -> f64 {
        (w[1] * w[1] + w[2] * w[2]).sqrt().max(self.ur_min).min(c)
    }

    /// Preconditioning matrix `P = Gamma (dU/dQ)^-1` of the state `w`: `P = I + (1/U_r^2 - 1/c^2) a (dp/dU)` with `a = (1, u, v, H)`,
    /// `dp/dU = (gamma - 1)(q^2/2, -u, -v, 1)`; the identity when `U_r = c`.
    pub(crate) fn p_matrix(&self, w: &Prim) -> M4 {
        let c = sound_speed(w);
        let ur = self.u_ref(w, c);
        if ur >= c {
            return EYE;
        }
        precond_matrix(w, ur)
    }
}

/// `P` for the reference velocity `ur` (see [`LowMach::p_matrix`]).
pub(crate) fn precond_matrix(w: &Prim, ur: f64) -> M4 {
    let [rho, u, v, p] = *w;
    let g1 = GAMMA - 1.0;
    let c2 = GAMMA * p / rho;
    let q2 = u * u + v * v;
    let h = GAMMA * p / (g1 * rho) + 0.5 * q2;
    let kappa = 1.0 / (ur * ur) - 1.0 / c2;
    let a = [1.0, u, v, h];
    let g = [g1 * 0.5 * q2, -g1 * u, -g1 * v, g1];
    let mut m = EYE;
    for i in 0..4 {
        for j in 0..4 {
            m[4 * i + j] += kappa * a[i] * g[j];
        }
    }
    m
}

/// `P^-1 = I - kappa a g / (1 + kappa c^2)` (`g . a = c^2`).
pub(crate) fn precond_inverse(w: &Prim, ur: f64) -> M4 {
    let [rho, u, v, p] = *w;
    let g1 = GAMMA - 1.0;
    let c2 = GAMMA * p / rho;
    let q2 = u * u + v * v;
    let h = GAMMA * p / (g1 * rho) + 0.5 * q2;
    let kappa = 1.0 / (ur * ur) - 1.0 / c2;
    let f = kappa / (1.0 + kappa * c2);
    let a = [1.0, u, v, h];
    let g = [g1 * 0.5 * q2, -g1 * u, -g1 * v, g1];
    let mut m = EYE;
    for i in 0..4 {
        for j in 0..4 {
            m[4 * i + j] -= f * a[i] * g[j];
        }
    }
    m
}

/// Preconditioned eigenvalue data of the normal speed `un` (any sign), `b = U_r^2 / c^2`: `(u', c')` with `u' = un (1 + b)/2`,
/// `c' = sqrt(un^2 (1-b)^2 + 4 b c^2)/2`; the largest eigenvalue magnitude is `|u'| + c'`, `= |un| + c` for `b = 1`.
#[inline]
fn precond_speeds(un: f64, c: f64, ur: f64) -> (f64, f64) {
    let b = ur * ur / (c * c);
    (0.5 * un * (1.0 + b), 0.5 * (un * un * (1.0 - b) * (1.0 - b) + 4.0 * b * c * c).sqrt())
}

/// Preconditioned spectral radius `|u'| + c'` of the state `w` for the unit normal `(nx, nr)`.
#[inline]
fn spectral_pc(w: &Prim, nx: f64, nr: f64, lm: &LowMach) -> f64 {
    let c = sound_speed(w);
    let un = w[1] * nx + w[2] * nr;
    let (u1, c1) = precond_speeds(un, c, lm.u_ref(w, c));
    u1.abs() + c1
}

/// `A = d(F.n)/dU` for the primitive state `w` (conservative variables `(rho, rho u, rho v, E)`).
#[rustfmt::skip]
pub fn flux_jacobian(w: &Prim, nx: f64, nr: f64) -> M4 {
    let [rho, u, v, p] = *w;
    let g1 = GAMMA - 1.0;
    let q2 = u * u + v * v;
    let th = u * nx + v * nr;
    let phi = 0.5 * g1 * q2;
    let h = GAMMA * p / (g1 * rho) + 0.5 * q2;
    [
        0.0, nx, nr, 0.0,
        phi * nx - u * th, th + (2.0 - GAMMA) * u * nx, u * nr - g1 * v * nx, g1 * nx,
        phi * nr - v * th, v * nx - g1 * u * nr, th + (2.0 - GAMMA) * v * nr, g1 * nr,
        th * (phi - h), h * nx - g1 * u * th, h * nr - g1 * v * th, GAMMA * th,
    ]
}

#[inline]
fn mm(a: &M4, b: &M4) -> M4 {
    let mut c = [0.0; 16];
    for i in 0..4 {
        for k in 0..4 {
            let aik = a[4 * i + k];
            for j in 0..4 {
                c[4 * i + j] += aik * b[4 * k + j];
            }
        }
    }
    c
}

#[inline]
fn mv(a: &M4, x: &Cons) -> Cons {
    let mut y = [0.0; 4];
    for i in 0..4 {
        y[i] = a[4 * i] * x[0] + a[4 * i + 1] * x[1] + a[4 * i + 2] * x[2] + a[4 * i + 3] * x[3];
    }
    y
}

#[inline]
fn axpy(a: &mut M4, s: f64, b: &M4) {
    for k in 0..16 {
        a[k] += s * b[k];
    }
}

/// Inverse of a 4x4 matrix (Gauss-Jordan with partial pivoting).
pub fn inv4(m: &M4) -> M4 {
    let mut a = *m;
    let mut inv = EYE;
    for c in 0..4 {
        let mut piv = c;
        for r in c + 1..4 {
            if a[4 * r + c].abs() > a[4 * piv + c].abs() {
                piv = r;
            }
        }
        if piv != c {
            for k in 0..4 {
                a.swap(4 * c + k, 4 * piv + k);
                inv.swap(4 * c + k, 4 * piv + k);
            }
        }
        let d = 1.0 / a[4 * c + c];
        for k in 0..4 {
            a[4 * c + k] *= d;
            inv[4 * c + k] *= d;
        }
        for r in 0..4 {
            if r != c {
                let f = a[4 * r + c];
                if f != 0.0 {
                    for k in 0..4 {
                        a[4 * r + k] -= f * a[4 * c + k];
                        inv[4 * r + k] -= f * inv[4 * c + k];
                    }
                }
            }
        }
    }
    inv
}

/// Block-tridiagonal solve `lo_k x_{k-1} + d_k x_k + up_k x_{k+1} = rhs_k` (in place in `rhs`); `y` is scratch (`n` blocks).
fn block_thomas(n: usize, lo: &[M4], d: &[M4], up: &[M4], rhs: &mut [Cons], y: &mut [M4]) {
    for k in 0..n {
        let mut m = d[k];
        let mut r = rhs[k];
        if k > 0 {
            let t = mm(&lo[k], &y[k - 1]);
            axpy(&mut m, -1.0, &t);
            let lg = mv(&lo[k], &rhs[k - 1]);
            for q in 0..4 {
                r[q] -= lg[q];
            }
        }
        let minv = inv4(&m);
        rhs[k] = mv(&minv, &r);
        if k + 1 < n {
            y[k] = mm(&minv, &up[k]);
        }
    }
    for k in (0..n.saturating_sub(1)).rev() {
        let t = mv(&y[k], &rhs[k + 1]);
        for q in 0..4 {
            rhs[k][q] -= t[q];
        }
    }
}

/// `|A|` of the Roe-averaged state for the unit normal `(nx, nr)`: the quadratic polynomial through `|lambda|` at `u_n`, `u_n +- c`, with eigenvalues
/// limited below by `0.1 c` (Harten-type entropy fix, quadratic blend) so stagnation points and walls keep some dissipation.
pub fn abs_jacobian(wl: &Prim, wr: &Prim, nx: f64, nr: f64, eps_fix: f64) -> M4 {
    let (sl, sr) = (wl[0].sqrt(), wr[0].sqrt());
    let inv = 1.0 / (sl + sr);
    let (u, v) = ((sl * wl[1] + sr * wr[1]) * inv, (sl * wl[2] + sr * wr[2]) * inv);
    let hl = GAMMA * wl[3] / ((GAMMA - 1.0) * wl[0]) + 0.5 * (wl[1] * wl[1] + wl[2] * wl[2]);
    let hr = GAMMA * wr[3] / ((GAMMA - 1.0) * wr[0]) + 0.5 * (wr[1] * wr[1] + wr[2] * wr[2]);
    let h = (sl * hl + sr * hr) * inv;
    let c = ((GAMMA - 1.0) * (h - 0.5 * (u * u + v * v))).max(1e-300).sqrt();
    let a = u * nx + v * nr;
    let eps = eps_fix * c;
    let fix = |l: f64| if l.abs() >= eps { l.abs() } else { 0.5 * (l * l / eps + eps) };
    let (e1, e2, e3) = (fix(a), fix(a + c), fix(a - c));
    let d1 = (e2 - e1) / c;
    let d2 = (e2 + e3 - 2.0 * e1) / (2.0 * c * c);
    // Roe-averaged state expressed as primitive variables for the Jacobian: rho is irrelevant for A(u, v, H)
    let wa: Prim = [1.0, u, v, (GAMMA - 1.0) / GAMMA * (h - 0.5 * (u * u + v * v))];
    let am = flux_jacobian(&wa, nx, nr);
    let mut b1 = am;
    let mut b2 = am;
    for q in 0..4 {
        b1[5 * q] -= a;
        b2[5 * q] -= a + c;
    }
    let prod = mm(&b1, &b2);
    let mut out = [0.0; 16];
    for k in 0..16 {
        out[k] = d1 * b1[k] + d2 * prod[k];
    }
    for q in 0..4 {
        out[5 * q] += e1;
    }
    out
}

#[inline]
fn spectral(w: &Prim, nx: f64, nr: f64) -> f64 {
    (w[1] * nx + w[2] * nr).abs() + sound_speed(w)
}

/// Reflection matrix of the conserved variables about the wall normal `(nx, nr)` (momentum mirrored, scalars kept).
fn reflection(nx: f64, nr: f64) -> M4 {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0 - 2.0 * nx * nx, -2.0 * nx * nr, 0.0, 0.0, -2.0 * nx * nr, 1.0 - 2.0 * nr * nr, 0.0, 0.0, 0.0, 0.0, 1.0]
}

/// `dU_ghost / dU_interior` of the no-slip wall ghost `(rho, -u, -v, p)`: `diag(1, -1, -1, 1)`.
const NOSLIP: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// `T = dU_ghost / dU_interior` of the first ghost layer.
fn ghost_jacobian(bc: Bc, fs: &Prim, edge: &Prim, f: &Face, outward: f64) -> M4 {
    match bc {
        Bc::Freestream => ZERO,
        Bc::Extrapolate => EYE,
        Bc::SlipWall => reflection(f.nx, f.nr),
        Bc::Characteristic | Bc::PressureOutflow => {
            let u0 = prim_to_cons(edge);
            let g0 = prim_to_cons(&Solver::ghost_state(bc, fs, edge, edge, f, outward));
            let mut t = ZERO;
            for q in 0..4 {
                let h = 1e-7 * (1.0 + u0[q].abs());
                let mut up = u0;
                up[q] += h;
                let e = cons_to_prim(&up);
                let g = prim_to_cons(&Solver::ghost_state(bc, fs, &e, &e, f, outward));
                for r in 0..4 {
                    t[4 * r + q] = (g[r] - g0[r]) / h;
                }
            }
            t
        }
    }
}

/// Blocks `(lo, d, up)` of `I - dt J` for a cell with states `wk` (cell), `wm` / `wp` (lower / upper neighbour or ghost), faces `fl`, `fr` and volume `vol`.
/// `visc_l`, `visc_r`: diffusive spectral radii of the two faces (`0.0` when inviscid), adding `2 visc I` to the dissipation.
fn cell_blocks(
    wk: &Prim,
    wm: &Prim,
    wp: &Prim,
    fl: &Face,
    fr: &Face,
    vol: f64,
    dt: f64,
    lines: bool,
    src: f64,
    roe: bool,
    eps_fix: f64,
    visc_l: f64,
    visc_r: f64,
    lm: Option<&LowMach>,
) -> (M4, M4, M4) {
    let s = 0.5 * dt / vol;
    let (wl, wr) = (fl.w(), fr.w());
    // dissipation matrices of the lower / upper face
    let (mut dis_l, mut dis_r) = if roe {
        {
            // same shock sensor as the face flux: Rusanov-like dissipation inside shocks, Roe-type elsewhere (preconditioned `P |P^-1 A|` for the
            // Roe-type part when the low-Mach preconditioning is on; the Rusanov part is the right-hand side's `lambda I`)
            let (mut dl, mut dr) = match lm {
                Some(l) => (abs_jacobian_pc(wm, wk, fl.nx, fl.nr, eps_fix, l), abs_jacobian_pc(wk, wp, fr.nx, fr.nr, eps_fix, l)),
                None => (abs_jacobian(wm, wk, fl.nx, fl.nr, eps_fix), abs_jacobian(wk, wp, fr.nx, fr.nr, eps_fix)),
            };
            let (tl, tr) = (shock_weight(wm[3], wk[3]), shock_weight(wk[3], wp[3]));
            if tl > 0.0 || tr > 0.0 {
                let lam_l = spectral(wk, fl.nx, fl.nr).max(spectral(wm, fl.nx, fl.nr));
                let lam_r = spectral(wk, fr.nx, fr.nr).max(spectral(wp, fr.nx, fr.nr));
                for x in dl.iter_mut() {
                    *x *= 1.0 - tl;
                }
                for x in dr.iter_mut() {
                    *x *= 1.0 - tr;
                }
                for q in 0..4 {
                    dl[5 * q] += tl * lam_l;
                    dr[5 * q] += tr * lam_r;
                }
            }
            (dl, dr)
        }
    } else {
        let lam_l = spectral(wk, fl.nx, fl.nr).max(spectral(wm, fl.nx, fl.nr));
        let lam_r = spectral(wk, fr.nx, fr.nr).max(spectral(wp, fr.nx, fr.nr));
        let (mut dl, mut dr) = (ZERO, ZERO);
        for q in 0..4 {
            dl[5 * q] = lam_l;
            dr[5 * q] = lam_r;
        }
        (dl, dr)
    };
    for q in 0..4 {
        dis_l[5 * q] += 2.0 * visc_l;
        dis_r[5 * q] += 2.0 * visc_r;
    }
    let mut d = lm.map_or(EYE, |l| l.p_matrix(wk));
    let ak_r = flux_jacobian(wk, fr.nx, fr.nr);
    let ak_l = flux_jacobian(wk, fl.nx, fl.nr);
    axpy(&mut d, s * wr, &ak_r);
    axpy(&mut d, -s * wl, &ak_l);
    axpy(&mut d, s * wr, &dis_r);
    axpy(&mut d, s * wl, &dis_l);
    if src != 0.0 {
        // axisymmetric pressure source S = (0, 0, p A / V, 0): -dt dS/dU, `src = A / V`
        let g1 = GAMMA - 1.0;
        let c = -dt * src * g1;
        d[8] += c * 0.5 * (wk[1] * wk[1] + wk[2] * wk[2]);
        d[9] += -c * wk[1];
        d[10] += -c * wk[2];
        d[11] += c;
    }
    if !lines {
        return (ZERO, d, ZERO);
    }
    let mut lo = flux_jacobian(wm, fl.nx, fl.nr);
    axpy(&mut lo, 1.0, &dis_l);
    for x in lo.iter_mut() {
        *x *= -s * wl;
    }
    let mut up = flux_jacobian(wp, fr.nx, fr.nr);
    axpy(&mut up, -1.0, &dis_r);
    for x in up.iter_mut() {
        *x *= s * wr;
    }
    (lo, d, up)
}

/// Blocks `(lo, d, up)` of the factor `I - dt J_dir` for every cell, stored per cell index (`c = j ni + i`).
/// Cells of a solid block have zero blocks and are not part of any line.
pub(crate) struct Factor {
    pub(crate) lo: Vec<M4>,
    pub(crate) d: Vec<M4>,
    pub(crate) up: Vec<M4>,
}

/// Assemble the i factor (`dir_i = true`, lines along i) or the j factor.
fn assemble(s: &Solver, p: &ImplicitParams, dir_i: bool, lm: Option<&LowMach>) -> Factor {
    let (ni, nj) = (s.grid.ni, s.grid.nj);
    let blk = s.block;
    let fs = s.cfg.freestream;
    let bcs = s.cfg.bc;
    let (grid, w, dt) = (&s.grid, &s.w, &s.dt);
    let ghost_t = |bc: Bc, edge: &Prim, f: &Face, outward: f64, noslip: bool| -> M4 {
        if p.implicit_bc {
            if noslip && bc == Bc::SlipWall {
                NOSLIP
            } else {
                ghost_jacobian(bc, &fs, edge, f, outward)
            }
        } else {
            ZERO
        }
    };
    let walls = s.walls();
    let viscous_on = s.viscous.is_some();
    let (mu, mu_t, rough) = (&s.mu, &s.mu_t, &s.rough_wall);
    let n = ni * nj;
    let mut fac = Factor { lo: vec![ZERO; n], d: vec![ZERO; n], up: vec![ZERO; n] };
    let (lo, d, up) = (&mut fac.lo, &mut fac.d, &mut fac.up);
    lo.par_chunks_mut(ni).zip(d.par_chunks_mut(ni)).zip(up.par_chunks_mut(ni)).enumerate().for_each(|(j, ((lo_r, d_r), up_r))| {
        for i in 0..ni {
            if blk.is_some_and(|b| b.solid(i, j)) {
                d_r[i] = EYE;
                continue;
            }
            let c = j * ni + i;
            let (ii, jj) = (i as isize, j as isize);
            let wk = &w[pidx(ni, ii, jj)];
            let (src, k, kn, k0) = if dir_i {
                (0.0, i, ni, blk.map_or(0, |b| b.row_start(j).unwrap_or(ni)))
            } else {
                (grid.area[c] / grid.vol[c], j, nj, blk.map_or(0, |b| b.col_start(i)))
            };
            let (fl, fr) = if dir_i {
                (&grid.iface[j * (ni + 1) + i], &grid.iface[j * (ni + 1) + i + 1])
            } else {
                (&grid.jface[j * ni + i], &grid.jface[(j + 1) * ni + i])
            };
            let (wm_idx, wp_idx) = if dir_i { (pidx(ni, ii - 1, jj), pidx(ni, ii + 1, jj)) } else { (pidx(ni, ii, jj - 1), pidx(ni, ii, jj + 1)) };
            let wall_lower = k == k0 && k0 > 0;
            let jet = wall_lower && dir_i && walls.jet_iface(k0, j);
            let wm = if jet {
                // lower neighbour is the jet: fixed exit state
                walls.nozzle.expect("jet row").state
            } else if wall_lower && dir_i {
                // lower neighbour is the solid body: wall ghost about the base wall
                let fb = &grid.iface[j * (ni + 1) + k0];
                wall_ghost(wk, fb, walls.noslip_iface(k0, j))
            } else {
                w[wm_idx]
            };
            let (lam_l, lam_r) = if viscous_on { viscous::face_lambdas(grid, w, &walls, mu, mu_t, rough, dir_i, i, j) } else { (0.0, 0.0) };
            let (mut l, mut dd, mut u) = cell_blocks(wk, &wm, &w[wp_idx], fl, fr, grid.vol[c], dt[c], p.lines, src, p.roe, p.eps_fix, lam_l, lam_r, lm);
            if k == k0 {
                let t = if jet {
                    // fixed ghost: no dependence on the interior
                    ZERO
                } else if wall_lower {
                    // solid body below / behind the cell: wall with the face normal (slip: reflection, no-slip: velocity reversed)
                    if if dir_i { walls.noslip_iface(k0, j) } else { walls.noslip_jface(i, k0) } {
                        NOSLIP
                    } else {
                        reflection(fl.nx, fl.nr)
                    }
                } else {
                    ghost_t(if dir_i { bcs[0] } else { bcs[2] }, wk, fl, -1.0, !dir_i && walls.noslip_jface(i, 0))
                };
                let lt = mm(&l, &t);
                axpy(&mut dd, 1.0, &lt);
                l = ZERO;
            }
            if k == kn - 1 {
                let t = ghost_t(if dir_i { bcs[1] } else { bcs[3] }, wk, fr, 1.0, false);
                let ut = mm(&u, &t);
                axpy(&mut dd, 1.0, &ut);
                u = ZERO;
            }
            lo_r[i] = l;
            d_r[i] = dd;
            up_r[i] = u;
        }
    });
    fac
}

/// Segment start of the line through `(i, j)` in the given direction (first fluid cell; the line length if the row is solid).
#[inline]
fn seg_start(blk: Option<crate::solver::axisymmetric::grid::Block>, dir_i: bool, ni: usize, i: usize, j: usize) -> usize {
    match blk {
        Some(b) if dir_i => b.row_start(j).unwrap_or(ni),
        Some(b) => b.col_start(i),
        None => 0,
    }
}

/// `x <- (I - dt J_dir)^{-1} x` for every line of the given direction.
pub(crate) fn solve_lines(s: &Solver, fac: &Factor, dir_i: bool, x: &mut [Cons]) {
    let (ni, nj) = (s.grid.ni, s.grid.nj);
    let blk = s.block;
    if dir_i {
        x.par_chunks_mut(ni).enumerate().for_each(|(j, row)| {
            let k0 = seg_start(blk, true, ni, 0, j);
            let n = ni - k0;
            if n == 0 {
                return;
            }
            let r = j * ni + k0..(j + 1) * ni;
            let mut y = vec![ZERO; n];
            block_thomas(n, &fac.lo[r.clone()], &fac.d[r.clone()], &fac.up[r], &mut row[k0..], &mut y);
        });
    } else {
        let x_in: &[Cons] = x;
        let cols: Vec<Vec<Cons>> = (0..ni)
            .into_par_iter()
            .map(|i| {
                let k0 = seg_start(blk, false, ni, i, 0);
                let n = nj - k0;
                let idx = |k: usize| (k0 + k) * ni + i;
                let lo: Vec<M4> = (0..n).map(|k| fac.lo[idx(k)]).collect();
                let d: Vec<M4> = (0..n).map(|k| fac.d[idx(k)]).collect();
                let up: Vec<M4> = (0..n).map(|k| fac.up[idx(k)]).collect();
                let mut rhs: Vec<Cons> = (0..n).map(|k| x_in[idx(k)]).collect();
                let mut y = vec![ZERO; n];
                block_thomas(n, &lo, &d, &up, &mut rhs, &mut y);
                rhs
            })
            .collect();
        for (i, col) in cols.iter().enumerate() {
            let k0 = seg_start(blk, false, ni, i, 0);
            for (k, v) in col.iter().enumerate() {
                x[(k0 + k) * ni + i] = *v;
            }
        }
    }
}

/// `(I - dt J_dir) x` (matrix-vector product with the stored blocks).
fn apply_factor(s: &Solver, fac: &Factor, dir_i: bool, x: &[Cons]) -> Vec<Cons> {
    let (ni, nj) = (s.grid.ni, s.grid.nj);
    let blk = s.block;
    let mut out = vec![[0.0; 4]; ni * nj];
    out.par_chunks_mut(ni).enumerate().for_each(|(j, row)| {
        for i in 0..ni {
            if blk.is_some_and(|b| b.solid(i, j)) {
                continue;
            }
            let c = j * ni + i;
            let k0 = seg_start(blk, dir_i, ni, i, j);
            let (k, kn, stride) = if dir_i { (i, ni, 1) } else { (j, nj, ni) };
            let mut v = mv(&fac.d[c], &x[c]);
            if k > k0 {
                let a = mv(&fac.lo[c], &x[c - stride]);
                for q in 0..4 {
                    v[q] += a[q];
                }
            }
            if k + 1 < kn {
                let a = mv(&fac.up[c], &x[c + stride]);
                for q in 0..4 {
                    v[q] += a[q];
                }
            }
            row[i] = v;
        }
    });
    out
}

/// One implicit iteration; returns the density residual at its start. The factorised operator differs from `I - dt J_i - dt J_j` by `dt^2 J_i J_j`;
/// `ImplicitParams::sub_iters > 1` repeats the solve as a defect correction against the unfactored operator.
pub(crate) fn step(s: &mut Solver, p: &ImplicitParams) -> f64 {
    let cfl = (p.cfl0 * p.growth.powi(s.ramp_k.min(10_000) as i32)).min(p.cfl_max);
    s.ramp_k += 1;
    s.eval_residual(false);
    let rn = s.density_residual();
    let lm = LowMach::of(s, p);
    compute_dt(s, cfl, p.dt_mode, lm.as_ref());

    let (ni, nj) = (s.grid.ni, s.grid.nj);
    let blk = s.block;
    let fi = assemble(s, p, true, lm.as_ref());
    let fj = assemble(s, p, false, lm.as_ref());
    // preconditioning matrix of every fluid cell (identity in solid cells)
    let pm: Option<Vec<M4>> = lm.as_ref().map(|l| {
        let w = &s.w;
        (0..ni * nj)
            .into_par_iter()
            .map(|c| {
                let (i, j) = (c % ni, c / ni);
                if blk.is_some_and(|b| b.solid(i, j)) {
                    EYE
                } else {
                    l.p_matrix(&w[pidx(ni, i as isize, j as isize)])
                }
            })
            .collect()
    });

    let b: Vec<Cons> = s.res.iter().zip(s.dt.iter()).map(|(r, d)| [r[0] * d, r[1] * d, r[2] * d, r[3] * d]).collect();
    let af = |rhs: &[Cons]| -> Vec<Cons> {
        let mut x = rhs.to_vec();
        solve_lines(s, &fi, true, &mut x);
        if let Some(pm) = &pm {
            // (P - dt J_i) X = rhs, (P - dt J_j) dU = P X
            x.par_iter_mut().zip(pm.par_iter()).for_each(|(x, m)| *x = mv(m, x));
        }
        solve_lines(s, &fj, false, &mut x);
        x
    };
    let mut du = af(&b);
    for _ in 1..p.sub_iters.max(1) {
        let (ai, aj) = (apply_factor(s, &fi, true, &du), apply_factor(s, &fj, false, &du));
        let r: Vec<Cons> = (0..ni * nj)
            .into_par_iter()
            .map(|c| {
                let mut v = [0.0; 4];
                for q in 0..4 {
                    let pdu = pm.as_ref().map_or(du[c], |pm| mv(&pm[c], &du[c]));
                    v[q] = b[c][q] - (ai[c][q] + aj[c][q] - pdu[q]);
                }
                v
            })
            .collect();
        let corr = af(&r);
        du.par_iter_mut().zip(corr.par_iter()).for_each(|(d, c)| {
            for q in 0..4 {
                d[q] += c[q];
            }
        });
    }

    // ---- update with positivity damping ----
    s.u.par_chunks_mut(ni).enumerate().for_each(|(j, row)| {
        for i in 0..ni {
            if blk.is_some_and(|b| b.solid(i, j)) {
                continue;
            }
            let dq = du[j * ni + i];
            let mut alpha = 1.0;
            for _ in 0..8 {
                let q: Cons = [row[i][0] + alpha * dq[0], row[i][1] + alpha * dq[1], row[i][2] + alpha * dq[2], row[i][3] + alpha * dq[3]];
                let wq = cons_to_prim(&q);
                if wq[0] > 0.0 && wq[3] > 0.0 && q.iter().all(|v| v.is_finite()) {
                    row[i] = q;
                    break;
                }
                alpha *= 0.5;
            }
        }
    });
    rn
}

/// Local pseudo-time step into `s.dt`.
fn compute_dt(s: &mut Solver, cfl: f64, mode: DtMode, lm: Option<&LowMach>) {
    let ni = s.grid.ni;
    let blk = s.block;
    let viscous_on = s.viscous.is_some();
    let (grid, w, mu, mu_t) = (&s.grid, &s.w, &s.mu, &s.mu_t);
    s.dt.par_chunks_mut(ni).enumerate().for_each(|(j, row)| {
        for i in 0..ni {
            if blk.is_some_and(|b| b.solid(i, j)) {
                row[i] = 0.0;
                continue;
            }
            let wc = &w[pidx(ni, i as isize, j as isize)];
            let lam = |f: &Face| lm.map_or_else(|| spectral(wc, f.nx, f.nr), |l| spectral_pc(wc, f.nx, f.nr, l)) * f.len;
            let mut li = 0.5 * (lam(&grid.iface[j * (ni + 1) + i]) + lam(&grid.iface[j * (ni + 1) + i + 1]));
            let mut lj = 0.5 * (lam(&grid.jface[j * ni + i]) + lam(&grid.jface[(j + 1) * ni + i]));
            let a = grid.area[j * ni + i];
            if viscous_on {
                let c = j * ni + i;
                let (fl, fr) = (&grid.iface[j * (ni + 1) + i], &grid.iface[j * (ni + 1) + i + 1]);
                let (fb, ft) = (&grid.jface[j * ni + i], &grid.jface[(j + 1) * ni + i]);
                li += viscous::diffusion_rate(mu[c], mu_t[c], wc[0], 0.5 * (fl.len + fr.len), a);
                lj += viscous::diffusion_rate(mu[c], mu_t[c], wc[0], 0.5 * (fb.len + ft.len), a);
            }
            row[i] = match mode {
                DtMode::Sum => cfl * a / (li + lj),
                DtMode::MinDirection => cfl * a / (2.0 * li.min(lj)),
            };
        }
    });
}

#[cfg(test)]
mod tests;
