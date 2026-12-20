//! Ejection charges, vents, friction fit, the test log and motor-mount overhang.

use bowshock_model::{Dim, InternalKind, PartId, Rocket};

use super::build_inspector_fx::Fx;
use crate::app::{Message as AppMessage, Selection};
use bowshock_build::build::inspector::edit::Field;
use bowshock_build::build::inspector::{part, Message};
use bowshock_model::Anchor;

/// The rows' parameters for part `id` of the fixture's rocket, with `flight` (if any).
fn params<'a>(fx: &'a Fx, id: PartId, flight: Option<std::rc::Rc<bowshock_app_core::health::Flight>>) -> part::Params<'a> {
    let form = bowshock_build::build::inspector::form::Form { ctx: fx.app.ctx(), limit: None, first: None };
    part::Params { form, state: &fx.state, rocket: fx.rocket(), id, flight, link: None, copy: 0 }
}

/// Adds a charge by the parachute hint's button and returns it, the example's chute opening the nose joint.
fn add_charge(fx: &mut Fx) -> PartId {
    let chute = fx.internal(|p| matches!(p.kind, InternalKind::Parachute { .. }));
    fx.send(Message::AddCharge(chute));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Add ejection charge"));
    let Selection::Part(id) = fx.app.ctx().selection else { panic!("the new charge is selected") };
    id
}

#[test]
fn the_parachute_hint_shows_only_while_no_charge_fires_its_joint_and_adding_one_changes_no_recovery() {
    let mut fx = Fx::new();
    let chute = fx.internal(|p| matches!(p.kind, InternalKind::Parachute { .. }));
    let tube = fx.rocket().parts()[1].id;
    let joints = |r: &Rocket| (r.recovery_issues(), format!("{:?}", r.recovery_plan().devices), format!("{:?}", r.recovery_plan().joints));
    let before = joints(fx.rocket());
    assert_eq!(bowshock_build::build::inspector::ejection::hint(&params(&fx, chute, None), chute, tube).len(), 1);
    // The old per-joint rows are gone: the rows of a parachute are the recovery rows and nothing about pins.
    let charge = add_charge(&mut fx);
    assert!(fx.rocket().charge_setup(charge).is_some());
    assert_eq!(fx.rocket().charges_at(tube), vec![charge], "it fires the joint the chute opens");
    assert!(bowshock_build::build::inspector::ejection::hint(&params(&fx, chute, None), chute, tube).is_empty());
    // A charge is planning only: the recovery plan and its issues are the same with it.
    assert_eq!(joints(fx.rocket()), before);
    fx.undo();
    assert!(fx.rocket().charge_parts().is_empty());
    assert_eq!(bowshock_build::build::inspector::ejection::hint(&params(&fx, chute, None), chute, tube).len(), 1);
}

#[test]
fn the_charge_rows_edit_the_setup_one_undo_step_each_and_scrubs_merge() {
    use bowshock_build::build::inspector::ejection::ChargeEdit;
    use bowshock_model::{JointFit, PinKind, PSI};
    let mut fx = Fx::new();
    let id = add_charge(&mut fx);
    let auto = fx.rocket().charge(id).expect("a compartment");
    assert!((auto.sized_pressure / PSI - 15.0).abs() < 1e-9);
    assert!(!auto.stored);

    fx.send(Message::Charge(id, ChargeEdit::Pins(2), false));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Edit shear pins"));
    assert_eq!(fx.rocket().charge_setup(id).unwrap().pins, 2);
    fx.send(Message::Charge(id, ChargeEdit::Pin(PinKind::Nylon440), false));
    assert!((fx.rocket().charge(id).unwrap().required - (2.0 * PinKind::Nylon440.upper() + JointFit::Normal.friction())).abs() < 1e-9);

    // A scrubbed charge is one step.
    for charge in [0.002, 0.003, 0.004] {
        fx.send(Message::Charge(id, ChargeEdit::Charge(Some(charge)), true));
    }
    fx.send(Message::Charge(id, ChargeEdit::Charge(Some(0.004)), false));
    assert_eq!(fx.rocket().charge_setup(id).unwrap().charge, Some(0.004));
    fx.undo();
    assert_eq!(fx.rocket().charge_setup(id).unwrap().charge, None);
    assert_eq!(fx.rocket().charge_setup(id).unwrap().pins, 2, "only the charge went");

    // Right-click back to automatic.
    fx.send(Message::Charge(id, ChargeEdit::Charge(Some(0.005)), false));
    fx.send(Message::Charge(id, ChargeEdit::Charge(None), false));
    assert_eq!(fx.rocket().charge_setup(id).unwrap().charge, None);

    // A custom pin takes its strength.
    fx.send(Message::Charge(id, ChargeEdit::Pin(PinKind::Custom(100.0)), false));
    fx.send(Message::Charge(id, ChargeEdit::PinStrength(120.0), true));
    assert_eq!(fx.rocket().charge_setup(id).unwrap().pin, PinKind::Custom(120.0));

    // The rows build.
    assert!(bowshock_build::build::inspector::ejection::rows(&params(&fx, id, None), id).len() > 8);
}

