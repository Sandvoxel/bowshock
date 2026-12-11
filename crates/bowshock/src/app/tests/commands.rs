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
    #[cfg(feature = "cfd")]
    let _ = app.update(Message::Analyze(bowshock_analyze::analyze::Message::Cfd(0, bowshock_analyze::analyze::cfd::Event::Machines(Vec::new()))));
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
    let _ = app.update(Message::Chrome(Chrome::DuplicateConfig));
    let copy = app.ctx.doc.rocket().active_config_id();
    assert_ne!(copy, first);
    assert_eq!(app.ctx.doc.rocket().configurations().len(), 2);
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket().active_config_id(), first);

    // Rename through the menu's field.
    let _ = app.update(Message::Chrome(Chrome::DuplicateConfig));
    let _ = app.update(Message::Chrome(Chrome::BeginRename));
    let _ = app.update(Message::Chrome(Chrome::RenameInput("Windy day".to_string())));
    let _ = app.update(Message::Chrome(Chrome::CommitRename));
    let rocket = app.ctx.doc.rocket();
    assert_eq!(rocket.configuration_name(rocket.active_config_id()).as_deref(), Some("Windy day"));

    // Delete: one is removed, the last one stays (with a message).
    let active = rocket.active_config_id();
    let _ = app.update(Message::Chrome(Chrome::DeleteConfig(active)));
    assert_eq!(app.ctx.doc.rocket().configurations().len(), 1);
    let last = app.ctx.doc.rocket().active_config_id();
    let _ = app.update(Message::Chrome(Chrome::DeleteConfig(last)));
    assert_eq!(app.ctx.doc.rocket().configurations().len(), 1);
    assert!(app.ctx.notice.is_some());
}

/// *Edit* on a configuration makes it current and opens the motor picker on it; Escape closes the picker.
#[test]
fn edit_on_a_configuration_makes_it_current_and_opens_the_picker_on_it() {
    use bowshock_chrome::chrome::Message as Chrome;
    let mut app = App::with_example();
    let first = app.ctx.doc.rocket().active_config_id();
    let _ = app.update(Message::Chrome(Chrome::DuplicateConfig));
    assert_ne!(app.ctx.doc.rocket().active_config_id(), first);
    let _ = app.update(Message::Chrome(Chrome::EditConfig(first)));
    assert_eq!(app.ctx.doc.rocket().active_config_id(), first);
    assert!(app.chrome.overlay(&app.ctx).is_some(), "the motor picker is showing");
    // Escape is the app's Cancel; the open chooser takes the screen and closes on it.
    let _ = app.update(Message::Cancel);
    assert!(app.chrome.overlay(&app.ctx).is_none());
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

/// The run leaves a report with one pending line per flight, and opening Simulate clears it.
#[test]
fn run_starts_a_report_and_simulate_clears_it() {
    let mut app = App::with_example();
    let count = app.ctx().doc.rocket().flights().len();
    let _ = app.update(Message::Run);
    assert_eq!(app.ctx().mode, crate::app::Mode::Build);
    let report = app.ctx().run.as_ref().expect("a report");
    assert_eq!(report.lines.len(), count);
    assert_eq!(report.pending, count);
    assert!(report.lines.iter().all(|l| l.outcome.is_none()));
    assert!(app.ctx().run_pending() && app.ctx().animating());
    let _ = app.update(Message::Mode(crate::app::Mode::Simulate));
    assert!(app.ctx().run.is_none());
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
