use super::*;

fn on_test_gpu(units: Vec<Unit>) -> Tracker {
    let mut t = Tracker::new(units);
    t.set_machines(&[MachineInfo { name: "This computer".into(), remote: false }]);
    t.on_machine(0, 0.0, MachineState::Ready("Test GPU".into()));
    t
}

fn tracker(nodes: &[f64]) -> Tracker {
    on_test_gpu(Tracker::drag_units(nodes))
}

/// The first unit in flight.
fn first_live(t: &Tracker) -> Option<(&Unit, &Live)> {
    t.lives().next()
}

fn report(at: f64, mach: f64, iteration: usize, monitor: f64) -> Iteration {
    Iteration {
        machine: 0,
        at,
        mach,
        alpha_deg: None,
        iteration,
        max_iterations: 80_000,
        residual_orders: 2.0,
        monitor,
        spread: Some(0.01),
        tolerance: Some(0.002),
    }
}

fn point(mach: f64, cd: f64, quality: CfdQuality) -> CfdPoint {
    CfdPoint { mach, cd, friction: 0.1, pressure: 0.1, base: 0.1, fins: 0.1, other: 0.0, interference: 0.0, quality, restart: None }
}

fn done(at: f64, mach: f64, iterations: usize, quality: Option<CfdQuality>) -> PointDone {
    PointDone {
        machine: 0,
        at,
        mach,
        alpha_deg: None,
        outcome: Outcome::from_quality(quality),
        point: quality.map(|q| point(mach, 0.5, q)),
        lift: None,
        iterations,
        cpu: false,
        fallback: None,
    }
}

#[test]
fn a_unit_goes_from_pending_to_running_to_done() {
    let mut t = tracker(&[0.5, 0.9]);
    assert_eq!((t.done_count(), t.total(), first_live(&t).is_none()), (0, 2, true));
    t.on_iteration(&report(3.0, 0.5, 50, f64::NAN));
    assert!(matches!(t.slot(0), Slot::Running { started, iterations: 50, ended: None, .. } if *started == 0.0));
    let (unit, live) = first_live(&t).unwrap();
    assert_eq!((unit.mach, live.iteration), (0.5, 50));
    assert!(live.history.is_empty(), "no monitor sample yet");
    t.on_iteration(&report(4.0, 0.5, 100, 0.52));
    assert_eq!(first_live(&t).unwrap().1.history, vec![(100, 0.52)]);
    t.on_done(&done(20.0, 0.5, 2000, Some(CfdQuality::Converged)));
    assert!(first_live(&t).is_none());
    let Slot::Done(d) = t.slot(0) else { panic!("done") };
    assert_eq!((d.iterations, d.seconds, d.value), (2000, 20.0, Some(0.5)), "the seconds run from the start of the unit");
    // the next unit starts where the last one ended
    t.on_iteration(&report(25.0, 0.9, 50, 0.6));
    assert!(matches!(t.slot(1), Slot::Running { started, .. } if *started == 20.0));
    // a report for a unit that is not in the plan is ignored
    t.on_iteration(&report(26.0, 1.7, 50, 0.6));
    assert_eq!(first_live(&t).unwrap().0.mach, 0.9);
}

#[test]
fn the_prediction_follows_the_mach_neighbours_and_ignores_units_that_did_not_settle() {
    let mut t = tracker(&[0.5, 0.7, 0.9, 1.0, 1.1, 2.0]);
    assert_eq!(t.predicted(1), PRIOR_ITERATIONS, "nothing solved yet");
    t.on_done(&done(20.0, 0.5, 2000, Some(CfdQuality::Converged)));
    t.on_done(&done(60.0, 0.9, 4000, Some(CfdQuality::Stationary)));
    assert!((t.predicted(1) - 3000.0).abs() < 1e-9, "halfway between the neighbours: {}", t.predicted(1));
    assert_eq!(t.predicted(3), 4000.0, "above the last solved point it is held");
    // a point that hit the iteration cap says nothing about its neighbours' cost
    t.on_done(&done(300.0, 1.1, 80_000, Some(CfdQuality::Stalled)));
    assert_eq!(t.predicted(3), 4000.0);
    assert_eq!(t.predicted(5), 4000.0);
}

