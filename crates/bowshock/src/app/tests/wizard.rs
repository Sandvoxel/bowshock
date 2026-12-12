use super::*;
use crate::app::wizard::{diameter_presets, motor_options, Message as Wiz, NewRocketWizard};
use crate::app::Mode;
use bowshock_model::InternalKind;
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::{balance, warnings, Level, Phase};

#[test]
fn wizard_builds_valid_stable_rocket_with_chosen_parameters() {
    let mut app = App::new();
    let _ = app.update(Message::Mode(Mode::Analyze));
    let _ = app.update(Message::NewWizard);
    assert!(app.wizard().is_open());

    let _ = app.update(Message::Wizard(Wiz::DiameterPreset(0.1016)));
    assert!((app.wizard().body_length - 0.813).abs() < 1e-3, "body length auto-scales to ~8x diameter");
    let _ = app.update(Message::Wizard(Wiz::BodyLength(0.90)));
    let _ = app.update(Message::Wizard(Wiz::NoseShape(NoseShape::VonKarman)));
    let _ = app.update(Message::Wizard(Wiz::FinCount(4)));
    let _ = app.update(Message::Wizard(Wiz::MotorDiameter(0.054)));
    let _ = app.update(Message::Wizard(Wiz::Create));

    assert!(!app.wizard().is_open());
    assert_eq!(app.ctx.mode, Mode::Build);
    let r = app.ctx.doc.rocket();
    assert_eq!(r.parts().len(), 2);
    assert!(matches!(r.parts()[0].kind, PartKind::NoseCone { shape: NoseShape::VonKarman, diameter, .. } if (diameter - 0.1016).abs() < 1e-6));
    assert!(matches!(r.parts()[1].kind, PartKind::BodyTube { length, diameter } if (length - 0.90).abs() < 1e-6 && (diameter - 0.1016).abs() < 1e-6));

    let fins = r.radials().iter().find(|p| matches!(p.kind, RadialKind::FinSet { .. })).expect("fins");
    assert_eq!(fins.count, 4);

    let mounts = r.motor_mounts();
    assert_eq!(mounts.len(), 1);
    assert!((mounts[0].inner_diameter - 0.054).abs() <= 0.0005, "mount bore {}", mounts[0].inner_diameter);

    assert!(r.internals().iter().any(|p| matches!(p.kind, InternalKind::Parachute { .. })), "has parachute");
    assert!(!r.flights().is_empty(), "has a default flight");

    let db = app.ctx.physics.motors();
    let bal = balance(r, db, Phase::Full, 0.3, 0.0, true).expect("balance");
    assert!(bal.margin_cal >= 1.0, "stable margin: {:.2} cal", bal.margin_cal);
    let errs: Vec<_> = warnings(r, db, &bal).into_iter().filter(|w| w.level == Level::Err).collect();
    assert!(errs.is_empty(), "unexpected errors: {errs:?}");
}

#[test]
fn motor_options_filter_to_smaller_or_minimum_diameter() {
    let opts_38 = motor_options(0.038);
    let labels_38: Vec<String> = opts_38.iter().map(|o| o.label()).collect();
    assert_eq!(labels_38, ["24 mm", "29 mm", "Minimum diameter"]);
    assert!(opts_38.last().unwrap().minimum_diameter);

    let opts_3in = motor_options(0.0762);
    let labels_3in: Vec<String> = opts_3in.iter().map(|o| o.label()).collect();
    assert_eq!(labels_3in, ["24 mm", "29 mm", "38 mm", "54 mm", "75 mm"]);
    assert!(opts_3in.iter().all(|o| !o.minimum_diameter));
}

#[test]
fn wizard_presets_shapes_and_minimum_diameter_all_build_valid_stable_rockets() {
    let db = MotorDb::bundled();
    let shapes = [NoseShape::TangentOgive, NoseShape::VonKarman, NoseShape::Conical, NoseShape::Elliptical];
    for (i, (label, d)) in diameter_presets().into_iter().enumerate() {
        let mut w = NewRocketWizard::new();
        w.diameter = d;
        w.body_length = (8.0 * d * 1000.0).round() / 1000.0;
        w.nose_shape = shapes[i % shapes.len()];
        w.fin_count = if i % 2 == 0 { 3 } else { 4 };
        for opt in [motor_options(d).first().copied().unwrap(), motor_options(d).last().copied().unwrap()] {
            w.motor_diameter = opt.diameter;
            let r = w.build(&db);
            let bal = balance(&r, &db, Phase::Full, 0.3, 0.0, true).expect("balance");
            assert!(bal.margin_cal >= 1.0, "{label} ({}, {} fins, {:?}) unstable: {:.2} cal", opt.label(), w.fin_count, w.nose_shape, bal.margin_cal);
            let errs: Vec<_> = warnings(&r, &db, &bal).into_iter().filter(|w| w.level == Level::Err).collect();
            assert!(errs.is_empty(), "{label} ({}) errors: {errs:?}", opt.label());
        }
    }
}

#[test]
fn wizard_modal_cancels_on_escape_and_guards_unsaved_edits() {
    let mut app = App::new();
    let _ = app.update(Message::NewWizard);
    assert!(app.wizard().is_open());
    let _ = app.update(Message::Cancel);
    assert!(!app.wizard().is_open());
    assert!(app.ctx.doc.rocket().parts().is_empty());

    // Unsaved changes open the Save-changes modal first.
    let _ = app.update(Message::Example);
    app.ctx.doc.edit("Rename", |r| r.name = "Changed".into());
    let _ = app.update(Message::NewWizard);
    assert_eq!(app.ctx.unsaved, Some(Pending::NewWizard));
    assert!(!app.wizard().is_open());
}
