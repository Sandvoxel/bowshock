use super::*;
use crate::solver::sst::{Turbulence, Viscous};
use crate::solver::three_d::flux::tests::{random_rotation, rot, Rng};
use crate::solver::three_d::grid::SolidBox;
use crate::solver::three_d::viscous::tests::{box_grid, padded, set_solids, solid_mask};
use crate::solver::three_d::viscous::{cell_pass, face_dirs, face_pass, face_sides3, wall_tractions, SymSides};
use crate::solver::three_d::walldist::{wall_distance3, wall_faces};

const SST_RE: f64 = 2.0e3;

fn visc(re_c: f64) -> Viscous {
    Viscous { re_c, sutherland: 0.368, turbulence: Turbulence::Sst, wall_i_start: 0, roughness: 0.0 }
}

/// Mean flow and turbulence inputs of a test case, with everything the update needs computed by the 3D kernels (`viscous::cell_pass`, `walldist`,
/// `wall_state_pass`); the mass flux of a face is the central `(rho u.n)` of its two sides (zero through a wall, whose ghost velocity is reversed).
struct Case {
    grid: Grid3,
    solid: Vec<bool>,
    w: Vec<Prim3>,
    dirs: FaceDirs3,
    bc: ScalarSides,
    mu: Vec<f64>,
    mu_t: Vec<f64>,
    grad: Vec<Grad3>,
    wall: Vec<[f64; 3]>,
    dwall: Vec<f64>,
    f: [Vec<Cons3>; 3],
    dt: Vec<f64>,
    turb: Vec<[f64; 2]>,
}

impl Case {
    #[allow(clippy::too_many_arguments)]
    fn new(grid: Grid3, cells: &[Prim3], sym: SymSides, bc: ScalarSides, ks: &[f64], dt: f64, turb: Vec<[f64; 2]>, re_c: f64) -> Case {
        let solid = solid_mask(&grid);
        let w = padded(&grid, &solid, cells);
        Case::from_w(grid, w, sym, bc, ks, dt, turb, None, re_c)
    }

    /// The case of a padded primitive array `w` with the ghosts the caller chose; `mu_t` the eddy viscosity (`None`: that of the model from the scalars).
    #[allow(clippy::too_many_arguments)]
    fn from_w(grid: Grid3, w: Vec<Prim3>, sym: SymSides, bc: ScalarSides, ks: &[f64], dt: f64, turb: Vec<[f64; 2]>, mu_t: Option<Vec<f64>>, re_c: f64) -> Case {
        let solid = solid_mask(&grid);
        let dirs = face_dirs(&grid, &solid, &sym);
        let nc = solid.len();
        let (mut grad, mut mu) = (vec![[0.0; 12]; nc], vec![0.0; nc]);
        cell_pass(&visc(re_c), &grid, &solid, &w, None, &mut grad, &mut mu);
        let dwall = wall_distance3(&grid, &solid, &wall_faces(&grid, &solid));
        let mut wall = vec![[0.0; 3]; nc];
        wall_state_pass(&grid, &solid, &dirs, &w, &mu, &dwall, ks, &[], None, false, &mut wall);
        let f = [0, 1, 2].map(|dir| {
            let [n0, n1, n2] = face_shape(&grid, dir);
            let mut v = vec![[0.0; 5]; n0 * n1 * n2];
            map_faces(&grid, dir, &mut v, |i, j, k, q| match face_sides3(&grid, &solid, &w, None, dir, i, j, k) {
                Some(s) => {
                    let n = face_of(&grid, dir, i, j, k).1.n;
                    let mf = |w: &Prim3| w[0] * (w[1] * n[0] + w[2] * n[1] + w[3] * n[2]);
                    // a far-field ghost carries the flux of its cell (a symmetry ghost is the reflected state, a wall ghost the reversed velocity)
                    let st = |sd: &crate::solver::three_d::viscous::Side3| {
                        if sd.ghost && !s.noslip && !dirs.family(dir)[q].sym {
                            w[pidx3(
                                grid.ni,
                                grid.nj,
                                grid.nk,
                                (sd.cell % grid.ni) as isize,
                                ((sd.cell / grid.ni) % grid.nj) as isize,
                                (sd.cell / (grid.ni * grid.nj)) as isize,
                            )]
                        } else {
                            sd.w
                        }
                    };
                    [0.5 * (mf(&st(&s.l)) + mf(&st(&s.r))), 0.0, 0.0, 0.0, 0.0]
                }
                None => [0.0; 5],
            });
            v
        });
        let model = Sst::new(re_c);
        let mu_t = mu_t.unwrap_or_else(|| {
            (0..nc)
                .map(|c| {
                    if solid[c] {
                        return 0.0;
                    }
                    let rho =
                        w[pidx3(grid.ni, grid.nj, grid.nk, (c % grid.ni) as isize, ((c / grid.ni) % grid.nj) as isize, (c / (grid.ni * grid.nj)) as isize)][0];
                    model.eddy_viscosity(&CellIn {
                        rho,
                        nu: mu[c] / rho,
                        d: dwall[c],
                        phi: turb[c],
                        grad: [[0.0; 3]; 2],
                        s2: strain2(&grad[c]),
                        mu_t: 0.0,
                        a2: 1.0,
                    })
                })
                .collect()
        });
        let dt = vec![dt; nc];
        Case { grid, solid, w, dirs, bc, mu, mu_t, grad, wall, dwall, f, dt, turb }
    }

    fn input(&self) -> TurbIn<'_, 2> {
        TurbIn {
            grid: &self.grid,
            solid: &self.solid,
            w: &self.w,
            dirs: &self.dirs,
            bc: &self.bc,
            mu: &self.mu,
            mu_t: &self.mu_t,
            grad: &self.grad,
            wall: &self.wall,
            iso: None,
            ks: &[],
            gamma: &[],
            law_strain: false,
            law_i_walls: false,
            dwall: &self.dwall,
            fi: &self.f[0],
            fj: &self.f[1],
            fk: &self.f[2],
            dt: &self.dt,
            turb: &self.turb,
        }
    }
}

mod parity;
mod scalars;
mod update;
mod wall;