#[test]
fn a_backup_charge_is_sized_from_its_primary_and_the_joint_is_chosen_by_the_part_aft_of_it() {
    use bowshock_build::build::inspector::ejection::ChargeEdit;
    use bowshock_model::{backup_mass, ChargeRole, ChargeSetup};
    let mut fx = Fx::new();
    let primary = add_charge(&mut fx);
    let tube = fx.rocket().parts()[1].id;
    fx.app.ctx_mut().doc.edit("second tube", |r| r.insert(2, bowshock_model::PartKind::BodyTube { length: 0.3, diameter: 0.0762 }).unwrap());
    let sized = fx.rocket().charge(primary).unwrap().sized;
    // Alone, a backup is sized by the backup rule from the calculator's charge.
    fx.send(Message::Charge(primary, ChargeEdit::Role(ChargeRole::Backup), false));
    let alone = fx.rocket().charge(primary).unwrap();
    assert!((alone.recommended - backup_mass(sized)).abs() < 1e-12 && !alone.stored);
    fx.send(Message::Charge(primary, ChargeEdit::Role(ChargeRole::Primary), false));
    // With a primary on the joint, a backup is sized from the primary's charge as entered.
    fx.send(Message::Charge(primary, ChargeEdit::Charge(Some(0.004)), false));
    let backup = fx
        .app
        .ctx_mut()
        .doc
        .edit("backup", |r| {
            r.attach_internal(tube, 0.3, bowshock_model::InternalKind::EjectionCharge { setup: ChargeSetup { role: ChargeRole::Backup, ..Default::default() } })
        })
        .unwrap();
    assert_eq!(fx.rocket().charges_at(tube).len(), 2);
    assert!((fx.rocket().charge(backup).unwrap().recommended - backup_mass(0.004)).abs() < 1e-12);
    // The rows say the pins follow the primary: no pin rows, so fewer rows than for the primary.
    let (follow, own) = (
        bowshock_build::build::inspector::ejection::rows(&params(&fx, backup, None), backup).len(),
        bowshock_build::build::inspector::ejection::rows(&params(&fx, primary, None), primary).len(),
    );
    assert!(follow < own);

    // The joint: the ends of the tube are offered, the choice is stored by the part aft of the joint and undone as a step.
    let options = fx.rocket().charge_joint_options(primary);
    assert!(!options.is_empty() && options.iter().all(|j| j.between.0 == tube || j.between.1 == tube));
    let other = options.iter().find(|j| j.between.1 != tube).copied().expect("the tube's other end is a joint");
    fx.send(Message::Charge(primary, ChargeEdit::Joint(Some(other.between.1)), false));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set charge joint"));
    assert_eq!(fx.rocket().charge_joint(primary).unwrap().between, other.between);
    fx.undo();
    assert_eq!(fx.rocket().charge_setup(primary).unwrap().joint, None);
}

