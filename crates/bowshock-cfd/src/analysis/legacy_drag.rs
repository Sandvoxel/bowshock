//! The legacy engine's zero-incidence path: the axisymmetric drag solver's sweep, point assembly, quality and warnings.

#[cfg(feature = "gpu")]
use super::run::gpu_fallback_reason;
use super::run::{guard, in_request_order};
use super::{Analysis, Backend, BackendUsed, Drag, PointDetail, Polar, PolarPoint, Quality, Rans, WallCp, Warning};
use crate::engine::axisymmetric::body_grid::{check_quality, MAX_STRETCHING, MAX_STRETCHING_VISCOUS_J};
use crate::engine::axisymmetric::case::Case;
use crate::engine::axisymmetric::run::run_on;
use crate::engine::meshing::Wake;
use crate::engine::numerics::Numerics;
use crate::engine::result::{PointResult, StopReason};
use crate::error::Error;
use crate::field::FieldTap;
use crate::solver::axisymmetric::solver::Solver;
use crate::solver::three_d::gas::GAMMA;
use bowshock_gasdynamics::base_drag::base_drag_coefficient;

impl Analysis {
    /// The drag solver's sweep over `machs` (each in `[0.1, 3.0]`, zero incidence).
    pub(super) fn run_drag(&self, machs: &[f64]) -> Result<Polar, Error> {
        let (order, rans, cases) = self.prepare(machs)?;
        let level = self.resolution.level();
        let cmp_cases: Option<Vec<Case>> = self.estimate_uncertainty.then(|| {
            let cmp_level = if level >= 1 { level - 1 } else { level + 1 };
            order.iter().map(|&k| self.case(machs[k], cmp_level, rans.as_ref())).collect()
        });
        if let Some(c) = &cmp_cases {
            check_grid(&c[0])?;
        }

        let (results, backend, mut fallback) = self.sweep_on(&cases, self.backend)?;
        let cmp_results = match &cmp_cases {
            Some(c) => {
                let b = match backend {
                    BackendUsed::Cpu => Backend::Cpu,
                    BackendUsed::Gpu => self.backend,
                };
                let (r, _, note) = self.sweep_on(c, b)?;
                if let Some(note) = note {
                    fallback = Some(format!("uncertainty sweep: {note}"));
                }
                Some(r)
            }
            None => None,
        };

        let mut cmp_iter = cmp_results.map(Vec::into_iter);
        let mut solved = Vec::with_capacity(order.len());
        for (&k, detail) in order.iter().zip(results) {
            let other = cmp_iter.as_mut().and_then(Iterator::next);
            solved.push(self.point(machs[k], detail, other.as_ref()));
        }
        let points = in_request_order(&order, solved);
        Ok(Polar { points, backend, fallback, motor_on: self.motor.is_some() })
    }

    pub(super) fn case(&self, mach: f64, level: u32, rans: Option<&Rans>) -> Case {
        let wake = self.wake_used();
        let mut case = match rans {
            Some(r) => Case::viscous(mach, self.body.clone(), level, wake, r.re_c, r.sutherland, r.mach_max),
            None => Case::new(mach, self.body.clone(), level, wake, Numerics::auto(mach, level, wake)),
        };
        if let Some(v) = case.viscous.as_mut() {
            v.roughness = self.roughness_m / self.d_nose;
        }
        if let Some(n) = self.numerics {
            case.numerics = n;
        }
        case.numerics.drag_rel_tol = self.drag_tolerance;
        if let Some(cap) = self.max_iterations {
            case.numerics.max_iter = case.numerics.max_iter.min(cap);
        }
        let q = if self.flight.is_some() { self.area_ratio() } else { 1.0 };
        case.progress = self.progress.as_ref().map(|p| p.scaled(q));
        // snapshots come from every run; the final field is kept only on the requested resolution (the uncertainty sweep runs a neighbouring level)
        let keep = self.keep_fields && level == self.resolution.level();
        case.fields = (keep || self.field_sink.is_some()).then(|| FieldTap { scale: self.field_scale(), keep, live: self.field_sink.clone() });
        match rans.and_then(|r| r.jet) {
            Some(jet) => case.with_motor(jet),
            None => case,
        }
    }

