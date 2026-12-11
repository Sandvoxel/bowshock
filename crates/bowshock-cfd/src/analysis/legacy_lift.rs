//! The legacy engine's path for conditions at an angle of attack: the sting-grid 3D Euler solver's sweep and point assembly.

use super::run::{gpu_fallback_reason, guard, in_request_order};
use super::validate::check_mach;
use super::{Analysis, Backend, BackendUsed, Condition, Drag, Forces, PointDetail, PolarPoint, Quality, LIFT_ALPHA_MAX_DEG, LIFT_MACH_RANGE};
use crate::engine::result::StopReason;
use crate::engine::three_d::case::Case3;
use crate::engine::three_d::field::field3_of_solver;
use crate::engine::three_d::grid::Fins3;
use crate::engine::three_d::run::{run3_on, PointResult3};
use crate::error::Error;
use crate::field::three_d::Field3;
use crate::solver::three_d::solver::Solver3;

/// Quality of a 3D result: `Failed` on a non-finite state or force, else by stop reason like the drag solver.
pub(super) fn lift_quality(d: &PointResult3) -> Quality {
    if !d.cn.is_finite() || !d.ca.is_finite() {
        return Quality::Failed;
    }
    Quality::of_stop(d.stop_reason)
}

impl Analysis {
    /// The input checks of the 3D path for `conditions`, all at an angle of attack.
    pub(super) fn check_lift(&self, conditions: &[Condition]) -> Result<(), Error> {
        if !self.dimensional {
            return Err(Error::InvalidInput("a condition with an angle of attack needs a dimensional BodySpec (Analysis::new)".into()));
        }
        for c in conditions {
            check_mach(c.mach, LIFT_MACH_RANGE, " for a condition with an angle of attack")?;
            if !(c.alpha_deg > 0.0 && c.alpha_deg <= LIFT_ALPHA_MAX_DEG) {
                return Err(Error::InvalidInput(format!("incidence {} deg is outside (0, {LIFT_ALPHA_MAX_DEG}]", c.alpha_deg)));
            }
        }
        self.check_reference_diameter()?;
        if let Some(f) = &self.fins {
            f.validate()?;
        }
        Ok(())
    }

    /// Solves `conditions` (all at an angle of attack, checked by [`Analysis::check_lift`]) on the 3D solver: the points in the order
    /// of `conditions`, the backend that ran them and, under [`Backend::Auto`], why the GPU was not used.
    pub(super) fn run_lift_points(&self, conditions: &[Condition]) -> Result<(Vec<PolarPoint>, BackendUsed, Option<String>), Error> {
        // solved in ascending Mach number, then angle (stable); results go back to the order asked for
        let mut order: Vec<usize> = (0..conditions.len()).collect();
        order.sort_by(|&a, &b| conditions[a].mach.total_cmp(&conditions[b].mach).then(conditions[a].alpha_deg.total_cmp(&conditions[b].alpha_deg)));
        let sorted: Vec<Condition> = order.iter().map(|&k| conditions[k]).collect();
        let (solved, backend, fallback) = match self.backend {
            Backend::Cpu => (guard(|| self.lift_loop(&CpuLift, &sorted))?, BackendUsed::Cpu, None),
            Backend::Gpu => (guard(|| self.lift_gpu(&sorted))?, BackendUsed::Gpu, None),
            Backend::Auto => match guard(|| self.lift_gpu(&sorted)) {
                Ok(p) => (p, BackendUsed::Gpu, None),
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(e) => {
                    let why = gpu_fallback_reason(e);
                    (guard(|| self.lift_loop(&CpuLift, &sorted))?, BackendUsed::Cpu, Some(why))
                }
            },
        };
        Ok((in_request_order(&order, solved), backend, fallback))
    }

