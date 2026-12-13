use std::sync::Arc;
use std::time::Duration;

use bowshock_sim::{Branch, Event, EventKind, FlightResult, Sample, Summary, Trajectory, G0};

use crate::simulate::flight::Run;
use bowshock_app_core::flight::Spec;
use bowshock_model::{PlotLayout, PlotPanel, PlotX};
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::plot::{EventRole, LabelAt, LineStyle, Panel, PlotGroup, Series, SeriesColor, Tag};

use super::curves::{crossings, monotone_runs, phase_key, Stretch};
use super::{events, flight_time_at, ground, group_with, phases, plot_x_at, Entry};

fn group(entries: &[Entry], reference: usize, system: UnitSystem, layout: &PlotLayout, min_margin: f64) -> Option<PlotGroup> {
    group_with(entries, reference, system, layout, min_margin, true)
}

fn sample(t: f64, alt: f64, vz: f64) -> Sample {
    Sample {
        t,
        position: [t, 0.5 * t, alt],
        velocity: [0.0, 0.0, vz],
        altitude: alt,
        vertical_velocity: vz,
        speed: vz.abs(),
        mach: 0.1,
        acceleration: 1.0,
        vertical_acceleration: -G0,
        mass: 1.0,
        stability_margin: 2.0,
        cg: 0.7,
        cp: 0.85,
        thrust: 50.0 * t,
        drag: 2.0 * t,
        ..Sample::default()
    }
}

fn run() -> Run {
    let event = |t, kind| Event { t, kind, altitude: 0.0, stage: Some(0) };
    let result = FlightResult {
        trajectory: Trajectory {
            samples: vec![sample(0.0, 0.0, 0.0), sample(5.0, 300.0, 0.0), sample(10.0, 0.0, -20.0)],
            events: vec![
                event(0.0, EventKind::Ignition),
                event(0.3, EventKind::RailExit),
                event(1.6, EventKind::Burnout),
                event(5.0, EventKind::Apogee),
                event(6.0, EventKind::Deploy("Parachute".into())),
                event(10.0, EventKind::Landing),
            ],
        },
        summary: Summary { flight_time: 10.0, ..Summary::default() },
        branches: Vec::new(),
    };
    Run {
        spec: Spec::default(),
        revision: 0,
        vehicle_revision: 0,
        terrain: None,
        flat_ground: false,
        result: Arc::new(result),
        took: Duration::ZERO,
        dt: 0.001,
        delay: 4.4,
        times: crate::simulate::flight::Times::default(),
        ticket: 0,
        notices: Vec::new(),
        band: None,
        band_running: false,
    }
}

#[test]
fn plot_x_roundtrips_only_where_it_names_one_flight_time() {
    let mut samples = [0.2, 1.0, 0.4].into_iter().enumerate().map(|(i, mach)| Sample { t: 2.0 * i as f64, mach, ..Sample::default() }).collect::<Vec<_>>();
    let units = UnitSystem::default();
    let layout = PlotLayout { x: PlotX::Mach, ..PlotLayout::default() };
    let x = plot_x_at(&samples, &layout, units, 0.25).unwrap();
    assert!((x - 0.3).abs() < 1e-12);
    assert!((flight_time_at(&samples, &layout, units, x).unwrap() - 0.25).abs() < 1e-12);
    assert_eq!(flight_time_at(&samples, &layout, units, 1.0), Some(2.0));
    assert_eq!(flight_time_at(&samples, &layout, units, 0.7), None);
    samples[2].mach = 1.0;
    assert_eq!(flight_time_at(&samples, &layout, units, 1.0), None);
    let time = PlotLayout::default();
    let x = plot_x_at(&samples, &time, units, 3.0).unwrap();
    assert_eq!(flight_time_at(&samples, &time, units, x), Some(3.0));
}

