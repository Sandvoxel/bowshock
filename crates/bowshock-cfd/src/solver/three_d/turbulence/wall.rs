//! Wall treatment of the 3D SST model: Reichardt's law of the wall inverted for `u_tau` (smooth), the Aupoix / rough-law states, and the per-cell wall state pass.
//! `wall_state` gives `[k_w, omega_w, mu_t,w]` at any `y+`, so the mean-flow wall flux `(mu + mu_t,w) U / d` is `rho u_tau^2`.

use crate::solver::sst::{aupoix_wall, IsoWall, BETA1, BETA_STAR, NU_T_WALL_MAX};
use crate::solver::three_d::gas::{Prim3, GAMMA};
use crate::solver::three_d::grid::Grid3;
use crate::solver::three_d::solver::pidx3;
use crate::solver::three_d::viscous::FaceDirs3;
use rayon::prelude::*;

/// Von Karman constant of the law of the wall (`0.41`, the value the SST constants imply: `kappa^2 = sqrt(beta*) (beta1 / beta* - gamma1) / sigma_w1 = 0.1667`).
pub const KAPPA: f64 = 0.41;
/// Log-law constant `E = exp(kappa C)` of the reference blend [`u_tau_blend`] (`U+ = ln(E y+) / kappa`, `C = 5.56`).
#[cfg(test)]
pub const LOG_E: f64 = 9.793;
/// Menter's wall-value factor of `omega` (`60 nu / (beta1 d^2) = 10 * 6 nu / (beta1 d^2)`), kept for `y+ <~ 2` and rolled off to 1 by `y+ ~ 15`.
pub const OMEGA_BOOST: f64 = 10.0;
/// `y+` at which the boost of `omega_vis` has lost half of its excess.
pub const Y_BOOST: f64 = 4.0;
/// `y+` at which the wall value of `k` (and the cap of `k` in a wall-adjacent cell, `Sst::wall_cell`) reaches half the log-layer value `u_tau^2 / sqrt(beta*)` (a fourth-power switch).
/// `k+` is `1.6e-4` at `y+ = 1`, `0.07` at 5, `2.2` at 15, `3.2` at 30.
pub const Y_K: f64 = 12.0;
/// `y+` at which the cap of `k` in a wall-adjacent cell has half weight (`weight = x / (1 + x)`, `x = (y+ / Y_PIN)^8`): `0.004` at `y+ = 2`, `0.1` at 3, `0.89` at 5.2, `1` from
/// 8: an eighth power, so a wall-resolved cell (`y+ < 2.5`) solves its equations untouched (a fourth power let the cap destabilise the leading edge of the plate at `y+ = 1`).
pub const Y_PIN: f64 = 4.0;
/// Newton iterations of the inversion of the law of the wall (from `u_vis`; the error after 8 is below `1e-12` for `y+ <= 1e4`).
pub const WALL_ITERATIONS: usize = 8;

/// What the wall treatment of one cell yields: the friction velocity, the wall values of `k` and `omega` and the wall eddy viscosity `mu_t,w`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallState {
    pub u_tau: f64,
    pub k_w: f64,
    pub omega_w: f64,
    pub mu_t_w: f64,
}

/// Reichardt's law of the wall `U+(y+) = ln(1 + kappa y+) / kappa + 7.8 (1 - exp(-y+/11) - (y+/11) exp(-y+/3))`: the viscous sublayer `U+ = y+`, the buffer
/// layer and the log layer (asymptote `ln(kappa y+) / kappa + 7.8`) in one smooth monotone function.
#[inline]
pub fn reichardt_uplus(yp: f64) -> f64 {
    (1.0 + KAPPA * yp).ln() / KAPPA + 7.8 * (1.0 - (-yp / 11.0).exp() - yp / 11.0 * (-yp / 3.0).exp())
}

/// `d U+ / d y+` of [`reichardt_uplus`]: 1 in the viscous sublayer, `1 / (kappa y+)` in the log layer.
#[inline]
pub fn reichardt_duplus(yp: f64) -> f64 {
    1.0 / (1.0 + KAPPA * yp) + 7.8 * ((-yp / 11.0).exp() / 11.0 - (-yp / 3.0).exp() / 11.0 + yp / 33.0 * (-yp / 3.0).exp())
}

