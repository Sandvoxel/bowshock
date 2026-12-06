// The screen-level tests below play scripted solves through the real `State::update`: choosing the method starts a (scripted)
// solve, the script's events go in as the worker's would, and what the app and the document hold afterwards is what the user
// would have. Nothing runs a solver.

use bowshock_analyze::analyze::cfd::{self, Event, Job};
use bowshock_analyze::analyze::solve::{MachineState, Tracker};
use bowshock_core as solver;
use bowshock_analyze::analyze::solve_demo::*;
use bowshock_analyze::analyze::{solve_view, Message};
use bowshock_app_core::aero::Method;
use crate::app::{App, Message as AppMessage, Mode};

/// The Analyze screen with the CFD table method chosen and `scripts` queued: the drag solve has started (scripted).
fn app_with(scripts: &[Demo]) -> (App, u64) {
    app_with_angles(scripts, true)
}

/// [`app_with`], with the 3D angles option set as given before the solve starts.
fn app_with_angles(scripts: &[Demo], angles: bool) -> (App, u64) {
    let mut app = App::with_example();
    app.analyze_mut().cfd.draft_first = false;
    app.analyze_mut().cfd.angles = angles;
    app.analyze_mut().cfd.demo = scripts.iter().copied().collect();
    drop(app.update(AppMessage::Mode(Mode::Analyze)));
    drop(app.update(AppMessage::Analyze(Message::Method(Method::CfdTable))));
    let serial = app.analyze().cfd.solving.as_ref().expect("choosing the CFD table method starts a solve").stream.serial();
    (app, serial)
}

fn feed(app: &mut App, serial: u64, events: Vec<Event>) {
    for e in events {
        drop(app.update(AppMessage::Analyze(Message::Cfd(serial, e))));
    }
}

fn press(app: &mut App, message: Message) {
    drop(app.update(AppMessage::Analyze(message)));
}

fn job(app: &App) -> std::sync::Arc<Job> {
    app.analyze().cfd.solving.as_ref().and_then(|s| s.job.clone()).expect("a drag solve is running")
}

fn notice(app: &App) -> String {
    app.ctx().notice.as_ref().map(|n| n.0.clone()).unwrap_or_default()
}

#[test]
fn a_solve_in_progress_has_its_point_its_partial_curve_and_an_estimate_and_stores_nothing() {
    let (mut app, serial) = app_with(&[Demo::Mid]);
    let script = events(Demo::Mid, &job(&app));
    feed(&mut app, serial, script);
    let s = app.analyze().cfd.solving.as_ref().expect("still solving");
    let t = &s.tracker;
    let total = t.total();
    assert!(total >= 6, "the example's table has its Mach nodes: {total}");
    assert_eq!((t.done_count(), t.lives().next().map(|(u, l)| (u.mach, l.iteration))), (4, Some((t.units()[4].mach, 1450))));
    assert_eq!(t.device(), "Apple M1 Max");
    assert!(t.fraction() > 0.0 && t.fraction() < 1.0 && t.eta().is_some_and(|s| s > 0.0));
    // the curve: four solved points (one flagged), the one in flight and the rest to come
    let data = solve_view::plot_data(t, None);
    assert_eq!(data.curves[0].solved.len(), 4);
    assert_eq!(data.curves[0].solved.iter().filter(|m| !m.outcome.is_settled()).count(), 1);
    assert_eq!(data.curves[0].pending.len(), job(&app).nodes.len() - 4, "the drag part of the solve is on the chart; the angles come after it");
    assert!(!data.live.is_empty());
    assert!(app.ctx().doc.rocket().cfd_table(1).is_none(), "nothing is stored before the solve ends");
    assert!(solve_view::active(app.analyze()));
}