#[test]
fn events_follow_the_timeline_order_and_apogee_is_the_accent() {
    let run = run();
    let marks = events(&run.result);
    let names: Vec<&str> = marks.iter().map(|m| m.label.as_str()).collect();
    assert_eq!(names, ["Rail exit", "Burnout", "Apogee", "Parachute", "Landing"]);
    assert!(marks.iter().all(|m| m.is_key() == (m.label == "Apogee")));
    let bars = phases(&run.result);
    assert_eq!((bars[0].from, bars[0].to), (0.0, 1.6));
    assert_eq!((bars[1].from, bars[1].to), (6.0, 10.0));
}

#[test]
fn a_curve_that_doubles_back_in_x_is_cut_into_monotone_pieces() {
    // Altitude up to 300 m at t = 5 and back down: the ascent and the reversed descent, sharing the apogee sample.
    let curve = [(0.0, 0.0, 0.0), (2.5, 150.0, 40.0), (5.0, 300.0, 0.0), (7.5, 150.0, -20.0), (10.0, 0.0, -20.0)];
    let runs = monotone_runs(&curve, 1.0, 5.0);
    assert_eq!(runs.len(), 2);
    let phase = |s: &str| s.to_string();
    assert_eq!(runs[0], Stretch { points: vec![(0.0, 0.0), (150.0, 40.0), (300.0, 0.0)], phase: phase("ascent"), descent: false });
    assert_eq!(runs[1], Stretch { points: vec![(0.0, -20.0), (150.0, -20.0), (300.0, 0.0)], phase: phase("descent"), descent: true });
    // A monotone x (time-like) is one piece; a held x does not cut.
    let flat = [(0.0, 0.0, 1.0), (1.0, 1.0, 2.0), (2.0, 1.0, 3.0), (3.0, 2.0, 4.0)];
    assert_eq!(monotone_runs(&flat, 0.0, 10.0).len(), 1);
    assert!(monotone_runs(&[], 0.0, 0.0).is_empty());
}

#[test]
fn the_key_uses_the_phase_names_of_the_curve_pieces() {
    // Burnout known: the solid line is boost/coast, as the hover rows and the end labels name it.
    let curve = [(0.0, 0.0, 0.0), (1.0, 0.5, 1.0), (3.0, 0.2, 2.0), (5.0, 0.01, 3.0), (6.0, 0.1, 4.0)];
    let panel_of = |burnout: f64| {
        monotone_runs(&curve, burnout, 5.0).into_iter().fold(Panel::new("Altitude", "m"), |p, r| {
            let style = if r.descent { LineStyle::Dashed } else { LineStyle::Solid };
            p.with(Series::new(format!("Altitude · {}", r.phase), r.points).style(style))
        })
    };
    let key = phase_key(&panel_of(1.0)).unwrap();
    assert_eq!(key.iter().map(|(_, w)| w.as_str()).collect::<Vec<_>>(), ["boost/coast", "descent"]);
    // No burnout event: the ascent is one piece, named ascent everywhere.
    assert_eq!(monotone_runs(&curve, 0.0, 5.0)[0].phase, "ascent");
    let key = phase_key(&panel_of(0.0)).unwrap();
    assert_eq!(key.iter().map(|(_, w)| w.as_str()).collect::<Vec<_>>(), ["ascent", "descent"]);
}

#[test]
fn mach_pieces_are_named_by_phase_and_never_twice() {
    // Mach up in boost, down in coast to apogee, then up, down and up again under the chute: the repeats are numbered.
    let curve = [(0.0, 0.0, 0.0), (1.0, 0.5, 1.0), (3.0, 0.2, 2.0), (5.0, 0.01, 3.0), (6.0, 0.1, 4.0), (8.0, 0.05, 5.0), (9.0, 0.06, 6.0)];
    let runs = monotone_runs(&curve, 1.0, 5.0);
    let names: Vec<&str> = runs.iter().map(|r| r.phase.as_str()).collect();
    assert_eq!(names, ["boost", "coast", "descent", "descent 2", "descent 3"]);
    assert!(runs.iter().all(|r| r.descent == r.phase.starts_with("descent")));
    // Only pieces whose x range holds the cursor have a value there (the hover lists those).
    let series: Vec<Series> = runs.into_iter().map(|r| Series::new(r.phase, r.points)).collect();
    let at = |x: f64| series.iter().filter(|s| s.value_at(x).is_some()).map(|s| s.name.as_str()).collect::<Vec<_>>();
    assert_eq!(at(0.3), ["boost", "coast"]);
    assert_eq!(at(0.08), ["boost", "coast", "descent", "descent 2"]);
}

