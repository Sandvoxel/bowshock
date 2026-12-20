//! Per-rocket check overrides through the app's messages: the Health section's *Turn off for this rocket*, the Preferences
//! "This rocket" controls, undo, and that only the rocket that holds an override is judged by it.

use super::*;
use bowshock_app_core::checks::{Id, Stance};
use bowshock_chrome::prefs::Message as Prefs;

fn flutter_issue(app: &mut App) -> bool {
    app.after_update();
    app.ctx.physics.issues().any(|w| w.message.contains("flutters"))
}

fn delay_issue(app: &mut App) -> bool {
    app.after_update();
    app.ctx.physics.issues().any(|w| w.message.contains("ejection delay"))
}

#[test]
fn turning_a_warning_off_for_this_rocket_is_one_undoable_dirtying_step_and_only_this_rocket() {
    let mut app = super::example_with_plywood_fins();
    let mut other = super::example_with_plywood_fins();
    assert!(flutter_issue(&mut app) && flutter_issue(&mut other), "plywood fins flutter");
    assert!(!app.ctx.doc.is_dirty());
    let _ = app.update(Message::Inspector(inspector::Message::TurnOffCheck(Id::Flutter)));
    assert!(!flutter_issue(&mut app), "off for this rocket");
    assert_eq!(app.ctx.doc.undo_label(), Some("Override check"));
    assert!(app.ctx.doc.is_dirty(), "the override is saved in the file");
    assert!(app.ctx.settings.checks.on(Id::Flutter), "the user's settings are untouched");
    assert!(flutter_issue(&mut other), "another rocket is still judged by the settings");
    assert_eq!(Id::Flutter.stance(app.ctx.doc.rocket()), Stance::Off);

    let _ = app.update(Message::Undo);
    assert!(flutter_issue(&mut app), "undo restores the warning");
    let _ = app.update(Message::Redo);
    assert!(!flutter_issue(&mut app));
    let _ = app.update(Message::Inspector(inspector::Message::RestoreCheck(Id::Flutter)));
    assert!(flutter_issue(&mut app) && app.ctx.doc.rocket().check_overrides().is_empty());
}

#[test]
fn a_threshold_override_changes_the_warning_for_this_rocket() {
    let mut app = App::with_example();
    let (config, mount) = {
        let r = app.ctx.doc.rocket();
        (r.active_config_id(), r.motor_mounts()[0].id)
    };
    app.ctx.doc.edit("Late delay", |r| r.set_motor_delay(config, mount, 14.0).unwrap());
    assert!(delay_issue(&mut app), "14 s is far from the optimum");
    let _ = app.update(Message::Prefs(Prefs::RocketCheckValue(Id::EjectionDelay, Some(30.0))));
    assert!(!delay_issue(&mut app), "a 30 s tolerance accepts it");
    assert_eq!(app.ctx.doc.undo_label(), Some("Override check"));
    assert_eq!(app.ctx.settings.checks.delay_tolerance(), 0.5, "the settings keep their threshold");
    assert_eq!(app.ctx.effective_checks().delay_tolerance(), 30.0);
    let _ = app.update(Message::Undo);
    assert!(delay_issue(&mut app));
    let _ = app.update(Message::Redo);
    let _ = app.update(Message::Prefs(Prefs::RocketCheckValue(Id::EjectionDelay, None)));
    assert!(delay_issue(&mut app) && app.ctx.doc.rocket().check_overrides().is_empty(), "follow the settings again");
}

#[test]
fn the_preferences_stance_follows_forces_on_or_off_and_overrides_survive_a_save() {
    let mut app = super::example_with_plywood_fins();
    app.ctx.set_checks({
        let mut checks = app.ctx.settings.checks.clone();
        checks.set_on(Id::Flutter, false);
        checks
    });
    assert!(!flutter_issue(&mut app), "off in the settings");
    let _ = app.update(Message::Prefs(Prefs::RocketCheck(Id::Flutter, Stance::On)));
    assert!(flutter_issue(&mut app), "on for this rocket whatever the settings say");
    let _ = app.update(Message::Prefs(Prefs::RocketCheck(Id::Flutter, Stance::Follow)));
    assert!(!flutter_issue(&mut app) && app.ctx.doc.rocket().check_overrides().is_empty());

    let _ = app.update(Message::Prefs(Prefs::RocketCheck(Id::EjectionDelay, Stance::Off)));
    let bytes = app.ctx.doc.rocket().to_bytes();
    let back = bowshock_model::Rocket::from_bytes(&bytes).unwrap();
    assert_eq!(Id::EjectionDelay.stance(&back), Stance::Off, "saved in the file");
    assert!(!app.ctx.effective_checks().on(Id::EjectionDelay));
}