#[test]
fn the_estimate_waits_for_two_points_then_follows_the_measured_throughput() {
    let mut t = tracker(&[0.5, 0.9, 1.0, 1.1, 2.0]);
    t.on_iteration(&report(5.0, 0.5, 1000, 0.5));
    assert_eq!(t.eta(), None, "estimating…");
    t.on_done(&done(20.0, 0.5, 2000, Some(CfdQuality::Converged)));
    assert_eq!(t.eta(), None, "one point is not a rate");
    t.on_done(&done(60.0, 0.9, 4000, Some(CfdQuality::Converged)));
    // 6000 iterations in 60 s: 100 it/s; three units to come, each expected at the last solved point's 4000
    assert_eq!(t.throughput(), Some(100.0));
    assert_eq!(t.eta(), Some(120.0));
    // work in flight is counted off
    t.on_iteration(&report(70.0, 1.0, 1000, 0.7));
    assert_eq!(t.eta(), Some((3000.0 + 4000.0 + 4000.0) / 100.0));
}

#[test]
fn the_fraction_is_weighted_by_expected_work_and_never_goes_back() {
    let mut t = tracker(&[0.5, 0.9, 1.0, 1.1]);
    let mut last = 0.0;
    let mut step = |t: &mut Tracker, f: &dyn Fn(&mut Tracker)| {
        f(t);
        assert!(t.fraction() >= last, "the bar went back: {} then {}", last, t.fraction());
        assert!(t.fraction() < 1.0);
        last = t.fraction();
    };
    step(&mut t, &|t| t.on_iteration(&report(1.0, 0.5, 1500, 0.5)));
    step(&mut t, &|t| t.on_done(&done(20.0, 0.5, 2000, Some(CfdQuality::Converged))));
    // the 0.9 point is expected to cost what the one solved (2000), then it turns out to cost more: the estimate of the rest rises
    // and the fraction would drop; it holds
    step(&mut t, &|t| t.on_iteration(&report(30.0, 0.9, 1900, 0.6)));
    step(&mut t, &|t| t.on_done(&done(80.0, 0.9, 6000, Some(CfdQuality::Converged))));
    // the 0.9 point cost 6000, three times what its neighbour did: two of four units are done and the work done is 8000 of
    // 8000 + 2 x 6000, 0.4; the bar holds the 3900 / 8185 it had reached while the 0.9 point was running
    assert!((t.fraction() - 3900.0 / 8185.0).abs() < 1e-12, "{}", t.fraction());
    t.finish();
    assert_eq!(t.fraction(), 1.0);
}

#[test]
fn a_running_unit_past_its_prediction_still_has_a_tail() {
    let mut t = tracker(&[0.5, 0.9]);
    t.on_done(&done(20.0, 0.5, 2000, Some(CfdQuality::Converged)));
    t.on_iteration(&report(30.0, 0.9, 5000, 0.6));
    assert_eq!(t.remaining(1), 750.0, "15 % of what it has done");
}

#[test]
fn the_monitor_trace_is_decimated_at_the_cap_and_a_new_unit_starts_a_new_trace() {
    let mut t = tracker(&[0.5, 0.9]);
    for k in 1..=(HISTORY_CAP + 10) {
        t.on_iteration(&report(k as f64 * 0.1, 0.5, k * 50, 0.5 + 1e-4 * k as f64));
    }
    let h = &first_live(&t).unwrap().1.history;
    assert!(h.len() <= HISTORY_CAP && h.len() > HISTORY_CAP / 2);
    assert!(h.windows(2).all(|w| w[0].0 < w[1].0), "still in iteration order");
    assert_eq!(h[0].0, 50, "the start of the trace is kept");
    t.on_done(&done(30.0, 0.5, 12_000, Some(CfdQuality::Converged)));
    t.on_iteration(&report(31.0, 0.9, 50, 0.7));
    assert_eq!(first_live(&t).unwrap().1.history, vec![(50, 0.7)]);
}

