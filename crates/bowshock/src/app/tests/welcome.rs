use super::*;
use crate::app::env;
use bowshock_app_core::render::scene::InsideView;
use bowshock_app_core::settings::StartView;
use bowshock_chrome::prefs::welcome::{Message as Welcome, Start};

fn first_start(name: &str, example: bool) -> (App, std::path::PathBuf) {
    let file = std::env::temp_dir().join(format!("bowshock_welcome_{}_{name}.json", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let app = App::launch_in(env::Env { welcome: env::Welcome::FirstLaunch, settings_file: Some(file.clone()), ..env::Env::for_tests() }, example);
    (app, file)
}

fn click_at_minimum_size(app: &mut App, label: &str) {
    let size = iced::Size::new(1120.0, 640.0);
    let message = {
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), size, app.welcome.view(app.ctx()).unwrap());
        ui.click(label).unwrap_or_else(|e| panic!("{label}: {e}"));
        ui.into_messages().find(|message| !matches!(message, Welcome::Nothing)).unwrap()
    };
    let _ = app.update(Message::Welcome(message));
}

#[test]
fn a_forced_welcome_shows_on_any_start() {
    let forced = env::Env { welcome: env::Welcome::Forced, ..env::Env::for_tests() };
    assert!(App::launch_in(forced, true).welcome.is_open(), "even one that opens the example");
}

#[test]
fn the_welcome_shows_only_on_a_plain_first_start_and_escape_skips_it_for_good() {
    let (mut app, file) = first_start("skip", false);
    assert!(app.welcome.is_open());
    let _ = app.update(Message::New);
    assert!(app.welcome.is_open(), "the window behind it takes nothing");
    let captured = {
        let size = iced::Size::new(1120.0, 640.0);
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), size, app.welcome.view(app.ctx()).unwrap());
        ui.tap_key(keyboard::key::Named::Escape) == iced::event::Status::Captured
    };
    let _ = app.update(Message::Key(KeyPress { key: keyboard::key::Named::Escape.into(), modifiers: keyboard::Modifiers::empty(), captured }));
    assert!(!app.welcome.is_open());
    assert!(file.exists(), "skipping keeps the defaults, so the next start has a settings file");
    assert_eq!(settings::Settings::load(Some(&file)).units, UnitSystem::default());
    let _ = std::fs::remove_file(&file);
    let (app, file) = first_start("example", true);
    assert!(!app.welcome.is_open(), "a start that opens the example leaves the welcome for the next one");
    assert!(!file.exists());
    assert!(!App::launch_in(env::Env::for_tests(), false).welcome.is_open());
}

#[test]
fn the_welcome_s_choices_are_kept_and_apply_at_once() {
    let (mut app, file) = first_start("choices", false);
    let _ = app.update(Message::Welcome(Welcome::Units(UnitSystem::IN_OZ_S)));
    let _ = app.update(Message::Welcome(Welcome::Theme(false)));
    let _ = app.update(Message::Welcome(Welcome::StartView(StartView { three_d: true, shell: InsideView::Cutaway })));
    let _ = app.update(Message::Welcome(Welcome::Updates(false)));
    assert_eq!(app.viewport.inside(), InsideView::Cutaway, "the Build view behind follows at once");
    let _ = app.update(Message::Welcome(Welcome::Start(Start::Blank)));
    assert!(!app.welcome.is_open());
    let kept = settings::Settings::load(Some(&file));
    assert_eq!(kept.units, UnitSystem::IN_OZ_S);
    assert!(!kept.dark && !kept.check_updates);
    assert_eq!(kept.start_view, StartView { three_d: true, shell: InsideView::Cutaway });
    let _ = std::fs::remove_file(&file);
}

#[test]
fn the_welcome_takes_a_custom_unit_mix() {
    use bowshock_ui::units::Family;
    let (mut app, file) = first_start("custom-units", false);
    click_at_minimum_size(&mut app, "Custom");
    assert_eq!(app.ctx.settings.units, UnitSystem::default(), "choosing Custom changes nothing until a unit is picked");
    click_at_minimum_size(&mut app, "in");
    click_at_minimum_size(&mut app, "kg");
    let mix = UnitSystem::MM_G_S.with(Family::Length, "in").with(Family::Mass, "kg");
    click_at_minimum_size(&mut app, "Blank rocket");
    assert_eq!(settings::Settings::load(Some(&file)).units, mix);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn a_welcome_preset_collapses_custom_and_skip_stays_reachable() {
    use bowshock_ui::units::Family;

    let (mut app, file) = first_start("custom-to-preset", false);
    let custom_visible = |app: &App| {
        let size = iced::Size::new(1120.0, 640.0);
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), size, app.welcome.view(app.ctx()).unwrap());
        ui.find(Family::Length.label()).ok().and_then(|text| text.visible_bounds()).is_some()
    };
    click_at_minimum_size(&mut app, "Custom");
    click_at_minimum_size(&mut app, "in");
    click_at_minimum_size(&mut app, "mm");
    assert_eq!(app.ctx.settings.units, UnitSystem::MM_G_S);
    assert!(custom_visible(&app), "a quantity edit can match a preset without leaving the Custom view");
    click_at_minimum_size(&mut app, "in · oz · s");
    assert_eq!(app.ctx.settings.units, UnitSystem::IN_OZ_S);
    assert!(!custom_visible(&app), "an explicit preset selection closes the per-quantity choices");

    click_at_minimum_size(&mut app, "Custom");
    assert!(custom_visible(&app));
    click_at_minimum_size(&mut app, "Skip");
    assert!(!app.welcome.is_open());
    assert_eq!(settings::Settings::load(Some(&file)).units, UnitSystem::IN_OZ_S);
    let _ = std::fs::remove_file(&file);
}

/// Blank rocket starts a new rocket as File > New does (so a session already open is not what you get); Skip and Escape keep
/// whatever is open.
#[test]
fn blank_rocket_is_file_new_and_skip_keeps_what_is_open() {
    use bowshock_app_core::Request;
    assert!(matches!(Start::Blank.request(), Some(Request::New)));
    assert!(Start::Skip.request().is_none());
    assert!(matches!(Start::Open.request(), Some(Request::Open)));
    // Escape on the welcome skips it: the rocket behind stays.
    let forced = env::Env { welcome: env::Welcome::Forced, ..env::Env::for_tests() };
    let mut app = App::launch_in(forced, true);
    let parts = app.ctx.doc.rocket().parts().len();
    let _ = app.update(Message::Cancel);
    assert!(!app.welcome.is_open());
    assert_eq!(app.ctx.doc.rocket().parts().len(), parts);
    assert!(parts > 0);
    // The request Blank rocket sends, as the app routes it, empties a clean rocket.
    let _ = app.update(Message::New);
    assert!(app.ctx.doc.rocket().parts().is_empty());
}
