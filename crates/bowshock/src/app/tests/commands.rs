use super::*;

/// Opening another menu while one is open switches to it instead of closing.
#[test]
fn opening_another_menu_switches_to_it() {
    use crate::app::menu::TopMenu;
    let (mut app, _) = app();
    let _ = app.update(Message::Menu(Some(TopMenu::File)));
    assert_eq!(app.ctx.menu, Some(TopMenu::File));
    let _ = app.update(Message::Menu(Some(TopMenu::Edit)));
    assert_eq!(app.ctx.menu, Some(TopMenu::Edit));
    let _ = app.update(Message::Menu(None));
    assert_eq!(app.ctx.menu, None);
}

/// Hovering the parts bin (rows, focus flag) while a menu is open must not close it; a click elsewhere still does.
#[test]
fn hovering_the_parts_bin_keeps_the_menu_open() {
    let (mut app, _) = app();
    let _ = app.update(Message::Menu(Some(crate::app::menu::TopMenu::File)));
    assert!(app.ctx.menu.is_some());
    let row = parts_bin::RowId::new(parts_bin::Category::Fins, 0);
    let _ = app.update(Message::PartsBin(parts_bin::Message::Hover(true)));
    let _ = app.update(Message::PartsBin(parts_bin::Message::RowHover(Some(row))));
    let _ = app.update(Message::PartsBin(parts_bin::Message::RowHover(None)));
    let _ = app.update(Message::PartsBin(parts_bin::Message::Hover(false)));
    assert!(app.ctx.menu.is_some(), "hover must not dismiss the menu");
    let _ = app.update(Message::PartsBin(parts_bin::Message::Category(parts_bin::Category::Fins)));
    assert!(app.ctx.menu.is_none(), "a real action closes it");
}

/// News from a worker (a solve's progress about ten times a second, a finished lookup) must not close an open menu.
#[test]
fn worker_news_keeps_the_menus_open() {
    let (mut app, _) = app();
    let _ = app.update(Message::Menu(Some(crate::app::menu::TopMenu::File)));
    let _ = app.update(Message::MotorsFetched(0, Vec::new()));
    assert!(app.ctx.menu.is_some(), "a solver's report must not dismiss the menu");
    let _ = app.update(Message::Menu(None));
    assert!(app.ctx.menu.is_none());
}

#[test]
fn undo_redo_shortcuts_and_the_dirty_flag() {
    let (mut app, _) = app();
    assert!(app.ctx.doc.is_dirty());
    let press = |c: &str, shift: bool| {
        let modifiers = if shift { keyboard::Modifiers::COMMAND | keyboard::Modifiers::SHIFT } else { keyboard::Modifiers::COMMAND };
        Message::Key(KeyPress { key: keyboard::Key::Character(c.into()), modifiers, captured: false })
    };
    let _ = app.update(press("z", false));
    assert_eq!(app.ctx.doc.rocket().parts().len(), 2);
    let _ = app.update(press("z", true));
    assert_eq!(app.ctx.doc.rocket().parts().len(), 3);
    let _ = app.update(press("z", false));
    let _ = app.update(press("y", false));
    assert_eq!(app.ctx.doc.rocket().parts().len(), 3);
}

#[test]
fn the_example_loads_and_a_clean_document_is_replaced_without_asking() {
    let mut app = App::new();
    let _ = app.update(Message::Example);
    assert!(!app.ctx.doc.rocket().parts().is_empty() && !app.ctx.doc.is_dirty());
    assert!(app.ctx.physics.balance().is_some());
    let _ = app.update(Message::New);
    assert!(app.ctx.unsaved.is_none(), "no modal when nothing is unsaved");
    assert!(app.ctx.doc.rocket().parts().is_empty());
}

