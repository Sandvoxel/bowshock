//! What a run asks of the shear pins of the joints that open in it: [`loads`] works out `bowshock_sim::joint_load` for a run once
//! (the rocket's recovery plan against the run's trajectory, with the vehicle the document flies now) and keeps it for as long as
//! the run lives, so the summary can show it on every redraw. Only a run that is not stale has loads: the plan and the vehicle
//! are the document's, and a run of an older revision would be judged against the wrong rocket.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use bowshock_sim::from_model::{self, Phase};
use bowshock_sim::joint_load::{joint_loads, JointReport};
use bowshock_sim::FlightResult;

use super::flight::Run;
use bowshock_app_core::flight::MotorChoice;
use bowshock_app_core::Ctx;

/// How many runs' loads are kept: the flights on the screen, with room for the compared ones.
const KEPT: usize = 8;

thread_local! {
    /// The loads of the runs seen lately, newest last: the run's result (held, so its address names it) and its loads.
    static CACHE: RefCell<Vec<(Arc<FlightResult>, Rc<Vec<JointReport>>)>> = const { RefCell::new(Vec::new()) };
}

/// The load on every joint that opens in `run`, against the document's rocket now; empty when the rocket cannot be built.
/// Computed on first use and kept (see the [module](self)); the caller only asks for a run that is not stale.
pub fn loads(run: &Run, ctx: &Ctx) -> Rc<Vec<JointReport>> {
    if let Some(found) = CACHE.with(|c| c.borrow().iter().find(|(r, _)| Arc::ptr_eq(r, &run.result)).map(|(_, l)| l.clone())) {
        return found;
    }
    let mut rocket = ctx.doc.rocket().clone();
    if let MotorChoice::Config(id) = &run.spec.motor {
        rocket.select_configuration(*id);
    }
    let reports =
        from_model::vehicle(&rocket, ctx.physics.motors(), Phase::Full).map(|vehicle| joint_loads(&rocket, &vehicle, &run.result)).unwrap_or_default();
    let reports = Rc::new(reports);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= KEPT {
            c.remove(0);
        }
        c.push((run.result.clone(), reports.clone()));
    });
    reports
}