#[test]
fn cancelling_keeps_the_solved_points_on_offer_and_keep_stores_them_as_a_partial_table() {
    let (mut app, serial) = app_with(&[Demo::Mid]);
    let nodes = job(&app).nodes.clone();
    let script = events(Demo::Mid, &job(&app));
    feed(&mut app, serial, script);
    press(&mut app, Message::CfdCancel);
    assert!(app.analyze().cfd.solving.is_none(), "the solve is over");
    assert!(notice(&app).contains("Cancelled after 4 of"), "{}", notice(&app));
    let stopped = app.analyze().cfd.stopped.as_ref().expect("four points are on offer");
    assert_eq!(stopped.table.as_ref().map(|t| t.points.len()), Some(4));
    assert_eq!(stopped.keep_label, "Keep 4 solved points");
    assert!(app.ctx().doc.rocket().cfd_table(1).is_none(), "nothing is stored until Keep");
    // still on show, with the Keep and Discard buttons
    assert!(solve_view::active(app.analyze()));
    // no new solve starts by itself
    press(&mut app, Message::Ignore);
    assert!(app.analyze().cfd.solving.is_none());

    press(&mut app, Message::CfdKeep);
    assert!(app.analyze().cfd.stopped.is_none());
    let kept = app.ctx().doc.rocket().cfd_table(1).expect("the points were kept");
    assert_eq!(kept.points.len(), 4);
    assert_eq!(kept.points.iter().map(|p| p.mach).collect::<Vec<_>>(), nodes[..4]);
    assert!(notice(&app).starts_with("Kept 4 solved points"), "{}", notice(&app));
    // it reads as a partial table of the range, not as a fresh one, and nothing re-solves behind the user's back
    let (c, cond) = (&app.analyze().cfd, &app.analyze().cond);
    assert_eq!(c.status, bowshock_analyze::analyze::cfd::Status::Stale);
    assert_eq!(bowshock_analyze::analyze::cfd::partial_of(&c.plan, c.table.as_ref().unwrap(), cond.altitude, cond.mach), Some((4, nodes.len())));
    assert!(!solve_view::active(app.analyze()));
}

#[test]
fn discard_drops_the_points_and_a_cancel_with_fewer_than_two_points_offers_none() {
    let (mut app, serial) = app_with(&[Demo::Mid, Demo::Mid]);
    let script = events(Demo::Mid, &job(&app));
    feed(&mut app, serial, script);
    press(&mut app, Message::CfdCancel);
    assert!(app.analyze().cfd.stopped.is_some());
    press(&mut app, Message::CfdDiscard);
    assert!(app.analyze().cfd.stopped.is_none() && app.ctx().doc.rocket().cfd_table(1).is_none());
    assert!(!solve_view::active(app.analyze()));

    // Re-solve; this time the cancel comes after one point only
    press(&mut app, Message::Resolve);
    let serial = app.analyze().cfd.solving.as_ref().expect("Re-solve starts a solve").stream.serial();
    // the machines, then the first point's final field and the point itself
    let first: Vec<Event> = events(Demo::Mid, &job(&app)).into_iter().take_while(|e| !matches!(e, Event::Iteration(_))).take(4).collect();
    assert!(matches!(first.last(), Some(Event::Point(_))));
    feed(&mut app, serial, first);
    press(&mut app, Message::CfdCancel);
    assert!(app.analyze().cfd.solving.is_none() && app.analyze().cfd.stopped.is_none(), "one point is not a table");
    assert_eq!(notice(&app), "CFD solve cancelled");
    assert!(app.ctx().doc.rocket().cfd_table(1).is_none());
}

#[test]
fn a_finished_solve_is_stored_and_summarised() {
    let (mut app, serial) = app_with_angles(&[Demo::Done], false);
    let script = events(Demo::Done, &job(&app));
    feed(&mut app, serial, script);
    assert!(app.analyze().cfd.solving.is_none());
    let table = app.ctx().doc.rocket().cfd_table(1).expect("the table is stored");
    let total = table.points.len();
    // the toast is short (the status strip is narrow); the row under the provenance line has the whole account
    let toast = notice(&app);
    assert_eq!(toast, format!("Solved {total} points · 1 not converged · 8 min 53 s"));
    let (key, row) = app.analyze().cfd.summary.clone().expect("the summary row");
    assert_eq!(key, table.key);
    assert!(row.starts_with(&format!("Solved {total} Mach points in ")), "{row}");
    assert!(row.contains(" on Apple M1 Max · ") && row.contains("1 not settled (Mach 0.90)"), "{row}");
    assert!(row.contains(&format!("{} converged", total - 1)), "{row}");
    assert_eq!(app.analyze().cfd.status, bowshock_analyze::analyze::cfd::Status::Fresh);
    assert!(!solve_view::active(app.analyze()));
}

/// The solved jet of the stack's motor is opt-in (DESIGN3D item 58): the example has a motor, and without `BOWSHOCK_POWER_ON` its solve has no power-on node, so the full
/// solve costs what it did before the jet existed.
#[test]
fn the_motors_jet_is_not_solved_unless_asked_for() {
    const _: () = assert!(!bowshock_app_core::cfd_plan::POWER_ON, "the solved jet is off in the source");
    if bowshock_app_core::cfd_plan::power_on_requested() {
        return;
    }
    let (app, _) = app_with(&[Demo::Done]);
    let plan = app.analyze().cfd.plan.clone();
    assert!(plan.as_ref().as_ref().expect("the example maps").motor.is_some(), "the example flies a motor");
    assert!(job(&app).power_on.is_empty());
}

