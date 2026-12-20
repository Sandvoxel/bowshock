//! The chrome's behaviour through the whole app: marker toggles, the stability limits, issue clicks and the Simulate menu.

use bowshock_sim::from_model::{Level, Target};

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
    assert_eq!(marginal[0].target, Some(Target::Dim(bowshock_model::Dim::Span)));
    let _ = app.update(Message::Undo);
    assert!(stable(&app));
}

#[test]
fn an_issue_with_a_field_selects_its_part() {
    let mut app = App::with_example();
    let _ = app.update(Message::Inspector(Insp::Band(Band::Stable, 3.0)));
    let issue = app.ctx().physics.issues().find(|w| w.target.is_some()).cloned().expect("a marginal warning");
    assert!(app.ctx().selection == Selection::None);
    let _ = app.update(Message::Chrome(Chrome::SelectIssue(issue.part, issue.target)));
    assert_eq!(app.ctx().selection, Selection::Part(issue.part.unwrap()));
}

#[test]
fn the_simulate_menu_runs_one_flight_per_configuration() {
    let mut app = App::with_example();
    let before = app.ctx().doc.rocket().configurations().len();
    let _ = app.update(Message::Chrome(Chrome::DuplicateConfig));
    assert_eq!(app.ctx().doc.rocket().configurations().len(), before + 1);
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
    let task = app.update(Message::Chrome(Chrome::SelectIssue(issue.part, issue.target)));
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
    assert!(menu_wanted(&app), "the example has two configurations, so Build offers the run menu");
    let second = app.ctx().doc.rocket().configurations()[1].id;
    let _ = app.update(Message::Chrome(Chrome::DeleteConfig(second)));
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

#[test]
fn the_issue_lists_apply_sets_the_best_ejection_delay_in_one_undo_step() {
    let mut app = App::with_example();
    let mount = app.ctx().doc.rocket().motor_mounts()[0].id;
    let delay = |app: &App| app.ctx().doc.rocket().active_configuration().slot(mount).unwrap().delay;
    let _ = app.ctx_mut().doc.edit("Set ejection delay", |r| r.set_motor_delay(r.active_config_id(), mount, 14.0).is_ok());
    app.sync();
    let optimum = app.ctx().physics.flight().and_then(|f| f.optimum_delay).expect("the example flies to apogee");
    let fix = bowshock_app_core::health::delay_fix(app.ctx().doc.rocket(), app.ctx().physics.motors(), optimum, mount).expect("14 s is not the best");
    assert!(app.ctx().physics.issues().any(|w| w.part == Some(mount) && w.message.contains("ejection delay")));
    let _ = app.update(Message::Chrome(Chrome::ToggleIssues));
    let words = bowshock_ui::ui::with_unit(fix.delay, bowshock_ui::units::Quantity::Time, app.ctx().settings.units);
    let label = format!("{} {words}", if fix.shipped.is_some() { "Apply" } else { "Use" });
    let press = {
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1120.0, 640.0), app.view());
        ui.click(label.as_str()).unwrap_or_else(|_| panic!("a {label} button"));
        ui.into_messages().find(|m| matches!(m, Message::Chrome(Chrome::FixDelay(..)))).expect("the button sends FixDelay")
    };
    let _ = app.update(press);
    assert_eq!(delay(&app), fix.delay);
    assert_eq!(app.ctx().doc.undo_label(), Some(fix.undo_label()));
    let _ = app.update(Message::Undo);
    assert_eq!(delay(&app), 14.0, "one undo undoes the fix and nothing before it");
}

/// Sends `message` and feeds every message its tasks produce back into the app, as the runtime would; returns what they were, in order.
fn pump(app: &mut App, message: Message) -> Vec<String> {
    use iced_test::futures::futures::{FutureExt, StreamExt};
    use iced_test::runtime::{task, Action};
    let mut seen = Vec::new();
    let mut queue = std::collections::VecDeque::from([message]);
    while let Some(next) = queue.pop_front() {
        let Some(mut stream) = task::into_stream(app.update(next)) else { continue };
        while let Some(Some(action)) = stream.next().now_or_never() {
            if let Action::Output(m) = action {
                seen.push(format!("{m:?}"));
                queue.push_back(m);
            }
        }
    }
    seen
}

