// The 3D explicit solver in array ops, `include!`d after the axisymmetric `body.rs`; mirrors `solver/three_d/{solver,flux,bc}` expression by expression on `[ni, nj, nk]` arrays
// (`i` fastest) and a padded primitive record `[ni + 4, nj + 4, nk + 4]` (`pidx3`). `Scheme3::Implicit` is in `implicit.rs`.

use crate::solver::three_d::flux::face_rot;
use crate::solver::three_d::gas::{prim_to_cons3, Cons3};
use crate::solver::three_d::grid::{Face3, Grid3};
use crate::solver::three_d::solver::{Config3, Scheme3, Solver3};

/// Five fields: primitive `[rho, u, v, w, p]`, conservative `[rho, rho u, rho v, rho w, E]` or a flux (a record of arrays like [`Rec`]).
pub type Rec3 = [A; 5];
/// Three components of a vector field (a face normal).
pub type Vec3 = [A; 3];
/// The loop state: conserved record, density residual (1 element), CFL of the next iteration (1; implicit ramp), SST `k`, `omega`, `mu_t` (cell arrays or one-element placeholders)
/// and the force monitor `[Fx, Fz, Mz]` of the state the step started from (3 elements, zero without monitor: [`LazySolver3::set_force_monitor`]).
pub type State3 = [A; 11];

fn rec3(f: impl FnMut(usize) -> A) -> Rec3 {
    std::array::from_fn(f)
}

fn unpack3(s: &State3) -> Rec3 {
    rec3(|k| s[k].clone())
}

fn pack3(u: Rec3, rn: A, cfl: A, turb: [A; 3], mon: A) -> State3 {
    let [u0, u1, u2, u3, u4] = u;
    let [k, om, mt] = turb;
    [u0, u1, u2, u3, u4, rn, cfl, k, om, mt, mon]
}

/// The turbulence part passed on unchanged (a placeholder is a fresh expression so the loop state does not alias).
fn turb_pass(s: &State3) -> [A; 3] {
    [&s[7] * c(1.0), &s[8] * c(1.0), &s[9] * c(1.0)]
}

/// The loop state of host data: the conserved state `u` (cell-major, `Grid3::cell` order), a zero residual and the CFL `cfl`.
fn upload_state3(ctx: &Context, u: &[Cons3], shape: [usize; 3], cfl: f64) -> Result<State3> {
    let comp = |k: usize| up(ctx, &u.iter().map(|q| q[k]).collect::<Vec<_>>(), shape);
    let zero = || up(ctx, &[0.0], 1);
    Ok([comp(0)?, comp(1)?, comp(2)?, comp(3)?, comp(4)?, zero()?, up(ctx, &[cfl], 1)?, zero()?, zero()?, zero()?, up(ctx, &[0.0, 0.0, 0.0], 3)?])
}

fn download_state3(s: &State3) -> Result<Vec<Cons3>> {
    let v: Vec<Vec<f64>> = (0..5).map(|k| to_f64(&s[k])).collect::<Result<_>>()?;
    Ok((0..v[0].len()).map(|q| [v[0][q], v[1][q], v[2][q], v[3][q], v[4][q]]).collect())
}

/// `select(cond, a, b)` of two records.
fn select3(cond: &Array<bool>, a: &Rec3, b: &Rec3) -> Rec3 {
    rec3(|k| select(cond, &a[k], &b[k]))
}
