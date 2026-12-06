#![allow(unused_must_use)] // The tests drive `update` directly and have no runtime to hand its tasks to.

use std::path::PathBuf;

use iced::keyboard;

use super::*;
use crate::app::checks::Id;
#[cfg(feature = "cfd")]
use crate::app::settings::LocalSolver;
use crate::app::settings::Settings;
use crate::app::{App, KeyPress};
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
    app.update(app::Message::Key(KeyPress { key, modifiers, captured: false }));
}

#[test]
fn the_list_has_the_sections_in_order() {
    let labels: Vec<_> = Section::ALL.iter().map(|s| s.label()).collect();
    #[cfg(feature = "cfd")]
    assert_eq!(labels, ["Appearance", "Editor", "Units", "Checks", "Compute", "Storage", "Experimental"]);
    #[cfg(not(feature = "cfd"))]
    assert_eq!(labels, ["Appearance", "Editor", "Units", "Checks", "Storage"], "no Compute and no Experimental without the cfd feature");
}

#[cfg(feature = "cfd")]
#[test]
fn compute_is_listed_only_while_cfd_is_on() {
    let mut ctx = Ctx::new();
    let names = |ctx: &Ctx| Section::listed(ctx).iter().map(|s| s.label()).collect::<Vec<_>>();
    assert_eq!(names(&ctx), ["Appearance", "Editor", "Units", "Checks", "Compute", "Storage", "Experimental"], "the tests start with CFD on");
    ctx.experimental_cfd = false;
    assert_eq!(names(&ctx), ["Appearance", "Editor", "Units", "Checks", "Storage", "Experimental"]);
}