#[test]
fn an_ejection_delay_issue_opens_the_mounts_motor_rows_and_focuses_the_delay() {
    let mut app = App::with_example();
    let mount = app.ctx().doc.rocket().motor_mounts()[0].id;
    let _ = app.ctx_mut().doc.edit("Set ejection delay", |r| r.set_motor_delay(r.active_config_id(), mount, 14.0).is_ok());
    app.sync();
    let issue = app.ctx().physics.issues().find(|w| w.message.contains("ejection delay")).cloned().expect("a delay off its optimum");
    assert_eq!(issue.target, Some(Target::EjectionDelay));
    let seen = pump(&mut app, Message::Chrome(Chrome::SelectIssue(issue.part, issue.target)));
    assert_eq!(app.ctx().selection, Selection::Part(mount));
    let key = bowshock_build::build::inspector::part::accordion_key(app.ctx().doc.rocket(), mount);
    assert_eq!(app.inspector.accordion.open(key, None), Some("geometry"));
    assert!(app.inspector.disclosed.is_open("motor"));
    assert!(seen.iter().any(|m| m.contains("FocusKey(\"insp:EjectionDelay\")")), "{seen:?}");
}

#[test]
fn a_flutter_issue_opens_the_fin_sets_flutter_section_and_focuses_its_thickness() {
    let mut app = super::example_with_plywood_fins();
    let issue = app.ctx().physics.issues().find(|w| w.message.contains("flutters")).cloned().expect("plywood fins flutter");
    let seen = pump(&mut app, Message::Chrome(Chrome::SelectIssue(issue.part, issue.target)));
    assert_eq!(app.inspector.accordion.open("fin_set", None), Some("flutter"));
    assert!(seen.iter().any(|m| m.contains("FocusKey(\"insp:Thickness\")")), "{seen:?}");
}

#[test]
fn an_issue_clicked_in_simulate_lands_in_build_with_its_field_revealed() {
    let mut app = super::example_with_plywood_fins();
    let _ = app.update(Message::Mode(Mode::Simulate));
    let issue = app.ctx().physics.issues().find(|w| w.message.contains("flutters")).cloned().expect("plywood fins flutter");
    let seen = pump(&mut app, Message::Chrome(Chrome::SelectIssue(issue.part, issue.target)));
    assert_eq!(app.ctx().mode, Mode::Build);
    assert_eq!(app.ctx().selection, Selection::Part(issue.part.unwrap()));
    assert_eq!(app.inspector.accordion.open("fin_set", None), Some("flutter"));
    assert!(seen.iter().any(|m| m.contains("FocusKey(\"insp:Thickness\")")), "{seen:?}");
}

#[test]
fn a_rocket_level_issue_selects_nothing_and_opens_the_stability_limits() {
    let mut app = App::with_example();
    let _ = app.update(Message::Inspector(Insp::Band(Band::Over, 0.5)));
    let issue = app.ctx().physics.issues().find(|w| w.message.starts_with("Over-stable")).cloned().expect("over-stable");
    assert_eq!((issue.part, issue.target), (None, Some(Target::StabilityLimits)));
    let _ = pump(&mut app, Message::Chrome(Chrome::SelectIssue(issue.part, issue.target)));
    assert_eq!(app.ctx().selection, Selection::None);
    assert_eq!(app.inspector.accordion.open("rocket", None), Some("limits"));
}

#[test]
fn clicking_the_ejection_delay_row_of_the_build_health_list_focuses_the_delay() {
    let mut app = App::with_example();
    let mount = app.ctx().doc.rocket().motor_mounts()[0].id;
    let _ = app.ctx_mut().doc.edit("Set ejection delay", |r| r.set_motor_delay(r.active_config_id(), mount, 14.0).is_ok());
    app.sync();
    let issue = app.ctx().physics.issues().find(|w| w.message.contains("ejection delay")).cloned().expect("a delay off its optimum");
    app.ctx_mut().selection = Selection::None;
    let _ = app.update(Message::Inspector(Insp::Section(bowshock_ui::widgets::accordion::Message::Set { key: "rocket", open: Some("health") })));
    let click = {
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1120.0, 900.0), app.view());
        ui.click(issue.message.as_str()).expect("the health row");
        ui.into_messages().find(|m| matches!(m, Message::Inspector(Insp::ShowIssue(..)))).expect("the row sends ShowIssue")
    };
    let seen = pump(&mut app, click);
    assert_eq!(app.ctx().selection, Selection::Part(mount));
    assert!(app.inspector.disclosed.is_open("motor"));
    assert!(seen.iter().any(|m| m.contains("FocusKey(\"insp:EjectionDelay\")")), "{seen:?}");
}

