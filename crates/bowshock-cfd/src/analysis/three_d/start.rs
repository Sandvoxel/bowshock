//! What a run starts from other than the free stream: the axisymmetric wedge seed and the field of a neighbouring Mach number.

use super::Kind;
use crate::analysis::legacy_lift::lift_quality;
use crate::analysis::Quality;
use crate::engine::three_d::axisym_init::{axisym_to_sector, AxisymInit};
use crate::engine::three_d::case::Case3;
use crate::engine::three_d::run::PointResult3;
use crate::engine::three_d::warm::{rescale, Order, Rescale};
use crate::solver::three_d::gas::{cons_to_prim3, prim_to_cons3, Cons3};
use crate::solver::three_d::grid::{Grid3, PART_FLUID};

#[cfg(doc)]
use crate::analysis::Analysis;

/// The most iterations of a seed wedge: it only has to settle the base wake roughly, the finned run takes it from there.
pub(super) const SEED_MAX_ITERATIONS: usize = 3000;

/// Factor on [`bowshock_cfd::engine::three_d::case::Numerics3::drift_tol`] of a seeded run.
pub(super) const SEED_DRIFT_TOL_FACTOR: f64 = 0.5;

/// The axisymmetric solution a finned sector starts from: the wedge of its body, Mach number and tier (see [`Analysis::seed_axisymmetric`]).
pub(super) struct Seed {
    pub(super) grid: Grid3,
    pub(super) u: Vec<Cons3>,
    /// `[k, omega]` of every wedge cell (`None`: Euler).
    pub(super) turb: Option<Vec<[f64; 2]>>,
    pub(super) iterations: usize,
}

impl Seed {
    /// The seed of a finished wedge run: `None` unless it ended without failing (a run capped at [`SEED_MAX_ITERATIONS`] is a seed) and every fluid cell holds a finite
    /// state of positive density and pressure.
    pub(super) fn of(r: &PointResult3, grid: Grid3, u: Vec<Cons3>, turb: Option<Vec<[f64; 2]>>) -> Option<Seed> {
        let fine = field_is_sound(&grid.part, &u, turb.as_deref());
        (lift_quality(r) != Quality::Failed && fine).then_some(Seed { grid, u, turb, iterations: r.iterations })
    }

    /// This field carried to the fluid cells of `dst` ([`axisym_to_sector`]: the nearest meridian cell, the velocity rotated to the azimuth of the cell, which holds for any
    /// azimuth range of `dst`: the sector, and the half domain with its pitch plane at `theta = 0` and `pi`); the other cells keep the free stream of `case`.
    pub(super) fn on(&self, case: &Case3, dst: &Grid3) -> AxisymInit {
        let fs = prim_to_cons3(&case.freestream());
        let turb_fs = case.viscous.map_or([0.0; 2], |v| [crate::solver::sst::K_INF, crate::solver::sst::omega_inf(v.re_c)]);
        // an Euler seed has no `k`, `omega`: the transfer takes zeros and its `turb` is not used
        let none;
        let src_turb = match &self.turb {
            Some(t) => t.as_slice(),
            None => {
                none = vec![[0.0; 2]; self.u.len()];
                &none
            }
        };
        axisym_to_sector(&self.grid, &self.u, src_turb, dst, fs, turb_fs)
    }
}

/// Whether every fluid cell of `u` holds a finite state of positive density and pressure and `turb` (when given) is finite.
pub(super) fn field_is_sound(part: &[u8], u: &[Cons3], turb: Option<&[[f64; 2]]>) -> bool {
    let sound = |c: usize| {
        let w = cons_to_prim3(&u[c]);
        w.iter().all(|x| x.is_finite()) && w[0] > 0.0 && w[4] > 0.0
    };
    (0..u.len()).filter(|&c| part[c] == PART_FLUID).all(sound) && turb.is_none_or(|t| t.iter().all(|x| x.iter().all(|v| v.is_finite())))
}

/// How the sweep of [`Analysis::warm_start`] is run: the order of its points and how a field is carried between them; the `BOWSHOCK_WARM_*` variables override
/// the defaults for measurements only.
#[derive(Clone, Copy, Debug)]
pub(super) struct WarmTuning {
    pub(super) order: Order,
    pub(super) rescale: Rescale,
    /// Factor on [`bowshock_cfd::engine::three_d::case::Numerics3::drift_tol`] of a run started from a neighbour: it starts close to the answer, like a seeded run.
    pub(super) drift_factor: f64,
    /// A warm run goes on at the CFL the neighbour's run ended at (its `cfl_max` after the controller's answers) instead of restarting the ramp at `cfl0`.
    pub(super) keep_cfl: bool,
}

/// The runs of a warm sweep over `machs` on the sector (`incidence` false, `finned` for a body with fins) or the half domain: the indices of the points that start from one another,
/// ascending, each solved in one `run` call ([`bowshock_cfd::engine::three_d::warm::warm_runs`] with the sweep's settings).
#[doc(hidden)]
pub fn warm_runs(machs: &[f64], incidence: bool, finned: bool) -> Vec<Vec<usize>> {
    let kind = match (incidence, finned) {
        (true, _) => Kind::Half,
        (false, true) => Kind::Sector,
        (false, false) => Kind::Wedge,
    };
    crate::engine::three_d::warm::warm_runs(machs, &WarmTuning::of(kind).order)
}

