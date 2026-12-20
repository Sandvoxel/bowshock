//! The replay, satellite imagery and terrain.

use std::sync::Arc;

use super::simulate_support::{fly, state_for};
use super::App;
use crate::app::Ctx;
use bowshock_model::PlotX;
use bowshock_simulate::simulate::replay::ReplayMsg;
use bowshock_simulate::simulate::{ejection, imagery, results, terrain, CentreView, Edit, LayoutEdit, Message, State};
use bowshock_ui::widgets::ground_track;
use bowshock_ui::widgets::ground_track::GroundMessage;
use bowshock_ui::widgets::plot::PlotMessage;
use iced::keyboard;

#[test]
fn the_replay_opens_at_its_own_time_and_steps_finely_and_by_event() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.flights[0].id;
    fly(&mut state, app.ctx(), id);
    // A seek on the plots does not carry into a 3D view that is not showing.
    let _ = state.update(Message::Seek(30.0), app.ctx_mut());
    let _ = state.update(Message::View(CentreView::ThreeD), app.ctx_mut());
    state.sync(app.ctx(), false);
    assert_eq!(state.replay.t, 0.0);
    // While it shows, a result number moves it.
    let _ = state.update(Message::Seek(5.0), app.ctx_mut());
    assert_eq!(state.replay.t, 5.0);
    // The keys: a fine step, a coarse one, the next and previous event, home.
    let key = |state: &State, ctx: &Ctx, named, shift| {
        let modifiers = if shift { keyboard::Modifiers::SHIFT } else { keyboard::Modifiers::empty() };
        state.on_key(&keyboard::Key::Named(named), modifiers, ctx)
    };
    use keyboard::key::Named;
    let step = key(&state, app.ctx(), Named::ArrowRight, false).expect("a step");
    let _ = state.update(step, app.ctx_mut());
    assert!((state.replay.t - 5.1).abs() < 1e-9);
    let back = key(&state, app.ctx(), Named::ArrowLeft, true).expect("a step back");
    let _ = state.update(back, app.ctx_mut());
    assert!((state.replay.t - 4.1).abs() < 1e-9);
    let apogee = state.flights[0].run.as_ref().unwrap().result.summary.time_to_apogee;
    let _ = state.update(Message::Replay(ReplayMsg::Event(true)), app.ctx_mut());
    // The next event after 4.1 s (the ejection charge, 8 s after burnout, then the apogee).
    let events: Vec<f64> = state.flights[0].run.as_ref().unwrap().result.trajectory.events.iter().map(|e| e.t).collect();
    assert!(
        events.iter().any(|t| (state.replay.t - t).abs() < 1e-6) && state.replay.t > 4.1 && state.replay.t <= apogee + 1e-6,
        "{} vs apogee {apogee}",
        state.replay.t
    );
    let _ = state.update(Message::Replay(ReplayMsg::Event(false)), app.ctx_mut());
    assert!(state.replay.t < apogee && state.replay.t > 0.0, "the burnout before it");
    let home = key(&state, app.ctx(), Named::Home, false).expect("home");
    let _ = state.update(home, app.ctx_mut());
    assert_eq!(state.replay.t, 0.0);
    // Away from the 3D view the keys are not the replay's.
    let _ = state.update(Message::View(CentreView::Plots), app.ctx_mut());
    assert!(key(&state, app.ctx(), Named::ArrowRight, false).is_none());
}