#[test]
fn the_script_runs_the_angles_after_the_drag_nodes_in_one_stream() {
    let (app, _) = app_with(&[Demo::AngleMid]);
    let job = job(&app);
    assert!(!job.stability.is_empty(), "the angles are on by default: the job has stability nodes");
    let t = tracked(job.units(), &events(Demo::AngleMid, &job));
    let (drag, stab) = (job.nodes.len(), job.stability.len());
    assert_eq!(t.total(), drag + stab, "a unit per drag node, then one per Mach number");
    assert_eq!(t.phase(), bowshock_analyze::analyze::solve::Phase::Stability);
    let (unit, live) = t.lives().next().unwrap();
    assert_eq!((unit.alpha_deg, live.iteration), (Some(bowshock_app_core::cfd_plan::LIFT_ALPHAS[0]), 600));
    let kept = stab / 2;
    assert_eq!(t.done_count(), drag + kept);
    assert_eq!(t.stability_kept().1, kept);
    // the picture is the curve of the angle once it runs
    assert_eq!(solve_view::plot_data(&t, None).curves.len(), 1);
    // the whole stream ends in one table with both parts
    let done = events(Demo::Done, &job);
    let Some(Event::Finished(Ok(table))) = done.last() else { panic!("a finished solve ends in its table") };
    assert_eq!(table.points.len(), drag);
    assert_eq!(table.lift.as_ref().map(|l| l.points.len()), Some(stab));
    assert_eq!(table.lift.as_ref().map(|l| l.key), Some(bowshock_app_core::cfd_plan::lift_key(job.plan.geometry, &job.stability)));
}

#[test]
fn a_solve_without_angles_is_the_drag_table_alone_and_asking_for_them_later_makes_it_stale() {
    let (mut app, serial) = app_with_angles(&[Demo::Done], false);
    let j = job(&app);
    assert!(j.stability.is_empty(), "the option is off: the job has drag nodes only");
    assert_eq!(solve_view::plot_data(&Tracker::new(j.units()), None).curves.len(), 1);
    feed(&mut app, serial, events(Demo::Done, &j));
    let table = app.ctx().doc.rocket().cfd_table(1).expect("stored");
    assert!(table.lift.is_none());
    assert_eq!(app.analyze().solve_status(), cfd::Status::Fresh, "asked for the drag alone, the drag is the whole table");
    // asking for the angles makes it stale (the table is shown meanwhile); turning them off again makes it fresh
    press(&mut app, Message::Angles(true));
    assert_eq!((app.analyze().solve_status(), app.analyze().cfd.status.clone()), (cfd::Status::Stale, cfd::Status::Fresh));
    press(&mut app, Message::Angles(false));
    assert_eq!(app.analyze().solve_status(), cfd::Status::Fresh);
}

#[test]
fn a_cancel_in_the_angles_keeps_the_drag_table_and_the_mach_numbers_solved() {
    let (mut app, serial) = app_with(&[Demo::AngleStopped]);
    let j = job(&app);
    feed(&mut app, serial, events(Demo::AngleStopped, &j));
    assert!(app.analyze().cfd.solving.is_none(), "the script ended in the cancel");
    let stopped = app.analyze().cfd.stopped.as_ref().expect("the drag points and the angles solved are on offer");
    let table = stopped.table.as_ref().expect("a table");
    let kept = j.stability.len() / 2;
    assert_eq!(table.points.len(), j.nodes.len());
    let lift = table.lift.as_ref().expect("the 3D angles that were in");
    assert_eq!(lift.points.len(), kept);
    assert_eq!(lift.key, bowshock_app_core::cfd_plan::lift_key(j.plan.geometry, &j.stability[..kept]), "the key is the partial list's: it reads as stale");
    assert_eq!(stopped.keep_label, format!("Keep {} points · {} at {kept} Mach", j.nodes.len(), if three_d() { "angles" } else { "3D" }));
    assert!(
        table
            .notes
            .iter()
            .any(|n| n.starts_with("Stopped early") && n.contains(if three_d() { "angle Mach numbers solved" } else { "3D Mach numbers solved" })),
        "{:?}",
        table.notes
    );
    assert!(app.ctx().doc.rocket().cfd_table(1).is_none(), "nothing is stored until Keep");
    press(&mut app, Message::CfdKeep);
    let stored = app.ctx().doc.rocket().cfd_table(1).expect("kept").clone();
    assert_eq!(stored.lift.as_ref().map(|l| l.points.len()), Some(kept));
    assert_eq!(notice(&app), format!("Kept {} points, {} at {kept} Mach numbers", j.nodes.len(), if three_d() { "angles" } else { "3D" }));
    // it is a partial table of the range, not a fresh one
    assert_eq!(app.analyze().solve_status(), cfd::Status::Stale);
}