#[test]
fn against_altitude_the_descent_is_dashed_and_events_sit_at_their_altitude() {
    let run = run();
    let entries = [Entry { name: "Nominal", color: SeriesColor::Ink, run: &run }];
    let layout = PlotLayout { x: PlotX::Altitude, ..layout(&[&["vertical_velocity"]]) };
    let g = group(&entries, 0, UnitSystem::M_KG_S, &layout, 1.0).unwrap();
    assert_eq!(g.x.label, "Altitude");
    assert_eq!(g.x.unit, "m");
    let series = &g.panels[0].series;
    assert_eq!(series.len(), 2);
    assert_eq!((series[0].style, series[1].style), (LineStyle::Solid, LineStyle::Dashed));
    assert_eq!(series[1].name, "Vertical velocity · descent");
    assert_eq!(g.x_extent(), (0.0, 300.0));
    let apogee = g.events.iter().find(|m| m.label == "Apogee").unwrap();
    // The pieces are named in place at their ends and a compact key names the line styles.
    assert_eq!(
        series.iter().map(|s| (s.label, s.label_text.as_deref())).collect::<Vec<_>>(),
        [(Some(LabelAt::End), Some("ascent")), (Some(LabelAt::End), Some("descent"))]
    );
    assert_eq!(g.panels[0].key.len(), 2);
    assert!((apogee.x - 300.0).abs() < 1e-9);
    assert!(g.events.iter().all(|m| m.label != "Landing") && g.phases.is_empty() && !g.timeline);
    // In imperial the axis is in feet.
    let g = group(&entries, 0, UnitSystem::FT_LB_S, &layout, 1.0).unwrap();
    assert_eq!(g.x.unit, "ft");
    assert!((g.x_extent().1 - 300.0 / 0.3048).abs() < 1e-6);
}

#[test]
fn a_panel_whose_source_is_the_x_quantity_is_not_drawn_and_ambiguous_events_are_not_marked() {
    let run = run();
    let entries = [Entry { name: "Nominal", color: SeriesColor::Ink, run: &run }];
    let layout = PlotLayout { x: PlotX::Altitude, ..layout(&[&["altitude"], &["vertical_velocity"]]) };
    let g = group(&entries, 0, UnitSystem::M_KG_S, &layout, 1.0).unwrap();
    assert_eq!(g.panels.len(), 1);
    assert_eq!(g.panels[0].title, "Vertical velocity");
    // Burnout (t = 1.6, 96 m on the way up) is passed again on the way down: no single place on the axis.
    assert!(g.events.iter().all(|m| m.label != "Burnout"));
    assert!(g.events.iter().any(|m| m.label == "Apogee"));
    assert_eq!(crossings(&[0.0, 300.0, 0.0], 100.0), 2);
    assert_eq!(crossings(&[0.0, 1.0, 2.0], 1.0), 1);
}