/// Satellite imagery follows the site and the setting: none without downloads or a cache, a location, or with the setting off; a tile lands under
/// the map with its credit and a fetch for an earlier site is dropped. No network.
#[test]
fn satellite_imagery_follows_the_site_and_the_setting() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let _ = state.update(Message::View(CentreView::Map), app.ctx_mut());
    let _ = state.refresh(app.ctx());
    assert!(!state.imagery.is_on(), "a test session has no imagery");
    // A session with a cache (as the windowed app has) but no location: still none.
    app.ctx_mut().env.imagery_cache = Some(std::env::temp_dir().join(format!("bowshock-imagery-state-{}", std::process::id())));
    let _ = state.update(Message::Edit(Edit::Latitude(None)), app.ctx_mut());
    state.sync(app.ctx(), false);
    let _ = state.refresh(app.ctx());
    assert!(!state.imagery.is_on() && state.imagery_note(None).is_none());
    // Cape Canaveral: the map asks for its tiles.
    let _ = state.update(Message::Edit(Edit::Latitude(Some(28.61))), app.ctx_mut());
    let _ = state.update(Message::Edit(Edit::Longitude(Some(-80.60))), app.ctx_mut());
    state.sync(app.ctx(), false);
    let _ = state.refresh(app.ctx());
    assert!(state.imagery.is_on());
    assert_eq!(state.imagery_note(None).as_deref(), Some("Loading satellite imagery…"));
    let (x, y) = imagery::tile_xy(28.61, -80.60, 15);
    let key = imagery::TileKey { z: 15, x: x as u32, y: y as u32 };
    let tile = imagery::Outcome::Tile(imagery::Source::Usgs, imagery::Pixels(vec![90; (imagery::TILE_PX * imagery::TILE_PX * 4) as usize]));
    let _ = state.update(Message::Imagery(state.imagery.serial() - 1, key, Some(tile.clone())), app.ctx_mut());
    assert!(state.imagery.map_tiles().is_empty(), "a tile fetched for an earlier site is dropped");
    let _ = state.update(Message::Imagery(state.imagery.serial(), key, Some(tile)), app.ctx_mut());
    assert_eq!(state.imagery.map_tiles().len(), 1);
    assert!(state.imagery_note(None).is_some_and(|n| n.starts_with("Imagery: USGS")));
    // The map reports what it shows; the 3D view drapes the same site.
    let region = ground_track::initial_region(&state.shown.ground, iced::Size::new(400.0, 300.0));
    let _ = state.update(Message::Ground(GroundMessage::Region(region)), app.ctx_mut());
    assert_eq!(state.imagery.map_region(), Some(region));
    let _ = state.update(Message::View(CentreView::ThreeD), app.ctx_mut());
    let _ = state.refresh(app.ctx());
    assert!(state.imagery.ground().is_some());
    // Switched off in Preferences: gone.
    app.ctx_mut().settings.satellite_imagery = false;
    let _ = state.refresh(app.ctx());
    assert!(!state.imagery.is_on() && state.imagery.map_tiles().is_empty() && state.imagery.ground().is_none());
}