    /// Drag of one solver result, referenced to the reference area. A viscous analysis adds the skin friction and, with a base
    /// wake, takes the base drag from the solution instead of the correlation.
    fn drag(&self, mach: f64, detail: &PointResult) -> Drag {
        let q = self.area_ratio();
        let forebody_pressure = detail.cd_aft.iter().fold(detail.cd_nose, |a, c| a + c);
        let viscous = self.flight.is_some();
        let friction = viscous.then_some(detail.cd_friction);
        let base_modelled = !(viscous && self.wake_used() == Wake::Base);
        let base = if base_modelled { base_drag_coefficient(mach) * (self.body.base_radius() / self.body.body.radius()).powi(2) } else { detail.cd_base };
        let mut total = (forebody_pressure + friction.unwrap_or(0.0) + base) * q;
        let fins = self.fins.as_ref().zip(self.flight.and_then(|f| f.atmosphere.state().ok())).map(|(f, air)| crate::fins::fin_drag(f, mach, &air, self.d_ref));
        if let Some(fd) = fins {
            total += fd.friction + fd.pressure;
        }
        Drag { forebody_pressure: forebody_pressure * q, friction: friction.map(|f| f * q), base: base * q, base_modelled, fins, total }
    }

    fn point(&self, mach: f64, mut detail: PointResult, other: Option<&PointResult>) -> PolarPoint {
        let field = detail.field.take();
        let drag = self.drag(mach, &detail);
        let quality = quality(&detail, &drag);
        let warnings = self.warnings(mach, &detail);
        let cd_uncertainty = other.and_then(|o| {
            let od = self.drag(mach, o);
            (quality != Quality::Failed && self::quality(o, &od) != Quality::Failed).then(|| (drag.total - od.total).abs())
        });
        let detail = self.detail(&detail);
        PolarPoint { mach, alpha_deg: 0.0, drag, forces: None, quality, warnings, cd_uncertainty, cd_band: None, x_cp_band: None, detail, field, field3: None }
    }

    /// Public summary of a solver result: coefficients on the reference area, wall points in metres.
    fn detail(&self, d: &PointResult) -> PointDetail {
        let q = self.area_ratio();
        let base = self.wake_used() == Wake::Base;
        let x_base = self.body.x_base();
        PointDetail {
            iterations: d.iters,
            residual_drop_orders: d.drop_orders,
            stop_reason: d.stop_reason,
            cd_nose: d.cd_nose * q,
            cd_aft: d.cd_aft.iter().map(|c| c * q).collect(),
            cd_friction: d.cd_friction * q,
            cd_base_solver: if base { d.cd_base * q } else { f64::NAN },
            cp_base: if base { d.cp_base } else { f64::NAN },
            wall: d.wall.iter().filter(|w| w.x < x_base).map(|w| WallCp { x: w.x * self.d_nose, r: w.r * self.d_nose, cp: w.cp }).collect(),
            y_plus_max: d.y_plus_max,
            farfield_dp: d.farfield_dp,
            cfl_limit: None,
            rollbacks: Vec::new(),
        }
    }