#[test]
fn a_finished_solve_with_angles_is_stored_with_them_and_says_so() {
    let (mut app, serial) = app_with(&[Demo::Done]);
    let j = job(&app);
    feed(&mut app, serial, events(Demo::Done, &j));
    let table = app.ctx().doc.rocket().cfd_table(1).expect("stored").clone();
    assert_eq!(table.lift.as_ref().map(|l| l.points.len()), Some(j.stability.len()));
    assert_eq!(
        notice(&app),
        format!("Solved {} points and {} · 1 not converged · 11 min 12 s", table.points.len(), if three_d() { "the angles" } else { "3D stability" })
    );
    let (_, row) = app.analyze().cfd.summary.clone().expect("the account");
    assert!(
        row.starts_with(&format!(
            "Solved {} Mach points and {} at {} Mach numbers in ",
            table.points.len(),
            if three_d() { "the angles" } else { "3D stability" },
            j.stability.len()
        )),
        "{row}"
    );
    assert_eq!(app.analyze().solve_status(), cfd::Status::Fresh);
    assert_eq!(app.analyze().cfd.status, cfd::Status::Fresh);
}

#[test]
fn the_compute_setting_goes_with_the_solve_and_a_failed_connect_shows_on_the_screen() {
    use crate::app::settings::{Compute, Machine, MachineRef, Mode as ComputeMode};
    let mut app = App::with_example();
    app.analyze_mut().cfd.draft_first = false;
    app.analyze_mut().cfd.demo = [Demo::RemoteSetup].into_iter().collect();
    drop(app.update(AppMessage::Mode(Mode::Analyze)));
    let remote = Compute {
        machines: vec![Machine::parse("nobody@invalid.invalid")],
        mode: ComputeMode::Pick(MachineRef::Machine("nobody@invalid.invalid".into())),
        ..Compute::default()
    };
    app.ctx_mut().compute = remote.clone();
    // The solve the method starts carries it, and shows the set-up step where the device goes.
    drop(app.update(AppMessage::Analyze(Message::Method(Method::CfdTable))));
    let solving = app.analyze().cfd.solving.as_ref().expect("the method starts a solve");
    let (serial, job) = (solving.stream.serial(), job(&app));
    assert_eq!(job.compute, remote);
    feed(&mut app, serial, events(Demo::RemoteSetup, &job));
    let t = &app.analyze().cfd.solving.as_ref().unwrap().tracker;
    assert_eq!(t.device(), "");
    assert_eq!(t.machines()[0].state, MachineState::Connecting("Building the worker: Compiling bowshock-cfd v0.1.0 (31/118)".to_string()));
    assert!(solve_view::compact(app.analyze()).len() > 1);
    // A connect that fails is the solve's error: no table, the text on the screen, no CPU fallback.
    let why = bowshock_app_core::cfd_remote::error_text(
        "nobody@invalid.invalid",
        &bowshock_remote::RemoteError::Ssh("Could not resolve hostname invalid.invalid".to_string()),
    );
    feed(&mut app, serial, vec![Event::Finished(Err(why.clone()))]);
    assert!(app.analyze().cfd.solving.is_none());
    assert_eq!(app.analyze().cfd.failed.as_ref().map(|f| f.1.as_str()), Some(why.as_str()));
    assert!(notice(&app).contains("Could not resolve hostname"), "{}", notice(&app));
    assert!(app.ctx().doc.rocket().cfd_table(1).is_none());
}

#[test]
fn a_shared_solve_has_a_point_in_flight_per_machine_and_a_stop_keeps_what_the_machines_solved() {
    use bowshock_analyze::analyze::solve::MachineState;
    let (mut app, serial) = app_with(&[Demo::ShareMid]);
    let script = events(Demo::ShareMid, &job(&app));
    feed(&mut app, serial, script);
    let t = &app.analyze().cfd.solving.as_ref().expect("still solving").tracker;
    assert_eq!(t.machines().iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["This computer", "omarchy", "lab"]);
    assert_eq!(t.machines().iter().map(|m| m.done).collect::<Vec<_>>(), [3, 1, 0]);
    assert!(matches!(t.machines()[2].state, MachineState::Connecting(ref step) if step.starts_with("Building the worker")));
    let lives: Vec<(usize, usize)> = t.lives().map(|(_, l)| (l.machine, l.iteration)).collect();
    assert_eq!(lives, vec![(0, 1450), (1, 800)], "one point in flight on each machine that is ready");
    assert_eq!(solve_view::plot_data(t, None).live.len(), 2, "both are ringed on the chart");
    assert!(t.eta().is_some(), "the time left comes from the machines' combined rate");
    assert_eq!(t.device(), "NVIDIA GeForce RTX 3090, NVIDIA GeForce RTX 3080 Laptop GPU on omarchy");
    // the left panel lists the three machines under the device line
    assert!(solve_view::compact(app.analyze()).len() >= 8);

    // Cancel: the four points solved are a table, and it says which machines made it
    press(&mut app, Message::CfdCancel);
    let table = app.analyze().cfd.stopped.as_ref().and_then(|s| s.table.as_ref()).expect("four points are on offer");
    assert_eq!(table.points.len(), 4);
    assert_eq!(table.backend, "GPU (Luma) · NVIDIA GeForce RTX 3090 on this computer, NVIDIA GeForce RTX 3080 Laptop GPU on omarchy");
}

