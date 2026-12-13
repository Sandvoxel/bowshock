use std::path::PathBuf;

use iced::keyboard;

use super::*;
use crate::app::env;
use crate::app::menu::PrefsSection;
#[cfg(feature = "cfd")]
use crate::app::settings::LocalSolver;
use crate::app::settings::Settings;
use bowshock_app_core::checks::Id;
use bowshock_chrome::prefs::Message as Prefs;
#[cfg(feature = "cfd")]
use bowshock_ui::units::Family;

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("bowshock_prefs_{}_{name}.json", std::process::id()))
}

fn open_app(name: &str) -> (App, PathBuf) {
    let file = scratch(name);
    let _ = std::fs::remove_file(&file);
    let mut app = App::new();
    app.ctx_mut().settings_file = Some(file.clone());
    (app, file)
}

fn key(app: &mut App, key: keyboard::Key, modifiers: keyboard::Modifiers) {
    let _ = app.update(Message::Key(KeyPress { key, modifiers, captured: false }));
}

#[cfg(feature = "cfd")]
#[test]
fn the_cfd_switch_is_kept_and_turning_it_off_leaves_the_compute_page() {
    let (mut app, file) = open_app("experimental");
    let _ = app.update(Message::Prefs(Prefs::Open(PrefsSection::Compute)));
    let _ = app.update(Message::Prefs(Prefs::Cfd(false)));
    assert!(!app.ctx().cfd_enabled());
    assert!(!Settings::load(Some(&file)).experimental_cfd);
    assert!(app.prefs().section() == PrefsSection::Experimental, "the Compute page went with CFD");
    let _ = app.update(Message::Prefs(Prefs::Cfd(true)));
    assert!(app.ctx().cfd_enabled());
    assert!(Settings::load(Some(&file)).experimental_cfd);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn the_build_view_starts_as_preferences_say() {
    use bowshock_app_core::render::scene::InsideView;
    use bowshock_app_core::settings::StartView;
    let (mut app, file) = open_app("start-view");
    let _ = app.update(Message::Prefs(Prefs::StartView(StartView { three_d: true, shell: InsideView::XRay })));
    assert_eq!(app.viewport.inside(), InsideView::Solid, "the open view keeps its own until the next start");
    let next = App::launch_in(env::Env { settings_file: Some(file.clone()), ..env::Env::for_tests() }, true);
    assert_eq!(next.viewport.inside(), InsideView::XRay);
    assert_eq!(next.viewport.camera().ortho_blend, 0.0, "3D: the perspective home view");
    let _ = std::fs::remove_file(&file);
    let default = App::launch_in(env::Env { settings_file: Some(file.clone()), ..env::Env::for_tests() }, true);
    assert_eq!(default.viewport.inside(), InsideView::Solid);
    assert_eq!(default.viewport.camera().ortho_blend, 1.0, "no setting: the 2D profile, as before");
}

#[test]
fn build_starts_with_the_symmetry_and_angle_snap_preferences_set() {
    use bowshock_app_core::settings::Placement;
    let (mut app, file) = open_app("placement");
    assert_eq!((app.drag.symmetry, app.drag.angle_snap), (3, 0), "the defaults");
    let _ = app.update(Message::Prefs(Prefs::Placement(Placement { symmetry: 4, angle_snap: 45 })));
    assert_eq!((app.drag.symmetry, app.drag.angle_snap), (4, 45), "at once");
    let next = App::launch_in(env::Env { settings_file: Some(file.clone()), ..env::Env::for_tests() }, true);
    assert_eq!((next.drag.symmetry, next.drag.angle_snap), (4, 45), "and at the next start");
    // A count or snap the bin does not offer is the default.
    std::fs::write(&file, r#"{"symmetry":5,"angle_snap":"x"}"#).unwrap();
    assert_eq!(Settings::load(Some(&file)).placement, Placement::default());
    let _ = std::fs::remove_file(&file);
}

#[test]
fn the_checks_page_switches_checks_sets_thresholds_and_resets_them() {
    let (mut app, file) = open_app("checks");
    let _ = app.update(Message::Prefs(Prefs::Open(PrefsSection::Checks)));
    let _ = app.update(Message::Prefs(Prefs::CheckOn(Id::Flutter, false)));
    let _ = app.update(Message::Prefs(Prefs::CheckValue(Id::RailExit, 22.0)));
    let _ = app.update(Message::Prefs(Prefs::CheckOn(Id::NoMotor, false)));
    assert!(!app.ctx().checks.on(Id::Flutter) && app.ctx().checks.on(Id::NoMotor), "a locked check stays on");
    assert_eq!(app.ctx().checks.rail_exit(), 22.0);
    let kept = Settings::load(Some(&file)).checks;
    assert_eq!(kept, app.ctx().checks, "every change is kept at once");
    assert!(!kept.is_default(Id::Flutter) && !kept.is_default(Id::RailExit) && kept.is_default(Id::NoNose));
    let _ = app.update(Message::Prefs(Prefs::CheckReset(Id::Flutter)));
    assert!(app.ctx().checks.on(Id::Flutter) && app.ctx().checks.rail_exit() == 22.0, "one row back to its default");
    let _ = app.update(Message::Prefs(Prefs::CheckResetAll));
    assert!(app.ctx().checks.all_default() && Settings::load(Some(&file)).checks.all_default());
    let _ = std::fs::remove_file(&file);
}

#[test]
fn the_stability_link_closes_preferences_and_shows_the_rocket() {
    let mut app = App::with_example();
    let _ = app.update(Message::Prefs(Prefs::Open(PrefsSection::Checks)));
    app.ctx_mut().selection = Selection::Part(app.ctx().doc.rocket().parts()[0].id);
    let _ = app.update(Message::Prefs(Prefs::StabilityLimits));
    assert!(!app.prefs().is_open());
    assert_eq!(app.ctx().selection, Selection::None, "nothing selected: the Inspector shows the rocket and its limits");
}

#[test]
fn the_theme_is_kept() {
    let (mut app, file) = open_app("theme");
    assert!(app.ctx().dark);
    let _ = app.update(Message::Prefs(Prefs::Show));
    let _ = app.update(Message::Prefs(Prefs::Theme(false)));
    assert!(!app.ctx().dark);
    assert!(!Settings::load(Some(&file)).dark, "Light is in the settings file");
    let _ = app.update(Message::Prefs(Prefs::Theme(true)));
    assert!(app.ctx().dark);
    assert!(Settings::load(Some(&file)).dark, "Dark is kept too");
    let _ = app.update(Message::Prefs(Prefs::Close));
    let _ = std::fs::remove_file(&file);
}

#[cfg(feature = "cfd")]
#[test]
fn the_unit_set_and_the_solver_are_kept() {
    let (mut app, file) = open_app("units");
    let mix = UnitSystem::MM_G_S.with(Family::Length, "in").with(Family::Mass, "kg");
    let _ = app.update(Message::Prefs(Prefs::Show));
    let _ = app.update(Message::Prefs(Prefs::Units(mix)));
    let _ = app.update(Message::Prefs(Prefs::Solver(LocalSolver::Cpu)));
    assert_eq!(app.ctx().units, mix);
    let saved = Settings::load(Some(&file));
    assert_eq!(saved.units, mix);
    assert_eq!(saved.local_solver, LocalSolver::Cpu);
    assert!(saved.dark, "what was not touched is kept as it was");
    let _ = std::fs::remove_file(&file);
}

#[test]
fn the_window_takes_the_screen_until_it_closes() {
    let (mut app, file) = open_app("modal");
    key(&mut app, keyboard::Key::Character(",".into()), keyboard::Modifiers::COMMAND);
    assert!(app.prefs().is_open(), "Cmd/Ctrl+, opens it");
    // Commands of the page behind are blocked, typing is not a shortcut, Escape closes.
    let revision = app.ctx().doc.revision();
    let _ = app.update(Message::New);
    let _ = app.update(Message::Mode(crate::app::Mode::Analyze));
    assert_eq!(app.ctx().mode, crate::app::Mode::Build);
    assert_eq!(app.ctx().doc.revision(), revision);
    let _ = app.update(Message::Key(KeyPress {
        key: keyboard::Key::Named(keyboard::key::Named::Escape),
        modifiers: keyboard::Modifiers::empty(),
        captured: false,
    }));
    assert!(!app.prefs().is_open());
    let _ = app.update(Message::Mode(crate::app::Mode::Analyze));
    assert_eq!(app.ctx().mode, crate::app::Mode::Analyze, "the page answers again once it is closed");
    let _ = std::fs::remove_file(&file);
}

#[test]
fn placing_parts_is_set_in_the_editor_section_and_kept() {
    let (mut app, file) = open_app("placing");
    assert!(!app.ctx().click_to_place);
    let _ = app.update(Message::Prefs(Prefs::Open(PrefsSection::Editor)));
    assert_eq!(app.prefs().section(), PrefsSection::Editor);
    let _ = app.update(Message::Prefs(Prefs::Placing(true)));
    assert!(app.ctx().click_to_place);
    assert!(Settings::load(Some(&file)).click_to_place, "Click to place is in the settings file");
    let _ = app.update(Message::Prefs(Prefs::Placing(false)));
    assert!(!app.ctx().click_to_place && !Settings::load(Some(&file)).click_to_place);
    assert_eq!(bowshock_chrome::prefs::editor::PLACING_NOTE, "Click to place keeps a part in hand after you let go; click to put it down, Esc to put it back.");
    let _ = std::fs::remove_file(&file);
}

#[test]
fn escape_dismisses_storage_confirmation_then_search_then_preferences() {
    use bowshock_chrome::prefs::storage::{Kind, Message as Storage};
    use iced::keyboard::key::Named;
    use iced_test::futures::futures::{executor, StreamExt};
    use iced_test::runtime::{task, Action};

    let deliver = |app: &mut App, message: Message| {
        if let Some(mut actions) = task::into_stream(app.update(message)) {
            while let Some(action) = executor::block_on(actions.next()) {
                if let Action::Output(message) = action {
                    let _ = app.update(message);
                }
            }
        }
    };

    let cache_dir = scratch("escape_cache").with_extension("");
    std::fs::create_dir_all(&cache_dir).unwrap();
    let cache = cache_dir.join("fixture.motor");
    std::fs::write(&cache, b"intact").unwrap();
    let mut app = App::new();
    app.ctx_mut().env.motors_dir = Some(cache_dir.clone());
    app.ctx_mut().experimental_cfd = false;
    let _ = app.update(Message::Prefs(Prefs::Show));
    let size = iced::Size::new(1120.0, 640.0);
    let search_id = || iced::widget::Id::new("prefs-search");
    let search = {
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), size, app.prefs().view(app.ctx()).unwrap());
        ui.click(search_id()).unwrap();
        ui.typewrite("storage");
        ui.into_messages().filter(|message| matches!(message, Prefs::Search(_))).last().expect("typing in the focused search box finds Storage")
    };
    deliver(&mut app, Message::Prefs(search));
    let ask = {
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), size, app.prefs().view(app.ctx()).unwrap());
        ui.click("Clear…").expect("the cache action is available at the minimum window size");
        ui.into_messages().find(|message| matches!(message, Prefs::Storage(Storage::Ask(Kind::Motors)))).unwrap()
    };
    let _ = app.update(Message::Prefs(ask));

    let escape = |app: &mut App| {
        let status = {
            let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), size, app.prefs().view(app.ctx()).unwrap());
            ui.click(search_id()).unwrap();
            ui.tap_key(Named::Escape)
        };
        deliver(
            app,
            Message::Key(KeyPress { key: Named::Escape.into(), modifiers: keyboard::Modifiers::empty(), captured: status == iced::event::Status::Captured }),
        );
    };
    let question = |app: &App| {
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), size, app.prefs().view(app.ctx()).unwrap());
        ui.find("Clear downloaded motors?").ok().and_then(|text| text.visible_bounds()).is_some()
    };
    assert!(question(&app));
    escape(&mut app);
    assert!(app.prefs().searching() && !question(&app), "Escape cancels the question but keeps the search and the window");
    escape(&mut app);
    assert!(app.prefs().is_open() && !app.prefs().searching(), "the next Escape empties the search");
    escape(&mut app);
    assert!(!app.prefs().is_open(), "the final Escape closes Preferences");
    assert_eq!(std::fs::read(&cache).unwrap(), b"intact");
    std::fs::remove_file(&cache).unwrap();
    std::fs::remove_dir(&cache_dir).unwrap();
}