/// A flight at a located site flies over its terrain once it arrives (flat ground before; its arrival makes a flat run stale) and lands on it;
/// `From terrain` takes the pad height as site altitude; the 3D replay uses the same ground; terrain off restores flat ground. No network.
#[test]
fn flights_land_on_the_sites_terrain_once_it_has_arrived() {
    use bowshock_sim::terrain::Terrain;
    let mut app = App::with_example();
    let mut state = state_for(&app);
    app.ctx_mut().env.imagery_cache = Some(std::env::temp_dir().join(format!("bowshock-terrain-state-{}", std::process::id())));
    let site = bowshock_model::Location { latitude: 39.75, longitude: -105.2 };
    let _ = state.update(Message::Edit(Edit::Latitude(Some(site.latitude))), app.ctx_mut());
    let _ = state.update(Message::Edit(Edit::Longitude(Some(site.longitude))), app.ctx_mut());
    state.sync(app.ctx(), false);
    let _ = state.refresh(app.ctx());
    let id = state.selected_id();
    let spec = state.flight(id).unwrap().spec.clone();
    assert!(matches!(state.terrain_for(app.ctx(), &spec), (None, true)), "waiting for the terrain: flat ground for now");
    fly(&mut state, app.ctx(), id);
    let flat_stamp = state.stamp(app.ctx(), &spec);
    assert!(!state.flight(id).unwrap().is_stale(flat_stamp));

    // The terrain arrives: a slope rising 0.2 m per metre to the east, on a pad 1888 m up.
    let slope = Arc::new(Terrain::sampled(1888.0, 20_000.0, |e, _| 0.2 * e));
    let _ = state.update(Message::TerrainBuilt(terrain::site_key(site), Some(slope.clone())), app.ctx_mut());
    assert!(state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &spec)), "a flat run goes stale when the terrain lands");
    assert!(state.replay_terrain().is_none(), "old flat run must not acquire the terrain");
    let (terrain, waiting) = state.terrain_for(app.ctx(), &spec);
    assert!(!waiting && terrain.as_ref().is_some_and(|t| t.id() == slope.id()));

    // Flown again it lands on the slope.
    let flat = state.flight(id).unwrap().run.as_ref().unwrap().result.summary.flight_time;
    fly(&mut state, app.ctx(), id);
    let result = &state.flight(id).unwrap().run.as_ref().unwrap().result;
    let last = result.trajectory.samples.last().unwrap();
    assert!((last.position[2] - 0.2 * last.position[0]).abs() < 0.01, "on the slope: {:?}", last.position);
    assert_ne!(result.summary.flight_time, flat);

    // `From terrain`: the site altitude becomes the pad's height above sea level.
    let _ = state.update(Message::SiteFromTerrain, app.ctx_mut());
    state.sync(app.ctx(), false);
    assert_eq!(state.flight(id).unwrap().spec.site_altitude, 1888.0);

    // The 3D replay lands its rig on the same ground.
    let _ = state.update(Message::View(CentreView::ThreeD), app.ctx_mut());
    state.sync(app.ctx(), false);
    assert_eq!(state.replay_terrain().map(|t| t.id()), Some(slope.id()));

    // Turning terrain off changes future flights, not the ground the replay was flown over.
    app.ctx_mut().settings.terrain = false;
    let spec = state.flight(id).unwrap().spec.clone();
    assert!(matches!(state.terrain_for(app.ctx(), &spec), (None, false)));
    assert_eq!(state.replay_terrain().map(|t| t.id()), Some(slope.id()));

    let second = state.flights[1].id;
    let _ = state.update(Message::Click(second), app.ctx_mut());
    let _ = state.update(Message::Edit(Edit::Latitude(Some(site.latitude))), app.ctx_mut());
    let _ = state.update(Message::Edit(Edit::Longitude(Some(site.longitude))), app.ctx_mut());
    fly(&mut state, app.ctx(), second);
    let _ = state.update(Message::Tick(second), app.ctx_mut());
    let _ = state.update(Message::Replay(ReplayMsg::Play(true)), app.ctx_mut());
    assert!(!state.animating(), "one replay must not combine a terrain flight with a flat-ground flight");
}

#[test]
fn stored_tracks_keep_their_site_and_mixed_sites_stay_pad_relative() {
    let mut app = App::with_example();
    app.ctx_mut().settings.terrain = false;
    app.ctx_mut().env.imagery_cache = Some(std::env::temp_dir().join(format!("bowshock-map-sites-{}", std::process::id())));
    let mut state = state_for(&app);
    let [first, second, ..] = super::simulate_support::ids_of(&state);
    let set_site = |state: &mut State, app: &mut App, latitude, longitude| {
        let _ = state.update(Message::Edit(Edit::Latitude(Some(latitude))), app.ctx_mut());
        let _ = state.update(Message::Edit(Edit::Longitude(Some(longitude))), app.ctx_mut());
    };
    set_site(&mut state, &mut app, 28.61, -80.60);
    fly(&mut state, app.ctx(), first);
    let _ = state.update(Message::View(CentreView::Map), app.ctx_mut());
    let _ = state.refresh(app.ctx());
    assert!(state.imagery.is_on());
    let serial = state.imagery.serial();

    set_site(&mut state, &mut app, 39.75, -105.2);
    let _ = state.refresh(app.ctx());
    assert_eq!(state.imagery.serial(), serial, "editing the site must not move the old track's map");

    let _ = state.update(Message::Click(second), app.ctx_mut());
    set_site(&mut state, &mut app, 28.61, -80.60);
    fly(&mut state, app.ctx(), second);
    let _ = state.update(Message::Tick(second), app.ctx_mut());
    let _ = state.refresh(app.ctx());
    assert_eq!(state.imagery.serial(), serial, "both runs flew from the same pad");

    set_site(&mut state, &mut app, 39.75, -105.2);
    fly(&mut state, app.ctx(), second);
    let _ = state.refresh(app.ctx());
    assert!(!state.imagery.is_on());
    assert_eq!(state.shown.ground.tracks.iter().filter(|t| t.dropped.is_none()).count(), 2);
    assert!(state.shown.ground.field_radius.is_none() && state.shown.ground.wind.is_none(), "no shared field or wind across different pads");
}