impl WarmTuning {
    /// The settings for the domain `kind`: the sector's supersonic points start from their axisymmetric seed (no neighbour beats it), so only its subsonic points (up to Mach 0.9)
    /// use a neighbour; the half domain uses one from Mach 1.05 up (below, it settles slower from one than from the free stream); the finless wedge none.
    pub(super) fn of(kind: Kind) -> WarmTuning {
        let var = |name: &str| std::env::var(name).ok();
        let num = |name: &str, default: f64| var(name).and_then(|v| v.parse().ok()).unwrap_or(default);
        let base = match kind {
            Kind::Sector => Order { split: 0.9, sub_up: true, max_ratio: 2.0, min_mach: 0.0, max_mach: 0.9 },
            Kind::Half => Order { split: 0.9, sub_up: true, max_ratio: 2.0, min_mach: 1.05, max_mach: 10.0 },
            Kind::Wedge => Order::NONE,
        };
        WarmTuning {
            order: Order {
                split: num("BOWSHOCK_WARM_SPLIT", base.split),
                sub_up: var("BOWSHOCK_WARM_SUB").map_or(base.sub_up, |v| v != "down"),
                max_ratio: num("BOWSHOCK_WARM_RATIO", base.max_ratio),
                min_mach: num("BOWSHOCK_WARM_MINMACH", base.min_mach),
                max_mach: num("BOWSHOCK_WARM_MAXMACH", base.max_mach),
            },
            rescale: match var("BOWSHOCK_WARM_RESCALE").as_deref() {
                Some("none") => Rescale::None,
                Some("velocity") => Rescale::Velocity,
                _ => Rescale::Perturbation,
            },
            drift_factor: num("BOWSHOCK_WARM_DRIFT", SEED_DRIFT_TOL_FACTOR),
            keep_cfl: var("BOWSHOCK_WARM_RAMP").is_none_or(|v| v != "restart"),
        }
    }
}

/// The converged field of a point of a warm sweep, host side: what its neighbours of the sweep start from.
pub(super) struct Carried {
    pub(super) u: Vec<Cons3>,
    /// `[k, omega]` of every cell (`None`: Euler).
    pub(super) turb: Option<Vec<[f64; 2]>>,
    pub(super) mach: f64,
    pub(super) alpha: f64,
    /// The `cfl_max` its run ended with (the controller's answers included); only the GPU runner goes on at it.
    #[cfg(feature = "gpu")]
    pub(super) cfl: f64,
    /// The grid it is on: a field only starts a point on the same grid.
    pub(super) grid: crate::engine::three_d::cache::GridKey,
}

impl Carried {
    /// The field of a finished point (`None` unless it holds a sound state everywhere).
    pub(super) fn of(case: &Case3, grid: &Grid3, u: Vec<Cons3>, turb: Option<Vec<[f64; 2]>>, cfl: f64) -> Option<Carried> {
        #[cfg(not(feature = "gpu"))]
        let _ = cfl;
        field_is_sound(&grid.part, &u, turb.as_deref()).then(|| Carried {
            u,
            turb,
            mach: case.mach,
            alpha: case.alpha,
            #[cfg(feature = "gpu")]
            cfl,
            grid: crate::engine::three_d::cache::GridKey::of(&case.grid),
        })
    }

    /// Whether this field can start `case`: the same grid and incidence.
    pub(super) fn fits(&self, case: &Case3) -> bool {
        self.grid == crate::engine::three_d::cache::GridKey::of(&case.grid) && self.alpha == case.alpha
    }
}

/// What a run that does not start from the free stream starts from.
pub(super) enum Start<'a> {
    /// The axisymmetric wedge solution of the same Mach number.
    Seed(&'a Seed),
    /// The field of a neighbouring Mach number, carried to that of the case by `Rescale`.
    Neighbour {
        from: &'a Carried,
        rescale: Rescale,
        /// The CFL the run goes on at (`None`: the ramp restarts at `cfl0`).
        #[cfg(feature = "gpu")]
        cfl: Option<f64>,
    },
}

impl Start<'_> {
    /// The state and the `[k, omega]` (`None` for Euler) of every cell of `dst`, the grid `case` was built on.
    pub(super) fn on(&self, case: &Case3, dst: &Grid3) -> (Vec<Cons3>, Option<Vec<[f64; 2]>>) {
        match self {
            Start::Seed(seed) => {
                let m = seed.on(case, dst);
                (m.u, seed.turb.is_some().then_some(m.turb))
            }
            Start::Neighbour { from, rescale: mode, .. } => (rescale(&from.u, &dst.part, from.mach, case.mach, case.alpha, *mode), from.turb.clone()),
        }
    }
}