#[test]
fn a_shared_solve_has_a_run_in_flight_per_machine_in_the_angles_too() {
    let (mut app, serial) = app_with(&[Demo::AngleShareMid]);
    let j = job(&app);
    feed(&mut app, serial, events(Demo::AngleShareMid, &j));
    let t = &app.analyze().cfd.solving.as_ref().expect("still solving").tracker;
    let lives: Vec<(usize, Option<f64>, usize)> = t.lives().map(|(u, l)| (l.machine, u.alpha_deg, l.iteration)).collect();
    assert_eq!(lives, vec![(0, Some(bowshock_app_core::cfd_plan::LIFT_ALPHAS[0]), 600), (1, Some(bowshock_app_core::cfd_plan::LIFT_ALPHAS[0]), 900)]);
    assert_eq!(t.done_count(), j.nodes.len() + 2, "every drag node, then two Mach numbers at their angle");
    assert_eq!(solve_view::plot_data(t, None).live.len(), 2);
}

use bowshock_analyze::analyze::flow_view;

/// Whether the screens speak for the 3D engine (`BOWSHOCK_ENGINE=3d`): the app's tests hold under both settings.
fn three_d() -> bool {
    solver::Engine::from_env() == solver::Engine::Solver3
}

/// Plays the script of `demo` into the solve `serial` of `app`.
fn play(app: &mut App, serial: u64, demo: Demo) {
    let script = events(demo, &job(app));
    feed(app, serial, script);
}

#[test]
fn a_solve_in_flight_shows_the_latest_picture_of_its_point_and_a_remote_machine_says_why_there_is_none() {
    let (mut app, serial) = app_with(&[Demo::Mid]);
    play(&mut app, serial, Demo::Mid);
    let s = app.analyze().cfd.solving.as_ref().expect("still solving");
    let live = s.picture.as_ref().expect("the point in flight has shown its flow");
    assert_eq!(live.iteration, 1000, "the latest snapshot");
    assert!(live.cells() > 10_000, "the real grid of the body: {} cells", live.cells());
    assert_eq!(s.tracker.lives().next().map(|(u, _)| u.mach), Some(live.mach));
    // the viewer holds it, and no solve screen asks for a notice
    let info = app.analyze().flow.picture_info().expect("the viewer shows the picture");
    assert_eq!((info.0, info.1), (live.mach, 1000));
    assert_eq!(solve_view::live_notice(app.analyze(), &s.tracker), None);
    // a solve on a remote machine sends no snapshots: the picture area says so
    let (mut app, serial) = app_with(&[Demo::RemoteMid]);
    play(&mut app, serial, Demo::RemoteMid);
    let s = app.analyze().cfd.solving.as_ref().expect("still solving");
    let notice = solve_view::live_notice(app.analyze(), &s.tracker).expect("a notice");
    assert!(notice.starts_with("No live picture: solving on omarchy"), "{notice}");
    // the final field of each point that ended does arrive, and is the picture until the next point shows its own
    assert!(s.picture.is_some() && s.tracker.done_count() == 4);
}

