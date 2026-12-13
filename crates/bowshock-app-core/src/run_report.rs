//! The report of the last background run (Simulate, F5): one line per flight launched, the outcome each gets, and when the toast may go.
//! Mutated through `Ctx::{start_run, finish_run_line}`; drawn by `chrome::run_toast`.

use std::time::{Duration, Instant};

use crate::Ctx;

/// How long the finished report stays up.
const REPORT_TIME: Duration = Duration::from_secs(6);

/// The headline numbers of one finished flight, SI.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunSummary {
    /// Peak altitude, m.
    pub apogee: f64,
    /// Maximum velocity, m/s.
    pub max_speed: f64,
    /// Time from liftoff to touchdown, s.
    pub flight_time: f64,
}

/// One flight of a run.
#[derive(Debug, Clone, PartialEq)]
pub struct RunLine {
    /// The flight's id on the Simulate screen.
    pub id: u64,
    /// The flight's name.
    pub name: String,
    /// The launch ticket, if this flight passed preparation.
    pub ticket: Option<u64>,
    /// `None` while it flies; else its summary, or why it could not fly.
    pub outcome: Option<Result<RunSummary, String>>,
}

/// The flights of the last run and how far they are.
#[derive(Debug, Clone, PartialEq)]
pub struct RunReport {
    /// One line per flight launched, in launch order.
    pub lines: Vec<RunLine>,
    /// Lines still flying.
    pub pending: usize,
    /// When the report goes away; set once nothing is pending.
    pub until: Option<Instant>,
    dismissed: bool,
}

impl RunReport {
    /// Lines that could not fly or failed.
    pub fn failed(&self) -> usize {
        self.lines.iter().filter(|l| matches!(l.outcome, Some(Err(_)))).count()
    }
}

impl Ctx {
    /// Why a run cannot be started at all. Motor and configuration checks belong to each flight's preparation.
    pub fn run_blocked(&self) -> Option<&'static str> {
        if self.run_pending() {
            Some("Flights are flying")
        } else if self.assembly_doc.is_some() {
            Some(crate::document::NO_FLIGHTS)
        } else if self.doc.rocket().parts().is_empty() {
            Some("Add parts to fly")
        } else {
            None
        }
    }

    /// Replaces the report with a new run of `lines`.
    pub fn start_run(&mut self, lines: Vec<RunLine>) {
        let pending = lines.iter().filter(|l| l.outcome.is_none()).count();
        let names: Vec<&str> = lines.iter().map(|l| l.name.as_str()).collect();
        log::info!("run started: {} flight(s) [{}], {pending} flying", lines.len(), names.join(", "));
        for l in lines.iter().filter(|l| l.ticket.is_none()) {
            if let Some(Err(why)) = &l.outcome {
                log::warn!("flight {} could not fly: {why}", l.name);
            }
        }
        let until = (pending == 0).then(|| Instant::now() + REPORT_TIME);
        self.run = Some(RunReport { lines, pending, until, dismissed: false });
    }

    /// Records an outcome only for the worker that owns the pending line.
    pub fn finish_run_line(&mut self, ticket: u64, outcome: Result<RunSummary, String>) {
        let Some(report) = self.run.as_mut() else { return };
        let Some(line) = report.lines.iter_mut().find(|l| l.ticket == Some(ticket) && l.outcome.is_none()) else { return };
        match &outcome {
            Ok(s) => {
                log::info!("flight {} finished: apogee {:.0} m, max speed {:.1} m/s, flight time {:.1} s", line.name, s.apogee, s.max_speed, s.flight_time)
            }
            Err(why) => log::warn!("flight {} could not fly: {why}", line.name),
        }
        line.outcome = Some(outcome);
        report.pending -= 1;
        if report.pending == 0 {
            if report.dismissed {
                self.run = None;
            } else {
                report.until = Some(Instant::now() + REPORT_TIME);
            }
        }
    }

    /// Hides the toast without releasing ownership of any outstanding workers.
    pub fn dismiss_run(&mut self) {
        if let Some(report) = self.run.as_mut().filter(|r| r.pending > 0) {
            report.dismissed = true;
        } else {
            self.run = None;
        }
    }

    /// The report, if its toast belongs on this screen now.
    pub fn run_toast_report(&self) -> Option<&RunReport> {
        self.run.as_ref().filter(|r| !r.dismissed && self.mode != crate::Mode::Simulate && r.until.is_none_or(|until| Instant::now() < until))
    }

    /// Whether the clock needs to expire a finished report.
    pub fn run_animating(&self) -> bool {
        self.run.as_ref().is_some_and(|r| r.until.is_some())
    }

    /// Whether any flight of the report is still flying.
    pub fn run_pending(&self) -> bool {
        self.run.as_ref().is_some_and(|r| r.pending > 0)
    }
}