#[test]
fn f2_renames_the_selected_part_and_otherwise_the_configuration() {
    let mut app = App::new();
    let _ = app.update(Message::Example);
    let id = app.ctx.doc.rocket().parts()[0].id;
    app.ctx.selection = Selection::Part(id);
    let f2 = KeyPress { key: keyboard::Key::Named(keyboard::key::Named::F2), modifiers: keyboard::Modifiers::empty(), captured: false };
    assert!(matches!(shortcut(&f2), Some(Message::Rename)));
    let _ = app.update(Message::Rename);
    let _ = app.update(Message::Inspector(inspector::Message::RenameInput("Cone".to_string())));
    let _ = app.update(Message::Inspector(inspector::Message::RenameCommit));
    assert_eq!(app.ctx.doc.rocket().part(id).unwrap().display_name(), "Cone");
    // Nothing selected: the configuration's name is edited instead, the part keeps its own.
    app.ctx.selection = Selection::None;
    let _ = app.update(Message::Rename);
    let _ = app.update(Message::Chrome(chrome::Message::RenameInput("Windy".to_string())));
    let _ = app.update(Message::Chrome(chrome::Message::CommitRename));
    assert_eq!(app.ctx.doc.rocket().part(id).unwrap().display_name(), "Cone");
    let rocket = app.ctx.doc.rocket();
    assert_eq!(rocket.configuration_name(rocket.active_config_id()).as_deref(), Some("Windy"));
}

#[test]
fn new_with_unsaved_edits_opens_the_modal_and_blocks_other_commands() {
    let mut app = dirty_app();
    assert_eq!(app.ctx.unsaved, Some(Pending::New));
    assert!(!app.ctx.doc.rocket().parts().is_empty(), "nothing is replaced yet");
    let _ = app.update(Message::Delete);
    let _ = app.update(Message::Example);
    assert_eq!(app.ctx.unsaved, Some(Pending::New), "other commands are swallowed while it is open");
    assert!(app.ctx.doc.is_dirty());
}

#[test]
fn dont_save_proceeds_and_cancel_keeps_the_document() {
    let mut app = dirty_app();
    let _ = app.update(Message::UnsavedCancel);
    assert!(app.ctx.unsaved.is_none() && app.ctx.doc.is_dirty() && !app.ctx.doc.rocket().parts().is_empty());
    let _ = app.update(Message::New);
    let _ = app.update(Message::Cancel);
    assert!(app.ctx.unsaved.is_none() && app.ctx.doc.is_dirty(), "Escape cancels");
    let _ = app.update(Message::New);
    let _ = app.update(Message::UnsavedDiscard);
    assert!(app.ctx.unsaved.is_none() && !app.ctx.doc.is_dirty() && app.ctx.doc.rocket().parts().is_empty());
}

#[test]
fn save_writes_the_file_then_proceeds() {
    let path = std::env::temp_dir().join(format!("bowshock-{}-unsaved-modal.bowshock", std::process::id()));
    let mut app = App::new();
    let _ = app.update(Message::Example);
    app.ctx.doc.save_as(&path, &bowshock_model::SaveInfo::anonymous()).unwrap();
    app.ctx.doc.edit("Rename", |r| r.name = "changed".to_string());
    let _ = app.update(Message::New);
    assert!(app.ctx.unsaved.is_some());
    let _ =
        app.update(Message::Key(KeyPress { key: keyboard::Key::Named(keyboard::key::Named::Enter), modifiers: keyboard::Modifiers::empty(), captured: false }));
    let saved = bowshock_model::Rocket::from_bytes(&std::fs::read(&path).unwrap()).unwrap();
    std::fs::remove_file(&path).ok();
    assert_eq!(saved.name, "changed", "Enter saves");
    assert!(app.ctx.unsaved.is_none() && app.ctx.doc.rocket().parts().is_empty() && !app.ctx.doc.is_dirty());
}