#[test]
fn the_vent_rows_store_holes_on_a_tube_one_undo_step_each() {
    use bowshock_build::build::inspector::ejection::VentEdit;
    use bowshock_model::{Vent, VENT_MIN_COUNT};
    let mut fx = Fx::new();
    let tube = fx.rocket().parts()[1].id;
    fx.select(tube);
    assert!(fx.rocket().can_vent(tube) && fx.rocket().vent(tube).is_none());
    fx.send(Message::Vent(tube, VentEdit::On(true), false));
    assert_eq!(fx.rocket().vent(tube), Some(Vent::default()));
    assert_eq!(fx.rocket().vent(tube).unwrap().count, VENT_MIN_COUNT);
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set vent holes"));
    fx.send(Message::Vent(tube, VentEdit::Count(5), false));
    for d in [0.003, 0.004, 0.005] {
        fx.send(Message::Vent(tube, VentEdit::Diameter(Some(d)), true));
    }
    fx.send(Message::Vent(tube, VentEdit::Diameter(Some(0.005)), false));
    assert_eq!(fx.rocket().vent(tube), Some(Vent { count: 5, diameter: Some(0.005) }));
    fx.undo();
    assert_eq!(fx.rocket().vent(tube), Some(Vent { count: 5, diameter: None }), "the scrub is one step");
    fx.send(Message::Vent(tube, VentEdit::On(false), false));
    assert!(fx.rocket().vent(tube).is_none());
    // The rows build either way, and a part that cannot be vented has none.
    assert!(!bowshock_build::build::inspector::ejection::vent_rows(&params(&fx, tube, None), tube).is_empty());
    let nose = fx.rocket().parts()[0].id;
    assert!(bowshock_build::build::inspector::ejection::vent_rows(&params(&fx, nose, None), nose).is_empty());
}

#[test]
fn the_charge_inspector_edits_the_bays_vent_and_the_flight_load_follows() {
    use bowshock_build::build::inspector::ejection::VentEdit;
    use bowshock_model::Vent;
    let mut fx = Fx::new();
    let id = add_charge(&mut fx);
    let tube = fx.rocket().charge(id).unwrap().compartment.part;
    // Sealed: the trapped air adds to the load.
    let sealed = bowshock_app_core::health::fly(fx.rocket(), fx.app.ctx().physics.motors()).expect("flies");
    let before = sealed.joints.iter().find(|j| j.aft == tube).expect("the joint opens").load;
    assert!(!fx.rocket().charge(id).unwrap().vented);
    // The suggestion from the charge's own row is the tube's stored vent, one undo step.
    let count = fx.rocket().vent_report(tube).unwrap().count;
    fx.send(Message::Vent(tube, VentEdit::Suggested(count), false));
    assert_eq!(fx.rocket().vent(tube), Some(Vent { count, diameter: None }));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Apply suggested vent holes"));
    assert!(fx.rocket().charge(id).unwrap().vented);
    let vented = bowshock_app_core::health::fly(fx.rocket(), fx.app.ctx().physics.motors()).expect("flies");
    let after = vented.joints.iter().find(|j| j.aft == tube).unwrap().load;
    assert!(before.trapped_air > 0.0 && after.trapped_air < before.trapped_air, "{} -> {}", before.trapped_air, after.trapped_air);
    // More holes bleed more: the bay's over-pressure falls with the count.
    let bay_peak = |fx: &Fx| {
        bowshock_app_core::health::fly(fx.rocket(), fx.app.ctx().physics.motors()).unwrap().joints.iter().find(|j| j.aft == tube).unwrap().bay.unwrap().peak
    };
    let few = bay_peak(&fx);
    fx.send(Message::Vent(tube, VentEdit::Count(12), false));
    assert!(bay_peak(&fx) <= few);
    assert!(after.peak <= before.peak);
    // The rows build with and without the holes.
    assert!(!bowshock_build::build::inspector::ejection::rows(&params(&fx, id, Some(std::rc::Rc::new(vented))), id).is_empty());
    fx.undo();
    fx.undo();
    assert!(fx.rocket().vent(tube).is_none());
}

