use super::*;
use crate::app::wizard::{diameter_presets, motor_options, Message as Wiz, NewRocketWizard};
use crate::app::Mode;

#[test]
fn wizard_builds_body_tube_and_optional_motor_mount() {
    let mut app = App::new();
    let _ = app.update(Message::Mode(Mode::Analyze));
    let _ = app.update(Message::NewWizard);
    assert!(app.wizard().is_open());

    let _ = app.update(Message::Wizard(Wiz::DiameterPreset(0.1016)));
    assert!((app.wizard().body_length - 0.813).abs() < 1e-3, "body length auto-scales to ~8x diameter");
    let _ = app.update(Message::Wizard(Wiz::BodyLength(0.90)));
    let _ = app.update(Message::Wizard(Wiz::MotorDiameter(Some(0.054))));
    let _ = app.update(Message::Wizard(Wiz::Create));

    assert!(!app.wizard().is_open());
    assert_eq!(app.ctx.mode, Mode::Build);
    let r = app.ctx.doc.rocket();
    assert_eq!(r.parts().len(), 1, "only body tube");
    assert!(matches!(r.parts()[0].kind, PartKind::BodyTube { length, diameter } if (length - 0.90).abs() < 1e-6 && (diameter - 0.1016).abs() < 1e-6));
    assert!(r.radials().is_empty(), "no auto-generated fins");
    assert_eq!(r.motor_mounts().len(), 1);
    assert!((r.motor_mounts()[0].inner_diameter - 0.054).abs() <= 0.0005);

    // Motor mount can also be omitted for a body-tube-only start.
    let mut w = NewRocketWizard::new();
    w.motor_diameter = None;
    let bare = w.build();
    assert_eq!(bare.parts().len(), 1);
    assert!(bare.motor_mounts().is_empty());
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
fn wizard_presets_build_body_and_motor_tube() {
    for (_, d) in diameter_presets() {
        let mut w = NewRocketWizard::new();
        w.diameter = d;
        w.body_length = (8.0 * d * 1000.0).round() / 1000.0;
        w.motor_diameter = Some(motor_options(d)[0].diameter);
        let r = w.build();
        assert_eq!(r.parts().len(), 1);
        assert_eq!(r.motor_mounts().len(), 1);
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