#[test]
fn the_stability_solve_splits_a_mach_number_between_its_angles() {
    let units = Tracker::stability_units(&[0.8, 1.1], &[2.0, 6.0]);
    assert_eq!(units.len(), 4);
    let mut t = on_test_gpu(units);
    let r = |at: f64, mach: f64, a: f64, iteration: usize| Iteration { alpha_deg: Some(a), ..report(at, mach, iteration, 0.1) };
    t.on_iteration(&r(2.0, 0.8, 2.0, 50));
    t.on_iteration(&r(10.0, 0.8, 2.0, 1000));
    // the 6 degree run begins: the 2 degree run is over (its result comes with the Mach number's)
    t.on_iteration(&r(20.0, 0.8, 6.0, 50));
    assert!(matches!(t.slot(0), Slot::Running { ended: Some(e), .. } if *e == 20.0));
    let lift = |a: f64| CfdLiftPoint { mach: 0.8, alpha_deg: a, cn: 0.1 * a, x_cp: 0.9, cd: None, cm: None, quality: CfdQuality::Converged };
    for (a, iters) in [(2.0, 1000), (6.0, 400)] {
        t.on_done(&PointDone {
            machine: 0,
            at: 28.0,
            mach: 0.8,
            alpha_deg: Some(a),
            outcome: Outcome::Converged,
            point: None,
            lift: Some(lift(a)),
            iterations: iters,
            cpu: false,
            fallback: None,
        });
    }
    let secs: Vec<f64> = (0..2).map(|i| if let Slot::Done(d) = t.slot(i) { d.seconds } else { f64::NAN }).collect();
    assert_eq!(secs, vec![20.0, 8.0], "2° from 0 s to the start of the 6° run, 6° from there to the hand-over");
    assert!(matches!(t.slot(0), Slot::Done(d) if d.value == Some(0.2) && d.cp == Some(0.9)));
    // the 6° run of the next Mach number is predicted from the 6° run solved, not the 2° one
    assert_eq!(t.predicted(3), 400.0);
    assert_eq!(t.predicted(2), 1000.0);
}

#[test]
fn the_summary_names_what_did_not_converge() {
    let nodes = [0.5, 0.8, 1.05, 2.0];
    let mut t = tracker(&nodes);
    t.on_done(&done(10.0, 0.5, 2000, Some(CfdQuality::Converged)));
    t.on_done(&done(30.0, 0.8, 3000, Some(CfdQuality::Stationary)));
    t.on_done(&done(100.0, 1.05, 80_000, Some(CfdQuality::Stalled)));
    t.on_done(&done(120.0, 2.0, 100, None));
    assert_eq!(t.summary(134.0), "Solved 4 Mach points in 2 min 14 s on Test GPU · 2 converged, 1 not settled (Mach 1.05), 1 fallback (Mach 2.00)");
    let mut all = tracker(&[0.5, 0.9]);
    all.on_done(&done(10.0, 0.5, 2000, Some(CfdQuality::Converged)));
    all.on_done(&done(20.0, 0.9, 2000, Some(CfdQuality::Converged)));
    assert_eq!(all.summary(20.0), "Solved 2 Mach points in 20 s on Test GPU · all converged");
    assert_eq!(all.brief(20.0), "Solved 2 points · all converged · 20 s");
    assert_eq!(t.brief(134.0), "Solved 4 points · 2 not converged · 2 min 14 s");
    // a halted solve has nothing in flight but keeps what it had
    t.on_iteration(&report(150.0, 2.0, 50, 0.5));
    t.halt();
    assert!(first_live(&t).is_none() && t.clock() == 150.0);
    assert_eq!(t.prefix_points().iter().filter(|p| p.quality == CfdQuality::Stalled).count(), 1);
    assert_eq!(t.prefix_points().len(), 3, "a fallback has no point");
}

#[test]
fn a_cpu_point_changes_the_device_and_keeps_the_reason() {
    let mut t = tracker(&[0.5, 0.9]);
    t.on_done(&PointDone { cpu: true, fallback: Some("GPU unavailable: no adapter".into()), ..done(10.0, 0.5, 2000, Some(CfdQuality::Converged)) });
    assert_eq!(t.device(), "CPU");
    assert_eq!(t.fallback.as_deref(), Some("GPU unavailable: no adapter"));
    assert_eq!(t.machines()[0].cpu_done, 1);
}

#[test]
fn the_texts() {
    assert_eq!(duration_text(0.4), "0 s");
    assert_eq!(duration_text(59.6), "1 min 0 s");
    assert_eq!(duration_text(134.0), "2 min 14 s");
    assert_eq!(eta_text(4.0), "a few seconds");
    assert_eq!(eta_text(42.0), "about 40 s");
    assert_eq!(eta_text(100.0), "about 2 min");
    assert_eq!((thousands(7), thousands(1850), thousands(80_000), thousands(1_234_567)), ("7".into(), "1,850".into(), "80,000".into(), "1,234,567".into()));
}

fn two_machines(units: Vec<Unit>) -> Tracker {
    let mut t = Tracker::new(units);
    t.set_machines(&[MachineInfo { name: "This computer".into(), remote: false }, MachineInfo { name: "omarchy".into(), remote: true }]);
    t.on_machine(0, 0.0, MachineState::Ready("RTX 3090".into()));
    t.on_machine(1, 120.0, MachineState::Ready("RTX 3080 on omarchy".into()));
    t
}

fn on(machine: usize, mut r: Iteration) -> Iteration {
    r.machine = machine;
    r
}

