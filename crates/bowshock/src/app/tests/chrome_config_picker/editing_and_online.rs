//! Tests of motor chooser online search/download and configuration editing (in-place edit, copy, staging, pods, ballast).

use bowshock_chrome::chrome::config_picker::{quick, DownloadTarget, Effect, Message, Outcome, Picker, Remote, FEW_LOCAL};
use bowshock_chrome::chrome::Message as Chrome;
use bowshock_model::{InternalKind, PartId};
use bowshock_motors::thrustcurve::{RemoteMotor, TcError};
use bowshock_sim::from_model;
use iced::keyboard::key::Named;

use super::{chooser, named, press, with_mount};
use crate::app::physics::MotorOrigin;
use crate::app::{App, Ctx, Message as AppMessage};

fn remote(id: &str, designation: &str) -> RemoteMotor {
    RemoteMotor {
        motor_id: id.into(),
        designation: designation.into(),
        manufacturer: "AeroTech".into(),
        diameter: 0.038,
        length: 0.25,
        total_impulse: 600.0,
        availability: "regular".into(),
        data_files: 1,
        ..Default::default()
    }
}

fn search_generation(picker: &mut Picker, ctx: &mut Ctx) -> u64 {
    picker.update(Message::SearchOnline, ctx);
    picker
        .take_effects()
        .into_iter()
        .find_map(|effect| match effect {
            Effect::Search(generation, _) => Some(generation),
            _ => None,
        })
        .expect("an online search was requested")
}

fn pick_online(picker: &mut Picker, ctx: &mut Ctx, row: usize, expected: &RemoteMotor) -> DownloadTarget {
    picker.update(Message::Pick(row), ctx);
    picker
        .take_effects()
        .into_iter()
        .find_map(|effect| match effect {
            Effect::Download(target, motor) if *motor == *expected => Some(target),
            _ => None,
        })
        .expect("the online result was requested")
}

/// A configuration "Base" with motors `a` and `b` in a cluster of two mounts and a ballast, the active one being another
/// configuration; returns the base's id, the two mounts and three distinct fitting motors.
fn base_configuration(app: &mut App) -> (u64, PartId, PartId, [usize; 3]) {
    let first = with_mount(app);
    let tube = app.ctx().doc.rocket().motor_mounts()[0].parent;
    let second = app
        .ctx_mut()
        .doc
        .edit("Second mount", |r| {
            r.attach_internal(tube, 0.5, InternalKind::InnerTube { outer_diameter: 0.040, thickness: 0.001, length: 0.34, motor_mount: true, overhang: 0.0 })
        })
        .unwrap();
    app.sync();
    let ctx = app.ctx_mut();
    let picker = Picker::open(ctx).unwrap();
    let fits = picker.listed.clone();
    let [a, b, c] = [fits[0], fits[1], fits[2]];
    let motor = |i: usize| from_model::motor_ref(&ctx.physics.motors().motors[i]);
    let (ra, rb) = (motor(a), motor(b));
    let base = ctx.doc.edit("Base", |r| {
        let base = r.active_config_id();
        r.set_motor(base, first, Some(ra)).unwrap();
        r.set_motor_delay(base, first, 6.0).unwrap();
        r.set_motor(base, second, Some(rb)).unwrap();
        r.rename_configuration(base, "Base");
        r.set_ballast(base, Some(bowshock_model::Ballast { mass: 0.05, station: 0.5 })).unwrap();
        // Another configuration is the active one.
        let other = r.add_configuration("Other");
        r.select_configuration(other);
        base
    });
    app.sync();
    (base, first, second, [a, b, c])
}