#[test]
fn closing_the_window_with_unsaved_edits_asks_first() {
    let mut app = App::new();
    let _ = app.update(Message::Example);
    let _ = app.update(Message::CloseRequested);
    assert!(app.ctx.unsaved.is_none(), "a clean document closes without asking");
    app.ctx.doc.edit("Rename", |r| r.name = "changed".to_string());
    let _ = app.update(Message::CloseRequested);
    assert_eq!(app.ctx.unsaved, Some(Pending::Exit));
    let _ = app.update(Message::UnsavedCancel);
    assert!(app.ctx.unsaved.is_none() && app.ctx.doc.is_dirty(), "Cancel stays");
    let _ = app.update(Message::CloseRequested);
    let _ = app.update(Message::UnsavedSave);
    assert_eq!(app.ctx.saving_for, Some(Pending::Exit), "an untitled document asks where to save, then exits");
    let _ = app.update(Message::SavePath(None));
    assert!(app.ctx.saving_for.is_none() && app.ctx.doc.is_dirty(), "a cancelled Save As keeps the window open");
}

#[test]
fn save_as_from_the_modal_proceeds_when_answered_and_aborts_when_cancelled() {
    let path = std::env::temp_dir().join(format!("bowshock-{}-unsaved-as.bowshock", std::process::id()));
    let mut app = dirty_app();
    let _ = app.update(Message::UnsavedSave);
    assert!(app.ctx.unsaved.is_none() && app.ctx.saving_for == Some(Pending::New), "an untitled document asks where to save");
    let _ = app.update(Message::SavePath(None));
    assert!(app.ctx.saving_for.is_none() && app.ctx.doc.is_dirty() && !app.ctx.doc.rocket().parts().is_empty(), "cancelled: nothing happens");
    let _ = app.update(Message::New);
    let _ = app.update(Message::UnsavedSave);
    let _ = app.update(Message::SavePath(Some(path.clone())));
    let written = path.exists();
    std::fs::remove_file(&path).ok();
    assert!(written && app.ctx.doc.rocket().parts().is_empty() && !app.ctx.doc.is_dirty());
}

#[test]
fn configuration_commands_undo_and_the_status_values_follow_the_document() {
    use bowshock_chrome::chrome::Message as Chrome;
    let mut app = App::new();
    let _ = app.update(Message::Example);
    let first = app.ctx.doc.rocket().active_config_id();
    let margin = app.ctx.physics.balance().unwrap().margin_cal;
    assert!(margin > 1.0 && app.ctx.physics.config_margin(first) == Some(margin));

    // Duplicate makes the copy current; Undo brings the first back.
    let before = app.ctx.doc.rocket().configurations().len();
    let _ = app.update(Message::Chrome(Chrome::DuplicateConfig));
    let copy = app.ctx.doc.rocket().active_config_id();
    assert_ne!(copy, first);
    assert_eq!(app.ctx.doc.rocket().configurations().len(), before + 1);
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket().active_config_id(), first);

    // Rename through the menu's field.
    let _ = app.update(Message::Chrome(Chrome::DuplicateConfig));
    let _ = app.update(Message::Chrome(Chrome::BeginRename));
    let _ = app.update(Message::Chrome(Chrome::RenameInput("Windy day".to_string())));
    let _ = app.update(Message::Chrome(Chrome::CommitRename));
    let rocket = app.ctx.doc.rocket();
    assert_eq!(rocket.configuration_name(rocket.active_config_id()).as_deref(), Some("Windy day"));

    // Delete: removes configurations down to the last one, which stays (with a message).
    while app.ctx.doc.rocket().configurations().len() > 1 {
        let active = app.ctx.doc.rocket().active_config_id();
        let count = app.ctx.doc.rocket().configurations().len();
        let _ = app.update(Message::Chrome(Chrome::DeleteConfig(active)));
        assert_eq!(app.ctx.doc.rocket().configurations().len(), count - 1);
    }
    let last = app.ctx.doc.rocket().active_config_id();
    let _ = app.update(Message::Chrome(Chrome::DeleteConfig(last)));
    assert_eq!(app.ctx.doc.rocket().configurations().len(), 1);
    assert!(app.ctx.notice.is_some());
}