#[test]
fn changing_geometry_never_replays_an_old_track_on_the_new_rocket() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.primary();
    fly(&mut state, app.ctx(), id);
    let _ = state.update(Message::View(CentreView::ThreeD), app.ctx_mut());
    let _ = state.update(Message::Replay(ReplayMsg::Play(true)), app.ctx_mut());
    assert!(state.animating());

    let nose = app.ctx().doc.rocket().parts()[0].id;
    app.ctx_mut().doc.edit("Lengthen nose", |r| r.set_dim(nose, bowshock_model::Dim::Length, 0.3));
    state.sync(app.ctx(), false);
    assert!(!state.animating());
    let play = Message::Replay(ReplayMsg::Play(true));
    let _ = state.update(play, app.ctx_mut());
    assert!(!state.animating(), "stale flights cannot play with the new mesh");
    assert!(state.shown.group.is_some(), "the recorded plots remain available");
}

#[test]
fn clicking_a_table_phase_on_mach_moves_the_linked_time_and_plot_x() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.primary();
    fly(&mut state, app.ctx(), id);
    let _ = state.update(Message::Layout(LayoutEdit::X(PlotX::Mach)), app.ctx_mut());
    let _ = state.update(Message::View(CentreView::Table), app.ctx_mut());

    let seek = {
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1800.0, 1000.0), state.view(app.ctx()));
        ui.click("Coast").expect("the phase table has a coast row");
        ui.into_messages().find(|m| matches!(m, Message::Seek(_))).expect("the row seeks its phase")
    };
    let result = &state.flight(id).unwrap().run.as_ref().unwrap().result;
    let burnout = result.trajectory.events.iter().find(|e| e.kind == bowshock_sim::EventKind::Burnout).unwrap().t;
    let samples = &result.trajectory.samples;
    let i = samples.partition_point(|s| s.t <= burnout);
    let (before, after) = (&samples[i - 1], &samples[i]);
    let expected_mach = before.mach + (after.mach - before.mach) * (burnout - before.t) / (after.t - before.t);
    let _ = state.update(seek, app.ctx_mut());
    assert_eq!(state.replay.t, burnout);
    assert!((state.plot.hover_x().unwrap() - expected_mach).abs() < 1e-9);

    let _ = state.update(Message::View(CentreView::ThreeD), app.ctx_mut());
    let t = burnout + 0.15;
    let _ = state.update(Message::Replay(ReplayMsg::Seek(t)), app.ctx_mut());
    let _ = state.update(Message::Layout(LayoutEdit::X(PlotX::Time)), app.ctx_mut());
    assert_eq!(state.plot.hover_x(), Some(t));
    let _ = state.update(Message::Plot(PlotMessage::Hover(Some(0.2))), app.ctx_mut());
    assert_eq!(state.replay.t, t, "a plot hover never rewrites the playback clock");
}

/// The load on each joint that opens in a run is worked out once and kept, and the summary has two rows for each (the charge, and
/// what it asks of the pins).
#[test]
fn a_run_has_the_load_on_each_joint_that_opens_and_the_summary_shows_it() {
    let app = App::with_example();
    let mut state = state_for(&app);
    let id = state.flight_ids()[0];
    fly(&mut state, app.ctx(), id);
    let run = state.flight(id).unwrap().run.as_ref().unwrap();
    let loads = ejection::loads(run, app.ctx());
    assert!(!loads.is_empty(), "the example's chute opens a joint");
    assert!(loads.iter().all(|r| r.open_at > 0.0 && r.load.peak.is_finite() && r.load.peak >= 0.0));
    assert!(std::rc::Rc::ptr_eq(&loads, &ejection::loads(run, app.ctx())), "kept for as long as the run lives");
    assert_eq!(results::ejection_rows(run, app.ctx()).len(), 2 * loads.len());
}