#[test]
fn the_flight_asks_the_pins_of_each_joint_that_opens_and_the_charge_rows_say_so() {
    use bowshock_build::build::inspector::ejection::ChargeEdit;
    use bowshock_model::PIN_SAFETY;
    let mut fx = Fx::new();
    let id = add_charge(&mut fx);
    let tube = fx.rocket().parts()[1].id;
    let flight = std::rc::Rc::new(bowshock_app_core::health::fly(fx.rocket(), fx.app.ctx().physics.motors()).expect("the example flies"));
    let report = flight.joints.iter().find(|j| j.aft == tube).expect("the nose joint opens in the flight");
    assert!(report.open_at > 1.0, "it opens at the top, not on the pad: {}", report.open_at);
    assert!(report.load.peak >= 0.0 && report.load.peak.is_finite() && report.load.drag.is_finite());
    // The pins the flight asks for hold it with the safety, and the setup that has them is judged to hold.
    let e = fx.rocket().charge(id).unwrap();
    let check = e.pin_check(report.load.peak);
    assert!(check.friction_enough || check.recommended >= 2);
    assert_eq!(check.holds, e.holds >= PIN_SAFETY * report.load.peak);
    fx.send(Message::Charge(id, ChargeEdit::Pins(check.recommended), false));
    let held = fx.rocket().charge(id).unwrap();
    assert!(held.pin_check(report.load.peak).holds, "{} N holds {} N with the safety", held.holds, report.load.peak);
    // The rows show the flight's load once there is a flight.
    let with = bowshock_build::build::inspector::ejection::rows(&params(&fx, id, Some(flight)), id).len();
    let without = bowshock_build::build::inspector::ejection::rows(&params(&fx, id, None), id).len();
    assert!(with > without);
}

#[test]
fn the_fit_sets_the_friction_hold_and_the_leak_and_the_hold_is_typed_over_per_joint() {
    use bowshock_build::build::inspector::ejection::ChargeEdit;
    use bowshock_model::{JointFit, FRICTION_LOOSE, FRICTION_NORMAL};
    let mut fx = Fx::new();
    let id = add_charge(&mut fx);
    let normal = fx.rocket().charge(id).unwrap();
    assert_eq!((normal.fit, normal.friction), (JointFit::Normal, FRICTION_NORMAL));
    fx.send(Message::Charge(id, ChargeEdit::Fit(JointFit::Loose), false));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set joint fit"));
    let loose = fx.rocket().charge(id).unwrap();
    assert_eq!(loose.friction, FRICTION_LOOSE);
    assert!(loose.leak_area > normal.leak_area && loose.friction < normal.friction);
    // A typed friction hold wins over the fit's and goes back with the badge.
    fx.send(Message::Charge(id, ChargeEdit::Friction(Some(90.0)), false));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Edit friction hold"));
    assert!((fx.rocket().charge(id).unwrap().friction - 90.0).abs() < 1e-9);
    fx.send(Message::Charge(id, ChargeEdit::Friction(None), false));
    assert_eq!(fx.rocket().charge(id).unwrap().friction, FRICTION_LOOSE);
    // The fit changes the bay's over-pressure in the flight: a looser fit bleeds more.
    let tube = fx.rocket().charge(id).unwrap().compartment.part;
    let peak = |fx: &Fx| {
        bowshock_app_core::health::fly(fx.rocket(), fx.app.ctx().physics.motors()).unwrap().joints.iter().find(|j| j.aft == tube).unwrap().bay.unwrap().peak
    };
    let slack = peak(&fx);
    fx.send(Message::Charge(id, ChargeEdit::Fit(JointFit::Tight), false));
    assert!(peak(&fx) > slack, "a tight fit leaks less than a loose one");
}

#[test]
fn a_low_flight_gets_the_friction_fit_recommendation_and_a_high_load_still_gets_pins() {
    let mut fx = Fx::new();
    let id = add_charge(&mut fx);
    let tube = fx.rocket().parts()[1].id;
    let system = fx.app.ctx().settings.units;
    let flight = bowshock_app_core::health::fly(fx.rocket(), fx.app.ctx().physics.motors()).expect("the example flies");
    let report = flight.joints.iter().find(|j| j.aft == tube).expect("the nose joint opens in the flight");
    let e = fx.rocket().charge(id).unwrap();
    let check = e.pin_check(report.load.peak);
    assert!(check.friction_enough && check.recommended == 0, "{} N of load against {} N of friction", report.load.peak, check.friction);
    let (_, chip, note) = bowshock_build::build::inspector::ejection::pins_needed(&e, &check, system);
    assert_eq!(chip, "none");
    assert!(note.starts_with("Friction fit is enough (no shear pins)"), "{note}");
    // A load the friction cannot hold with the safety: pins, at least two.
    let high = e.pin_check(e.friction);
    assert!(!high.friction_enough && high.recommended >= 2);
    let (_, chip, note) = bowshock_build::build::inspector::ejection::pins_needed(&e, &high, system);
    assert!(chip.contains("too few") && note.contains("× 2-56"), "{chip} / {note}");
}

