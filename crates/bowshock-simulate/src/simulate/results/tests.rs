use crate::simulate::flight::Run;
use crate::simulate::update::matches_check;
use crate::simulate::{CheckSite, CheckTarget, OpenCheck};
use bowshock_app_core::checks::{Checks, Id};
use bowshock_app_core::uncertainty::{Band, Interval};
use bowshock_ui::tokens::SPACE_3;
use bowshock_ui::units::{self, Quantity};
use bowshock_ui::widgets::chip::Severity;

use bowshock_sim::flight::OpeningShock;
use bowshock_sim::{Branch, BranchKind, BranchSummary, FlightResult, RollResonance, Summary};

use super::bands::{band_line, band_value, descent_band_line, lost_stability, BandFormat};
use super::bodies::{
    branch_opening_shock_rows_data, format_branch_peak_shock, format_summary_peak_shock, opening_shock_label, peak_branch_opening_shock_row,
    summary_opening_shock_rows_data,
};
use super::rows::{landing_badge, BadgeCtx};
use super::run_with;
use super::sections::{descent_rows, Spin, SpinResonance};
use super::strip::{fit_cells, key_cells};

#[test]
fn a_band_reads_low_to_high_in_the_unit_set() {
    let apogee = Interval { low: 874.0, high: 985.0 };
    assert_eq!(band_value(apogee, BandFormat::In(Quantity::Altitude, 0), units::UnitSystem::MM_G_S), "874\u{2013}985 m");
    assert!(band_value(apogee, BandFormat::In(Quantity::Altitude, 0), units::UnitSystem::FT_LB_S).ends_with(" ft"));
    assert_eq!(band_value(Interval { low: 2.1, high: 2.456 }, BandFormat::Plain, units::UnitSystem::MM_G_S), "2.10\u{2013}2.46");
}

#[test]
fn a_run_without_a_study_has_no_band_line_and_one_that_runs_says_so() {
    let mut run = run_with(0);
    let line = |run: &Run| band_line(run, |b| b.apogee, BandFormat::In(Quantity::Altitude, 0), units::UnitSystem::MM_G_S, false, false).is_some();
    assert!(!line(&run));
    run.band_running = true;
    assert!(line(&run));
    run.band_running = false;
    run.band = Some(Band { runs: 100, apogee: Interval { low: 1.0, high: 2.0 }, ..Band::default() });
    assert!(line(&run));
}

#[test]
fn each_canopy_row_carries_the_range_of_its_own_rate() {
    let sys = units::UnitSystem::MM_G_S;
    let mut run = run_with(0);
    let two = [("Drogue".to_string(), 25.0), ("Main".to_string(), 5.3)];
    let checks = Checks::default();
    let badge = BadgeCtx::plain(&checks, sys);
    let rows = |run: &Run| descent_rows(Some(run), &two, None, 5.3, 0.0, None, 100.0, false, CheckSite::Summary, badge).len();
    // No study: a row for the drogue, one for the main and the ground hit.
    assert_eq!(rows(&run), 3);
    run.band_running = true;
    assert_eq!(rows(&run), 5, "computing: a line under each canopy");
    run.band_running = false;
    let at = |name: &str, low: f64, high: f64| (name.to_string(), Interval { low, high });
    run.band = Some(Band { runs: 100, descent: vec![at("Drogue", 22.0, 30.0), at("Main", 4.6, 6.4)], ..Band::default() });
    assert_eq!(rows(&run), 5);
    assert!(descent_band_line(&run, 1, "Main", sys, false).is_some());
    // A study of another recovery (another device at that position): no line, not a wrong one.
    assert!(descent_band_line(&run, 1, "Drogue", sys, false).is_none() && descent_band_line(&run, 2, "Main", sys, false).is_none());
    // A dropped stage's rows have none.
    assert_eq!(descent_rows(None, &two, None, 5.3, 0.0, None, 100.0, false, CheckSite::Summary, badge).len(), 3);
}

#[test]
fn a_row_says_when_the_flight_or_some_dispersed_flights_lost_stability() {
    let mut run = run_with(0);
    assert!(lost_stability(&run, false).is_none());
    run.band = Some(Band { runs: 100, ..Band::default() });
    assert!(lost_stability(&run, false).is_none());
    run.band = Some(Band { runs: 100, unstable: 9, ..Band::default() });
    assert!(lost_stability(&run, false).is_some());
    run.band = None;
    std::sync::Arc::make_mut(&mut run.result).summary.peak_angle_of_attack = 2.0;
    assert!(lost_stability(&run, false).is_some());
}

