use super::*;
use crate::analyze::solve::{Iteration, Outcome, PointDone};
use bowshock_model::{CfdLiftPoint, CfdPoint, CfdQuality};

fn drag_done(mach: f64, cd: Option<f64>, q: Option<CfdQuality>, at: f64) -> PointDone {
    PointDone {
        machine: 0,
        at,
        mach,
        alpha_deg: None,
        outcome: Outcome::from_quality(q),
        point: cd.zip(q).map(|(cd, quality)| CfdPoint {
            mach,
            cd,
            friction: 0.1,
            pressure: 0.1,
            base: 0.1,
            fins: 0.1,
            other: 0.0,
            interference: 0.0,
            quality,
            restart: None,
        }),
        lift: None,
        iterations: 2000,
        cpu: false,
        fallback: None,
    }
}

fn reference() -> Option<(String, Vec<(f64, f64)>)> {
    Some(("Extended".into(), vec![(0.1, 0.4), (1.0, 0.8), (3.0, 0.4)]))
}

#[test]
fn solved_points_are_solid_the_rest_sit_on_the_reference_and_a_fallback_has_no_value_of_its_own() {
    let mut t = Tracker::new(Tracker::drag_units(&[0.1, 0.5, 1.0, 2.0]));
    t.on_done(&drag_done(0.1, Some(0.42), Some(CfdQuality::Converged), 10.0));
    t.on_done(&drag_done(0.5, None, None, 20.0));
    let d = plot_data(&t, reference());
    assert_eq!(d.curves.len(), 1);
    let c = &d.curves[0];
    assert_eq!(c.solved.iter().map(|m| (m.x, m.outcome)).collect::<Vec<_>>(), vec![(0.1, Outcome::Converged), (0.5, Outcome::Fallback)]);
    assert_eq!(c.solved[0].y, 0.42);
    // the fallback is drawn where the reference has it: 0.4 + (0.8 - 0.4) * (0.5 - 0.1) / 0.9
    assert!((c.solved[1].y - (0.4 + 0.4 * 0.4 / 0.9)).abs() < 1e-12);
    assert_eq!(c.pending, vec![(1.0, 0.8), (2.0, 0.8 - 0.4 * (1.0 / 2.0))]);
    assert_eq!(d.quantity, "Cd");
    assert!(d.live.is_empty());
    // from zero, to the largest value with headroom; the Mach range is padded
    assert_eq!(d.y.0, 0.0);
    assert!((d.y.1 - 0.8 * 1.12).abs() < 1e-12);
    assert!(d.x.0 < 0.1 && d.x.1 > 2.0);
}

#[test]
fn the_point_in_flight_is_at_the_monitors_value_and_without_a_reference_the_rest_follow_the_last_solved_point() {
    let mut t = Tracker::new(Tracker::drag_units(&[0.5, 0.9, 1.0]));
    t.on_done(&drag_done(0.5, Some(0.45), Some(CfdQuality::Converged), 10.0));
    t.on_iteration(&Iteration {
        machine: 0,
        at: 12.0,
        mach: 0.9,
        alpha_deg: None,
        iteration: 400,
        max_iterations: 80_000,
        residual_orders: 1.0,
        monitor: 0.47,
        spread: None,
        tolerance: Some(0.002),
    });
    let d = plot_data(&t, None);
    assert_eq!(d.live, vec![(0.9, 0.47)]);
    assert_eq!(d.curves[0].pending, vec![(0.9, 0.45), (1.0, 0.45)], "no reference: held at the nearest solved point");
    // the first iterations swing far off the answer (a real run reports Cd 1.43 before it settles at 0.41): the ring is held
    // at the top of the range instead of the range being stretched to it
    t.on_iteration(&Iteration {
        machine: 0,
        at: 13.0,
        mach: 0.9,
        alpha_deg: None,
        iteration: 450,
        max_iterations: 80_000,
        residual_orders: 1.0,
        monitor: 1.43,
        spread: None,
        tolerance: Some(0.002),
    });
    let d = plot_data(&t, None);
    assert_eq!(d.live, vec![(0.9, d.y.1)]);
    assert!((d.y.1 - 0.45 * 1.12).abs() < 1e-12);
    // nothing known at all: a visible default
    let empty = plot_data(&Tracker::new(Tracker::drag_units(&[0.5, 1.0])), None);
    assert_eq!(empty.curves[0].pending, vec![(0.5, 0.5), (1.0, 0.5)]);
}

#[test]
fn the_3d_solve_has_a_curve_per_angle() {
    let units = Tracker::stability_units(&[0.8, 1.1], &[2.0, 6.0]);
    let mut t = Tracker::new(units);
    for (a, cn) in [(2.0, 0.09), (6.0, 0.3)] {
        t.on_done(&PointDone {
            machine: 0,
            at: 10.0,
            mach: 0.8,
            alpha_deg: Some(a),
            outcome: Outcome::Converged,
            point: None,
            lift: Some(CfdLiftPoint { mach: 0.8, alpha_deg: a, cn, x_cp: 0.9, cd: None, cm: None, quality: CfdQuality::Converged }),
            iterations: 1500,
            cpu: false,
            fallback: None,
        });
    }
    let d = plot_data(&t, None);
    assert_eq!(d.quantity, "CN");
    assert_eq!(d.curves.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), vec!["CN at 2°", "CN at 6°"]);
    assert_eq!(d.curves[0].solved[0].y, 0.09);
    assert_eq!(d.curves[1].solved[0].y, 0.3);
    assert_eq!(d.curves[1].pending, vec![(1.1, 0.3)], "held at that angle's last solved point");
}

#[test]
fn the_headline_names_the_point_and_the_clock_waits_for_two_points() {
    let mut t = Tracker::new(Tracker::drag_units(&[0.1, 0.5, 0.8]));
    assert_eq!(headline(&t), "Starting the solver");
    t.on_iteration(&Iteration {
        machine: 0,
        at: 3.0,
        mach: 0.5,
        alpha_deg: None,
        iteration: 50,
        max_iterations: 1000,
        residual_orders: 0.0,
        monitor: f64::NAN,
        spread: None,
        tolerance: None,
    });
    assert_eq!(headline(&t), "Mach 0.50 · point 2 of 3");
    assert_eq!(clock(&t, 61.0), ("1 min 1 s elapsed".to_string(), "estimating…".to_string()));
}