#[test]
fn the_test_log_adds_edits_and_deletes_shots() {
    use bowshock_build::build::inspector::ejection::ChargeEdit;
    let mut fx = Fx::new();
    let id = add_charge(&mut fx);
    let grams = fx.rocket().charge(id).unwrap().charge;
    fx.send(Message::Charge(id, ChargeEdit::AddTest, false));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Add test shot"));
    let shot = fx.rocket().charge_setup(id).unwrap().tests[0].clone();
    assert!((shot.charge - grams).abs() < 1e-12 && !shot.passed && shot.date.len() == 10);
    fx.send(Message::Charge(id, ChargeEdit::TestPassed(0, true), false));
    for note in ["l", "le", "left"] {
        fx.send(Message::Charge(id, ChargeEdit::TestNote(0, note.to_string()), false));
    }
    fx.undo();
    assert!(fx.rocket().charge_setup(id).unwrap().tests[0].passed && fx.rocket().charge_setup(id).unwrap().tests[0].note.is_empty(), "the typing is one step");
    fx.send(Message::Charge(id, ChargeEdit::DeleteTest(0), false));
    assert!(fx.rocket().charge_setup(id).unwrap().tests.is_empty());
    fx.undo();
    // The inspector keeps one line for the tests, whatever the log holds: the log itself is in the Ground tests window.
    let with = bowshock_build::build::inspector::ejection::rows(&params(&fx, id, None), id).len();
    for _ in 0..3 {
        fx.send(Message::Charge(id, ChargeEdit::AddTest, false));
    }
    assert_eq!(bowshock_build::build::inspector::ejection::rows(&params(&fx, id, None), id).len(), with, "the rows do not grow with the log");
}

#[test]
fn the_ground_tests_window_logs_a_shot_on_its_charge_and_undoes_it() {
    use bowshock_build::build::inspector::ejection::ChargeEdit;
    use bowshock_build::build::inspector::ground_tests::Message as Window;
    let mut fx = Fx::new();
    // Without charges, opening Ground tests is ignored.
    let _ = fx.app.update(AppMessage::GroundTests(Window::Show));
    assert!(!fx.app.ground_tests().is_open());
    let id = add_charge(&mut fx);
    let _ = fx.app.update(AppMessage::GroundTests(Window::Show));
    assert!(fx.app.ground_tests().is_open());
    let step = fx.rocket().charge(id).unwrap().ladder()[0];
    let _ = fx.app.update(AppMessage::GroundTests(Window::Edit(id, ChargeEdit::AddTestAt(step), false)));
    let _ = fx.app.update(AppMessage::GroundTests(Window::Edit(id, ChargeEdit::TestPassed(0, true), false)));
    let tests = &fx.rocket().charge_setup(id).unwrap().tests;
    assert_eq!(tests.len(), 1);
    assert!((tests[0].charge - step).abs() < 1e-12 && tests[0].passed);
    // Other edits stay out while it is open; Undo works and Escape closes it.
    let _ = fx.app.update(AppMessage::Mode(crate::app::Mode::Simulate));
    assert_eq!(fx.app.ctx().mode, crate::app::Mode::Build, "the window takes the screen");
    fx.undo();
    assert!(!fx.rocket().charge_setup(id).unwrap().tests[0].passed);
    fx.undo();
    assert!(fx.rocket().charge_setup(id).unwrap().tests.is_empty());
    // Undoing away the last charge while open auto-closes the window.
    fx.undo();
    assert!(fx.rocket().charge_parts().is_empty());
    assert!(!fx.app.ground_tests().is_open());
}

