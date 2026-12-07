//! The per-phase breakdown of a flight (the Table view): each body's trajectory cut at its events into boost, coast, free fall
//! and one phase under each canopy, with the speed, altitude and drift of each.

use bowshock_sim::{EventKind, FlightResult, Sample, Trajectory};

/// Phases shorter than this (s) are left out: two events at the same instant.
const MIN_PHASE: f64 = 1e-6;
/// Events this close (s) open one phase, named by the one that outranks the others (a drogue fired a step after apogee).
const MERGE: f64 = 0.05;

/// One phase of a body's flight. SI: s, m/s, m.
#[derive(Debug, Clone, PartialEq)]
pub struct PhaseRow {
    /// `Boost`, `Coast`, `Free fall`, `Under Main`...
    pub name: String,
    /// When it begins and ends.
    pub from: f64,
    pub to: f64,
    /// The speed as it begins, as it ends and the most it reaches.
    pub v_start: f64,
    pub v_end: f64,
    pub v_max: f64,
    /// The altitude above the ground as it begins and ends.
    pub alt_start: f64,
    pub alt_end: f64,
    /// How far it carries the body over the ground: east, north.
    pub drift: [f64; 2],
}

/// The phases of one body: the flight's own, or one it dropped or released.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyBreakdown {
    pub body: String,
    pub rows: Vec<PhaseRow>,
    /// Where the body lands from the pad: east, north (m).
    pub landing: [f64; 2],
}

/// The phases of `result`: the flight's own body first, then one per dropped stage and released body. A branch's table starts at
/// the pad: a `Stacked` row (taken from the flight's own track) covers its ride up to the separation.
pub fn breakdown(result: &FlightResult) -> Vec<BodyBreakdown> {
    let mut out = vec![BodyBreakdown { body: result.summary.body.clone(), rows: phases(&result.trajectory, false), landing: landing(&result.trajectory) }];
    out.extend(result.branches.iter().map(|b| {
        let tumbles = !b.trajectory.events.iter().any(|e| matches!(e.kind, EventKind::Deploy(_)));
        let mut rows: Vec<PhaseRow> = stacked(&result.trajectory, b.trajectory.samples.first().map_or(b.start, |s| s.t)).into_iter().collect();
        rows.extend(phases(&b.trajectory, tumbles));
        BodyBreakdown { body: b.name.clone(), rows, landing: landing(&b.trajectory) }
    }));
    out
}

/// The ride of a dropped body on the flight's own `main` track from launch to its separation at `to`; `None` for a separation at launch.
fn stacked(main: &Trajectory, to: f64) -> Option<PhaseRow> {
    let samples = &main.samples;
    let from = samples.first()?.t;
    if to - from < MIN_PHASE {
        return None;
    }
    Some(row(samples, "Stacked".to_string(), from, to))
}

/// The phase `name` of `samples` from `from` to `to`.
fn row(samples: &[Sample], name: String, from: f64, to: f64) -> PhaseRow {
    let (a, b) = (nearest(samples, from), nearest(samples, to));
    let (i0, i1) = (a.min(b), a.max(b));
    let v_max = samples[i0..=i1].iter().map(|s| s.speed).fold(0.0, f64::max);
    let (s0, s1): (&Sample, &Sample) = (&samples[a], &samples[b]);
    PhaseRow {
        name,
        from,
        to,
        v_start: s0.speed,
        v_end: s1.speed,
        v_max,
        alt_start: s0.altitude,
        alt_end: s1.altitude,
        drift: [s1.position[0] - s0.position[0], s1.position[1] - s0.position[1]],
    }
}

/// Where the trajectory ends over the ground (east, north).
fn landing(trajectory: &Trajectory) -> [f64; 2] {
    trajectory.samples.last().map_or([0.0; 2], |s| [s.position[0], s.position[1]])
}

/// What opens a phase, in the order that names a phase when several happen at once: an ignition outranks the burnout it
/// follows, a deployment the apogee it happens at, a separation the burnout it comes with.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Opens {
    Ignition,
    Deploy(String),
    Apogee,
    Separation,
    Burnout,
}