/// *Edit* opens the picker without selecting the configuration; Escape closes it without an edit.
#[test]
fn editing_another_configuration_keeps_the_active_configuration() {
    use bowshock_chrome::chrome::Message as Chrome;
    let mut app = App::with_example();
    let first = app.ctx.doc.rocket().active_config_id();
    let _ = app.update(Message::Chrome(Chrome::DuplicateConfig));
    let active = app.ctx.doc.rocket().active_config_id();
    assert_ne!(active, first);
    let revision = app.ctx.doc.revision();
    let _ = app.update(Message::Chrome(Chrome::EditConfig(first)));
    assert_eq!(app.ctx.doc.rocket().active_config_id(), active);
    assert!(app.chrome.overlay(&app.ctx).is_some(), "the motor picker is showing");
    // Escape is the app's Cancel; the open chooser takes the screen and closes on it.
    let _ = app.update(Message::Cancel);
    assert!(app.chrome.overlay(&app.ctx).is_none());
    assert_eq!(app.ctx.doc.revision(), revision);
}

#[test]
fn export_dialog_blocks_input_but_does_not_drop_worker_failures() {
    let mut app = App::with_example();
    let _ = app.update(Message::Export(crate::app::export::Message::Open));
    assert!(app.export.is_open());
    let _ = app.update(Message::Mode(crate::app::Mode::Analyze));
    assert_eq!(app.ctx.mode, crate::app::Mode::Build);
    let _ = app.update(Message::ExportedOrk(Err("destination unavailable".to_owned())));
    assert!(app.export.is_open());
    assert_eq!(app.ctx.file_error.as_deref(), Some("Export failed: destination unavailable"));
    let _ = app.update(Message::Cancel);
    let _ = app.update(Message::Mode(crate::app::Mode::Simulate));
    assert!(app.ctx.file_error.is_some());
    let _ = app.update(Message::DismissFileError);
    assert!(app.ctx.file_error.is_none());
}

#[test]
fn flight_completion_arrives_behind_export() {
    use bowshock_simulate::simulate::{Done, Message as Simulate};
    let mut app = App::with_example();
    let _ = app.update(Message::Run);
    let flight = app.simulate.selected_flight();
    let (input, delay) = bowshock_app_core::flight::prepare(&app.ctx, &flight.spec).unwrap();
    let revision = app.simulate.stamp(&app.ctx, &flight.spec);
    let done = Done {
        flight: flight.id,
        ticket: flight.ticket,
        spec: flight.spec.clone(),
        revision,
        vehicle_revision: app.ctx.doc.revision(),
        flat_ground: false,
        delay,
        dt: input.dt,
        outcome: Err("Flight worker stopped".to_owned()),
        input: std::sync::Arc::new(input),
    };
    let _ = app.update(Message::Export(crate::app::export::Message::Open));
    let _ = app.update(Message::Simulate(Simulate::Done(Box::new(done))));
    assert!(app.export.is_open());
    let flight = app.simulate.selected_flight();
    assert!(!flight.running);
    assert_eq!(flight.error.as_deref(), Some("Flight worker stopped"));
}

/// The Simulate button (and F5) flies every flight, not just the selected one, and leaves the screen where it was.
#[test]
fn run_flies_every_flight() {
    let mut app = App::with_example();
    let count = app.ctx().doc.rocket().flights().len();
    assert!(count >= 2);
    let _ = app.update(Message::Run);
    assert_eq!(app.ctx().mode, crate::app::Mode::Build);
    let launched = app.simulate.launched();
    assert_eq!(launched.len(), count);
    assert!(launched.iter().all(|&l| l), "{launched:?}");
}

