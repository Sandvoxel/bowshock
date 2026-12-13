#![allow(unused_must_use)] // The tests drive `update` directly and have no runtime to hand its tasks to.

use super::*;
use bowshock_app_core::checks::Id;

#[test]
fn the_list_has_the_sections_in_order() {
    let labels: Vec<_> = PrefsSection::ALL.iter().map(|s| s.label()).collect();
    #[cfg(feature = "cfd")]
    assert_eq!(labels, ["Appearance", "Editor", "Units", "Checks", "Compute", "Storage", "Experimental", "About"]);
    #[cfg(not(feature = "cfd"))]
    assert_eq!(labels, ["Appearance", "Editor", "Units", "Checks", "Storage", "About"], "no Compute and no Experimental without the cfd feature");
}

#[cfg(feature = "cfd")]
#[test]
fn compute_is_listed_only_while_cfd_is_on() {
    let mut ctx = Ctx::new();
    let names = |ctx: &Ctx| PrefsSection::listed(ctx).iter().map(|s| s.label()).collect::<Vec<_>>();
    assert_eq!(names(&ctx), ["Appearance", "Editor", "Units", "Checks", "Compute", "Storage", "Experimental", "About"], "the tests start with CFD on");
    ctx.experimental_cfd = false;
    assert_eq!(names(&ctx), ["Appearance", "Editor", "Units", "Checks", "Storage", "Experimental", "About"]);
}

#[test]
fn navigation_opens_on_a_page_and_remembers_it() {
    let mut ctx = Ctx::new();
    let mut state = State::new();
    assert!(!state.is_open());
    state.update(Message::Show, &mut ctx);
    assert!(state.is_open());
    assert_eq!(state.section(), PrefsSection::Appearance, "the first page opens first");
    state.update(Message::Select(PrefsSection::Units), &mut ctx);
    assert_eq!(state.section(), PrefsSection::Units);
    state.update(Message::Close, &mut ctx);
    assert!(!state.is_open());
    state.update(Message::Show, &mut ctx);
    assert_eq!(state.section(), PrefsSection::Units, "it comes back to the page it was left on");
    state.update(Message::Open(PrefsSection::Storage), &mut ctx);
    assert!(state.is_open());
    assert_eq!(state.section(), PrefsSection::Storage, "Open goes to the named page");
    state.update(Message::Nothing, &mut ctx);
    assert_eq!(state.section(), PrefsSection::Storage);
}

#[test]
fn leaving_storage_drops_an_unanswered_clear() {
    let mut ctx = Ctx::new();
    let mut state = State::new();
    state.update(Message::Open(PrefsSection::Storage), &mut ctx);
    state.update(Message::Storage(storage::Message::Ask(storage::Kind::Motors)), &mut ctx);
    state.update(Message::Select(PrefsSection::Units), &mut ctx);
    assert!(state.storage.confirm().is_none(), "the question does not wait on the page");
}

#[test]
fn a_hidden_storage_question_does_not_intercept_escape() {
    use storage::{Kind, Message as Storage};

    let mut ctx = Ctx::new();
    let mut state = State::new();
    state.update(Message::Open(PrefsSection::Storage), &mut ctx);
    state.update(Message::Storage(Storage::Ask(Kind::Motors)), &mut ctx);
    state.update(Message::Search("theme".into()), &mut ctx);
    assert!(matches!(state.escape_message(), Message::ClearSearch));
    state.update(state.escape_message(), &mut ctx);
    assert!(state.storage.confirm().is_none(), "returning to Storage doesn't resurrect the question");

    state.update(Message::Select(PrefsSection::Appearance), &mut ctx);
    state.update(Message::Search("storage".into()), &mut ctx);
    state.update(Message::Storage(Storage::Ask(Kind::Motors)), &mut ctx);
    state.update(Message::Select(PrefsSection::Units), &mut ctx);
    assert!(matches!(state.escape_message(), Message::Close), "navigating away from a search result cancels the question");
}

#[test]
fn every_page_draws() {
    let mut ctx = Ctx::new();
    let mut state = State::new();
    for section in PrefsSection::ALL {
        state.update(Message::Open(section), &mut ctx);
        assert!(state.view(&ctx).is_some(), "{section:?}");
    }
}