/// The phases of one trajectory; `tumbles` names its fall after apogee `Tumble` (a dropped stage with no recovery device).
fn phases(trajectory: &Trajectory, tumbles: bool) -> Vec<PhaseRow> {
    let samples = &trajectory.samples;
    let (Some(first), Some(last)) = (samples.first(), samples.last()) else { return Vec::new() };
    let start = first.t;
    let end = trajectory.events.iter().find(|e| e.kind == EventKind::Landing).map_or(last.t, |e| e.t);
    let burnouts = trajectory.events.iter().filter(|e| e.kind == EventKind::Burnout).count();
    let powered = trajectory.events.iter().any(|e| e.kind == EventKind::Ignition && e.t <= start + MIN_PHASE)
        || trajectory.events.iter().find(|e| matches!(e.kind, EventKind::Burnout | EventKind::Apogee)).is_some_and(|e| e.kind == EventKind::Burnout);
    // A track without a recorded apogee (a dropped stage's) peaks at its highest sample, when that is inside the flight.
    let peak = if trajectory.events.iter().any(|e| e.kind == EventKind::Apogee) {
        None
    } else {
        samples.iter().max_by(|a, b| a.altitude.total_cmp(&b.altitude)).map(|s| s.t)
    };
    // The boundaries inside the flight, each with what opens the phase after it.
    let mut bounds: Vec<(f64, Opens)> = trajectory
        .events
        .iter()
        .filter(|e| e.t > start + MIN_PHASE && e.t < end - MIN_PHASE)
        .filter_map(|e| {
            let opens = match &e.kind {
                EventKind::Ignition => Opens::Ignition,
                EventKind::Burnout => Opens::Burnout,
                EventKind::Apogee => Opens::Apogee,
                EventKind::Separation => Opens::Separation,
                EventKind::Deploy(name) => Opens::Deploy(name.clone()),
                _ => return None,
            };
            Some((e.t, opens))
        })
        .chain(peak.filter(|t| *t > start + MIN_PHASE && *t < end - MIN_PHASE).map(|t| (t, Opens::Apogee)))
        .collect();
    bounds.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    // A cluster of events opens one phase at its first instant, named by its highest-ranking event.
    let mut merged: Vec<(f64, Opens)> = Vec::with_capacity(bounds.len());
    for (t, opens) in bounds {
        match merged.last_mut() {
            Some(kept) if t - kept.0 < MERGE => {
                if opens < kept.1 {
                    kept.1 = opens;
                }
            }
            _ => merged.push((t, opens)),
        }
    }
    let bounds = merged;

    let mut boosts = 0;
    let boost = |boosts: &mut usize| {
        *boosts += 1;
        if burnouts > 1 {
            format!("Boost {boosts}")
        } else {
            "Boost".to_string()
        }
    };
    let mut canopy = false;
    let mut opened: Vec<(f64, String)> = vec![(start, if powered { boost(&mut boosts) } else { "Coast".to_string() })];
    for (t, opens) in bounds {
        let name = match opens {
            Opens::Ignition => boost(&mut boosts),
            Opens::Burnout => "Coast".to_string(),
            // Under a canopy already, the apogee goes by within the phase.
            Opens::Apogee if canopy => continue,
            Opens::Apogee if tumbles => "Tumble".to_string(),
            Opens::Apogee => "Free fall".to_string(),
            Opens::Separation => "Coast (separated)".to_string(),
            Opens::Deploy(name) => {
                canopy = true;
                format!("Under {name}")
            }
        };
        opened.push((t, name));
    }

    let mut rows = Vec::with_capacity(opened.len());
    for (i, (from, name)) in opened.iter().enumerate() {
        let to = opened.get(i + 1).map_or(end, |next| next.0);
        if to - from >= MIN_PHASE {
            rows.push(row(samples, name.clone(), *from, to));
        }
    }
    rows
}

