//! The solves on another computer's GPU: one [`Session`] per remote machine for the length of a solve, sending the events a local solve sends.
//! A connection or set-up failure takes the machine out of the solve (see [`super::share`]); there is no quiet fall back to this computer's CPU.

use super::run::{Event, Outbox};
use crate::analyze::solve::MachineState;
use bowshock_app_core::cfd_remote::{device_label, error_text, status_text};
use bowshock_app_core::settings::Host;
use bowshock_cfd as solver;
use bowshock_cfd::remote::{Remote, RemoteError, RemoteHost, SetupStatus};
use std::ops::ControlFlow;

/// How a run through a [`Session`] failed.
pub(super) enum Failed {
    /// The cancel flag ended it.
    Cancelled,
    /// Anything else, as text for the screen.
    Message(String),
}

impl Failed {
    /// A failure of a local run at `mach`.
    pub(super) fn local(mach: f64, e: solver::Error) -> Failed {
        match e {
            solver::Error::Cancelled => Failed::Cancelled,
            e => Failed::Message(format!("Mach {mach:.2}: {e}")),
        }
    }
}

/// A connection to a remote GPU for the length of one solve.
pub(super) struct Session {
    remote: Remote,
    /// What the screen calls the machine.
    name: String,
    /// `NVIDIA GeForce RTX 3090 on omarchy`.
    pub label: String,
}

/// Opens the session of machine `index`, called `name`, at `host`: sends [`Event::Machine`] for each step of the set-up and once
/// connected. Blocks (the first connection to a computer that has no worker builds one, minutes).
pub(super) fn connect(host: &Host, name: &str, index: usize, started: std::time::Instant, send: &Outbox) -> Result<Session, String> {
    let host = &RemoteHost { target: host.target.clone(), port: host.port };
    let at = || started.elapsed().as_secs_f64();
    let status = |s: SetupStatus| send(Event::Machine { index, at: at(), state: MachineState::Connecting(status_text(&s)) });
    let remote = Remote::connect(host, &status).map_err(|e| error_text(name, &e))?;
    let label = device_label(remote.device());
    send(Event::Machine { index, at: at(), state: MachineState::Ready(label.clone()) });
    Ok(Session { remote, name: name.to_string(), label })
}

impl Session {
    fn failed(&self, e: RemoteError, mach: f64) -> Failed {
        match e {
            RemoteError::Solver(solver::Error::Cancelled) => Failed::Cancelled,
            RemoteError::Solver(e) => Failed::Message(format!("Mach {mach:.2}: {e}")),
            other => Failed::Message(error_text(&self.name, &other)),
        }
    }

    /// The points of the analysis `spec` describes at `conditions`, all at the Mach number `mach` (named in the failures).
    pub fn solve(
        &mut self,
        spec: &solver::AnalysisSpec,
        conditions: &[solver::Condition],
        progress: &dyn Fn(&solver::Progress) -> ControlFlow<()>,
    ) -> Result<solver::Polar, Failed> {
        let mach = conditions.first().map_or(f64::NAN, |c| c.mach);
        self.remote.solve(spec, conditions, progress).map_err(|e| self.failed(e, mach))
    }
}