    /// Fins of the analysis in nose diameters.
    pub(super) fn fins3(&self) -> Option<Fins3> {
        self.fins.as_ref().map(|f| {
            let d = self.d_nose;
            Fins3 {
                count: f.count,
                root_chord: f.root_chord / d,
                tip_chord: f.tip_chord / d,
                span: f.span / d,
                sweep: f.sweep / d,
                thickness: f.thickness / d,
                te_to_base: f.root_te_to_base / d,
                profile: f.profile.clone(),
                planform: None,
            }
        })
    }

    /// The 3D case of one Mach number and incidence \[rad\], with the numerics overrides applied.
    fn lift_case(&self, mach: f64, alpha: f64) -> Case3 {
        let mut case = Case3::new(mach, alpha, self.body.clone(), self.fins3(), self.resolution.level());
        if let Some(n) = &self.numerics {
            case.numerics.limiter = n.limiter;
            case.numerics.low_mach = n.low_mach;
            case.numerics.first_order_iters = n.first_order_iters;
            case.numerics.max_iter = n.max_iter;
        }
        if let Some(cap) = self.max_iterations {
            case.numerics.max_iter = case.numerics.max_iter.min(cap);
        }
        case.progress = self.progress.as_ref().map(|p| p.scaled((self.d_nose / self.d_ref).powi(2)));
        case.snapshots = self.field3_sink.clone();
        if let Some(hook) = self.case3_hook {
            hook(&mut case);
        }
        case
    }

    /// The point of the 3D result `r` of the condition `c`, solved on `case` and left in `state`: coefficients on the reference area,
    /// lengths in metres, the final field when it is kept.
    fn lift_point<R: LiftRunner>(&self, runner: &R, state: &R::State, case: &Case3, c: Condition, r: &PointResult3) -> Result<PolarPoint, Error> {
        let q = (self.d_nose / self.d_ref).powi(2);
        let (cn, ca, x_cp) = (r.cn * q, r.ca * q, r.x_cp * self.d_nose);
        let cm = if x_cp.is_finite() { -cn * x_cp / self.d_ref } else { 0.0 };
        let drag = Drag { forebody_pressure: ca, friction: None, base: f64::NAN, base_modelled: false, fins: None, total: f64::NAN };
        let detail = PointDetail {
            iterations: r.iterations,
            residual_drop_orders: r.drop_orders,
            stop_reason: r.stop_reason,
            cd_nose: f64::NAN,
            cd_aft: Vec::new(),
            cd_friction: 0.0,
            cd_base_solver: f64::NAN,
            cp_base: f64::NAN,
            wall: Vec::new(),
            y_plus_max: f64::NAN,
            farfield_dp: 0.0,
            cfl_limit: None,
            rollbacks: Vec::new(),
        };
        let field3 = if self.keep_fields { Some(runner.field3(state, case, r.iterations, self.field_scale())?) } else { None };
        Ok(PolarPoint {
            mach: c.mach,
            alpha_deg: c.alpha_deg,
            drag,
            forces: Some(Forces { cn, cm, x_cp, ca }),
            quality: lift_quality(r),
            warnings: Vec::new(),
            cd_uncertainty: None,
            cd_band: None,
            x_cp_band: None,
            detail,
            field: None,
            field3,
        })
    }