fn found(state: &State, ctx: &Ctx) -> Vec<(PrefsSection, &'static str)> {
    registry::find(&state.query, ctx).iter().map(|e| (e.section, e.label)).collect()
}

#[test]
fn a_query_finds_a_setting_on_another_page_and_draws_it_in_place() {
    let mut ctx = Ctx::new();
    let mut state = State::new();
    state.update(Message::Show, &mut ctx);
    assert_eq!(state.section(), PrefsSection::Appearance);
    state.update(Message::Search("flutter".into()), &mut ctx);
    assert!(state.searching());
    assert_eq!(found(&state, &ctx), [(PrefsSection::Checks, "Fin flutter")]);
    assert!(state.view(&ctx).is_some());
    assert_eq!(state.section(), PrefsSection::Appearance, "searching does not change the page");
    // The result is the page's own control: its message is the page's message.
    state.update(Message::CheckOn(Id::Flutter, false), &mut ctx);
    assert!(!ctx.checks.on(Id::Flutter));
}

#[test]
fn keywords_find_settings_too() {
    let mut ctx = Ctx::new();
    let mut state = State::new();
    state.update(Message::Search("dark".into()), &mut ctx);
    assert_eq!(found(&state, &ctx), [(PrefsSection::Appearance, "Theme")], "dark is a keyword of the theme");
    state.update(Message::Search("warning".into()), &mut ctx);
    let hits = found(&state, &ctx);
    assert!(hits.len() > 10 && hits.iter().all(|(s, _)| *s == PrefsSection::Checks), "warning finds the checks");
    state.update(Message::Search("UNITS inch".into()), &mut ctx);
    assert!(found(&state, &ctx).iter().all(|(s, _)| *s == PrefsSection::Units) && !found(&state, &ctx).is_empty(), "every word must match, case aside");
}

#[test]
fn an_empty_query_restores_the_page() {
    let mut ctx = Ctx::new();
    let mut state = State::new();
    state.update(Message::Open(PrefsSection::Units), &mut ctx);
    state.update(Message::Search("theme".into()), &mut ctx);
    assert!(state.searching());
    state.update(Message::Search(String::new()), &mut ctx);
    assert!(!state.searching() && state.section() == PrefsSection::Units);
    state.update(Message::Search("theme".into()), &mut ctx);
    state.update(Message::ClearSearch, &mut ctx);
    assert!(!state.searching() && state.view(&ctx).is_some());
    state.update(Message::Search("theme".into()), &mut ctx);
    state.update(Message::Select(PrefsSection::Editor), &mut ctx);
    assert!(!state.searching() && state.section() == PrefsSection::Editor, "choosing a page leaves the search");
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
fn every_entry_draws_in_the_results() {
    let ctx = Ctx::new();
    let mut state = State::new();
    for entry in registry::all() {
        state.query = entry.label.to_string();
        assert!(registry::find(&state.query, &ctx).iter().any(|e| e.label == entry.label), "{}", entry.label);
        assert!(state.view_for_test(&ctx));
    }
}

#[test]
fn the_this_rocket_controls_edit_the_open_rocket_and_not_the_settings() {
    use bowshock_app_core::checks::Stance;
    let mut ctx = Ctx::new();
    let mut state = State::new();
    state.update(Message::Open(PrefsSection::Checks), &mut ctx);
    state.update(Message::RocketCheck(Id::Flutter, Stance::Off), &mut ctx);
    state.update(Message::RocketCheckValue(Id::RailExit, Some(25.0)), &mut ctx);
    assert!(ctx.checks.all_default(), "the settings are untouched");
    assert!(!ctx.effective_checks().on(Id::Flutter) && ctx.effective_checks().rail_exit() == 25.0);
    assert!(ctx.doc.is_dirty() && ctx.doc.undo_label() == Some("Override check"));
    assert!(state.view(&ctx).is_some(), "the page draws with overrides, with and without a rocket");
    assert_eq!(ctx.doc.undo().as_deref(), Some("Override check"));
    ctx.doc.undo();
    assert!(ctx.doc.rocket().check_overrides().is_empty());
    state.update(Message::RocketCheck(Id::NoMotor, Stance::Off), &mut ctx);
    assert!(ctx.effective_checks().on(Id::NoMotor), "a locked check cannot be overridden off");
}