#[test]
fn the_online_search_is_offered_only_for_a_text_that_finds_few_motors() {
    let (mut app, mut picker, _) = chooser();
    let ctx = app.ctx_mut();
    assert!(!picker.offers_online(), "nothing typed");
    picker.update(Message::Search("cesaroni".into()), ctx);
    assert!(picker.listed.len() >= FEW_LOCAL && !picker.offers_online(), "many motors here");
    picker.update(Message::Search("j350".into()), ctx);
    assert!(!picker.listed.is_empty() && picker.listed.len() < FEW_LOCAL && picker.offers_online());
    picker.update(Message::Search("zzq".into()), ctx);
    assert!(picker.listed.is_empty() && picker.offers_online());
    picker.update(Message::Search("z".into()), ctx);
    assert!(!picker.offers_online(), "one character is not a query");
    // Asking takes the text to the live search, once; the answer for an older text is dropped.
    picker.update(Message::Search("zzq".into()), ctx);
    picker.take_effects();
    picker.update(Message::SearchOnline, ctx);
    assert!(picker.busy());
    let effects = picker.take_effects();
    let [Effect::Search(generation, text), Effect::ScrollTo(_)] = effects.as_slice() else { panic!("expected search and scroll") };
    assert_eq!(text, "zzq");
    picker.update(Message::Results(0, Ok(vec![remote("a", "OLD")])), ctx);
    assert_eq!(picker.remote, Remote::Searching);
    picker.update(Message::Results(*generation, Ok(vec![remote("b", "ZZQ1")])), ctx);
    assert!(matches!(&picker.remote, Remote::Results(r) if r[0].designation == "ZZQ1"));
    assert!(picker.online_asked());
    // Typing on makes the results those of another text: the offer comes back.
    picker.update(Message::Search("zzqx".into()), ctx);
    assert!(!picker.online_asked() && picker.offers_online());
    // Offline: a clear state, and the local motors still list.
    picker.update(Message::Search("zzq".into()), ctx);
    let generation = search_generation(&mut picker, ctx);
    picker.update(Message::Results(generation, Err(TcError::Unreachable("dns error".into()))), ctx);
    assert_eq!(picker.remote, Remote::Failed("ThrustCurve unreachable".into()));
    picker.update(Message::Search(String::new()), ctx);
    assert!(!picker.listed.is_empty());
    // Clearing the text and searching for nothing asks nothing.
    picker.update(Message::SearchOnline, ctx);
    assert_eq!(picker.remote, Remote::Idle);
    // A text with many motors here (no offer row in the table) still goes online from the search button.
    picker.update(Message::Search("cesaroni".into()), ctx);
    assert!(!picker.offers_online());
    picker.update(Message::SearchOnline, ctx);
    assert!(picker.busy() && picker.remote_query == "cesaroni");
}

#[test]
fn picking_an_online_result_downloads_caches_and_selects_it() {
    let (mut app, mut picker, mount) = chooser();
    let ctx = app.ctx_mut();
    picker.update(Message::Search("I284W".into()), ctx);
    let generation = search_generation(&mut picker, ctx);
    let i284 = ctx.physics.motors().find("I284W").unwrap().clone();
    let at = ctx.physics.motors().position(&i284.id).unwrap();
    let known = RemoteMotor { motor_id: i284.thrustcurve_id().unwrap().into(), ..remote("", "I284W") };
    let new = remote("ffffffffffffffffffffffff", "I999Z");
    picker.update(Message::Results(generation, Ok(vec![known.clone(), new.clone()])), ctx);
    // A catalogue motor is fetched fresh; the download replaces the snapshot's copy in place and is selected.
    let target = pick_online(&mut picker, ctx, 0, &known);
    let before = ctx.physics.motors().len();
    picker.update(Message::Downloaded(target, Ok(Box::new(i284.clone()))), ctx);
    assert_eq!(ctx.physics.motors().len(), before);
    assert_eq!(ctx.physics.motor_origin(at), MotorOrigin::Downloaded);
    assert_eq!((picker.search.as_str(), picker.choices[&mount].motor), ("I284W", at));
    // Picked again, the cached copy is selected without a request.
    picker.update(Message::Pick(0), ctx);
    assert!(picker.take_effects().iter().all(|e| !matches!(e, Effect::Download(..))));
    assert_eq!(picker.choices[&mount].motor, at);
    // A motor the catalogue lacks is downloaded and added.
    let target = pick_online(&mut picker, ctx, 1, &new);
    assert!(picker.busy());
    let mut motor = i284.clone();
    motor.id = new.id();
    motor.designation = "I999Z".into();
    picker.update(Message::Downloaded(target, Ok(Box::new(motor))), ctx);
    assert_eq!(ctx.physics.motors().len(), before + 1);
    let index = ctx.physics.motors().position(&new.id()).unwrap();
    assert_eq!(ctx.physics.motor_origin(index), MotorOrigin::Downloaded);
    assert_eq!((picker.search.as_str(), picker.choices[&mount].motor), ("I999Z", index));
    assert!(picker.listed.contains(&index));
    // A failed download says why and leaves the selection alone.
    let failed = remote("fffffffffffffffffffffffe", "I998Z");
    let generation = search_generation(&mut picker, ctx);
    picker.update(Message::Results(generation, Ok(vec![failed.clone()])), ctx);
    let target = pick_online(&mut picker, ctx, 0, &failed);
    picker.update(Message::Downloaded(target, Err(TcError::Unreachable("timeout".into()))), ctx);
    assert_eq!(picker.download_error.as_deref(), Some("ThrustCurve unreachable"));
    assert_eq!(picker.choices[&mount].motor, index);
}