    /// The sweep loop shared by the 3D backends over `sorted` (ascending Mach number, then angle): a cold first angle per Mach number, warm later ones; a warm point
    /// ending `Failed` or `Stalled` is re-run cold, and a cold run that diverged is repeated once with the implicit CFL limit halved.
    fn lift_loop<R: LiftRunner>(&self, runner: &R, sorted: &[Condition]) -> Result<Vec<PolarPoint>, Error> {
        let mut points = Vec::with_capacity(sorted.len());
        let mut state: Option<R::State> = None;
        let mut state_mach = f64::NAN;
        for &c in sorted {
            if c.mach != state_mach {
                state = None;
                state_mach = c.mach;
            }
            let case = self.lift_case(c.mach, c.alpha_deg.to_radians());
            if let Some(s) = &mut state {
                let r = runner.warm(s, &case)?;
                if r.stop_reason == StopReason::Cancelled {
                    return Err(Error::Cancelled);
                }
                if matches!(lift_quality(&r), Quality::Converged | Quality::Stationary) {
                    points.push(self.lift_point(runner, s, &case, c, &r)?);
                    continue;
                }
            }
            let (mut r, mut s) = runner.cold(&case)?;
            let mut next_warm = true;
            if r.stop_reason == StopReason::NonFinite {
                let mut again = case.clone();
                again.numerics.implicit.cfl_max *= 0.5;
                (r, s) = runner.cold(&again)?;
                next_warm = false;
            }
            if r.stop_reason == StopReason::Cancelled {
                return Err(Error::Cancelled);
            }
            if lift_quality(&r) == Quality::Failed {
                next_warm = false;
            }
            points.push(self.lift_point(runner, &s, &case, c, &r)?);
            state = next_warm.then_some(s);
        }
        Ok(points)
    }

    /// GPU backend of the 3D path (`sorted` validated and sorted): single precision (`Precision::F32`, within 0.01 % of extended on the ANF table).
    #[cfg(feature = "gpu")]
    fn lift_gpu(&self, sorted: &[Condition]) -> Result<Vec<PolarPoint>, Error> {
        self.lift_loop(&GpuLift, sorted)
    }

    #[cfg(not(feature = "gpu"))]
    fn lift_gpu(&self, _sorted: &[Condition]) -> Result<Vec<PolarPoint>, Error> {
        Err(Error::Unsupported("the `gpu` feature is not enabled".into()))
    }
}

/// One backend of the 3D sweep: a cold run that builds the solver state, a warm run on it, and the flow field of a state.
trait LiftRunner {
    type State;
    fn cold(&self, case: &Case3) -> Result<(PointResult3, Self::State), Error>;
    fn warm(&self, state: &mut Self::State, case: &Case3) -> Result<PointResult3, Error>;
    /// The field of `state` after `iterations` iterations, in units of `scale` metres per nose diameter.
    fn field3(&self, state: &Self::State, case: &Case3, iterations: usize, scale: f64) -> Result<Field3, Error>;
}

struct CpuLift;

impl LiftRunner for CpuLift {
    type State = Solver3;

    fn cold(&self, case: &Case3) -> Result<(PointResult3, Solver3), Error> {
        let mut s = case.build_solver()?;
        let r = run3_on(case, &mut s, false);
        Ok((r, s))
    }

    fn warm(&self, s: &mut Solver3, case: &Case3) -> Result<PointResult3, Error> {
        Ok(run3_on(case, s, true))
    }

    fn field3(&self, s: &Solver3, case: &Case3, iterations: usize, scale: f64) -> Result<Field3, Error> {
        Ok(field3_of_solver(case, s, iterations, scale))
    }
}

#[cfg(feature = "gpu")]
struct GpuLift;

#[cfg(feature = "gpu")]
impl LiftRunner for GpuLift {
    type State = crate::engine::three_d::gpu::GpuRunner3;

    fn cold(&self, case: &Case3) -> Result<(PointResult3, crate::engine::three_d::gpu::GpuRunner3), Error> {
        let mut r = crate::engine::three_d::gpu::GpuRunner3::new(case, crate::solver::gpu::Precision::F32)?;
        let p = r.run_on(case, false)?;
        Ok((p, r))
    }

    fn warm(&self, r: &mut crate::engine::three_d::gpu::GpuRunner3, case: &Case3) -> Result<PointResult3, Error> {
        r.run_on(case, true)
    }

    fn field3(&self, r: &crate::engine::three_d::gpu::GpuRunner3, case: &Case3, iterations: usize, scale: f64) -> Result<Field3, Error> {
        Ok(crate::engine::three_d::field::field3_of(case, &r.host.grid, &r.gpu.state_f64()?, iterations, scale))
    }
}