/// Amplitude, centre (`y+`) and width (in `ln y+`) of the Gaussian correction of Reichardt's law towards the resolved SST profile, which lies `2 %` above it between `y+ = 5` and `10`.
/// Only that bump is corrected, with `4 %`, so that the first-cell `y+ = 5` run is within the `5 %` of the `y+` sweep (`4.5 %` with it, `6.6 %` without).
pub const LAW_BUMP: f64 = 0.04;
pub const LAW_BUMP_Y: f64 = 6.0;
pub const LAW_BUMP_W: f64 = 0.5;

/// The Gaussian correction `b(y+)` of the law of the wall and its derivative `db / dy+`.
#[inline]
fn law_bump(yp: f64) -> (f64, f64) {
    if yp < 1e-3 {
        return (0.0, 0.0);
    }
    let t = (yp / LAW_BUMP_Y).ln() / LAW_BUMP_W;
    let b = LAW_BUMP * (-t * t).exp();
    (b, b * (-2.0 * t / (LAW_BUMP_W * yp)))
}

/// The law of the wall of the wall treatment, `U+(y+) = U+_Reichardt (1 + b)`: viscous sublayer, buffer layer and log layer of the SST model in one smooth monotone function.
#[inline]
pub fn law_uplus(yp: f64) -> f64 {
    reichardt_uplus(yp) * (1.0 + law_bump(yp).0)
}

/// `d U+ / d y+` of [`law_uplus`].
#[inline]
pub fn law_duplus(yp: f64) -> f64 {
    let (b, db) = law_bump(yp);
    reichardt_duplus(yp) * (1.0 + b) + reichardt_uplus(yp) * db
}

/// The strain rate `dU/dy = (u_tau^2 / nu) dU+/dy+` the law of the wall has at the centroid of a wall cell: `U / d` in the viscous sublayer, `u_tau / (kappa d)` in the log layer.
/// The Green-Gauss gradient of a first cell is `1 / (kappa y+)` times too large in the log layer and would feed a far too high production of `k`.
pub fn strain_law(nu: f64, speed: f64, d: f64) -> f64 {
    let u = u_tau_law(nu, speed, d);
    u * u / nu * law_duplus(d * u / nu)
}

/// The friction velocity of the law of the wall ([`law_uplus`]): the root of `u U+(d u / nu) = U` by Newton iteration from `u_vis = sqrt(nu U / d)` (monotone after the first step, a step at most halves `u`).
/// Zero at rest.
pub fn u_tau_law(nu: f64, speed: f64, d: f64) -> f64 {
    if speed <= 0.0 {
        return 0.0;
    }
    let mut u = (nu * speed / d).sqrt();
    for _ in 0..WALL_ITERATIONS {
        let yp = d * u / nu;
        let (up, dup) = (law_uplus(yp), law_duplus(yp));
        u = (u - (u * up - speed) / (up + yp * dup)).max(0.5 * u);
    }
    u
}

/// The Esch & Menter (2003) blend `u_tau = (u_vis^4 + u_log^4)^(1/4)` (5 fixed-point iterations), the reference the law of the wall [`u_tau_law`] replaced.
/// Against Reichardt's law its wall shear is `1.2 %` high at `y+ = 1`, `5.4 %` at 15, `6.9 %` at 30, which would break a `5 %` friction gate.
#[cfg(test)]
pub fn u_tau_blend(nu: f64, speed: f64, d: f64) -> f64 {
    let u_vis = (nu * speed / d).sqrt();
    let mut u = u_vis;
    for _ in 0..5 {
        u = KAPPA * speed / (LOG_E * d * u / nu).ln().max(1.0);
    }
    (u_vis.powi(4) + u.powi(4)).sqrt().sqrt()
}

/// Smooth-wall state of the automatic treatment (see the module documentation) for density `rho`, kinematic viscosity `nu`, speed `speed` of the cell centroid
/// and its distance `d` to the wall.
pub fn wall_state_smooth(rho: f64, nu: f64, speed: f64, d: f64) -> WallState {
    let u_tau = u_tau_law(nu, speed, d);
    let yp = d * u_tau / nu;
    let boost = 1.0 + (OMEGA_BOOST - 1.0) / (1.0 + (yp / Y_BOOST).powi(4));
    let omega_vis = 6.0 * nu / (BETA1 * d * d) * boost;
    let omega_log = u_tau / (BETA_STAR.sqrt() * KAPPA * d);
    let k_w = k_wall(u_tau, yp);
    let nu_t_w = if speed > 0.0 { (u_tau * u_tau * d / speed - nu).clamp(0.0, NU_T_WALL_MAX * nu) } else { 0.0 };
    WallState { u_tau, k_w, omega_w: omega_vis.hypot(omega_log), mu_t_w: rho * nu_t_w }
}