#[test]
fn editing_swaps_a_motor_in_place_keeping_the_id_the_name_and_the_other_slots() {
    let mut app = App::new();
    let (base, first, second, [a, b, c]) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let others = ctx.doc.rocket().configurations().iter().filter(|x| x.id != base).cloned().collect::<Vec<_>>();
    let before = ctx.doc.rocket().configuration(base).unwrap().clone();
    let active = ctx.doc.rocket().active_config_id();
    let revision = ctx.doc.revision();
    let mut picker = Picker::edit(ctx, base).unwrap();
    assert_eq!(ctx.doc.rocket().active_config_id(), active);
    assert_eq!(ctx.doc.revision(), revision, "opening an inactive configuration does not make an undo step");
    assert_eq!((picker.choices[&first].motor, picker.choices[&second].motor, picker.choices[&first].delay), (a, b, 6.0));
    assert_eq!(picker.name, "Base");
    assert_eq!(picker.blocked(ctx), Some("Nothing changed"));
    picker.update(Message::Select(c), ctx);
    assert_eq!(picker.blocked(ctx), None);
    assert_eq!(picker.update(Message::Apply, ctx), Outcome::Close);
    assert_eq!(ctx.doc.undo_label(), Some("Edit configuration"));

    let rocket = ctx.doc.rocket();
    assert_eq!(rocket.active_config_id(), base);
    let after = rocket.configuration(base).unwrap();
    assert_eq!(after.id, base);
    assert_eq!(after.name, "Base");
    assert_eq!(after.slot(first).unwrap().motor.as_ref().unwrap().id, ctx.physics.motors().motors[c].id);
    assert_ne!(after.slot(first).unwrap().motor, before.slot(first).unwrap().motor);
    // Every other slot, the ballast and the other configurations are as they were.
    assert_eq!(after.slot(second), before.slot(second));
    assert_eq!(after.ballast, before.ballast);
    assert_eq!(rocket.configurations().len(), others.len() + 1);
    assert!(others.iter().all(|o| rocket.configuration(o.id) == Some(o)));
    // Undo puts the motor back.
    let _ = ctx.doc.undo();
    assert_eq!(ctx.doc.rocket().configuration(base), Some(&before));
    assert_eq!(ctx.doc.rocket().active_config_id(), active);
}

#[test]
fn editing_renames_without_touching_the_motor_or_its_delay() {
    let mut app = App::new();
    let (base, first, _, _) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let before = ctx.doc.rocket().configuration(base).unwrap().slot(first).unwrap().clone();
    let mut picker = Picker::edit(ctx, base).unwrap();
    picker.update(Message::Name("  Windy  ".into()), ctx);
    picker.update(Message::Apply, ctx);
    let slot = ctx.doc.rocket().configuration(base).unwrap().slot(first).unwrap().clone();
    assert_eq!(ctx.doc.rocket().configuration(base).unwrap().name, "Windy");
    assert_eq!(slot, before, "the picker has no delay or plug control: the Inspector owns them");

    // An empty name goes back to being named after the motors.
    let mut picker = Picker::edit(ctx, base).unwrap();
    picker.update(Message::Name(String::new()), ctx);
    picker.update(Message::Apply, ctx);
    assert!(ctx.doc.rocket().configuration(base).unwrap().name.is_empty());
}

#[test]
fn save_as_copy_applies_the_edit_to_a_duplicate_and_leaves_the_original() {
    let mut app = App::new();
    let (base, first, second, [_, _, c]) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let original = ctx.doc.rocket().configuration(base).unwrap().clone();
    let count = ctx.doc.rocket().configurations().len();
    let active = ctx.doc.rocket().active_config_id();
    let mut picker = Picker::edit(ctx, base).unwrap();
    picker.update(Message::Select(c), ctx);
    picker.update(Message::BallastMass(0.09), ctx);
    picker.update(Message::BallastStation(0.3), ctx);
    assert_eq!(picker.update(Message::SaveCopy, ctx), Outcome::Close);
    let rocket = ctx.doc.rocket();
    assert_eq!(rocket.configurations().len(), count + 1);
    assert_eq!(rocket.configuration(base), Some(&original));
    let copy = rocket.active_configuration();
    assert_ne!(copy.id, base);
    assert_eq!(copy.name, "Base copy");
    assert_eq!(copy.slot(first).unwrap().motor.as_ref().unwrap().id, ctx.physics.motors().motors[c].id);
    assert_eq!(copy.slot(second), original.slot(second));
    assert_eq!(copy.ballast, Some(bowshock_model::Ballast { mass: 0.09, station: 0.3 }));
    // One undo removes the copy.
    let _ = ctx.doc.undo();
    assert_eq!(ctx.doc.rocket().configurations().len(), count);
    assert_eq!(ctx.doc.rocket().active_config_id(), active);
}

