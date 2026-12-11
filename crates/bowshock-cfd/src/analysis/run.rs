//! The entry of [`Analysis`]: [`Analysis::run`] and the routing of its conditions to an engine.

use super::{Analysis, BackendUsed, Condition, Engine, Polar, PolarPoint};
use crate::error::Error;

#[cfg(doc)]
use super::Drag;

impl Analysis {
    /// Solves every flight condition and gives one [`PolarPoint`] each, in the order given (a `f64` is a [`Condition`] at zero incidence): the full [`Drag`] at zero incidence,
    /// [`PolarPoint::forces`] at an angle of attack (Mach `[0.3, 3.0]`, `(0, 15]` degrees; needs [`Analysis::new`]). [`Polar::backend`] is the GPU only if every condition ran on it.
    pub fn run<C: Into<Condition> + Copy>(&self, conditions: &[C]) -> Result<Polar, Error> {
        let conditions: Vec<Condition> = conditions.iter().map(|&c| c.into()).collect();
        self.route(&conditions)
    }

    /// The one place that decides which engine solves which condition: [`Engine::Solver3`] takes every condition; the legacy engine sends zero incidence to
    /// [`Analysis::run_drag`] and an angle of attack to [`Analysis::run_lift_points`].
    fn route(&self, conditions: &[Condition]) -> Result<Polar, Error> {
        if conditions.is_empty() {
            return Err(Error::InvalidInput("no flight conditions requested".into()));
        }
        if let Some(c) = conditions.iter().find(|c| !c.alpha_deg.is_finite()) {
            return Err(Error::InvalidInput(format!("incidence {} deg is not finite", c.alpha_deg)));
        }
        if self.engine == Engine::Solver3 {
            return self.run_solver3(conditions);
        }
        if self.body.segments.iter().any(|s| s.is_step()) {
            return Err(Error::Unsupported("a diameter step needs the 3D engine (Engine::Solver3); the legacy engine's body is continuous".into()));
        }
        let (drag_at, lift_at): (Vec<usize>, Vec<usize>) = (0..conditions.len()).partition(|&k| conditions[k].alpha_deg == 0.0);
        let lift_conditions: Vec<Condition> = lift_at.iter().map(|&k| conditions[k]).collect();
        if !lift_conditions.is_empty() {
            self.check_lift(&lift_conditions)?;
        }
        let mut slots: Vec<Option<PolarPoint>> = (0..conditions.len()).map(|_| None).collect();
        let mut ran: Option<(BackendUsed, Option<String>)> = None;
        let mut motor_on = false;
        if !drag_at.is_empty() {
            let machs: Vec<f64> = drag_at.iter().map(|&k| conditions[k].mach).collect();
            let polar = self.run_drag(&machs)?;
            motor_on = polar.motor_on;
            ran = Some((polar.backend, polar.fallback));
            for (&k, p) in drag_at.iter().zip(polar.points) {
                slots[k] = Some(p);
            }
        }
        if !lift_at.is_empty() {
            let (points, backend, fallback) = self.run_lift_points(&lift_conditions)?;
            for (&k, p) in lift_at.iter().zip(points) {
                slots[k] = Some(p);
            }
            ran = Some(match ran {
                None => (backend, fallback),
                Some((b, f)) if b == backend => (b, f.or(fallback)),
                Some((_, f)) => (BackendUsed::Cpu, f.or(fallback)),
            });
        }
        let (backend, fallback) = ran.expect("a condition was solved");
        let points = slots.into_iter().map(|p| p.expect("every condition has a result")).collect();
        Ok(Polar { points, backend, fallback, motor_on })
    }
}

/// Runs `f`, turning a panic into `Error::Internal("solver panicked: ...")`.
pub(super) fn guard<T>(f: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|payload| {
        let msg = payload.downcast_ref::<&str>().map(|s| (*s).to_string()).or_else(|| payload.downcast_ref::<String>().cloned());
        Err(Error::Internal(format!("solver panicked: {}", msg.as_deref().unwrap_or("unknown"))))
    })
}

/// The note of [`Polar::fallback`] for a GPU failure under [`Backend::Auto`](super::Backend::Auto).
pub(super) fn gpu_fallback_reason(e: Error) -> String {
    match e {
        Error::Internal(m) => m.replacen("solver panicked", "GPU solver panicked", 1),
        e => format!("GPU unavailable: {e}"),
    }
}

/// `items` solved in the order `order` (indices into the request), back in the order of the request.
pub(super) fn in_request_order<T>(order: &[usize], items: Vec<T>) -> Vec<T> {
    let mut slots: Vec<Option<T>> = (0..order.len()).map(|_| None).collect();
    for (&k, item) in order.iter().zip(items) {
        slots[k] = Some(item);
    }
    slots.into_iter().map(|p| p.expect("every condition has a result")).collect()
}
