//! Turns finished runs into what the centre and right columns draw: the linked plots (any data sources, one or several flights
//! overlaid) with the reference flight's events, and the ground tracks.

mod curves;
mod group;
#[cfg(test)]
mod tests;

pub use group::group_with;

use bowshock_sim::{Event, EventKind, FlightResult, Sample};

use crate::simulate::channels::{self, Channel};
use crate::simulate::flight::Run;
use crate::simulate::maps::MapSite;
use bowshock_app_core::flight::Spec;
use bowshock_model::{PlotLayout, PlotX};
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::ground_track::{GroundTrack, Track, TrackPoint, Wind};
use bowshock_ui::widgets::plot::{Axis, EventMark, EventRole, Phase, SeriesColor};

/// A flight on show: its name, colour role and run.
#[derive(Debug, Clone, Copy)]
pub struct Entry<'a> {
    /// The flight's name.
    pub name: &'a str,
    /// The ticked flight's slot colour `Series(1..=4)`; `Ink` draws a lone flight in its sources' own colours.
    pub color: SeriesColor,
    /// Its run.
    pub run: &'a Run,
}

/// The event marks of `result`, named as the kit's timeline: `Rail exit`, `Burnout`, `Apogee` (accent), the deployments by
/// the recovery device's name, `Landing`. The first ignition (t = 0) is not marked; later stages' ignitions and separations are.
pub fn events(result: &FlightResult) -> Vec<EventMark> {
    let stages = result.trajectory.events.iter().filter(|e| e.kind == EventKind::Burnout).count();
    let mut marks = Vec::new();
    for e in &result.trajectory.events {
        let numbered = |name: &str| match e.stage {
            Some(s) if stages > 1 => format!("{name} {}", s + 1),
            _ => name.to_string(),
        };
        let mark = match &e.kind {
            EventKind::Ignition if e.t <= 1e-9 => continue,
            EventKind::Ignition => EventMark::new(e.t, numbered("Ignition")).role(EventRole::Ignition),
            EventKind::IgnitionInhibited => EventMark::new(e.t, "No ignition (tilt)").role(EventRole::IgnitionInhibited),
            EventKind::RailExit => EventMark::new(e.t, "Rail exit").role(EventRole::RailExit),
            EventKind::Burnout => EventMark::new(e.t, numbered("Burnout")).role(EventRole::Burnout),
            EventKind::Separation => EventMark::new(e.t, numbered("Separation")).role(EventRole::Separation),
            EventKind::Apogee => EventMark::new(e.t, "Apogee").role(EventRole::Apogee),
            EventKind::Deploy(name) => EventMark::new(e.t, name.clone()).role(EventRole::Deploy),
            EventKind::Landing => EventMark::new(e.t, "Landing").role(EventRole::Landing),
        };
        marks.push(mark);
    }
    marks
}

/// The phase bars of the events strip: propulsion from the first ignition to the last burnout, recovery from the first
/// deployment to landing.
pub fn phases(result: &FlightResult) -> Vec<Phase> {
    let ev = &result.trajectory.events;
    phase_bars(ev, 0.0, ev.iter().find(|e| e.kind == EventKind::Landing).map_or(result.summary.flight_time, |e| e.t))
}

/// The phase bars of a body flying from `start` to `end` with the events `ev`: propulsion from `start` to the last burnout,
/// recovery from the first deployment to `end`.
fn phase_bars(ev: &[Event], start: f64, end: f64) -> Vec<Phase> {
    let burnout = ev.iter().filter(|e| e.kind == EventKind::Burnout).map(|e| e.t).fold(f64::NAN, f64::max);
    let deploy = ev.iter().filter(|e| matches!(e.kind, EventKind::Deploy(_))).map(|e| e.t).fold(f64::NAN, f64::min);
    let mut bars = Vec::new();
    if burnout.is_finite() {
        bars.push(Phase { from: start, to: burnout, color: SeriesColor::Propulsion });
    }
    if deploy.is_finite() {
        bars.push(Phase { from: deploy, to: end, color: SeriesColor::Recovery });
    }
    bars
}