#[test]
fn the_fields_of_a_finished_solve_are_kept_per_mach_node_for_the_session_and_dropped_with_the_geometry() {
    use bowshock_analyze::analyze::cfd::Status;
    let (mut app, serial) = app_with(&[Demo::Done]);
    play(&mut app, serial, Demo::Done);
    let table = app.ctx().doc.rocket().cfd_table(1).expect("the table is stored").clone();
    let store = &app.analyze().cfd.fields;
    assert_eq!(store.len(), table.points.len(), "a field for each Mach node");
    let mut bytes = 0;
    for p in &table.points {
        let f = store.get(&table, p.mach, 0.0).unwrap_or_else(|| panic!("no field at Mach {}", p.mach));
        assert_eq!(f.mach, p.mach);
        bytes += 4 * 4 * f.cells();
    }
    // session only: the document is far smaller than the fields and has none of them
    let saved = app.ctx().doc.rocket().to_bytes();
    assert!(saved.len() * 4 < bytes, "{} bytes saved against {bytes} of fields", saved.len());

    // the Flow field view shows the selected Mach number's field and the stepper moves it
    press(&mut app, Message::Flow(flow_view::Msg::Open(true)));
    let flow = &app.analyze().flow;
    assert!(flow.open);
    let first = flow.selected.expect("a Mach number is selected");
    assert_eq!(flow.picture_mach(), Some(first));
    let at = flow.machs.iter().position(|m| *m == first).unwrap();
    let step = if at + 1 < flow.machs.len() { 1 } else { -1 };
    press(&mut app, Message::Flow(flow_view::Msg::Step(step)));
    let next = app.analyze().flow.picture_mach().expect("the next point's picture");
    assert_ne!(next, first);
    assert_eq!(app.analyze().flow.selected, Some(next));
    // opening it closes the table view, and a new solve closes it
    press(&mut app, Message::Table(true));
    assert!(!app.analyze().flow.open);

    // another table of the same geometry (a file opened, an undo) has none of these fields
    press(&mut app, Message::Flow(flow_view::Msg::Open(true)));
    let other = bowshock_model::CfdTable { solved_at: table.solved_at + 1, ..table.clone() };
    assert!(app.ctx_mut().doc.store_cfd_table(other));
    press(&mut app, Message::Ignore);
    assert!(app.analyze().cfd.fields.get(app.analyze().cfd.table.as_ref().unwrap(), table.points[0].mach, 0.0).is_none());
    assert!(app.analyze().flow.picture_mach().is_none(), "the viewer says there is no field");

    // solved again, then the geometry changes: the table is stale and the fields are gone
    let (mut app, serial) = app_with(&[Demo::Done]);
    play(&mut app, serial, Demo::Done);
    assert!(!app.analyze().cfd.fields.is_empty());
    let nose = app.ctx().doc.rocket().parts()[0].id;
    app.ctx_mut().doc.edit("Lengthen nose", |r| r.set_dim(nose, bowshock_model::Dim::Length, 0.3));
    press(&mut app, Message::Ignore);
    assert_eq!(app.analyze().cfd.status, Status::Stale);
    assert!(app.analyze().cfd.fields.is_empty(), "dropped with the geometry they were solved for");
}

#[test]
fn a_stopped_solve_keeps_the_fields_of_its_points_with_the_table_it_keeps() {
    let (mut app, serial) = app_with(&[Demo::Mid]);
    play(&mut app, serial, Demo::Mid);
    press(&mut app, Message::CfdCancel);
    assert!(app.analyze().cfd.fields.is_empty(), "nothing before Keep");
    press(&mut app, Message::CfdKeep);
    let table = app.ctx().doc.rocket().cfd_table(1).expect("kept").clone();
    assert_eq!(app.analyze().cfd.fields.len(), 4);
    assert!(table.points.iter().all(|p| app.analyze().cfd.fields.get(&table, p.mach, 0.0).is_some()));
}

