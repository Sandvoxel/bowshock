//! Text drawn for a flight: its event labels, the readout of the followed body and the playback bar's body choice.

use bowshock_app_core::Ctx;
use bowshock_sim::{BranchKind, EventKind, FlightResult};
use bowshock_ui::units::{self, Quantity};

use super::space::sample_at;
use crate::simulate::{phases, plots};

/// Events closer than this (s) to the time shown count as where it is: the next one is the one after.
pub(super) const EVENT_EPS: f64 = 1e-3;
/// Most characters a body's name takes in the playback bar's body choice; a longer one is shortened, the full name in its tooltip.
const BODY_LABEL_CHARS: usize = 18;

/// An event label along one of a flight's paths.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PathLabel {
    /// The path: `None` the flight's own trajectory, `Some(i)` its branch `i`.
    pub(super) branch: Option<usize>,
    /// When (s).
    pub(super) t: f64,
    /// What it says.
    pub(super) name: String,
}

/// The event labels of `result`: its own events as the plots name them ([`plots::events`]), then each branch's separation (unless the main path marks it),
/// apogee, burnouts, deployments and landing; they carry the branch's name (`Booster landing`), a deployment only when the main path has one by that name.
pub(super) fn event_labels(result: &FlightResult) -> Vec<PathLabel> {
    let own: Vec<PathLabel> = plots::events(result).into_iter().map(|m| PathLabel { branch: None, t: m.x, name: m.label }).collect();
    let mut labels = Vec::new();
    for (i, b) in result.branches.iter().enumerate() {
        let mut push = |t: f64, name: String| labels.push(PathLabel { branch: Some(i), t, name });
        let separated = result.trajectory.events.iter().any(|e| e.kind == EventKind::Separation && (e.t - b.start).abs() < EVENT_EPS);
        if !separated {
            push(b.start, format!("{} separation", b.name));
        }
        let samples = &b.trajectory.samples;
        let highest = samples.iter().max_by(|a, c| a.altitude.total_cmp(&c.altitude));
        let climbed = highest.filter(|h| samples.first().is_some_and(|s| h.t > s.t + EVENT_EPS && h.altitude > s.altitude + 0.5)).map(|h| h.t);
        if let Some(t) = b.trajectory.events.iter().find(|e| e.kind == EventKind::Apogee).map(|e| e.t).or(climbed) {
            push(t, format!("{} apogee", b.name));
        }
        for e in &b.trajectory.events {
            match &e.kind {
                EventKind::Burnout => push(e.t, format!("{} burnout", b.name)),
                EventKind::Deploy(name) if own.iter().any(|l| &l.name == name) => push(e.t, format!("{} {name}", b.name)),
                EventKind::Deploy(name) => push(e.t, name.clone()),
                EventKind::Landing => push(e.t, format!("{} landing", b.name)),
                _ => {}
            }
        }
    }
    own.into_iter().chain(labels).collect()
}

/// The times of `result`'s events (launch at 0 first, then its trajectory's events), ascending, once each.
pub(super) fn event_times(result: &FlightResult) -> Vec<f64> {
    let mut times: Vec<f64> = std::iter::once(0.0)
        .chain(result.trajectory.events.iter().filter(|e| e.kind != EventKind::IgnitionInhibited).map(|e| e.t))
        .filter(|t| t.is_finite())
        .collect();
    times.sort_by(f64::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < EVENT_EPS);
    times
}

/// The playback bar's body choice for `result`: the flight itself (`Sustainer` once a stage drops away, else `Rocket`) and each
/// branch by its name, shortened to [`BODY_LABEL_CHARS`]; each with its full name as the tooltip when the label does not show it.
pub(super) fn body_labels(result: &FlightResult) -> Vec<(Option<usize>, String, Option<String>)> {
    let staged = result.branches.iter().any(|b| b.kind == BranchKind::Stage);
    let own = if staged { "Sustainer" } else { "Rocket" };
    let own_tip = Some(result.summary.body.clone()).filter(|b| !b.is_empty() && b != own);
    let branches = result.branches.iter().enumerate().map(|(i, b)| {
        let label = shorten(&b.name, BODY_LABEL_CHARS);
        let tip = (label != b.name).then(|| b.name.clone());
        (Some(i), label, tip)
    });
    std::iter::once((None, own.to_string(), own_tip)).chain(branches).collect()
}

/// `name` cut to at most `max` characters, ending in `…` when cut.
fn shorten(name: &str, max: usize) -> String {
    if name.chars().count() <= max {
        name.to_string()
    } else {
        format!("{}…", name.chars().take(max.saturating_sub(1)).collect::<String>().trim_end())
    }
}

/// The readout of `result` (its branch `branch`, named first, when one is followed) at `t`:
/// `T+ 12.3 s · ALT 612 m · 87 m/s · M 0.25 · Under Drogue`.
pub(super) fn hud(result: &FlightResult, t: f64, ctx: &Ctx, branch: Option<usize>) -> String {
    let body = branch.and_then(|i| result.branches.get(i));
    let trajectory = body.map_or(&result.trajectory, |b| &b.trajectory);
    let Some(s) = sample_at(&trajectory.samples, t) else { return String::new() };
    let landed = trajectory.events.iter().find(|e| e.kind == EventKind::Landing).map(|e| e.t).or(trajectory.samples.last().map(|s| s.t));
    // Once down, the rocket lies still: the last sample's descent speed would read as if it were still falling.
    let down = landed.is_some_and(|l| t > l);
    let (speed_si, mach) = if down { (0.0, 0.0) } else { (s.speed, s.mach) };
    let alt = units::with_unit_scaled(s.altitude, Quantity::Altitude, ctx.settings.units, 0);
    let speed = units::with_unit_scaled(speed_si, Quantity::Velocity, ctx.settings.units, 0);
    let breakdown = phases::breakdown(result).into_iter().nth(body.and(branch).map_or(0, |i| i + 1));
    let phase = if down {
        " · Landed".to_string()
    } else {
        breakdown.and_then(|b| b.rows.into_iter().take_while(|r| r.from <= t).last()).map(|r| format!(" · {}", r.name)).unwrap_or_default()
    };
    let name = body.map(|b| format!("{} · ", b.name)).unwrap_or_default();
    format!("{name}T+ {:.1} s · ALT {alt} · {speed} · M {mach:.2}{phase}", t.max(0.0))
}