#[cfg(feature = "cfd")]
#[test]
fn the_cfd_switch_is_kept_and_turning_it_off_leaves_the_compute_page() {
    let (mut app, file) = open_app("experimental");
    app.update(app::Message::Prefs(Message::Open(Section::Compute)));
    app.update(app::Message::Prefs(Message::Cfd(false)));
    assert!(!app.ctx().cfd_enabled());
    assert!(!Settings::load(Some(&file)).experimental_cfd);
    assert!(app.prefs().section() == Section::Experimental, "the Compute page went with CFD");
    app.update(app::Message::Prefs(Message::Cfd(true)));
    assert!(app.ctx().cfd_enabled());
    assert!(Settings::load(Some(&file)).experimental_cfd);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn the_checks_page_switches_checks_sets_thresholds_and_resets_them() {
    let (mut app, file) = open_app("checks");
    app.update(app::Message::Prefs(Message::Open(Section::Checks)));
    app.update(app::Message::Prefs(Message::CheckOn(Id::Flutter, false)));
    app.update(app::Message::Prefs(Message::CheckValue(Id::RailExit, 22.0)));
    app.update(app::Message::Prefs(Message::CheckOn(Id::NoMotor, false)));
    assert!(!app.ctx().checks.on(Id::Flutter) && app.ctx().checks.on(Id::NoMotor), "a locked check stays on");
    assert_eq!(app.ctx().checks.rail_exit(), 22.0);
    let kept = Settings::load(Some(&file)).checks;
    assert_eq!(kept, app.ctx().checks, "every change is kept at once");
    assert!(!kept.is_default(Id::Flutter) && !kept.is_default(Id::RailExit) && kept.is_default(Id::NoNose));
    app.update(app::Message::Prefs(Message::CheckReset(Id::Flutter)));
    assert!(app.ctx().checks.on(Id::Flutter) && app.ctx().checks.rail_exit() == 22.0, "one row back to its default");
    app.update(app::Message::Prefs(Message::CheckResetAll));
    assert!(app.ctx().checks.all_default() && Settings::load(Some(&file)).checks.all_default());
    let _ = std::fs::remove_file(&file);
}

#[test]
fn the_stability_link_closes_preferences_and_shows_the_rocket() {
    let mut app = App::with_example();
    app.update(app::Message::Prefs(Message::Open(Section::Checks)));
    app.ctx_mut().selection = app::Selection::Part(app.ctx().doc.rocket().parts()[0].id);
    app.update(app::Message::Prefs(Message::StabilityLimits));
    assert!(!app.prefs().is_open());
    assert_eq!(app.ctx().selection, app::Selection::None, "nothing selected: the Inspector shows the rocket and its limits");
}

#[test]
fn navigation_opens_on_a_page_and_remembers_it() {
    let mut ctx = Ctx::new();
    let mut state = State::new();
    assert!(!state.is_open());
    state.update(Message::Show, &mut ctx);
    assert!(state.is_open());
    assert_eq!(state.section(), Section::Appearance, "the first page opens first");
    state.update(Message::Select(Section::Units), &mut ctx);
    assert_eq!(state.section(), Section::Units);
    state.update(Message::Close, &mut ctx);
    assert!(!state.is_open());
    state.update(Message::Show, &mut ctx);
    assert_eq!(state.section(), Section::Units, "it comes back to the page it was left on");
    state.update(Message::Open(Section::Storage), &mut ctx);
    assert!(state.is_open());
    assert_eq!(state.section(), Section::Storage, "Open goes to the named page");
    state.update(Message::Nothing, &mut ctx);
    assert_eq!(state.section(), Section::Storage);
}

#[test]
fn leaving_storage_drops_an_unanswered_clear() {
    let mut ctx = Ctx::new();
    let mut state = State::new();
    state.update(Message::Open(Section::Storage), &mut ctx);
    state.update(Message::Storage(storage::Message::Ask(storage::Kind::Gpu)), &mut ctx);
    assert!(state.view(&ctx).is_some());
    state.update(Message::Select(Section::Units), &mut ctx);
    state.update(Message::Select(Section::Storage), &mut ctx);
    assert!(state.storage_confirm().is_none(), "the question does not wait on the page");
}

#[test]
fn the_theme_is_kept() {
    let (mut app, file) = open_app("theme");
    assert!(app.ctx().dark);
    app.update(app::Message::Prefs(Message::Show));
    app.update(app::Message::Prefs(Message::Theme(false)));
    assert!(!app.ctx().dark);
    assert!(!Settings::load(Some(&file)).dark, "Light is in the settings file");
    app.update(app::Message::Prefs(Message::Theme(true)));
    assert!(app.ctx().dark);
    assert!(Settings::load(Some(&file)).dark, "Dark is kept too");
    app.update(app::Message::Prefs(Message::Close));
    let _ = std::fs::remove_file(&file);
}

#[cfg(feature = "cfd")]
#[test]
fn the_unit_set_and_the_solver_are_kept() {
    let (mut app, file) = open_app("units");
    let mix = UnitSystem::MM_G_S.with(Family::Length, "in").with(Family::Mass, "kg");
    app.update(app::Message::Prefs(Message::Show));
    app.update(app::Message::Prefs(Message::Units(mix)));
    app.update(app::Message::Prefs(Message::Solver(LocalSolver::Cpu)));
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
    app.update(app::Message::New);
    app.update(app::Message::Mode(crate::app::Mode::Analyze));
    assert_eq!(app.ctx().mode, crate::app::Mode::Build);
    assert_eq!(app.ctx().doc.revision(), revision);
    app.update(app::Message::Key(KeyPress {
        key: keyboard::Key::Named(keyboard::key::Named::Escape),
        modifiers: keyboard::Modifiers::empty(),
        captured: false,
    }));
    assert!(!app.prefs().is_open());
    app.update(app::Message::Mode(crate::app::Mode::Analyze));
    assert_eq!(app.ctx().mode, crate::app::Mode::Analyze, "the page answers again once it is closed");
    let _ = std::fs::remove_file(&file);
}

#[test]
fn every_page_draws() {
    let mut ctx = Ctx::new();
    let mut state = State::new();
    for section in Section::ALL {
        state.update(Message::Open(section), &mut ctx);
        assert!(state.view(&ctx).is_some(), "{section:?}");
    }
}

#[test]
fn placing_parts_is_set_in_the_editor_section_and_kept() {
    let (mut app, file) = open_app("placing");
    assert!(!app.ctx().click_to_place);
    app.update(app::Message::Prefs(Message::Open(Section::Editor)));
    assert_eq!(app.prefs().section(), Section::Editor);
    app.update(app::Message::Prefs(Message::Placing(true)));
    assert!(app.ctx().click_to_place);
    assert!(Settings::load(Some(&file)).click_to_place, "Click to place is in the settings file");
    app.update(app::Message::Prefs(Message::Placing(false)));
    assert!(!app.ctx().click_to_place && !Settings::load(Some(&file)).click_to_place);
    assert_eq!(super::editor::PLACING_NOTE, "Click to place keeps a part in hand after you let go; click to put it down, Esc to put it back.");
    let _ = std::fs::remove_file(&file);
}

fn found(state: &State, ctx: &Ctx) -> Vec<(Section, &'static str)> {
    registry::find(&state.query, ctx).iter().map(|e| (e.section, e.label)).collect()
}

#[test]
fn a_query_finds_a_setting_on_another_page_and_draws_it_in_place() {
    let mut ctx = Ctx::new();
    let mut state = State::new();
    state.update(Message::Show, &mut ctx);
    assert_eq!(state.section(), Section::Appearance);
    state.update(Message::Search("flutter".into()), &mut ctx);
    assert!(state.searching());
    assert_eq!(found(&state, &ctx), [(Section::Checks, "Fin flutter")]);
    assert!(state.view(&ctx).is_some());
    assert_eq!(state.section(), Section::Appearance, "searching does not change the page");
    // The result is the page's own control: its message is the page's message.
    state.update(Message::CheckOn(Id::Flutter, false), &mut ctx);
    assert!(!ctx.checks.on(Id::Flutter));
}

#[test]
fn keywords_find_settings_too() {
    let mut ctx = Ctx::new();
    let mut state = State::new();
    state.update(Message::Search("dark".into()), &mut ctx);
    assert_eq!(found(&state, &ctx), [(Section::Appearance, "Theme")], "dark is a keyword of the theme");
    state.update(Message::Search("warning".into()), &mut ctx);
    let hits = found(&state, &ctx);
    assert!(hits.len() > 10 && hits.iter().all(|(s, _)| *s == Section::Checks), "warning finds the checks");
    state.update(Message::Search("UNITS inch".into()), &mut ctx);
    assert!(found(&state, &ctx).iter().all(|(s, _)| *s == Section::Units) && !found(&state, &ctx).is_empty(), "every word must match, case aside");
}

#[test]
fn an_empty_query_restores_the_page() {
    let mut ctx = Ctx::new();
    let mut state = State::new();
    state.update(Message::Open(Section::Units), &mut ctx);
    state.update(Message::Search("theme".into()), &mut ctx);
    assert!(state.searching());
    state.update(Message::Search(String::new()), &mut ctx);
    assert!(!state.searching() && state.section() == Section::Units);
    state.update(Message::Search("theme".into()), &mut ctx);
    state.update(Message::ClearSearch, &mut ctx);
    assert!(!state.searching() && state.view(&ctx).is_some());
    state.update(Message::Search("theme".into()), &mut ctx);
    state.update(Message::Select(Section::Editor), &mut ctx);
    assert!(!state.searching() && state.section() == Section::Editor, "choosing a page leaves the search");
}

#[test]
fn a_query_with_no_match_says_so() {
    let mut ctx = Ctx::new();
    let mut state = State::new();
    state.update(Message::Show, &mut ctx);
    state.update(Message::Search("zzzzqx".into()), &mut ctx);
    assert!(found(&state, &ctx).is_empty());
    assert!(state.view(&ctx).is_some(), "the empty block draws");
}

#[test]
fn escape_clears_the_search_before_it_closes_the_window() {
    let (mut app, file) = open_app("search_escape");
    app.update(app::Message::Prefs(Message::Show));
    app.update(app::Message::Prefs(Message::Search("theme".into())));
    let esc = |app: &mut App| key(app, keyboard::Key::Named(keyboard::key::Named::Escape), keyboard::Modifiers::empty());
    esc(&mut app);
    assert!(app.prefs().is_open() && !app.prefs().searching(), "the first Escape empties the box");
    esc(&mut app);
    assert!(!app.prefs().is_open(), "the second closes the window");
    let _ = std::fs::remove_file(&file);
}

#[test]
fn every_entry_draws_in_the_results() {
    let ctx = Ctx::new();
    let mut state = State::new();
    for entry in registry::all() {
        state.query = entry.label.to_string();
        assert!(registry::find(&state.query, &ctx).iter().any(|e| e.label == entry.label), "{}", entry.label);
        assert!(state.view_for_test(&ctx));
    }
}