#[test]
fn the_3d_demos_show_a_finned_field_live_at_an_angle_node_and_two_angles_per_stability_mach_when_done() {
    // in flight at an angle node: the latest snapshot is a 3D field, and the viewer takes it as the scene
    let (mut app, serial) = app_with(&[Demo::Flow3dMid]);
    // the live picture follows what runs: the last drag node's field is the axisymmetric solver's (side view), the angles' the 3D scene
    let mut script = events(Demo::Flow3dMid, &job(&app));
    let drag_end = script.iter().rposition(|e| matches!(e, Event::Point(p) if p.alpha_deg.is_none())).expect("the drag nodes ended");
    let rest = script.split_off(drag_end + 1);
    feed(&mut app, serial, script);
    assert_eq!(app.analyze().flow.mode(), flow_view::Mode::Side, "a drag node is in 2D");
    feed(&mut app, serial, rest);
    let live = app.analyze().cfd.solving.as_ref().and_then(|s| s.picture.clone()).expect("the angle in flight has shown its flow");
    assert!(live.nk > 1 && live.iteration == 1000 && !live.fin_theta.is_empty(), "nk {} fins {:?}", live.nk, live.fin_theta);
    assert_eq!((live.alpha_deg, app.analyze().flow.mode()), (bowshock_app_core::cfd_plan::LIFT_ALPHAS[0], flow_view::Mode::Scene));
    assert!(app.analyze().flow.scene.picture().is_some());

    // done: a field for each drag node, and for each angle of each stability Mach number; the stepper walks the angles
    let (mut app, serial) = app_with(&[Demo::Flow3dDone]);
    play(&mut app, serial, Demo::Flow3dDone);
    let table = app.ctx().doc.rocket().cfd_table(1).expect("the table is stored").clone();
    let lift = table.lift.clone().expect("with its angles");
    let machs: Vec<f64> = lift.points.iter().map(|p| p.mach).fold(Vec::new(), |mut v, m| {
        if !v.contains(&m) {
            v.push(m);
        }
        v
    });
    let store = &app.analyze().cfd.fields;
    assert_eq!(store.len(), table.points.len() + machs.len());
    for &m in &machs {
        let angled: Vec<f64> = store.alphas_at(&table, m).into_iter().filter(|a| *a > 0.0).collect();
        assert_eq!(angled, bowshock_app_core::cfd_plan::LIFT_ALPHAS.to_vec(), "Mach {m}");
        assert!(store.has_mach(&table, m));
    }
    // a stability Mach number that is not a drag node has only its angles
    let mach = machs.iter().copied().find(|m| table.points.iter().all(|p| (p.mach - m).abs() > 1e-6)).expect("the stability nodes are not the table's");
    press(&mut app, Message::Flow(flow_view::Msg::Open(true)));
    press(&mut app, Message::Flow(flow_view::Msg::Pick(mach)));
    let flow = &app.analyze().flow;
    assert_eq!((flow.alphas.clone(), flow.selected_alpha), (bowshock_app_core::cfd_plan::LIFT_ALPHAS.to_vec(), Some(bowshock_app_core::cfd_plan::LIFT_ALPHAS[0])));
    assert!(flow.caption().contains(&format!("α {:.1}°", bowshock_app_core::cfd_plan::LIFT_ALPHAS[0])), "{}", flow.caption());
}

#[test]
fn a_stopped_solve_keeps_the_fields_of_the_angles_it_keeps() {
    let (mut app, serial) = app_with(&[Demo::Flow3dMid]);
    play(&mut app, serial, Demo::Flow3dMid);
    press(&mut app, Message::CfdCancel);
    let table = app.analyze().cfd.stopped.as_ref().and_then(|s| s.table.clone()).expect("the drag points and the angles solved are on offer");
    let kept = table.lift.as_ref().map_or(0, bowshock_app_core::cfd_wording::distinct_machs);
    assert!(kept > 0);
    assert!(app.analyze().cfd.fields.is_empty(), "nothing before Keep");
    press(&mut app, Message::CfdKeep);
    let store = &app.analyze().cfd.fields;
    assert_eq!(store.len(), table.points.len() + kept, "the drag nodes' fields and the angle of each kept Mach number; the running one is not kept");
}

/// A real solve of the example (GPU, minutes) through the app's own path: the events of the one `solve` (the drag nodes, then the 3D
/// angles with the live snapshots of a running angle and the final field of each) reach the app, which stores the table with its
/// angles and keeps the fields. `cargo nextest run --release -p bowshock a_real_solve --run-ignored only --no-capture` (through
/// `tools/gpuq/gpuq`).
#[test]
#[ignore = "solves the example's whole table, drag and 3D angles, on the GPU"]
fn a_real_solve_through_the_app_ends_with_its_table_and_fields_in_the_store() {
    // the screen's solve is scripted down to its set-up so that nothing else runs; the job it built is the real one
    let (mut app, serial) = app_with(&[Demo::RemoteSetup]);
    let job = job(&app);
    assert!(!job.stability.is_empty());
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = log.clone();
    let t = std::time::Instant::now();
    let result = cfd::solve(&job, &std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)), move |e| sink.lock().unwrap().push(e));
    let seconds = t.elapsed().as_secs_f64();
    let mut events = std::mem::take(&mut *log.lock().unwrap());
    let (snapshots, finals) =
        (events.iter().filter(|e| matches!(e, Event::Field(_))).count(), events.iter().filter(|e| matches!(e, Event::PointField { .. })).count());
    println!(
        "REAL solve {seconds:.1} s, {} drag nodes + {} stability nodes, {snapshots} live snapshots, {finals} final fields",
        job.nodes.len(),
        job.stability.len()
    );
    events.push(Event::Finished(result));
    feed(&mut app, serial, events);
    let table = app.ctx().doc.rocket().cfd_table(1).expect("the solve is stored").clone();
    assert!(table.lift.is_some(), "the 3D angles are in the table: {}", notice(&app));
    println!("REAL table {} points, lift {:?}; notice: {}", table.points.len(), table.lift.as_ref().map(|l| l.points.len()), notice(&app));
    assert_eq!(app.analyze().solve_status(), cfd::Status::Fresh);
    assert!(snapshots >= job.stability.len() && finals >= 2 * job.stability.len(), "{snapshots} snapshots, {finals} final fields");
    let store = &app.analyze().cfd.fields;
    for &m in &job.stability {
        assert_eq!(store.alphas_at(&table, m).iter().filter(|a| **a > 0.0).count(), 2, "Mach {m}: both angles have a field");
    }
    // the viewer shows a real one: cells in the hundreds of thousands, the fins, the angle on the caption
    press(&mut app, Message::Flow(flow_view::Msg::Open(true)));
    press(&mut app, Message::Flow(flow_view::Msg::Pick(job.stability[job.stability.len() / 2])));
    for _ in 0..2 {
        press(&mut app, Message::Flow(flow_view::Msg::AlphaStep(1)));
    }
    let flow = &app.analyze().flow;
    let picture = flow.scene.picture().expect("the 3D scene shows the real field");
    println!(
        "REAL field {} cells, {} wall faces, {} tiles, caption {}",
        picture.field.cells(),
        picture.field.walls.len(),
        picture.tiles.len(),
        flow.caption()
    );
    assert!(picture.field.cells() > 100_000 && !picture.field.fin_theta.is_empty() && picture.field.iteration > 100);
}