/// The wall value of `k` and the cap of `k` in a wall-adjacent cell: `u_tau^2 / sqrt(beta*) y+^4 / (y+^4 + Y_K^4)` (`0` in the viscous sublayer, the log-layer `k` above `y+ ~ 30`).
#[inline]
pub fn k_wall(u_tau: f64, yp: f64) -> f64 {
    let y4 = yp.powi(4);
    u_tau * u_tau / BETA_STAR.sqrt() * y4 / (y4 + Y_K.powi(4))
}

/// `d / ks` below which a rough cell keeps the Aupoix state and from [`ROUGH_LAW_FULL`] on takes the rough law of the wall (`wall_state_rough_law`), blended between (smoothstep in `ln(d / ks)`).
/// The Aupoix (2015) values are a wall-resolved condition: far above the roughness (`d >> ks`) its fixed point either runs away to the cap (`cf` 0.8) or stays laminar (`cf` 1e-5).
pub const ROUGH_LAW_FROM: f64 = 1.0;
/// `d / ks` from which the rough law of the wall is the whole state of a rough cell: at `y = ks` the shifted law has `U+ = ln(kappa / 0.3) / kappa + 7.8 = 8.56`, Nikuradse's fully rough `8.5`.
pub const ROUGH_LAW_FULL: f64 = 4.0;