#[test]
fn a_staged_rocket_can_set_each_stages_mount() {
    let mut app = App::new();
    let rocket = bowshock_model::Rocket::from_bytes(include_bytes!("../../../../assets/examples/two_stage.bowshock")).unwrap();
    app.ctx_mut().doc.replace(rocket, None);
    app.sync();
    let ctx = app.ctx_mut();
    let stages = ctx.physics.stages();
    assert_eq!(stages.len(), 2);
    let mut picker = Picker::open(ctx).unwrap();
    let lower = picker.mount();
    assert!(stages[0].mounts.contains(&lower.id));
    let upper_id = stages[1].mounts[0];
    let one = *picker.listed.last().unwrap();
    picker.update(Message::Select(one), ctx);
    picker.update(Message::Mount(upper_id), ctx);
    let upper = picker.mount();
    assert_ne!(upper.id, lower.id);
    assert!(picker.listed.iter().all(|&m| picker.problems[m].is_none()));
    let two = picker.listed[picker.listed.len() / 2];
    picker.update(Message::Select(two), ctx);
    assert_eq!((picker.choices[&lower.id].motor, picker.choices[&upper.id].motor), (one, two));
    // What the other stage holds is part of what a quick flight is for.
    let key = picker.quick_key(ctx, two).unwrap();
    let alone = quick::digest(std::iter::empty());
    assert_ne!(key.others, alone);
    // Using them sets both mounts of one new configuration.
    let before = ctx.doc.rocket().configurations().len();
    assert_eq!(picker.update(Message::Add, ctx), Outcome::Close);
    let rocket = ctx.doc.rocket();
    assert_eq!(rocket.configurations().len(), before + 1);
    let config = rocket.active_configuration();
    let db = &ctx.physics.motors().motors;
    assert_eq!(config.slot(lower.id).unwrap().motor.as_ref().unwrap().id, db[one].id);
    assert_eq!(config.slot(upper.id).unwrap().motor.as_ref().unwrap().id, db[two].id);
}

#[test]
fn ballast_and_name_apply_as_one_edit_and_undo_together() {
    let mut app = App::new();
    let (base, _, _, _) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let before = ctx.doc.rocket().configuration(base).unwrap().clone();
    let active = ctx.doc.rocket().active_config_id();
    let revision = ctx.doc.revision();
    let mut picker = Picker::edit(ctx, base).unwrap();
    picker.update(Message::BallastMass(0.0), ctx);
    assert_eq!(ctx.doc.rocket().configuration(base), Some(&before));
    picker.update(Message::BallastMass(0.05), ctx);
    let initial = picker.quick_key(ctx, picker.chosen_motor().unwrap()).expect("fitting motor");
    picker.update(Message::BallastStation(0.3), ctx);
    assert_ne!(picker.quick_key(ctx, picker.chosen_motor().unwrap()), Some(initial), "moving draft ballast invalidates quick-flight answers");
    picker.update(Message::Name("Wind setup".into()), ctx);
    assert_eq!(ctx.doc.revision(), revision);
    assert_eq!(picker.update(Message::Apply, ctx), Outcome::Close);
    let applied = ctx.doc.rocket().configuration(base).unwrap();
    assert_eq!(applied.name, "Wind setup");
    assert_eq!(applied.ballast, Some(bowshock_model::Ballast { mass: 0.05, station: 0.3 }));
    let _ = ctx.doc.undo();
    assert_eq!(ctx.doc.rocket().configuration(base), Some(&before));
    assert_eq!(ctx.doc.rocket().active_config_id(), active);
}