#[test]
fn a_lone_flight_is_ink_and_a_comparison_labels_the_first_plot_and_keeps_the_reference_events() {
    let r = run();
    let one = [Entry { name: "Nominal", color: SeriesColor::Ink, run: &r }];
    let g = group(&one, 0, UnitSystem::MM_G_S, &PlotLayout::default(), 1.0).unwrap();
    assert_eq!(g.panels.len(), 3);
    assert_eq!(g.panels[0].unit, "m");
    assert!(g.panels[0].series[0].label.is_none() && g.right_margin == 0.0);
    assert!(g.panels[0].series[0].color == SeriesColor::Ink && g.panels[0].zero_base);
    assert_eq!(g.x_extent(), (0.0, 10.0));
    // Acceleration is in g: -g reads -1.
    assert!((g.panels[2].series[0].points[1].1 + 1.0).abs() < 1e-12);
    // Every panel is editable: its title picks, and only the ends cannot move further.
    let editors: Vec<_> = g.panels.iter().map(|p| p.editor.clone().unwrap()).collect();
    assert!(!editors[0].can_up && editors[0].can_down && editors[1].can_up && editors[1].can_down && editors[2].can_up && !editors[2].can_down);
    assert!(editors.iter().all(|e| e.can_add && e.can_remove));

    let two = [one[0], Entry { name: "Windy", color: SeriesColor::Series(2), run: &r }];
    let g = group(&two, 1, UnitSystem::MM_G_S, &PlotLayout::default(), 1.0).unwrap();
    assert!(g.panels.iter().all(|p| p.series.iter().all(|s| s.label.is_none())));
    assert!(g.right_margin == 0.0 && g.panels[1].tag == Tag::Auto);
    assert!(g.events.iter().all(|m| m.label != "Landing"));
    assert_eq!(g.panels[0].series[1].color, SeriesColor::Series(2));
}

#[test]
fn imperial_systems_plot_feet() {
    let r = run();
    let e = [Entry { name: "n", color: SeriesColor::Ink, run: &r }];
    let g = group(&e, 0, UnitSystem::FT_LB_S, &PlotLayout::default(), 1.0).unwrap();
    assert_eq!((g.panels[0].unit.as_str(), g.panels[1].unit.as_str()), ("ft", "ft/s"));
    assert!((g.panels[0].series[0].points[1].1 - 300.0 / 0.3048).abs() < 1e-9);
}

#[test]
fn every_axis_uses_the_unit_of_its_family_in_a_mixed_set() {
    use bowshock_ui::units::Family;
    let r = run();
    let e = [Entry { name: "n", color: SeriesColor::Ink, run: &r }];
    // Altitude in km, speeds in mph, stations in inches, mass in kg: each panel and the x axis follow their own family.
    let set = UnitSystem::MM_G_S.with(Family::Distance, "km").with(Family::Velocity, "mph").with(Family::Length, "in").with(Family::Mass, "kg");
    let g = group(&e, 0, set, &layout(&[&["altitude"], &["vertical_velocity"], &["cg_station"], &["mass"]]), 1.0).unwrap();
    let units: Vec<&str> = g.panels.iter().map(|p| p.unit.as_str()).collect();
    assert_eq!(units, ["km", "mph", "in", "kg"]);
    assert!((g.panels[0].series[0].points[1].1 - 0.3).abs() < 1e-9);
    let against_altitude = PlotLayout { x: PlotX::Altitude, ..layout(&[&["vertical_velocity"]]) };
    assert_eq!(group(&e, 0, set, &against_altitude, 1.0).unwrap().x.unit, "km");
}

fn layout(panels: &[&[&str]]) -> PlotLayout {
    PlotLayout { panels: panels.iter().map(|p| PlotPanel::new(p)).collect(), ..PlotLayout::default() }
}