/// The channel an x choice reads (`None` for time, which is every sample's own `t`).
pub fn x_channel(x: PlotX) -> Option<&'static Channel> {
    match x {
        PlotX::Time => None,
        PlotX::Altitude => channels::find("altitude"),
        PlotX::Mach => channels::find("mach"),
        PlotX::Distance => channels::find("ground_distance"),
    }
}

/// The selector's word for an x choice (short: it shares the header row with the zoom readout and the presets).
pub fn x_label(x: PlotX) -> &'static str {
    match x {
        PlotX::Time => "Time",
        PlotX::Altitude => "Alt",
        PlotX::Mach => "Mach",
        PlotX::Distance => "Dist",
    }
}

/// The channel the plots of `layout` read along x: its [`PlotLayout::x_key`] when that is a known source, else the [`PlotX`]
/// choice's (`None` for time).
pub fn x_source(layout: &PlotLayout) -> Option<&'static Channel> {
    match &layout.x_key {
        Some(key) => channels::find(key),
        None => x_channel(layout.x),
    }
}

pub(super) fn plot_x_at(samples: &[Sample], layout: &PlotLayout, units: UnitSystem, time: f64) -> Option<f64> {
    let Some(source) = x_source(layout) else { return Some(time) };
    let unit = source.unit(units);
    (!samples.is_empty()).then(|| curves::x_at(samples, Some((source, &unit)), time))
}

pub(super) fn flight_time_at(samples: &[Sample], layout: &PlotLayout, units: UnitSystem, x: f64) -> Option<f64> {
    let Some(source) = x_source(layout) else { return Some(x) };
    curves::time_at(samples, source, &source.unit(units), x)
}

/// The shared x axis of `layout` in `units` (time in s, Mach bare, lengths in the altitude family's unit, any other source by its
/// name in its own unit).
fn x_axis(layout: &PlotLayout, units: UnitSystem) -> Axis {
    match x_source(layout) {
        None => Axis::time(),
        Some(c) if c.key == "mach" => Axis::mach(),
        Some(c) => {
            let label = match (&layout.x_key, layout.x) {
                (Some(_), _) => c.label,
                (None, PlotX::Altitude) => "Altitude",
                (None, _) => "Distance",
            };
            Axis { label: label.into(), unit: c.unit(units).symbol.to_string(), prefix: String::new(), decimals: 0 }
        }
    }
}

/// The wind of `spec` as the ground track draws it.
pub fn wind(spec: &Spec) -> Wind {
    Wind { speed: spec.wind_speed, from_deg: spec.wind_from.to_degrees().rem_euclid(360.0) }
}

/// The ground tracks of `entries` (metres from the pad), north up, with the reference flight's wind and field radius: one per
/// flight, in order, then one per dropped stage of each flight (its [`Track::dropped`], pointing at its flight's track).
pub fn ground(entries: &[Entry], reference: usize, units: UnitSystem) -> GroundTrack {
    let Some(reference) = entries.get(reference).or(entries.first()) else { return GroundTrack::default() };
    let points = |samples: &[Sample]| -> Vec<TrackPoint> {
        samples.iter().map(|s| TrackPoint { t: s.t, east: s.position[0], north: s.position[1], alt: s.altitude }).collect()
    };
    let mut tracks: Vec<Track> = entries.iter().map(|e| Track::new(e.color, points(&e.run.result.trajectory.samples))).collect();
    for (i, e) in entries.iter().enumerate() {
        for b in &e.run.result.branches {
            tracks.push(Track::dropped(e.color, points(&b.trajectory.samples), b.name.clone(), i));
        }
    }
    let shared_site = MapSite::of(entries.iter().map(|e| e.run)) != Some(MapSite::Mixed);
    GroundTrack { tracks, wind: shared_site.then(|| wind(&reference.run.spec)), field_radius: shared_site.then_some(reference.run.spec.field_radius), units }
}