#[test]
fn cancel_discards_the_name_motor_and_ballast_draft_after_switching_mounts() {
    let mut app = App::new();
    let (base, first, second, [_, _, next]) = base_configuration(&mut app);
    let before = app.ctx().doc.rocket().clone();
    let revision = app.ctx().doc.revision();
    let _ = app.update(AppMessage::Chrome(Chrome::EditConfig(base)));
    assert!(app.chrome.picker_open());
    for message in [Message::Mount(second), Message::Select(next), Message::Mount(first), Message::Name("Draft".into()), Message::BallastMass(0.0)] {
        let _ = app.update(AppMessage::Chrome(Chrome::Picker(message)));
    }
    let _ = app.update(AppMessage::Cancel);
    assert!(!app.chrome.picker_open());
    assert_eq!(app.ctx().doc.rocket(), &before);
    assert_eq!(app.ctx().doc.revision(), revision);
}

#[test]
fn configuration_deletion_requires_the_menu_command_and_explains_the_last_row() {
    use iced::mouse;

    let mut app = App::new();
    let (base, _, _, _) = base_configuration(&mut app);
    let before = app.ctx().doc.rocket().clone();
    let _ = app.update(AppMessage::Chrome(Chrome::ToggleConfigMenu));
    let messages: Vec<_> = {
        let mut ui = iced_test::simulator(app.chrome.overlay(app.ctx()).unwrap());
        let point = ui.find("Base").unwrap().visible_bounds().unwrap().center();
        ui.point_at(point);
        let _ = ui.simulate([iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right))]);
        ui.into_messages().collect()
    };
    for message in messages {
        let _ = app.update(AppMessage::Chrome(message));
    }
    assert_eq!(app.ctx().doc.rocket(), &before, "right-clicking must not delete or switch configurations");
    let messages: Vec<_> = {
        let mut ui = iced_test::simulator(app.chrome.overlay(app.ctx()).unwrap());
        ui.click("Delete").expect("each row offers Delete");
        ui.into_messages().collect()
    };
    for message in messages {
        let _ = app.update(AppMessage::Chrome(message));
    }
    assert!(app.ctx().doc.rocket().configuration(base).is_none());
    let mut ui = iced_test::simulator(app.chrome.overlay(app.ctx()).unwrap());
    ui.click("Delete").expect("Delete is visible but disabled");
    assert!(!ui.into_messages().any(|m| matches!(m, Chrome::DeleteConfig(_))));
}

#[test]
fn inspector_motor_chooser_targets_the_second_mount_of_the_same_stage() {
    use bowshock_build::build::inspector::Message as Inspector;
    use iced_test::futures::futures::{FutureExt, StreamExt};
    use iced_test::runtime::Action;

    let mut app = App::new();
    let (base, first, second, [_, _, next]) = base_configuration(&mut app);
    let _ = app.update(AppMessage::Chrome(Chrome::SelectConfig(base)));
    app.ctx_mut().select_parts(&[first]);
    let original = app.ctx().doc.rocket().configuration(base).unwrap().clone();
    let next_id = app.ctx().physics.motors().motors[next].id.clone();
    let task = app.update(AppMessage::Inspector(Inspector::OpenChooser(second)));
    let mut stream = iced_test::runtime::task::into_stream(task).unwrap();
    let Some(Some(Action::Output(message))) = stream.next().now_or_never() else { panic!("expected the chooser request") };
    let _ = app.update(message);
    assert!(app.chrome.picker_open());
    let _ = app.update(AppMessage::Chrome(Chrome::Picker(Message::Select(next))));
    let _ = app.update(AppMessage::Chrome(Chrome::Picker(Message::Apply)));
    let applied = app.ctx().doc.rocket().configuration(base).unwrap();
    assert_eq!(applied.slot(first), original.slot(first));
    assert_eq!(applied.slot(second).unwrap().motor.as_ref().unwrap().id, next_id);
}

#[test]
fn a_pod_mount_can_be_selected_and_fitted_without_changing_the_core() {
    let mut app = App::new();
    let (base, first, _, [_, _, next]) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let tube = ctx.doc.rocket().motor_mounts()[0].parent;
    let pod_mount = ctx.doc.edit("Mount in pod", |r| {
        use bowshock_model::{PodBody, RadialKind};
        let pod = r.attach_radial(tube, 0.3, 0.0, 2, RadialKind::Pod { gap: 0.0, body: PodBody::standard(0.1, 1.0) }).unwrap();
        let pod_tube = r.radial(pod).unwrap().kind.pod_body().unwrap().parts()[1].id;
        r.attach_internal(pod_tube, 0.1, InternalKind::InnerTube { outer_diameter: 0.040, thickness: 0.001, length: 0.34, motor_mount: true, overhang: 0.0 })
            .unwrap()
    });
    let original = ctx.doc.rocket().configuration(base).unwrap().clone();
    let mut picker = Picker::edit(ctx, base).unwrap();
    picker.update(Message::Mount(pod_mount), ctx);
    assert!(picker.mount().pod.is_some());
    picker.update(Message::Select(next), ctx);
    assert_eq!(picker.update(Message::Apply, ctx), Outcome::Close);
    let applied = ctx.doc.rocket().configuration(base).unwrap();
    assert_eq!(applied.slot(first), original.slot(first));
    assert_eq!(applied.slot(pod_mount).unwrap().motor.as_ref().unwrap().id, ctx.physics.motors().motors[next].id);
}

