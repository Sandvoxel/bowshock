use super::App;
use bowshock_app_core::checks::Checks;
use bowshock_simulate::simulate::results::run_with;
use bowshock_simulate::simulate::results::{bodies_table, branch_sections};

#[test]
fn a_dropped_stage_gets_a_section_after_the_recovery_and_a_single_stage_flight_none() {
    let app = App::with_example();
    assert!(branch_sections(&run_with(0), app.ctx(), false).is_empty());
    assert_eq!(branch_sections(&run_with(1), app.ctx(), false).len(), 1);
    // One section per separation, after the recovery.
    assert_eq!(branch_sections(&run_with(2), app.ctx(), true).len(), 2);
}

#[test]
fn the_recovery_table_has_a_row_and_a_detail_line_per_body_and_flags_hard_landings() {
    use bowshock_sim::{Branch, BranchKind, BranchSummary, FlightResult, Summary};
    let app = App::with_example();
    let mut run = run_with(0);
    let nose = Branch {
        kind: BranchKind::Body,
        name: "Nose cone".into(),
        summary: BranchSummary {
            ground_hit_velocity: 13.8,
            landing_mass: 0.07,
            flight_time: 51.0,
            landing: (16.0, 249.0),
            descent_rate: 13.8,
            ..BranchSummary::default()
        },
        ..Branch::default()
    };
    let summary = Summary {
        body: "Booster + Drogue".into(),
        canopies: vec!["Drogue".into()],
        descent_rates: vec![("Drogue".into(), 5.0)],
        ground_hit_velocity: 5.0,
        landing_mass: 0.7,
        ..Summary::default()
    };
    run.result = std::sync::Arc::new(FlightResult { summary, branches: vec![nose], ..FlightResult::default() });
    // A caption, then three elements (name, ground-hit row, and detail) for each of the two bodies.
    assert_eq!(bodies_table(&run, app.ctx(), false).len(), 1 + 2 * 3);
    // Slow with a canopy lands softly; fast, or heavy enough that the energy is over 75 ft-lbf, lands hard.
    let checks = Checks::default();
    assert!(!checks.lands_hard(5.0, 0.7) && checks.lands_hard(13.8, 0.07) && checks.lands_hard(6.0, 6.0));
    assert!(checks.lands_hard(6.2, 0.1) && !checks.lands_hard(6.0, 5.0));
}