    fn warnings(&self, mach: f64, detail: &PointResult) -> Vec<Warning> {
        let mut w = Vec::new();
        if (0.7..1.05).contains(&mach) && self.has_sharp_corner() {
            w.push(Warning::SharpCornerTransonic);
        }
        if self.wake_used() == Wake::Base && detail.cp_base_range.is_finite() && detail.cp_base_range >= 1e-3 && detail.stop_reason != StopReason::ResidualDrop
        {
            w.push(Warning::UnsteadyWake { cp_base_range: detail.cp_base_range });
        }
        if detail.farfield_dp > 0.02 {
            w.push(Warning::FarFieldDisturbed { dp: detail.farfield_dp });
        }
        if detail.y_plus_max > 5.0 {
            w.push(Warning::WallResolution { y_plus_max: detail.y_plus_max });
        }
        if detail.stop_reason == StopReason::MeanStationary {
            let window = self.numerics.and_then(|n| n.mean_window).or(Numerics::viscous(mach, 0).mean_window).unwrap_or(0);
            let k = (window / crate::engine::numerics::MONITOR_EVERY).max(1);
            let h = &detail.monitor_history;
            let (lo, hi) = h[h.len().saturating_sub(2 * k)..].iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), c| (l.min(c.1), h.max(c.1)));
            w.push(Warning::OscillatingDrag { cd_range: (hi - lo) * self.area_ratio() });
        }
        w
    }

    /// Sweeps `cases` (ascending Mach) on `backend`; returns the backend used and, under `Auto`, why the GPU was not.
    fn sweep_on(&self, cases: &[Case], backend: Backend) -> Result<(Vec<PointResult>, BackendUsed, Option<String>), Error> {
        match backend {
            Backend::Cpu => Ok((guard(|| self.sweep_cpu(cases))?, BackendUsed::Cpu, None)),
            Backend::Gpu => Ok((guard(|| self.sweep_gpu_required(cases))?, BackendUsed::Gpu, None)),
            Backend::Auto => self.sweep_auto(cases),
        }
    }

    /// The sweep logic shared by the backends: first point cold, later points warm (when enabled) against the residual peak of the last cold start; a warm point
    /// ending `Failed` or `Stalled`, and the point after a `Failed` one, run cold on a fresh solver.
    fn sweep<R: Runner<Error = Error>>(&self, runner: &R, cases: &[Case]) -> Result<Vec<PointResult>, Error> {
        let quality_of = |case: &Case, d: &PointResult| quality(d, &self.drag(case.mach, d));
        let mut out: Vec<PointResult> = Vec::with_capacity(cases.len());
        let mut state: Option<R::State> = None;
        let mut r_ref = 0.0;
        let mut previous_failed = false;
        for case in cases {
            let warm = match (&mut state, previous_failed) {
                (Some(s), false) => {
                    let r = runner.warm(s, case, r_ref)?;
                    if r.stop_reason == StopReason::Cancelled {
                        return Err(Error::Cancelled);
                    }
                    matches!(quality_of(case, &r), Quality::Converged | Quality::Stationary).then_some(r)
                }
                _ => None,
            };
            let result = match warm {
                Some(r) => r,
                None => {
                    let (r, s) = runner.cold(case)?;
                    r_ref = r.residual_peak;
                    state = self.warm_start.then_some(s);
                    r
                }
            };
            if result.stop_reason == StopReason::Cancelled {
                return Err(Error::Cancelled);
            }
            previous_failed = quality_of(case, &result) == Quality::Failed;
            out.push(result);
        }
        Ok(out)
    }

    fn sweep_cpu(&self, cases: &[Case]) -> Result<Vec<PointResult>, Error> {
        self.sweep(&CpuBackend, cases)
    }

    #[cfg(feature = "gpu")]
    fn sweep_gpu_required(&self, cases: &[Case]) -> Result<Vec<PointResult>, Error> {
        self.sweep(&GpuBackend, cases)
    }

    #[cfg(not(feature = "gpu"))]
    fn sweep_gpu_required(&self, _cases: &[Case]) -> Result<Vec<PointResult>, Error> {
        Err(Error::Unsupported("the `gpu` feature is not enabled".into()))
    }

    #[cfg(feature = "gpu")]
    fn sweep_auto(&self, cases: &[Case]) -> Result<(Vec<PointResult>, BackendUsed, Option<String>), Error> {
        let why = match guard(|| self.sweep_gpu_required(cases)) {
            Ok(results) => return Ok((results, BackendUsed::Gpu, None)),
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(e) => gpu_fallback_reason(e),
        };
        Ok((guard(|| self.sweep_cpu(cases))?, BackendUsed::Cpu, Some(why)))
    }

    #[cfg(not(feature = "gpu"))]
    fn sweep_auto(&self, cases: &[Case]) -> Result<(Vec<PointResult>, BackendUsed, Option<String>), Error> {
        Ok((guard(|| self.sweep_cpu(cases))?, BackendUsed::Cpu, None))
    }
}

/// Builds the grids of `case` and checks their quality (the wall-resolved grids of a viscous case against the tighter limit in `j`).
pub(super) fn check_grid(case: &Case) -> Result<(), Error> {
    let probe = case.try_build_solver()?;
    let max_j = if case.viscous.is_some() { MAX_STRETCHING_VISCOUS_J } else { MAX_STRETCHING };
    check_quality(&probe.grid, probe.block(), MAX_STRETCHING, max_j)
}

/// Relative deviation of the outer-boundary pressure from the free stream above which a state is not a meaningful solution.
pub(super) const FARFIELD_DP_FAILED: f64 = 1.0;

/// Quality of a solver result, first match wins: `Failed` on a non-finite or blown-up state, a non-positive density or pressure, a non-finite drag, an outer-boundary pressure
/// more than 100 % off the free stream, or a base Cp below the vacuum limit `-2 / (GAMMA M^2)`; otherwise by how the run stopped.
fn quality(d: &PointResult, drag: &Drag) -> Quality {
    let below_vacuum = d.cp_base < -2.0 / (GAMMA * d.mach * d.mach); // false for NaN
    let positive = |x: f64| x > 0.0; // false for NaN
    if !positive(d.min_rho) || !positive(d.min_p) || !drag.total.is_finite() || d.farfield_dp > FARFIELD_DP_FAILED || below_vacuum {
        return Quality::Failed;
    }
    Quality::of_stop(d.stop_reason)
}

/// A solver backend of the sweep: cold runs on a fresh solver, warm runs on the solver kept from an earlier point.
trait Runner {
    type State;
    type Error;
    fn cold(&self, case: &Case) -> Result<(PointResult, Self::State), Self::Error>;
    fn warm(&self, state: &mut Self::State, case: &Case, r_ref: f64) -> Result<PointResult, Self::Error>;
}

struct CpuBackend;

impl Runner for CpuBackend {
    type State = Solver;
    type Error = Error;