#[test]
fn a_panel_draws_any_source_in_its_unit_with_one_line_style_per_source() {
    let r = run();
    let e = [Entry { name: "Nominal", color: SeriesColor::Ink, run: &r }];
    let g = group(&e, 0, UnitSystem::MM_G_S, &layout(&[&["thrust", "drag"], &["cg_station", "cp_station"], &["mach"]]), 1.0).unwrap();
    // Force: both lines in N, the first solid and the second dashed, named by source and listed in the legend.
    let force = &g.panels[0];
    assert_eq!((force.title.as_str(), force.unit.as_str()), ("Force", "N"));
    assert_eq!(force.series.iter().map(|s| (s.name.as_str(), s.style)).collect::<Vec<_>>(), [("Thrust", LineStyle::Solid), ("Drag force", LineStyle::Dashed)]);
    assert_eq!(force.series[0].points[2], (10.0, 500.0));
    assert_eq!(force.series[1].points[2], (10.0, 20.0));
    assert_eq!(force.editor.as_ref().unwrap().legend.len(), 2);
    // Stations are millimetres and keep the CG and CP colours of the kit; the panel is anchored at zero.
    let balance = &g.panels[1];
    assert_eq!(balance.unit, "mm");
    assert!((balance.series[0].points[0].1 - 700.0).abs() < 1e-9 && (balance.series[1].points[0].1 - 850.0).abs() < 1e-9);
    assert_eq!((balance.series[0].color, balance.series[1].color), (SeriesColor::Cg, SeriesColor::Cp));
    // Mach has no unit text.
    assert_eq!((g.panels[2].title.as_str(), g.panels[2].unit.as_str()), ("Mach number", ""));
    // The same layout in imperial: stations in inches, forces in lbf.
    let g = group(&e, 0, UnitSystem::IN_OZ_S, &layout(&[&["thrust"], &["cg_station"]]), 1.0).unwrap();
    assert_eq!((g.panels[0].unit.as_str(), g.panels[1].unit.as_str()), ("lbf", "in"));
    assert!((g.panels[1].series[0].points[0].1 - 0.7 / 0.0254).abs() < 1e-9);
}