/// The index of the sample nearest `t` (events are recorded as samples, so a boundary falls on one).
fn nearest(samples: &[Sample], t: f64) -> usize {
    let i = samples.partition_point(|s| s.t < t);
    if i == 0 {
        0
    } else if i >= samples.len() {
        samples.len() - 1
    } else if (samples[i].t - t).abs() < (t - samples[i - 1].t).abs() {
        i
    } else {
        i - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_sim::{Branch, BranchKind, Event, Summary};

    fn event(t: f64, kind: EventKind) -> Event {
        Event { t, kind, altitude: 0.0, stage: Some(0) }
    }

    /// A flight sampled every second: boost to 2 s, coast to apogee at 10 s, free fall to 12 s, under the main to the landing at 60 s,
    /// drifting east and north as it goes.
    pub fn flight() -> FlightResult {
        let samples: Vec<Sample> = (0..=60)
            .map(|i| {
                let t = i as f64;
                let altitude = if t <= 10.0 { 50.0 * t } else { 500.0 * (60.0 - t) / 50.0 };
                Sample { t, altitude, speed: (t - 10.0).abs() * 3.0, position: [2.0 * t, -0.5 * t * t / 60.0, altitude], ..Sample::default() }
            })
            .collect();
        let landing = [samples[60].position[0], samples[60].position[1]];
        let events = vec![
            event(0.0, EventKind::Ignition),
            event(0.3, EventKind::RailExit),
            event(2.0, EventKind::Burnout),
            event(10.0, EventKind::Apogee),
            event(12.0, EventKind::Deploy("Main".into())),
            event(60.0, EventKind::Landing),
        ];
        let summary = Summary { flight_time: 60.0, landing_position: landing, body: "Rocket".into(), ..Summary::default() };
        FlightResult { trajectory: Trajectory { samples, events }, summary, ..FlightResult::default() }
    }

    #[test]
    fn a_single_stage_flight_breaks_into_boost_coast_free_fall_and_the_canopy() {
        let result = flight();
        let bodies = breakdown(&result);
        assert_eq!(bodies.len(), 1);
        let rows = &bodies[0].rows;
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Boost", "Coast", "Free fall", "Under Main"]);
        // The phases cover the flight from launch to landing, end to end.
        let duration: f64 = rows.iter().map(|r| r.to - r.from).sum();
        assert!((duration - 60.0).abs() < 1e-9);
        // Their drifts add up to where it lands.
        let drift = rows.iter().fold([0.0; 2], |acc, r| [acc[0] + r.drift[0], acc[1] + r.drift[1]]);
        let landing = result.summary.landing_position;
        assert!((drift[0] - landing[0]).abs() < 1e-6 && (drift[1] - landing[1]).abs() < 1e-6, "{drift:?} vs {landing:?}");
        assert_eq!((rows[1].v_start, rows[1].v_end, rows[1].alt_end), (24.0, 0.0, 500.0));
        assert_eq!(rows[3].v_max, 150.0);
    }

    #[test]
    fn a_drogue_at_apogee_names_the_phase_and_staging_numbers_the_boosts() {
        let mut result = flight();
        let events = &mut result.trajectory.events;
        events.retain(|e| e.kind != EventKind::Deploy("Main".into()));
        events.extend([
            // Fired a step after apogee: the apogee opens no phase of its own.
            event(10.001, EventKind::Deploy("Drogue".into())),
            event(30.0, EventKind::Deploy("Main".into())),
            event(4.0, EventKind::Burnout),
            event(3.0, EventKind::Ignition),
        ]);
        let names: Vec<String> = breakdown(&result)[0].rows.iter().map(|r| r.name.clone()).collect();
        assert_eq!(names, ["Boost 1", "Coast", "Boost 2", "Coast", "Under Drogue", "Under Main"]);
    }

    /// The vector sum of the rows' drifts and the sum of their durations.
    fn totals(rows: &[PhaseRow]) -> ([f64; 2], f64) {
        (rows.iter().fold([0.0; 2], |acc, r| [acc[0] + r.drift[0], acc[1] + r.drift[1]]), rows.iter().map(|r| r.to - r.from).sum())
    }

    /// A two-stage flight: the booster burns to 2 s and separates at 3 s, the sustainer lights at 4 s and burns to 6 s, apogee at
    /// 10 s, the main at 12 s, landing at 60 s; the booster, dropped at 3 s, peaks at 5 s and tumbles down to land at 30 s.
    fn two_stage() -> FlightResult {
        let mut result = flight();
        result.trajectory.events = vec![
            event(0.0, EventKind::Ignition),
            event(0.3, EventKind::RailExit),
            event(2.0, EventKind::Burnout),
            event(3.0, EventKind::Separation),
            event(4.0, EventKind::Ignition),
            event(6.0, EventKind::Burnout),
            event(10.0, EventKind::Apogee),
            event(12.0, EventKind::Deploy("Main".into())),
            event(60.0, EventKind::Landing),
        ];
        let sep = result.trajectory.samples[3];
        let top = sep.altitude + 40.0;
        let samples: Vec<Sample> = (3..=30)
            .map(|i| {
                let t = i as f64;
                let altitude = if t <= 5.0 { sep.altitude + 20.0 * (t - 3.0) } else { top * (30.0 - t) / 25.0 };
                Sample {
                    t,
                    altitude,
                    speed: 1.0 + t,
                    position: [sep.position[0] + 3.0 * (t - 3.0), sep.position[1] - (t - 3.0), altitude],
                    ..Sample::default()
                }
            })
            .collect();
        let trajectory = Trajectory { samples, events: vec![event(3.0, EventKind::Separation), event(30.0, EventKind::Landing)] };
        result.branches = vec![Branch { kind: BranchKind::Stage, name: "Booster".into(), start: 3.0, trajectory, ..Branch::default() }];
        result
    }

    #[test]
    fn a_two_stage_flight_numbers_the_boosts_and_the_booster_table_starts_at_the_pad() {
        let result = two_stage();
        let bodies = breakdown(&result);
        assert_eq!(bodies.len(), 2);
        let names = |b: &BodyBreakdown| b.rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&bodies[0]), ["Boost 1", "Coast", "Coast (separated)", "Boost 2", "Coast", "Free fall", "Under Main"]);
        assert_eq!(names(&bodies[1]), ["Stacked", "Coast", "Tumble"]);
        assert_eq!((bodies[1].rows[1].from, bodies[1].rows[2].from), (3.0, 5.0));
        // Both tables cover their body's flight from the pad: the drifts add up to where it lands, the durations to when.
        for (body, end) in bodies.iter().zip([60.0, 30.0]) {
            let (drift, duration) = totals(&body.rows);
            assert!((duration - end).abs() < 1e-9, "{}: {duration}", body.body);
            assert!((drift[0] - body.landing[0]).abs() < 1e-6 && (drift[1] - body.landing[1]).abs() < 1e-6, "{}: {drift:?} vs {:?}", body.body, body.landing);
        }
    }

    #[test]
    fn a_booster_under_its_own_canopy_falls_free_then_descends_under_it() {
        let mut result = two_stage();
        result.branches[0].trajectory.events.push(event(8.0, EventKind::Deploy("Booster chute".into())));
        let names: Vec<String> = breakdown(&result)[1].rows.iter().map(|r| r.name.clone()).collect();
        assert_eq!(names, ["Stacked", "Coast", "Free fall", "Under Booster chute"]);
    }

    #[test]
    fn the_two_stage_example_tables_cover_each_body_from_the_pad_to_its_landing() {
        use bowshock_sim::from_model::{sim_input, Phase};
        let rocket = bowshock_model::Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/two_stage.bowshock")).unwrap();
        let input = sim_input(&rocket, &bowshock_motors::MotorDb::bundled(), Phase::Full, bowshock_sim::Launch::default()).expect("the example flies");
        let result = bowshock_sim::simulate(&input);
        let bodies = breakdown(&result);
        assert!(bodies.len() >= 2, "the booster is dropped");
        let names: Vec<&str> = bodies[0].rows.iter().map(|r| r.name.as_str()).collect();
        assert!(names.contains(&"Boost 1") && names.contains(&"Boost 2"), "{names:?}");
        let booster: Vec<&str> = bodies[1].rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(booster.first(), Some(&"Stacked"), "{booster:?}");
        assert!(booster.len() >= 3, "{booster:?}");
        let ends = std::iter::once(result.summary.flight_time).chain(result.branches.iter().map(|b| b.summary.flight_time));
        for (body, end) in bodies.iter().zip(ends) {
            let (drift, duration) = totals(&body.rows);
            assert!((duration - end).abs() < 1e-6, "{}: {duration} vs {end}", body.body);
            assert!((drift[0] - body.landing[0]).abs() < 1e-6 && (drift[1] - body.landing[1]).abs() < 1e-6, "{}: {drift:?} vs {:?}", body.body, body.landing);
        }
    }
}