    fn cold(&self, case: &Case) -> Result<(PointResult, Solver), Error> {
        let mut s = case.try_build_solver()?;
        let r = run_on(case, &mut s, false, None);
        Ok((r, s))
    }

    fn warm(&self, s: &mut Solver, case: &Case, r_ref: f64) -> Result<PointResult, Error> {
        Ok(run_on(case, s, true, Some(r_ref)))
    }
}

#[cfg(feature = "gpu")]
struct GpuBackend;

#[cfg(feature = "gpu")]
impl Runner for GpuBackend {
    type State = crate::engine::axisymmetric::gpu::GpuRunner;
    type Error = Error;

    fn cold(&self, case: &Case) -> Result<(PointResult, crate::engine::axisymmetric::gpu::GpuRunner), Error> {
        let mut r = crate::engine::axisymmetric::gpu::GpuRunner::new(case, crate::solver::gpu::Precision::Extended)?;
        let run = r.run_on(case, false, None)?;
        Ok((run.result, r))
    }

    fn warm(&self, r: &mut crate::engine::axisymmetric::gpu::GpuRunner, case: &Case, r_ref: f64) -> Result<PointResult, Error> {
        Ok(r.run_on(case, true, Some(r_ref))?.result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(stop_reason: StopReason, farfield_dp: f64) -> PointResult {
        PointResult {
            mach: 2.0,
            alpha: 0.0,
            iters: 1000,
            residual: Vec::new(),
            residual_peak: 1.0,
            drop_orders: 1.0,
            stop_reason,
            wall: Vec::new(),
            base_wall: Vec::new(),
            cd_nose: 0.1,
            cd_nose_cell: 0.1,
            cd_aft: Vec::new(),
            cd_base: 0.1,
            cd_friction: 0.1,
            cd_total: 0.3,
            cd_base_model: 0.1,
            cd_total_model: 0.3,
            cp_base: -0.1,
            cp_base_cell: -0.1,
            cp_base_mean: f64::NAN,
            cp_base_range: f64::NAN,
            cd_range: f64::NAN,
            monitor_history: Vec::new(),
            cp_min: -0.1,
            x_cp_min: 1.0,
            m_max: 2.0,
            m_wall_max: 1.5,
            farfield_dp,
            min_rho: 0.1,
            min_p: 0.1,
            y_plus_max: 1.0,
            field: None,
        }
    }

    fn drag(total: f64) -> Drag {
        Drag { forebody_pressure: 0.1, friction: Some(0.1), base: 0.1, base_modelled: false, fins: None, total }
    }

    #[test]
    fn quality_fails_on_a_far_field_that_deviates_by_more_than_100_percent() {
        for stop in [StopReason::ResidualDrop, StopReason::CdStationary, StopReason::MaxIterations] {
            let expect = if stop == StopReason::MaxIterations { Quality::Stalled } else { Quality::Converged };
            let expect = if stop == StopReason::CdStationary { Quality::Stationary } else { expect };
            assert_eq!(quality(&result(stop, 0.0), &drag(0.3)), expect);
            assert_eq!(quality(&result(stop, 1.0), &drag(0.3)), expect, "exactly 100 % is not beyond the limit");
            assert_eq!(quality(&result(stop, 1.0 + 1e-9), &drag(0.3)), Quality::Failed);
            assert_eq!(quality(&result(stop, 1.2e7), &drag(-13905.0)), Quality::Failed);
        }
        assert_eq!(quality(&result(StopReason::NonFinite, 0.0), &drag(0.3)), Quality::Failed);
        assert_eq!(quality(&result(StopReason::ResidualDrop, 0.0), &drag(f64::NAN)), Quality::Failed);
    }

    #[test]
    fn quality_fails_on_a_base_cp_below_the_vacuum_limit() {
        let mut r = result(StopReason::ResidualDrop, 0.0);
        r.mach = 1.65;
        let limit = -2.0 / (GAMMA * 1.65 * 1.65);
        for (stop, expect) in
            [(StopReason::ResidualDrop, Quality::Converged), (StopReason::CdStationary, Quality::Stationary), (StopReason::MaxIterations, Quality::Stalled)]
        {
            r.stop_reason = stop;
            r.cp_base = -1473.0;
            assert_eq!(quality(&r, &drag(0.3)), Quality::Failed);
            r.cp_base = limit * (1.0 - 1e-9);
            assert_eq!(quality(&r, &drag(0.3)), expect);
            r.cp_base = limit * (1.0 + 1e-9);
            assert_eq!(quality(&r, &drag(0.3)), Quality::Failed);
            r.cp_base = f64::NAN;
            assert_eq!(quality(&r, &drag(0.3)), expect);
        }
    }
}
