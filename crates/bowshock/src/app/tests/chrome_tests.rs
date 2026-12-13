//! The chrome's behaviour through the whole app: marker toggles, the stability limits, issue clicks and the Simulate menu.

use bowshock_sim::from_model::Level;

use crate::app::{App, Message, Mode, Selection};
use bowshock_build::build::inspector::{Band, Message as Insp};
use bowshock_chrome::chrome::Message as Chrome;

#[test]
fn an_openrocket_import_lists_its_notes_until_the_next_load() {
    let mut app = App::with_example();
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/../bowshock-model/tests/data/mini_two_stage.ork");
    let _ = app.update(Message::OpenPath(Some(fixture.into())));
    assert!(!app.ctx().import_notes.is_empty(), "the fixture has notes");
    let _ = app.update(Message::New);
    assert!(app.ctx().import_notes.is_empty());
}

#[test]
fn the_documents_limits_drive_the_health_list() {
    let mut app = App::with_example();
    let stable = |app: &App| app.ctx().physics.warnings().iter().any(|w| w.level == Level::Ok && w.message.starts_with("Stable"));
    assert!(stable(&app), "{:?}", app.ctx().physics.warnings());
    // Asking for three calibers makes the example's 1.9 marginal, and undoing the edit takes that back.
    let _ = app.update(Message::Inspector(Insp::Band(Band::Stable, 3.0)));
    assert_eq!(app.ctx().doc.rocket().stability_bands().stable, 3.0);
    let marginal: Vec<_> = app.ctx().physics.warnings().iter().filter(|w| w.message.starts_with("Marginal")).collect();
    assert_eq!(marginal.len(), 1, "{:?}", app.ctx().physics.warnings());
    assert_eq!(marginal[0].field, Some(bowshock_model::Dim::Span));
    let _ = app.update(Message::Undo);
    assert!(stable(&app));
}

#[test]
fn an_issue_with_a_field_selects_its_part() {
    let mut app = App::with_example();
    let _ = app.update(Message::Inspector(Insp::Band(Band::Stable, 3.0)));
    let issue = app.ctx().physics.issues().find(|w| w.field.is_some()).cloned().expect("a marginal warning");
    assert!(app.ctx().selection == Selection::None);
    let _ = app.update(Message::Chrome(Chrome::SelectIssue(issue.part, issue.field)));
    assert_eq!(app.ctx().selection, Selection::Part(issue.part.unwrap()));
}

#[test]
fn the_simulate_menu_runs_one_flight_per_configuration() {
    let mut app = App::with_example();
    let _ = app.update(Message::Chrome(Chrome::DuplicateConfig));
    assert_eq!(app.ctx().doc.rocket().configurations().len(), 2);
    let _ = app.update(Message::Chrome(Chrome::ToggleRunMenu));
    let _ = app.update(Message::Chrome(Chrome::RunPerConfiguration));
    let _ = app.update(Message::RunPerConfiguration);
    assert_eq!(app.ctx().mode, Mode::Build, "running leaves the screen where it was");
    assert!(app.ctx().doc.rocket().flights().len() >= 2, "{}", app.ctx().doc.rocket().flights().len());
}

#[test]
fn typing_the_title_is_one_undo_step_that_names_the_rocket() {
    let mut app = App::with_example();
    let before = app.ctx().doc.rocket().name.clone();
    for name in ["N", "No", "Nova"] {
        let _ = app.update(Message::Chrome(Chrome::RenameRocket(name.to_string())));
    }
    let _ = app.update(Message::Chrome(Chrome::TitleDone));
    assert_eq!(app.ctx().doc.rocket().name, "Nova");
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx().doc.rocket().name, before, "the keystrokes undo as one step");
}

#[test]
fn a_new_rocket_shows_no_issue_chip_and_the_example_with_a_fault_shows_one() {
    let mut app = App::new();
    app.sync();
    assert!(app.ctx().doc.rocket().parts().is_empty());
    assert!(app.ctx().physics.issues().count() > 0, "an empty rocket is not flyable");
    assert!(bowshock_chrome::chrome::status_strip::chips(app.ctx()).is_empty(), "but the strip does not call a new rocket an error");

    let mut app = super::example_with_plywood_fins();
    let _ = app.update(Message::Inspector(Insp::Band(Band::Stable, 3.0)));
    // Plywood fins flutter inside its flight (an error the strip now counts) and the raised band is a warning: two chips.
    assert_eq!(bowshock_chrome::chrome::status_strip::chips(app.ctx()).len(), 2, "an error chip for the flutter and a warning chip");
}