#[test]
fn run_buttons_and_f5_prepare_each_flights_bound_configuration() {
    use bowshock_app_core::Request;
    use bowshock_model::FlightMotor;

    for message in [Message::Request(Request::Run), run_key()] {
        let mut app = App::with_example();
        app.ctx.doc.edit("Use an empty active configuration", |rocket| {
            let powered = rocket.active_config_id();
            let mut flights = rocket.flights().to_vec();
            flights[1].motor = FlightMotor::Config(powered);
            rocket.set_flights(flights);
            let empty = rocket.add_configuration("Unpowered");
            rocket.select_configuration(empty);
        });
        app.sync();
        assert!(app.ctx.run_blocked().is_none());
        let bound_flight = app.ctx.doc.rocket().flights()[1].id;

        let _ = app.update(message);
        assert_eq!(app.ctx.mode, crate::app::Mode::Build);
        let report = app.ctx.run_toast_report().unwrap();
        assert!(matches!(&report.lines[0].outcome, Some(Err(reason)) if reason.contains("no motor")));
        assert!(report.lines.iter().any(|line| line.id == bound_flight && line.outcome.is_none()));

        app.simulate.summary_open = false;
        let _ = app.update(Message::Request(Request::OpenRun));
        assert_eq!(app.ctx.mode, crate::app::Mode::Simulate);
        assert_eq!(app.simulate.primary(), bound_flight, "the toast opens on the running flight, not the failed default");
        assert!(app.simulate.summary_open);
    }
}

#[test]
fn pending_run_survives_mode_changes_and_toast_dismissal() {
    use crate::app::Mode;
    use bowshock_app_core::Request;

    let mut app = App::with_example();
    app.ctx.doc.edit("Use one flight and two configurations", |rocket| {
        rocket.set_flights(vec![rocket.flights()[0].clone()]);
        rocket.duplicate_configuration(rocket.active_config_id());
    });
    app.sync();
    let id = app.simulate.primary();
    let _ = app.update(Message::Request(Request::Run));
    let ticket = app.simulate.flight(id).unwrap().ticket;
    assert_eq!(app.ctx.run_toast_report().unwrap().pending, 1);

    let _ = app.update(Message::Mode(Mode::Simulate));
    assert!(app.ctx.run_pending() && app.ctx.run_toast_report().is_none());
    let _ = app.update(Message::RunSelected);
    assert_eq!(app.simulate.flight(id).unwrap().ticket, ticket);
    let _ = app.update(Message::Mode(Mode::Build));
    assert_eq!(app.ctx.run_toast_report().unwrap().pending, 1);

    let _ = app.update(Message::DismissRun);
    assert!(app.ctx.run_toast_report().is_none());
    let _ = app.update(run_key());
    let _ = app.update(Message::RunPerConfiguration);
    assert_eq!(app.ctx.doc.rocket().flights().len(), 1, "a blocked run must not add configuration flights");
    assert_eq!(app.simulate.flight(id).unwrap().ticket, ticket);
    assert!(app.ctx.run_pending() && app.ctx.run_toast_report().is_none());

    let _ = app.update(Message::Mode(Mode::Simulate));
    finish_run_flight(&mut app, id);
    assert!(!app.ctx.run_pending());
    assert_eq!(app.simulate.shown.ids, [id]);
    let _ = app.update(run_key());
    assert!(app.ctx.run_pending());
    assert_ne!(app.simulate.flight(id).unwrap().ticket, ticket, "the completed flight can be run again");
}