#[test]
fn search_enter_does_not_apply_a_hidden_inherited_pick() {
    let mut app = App::new();
    let (base, _, _, _) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let before = ctx.doc.rocket().clone();
    let mut picker = Picker::edit(ctx, base).unwrap();
    picker.update(Message::Name("Draft name".into()), ctx);
    picker.update(Message::Search("no-such-test-motor-42".into()), ctx);
    assert!(picker.listed.is_empty());
    assert!(picker.chosen_motor().is_some());
    assert_eq!(picker.update(Message::Confirm, ctx), Outcome::Stay);
    assert_eq!(press(&mut picker, ctx, named(Named::Enter)), Outcome::Stay);
    assert_eq!(picker.blocked(ctx), Some("Pick a search result or clear the search"));
    assert_eq!(picker.update(Message::Apply, ctx), Outcome::Stay);
    assert_eq!(picker.update(Message::SaveCopy, ctx), Outcome::Stay);
    assert_eq!(ctx.doc.rocket(), &before);
}

#[test]
fn a_download_after_switching_mounts_is_cached_without_changing_either_pick() {
    let mut app = App::new();
    let (base, first, second, [a, b, _]) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let mut picker = Picker::edit(ctx, base).unwrap();
    let online = remote("fffffffffffffffffffffffd", "I997Z");
    picker.update(Message::Search(online.designation.clone()), ctx);
    let generation = search_generation(&mut picker, ctx);
    picker.update(Message::Results(generation, Ok(vec![online.clone()])), ctx);
    let target = pick_online(&mut picker, ctx, 0, &online);

    picker.update(Message::Mount(second), ctx);
    picker.update(Message::Search("My other query".into()), ctx);
    let mut motor = ctx.physics.motors().motors[a].clone();
    motor.id = online.id();
    motor.designation.clone_from(&online.designation);
    picker.update(Message::Downloaded(target, Ok(Box::new(motor))), ctx);
    let index = ctx.physics.motors().position(&online.id()).expect("stale completion can still cache the file");
    assert_eq!(ctx.physics.motor_origin(index), MotorOrigin::Downloaded);
    assert_eq!(picker.search, "My other query");
    assert_eq!((picker.choices[&first].motor, picker.choices[&second].motor), (a, b));
    assert_eq!(picker.chosen_motor(), Some(b));
}

#[test]
fn reopening_the_same_mount_cannot_use_the_old_pickers_download() {
    let (mut app, mut first, mount) = chooser();
    let ctx = app.ctx_mut();
    let online = remote("fffffffffffffffffffffffc", "I996Z");
    let request = |picker: &mut Picker, ctx: &mut Ctx| {
        picker.update(Message::Search("I996".into()), ctx);
        let generation = search_generation(picker, ctx);
        picker.update(Message::Results(generation, Ok(vec![online.clone()])), ctx);
        pick_online(picker, ctx, 0, &online)
    };
    let old_target = request(&mut first, ctx);
    first.update(Message::Cancel, ctx);
    let mut reopened = Picker::open(ctx).unwrap();
    let new_target = request(&mut reopened, ctx);
    let mut motor = ctx.physics.motors().find("I284W").unwrap().clone();
    motor.id = online.id();
    motor.designation.clone_from(&online.designation);
    reopened.update(Message::Downloaded(old_target, Ok(Box::new(motor.clone()))), ctx);
    assert_eq!(reopened.search, "I996");
    assert!(!reopened.choices.contains_key(&mount));
    reopened.update(Message::Downloaded(new_target, Ok(Box::new(motor))), ctx);
    assert_eq!(reopened.search, "I996Z");
    assert_eq!(Some(reopened.choices[&mount].motor), ctx.physics.motors().position(&online.id()));
}