#[test]
fn the_flights_flutter_and_ejection_delay_findings_are_issues_with_a_cause_part() {
    let mut app = super::example_with_plywood_fins();
    app.sync();
    let flutter = app.ctx().physics.issues().find(|w| w.message.contains("flutter")).cloned().expect("plywood fins flutter");
    assert_eq!(flutter.level, Level::Err);
    let fins = app.ctx().doc.rocket().radials().iter().find(|r| r.kind.is_fin()).unwrap().id;
    assert_eq!(flutter.part, Some(fins));
    assert!(!app.ctx().physics.warnings().iter().any(|w| w.message.contains("flutter")), "the health list the inspector reads is unchanged");
    // A 14 s delay is far from the flight's burnout-to-apogee time (the example's 8 s is not): flagged on its mount.
    let mount = app.ctx().doc.rocket().motor_mounts()[0].id;
    let _ = app.ctx_mut().doc.edit("Set ejection delay", |r| r.set_motor_delay(r.active_config_id(), mount, 14.0).is_ok());
    app.sync();
    let delay = app.ctx().physics.issues().find(|w| w.message.contains("ejection delay")).cloned().expect("a delay off its optimum");
    assert!(matches!(app.ctx().doc.rocket().kind_of(delay.part.unwrap()), Some(bowshock_model::PartRef::Internal(p)) if p.kind.is_motor_mount()));
}

#[test]
fn clicking_an_issue_from_another_screen_goes_to_build_on_its_part() {
    let mut app = App::with_example();
    let _ = app.update(Message::Inspector(Insp::Band(Band::Stable, 3.0)));
    let issue = app.ctx().physics.issues().find(|w| w.part.is_some()).cloned().expect("a marginal warning");
    let _ = app.update(Message::Mode(Mode::Analyze));
    let task = app.update(Message::Chrome(Chrome::SelectIssue(issue.part, issue.field)));
    drop(task);
    assert_eq!(app.ctx().selection, Selection::Part(issue.part.unwrap()));
}

#[test]
fn issue_drawer_shrinks_and_scrolls_wrapped_notes() {
    use iced::{mouse::ScrollDelta, Settings, Size};

    let mut app = App::with_example();
    app.ctx.import_notes = vec!["First import note".into()];
    let _ = app.update(Message::Chrome(Chrome::ToggleIssues));
    let size = Size::new(1120.0, 640.0);
    let panel = iced::widget::Id::new("issues-panel");
    let short = iced_test::Simulator::with_size(Settings::default(), size, app.view()).find(panel.clone()).unwrap().visible_bounds().unwrap();
    assert!(short.height < 180.0, "a short list shouldn't occupy half the window: {short:?}");

    app.ctx.import_notes.extend((0..25).map(|i| format!("Long import note {i}: {}", "A warning with details. ".repeat(10))));
    let mut ui = iced_test::Simulator::with_size(Settings::default(), size, app.view());
    let tall = ui.find(panel).unwrap().visible_bounds().unwrap();
    assert!((350.0..=360.0).contains(&tall.height), "a long list should use its capped height: {tall:?}");
    ui.point_at(tall.center());
    assert_eq!(ui.scroll(ScrollDelta::Pixels { x: 0.0, y: -200.0 }), iced::event::Status::Captured);
}

#[test]
fn the_run_menu_has_rows_only_where_there_is_a_choice() {
    let mut app = App::with_example();
    let menu_wanted = |app: &App| bowshock_chrome::chrome::run_menu_wanted(app.ctx());
    assert!(!menu_wanted(&app), "multiple flights alone give no menu outside Simulate");
    let _ = app.update(Message::RunSelected);
    assert!(app.simulate.launched().iter().all(|&launched| !launched), "a hidden selection is not flown");
    let _ = app.update(Message::Mode(Mode::Simulate));
    assert!(menu_wanted(&app));
    let single = App::new();
    assert!(!menu_wanted(&single), "a new rocket has one flight and one configuration at most");
    let _ = app.update(Message::Mode(Mode::Build));
    let _ = app.update(Message::Chrome(Chrome::DuplicateConfig));
    assert!(menu_wanted(&app));
}