#[test]
fn active_simulate_run_warnings_appear_in_issues_and_clear_on_stale_or_reload() {
    use bowshock_sim::from_model::Level;
    use bowshock_sim::roll::RollResonance;
    use bowshock_sim::{FlightResult, Summary};
    use bowshock_simulate::simulate::results::run_with;
    use std::sync::Arc;

    let mut app = App::with_example();
    let spec = app.simulate.selected_flight().spec.clone();
    let revision = app.simulate.stamp(&app.ctx, &spec);
    let summary = Summary {
        apogee: 400.0,
        max_velocity: 110.0,
        max_mach: 0.32,
        rail_exit_velocity: 11.2,
        stability_off_rail_cal: 0.72,
        ground_hit_velocity: 8.4,
        landing_mass: 1.0,
        landing: (spec.field_radius + 120.0, 45.0),
        roll_resonance: Some(RollResonance { time: 1.4, roll_rate: 12.0, pitch_frequency: 12.0, crossed: true }),
        ..Summary::default()
    };
    let mut run = run_with(0);
    run.spec = spec;
    run.revision = revision;
    run.result = Arc::new(FlightResult { summary, ..FlightResult::default() });
    app.simulate.flights[0].run = Some(run);
    app.sync();

    let issues: Vec<(Level, String)> = app.ctx().physics.issues().map(|w| (w.level, w.message.clone())).collect();
    assert!(issues.iter().any(|(l, m)| *l == Level::Warn && m.contains("Off-rail stability")), "{issues:?}");
    assert!(issues.iter().any(|(l, m)| *l == Level::Warn && m.contains("Rail exit speed")), "{issues:?}");
    assert!(issues.iter().any(|(l, m)| *l == Level::Warn && m.contains("Hard landing")), "{issues:?}");
    assert!(issues.iter().any(|(l, m)| *l == Level::Warn && m.contains("Lands outside field")), "{issues:?}");
    assert!(issues.iter().any(|(l, m)| *l == Level::Warn && m.contains("Roll–pitch resonance")), "{issues:?}");

    // Severe off-rail stability (< 0.5 cal) and flight anomaly escalate to Err.
    let run = app.simulate.flights[0].run.as_mut().unwrap();
    let mut bad = (*run.result).clone();
    bad.summary.stability_off_rail_cal = 0.3;
    bad.summary.peak_angle_of_attack = 40.0_f64.to_radians();
    run.result = Arc::new(bad);
    app.sync();
    assert!(app.ctx().physics.issues().any(|w| w.level == Level::Err && w.message.contains("Off-rail stability")));
    assert!(app.ctx().physics.issues().any(|w| w.level == Level::Err && w.message.contains("unstable flight")));

    // Editing the rocket makes the run stale and clears its status-strip warnings.
    app.ctx_mut().doc.edit("Rename", |r| r.name = "Changed".into());
    app.sync();
    assert!(!app.ctx().physics.issues().any(|w| w.message.contains("Off-rail stability") || w.message.contains("Rail exit speed")));

    // Re-stamp to active, then reload the document: warnings clear on reload.
    let rev = app.simulate.stamp(&app.ctx, &app.simulate.flights[0].spec);
    app.simulate.flights[0].run.as_mut().unwrap().revision = rev;
    app.sync();
    assert!(app.ctx().physics.issues().any(|w| w.message.contains("Off-rail stability")));
    app.ctx_mut().loaded();
    app.sync();
    assert!(!app.ctx().physics.issues().any(|w| w.message.contains("Off-rail stability") || w.message.contains("Lands outside field")));
}