#[test]
fn a_run_that_does_not_spin_has_no_spin_rows() {
    assert_eq!(Spin::of(&Summary::default()), None);
    // A drift of a hundredth of a turn per second is not a spin.
    assert_eq!(Spin::of(&Summary { max_roll_rate: 0.01, ..Summary::default() }), None);
}

#[test]
fn the_spin_reads_in_rev_per_s_and_rpm_with_its_sense_and_the_resonance_it_meets() {
    let tau = std::f64::consts::TAU;
    let summary = Summary {
        max_roll_rate: 20.0 * tau,
        roll_rate_at_burnout: 19.5 * tau,
        roll_rate_at_apogee: 4.0 * tau,
        roll_resonance: Some(RollResonance { time: 0.62, roll_rate: 2.4 * tau, pitch_frequency: 2.4 * tau, crossed: true }),
        ..Summary::default()
    };
    let spin = Spin::of(&summary).expect("spins");
    assert!((spin.max_hz - 20.0).abs() < 1e-9 && (spin.max_rpm - 1200.0).abs() < 1e-9 && spin.sense == "CW");
    assert!((spin.burnout_hz - 19.5).abs() < 1e-9 && (spin.apogee_hz - 4.0).abs() < 1e-9);
    assert_eq!(spin.resonance, Some(SpinResonance { label: "Spin crosses pitch", chip: "2.4 Hz".into(), time: 0.62 }));
    // The other way, and only coming near the pitch frequency.
    let back = Summary {
        max_roll_rate: -3.0 * tau,
        roll_resonance: Some(RollResonance { time: 3.0, roll_rate: 2.7 * tau, pitch_frequency: 3.0 * tau, crossed: false }),
        ..Summary::default()
    };
    let spin = Spin::of(&back).expect("spins");
    assert_eq!((spin.sense, spin.max_hz.round() as i32), ("CCW", 3));
    assert_eq!(spin.resonance.map(|r| (r.label, r.chip)), Some(("Spin near pitch", "10 % off 3.0 Hz".to_string())));
}

#[test]
fn a_body_with_one_descent_phase_at_its_ground_hit_speed_has_one_row_for_both() {
    let rates = [("Parachute".to_string(), 5.3)];
    let checks = Checks::default();
    let badge = BadgeCtx::plain(&checks, units::UnitSystem::default());
    // Descent and ground hit are one number: one row; a drogue then main, or a different hit, keep the ground hit apart.
    assert_eq!(descent_rows(None, &rates, None, 5.3, 0.0, None, 100.0, false, CheckSite::Summary, badge).len(), 1);
    assert_eq!(descent_rows(None, &rates, None, 9.0, 0.0, None, 100.0, false, CheckSite::Summary, badge).len(), 2);
    let two = [("Drogue".to_string(), 25.0), ("Main".to_string(), 5.3)];
    assert_eq!(descent_rows(None, &two, None, 5.3, 0.0, None, 100.0, false, CheckSite::Summary, badge).len(), 3);
    // Nothing to descend under: the ground hit alone, or with the fallback rate of a tumbling stage.
    assert_eq!(descent_rows(None, &[], None, 22.0, 0.0, None, 9.0, false, CheckSite::Summary, badge).len(), 1);
    assert_eq!(descent_rows(None, &[], Some(20.0), 22.0, 0.0, None, 9.0, false, CheckSite::Summary, badge).len(), 2);
}

/// A two-stage run: the sustainer lands softly, the booster tumbles in at 37 m/s.
fn staged() -> Run {
    let mut run = run_with(0);
    let booster = Branch {
        name: "Booster".into(),
        summary: BranchSummary { ground_hit_velocity: 37.2, landing_mass: 0.5, flight_time: 29.0, ..BranchSummary::default() },
        ..Branch::default()
    };
    let nose = Branch { kind: BranchKind::Body, name: "Nose".into(), ..Branch::default() };
    let summary = Summary { ground_hit_velocity: 5.5, landing_mass: 0.7, max_mach: 0.89, flight_time: 170.1, ..Summary::default() };
    run.result = std::sync::Arc::new(FlightResult { summary, branches: vec![booster, nose], ..FlightResult::default() });
    run
}

