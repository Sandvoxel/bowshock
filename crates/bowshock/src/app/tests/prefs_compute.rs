use super::*;
use bowshock_app_core::cfd_remote::Probe;
use crate::app::settings::{Machine, MachineRef, Mode, Settings};
use crate::app::{worker, Ctx};
use bowshock_chrome::prefs::compute::{Choice, ComputeMessage, ComputeState, Test};

fn press(state: &mut ComputeState, ctx: &mut Ctx, m: ComputeMessage) {
    drop(state.update(m, ctx));
}

#[test]
fn machines_are_added_switched_labelled_and_removed_and_every_change_is_kept() {
    let file = std::env::temp_dir().join(format!("bowshock_compute_prefs_{}.json", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let mut app = App::with_example();
    app.ctx_mut().settings_file = Some(file.clone());
    let ctx = app.ctx_mut();
    let mut state = ComputeState::default();
    let kept = || Settings::load(Some(&file)).compute;

    press(&mut state, ctx, ComputeMessage::AddText("nobody@invalid.invalid".into()));
    assert!(ctx.compute.machines.is_empty(), "typing adds nothing");
    press(&mut state, ctx, ComputeMessage::Add);
    press(&mut state, ctx, ComputeMessage::AddText("me@box:2200".into()));
    press(&mut state, ctx, ComputeMessage::Add);
    press(&mut state, ctx, ComputeMessage::AddText("me@box:2200".into()));
    press(&mut state, ctx, ComputeMessage::Add);
    assert_eq!(ctx.compute.machines.iter().map(Machine::key).collect::<Vec<_>>(), ["nobody@invalid.invalid", "me@box:2200"], "no duplicate");
    assert!(state.add_text.is_empty() || state.add_text == "me@box:2200");
    assert_eq!(kept(), ctx.compute);

    // Pick one: the machine; then switch it off and the pick moves to one that can be used.
    press(&mut state, ctx, ComputeMessage::Pick(Choice { which: MachineRef::Machine("me@box:2200".into()), name: "me@box:2200".into() }));
    assert_eq!(kept().mode, Mode::Pick(MachineRef::Machine("me@box:2200".into())));
    press(&mut state, ctx, ComputeMessage::Toggle("me@box:2200".into(), false));
    assert_eq!(ctx.compute.mode, Mode::Pick(MachineRef::This));
    assert!(!kept().machines[1].enabled);

    // Share: the machines that are on.
    press(&mut state, ctx, ComputeMessage::Share(true));
    assert_eq!(ctx.compute.places().unwrap().len(), 2, "this computer and the one that is on");
    press(&mut state, ctx, ComputeMessage::UseThis(false));
    assert_eq!(kept().places().unwrap().len(), 1);
    press(&mut state, ctx, ComputeMessage::Label("nobody@invalid.invalid".into(), "Lab".into()));
    assert_eq!(kept().machines[0].name(), "Lab");
    press(&mut state, ctx, ComputeMessage::Label("nobody@invalid.invalid".into(), " ".into()));
    assert_eq!(kept().machines[0].name(), "nobody@invalid.invalid");

    // A machine that is off is not tested, and one that is removed goes.
    press(&mut state, ctx, ComputeMessage::Test("me@box:2200".into()));
    assert_eq!(state.test_of("me@box:2200"), &Test::Idle);
    press(&mut state, ctx, ComputeMessage::Remove("me@box:2200".into()));
    assert_eq!(kept().machines.len(), 1);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn a_test_reports_its_steps_and_its_end_per_machine_and_a_stale_one_is_ignored() {
    let mut app = App::with_example();
    let ctx = app.ctx_mut();
    ctx.settings_file = None;
    ctx.compute.machines = vec![Machine::parse("a@x"), Machine::parse("b@y")];
    let mut state = ComputeState::default();
    // `Test` starts a thread; here the messages it would send are played by hand.
    state.runs.insert("a@x".into(), (7, worker::spawn_iter(7, Vec::<()>::new(), |_, ()| ()).1));
    state.tests.insert("a@x".into(), Test::Running("Connecting".into()));
    press(&mut state, ctx, ComputeMessage::Probe("a@x".into(), 6, Probe::Done(Ok("stale".into()))));
    assert_eq!(state.test_of("a@x"), &Test::Running("Connecting".into()), "another serial is ignored");
    press(&mut state, ctx, ComputeMessage::Probe("a@x".into(), 7, Probe::Status("Building the worker".into())));
    assert_eq!(state.test_of("a@x"), &Test::Running("Building the worker".into()));
    press(&mut state, ctx, ComputeMessage::Probe("a@x".into(), 7, Probe::Done(Ok("RTX 3080 on omarchy".into()))));
    assert_eq!(state.test_of("a@x"), &Test::Ok("RTX 3080 on omarchy".into()));
    assert_eq!(ctx.compute_devices.get("a@x").map(String::as_str), Some("RTX 3080 on omarchy"));
    assert_eq!(state.test_of("b@y"), &Test::Idle, "the other machine is untouched");
    // a failure drops what the machine was known to be
    state.runs.insert("a@x".into(), (8, worker::spawn_iter(8, Vec::<()>::new(), |_, ()| ()).1));
    press(&mut state, ctx, ComputeMessage::Probe("a@x".into(), 8, Probe::Done(Err("Remote GPU a@x: could not connect".into()))));
    assert_eq!(state.test_of("a@x"), &Test::Failed("Remote GPU a@x: could not connect".into()));
    assert!(ctx.compute_devices.is_empty());
}
