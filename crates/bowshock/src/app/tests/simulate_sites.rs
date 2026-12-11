//! User sites, joint loads and the uncertainty envelope.

use super::simulate_support::{click_flight, fly, ids_of, state_for};
use super::App;
use bowshock_app_core::flight::MotorChoice;
use bowshock_simulate::simulate::{sites, Edit, Message, State};
use iced::keyboard;

/// A scratch file for the user sites of one test.
fn sites_file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("bowshock_user_sites_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("sites.toml")
}

#[test]
fn a_typed_place_is_saved_as_a_site_and_flights_keep_a_copy() {
    let path = sites_file("save");
    let mut app = App::with_example();
    app.ctx_mut().user_sites = bowshock_app_core::user_sites::UserSites::at(Some(path.clone()));
    let mut state = state_for(&app);
    let [nominal, ..] = ids_of(&state);
    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::empty());
    let spec = |state: &State| state.flight(nominal).unwrap().spec.clone();
    let _ = state.update(Message::Edit(Edit::Latitude(Some(36.5))), app.ctx_mut());
    let _ = state.update(Message::Edit(Edit::Longitude(Some(-101.25))), app.ctx_mut());
    let _ = state.update(Message::Edit(Edit::SiteAltitude(640.0)), app.ctx_mut());
    assert_eq!(spec(&state).site, None, "a typed place is custom");
    let place = bowshock_model::SiteCopy {
        name: String::new(),
        latitude: 36.5,
        longitude: -101.25,
        altitude: 640.0,
        organiser: None,
        waiver_ft: None,
        note: None,
        origin: bowshock_model::SiteOrigin::User,
    };
    let _ = state.update(Message::SaveSiteOpen(place), app.ctx_mut());
    let _ = state.update(Message::SaveSiteName("  Back forty ".into()), app.ctx_mut());
    let _ = state.update(Message::SaveSiteCommit, app.ctx_mut());
    let saved = app.ctx().user_sites.sites();
    assert_eq!(saved.len(), 1);
    assert_eq!((saved[0].name.as_str(), saved[0].latitude, saved[0].altitude), ("Back forty", 36.5, 640.0));
    assert!(std::fs::read_to_string(&path).unwrap().contains("Back forty"), "the file has it");
    let s = spec(&state);
    assert_eq!(s.site.as_ref().map(|c| (c.name.as_str(), c.origin)), Some(("Back forty", bowshock_model::SiteOrigin::User)));
    assert_eq!((s.location, s.site_altitude), (Some(bowshock_model::Location { latitude: 36.5, longitude: -101.25 }), 640.0), "saving moves nothing");
    let resolved = sites::resolve(sites::sites(), app.ctx().user_sites.sites(), s.location, s.site_altitude, s.site.as_ref());
    assert_eq!(resolved.chosen, sites::Chosen::User(0));

    // A name that is taken is refused and the prompt stays open.
    let _ = state.update(Message::SaveSiteOpen(bowshock_model::SiteCopy { name: String::new(), ..s.site.clone().unwrap() }), app.ctx_mut());
    let _ = state.update(Message::SaveSiteName("back FORTY".into()), app.ctx_mut());
    let _ = state.update(Message::SaveSiteCommit, app.ctx_mut());
    assert_eq!(app.ctx().user_sites.sites().len(), 1);

    // Rename and delete rewrite the file.
    let _ = state.update(Message::SiteRename(0), app.ctx_mut());
    let _ = state.update(Message::SiteRenameInput("Front forty".into()), app.ctx_mut());
    let _ = state.update(Message::SiteRenameCommit, app.ctx_mut());
    assert!(std::fs::read_to_string(&path).unwrap().contains("Front forty"));
    let _ = state.update(Message::SiteDelete(0), app.ctx_mut());
    assert!(app.ctx().user_sites.sites().is_empty());
    assert!(!std::fs::read_to_string(&path).unwrap().contains("forty"));
    // The flight did not move: its copy now belongs to the rocket alone.
    let s = spec(&state);
    let resolved = sites::resolve(sites::sites(), app.ctx().user_sites.sites(), s.location, s.site_altitude, s.site.as_ref());
    assert_eq!(resolved.chosen, sites::Chosen::InRocket);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_site_the_lists_lack_stays_in_the_rocket_and_can_be_saved_to_my_sites() {
    let path = sites_file("rocket");
    let mut app = App::with_example();
    app.ctx_mut().user_sites = bowshock_app_core::user_sites::UserSites::at(Some(path.clone()));
    let mut flights = app.ctx().doc.rocket().flights().to_vec();
    let copy = bowshock_model::SiteCopy {
        name: "Cousin's pasture".to_string(),
        latitude: 41.2,
        longitude: -96.1,
        altitude: 330.0,
        organiser: Some("The cousins".to_string()),
        waiver_ft: Some(2000.0),
        note: None,
        origin: bowshock_model::SiteOrigin::User,
    };
    flights[0].conditions.site = Some(copy.clone());
    flights[0].conditions.location = Some(bowshock_model::Location { latitude: 41.2, longitude: -96.1 });
    flights[0].conditions.site_altitude = 330.0;
    app.ctx_mut().doc.edit("Load site", |r| r.set_flights(flights));
    let mut state = state_for(&app);
    let [first, ..] = ids_of(&state);
    let s = state.flight(first).unwrap().spec.clone();
    assert_eq!(s.site, Some(copy.clone()));
    let resolved = sites::resolve(sites::sites(), app.ctx().user_sites.sites(), s.location, s.site_altitude, s.site.as_ref());
    assert_eq!(resolved.chosen, sites::Chosen::InRocket);

    let _ = state.update(Message::SaveSiteOpen(copy), app.ctx_mut());
    let saved = app.ctx().user_sites.sites();
    assert_eq!(saved.len(), 1, "saved under its own name without asking");
    assert_eq!((saved[0].organiser.as_deref(), saved[0].waiver_ft), (Some("The cousins"), Some(2000.0)));
    let s = state.flight(first).unwrap().spec.clone();
    let resolved = sites::resolve(sites::sites(), app.ctx().user_sites.sites(), s.location, s.site_altitude, s.site.as_ref());
    assert_eq!(resolved.chosen, sites::Chosen::User(0));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn editing_a_flight_at_my_site_offers_to_update_it_and_a_taken_name_replaces_it() {
    let path = sites_file("update");
    let mut app = App::with_example();
    app.ctx_mut().user_sites = bowshock_app_core::user_sites::UserSites::at(Some(path.clone()));
    let site = bowshock_app_core::user_sites::UserSite {
        name: "Back forty".to_string(),
        latitude: 36.5,
        longitude: -101.25,
        altitude: 640.0,
        organiser: Some("Club".to_string()),
        waiver_ft: None,
        note: None,
    };
    app.ctx_mut().user_sites.add(site.clone()).unwrap();
    let mut state = state_for(&app);
    let [nominal, ..] = ids_of(&state);
    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::empty());
    let spec = |state: &State| state.flight(nominal).unwrap().spec.clone();
    let _ = state.update(Message::PickSite(bowshock_simulate::simulate::SitePick::User(0)), app.ctx_mut());
    assert_eq!(spec(&state).site, Some(site.copy()));

    // Moving the altitude makes it custom, and remembers the site it left.
    let _ = state.update(Message::Edit(Edit::SiteAltitude(700.0)), app.ctx_mut());
    assert_eq!(spec(&state).site, None);
    let s = spec(&state);
    let place = bowshock_model::SiteCopy { name: "Back forty".to_string(), altitude: s.site_altitude, ..site.copy() };
    let place = bowshock_model::SiteCopy { latitude: s.location.unwrap().latitude, longitude: s.location.unwrap().longitude, ..place };
    app.ctx_mut().doc.seal();
    let _ = state.update(Message::SiteUpdate(place), app.ctx_mut());
    let saved = &app.ctx().user_sites.sites()[0];
    assert_eq!((saved.altitude, saved.organiser.as_deref()), (700.0, Some("Club")), "the place is replaced, the organiser kept");
    assert_eq!(app.ctx().user_sites.sites().len(), 1);
    let s = spec(&state);
    assert_eq!(s.site.as_ref().map(|c| (c.name.as_str(), c.altitude)), Some(("Back forty", 700.0)), "the flight is at the updated site");
    let resolved = sites::resolve(sites::sites(), app.ctx().user_sites.sites(), s.location, s.site_altitude, s.site.as_ref());
    assert_eq!(resolved.chosen, sites::Chosen::User(0));

    // A new place saved under the name of one of my sites replaces it.
    let _ = state.update(Message::Edit(Edit::Latitude(Some(40.0))), app.ctx_mut());
    let place = bowshock_model::SiteCopy { name: String::new(), latitude: 40.0, ..s.site.clone().unwrap() };
    let _ = state.update(Message::SaveSiteOpen(place), app.ctx_mut());
    let _ = state.update(Message::SaveSiteName("BACK forty".into()), app.ctx_mut());
    let _ = state.update(Message::SaveSiteCommit, app.ctx_mut());
    assert_eq!(app.ctx().user_sites.sites().len(), 1);
    assert_eq!(app.ctx().user_sites.sites()[0].latitude, 40.0);
    assert_eq!(spec(&state).site.as_ref().map(|c| c.latitude), Some(40.0));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// The band of a finished run lands on the run it was flown for, brackets the flight, and a study of a replaced run is dropped; the
/// example flies inside what the model has data for, so it carries no notices.
#[test]
fn a_finished_run_gets_its_uncertainty_band_and_the_example_stays_inside_the_envelope() {
    use bowshock_simulate::simulate::BandDone;
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.primary();
    fly(&mut state, app.ctx(), id);
    let run = state.flight(id).unwrap().run.as_ref().unwrap();
    assert!(run.notices.is_empty(), "{:?}", run.notices);
    assert!(run.band.is_none() && !run.band_running);
    let (ticket, apogee) = (run.ticket, run.result.summary.apogee);
    assert_eq!(ticket, state.flight(id).unwrap().ticket);

    // The study the app starts after the result lands: flown here the way the worker does.
    let (input, _) = bowshock_app_core::flight::prepare(app.ctx(), &state.flight(id).unwrap().spec).unwrap();
    let band = bowshock_app_core::uncertainty::band(&input, 30);
    let done = |ticket| Message::Band(BandDone { flight: id, ticket, band: Some(band.clone()) });
    let _ = state.update(done(ticket + 1), app.ctx_mut());
    assert!(state.flight(id).unwrap().run.as_ref().unwrap().band.is_none(), "a study of another launch is ignored");
    let _ = state.update(done(ticket), app.ctx_mut());
    let run = state.flight(id).unwrap().run.as_ref().unwrap();
    let got = run.band.as_ref().expect("stored");
    assert!(got.apogee.low < apogee && apogee < got.apogee.high, "{got:?} against {apogee}");
    assert_eq!(got.runs, 30);
    // Each canopy of the flight has the range of its own rate, around the nominal one.
    let rates = &run.result.summary.descent_rates;
    assert!(!rates.is_empty() && got.descent.len() == rates.len(), "{:?} against {rates:?}", got.descent);
    for ((name, i), (n, rate)) in got.descent.iter().zip(rates) {
        assert!(name == n && i.low < *rate && *rate < i.high, "{name}: {i:?} against {rate}");
    }

    // Edit the document: the result is stale, and so is the band (faint with the numbers; nothing recomputes it).
    app.ctx_mut().doc.edit("Rename", |r| r.name = "Other".into());
    assert!(state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &state.flight(id).unwrap().spec)));
}

/// A flight that goes faster than the model's data says so, as notices on the run and not as an error: the severity is untouched.
#[test]
fn a_supersonic_flight_carries_envelope_notices_and_stays_ok() {
    use bowshock_app_core::envelope::Kind;
    let app = App::with_example();
    let mut state = state_for(&app);
    let id = state.primary();
    let motor = app.ctx().physics.motors().find("M1650LC").expect("the catalogue has it").clone();
    let flight = state.flights.iter_mut().find(|f| f.id == id).unwrap();
    flight.spec.motor = MotorChoice::Motor(bowshock_sim::from_model::motor_ref(&motor));
    fly(&mut state, app.ctx(), id);
    let run = state.flight(id).unwrap().run.as_ref().unwrap();
    let kinds: Vec<Kind> = run.notices.iter().map(|n| n.kind).collect();
    assert!(run.result.summary.max_mach > 2.5, "mach {}", run.result.summary.max_mach);
    assert_eq!(kinds, [Kind::HighMach, Kind::PowerOnBase], "{:?}", run.notices);
    assert_ne!(run.severity(&app.ctx().effective_checks()), bowshock_ui::widgets::chip::Severity::Err);
}