/// A flight's verdict follows which checks are on and their thresholds.
#[test]
fn a_runs_verdict_follows_the_checks() {
    let run = staged();
    let mut checks = Checks::default();
    assert_eq!(run.severity(&checks), Severity::Err, "no stability off the rail in the fixture");
    checks.set_on(Id::OffRail, false);
    assert_eq!(run.severity(&checks), Severity::Warn, "the rail exit and the booster's landing are slow and hard");
    for id in [Id::RailExit, Id::LandingSpeed, Id::LandingEnergy, Id::OutsideField] {
        checks.set_on(id, false);
    }
    assert_eq!(run.severity(&checks), Severity::Ok, "every simulate check is off");
    checks.set_on(Id::RailExit, true);
    checks.set_value(Id::RailExit, 0.0);
    assert_eq!(run.severity(&checks), Severity::Ok, "a rail exit of zero meets a zero minimum");
    checks.set_value(Id::RailExit, 1.0);
    assert_eq!(run.severity(&checks), Severity::Warn, "a higher minimum fails it");
}

#[test]
fn a_dropped_stage_gets_a_booster_hit_cell_in_warn_when_it_lands_hard() {
    let cells = key_cells(&staged(), units::UnitSystem::default(), &Checks::default());
    let booster = cells.iter().find(|c| c.label == "Booster hit").expect("a booster hit cell");
    assert_eq!((booster.value.as_str(), booster.warn, booster.seek), ("37.2", true, Some(29.0)));
    assert!(!cells.iter().find(|c| c.label == "Hit").expect("the flight's hit").warn);
    // A released body is not a stage: no cell.
    assert!(cells.iter().all(|c| c.label != "Nose hit"));
    assert!(key_cells(&run_with(0), units::UnitSystem::default(), &Checks::default()).iter().all(|c| !c.label.ends_with(" hit")));
}

#[test]
fn a_narrow_strip_drops_mach_then_flight_and_keeps_the_apogee() {
    let cells = key_cells(&staged(), units::UnitSystem::default(), &Checks::default());
    let all: f32 = cells.iter().map(|c| c.width() + SPACE_3).sum();
    assert!(fit_cells(&cells, all, SPACE_3).iter().all(|s| *s));
    let label = |shown: &[bool]| cells.iter().zip(shown).filter(|(_, s)| **s).map(|(c, _)| c.label.as_str()).collect::<Vec<_>>();
    let one_less = label(&fit_cells(&cells, all - 1.0, SPACE_3));
    assert!(!one_less.contains(&"Mach") && one_less.contains(&"Flight"));
    let mach = cells.iter().find(|c| c.label == "Mach").map_or(0.0, |c| c.width() + SPACE_3);
    let two_less = label(&fit_cells(&cells, all - mach - 1.0, SPACE_3));
    assert!(!two_less.contains(&"Flight") && two_less.contains(&"Booster hit"));
    assert_eq!(label(&fit_cells(&cells, 0.0, SPACE_3)), vec!["Apogee"]);
}