#[test]
fn opening_a_run_outside_the_comparison_preserves_manual_ticks() {
    use crate::app::Mode;
    use bowshock_app_core::Request;
    use bowshock_simulate::simulate::Message as Simulate;

    let mut app = App::with_example();
    let [first, second, _, focused] = super::simulate_support::ids_of(&app.simulate);
    let _ = app.update(Message::Mode(Mode::Simulate));
    for id in [first, second] {
        if app.simulate.flight(id).unwrap().slot.is_none() {
            let _ = app.update(Message::Simulate(Simulate::Tick(id)));
        }
    }
    assert!(app.simulate.shown.compare);
    let slots = |app: &App| [first, second].map(|id| app.simulate.flight(id).unwrap().slot);
    let manual_slots = slots(&app);
    let _ = app.update(Message::Simulate(Simulate::Click(focused)));
    let _ = app.update(Message::RunSelected);
    let _ = app.update(Message::Mode(Mode::Build));
    finish_run_flight(&mut app, focused);

    let _ = app.update(Message::Request(Request::OpenRun));
    assert_eq!(app.simulate.shown.ids, [focused]);
    assert!(!app.simulate.shown.compare);
    assert_eq!(slots(&app), manual_slots);
    {
        let mut compact = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1120.0, 640.0), app.view());
        assert!(compact.find("Show flights").unwrap().visible_bounds().is_some());
        assert!(compact.find("Add flight").is_err());
        let mut wide = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1280.0, 800.0), app.view());
        assert!(wide.find("Add flight").unwrap().visible_bounds().is_some());
    }
    let _ = app.update(Message::Simulate(Simulate::RestoreComparison));
    assert!(app.simulate.shown.compare);
    assert_eq!(slots(&app), manual_slots);
}

fn finish_run_flight(app: &mut App, id: bowshock_model::FlightId) {
    use bowshock_simulate::simulate::{Done, Message as Simulate};
    use std::sync::Arc;
    use std::time::Duration;

    let flight = app.simulate.flight(id).unwrap();
    let (ticket, spec) = (flight.ticket, flight.spec.clone());
    let (input, delay) = bowshock_app_core::flight::prepare(&app.ctx, &spec).unwrap();
    let done = Done {
        flight: id,
        ticket,
        revision: app.simulate.stamp(&app.ctx, &spec),
        vehicle_revision: app.simulate.revision(&app.ctx),
        spec,
        flat_ground: false,
        delay,
        dt: input.dt,
        outcome: Ok((Arc::new(bowshock_sim::simulate(&input)), Duration::ZERO)),
        input: Arc::new(input),
    };
    let _ = app.update(Message::Simulate(Simulate::Done(Box::new(done))));
}

fn run_key() -> Message {
    Message::Key(KeyPress { key: keyboard::Key::Named(keyboard::key::Named::F5), modifiers: keyboard::Modifiers::empty(), captured: false })
}

#[test]
fn cmd_e_opens_the_example_and_the_lanes_show_it() {
    let mut app = App::new();
    assert!(app.ctx.doc.rocket().parts().is_empty());
    let _ = app.update(Message::Key(KeyPress { key: keyboard::Key::Character("e".into()), modifiers: keyboard::Modifiers::COMMAND, captured: false }));
    assert!(!app.ctx.doc.rocket().parts().is_empty(), "the example is loaded");
    let names = app.lanes.debug_names(&app.ctx);
    assert!(names.iter().any(|n| n == "Nose cone"), "the lanes list the example's parts: {names:?}");
}

#[test]
fn clicking_mass_steps_through_every_mass_unit_and_back() {
    use bowshock_ui::units::Family;
    let mut app = App::with_example();
    let start = app.ctx.units.unit(Family::Mass).symbol;
    let mut seen = vec![start];
    for _ in 1..Family::Mass.quantity().units().len() {
        let _ = app.update(Message::Chrome(chrome::Message::NextMassUnit));
        seen.push(app.ctx.units.unit(Family::Mass).symbol);
    }
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), Family::Mass.quantity().units().len(), "each click shows a new mass unit: {seen:?}");
    let _ = app.update(Message::Chrome(chrome::Message::NextMassUnit));
    assert_eq!(app.ctx.units.unit(Family::Mass).symbol, start, "after the last unit it wraps around");
}
