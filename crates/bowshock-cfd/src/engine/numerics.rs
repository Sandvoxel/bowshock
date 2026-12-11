//! Solver settings of a run: scheme, limiter, iteration limits and stop-rule tolerances.

use crate::engine::meshing::Wake;
use crate::solver::axisymmetric::solver::{Bc, Scheme};
use crate::solver::implicit_params::{DtMode, ImplicitParams};
use crate::solver::limiter::Limiter;

/// Sampling interval \[iterations\] of the monitor history.
pub const MONITOR_EVERY: usize = 50;
/// Window \[iterations\] of the relative drag rule ([`Numerics::drag_rel_tol`]); a multiple of [`MONITOR_EVERY`].
pub const DRAG_REL_WINDOW: usize = 500;
/// Mach number below which [`Numerics::auto`] uses the subsonic settings.
pub const REGIME_SPLIT_MACH: f64 = 0.85;

/// Pseudo-time parameters of the wall-resolved RANS runs of the facade: summed-direction time step, high CFL limit (the weaker-direction step of
/// [`ImplicitParams::VISCOUS`] diverged on the wall-resolved ogive-cylinder grid at Mach 0.5).
const RANS_IMPLICIT: ImplicitParams = ImplicitParams { dt_mode: DtMode::Sum, cfl_max: 50.0, sub_iters: 3, ..ImplicitParams::DEFAULT };

/// Mach number from which a wall-resolved run uses [`RANS_IMPLICIT_SUPERSONIC`].
const SUPERSONIC_MACH: f64 = 1.0;

/// [`RANS_IMPLICIT`] with `cfl_max` 20 for supersonic runs: at 50 the implicit iteration diverges in the supersonic wake behind the base (short-wave oscillation
/// next to the axis during the first-order phase, GPU Medium: polar, TP-2005 and Arcas bodies at Mach 1.5-3); at 20 all reach a stationary drag.
const RANS_IMPLICIT_SUPERSONIC: ImplicitParams = ImplicitParams { cfl_max: 20.0, ..RANS_IMPLICIT };

/// [`RANS_IMPLICIT`] with the low-Mach preconditioning ([`ImplicitParams::low_mach_precond`]) below [`SUPERSONIC_MACH`]: on the example drag table 34 050 -> 20 950
/// iterations (Mach 0.10 alone 14 100 -> 1 200); from Mach 1 it changes nothing and costs 4.5 % per step, so it is off there.
const RANS_IMPLICIT_LOW_MACH: ImplicitParams = ImplicitParams { low_mach_precond: true, ..RANS_IMPLICIT };

/// Numerical settings of one run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numerics {
    pub cfl: f64,
    pub limiter: Limiter,
    pub low_mach: bool,
    pub scheme: Scheme,
    /// First-order start-up iterations.
    pub first_order_iters: usize,
    pub max_iter: usize,
    /// Stop rules other than a non-finite residual do not fire before this many iterations.
    pub min_iter: usize,
    /// Stop at this many orders of density-residual drop below the reference.
    pub drop_orders: f64,
    /// Boundary condition of the outflow plane.
    pub outflow: Bc,
    /// Length of the statistics window of the monitor \[iterations\].
    pub monitor_window: usize,
    /// Monitor range below which a run counts as stationary; `None`: no "stationary" stop rule.
    pub monitor_tol: Option<f64>,
    /// Averaging window \[iterations\] of the mean-stationary stop rule (`None`: no such rule; only [`Numerics::viscous`] sets it): stops a viscous run whose drag
    /// settles into a bounded limit cycle at the cycle's stationary mean; it should span at least one period.
    pub mean_window: Option<usize>,
    /// Relative stationary rule on the monitor: stop once `(max - min) / |mean|` of the last [`DRAG_REL_WINDOW`] iterations is below
    /// this (after a residual drop of 2 orders). Only meaningful for a viscous case, whose monitor is the total CD; `None` by default.
    pub drag_rel_tol: Option<f64>,
}