#[test]
fn summary_and_branch_opening_shocks_format_in_metric_and_imperial() {
    let drogue = OpeningShock { device: "Drogue".into(), t: 12.4, peak_force: 180.0, peak_decel_g: 6.1, ..OpeningShock::default() };
    let main = OpeningShock { device: "Main".into(), t: 48.2, peak_force: 444.822, peak_decel_g: 15.1, ..OpeningShock::default() };

    let summary = Summary { opening_shocks: vec![drogue.clone(), main.clone()], peak_opening_shock: Some(main.clone()), ..Summary::default() };
    let metric = summary_opening_shock_rows_data(&summary, units::UnitSystem::MM_G_S);
    assert_eq!(metric.len(), 2);
    assert_eq!(
        (metric[0].label.as_str(), metric[0].force.as_str(), metric[0].unit, metric[0].decel.as_deref(), metric[0].time),
        ("Drogue shock", "180", "N", Some("6.1 g"), Some(12.4))
    );
    assert_eq!(
        (metric[1].label.as_str(), metric[1].force.as_str(), metric[1].unit, metric[1].decel.as_deref(), metric[1].time),
        ("Main shock", "445", "N", Some("15.1 g"), Some(48.2))
    );

    let imperial = summary_opening_shock_rows_data(&summary, units::UnitSystem::FT_LB_S);
    assert_eq!((imperial[1].force.as_str(), imperial[1].unit, imperial[1].decel.as_deref()), ("100", "lbf", Some("15.1 g")));
    assert_eq!(format_summary_peak_shock(&summary, units::UnitSystem::MM_G_S).as_deref(), Some("445 N (15.1 g)"));
    assert_eq!(format_summary_peak_shock(&summary, units::UnitSystem::FT_LB_S).as_deref(), Some("100 lbf (15.1 g)"));

    // Summary with only peak_opening_shock populated still produces a row.
    let peak_only = Summary { peak_opening_shock: Some(main.clone()), ..Summary::default() };
    assert_eq!(summary_opening_shock_rows_data(&peak_only, units::UnitSystem::MM_G_S).len(), 1);
    assert_eq!(format_summary_peak_shock(&Summary::default(), units::UnitSystem::MM_G_S), None);

    // Branch summaries: per-canopy list, peak-only fallback, and cross-branch peak selection.
    let b1 = Branch {
        name: "Booster".into(),
        summary: BranchSummary { opening_shocks: vec![drogue], peak_opening_shock: 180.0, ..BranchSummary::default() },
        ..Branch::default()
    };
    let b2 = Branch { name: "Nose".into(), summary: BranchSummary { peak_opening_shock: 310.0, ..BranchSummary::default() }, ..Branch::default() };
    assert_eq!(branch_opening_shock_rows_data(&b1.summary, units::UnitSystem::MM_G_S).len(), 1);
    let fallback = branch_opening_shock_rows_data(&b2.summary, units::UnitSystem::MM_G_S);
    assert_eq!((fallback[0].label.as_str(), fallback[0].force.as_str(), fallback[0].decel.as_deref(), fallback[0].time), ("Opening shock", "310", None, None));
    assert_eq!(format_branch_peak_shock(&b2.summary, units::UnitSystem::MM_G_S).as_deref(), Some("310 N"));
    let peak = peak_branch_opening_shock_row(&[b1, b2], units::UnitSystem::MM_G_S).expect("peak branch shock");
    assert_eq!((peak.label.as_str(), peak.force.as_str(), peak.unit), ("Peak opening shock", "310", "N"));

    // Empty or long device names format cleanly.
    assert_eq!(opening_shock_label("  "), "Opening shock");
    assert!(opening_shock_label("Very Long Imported Parachute Name").ends_with("… shock"));
}

#[test]
fn landing_badge_follows_speed_and_energy_checks() {
    let sys = units::UnitSystem::M_KG_S;
    let mut checks = Checks::default();
    checks.set_value(Id::LandingSpeed, 8.0);
    checks.set_value(Id::LandingEnergy, 100.0);

    // Both on: speed dominates when ok or over speed; energy warns when speed is ok.
    assert_eq!(landing_badge(5.0, 1.0, &checks, sys), Some((Severity::Ok, "< 8".to_string())));
    assert_eq!(landing_badge(9.0, 1.0, &checks, sys), Some((Severity::Warn, "> 8".to_string())));
    assert_eq!(landing_badge(6.0, 10.0, &checks, sys), Some((Severity::Warn, "> 100 J".to_string())));

    // Only speed on: energy is ignored even for heavy bodies.
    checks.set_on(Id::LandingEnergy, false);
    assert_eq!(landing_badge(6.0, 10.0, &checks, sys), Some((Severity::Ok, "< 8".to_string())));

    // Only energy on: badge stays visible showing energy limit (< / >).
    checks.set_on(Id::LandingSpeed, false);
    checks.set_on(Id::LandingEnergy, true);
    assert_eq!(landing_badge(5.0, 1.0, &checks, sys), Some((Severity::Ok, "< 100 J".to_string())));
    assert_eq!(landing_badge(6.0, 10.0, &checks, sys), Some((Severity::Warn, "> 100 J".to_string())));

    // Both off: badge disappears.
    checks.set_on(Id::LandingEnergy, false);
    assert_eq!(landing_badge(5.0, 1.0, &checks, sys), None);
}

#[test]
fn landing_popover_closes_only_when_both_landing_checks_are_off() {
    let open = OpenCheck::new(CheckSite::Summary, CheckTarget::Landing);
    let mut checks = Checks::default();

    // Turning off only one landing check keeps the combined popover open.
    checks.set_on(Id::LandingSpeed, false);
    assert!(!matches_check(open, Id::LandingSpeed, &checks));
    checks.set_on(Id::LandingSpeed, true);
    checks.set_on(Id::LandingEnergy, false);
    assert!(!matches_check(open, Id::LandingEnergy, &checks));

    // Turning off the remaining landing check closes it.
    checks.set_on(Id::LandingSpeed, false);
    assert!(matches_check(open, Id::LandingSpeed, &checks));
    assert!(matches_check(open, Id::LandingEnergy, &checks));
    assert!(!matches_check(open, Id::RailExit, &checks));
}