#[test]
fn the_charge_inspector_reveals_its_log_and_the_ground_test_footer_stays_clickable() {
    use bowshock_build::build::inspector::ground_tests::Message as Window;
    use bowshock_model::{ChargeRole, ChargeSetup, TestShot};
    use bowshock_ui::widgets::target;
    use iced::advanced::widget::operation::Outcome;
    use iced::Widget;
    use iced_test::futures::futures::{FutureExt, StreamExt};
    use iced_test::runtime::{task, Action};

    let mut fx = Fx::new();
    let primary = add_charge(&mut fx);
    let tube = fx.rocket().parts()[1].id;
    let shot = TestShot { date: "2026-12-10".into(), charge: 0.002, passed: true, note: String::new() };
    let backup = fx.app.ctx_mut().doc.edit("Set up ground test logs", |r| {
        let mut setup = r.charge_setup(primary).unwrap().clone();
        setup.tests = vec![shot.clone(); 20];
        r.set_charge_setup(primary, setup);
        let setup = ChargeSetup { role: ChargeRole::Backup, tests: vec![TestShot { passed: false, ..shot }], ..ChargeSetup::default() };
        let backup = r.attach_internal(tube, 0.3, InternalKind::EjectionCharge { setup }).unwrap();
        r.set_name(backup, Some("Backup test charge".into()));
        backup
    });
    let size = iced::Size::new(bowshock_chrome::chrome::MIN_WIDTH, 640.0);
    let _ = fx.app.update(AppMessage::GroundTests(Window::Show));
    {
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), size, fx.app.ground_tests().view(fx.app.ctx()).unwrap());
        assert!(ui.find("1/2 tested").unwrap().visible_bounds().is_some(), "only one charge on this joint has a pass");
        assert!(ui.find("Tested").unwrap().visible_bounds().is_some());
        assert!(ui.find("Backup test charge").unwrap().visible_bounds().is_none(), "the backup starts below the long primary log");
    }
    let _ = fx.app.update(AppMessage::GroundTests(Window::Close));
    fx.select(backup);
    let section = {
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(size.width, 900.0), fx.app.view());
        ui.click(target::id(target::SECTION, "Ground tests")).unwrap();
        let message = ui.into_messages().find(|m| matches!(m, AppMessage::Inspector(Message::Section(_)))).unwrap();
        assert!(
            matches!(message, AppMessage::Inspector(Message::Section(bowshock_ui::widgets::accordion::Message::Toggle { id: "ground_tests", .. }))),
            "{message:?}"
        );
        message
    };
    let _ = fx.app.update(section);
    assert_eq!(fx.app.ctx().selection, Selection::Part(backup));
    assert_eq!(fx.app.inspector.accordion.open(part::accordion_key(fx.rocket(), backup), Some("geometry")), Some("ground_tests"));
    let open = {
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(size.width, 900.0), fx.app.view());
        ui.click(iced::widget::Id::new("ground-test-reveal")).unwrap();
        ui.into_messages().find(|m| matches!(m, AppMessage::Inspector(_))).unwrap()
    };
    let mut request = task::into_stream(fx.app.update(open)).unwrap();
    let Some(Some(Action::Output(message))) = request.next().now_or_never() else { panic!("expected a ground tests request") };
    let scroll = fx.app.update(message);
    let close = {
        let view = fx.app.ground_tests().view(fx.app.ctx()).unwrap().map(AppMessage::GroundTests);
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), size, view);
        if let Some(mut stream) = task::into_stream(scroll) {
            while let Some(Some(Action::Widget(mut operation))) = stream.next().now_or_never() {
                loop {
                    ui.operate(operation.as_mut());
                    match operation.finish() {
                        Outcome::Chain(next) => operation = next,
                        _ => break,
                    }
                }
            }
        }
        let _ = ui.simulate([iced::Event::Window(iced::window::Event::RedrawRequested(iced::time::Instant::now()))]);
        assert!(ui.find("Backup test charge").unwrap().visible_bounds().is_some(), "opening from the inspector brings the backup into view");
        assert!(ui.find("Untested").unwrap().visible_bounds().is_some(), "a failed shot does not mark a charge tested");
        ui.click("Copy sheet").unwrap();
        assert!(ui.drain().any(|m| matches!(m, AppMessage::GroundTests(Window::CopySheet))));
        ui.click("Done").unwrap();
        ui.into_messages().find(|m| matches!(m, AppMessage::GroundTests(Window::Close))).unwrap()
    };
    let _ = fx.app.update(close);
    assert!(!fx.app.ground_tests().is_open());
}