/// A real solve of the finless example with the 3D engine (`BOWSHOCK_ENGINE=3d`, GPU): the drag nodes are wedges, the angles the half domain on the base-wake grid.
/// The events reach the app like the legacy engine's, the drag nodes' final fields are wedge `Field3`s that the viewer shows side-on, and the table is stored.
/// `tools/gpuq/gpuq submit --host local --name engine3d-app -- env BOWSHOCK_ENGINE=3d cargo nextest run --release -p bowshock a_real_finless_3d_engine --run-ignored only --no-capture`.
#[test]
#[ignore = "BOWSHOCK_ENGINE=3d: solves a finless table and its angles with the 3D engine on the GPU"]
fn a_real_finless_3d_engine_table_through_the_app_has_wedge_fields() {
    assert_eq!(solver::Engine::from_env(), solver::Engine::Solver3, "run with BOWSHOCK_ENGINE=3d");
    let (mut app, serial) = app_with(&[Demo::RemoteSetup]);
    let mut job = (*job(&app)).clone();
    job.plan.fins = None;
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = log.clone();
    let t = std::time::Instant::now();
    let result = cfd::solve(&job, &std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)), move |e| sink.lock().unwrap().push(e));
    let seconds = t.elapsed().as_secs_f64();
    let mut events = std::mem::take(&mut *log.lock().unwrap());
    let (snapshots, finals) =
        (events.iter().filter(|e| matches!(e, Event::Field(_))).count(), events.iter().filter(|e| matches!(e, Event::PointField { .. })).count());
    println!(
        "ENGINE3D solve {seconds:.1} s, {} drag nodes + {} stability nodes, {snapshots} live snapshots, {finals} final fields",
        job.nodes.len(),
        job.stability.len()
    );
    events.push(Event::Finished(result));
    feed(&mut app, serial, events);
    let table = app.ctx().doc.rocket().cfd_table(1).expect("the solve is stored").clone();
    println!("ENGINE3D table {} points; lift {:?}; notice: {}", table.points.len(), table.lift.as_ref().map(|l| l.points.len()), notice(&app));
    println!("| Mach | Cd | pressure | base | quality |\n|---|---|---|---|---|");
    for p in &table.points {
        println!("| {:.2} | {:.4} | {:.4} | {:.4} | {:?} |", p.mach, p.cd, p.pressure, p.base, p.quality);
    }
    assert_eq!(table.points.len(), job.nodes.len(), "every drag node gave a point");
    assert!(table.lift.is_some(), "the angles are in the table");
    let store = &app.analyze().cfd.fields;
    let drag_field = store.get(&table, table.points[table.points.len() / 2].mach, 0.0).expect("a wedge field at a drag node").clone();
    println!(
        "ENGINE3D drag field: {} cells, symmetry {:?}, caption M {} a {}",
        drag_field.cells(),
        drag_field.symmetry,
        drag_field.mach,
        drag_field.alpha_deg
    );
    assert!(matches!(drag_field.symmetry, solver::Symmetry::Axisymmetric { .. }));
    // the viewer shows it side-on, like a 2D field
    let mach = drag_field.mach;
    press(&mut app, Message::Flow(flow_view::Msg::Open(true)));
    press(&mut app, Message::Flow(flow_view::Msg::Pick(mach)));
    assert_eq!(app.analyze().flow.mode(), flow_view::Mode::Side);
}