#[test]
fn overlaid_flights_and_several_sources_combine_colour_by_flight_and_style_by_source() {
    let r = run();
    let a = Entry { name: "Nominal", color: SeriesColor::Series(1), run: &r };
    let b = Entry { name: "Windy", color: SeriesColor::Series(2), run: &r };
    let g = group(&[a, b], 0, UnitSystem::MM_G_S, &layout(&[&["thrust", "drag"]]), 1.0).unwrap();
    let lines: Vec<_> = g.panels[0].series.iter().map(|s| (s.name.as_str(), s.color, s.style)).collect();
    assert_eq!(
        lines,
        [
            ("Nominal · Thrust", SeriesColor::Series(1), LineStyle::Solid),
            ("Nominal · Drag force", SeriesColor::Series(1), LineStyle::Dashed),
            ("Windy · Thrust", SeriesColor::Series(2), LineStyle::Solid),
            ("Windy · Drag force", SeriesColor::Series(2), LineStyle::Dashed),
        ]
    );
    // The legend of the sources is neutral; a comparison draws no per-line labels.
    assert!(g.panels[0].series.iter().all(|s| s.label.is_none()));
    assert!(g.panels[0].editor.as_ref().unwrap().legend.iter().all(|l| l.color == SeriesColor::Muted));
    // One source per panel and two flights: the lines are named by flight.
    let g = group(&[a, b], 0, UnitSystem::MM_G_S, &layout(&[&["mach"]]), 1.0).unwrap();
    assert_eq!(g.panels[0].series.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Nominal", "Windy"]);
}

#[test]
fn ground_tracks_start_at_the_pad_and_carry_the_wind_and_field() {
    let r = run();
    let e = [Entry { name: "n", color: SeriesColor::Ink, run: &r }];
    let g = ground(&e, 0, UnitSystem::MM_G_S);
    assert_eq!(g.tracks.len(), 1);
    assert_eq!((g.tracks[0].points[0].east, g.tracks[0].points[0].north), (0.0, 0.0));
    assert_eq!(g.field_radius, Some(300.0));
    assert!((g.wind.unwrap().from_deg - 250.0).abs() < 1e-9);
    assert!(group(&[], 0, UnitSystem::MM_G_S, &PlotLayout::default(), 1.0).is_none());
    assert!(ground(&[], 0, UnitSystem::MM_G_S).tracks.is_empty());
}

/// The run of `run()` with a booster dropped at 1.6 s that opens a chute at 5 s and lands at 8 s.
fn staged_run() -> Run {
    let mut r = run();
    let event = |t, kind| Event { t, kind, altitude: 0.0, stage: None };
    let booster = Branch {
        name: "Booster".into(),
        kind: Default::default(),
        canopies: Vec::new(),
        stage: 0,
        start: 1.6,
        trajectory: Trajectory {
            samples: vec![sample(1.6, 100.0, 30.0), sample(4.0, 150.0, 0.0), sample(8.0, 0.0, -6.0)],
            events: vec![event(1.6, EventKind::Separation), event(5.0, EventKind::Deploy("Booster chute".into())), event(8.0, EventKind::Landing)],
        },
        summary: bowshock_sim::BranchSummary { flight_time: 8.0, ..Default::default() },
    };
    let mut result = (*r.result).clone();
    result.branches.push(booster);
    r.result = Arc::new(result);
    r
}

#[test]
fn a_dropped_stage_is_a_dashed_line_from_its_separation_named_at_its_end_with_a_strip_row_of_its_own() {
    let r = staged_run();
    let e = [Entry { name: "Nominal", color: SeriesColor::Ink, run: &r }];
    let panels = layout(&[&["altitude"]]);
    let g = group(&e, 0, UnitSystem::MM_G_S, &panels, 1.0).unwrap();
    let series = &g.panels[0].series;
    assert_eq!(series.len(), 2);
    assert_eq!((series[1].name.as_str(), series[1].style), ("Booster", LineStyle::Dashed));
    assert_eq!((series[1].label, series[1].label_text.as_deref()), (Some(LabelAt::End), Some("Booster")));
    assert!(series[0].label.is_none());
    assert_eq!(series[1].points[0], (1.6, 100.0));
    // The strip carries a thin row of its own from the separation to the landing, with its separation, its own apogee (its
    // highest point, 150 m at 4 s), its deployment and its landing, and its recovery phase bar.
    assert_eq!(g.rows.len(), 1);
    let row = &g.rows[0];
    assert_eq!((row.name.as_str(), row.from, row.to), ("Booster", 1.6, 8.0));
    let marks: Vec<_> = row.events.iter().map(|m| (m.label.as_str(), m.x, m.role)).collect();
    assert_eq!(
        marks,
        [
            ("Separation", 1.6, EventRole::Separation),
            ("Apogee", 4.0, EventRole::Apogee),
            ("Booster chute", 5.0, EventRole::Deploy),
            ("Landing", 8.0, EventRole::Landing)
        ]
    );
    assert_eq!(row.phases.iter().map(|p| (p.from, p.to, p.color)).collect::<Vec<_>>(), [(5.0, 8.0, SeriesColor::Recovery)]);
    // Hidden, the plots are what they were without it.
    let off = group_with(&e, 0, UnitSystem::MM_G_S, &panels, 1.0, false).unwrap();
    assert_eq!(off.panels[0].series.len(), 1);
    assert!(off.rows.is_empty());
}

#[test]
fn a_tumbling_boosters_row_names_its_separation_as_the_flights_strip_does_and_has_no_recovery_bar() {
    let mut r = staged_run();
    let mut result = (*r.result).clone();
    // A two-stage flight: the booster burns out, separates at 1.6 s and the sustainer burns out later.
    let event = |t, kind, stage| Event { t, kind, altitude: 0.0, stage };
    result.trajectory.events.push(event(1.6, EventKind::Separation, Some(0)));
    result.trajectory.events.push(event(3.0, EventKind::Burnout, Some(1)));
    result.trajectory.events.sort_by(|a, b| a.t.total_cmp(&b.t));
    result.branches[0].trajectory.events.retain(|e| !matches!(e.kind, EventKind::Deploy(_)));
    r.result = Arc::new(result);
    let e = [Entry { name: "Nominal", color: SeriesColor::Series(1), run: &r }];
    let g = group(&e, 0, UnitSystem::MM_G_S, &layout(&[&["altitude"]]), 1.0).unwrap();
    assert!(g.events.iter().any(|m| m.label == "Separation 1"));
    let row = &g.rows[0];
    assert_eq!(row.events.iter().map(|m| m.label.as_str()).collect::<Vec<_>>(), ["Separation 1", "Apogee", "Landing"]);
    // Its bar is its flight's colour from the separation to the landing, with no phase over it.
    assert_eq!((row.color, row.from, row.to), (SeriesColor::Series(1), 1.6, 8.0));
    assert!(row.phases.is_empty());
}

#[test]
fn in_a_comparison_a_dropped_stage_keeps_its_flights_colour_and_is_named_by_flight() {
    let r = staged_run();
    let a = Entry { name: "Nominal", color: SeriesColor::Series(1), run: &r };
    let b = Entry { name: "Windy", color: SeriesColor::Series(2), run: &r };
    let g = group(&[a, b], 0, UnitSystem::MM_G_S, &layout(&[&["altitude"]]), 1.0).unwrap();
    let lines: Vec<_> = g.panels[0].series.iter().map(|s| (s.name.as_str(), s.color, s.style)).collect();
    assert_eq!(
        lines,
        [
            ("Nominal", SeriesColor::Series(1), LineStyle::Solid),
            ("Windy", SeriesColor::Series(2), LineStyle::Solid),
            ("Nominal · Booster", SeriesColor::Series(1), LineStyle::Dashed),
            ("Windy · Booster", SeriesColor::Series(2), LineStyle::Dashed),
        ]
    );
    assert!(g.panels[0].series.iter().all(|s| s.label.is_none()));
    // Every flight's dropped stage has a strip row, by flight, named by flight and in its flight's colour.
    let rows: Vec<_> = g.rows.iter().map(|r| (r.name.as_str(), r.color)).collect();
    assert_eq!(rows, [("Nominal · Booster", SeriesColor::Series(1)), ("Windy · Booster", SeriesColor::Series(2))]);
    assert!(g.rows.iter().all(|r| r.events.first().is_some_and(|m| m.role == EventRole::Separation)));
}

#[test]
fn against_altitude_a_dropped_stage_is_drawn_in_pieces_named_once_and_has_no_strip_row() {
    let r = staged_run();
    let e = [Entry { name: "Nominal", color: SeriesColor::Ink, run: &r }];
    let panels = PlotLayout { x: PlotX::Altitude, ..layout(&[&["vertical_velocity"]]) };
    let g = group(&e, 0, UnitSystem::M_KG_S, &panels, 1.0).unwrap();
    let booster: Vec<&Series> = g.panels[0].series.iter().filter(|s| s.name.starts_with("Booster")).collect();
    // Up to its own apogee at 150 m and down again.
    assert_eq!(booster.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Booster · ascent", "Booster · descent"]);
    assert!(booster.iter().all(|s| s.style == LineStyle::Dashed));
    assert_eq!(booster.iter().filter(|s| s.label_text.as_deref() == Some("Booster")).count(), 1);
    assert!(g.rows.is_empty());
}

#[test]
fn a_dropped_stage_has_its_own_dashed_ground_track_pointing_at_its_flight() {
    let r = staged_run();
    let e = [Entry { name: "n", color: SeriesColor::Series(1), run: &r }];
    let g = ground(&e, 0, UnitSystem::MM_G_S);
    assert_eq!(g.tracks.len(), 2);
    assert!(g.tracks[0].dropped.is_none());
    assert_eq!(g.tracks[1].dropped, Some(bowshock_ui::widgets::ground_track::Dropped { name: "Booster".into(), of: 0 }));
    assert_eq!((g.tracks[1].points[0].t, g.tracks[1].points.len()), (1.6, 3));
    assert!(g.tracks[1].apogee.is_none());
    assert_eq!(g.tracks[1].color, SeriesColor::Series(1));
}