#[test]
fn a_motor_mount_can_be_typed_out_of_the_back_and_up_out_of_the_front_of_its_tube() {
    let mut fx = Fx::new();
    let mount = fx.internal(|p| p.kind.is_motor_mount());
    fx.select(mount);
    let parent = fx.rocket().internal(mount).unwrap().parent;
    let (fore, aft) = fx.rocket().part_span(parent).unwrap();
    assert_eq!(fx.state.anchor(fx.rocket(), mount), Anchor::Bottom);
    let (was, was_aft) = (fx.rocket().dry_mass(), fx.rocket().part_span(mount).unwrap().1);
    // Offset +40 mm from the bottom: the mount's aft end is 40 mm behind the tube's.
    fx.send(Message::Edit(Field::Dim(Dim::Position), 0.04, false));
    assert_eq!(fx.state.limit, None);
    assert!((fx.rocket().part_span(mount).unwrap().1 - (aft + 0.04)).abs() < 1e-9);
    assert!(fx.rocket().dry_mass().cg > was.cg, "the mass moved aft with the mount");
    // A longer mount, set from the fore end, runs up through the top of the tube (its aft end stays put).
    let length = fx.rocket().dim(mount, Dim::Length).unwrap();
    fx.send(Message::Edit(Field::Dim(Dim::ForeLength), aft - fore + 0.1, false));
    assert_eq!(fx.state.limit, None);
    let (mount_fore, mount_aft) = fx.rocket().part_span(mount).unwrap();
    assert!((mount_aft - (aft + 0.04)).abs() < 1e-9 && (mount_fore - (fore - 0.06)).abs() < 1e-9 && mount_aft - mount_fore > length);
    fx.undo();
    assert!((fx.rocket().dim(mount, Dim::Length).unwrap() - length).abs() < 1e-12);
    fx.undo();
    assert!((fx.rocket().part_span(mount).unwrap().1 - was_aft).abs() < 1e-9);
}

/// The finish select offers `Custom…` (starting from the part's own roughness) and, once chosen, the part's `Custom (60 µm)`; the roughness
/// field edits it, and every step is undoable.
#[test]
fn a_custom_finish_is_chosen_edited_and_undone() {
    use bowshock_model::Finish;
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    let finish_of = |fx: &Fx| fx.rocket().radial(fin).unwrap().finish;
    let preset = finish_of(&fx);
    assert!(!matches!(preset, Finish::Custom(_)));

    let options = part::finish_options(Some(preset));
    let labels: Vec<&str> = options.iter().map(|(_, l)| l.as_str()).collect();
    assert_eq!(options.len(), 6);
    assert_eq!(labels[5], "Custom…");
    assert_eq!(options[5].0.roughness(), preset.roughness(), "Custom… starts from the part's own roughness");

    // Choose it, then type 60 µm.
    fx.send(Message::Finish(options[5].0));
    assert!(matches!(finish_of(&fx), Finish::Custom(_)));
    fx.send(Message::Edit(Field::Roughness, 60e-6, false));
    assert_eq!(finish_of(&fx), Finish::Custom(60_000));
    assert_eq!(part::finish_options(Some(finish_of(&fx)))[5].1, "Custom (60 µm)");
    assert_eq!(fx.rocket().requires(), bowshock_model::FormatVersion { major: 1, minor: 1 }, "a document that uses it needs a 1.1 reader");

    // Scrubbing is one step; the undo labels say what changed.
    for um in [61e-6, 63e-6, 66e-6] {
        fx.send(Message::Edit(Field::Roughness, um, true));
    }
    fx.send(Message::Edit(Field::Roughness, 66e-6, false));
    assert_eq!(finish_of(&fx), Finish::Custom(66_000));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Edit roughness"));
    fx.undo();
    assert_eq!(finish_of(&fx), Finish::Custom(60_000), "the scrub is one step");
    fx.undo();
    assert!(matches!(finish_of(&fx), Finish::Custom(_)));
    fx.undo();
    assert_eq!(finish_of(&fx), preset, "back to the preset");
    assert_eq!(fx.rocket().requires(), bowshock_model::FORMAT_BASE, "and a 1.0 reader opens it again");
    fx.redo();
    assert!(matches!(finish_of(&fx), Finish::Custom(_)));
}