#[test]
fn two_machines_each_have_a_unit_in_flight_and_a_dropped_one_gives_its_unit_back() {
    let mut t = two_machines(Tracker::drag_units(&[0.5, 0.9, 1.1, 1.5]));
    t.on_iteration(&on(0, report(130.0, 0.5, 50, 0.4)));
    t.on_iteration(&on(1, report(131.0, 0.9, 100, 0.5)));
    let lives: Vec<(f64, usize, usize)> = t.lives().map(|(u, l)| (u.mach, l.machine, l.iteration)).collect();
    assert_eq!(lives, vec![(0.5, 0, 50), (0.9, 1, 100)], "one per machine");
    // the second machine's first unit began when it was ready, not when the solve began
    assert!(matches!(t.slot(1), Slot::Running { machine: 1, started, .. } if *started == 120.0));
    // machine 0 finishes its unit and starts the next one while machine 1 goes on
    t.on_done(&PointDone { machine: 0, ..done(140.0, 0.5, 2000, Some(CfdQuality::Converged)) });
    t.on_iteration(&on(0, report(141.0, 1.1, 50, 0.6)));
    assert_eq!(t.lives().map(|(u, _)| u.mach).collect::<Vec<_>>(), vec![0.9, 1.1]);
    assert_eq!((t.machines()[0].done, t.machines()[1].done), (1, 0));
    // machine 1 is lost: its unit is waiting again, machine 0 keeps its own
    t.on_machine(1, 150.0, MachineState::Dropped("connection closed".into()));
    assert!(matches!(t.slot(1), Slot::Pending));
    assert_eq!(t.lives().map(|(u, _)| u.mach).collect::<Vec<_>>(), vec![1.1]);
    assert!(!t.machines()[1].alive() && t.machines()[0].alive());
    // and another machine finishing it later is the one that solved it
    t.on_done(&PointDone { machine: 0, ..done(160.0, 0.9, 2500, Some(CfdQuality::Converged)) });
    assert!(matches!(t.slot(1), Slot::Done(d) if d.machine == 0));
}

#[test]
fn the_time_left_is_over_the_combined_throughput_of_the_machines_still_working() {
    let nodes = [0.5, 0.9, 1.1, 1.5, 1.7, 2.0];
    let mut t = two_machines(Tracker::drag_units(&nodes));
    // machine 0: 2 000 iterations in 20 s (100 it/s); machine 1: 2 000 in 40 s (50 it/s), both starting when ready
    t.on_iteration(&on(0, report(1.0, 0.5, 50, 0.4)));
    t.on_done(&PointDone { machine: 0, ..done(20.0, 0.5, 2000, Some(CfdQuality::Converged)) });
    t.on_iteration(&on(1, report(121.0, 0.9, 50, 0.4)));
    t.on_done(&PointDone { machine: 1, ..done(160.0, 0.9, 2000, Some(CfdQuality::Converged)) });
    assert_eq!(t.done_count(), 2);
    let rate = t.throughput().unwrap();
    assert!((rate - 150.0).abs() < 1e-9, "100 + 50 it/s, not their mean: {rate}");
    let left: f64 = 4.0 * 2000.0;
    assert!((t.eta().unwrap() - left / 150.0).abs() < 1e-9);
    // a lost machine no longer counts
    t.on_machine(1, 161.0, MachineState::Dropped("gone".into()));
    assert!((t.throughput().unwrap() - 100.0).abs() < 1e-9);
    // the device line lists the machines that solved something
    assert_eq!(t.device(), "RTX 3090, RTX 3080 on omarchy");
}

#[test]
fn a_stopped_solve_that_finished_out_of_order_covers_only_the_part_without_a_gap() {
    let mut t = two_machines(Tracker::drag_units(&[0.5, 0.9, 1.1, 1.5]));
    t.on_done(&PointDone { machine: 0, ..done(10.0, 0.5, 2000, Some(CfdQuality::Converged)) });
    t.on_done(&PointDone { machine: 1, ..done(11.0, 1.1, 2000, Some(CfdQuality::Converged)) });
    t.on_done(&PointDone { machine: 0, ..done(12.0, 1.5, 2000, Some(CfdQuality::Converged)) });
    assert_eq!((t.done_count(), t.done_prefix()), (3, 1));
    assert_eq!(t.prefix_points().iter().map(|p| p.mach).collect::<Vec<_>>(), vec![0.5]);
    assert_eq!(t.done_count(), 3, "all three are still solved");
    t.on_done(&PointDone { machine: 1, ..done(13.0, 0.9, 2000, Some(CfdQuality::Converged)) });
    assert_eq!(t.done_prefix(), 4);
}