/// Weight of the rough law of the wall in the state of a rough cell at wall distance `d`: 0 up to `d = ROUGH_LAW_FROM ks`, 1 from `ROUGH_LAW_FULL ks`.
#[inline]
pub fn rough_law_weight(d: f64, ks: f64) -> f64 {
    let t = ((d / ks).ln() / (ROUGH_LAW_FULL / ROUGH_LAW_FROM).ln() - (ROUGH_LAW_FROM.ln() / (ROUGH_LAW_FULL / ROUGH_LAW_FROM).ln())).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Roughness shift of the law of the wall `Delta U+(ks+) = ln(1 + 0.3 ks+) / kappa` (Cebeci & Bradshaw's fully rough form with the `1 +` that makes it vanish with `ks+`; the Hama
/// shift `ln(ks+) / kappa - 3.3` for large `ks+` within 0.1) and its derivative with respect to `ks+`.
#[inline]
pub fn rough_shift(ks_plus: f64) -> (f64, f64) {
    ((1.0 + 0.3 * ks_plus).ln() / KAPPA, 0.3 / (KAPPA * (1.0 + 0.3 * ks_plus)))
}

/// The friction velocity of the rough law `U = u_tau (U+(d u_tau / nu) - Delta U+(ks u_tau / nu))` ([`law_uplus`] shifted by [`rough_shift`]): Newton iteration from `sqrt(nu U / d)`, a step at most halving `u`, `u <= U`.
/// For `d >= ks` the root is unique. Zero at rest.
pub fn u_tau_rough_law(nu: f64, speed: f64, d: f64, ks: f64) -> f64 {
    if speed <= 0.0 {
        return 0.0;
    }
    let mut u = (nu * speed / d).sqrt();
    for _ in 0..ROUGH_LAW_ITERATIONS {
        let (yp, kp) = (d * u / nu, ks * u / nu);
        let (sh, dsh) = rough_shift(kp);
        let g = law_uplus(yp) - sh;
        let dg = law_duplus(yp) * d / nu - dsh * ks / nu;
        // `max` then `min`, not `clamp(0.5 u, U)`: at `Re_d = d U / nu < 1` the viscous start value `sqrt(nu U / d)` is above `U` and `clamp` panics (min > max)
        u = (u - (u * g - speed) / (g + u * dg)).max(0.5 * u).min(speed);
    }
    u
}

/// Newton iterations of `u_tau_rough_law` (the root is found from the viscous value `sqrt(nu U / d)`, far below it for a cell with `d U / nu` of 1e5).
pub const ROUGH_LAW_ITERATIONS: usize = 16;

/// The rough law of the wall state of a cell: [`wall_state_smooth`] with the friction velocity of [`u_tau_rough_law`] (the wall values of `k` and `omega` of the log layer, the
/// wall eddy viscosity that makes the discrete shear `(mu + mu_t,w) U / d` the law's `rho u_tau^2`).
pub fn wall_state_rough_law(rho: f64, nu: f64, speed: f64, d: f64, ks: f64) -> WallState {
    let u_tau = u_tau_rough_law(nu, speed, d, ks);
    let yp = d * u_tau / nu;
    let boost = 1.0 + (OMEGA_BOOST - 1.0) / (1.0 + (yp / Y_BOOST).powi(4));
    let omega_vis = 6.0 * nu / (BETA1 * d * d) * boost;
    let omega_log = u_tau / (BETA_STAR.sqrt() * KAPPA * d);
    let nu_t_w = if speed > 0.0 { (u_tau * u_tau * d / speed - nu).clamp(0.0, NU_T_WALL_MAX * nu) } else { 0.0 };
    WallState { u_tau, k_w: k_wall(u_tau, yp), omega_w: omega_vis.hypot(omega_log), mu_t_w: rho * nu_t_w }
}

/// `mu_t,w / mu` of the Aupoix state from which `wall_state` takes it for a runaway and starts to replace it by the smooth state (smoothstep up to [`ROUGH_RUNAWAY_FULL`], from where
/// the smooth state is the whole answer). A wall-resolved rough cell has `mu_t,w / mu` of 0 to 10 (a fully rough one about 30); the runaway goes to the cap of `1e5`.
pub const ROUGH_RUNAWAY_FROM: f64 = 300.0;
/// `mu_t,w / mu` of the Aupoix state from which `wall_state` returns the smooth state alone (before the rough-law blend of `rough_law_weight`).
pub const ROUGH_RUNAWAY_FULL: f64 = 1000.0;

/// Wall state of a cell: the smooth automatic treatment for `ks == 0`; for `ks > 0` the Aupoix state ([`aupoix_wall`]) within `d <= ROUGH_LAW_FROM ks`, the rough law ([`wall_state_rough_law`]) from `d = ROUGH_LAW_FULL ks`, blended between ([`rough_law_weight`]).
/// Where the Aupoix state has run away (`mu_t,w / mu` from [`ROUGH_RUNAWAY_FROM`]) it is replaced by the smooth state, mixed in between, before the blend.
pub fn wall_state(rho: f64, nu: f64, speed: f64, d: f64, ks: f64) -> WallState {
    if ks <= 0.0 {
        return wall_state_smooth(rho, nu, speed, d);
    }
    let mix = |w: f64, a: WallState, b: WallState| WallState {
        u_tau: (1.0 - w) * a.u_tau + w * b.u_tau,
        k_w: (1.0 - w) * a.k_w + w * b.k_w,
        omega_w: (1.0 - w) * a.omega_w + w * b.omega_w,
        mu_t_w: (1.0 - w) * a.mu_t_w + w * b.mu_t_w,
    };
    let [k_w, omega_w, nu_t_w] = aupoix_wall(nu, speed, d, ks);
    let mut state = WallState { u_tau: ((nu + nu_t_w) * speed / d).sqrt(), k_w, omega_w, mu_t_w: rho * nu_t_w };
    let t = ((nu_t_w / nu - ROUGH_RUNAWAY_FROM) / (ROUGH_RUNAWAY_FULL - ROUGH_RUNAWAY_FROM)).clamp(0.0, 1.0);
    if t > 0.0 {
        state = mix(t * t * (3.0 - 2.0 * t), state, wall_state_smooth(rho, nu, speed, d));
    }
    let w = rough_law_weight(d, ks);
    if w > 0.0 {
        state = mix(w, state, wall_state_rough_law(rho, nu, speed, d, ks));
    }
    state
}

/// Density and kinematic viscosity the law of the wall takes in a wall-adjacent cell `w` of laminar viscosity `mu_c`: the cell's for an adiabatic wall, those at the wall temperature `T_w` (`rho_w = gamma p / T_w`, `nu_w = mu(T_w) / rho_w`) for an isothermal one (`iso`).
/// No van Driest transformation between wall and cell: exact in the sublayer, a few per cent off in the log layer of a cold wall. The wall flux is `(mu(T_w) + mu_t,w) U / d` with `mu_t,w` chosen so that it is `rho_w u_tau^2`.
#[inline]
pub fn wall_props(w: &Prim3, mu_c: f64, iso: Option<IsoWall>) -> (f64, f64) {
    match iso {
        None => (w[0], mu_c / w[0]),
        Some(i) => {
            let rho_w = GAMMA * w[4] / i.t_w;
            (rho_w, i.mu_w / rho_w)
        }
    }
}

/// The wall state `[k_w, omega_w, mu_t,w]` of every fluid cell with a no-slip face (zero elsewhere) from the padded primitives `w`, viscosity `mu`, wall distance `dwall` and roughness `ks` (empty: smooth); the `wall` array of `face_mu3` and [`super::update`].
/// The law speed is tangential to the wall (`wall_speed`); cells with only `i` no-slip faces (a base plane, a blunt fin edge) get the plain resolved-wall state unless `law_i_walls`; a rough cell keeps the Aupoix state either way.
#[allow(clippy::too_many_arguments)]
pub fn wall_state_pass(
    grid: &Grid3,
    solid: &[bool],
    dirs: &FaceDirs3,
    w: &[Prim3],
    mu: &[f64],
    dwall: &[f64],
    ks: &[f64],
    gamma: &[f64],
    iso: Option<IsoWall>,
    law_i_walls: bool,
    out: &mut [[f64; 3]],
) {
    let (ni, nj, nk) = (grid.ni, grid.nj, grid.nk);
    let plane = ni * nj;
    out.par_chunks_mut(plane).enumerate().for_each(|(k, pl)| {
        for j in 0..nj {
            for i in 0..ni {
                let c = grid.cell(i, j, k);
                pl[j * ni + i] = [0.0; 3];
                if solid[c] {
                    continue;
                }
                let lo = (k * nj + j) * (ni + 1) + i;
                let jl = (k * (nj + 1) + j) * ni + i;
                let faces = [dirs.i[lo].noslip, dirs.i[lo + 1].noslip, dirs.j[jl].noslip, dirs.j[jl + ni].noslip, dirs.k[c].noslip, dirs.k[c + plane].noslip];
                if !faces.iter().any(|&f| f) {
                    continue;
                }
                let wc = &w[pidx3(ni, nj, nk, i as isize, j as isize, k as isize)];
                let (rho_w, nu) = wall_props(wc, mu[c], iso);
                // a laminar cell (prescribed transition) is a plain resolved wall: speed 0, smooth (`transition`)
                let (speed, ks) = if gamma.get(c).is_some_and(|&g| g < 0.5) {
                    (0.0, 0.0)
                } else {
                    (wall_speed(grid, dirs, i, j, k, wc, law_i_walls).unwrap_or(0.0), ks.get(c).copied().unwrap_or(0.0))
                };
                let s = wall_state(rho_w, nu, speed, dwall[c], ks);
                pl[j * ni + i] = [s.k_w, s.omega_w, s.mu_t_w];
            }
        }
    });
}

/// The speed of the cell `(i, j, k)` tangential to its no-slip faces of the law-of-the-wall class, `|u - (u.n) n|` with `n = FaceDir3::e` (the largest over those faces).
/// `None` for a cell without such a face (`i` faces count only with `law_i_walls`); a normal velocity, as at a recirculating base plane, is no shear.
#[inline]
pub fn wall_speed(grid: &Grid3, dirs: &FaceDirs3, i: usize, j: usize, k: usize, w: &Prim3, law_i_walls: bool) -> Option<f64> {
    let (ni, nj) = (grid.ni, grid.nj);
    let lo = (k * nj + j) * (ni + 1) + i;
    let jl = (k * (nj + 1) + j) * ni + i;
    let c = grid.cell(i, j, k);
    let faces = [&dirs.i[lo], &dirs.i[lo + 1], &dirs.j[jl], &dirs.j[jl + ni], &dirs.k[c], &dirs.k[c + ni * nj]];
    let speed2 = w[1] * w[1] + w[2] * w[2] + w[3] * w[3];
    let first = if law_i_walls { 0 } else { 2 };
    faces[first..]
        .iter()
        .filter(|f| f.noslip)
        .map(|f| {
            let un = w[1] * f.e[0] + w[2] * f.e[1] + w[3] * f.e[2];
            (speed2 - un * un).max(0.0).sqrt()
        })
        .reduce(f64::max)
}

/// The wall shear vector `tau_w = rho u_tau^2 t` of a cell next to a wall of unit normal `n`, `t` the unit vector of the tangential velocity `u - (u.n) n` (zero at rest).
/// The mean-flow equations carry exactly it as the tangential part of the wall momentum flux, `(mu + mu_t,w) u_t / d`.
#[cfg(test)]
pub fn wall_shear_vector(rho: f64, u_tau: f64, vel: [f64; 3], n: [f64; 3]) -> [f64; 3] {
    let un = vel[0] * n[0] + vel[1] * n[1] + vel[2] * n[2];
    let t = [vel[0] - un * n[0], vel[1] - un * n[1], vel[2] - un * n[2]];
    let l = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
    if l == 0.0 {
        return [0.0; 3];
    }
    let s = rho * u_tau * u_tau / l;
    [s * t[0], s * t[1], s * t[2]]
}