impl Numerics {
    /// Line-implicit scheme, van Albada limiter, low-Mach correction (subsonic regime).
    pub fn subsonic(level: u32, wake: Wake) -> Numerics {
        Numerics {
            cfl: 0.5,
            limiter: Limiter::VanAlbada,
            low_mach: true,
            scheme: Scheme::Implicit(ImplicitParams::DEFAULT),
            first_order_iters: 100,
            max_iter: 10_000 << level,
            min_iter: 0,
            drop_orders: 6.0,
            outflow: Bc::Characteristic,
            monitor_window: 2000,
            monitor_tol: match wake {
                Wake::Base => Some(1e-3),
                Wake::Sting => None,
            },
            mean_window: None,
            drag_rel_tol: None,
        }
    }

    /// Explicit SSP-RK3, minmod limiter (transonic regime).
    pub fn transonic() -> Numerics {
        Numerics {
            cfl: 0.5,
            limiter: Limiter::Minmod,
            low_mach: false,
            scheme: Scheme::Explicit,
            first_order_iters: 300,
            max_iter: 60_000,
            min_iter: 0,
            drop_orders: 6.0,
            outflow: Bc::Characteristic,
            monitor_window: 2000,
            monitor_tol: Some(2e-4),
            mean_window: None,
            drag_rel_tol: None,
        }
    }

    /// Subsonic settings below [`REGIME_SPLIT_MACH`], transonic settings otherwise; the stationary tolerance follows the wake.
    pub fn auto(mach: f64, level: u32, wake: Wake) -> Numerics {
        let mut n = if mach < REGIME_SPLIT_MACH { Numerics::subsonic(level, wake) } else { Numerics::transonic() };
        n.monitor_tol = Some(match wake {
            Wake::Base => 1e-3,
            Wake::Sting => 2e-4,
        });
        n
    }

    /// Wall-resolved RANS (viscous terms and k-omega SST): line-implicit, van Albada with the low-Mach correction below [`REGIME_SPLIT_MACH`], minmod above; tolerance 1e-4
    /// on the total CD plus the mean-stationary rule (6000-iteration window); low-Mach preconditioned below Mach 1 ([`RANS_IMPLICIT_LOW_MACH`]), CFL limit 20 from Mach 1, 50 below.
    pub fn viscous(mach: f64, level: u32) -> Numerics {
        let subsonic = mach < REGIME_SPLIT_MACH;
        Numerics {
            cfl: 0.5,
            limiter: if subsonic { Limiter::VanAlbada } else { Limiter::Minmod },
            low_mach: subsonic,
            scheme: Scheme::Implicit(if mach < SUPERSONIC_MACH { RANS_IMPLICIT_LOW_MACH } else { RANS_IMPLICIT_SUPERSONIC }),
            first_order_iters: 200,
            max_iter: 80_000 << level,
            min_iter: 0,
            drop_orders: 5.0,
            outflow: Bc::Characteristic,
            monitor_window: 2000,
            monitor_tol: Some(1e-4),
            mean_window: Some(6000),
            drag_rel_tol: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_regime_split_and_tolerance() {
        let lo = Numerics::auto(0.5, 1, Wake::Sting);
        assert_eq!(lo.scheme, Scheme::Implicit(ImplicitParams::DEFAULT));
        assert_eq!(lo.max_iter, 20_000);
        assert_eq!(lo.monitor_tol, Some(2e-4));
        let hi = Numerics::auto(REGIME_SPLIT_MACH, 1, Wake::Base);
        assert_eq!(hi.scheme, Scheme::Explicit);
        assert_eq!(hi.max_iter, 60_000);
        assert_eq!(hi.monitor_tol, Some(1e-3));
        assert_eq!(Numerics::subsonic(0, Wake::Sting).monitor_tol, None);
    }

    #[test]
    fn viscous_cfl_limit_is_lower_from_mach_one() {
        let cfl_max = |mach: f64| match Numerics::viscous(mach, 1).scheme {
            Scheme::Implicit(p) => p.cfl_max,
            s => panic!("{s:?}"),
        };
        assert_eq!([cfl_max(0.5), cfl_max(0.99), cfl_max(1.0), cfl_max(3.0)], [50.0, 50.0, 20.0, 20.0]);
    }
}
