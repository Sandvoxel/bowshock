//! Tests of the motor chooser: the table (sort, search, filters, recent, discontinued), the quick flights and their cache, the
//! keyboard, pinning, the online offer and download, and the changes a configuration gets (add, edit in place, save as copy).

use bowshock_chrome::chrome::Message as Chrome;
use bowshock_model::{InternalKind, NoseShape, PartId, PartKind};
use bowshock_motors::search::{self as motor_search, Kind, Order, Sort};
use bowshock_motors::thrustcurve::{RemoteMotor, TcError};
use bowshock_sim::from_model;
use iced::keyboard::{key::Named, Key, Modifiers};

use crate::app::physics::MotorOrigin;
use crate::app::{App, Ctx, Message as AppMessage};
use bowshock_chrome::chrome::config_picker::{
    default_filter, detail, quick, DownloadTarget, Effect, Message, Outcome, Picker, Remote, SizeChoice, FEW_LOCAL, MAX_PINS, MAX_ROWS, QUICK_BATCH,
    QUICK_PENDING, ROW_H,
};

/// A rocket with a nose, a tube and a 38 mm motor mount.
fn with_mount(app: &mut App) -> PartId {
    let ctx = app.ctx_mut();
    ctx.doc.edit("Build", |r| {
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.9, diameter: 0.0762 }).unwrap();
        r.attach_internal(tube, 0.5, InternalKind::InnerTube { outer_diameter: 0.040, thickness: 0.001, length: 0.34, motor_mount: true, overhang: 0.0 })
            .unwrap()
    })
}

/// A chooser on a rocket with one 38 mm mount, and that mount.
fn chooser() -> (App, Picker, PartId) {
    let mut app = App::new();
    let mount = with_mount(&mut app);
    app.sync();
    let picker = Picker::open(app.ctx()).unwrap();
    (app, picker, mount)
}

/// A key press that no widget took.
fn press(picker: &mut Picker, ctx: &mut Ctx, key: Key) -> Outcome {
    picker.update(Message::Key(key, Modifiers::empty(), false), ctx)
}

fn named(key: Named) -> Key {
    Key::Named(key)
}

fn character(c: &str) -> Key {
    Key::Character(c.into())
}

#[test]
fn the_chooser_lists_fitting_motors_first_and_adds_a_configuration() {
    let (mut app, mut picker, mount) = chooser();
    let ctx = app.ctx_mut();
    let motors = ctx.physics.motors().motors.clone();
    assert!(!picker.listed.is_empty());
    // By default only motors that fit the 38 mm bore are listed, by impulse, and none that is out of production.
    assert!(picker.listed.iter().all(|&m| picker.problems[m].is_none() && motors[m].diameter <= 0.0385 && !motors[m].discontinued()));
    assert!(picker.listed.windows(2).all(|w| motors[w[0]].total_impulse() <= motors[w[1]].total_impulse()));
    // Nothing is picked and nothing can be added until a motor is.
    assert_eq!(picker.blocked(ctx), Some("Pick a motor"));
    assert_eq!(picker.update(Message::Add, ctx), Outcome::Stay);
    let first = picker.listed[0];
    picker.update(Message::Select(first), ctx);
    picker.update(Message::Name("  Light  ".into()), ctx);
    let before = ctx.doc.rocket().configurations().len();
    assert_eq!(picker.update(Message::Add, ctx), Outcome::Close);
    let rocket = ctx.doc.rocket();
    assert_eq!(rocket.configurations().len(), before + 1);
    let config = rocket.active_configuration();
    assert_eq!(config.name, "Light");
    let reference = config.slot(mount).unwrap().motor.as_ref().unwrap();
    // The configuration names the exact curve.
    assert_eq!((reference.designation.as_str(), reference.id.as_str()), (motors[first].designation.as_str(), motors[first].id.as_str()));
    // The motor chosen is remembered as recently used.
    assert_eq!(picker.recent, [motors[first].id.clone()]);
}

#[test]
fn a_header_click_sorts_by_it_and_a_second_click_reverses() {
    let (mut app, mut picker, _) = chooser();
    let ctx = app.ctx_mut();
    let motors = ctx.physics.motors().motors.clone();
    let thrust = |picker: &Picker| -> Vec<f64> { picker.listed.iter().map(|&m| motors[m].average_thrust()).collect() };
    picker.update(Message::SortBy(Sort::Thrust), ctx);
    assert_eq!(picker.order, Order { by: Sort::Thrust, descending: false });
    assert!(thrust(&picker).windows(2).all(|w| w[0] <= w[1]));
    picker.update(Message::SortBy(Sort::Thrust), ctx);
    assert!(picker.order.descending);
    assert!(thrust(&picker).windows(2).all(|w| w[0] >= w[1]));
    // Another column starts ascending again.
    picker.update(Message::SortBy(Sort::Burn), ctx);
    assert_eq!(picker.order, Order { by: Sort::Burn, descending: false });
    let burns: Vec<f64> = picker.listed.iter().map(|&m| motors[m].burn_time()).collect();
    assert!(burns.windows(2).all(|w| w[0] <= w[1]));
    picker.update(Message::SortBy(Sort::Name), ctx);
    picker.update(Message::SortBy(Sort::Name), ctx);
    let names: Vec<String> = picker.listed.iter().map(|&m| motors[m].designation.to_lowercase()).collect();
    assert!(names.first() > names.last());
}

#[test]
fn search_and_filters_narrow_the_table_and_the_class_strip_picks_a_range() {
    let (mut app, mut picker, _) = chooser();
    let ctx = app.ctx_mut();
    let motors = ctx.physics.motors().motors.clone();
    // A loosely typed designation of a motor of this bore is first; a 29 mm motor needs Any size.
    picker.update(Message::Search("at j350".into()), ctx);
    assert_eq!(motors[picker.listed[0]].designation, "J350W");
    picker.update(Message::Search("98mm".into()), ctx);
    assert!(picker.listed.is_empty());
    assert!(picker.elsewhere > 0, "the 98 mm motors are there for another size");
    picker.update(Message::Size(SizeChoice::Any), ctx);
    assert!(picker.problems[picker.listed[0]].is_some());
    picker.update(Message::Size(SizeChoice::Fits), ctx);
    picker.update(Message::Search(String::new()), ctx);
    // The classes are one range: a click, a second click, a third starts over, the same one again clears.
    picker.update(Message::Class('H'), ctx);
    assert_eq!(picker.filter.classes, ['H']);
    picker.update(Message::Class('J'), ctx);
    assert_eq!(picker.filter.classes, ['H', 'I', 'J']);
    assert!(picker.listed.iter().all(|&m| ('H'..='J').contains(&motor_search::class_of(&motors[m]))));
    // The strip knows which classes the mount has motors in.
    assert!(picker.present[(b'J' - b'A') as usize]);
    picker.update(Message::Class('K'), ctx);
    assert_eq!(picker.filter.classes, ['K']);
    picker.update(Message::Class('K'), ctx);
    assert!(picker.filter.classes.is_empty());
    // Filters combine with the text and the order.
    for message in [Message::Kind(Kind::Reload), Message::Adjustable(true), Message::Maker(Some("AeroTech".into())), Message::SortBy(Sort::Thrust)] {
        picker.update(message, ctx);
    }
    assert!(!picker.listed.is_empty());
    assert!(picker.listed.iter().all(|&m| motors[m].manufacturer == "AeroTech" && motors[m].delay_adjustable() && Kind::Reload.admits(&motors[m])));
    // Clearing the filters puts everything back (the order stays).
    picker.update(Message::ClearFilters, ctx);
    assert_eq!(picker.filter, default_filter());
}

#[test]
fn discontinued_motors_are_hidden_until_asked_for() {
    let (mut app, mut picker, _) = chooser();
    let ctx = app.ctx_mut();
    let motors = ctx.physics.motors().motors.clone();
    picker.update(Message::Size(SizeChoice::Any), ctx);
    assert!(picker.hidden > 0, "the catalogue holds out-of-production motors");
    assert!(picker.listed.iter().all(|&m| !motors[m].discontinued()));
    let listed = picker.listed.len();
    picker.update(Message::Discontinued(true), ctx);
    assert_eq!(picker.hidden, 0);
    assert_eq!(picker.listed.len(), listed + motors.iter().filter(|m| m.discontinued()).count());
}

#[test]
fn the_online_search_is_offered_only_for_a_text_that_finds_few_motors() {
    let (mut app, mut picker, _) = chooser();
    let ctx = app.ctx_mut();
    assert!(!picker.offers_online(), "nothing typed");
    picker.update(Message::Search("cesaroni".into()), ctx);
    assert!(picker.listed.len() >= FEW_LOCAL && !picker.offers_online(), "many motors here");
    picker.update(Message::Search("j350".into()), ctx);
    assert!(!picker.listed.is_empty() && picker.listed.len() < FEW_LOCAL && picker.offers_online());
    picker.update(Message::Search("zzq".into()), ctx);
    assert!(picker.listed.is_empty() && picker.offers_online());
    picker.update(Message::Search("z".into()), ctx);
    assert!(!picker.offers_online(), "one character is not a query");
    // Asking takes the text to the live search, once; the answer for an older text is dropped.
    picker.update(Message::Search("zzq".into()), ctx);
    picker.take_effects();
    picker.update(Message::SearchOnline, ctx);
    assert!(picker.busy());
    let effects = picker.take_effects();
    let [Effect::Search(generation, text), Effect::ScrollTo(_)] = effects.as_slice() else { panic!("expected search and scroll") };
    assert_eq!(text, "zzq");
    picker.update(Message::Results(0, Ok(vec![remote("a", "OLD")])), ctx);
    assert_eq!(picker.remote, Remote::Searching);
    picker.update(Message::Results(*generation, Ok(vec![remote("b", "ZZQ1")])), ctx);
    assert!(matches!(&picker.remote, Remote::Results(r) if r[0].designation == "ZZQ1"));
    assert!(picker.online_asked());
    // Typing on makes the results those of another text: the offer comes back.
    picker.update(Message::Search("zzqx".into()), ctx);
    assert!(!picker.online_asked() && picker.offers_online());
    // Offline: a clear state, and the local motors still list.
    picker.update(Message::Search("zzq".into()), ctx);
    let generation = search_generation(&mut picker, ctx);
    picker.update(Message::Results(generation, Err(TcError::Unreachable("dns error".into()))), ctx);
    assert_eq!(picker.remote, Remote::Failed("ThrustCurve unreachable".into()));
    picker.update(Message::Search(String::new()), ctx);
    assert!(!picker.listed.is_empty());
    // Clearing the text and searching for nothing asks nothing.
    picker.update(Message::SearchOnline, ctx);
    assert_eq!(picker.remote, Remote::Idle);
    // A text with many motors here (no offer row in the table) still goes online from the search button.
    picker.update(Message::Search("cesaroni".into()), ctx);
    assert!(!picker.offers_online());
    picker.update(Message::SearchOnline, ctx);
    assert!(picker.busy() && picker.remote_query == "cesaroni");
}

fn remote(id: &str, designation: &str) -> RemoteMotor {
    RemoteMotor {
        motor_id: id.into(),
        designation: designation.into(),
        manufacturer: "AeroTech".into(),
        diameter: 0.038,
        length: 0.25,
        total_impulse: 600.0,
        availability: "regular".into(),
        data_files: 1,
        ..Default::default()
    }
}

fn search_generation(picker: &mut Picker, ctx: &mut Ctx) -> u64 {
    picker.update(Message::SearchOnline, ctx);
    picker
        .take_effects()
        .into_iter()
        .find_map(|effect| match effect {
            Effect::Search(generation, _) => Some(generation),
            _ => None,
        })
        .expect("an online search was requested")
}

fn pick_online(picker: &mut Picker, ctx: &mut Ctx, row: usize, expected: &RemoteMotor) -> DownloadTarget {
    picker.update(Message::Pick(row), ctx);
    picker
        .take_effects()
        .into_iter()
        .find_map(|effect| match effect {
            Effect::Download(target, motor) if *motor == *expected => Some(target),
            _ => None,
        })
        .expect("the online result was requested")
}

#[test]
fn a_motor_that_lists_no_delays_is_picked_plugged() {
    let (mut app, mut picker, mount) = chooser();
    let ctx = app.ctx_mut();
    let db = ctx.physics.motors();
    let plugged = db.motors.iter().position(|m| m.delays.is_empty()).expect("the catalogue has plugged-only motors");
    let with_delays = db.motors.iter().position(|m| !m.delays.is_empty()).unwrap();
    picker.select(ctx, with_delays);
    assert!(picker.choices[&mount].delay.is_finite());
    picker.select(ctx, plugged);
    assert!(picker.choices[&mount].delay.is_infinite(), "no ejection charge: plugged, not a 0 s delay");
}

#[test]
fn picking_an_online_result_downloads_caches_and_selects_it() {
    let (mut app, mut picker, mount) = chooser();
    let ctx = app.ctx_mut();
    picker.update(Message::Search("I284W".into()), ctx);
    let generation = search_generation(&mut picker, ctx);
    let i284 = ctx.physics.motors().find("I284W").unwrap().clone();
    let at = ctx.physics.motors().position(&i284.id).unwrap();
    let known = RemoteMotor { motor_id: i284.thrustcurve_id().unwrap().into(), ..remote("", "I284W") };
    let new = remote("ffffffffffffffffffffffff", "I999Z");
    picker.update(Message::Results(generation, Ok(vec![known.clone(), new.clone()])), ctx);
    // A catalogue motor is fetched fresh; the download replaces the snapshot's copy in place and is selected.
    let target = pick_online(&mut picker, ctx, 0, &known);
    let before = ctx.physics.motors().len();
    picker.update(Message::Downloaded(target, Ok(Box::new(i284.clone()))), ctx);
    assert_eq!(ctx.physics.motors().len(), before);
    assert_eq!(ctx.physics.motor_origin(at), MotorOrigin::Downloaded);
    assert_eq!((picker.search.as_str(), picker.choices[&mount].motor), ("I284W", at));
    // Picked again, the cached copy is selected without a request.
    picker.update(Message::Pick(0), ctx);
    assert!(picker.take_effects().iter().all(|e| !matches!(e, Effect::Download(..))));
    assert_eq!(picker.choices[&mount].motor, at);
    // A motor the catalogue lacks is downloaded and added.
    let target = pick_online(&mut picker, ctx, 1, &new);
    assert!(picker.busy());
    let mut motor = i284.clone();
    motor.id = new.id();
    motor.designation = "I999Z".into();
    picker.update(Message::Downloaded(target, Ok(Box::new(motor))), ctx);
    assert_eq!(ctx.physics.motors().len(), before + 1);
    let index = ctx.physics.motors().position(&new.id()).unwrap();
    assert_eq!(ctx.physics.motor_origin(index), MotorOrigin::Downloaded);
    assert_eq!((picker.search.as_str(), picker.choices[&mount].motor), ("I999Z", index));
    assert!(picker.listed.contains(&index));
    // A failed download says why and leaves the selection alone.
    let failed = remote("fffffffffffffffffffffffe", "I998Z");
    let generation = search_generation(&mut picker, ctx);
    picker.update(Message::Results(generation, Ok(vec![failed.clone()])), ctx);
    let target = pick_online(&mut picker, ctx, 0, &failed);
    picker.update(Message::Downloaded(target, Err(TcError::Unreachable("timeout".into()))), ctx);
    assert_eq!(picker.download_error.as_deref(), Some("ThrustCurve unreachable"));
    assert_eq!(picker.choices[&mount].motor, index);
}

#[test]
fn the_keyboard_moves_the_highlight_uses_it_pins_and_types_into_the_search() {
    let (mut app, mut picker, mount) = chooser();
    let ctx = app.ctx_mut();
    let list = picker.listed.clone();
    assert!(list.len() > 10);
    // Nothing is highlighted: down takes the first row, up the last.
    press(&mut picker, ctx, named(Named::ArrowDown));
    assert_eq!(picker.choices[&mount].motor, list[0]);
    press(&mut picker, ctx, named(Named::ArrowDown));
    press(&mut picker, ctx, named(Named::ArrowDown));
    assert_eq!(picker.choices[&mount].motor, list[2]);
    press(&mut picker, ctx, named(Named::ArrowUp));
    assert_eq!(picker.choices[&mount].motor, list[1]);
    press(&mut picker, ctx, named(Named::PageDown));
    assert_eq!(picker.choices[&mount].motor, list[9]);
    // The ends stay put.
    press(&mut picker, ctx, named(Named::End));
    assert_eq!(picker.choices[&mount].motor, *list.last().unwrap().min(&list[list.len().min(MAX_ROWS) - 1]));
    press(&mut picker, ctx, named(Named::Home));
    press(&mut picker, ctx, named(Named::ArrowUp));
    assert_eq!(picker.choices[&mount].motor, list[0]);
    // Moving scrolls the table to keep the highlighted row in view.
    picker.take_effects();
    for _ in 0..20 {
        press(&mut picker, ctx, named(Named::ArrowDown));
    }
    assert!(picker.take_effects().iter().any(|e| matches!(e, Effect::ScrollTo(y) if *y > 0.0)));
    // P pins the highlighted motor, again unpins; a P the search field took is a letter.
    let chosen = picker.chosen_motor().unwrap();
    press(&mut picker, ctx, character("p"));
    assert_eq!(picker.pinned, [chosen]);
    picker.update(Message::Key(character("p"), Modifiers::empty(), true), ctx);
    assert_eq!(picker.pinned, [chosen]);
    press(&mut picker, ctx, character("P"));
    assert!(picker.pinned.is_empty());
    // Typing anywhere goes to the search and takes the keyboard there.
    picker.take_effects();
    press(&mut picker, ctx, character("j"));
    assert_eq!(picker.search, "j");
    assert!(picker.take_effects().iter().any(|e| matches!(e, Effect::FocusSearch)));
    // Enter uses a highlighted result, not a pick hidden by the query.
    picker.update(Message::Search(String::new()), ctx);
    press(&mut picker, ctx, named(Named::Home));
    let before = ctx.doc.rocket().configurations().len();
    assert_eq!(press(&mut picker, ctx, named(Named::Enter)), Outcome::Close);
    assert_eq!(ctx.doc.rocket().configurations().len(), before + 1);
    assert_eq!(ctx.doc.undo_label(), Some("Add configuration"));
    assert_eq!(picker.update(Message::Cancel, ctx), Outcome::Close);
}

#[test]
fn up_to_three_motors_are_pinned_to_compare_their_curves_and_numbers() {
    let (mut app, mut picker, _) = chooser();
    let ctx = app.ctx_mut();
    let list = picker.listed.clone();
    picker.update(Message::Select(list[0]), ctx);
    assert_eq!(picker.curve.0.panels[0].series.len(), 1, "one curve for the highlighted motor");
    for &m in &list[1..4] {
        picker.update(Message::Pin(m), ctx);
    }
    assert_eq!(picker.pinned, list[1..4]);
    // A fourth does not fit; unpinning makes room.
    picker.update(Message::Pin(list[4]), ctx);
    assert_eq!(picker.pinned.len(), MAX_PINS);
    // The highlighted motor and the pins are the columns, and each is a curve of the plot.
    assert_eq!(picker.shown(), [list[0], list[1], list[2], list[3]]);
    let names: Vec<&str> = picker.curve.0.panels[0].series.iter().map(|s| s.name.as_str()).collect();
    let motors = &ctx.physics.motors().motors;
    assert_eq!(names, [&motors[list[0]].designation, &motors[list[1]].designation, &motors[list[2]].designation, &motors[list[3]].designation]);
    // A pinned motor that is also the highlighted one is one column.
    picker.update(Message::Select(list[2]), ctx);
    assert_eq!(picker.shown(), [list[2], list[1], list[3]]);
    picker.update(Message::Pin(list[2]), ctx);
    assert_eq!(picker.shown(), [list[2], list[1], list[3]]);
    assert_eq!(picker.pinned, [list[1], list[3]]);
    // The detail's lines carry one cell per motor.
    let lines = detail::spec_lines(&picker, ctx, &picker.shown());
    assert!(lines.len() > 8 && lines.iter().all(|line| line.cells.len() == 3));
    assert!(lines.iter().any(|line| line.name == "Apogee"), "the quick flights join the table");
    assert!(detail::spec_lines(&picker, ctx, &[list[0]]).iter().all(|line| line.cells.len() == 1));
}

#[test]
fn quick_flights_are_asked_for_the_rows_on_screen_and_cached_by_revision_and_motor() {
    let mut app = App::with_example();
    let ctx = app.ctx_mut();
    let mut picker = Picker::open(ctx).unwrap();
    let mount = picker.mount().id;
    let motor_db = ctx.physics.motors().motors.clone();
    // On opening the table is scrolled to the picked motor: that motor and the rows around it are asked for, no more than can wait
    // at once, in batches for the worker threads.
    let asked: Vec<quick::Batch> = picker.take_effects().into_iter().filter_map(|e| if let Effect::Quick(b) = e { Some(*b) } else { None }).collect();
    let motors: Vec<&str> = asked.iter().flat_map(|b| b.jobs.iter().map(|j| j.key.motor.as_str())).collect();
    assert!(!motors.is_empty() && motors.len() <= QUICK_PENDING);
    let picked = picker.chosen_motor().unwrap();
    assert_eq!(motors[0], motor_db[picked].id, "the picked motor first");
    assert!(asked.iter().all(|b| b.jobs.len() <= QUICK_BATCH && b.mount == mount));
    assert!(picker.busy(), "the spinners turn while they fly");
    for batch in asked {
        picker.update(Message::Quick(quick::fly(batch)), ctx);
    }
    assert!(picker.quick_of(ctx, picked).is_some());
    // Scrolled to the top, the first rows are asked for.
    picker.update(Message::Scrolled(0.0, 480.0), ctx);
    let top: Vec<quick::Batch> = picker.take_effects().into_iter().filter_map(|e| if let Effect::Quick(b) = e { Some(*b) } else { None }).collect();
    let asked_now: Vec<&str> = top.iter().flat_map(|b| b.jobs.iter().map(|j| j.key.motor.as_str())).collect();
    assert!(picker.listed.iter().take(10).all(|&m| asked_now.contains(&motor_db[m].id.as_str()) || picker.quick_of(ctx, m).is_some()));
    for batch in top {
        picker.update(Message::Quick(quick::fly(batch)), ctx);
    }
    let first = picker.listed[0];
    let key = picker.quick_key(ctx, first).unwrap();
    assert_eq!((key.revision, key.mount, key.motor.as_str()), (ctx.doc.revision(), mount, motor_db[first].id.as_str()));
    let answer = picker.quick_of(ctx, first).expect("flown");
    let quick = answer.expect("a rocket with a motor flies");
    assert!(quick.apogee > 10.0 && quick.max_velocity > 10.0 && quick.optimum_delay > 0.0 && quick.stability.is_finite(), "{quick:?}");
    // Asking again for the same things asks for nothing: they are known.
    picker.update(Message::Scrolled(0.0, 480.0), ctx);
    assert!(picker.take_effects().iter().all(|e| !matches!(e, Effect::Quick(b) if b.jobs.iter().any(|j| j.key.motor == motor_db[first].id))));
    // Another motor has its own answer, another rocket (revision) none.
    let other = *picker.listed.last().unwrap();
    assert_ne!(picker.quick_key(ctx, first), picker.quick_key(ctx, other));
    assert_eq!(picker.quick_of(ctx, other), None);
    let active = ctx.doc.rocket().active_config_id();
    ctx.doc.edit("Rename", |r| r.rename_configuration(active, "Changed"));
    assert_eq!(picker.quick_of(ctx, first), None, "the rocket changed");
    picker.update(Message::Scrolled(0.0, 480.0), ctx);
    assert!(picker.take_effects().iter().any(|e| matches!(e, Effect::Quick(b) if b.jobs.iter().any(|j| j.key.motor == motor_db[first].id))));
    // What is on screen follows the scroll: far down the list the rows there are asked for (no more than a few dozen wait at once).
    picker.quick.abandon();
    picker.update(Message::Scrolled(120.0 * ROW_H, 480.0), ctx);
    let target = picker.listed[125];
    let far: Vec<quick::Batch> = picker.take_effects().into_iter().filter_map(|e| if let Effect::Quick(b) = e { Some(*b) } else { None }).collect();
    assert!(far.iter().any(|b| b.jobs.iter().any(|j| j.key.motor == motor_db[target].id)));
    assert!(far.iter().map(|b| b.jobs.len()).sum::<usize>() <= QUICK_PENDING);
    for batch in far {
        picker.update(Message::Quick(quick::fly(batch)), ctx);
    }
    // The cache outlives the chooser: reopened on the same rocket the answers are there.
    let known = picker.quick_of(ctx, target);
    assert!(known.is_some());
    let session = picker.into_session();
    let mut again = Picker::open(ctx).unwrap();
    again.resume(ctx, session);
    assert_eq!(again.quick_of(ctx, target), known);
}

#[test]
fn a_motor_that_does_not_fit_is_dimmed_with_its_reason_and_cannot_be_used() {
    let (mut app, mut picker, mount) = chooser();
    let ctx = app.ctx_mut();
    picker.update(Message::Size(SizeChoice::Any), ctx);
    picker.update(Message::Search("98mm".into()), ctx);
    let wide = picker.listed[0];
    assert_eq!(picker.problems[wide], Some("Too wide for mount"));
    assert_eq!(picker.quick_key(ctx, wide), None, "it is not flown");
    picker.update(Message::Select(wide), ctx);
    assert_eq!(picker.blocked(ctx), Some("Too wide for mount"));
    assert_eq!(picker.update(Message::UseMotor(wide), ctx), Outcome::Stay);
    assert_eq!(picker.update(Message::Confirm, ctx), Outcome::Stay);
    assert_eq!(picker.update(Message::Add, ctx), Outcome::Stay);
    picker.update(Message::Search("24mm".into()), ctx);
    let narrow = picker.listed[0];
    picker.update(Message::Select(narrow), ctx);
    assert_eq!(picker.blocked(ctx), Some("Too narrow for mount"));
    assert_eq!(picker.update(Message::Add, ctx), Outcome::Stay);
    assert!(ctx.doc.rocket().active_configuration().slot(mount).is_none_or(|s| s.motor.is_none()));
}

#[test]
fn the_motors_used_lately_come_first_while_nothing_is_typed() {
    let (mut app, mut picker, _) = chooser();
    let ctx = app.ctx_mut();
    let list = picker.listed.clone();
    assert_eq!(picker.n_recent, 0);
    let pick = list[list.len() / 2];
    picker.update(Message::Select(pick), ctx);
    picker.update(Message::Add, ctx);
    let session = picker.into_session();
    let mut again = Picker::open(ctx).unwrap();
    again.resume(ctx, session);
    // The configuration just added holds the motor, so the chooser opens around it; with the whole list shown it leads.
    again.update(Message::ClearFilters, ctx);
    assert_eq!(again.n_recent, 1);
    assert_eq!(again.listed[0], pick);
    assert_eq!(again.listed.iter().filter(|&&m| m == pick).count(), 1, "it is not listed twice");
    assert_eq!(again.listed.len(), list.len());
    // A search, or an order the user asked for, puts them in their place.
    again.update(Message::SortBy(Sort::Burn), ctx);
    assert_eq!(again.n_recent, 0);
    again.update(Message::SortBy(Sort::Impulse), ctx);
    again.update(Message::Search("j".into()), ctx);
    assert_eq!(again.n_recent, 0);
}

/// A configuration "Base" with motors `a` and `b` in a cluster of two mounts and a ballast, the active one being another
/// configuration; returns the base's id, the two mounts and three distinct fitting motors.
fn base_configuration(app: &mut App) -> (u64, PartId, PartId, [usize; 3]) {
    let first = with_mount(app);
    let tube = app.ctx().doc.rocket().motor_mounts()[0].parent;
    let second = app
        .ctx_mut()
        .doc
        .edit("Second mount", |r| {
            r.attach_internal(tube, 0.5, InternalKind::InnerTube { outer_diameter: 0.040, thickness: 0.001, length: 0.34, motor_mount: true, overhang: 0.0 })
        })
        .unwrap();
    app.sync();
    let ctx = app.ctx_mut();
    let picker = Picker::open(ctx).unwrap();
    let fits = picker.listed.clone();
    let [a, b, c] = [fits[0], fits[1], fits[2]];
    let motor = |i: usize| from_model::motor_ref(&ctx.physics.motors().motors[i]);
    let (ra, rb) = (motor(a), motor(b));
    let base = ctx.doc.edit("Base", |r| {
        let base = r.active_config_id();
        r.set_motor(base, first, Some(ra)).unwrap();
        r.set_motor_delay(base, first, 6.0).unwrap();
        r.set_motor(base, second, Some(rb)).unwrap();
        r.rename_configuration(base, "Base");
        r.set_ballast(base, Some(bowshock_model::Ballast { mass: 0.05, station: 0.5 })).unwrap();
        // Another configuration is the active one.
        let other = r.add_configuration("Other");
        r.select_configuration(other);
        base
    });
    app.sync();
    (base, first, second, [a, b, c])
}

#[test]
fn editing_swaps_a_motor_in_place_keeping_the_id_the_name_and_the_other_slots() {
    let mut app = App::new();
    let (base, first, second, [a, b, c]) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let others = ctx.doc.rocket().configurations().iter().filter(|x| x.id != base).cloned().collect::<Vec<_>>();
    let before = ctx.doc.rocket().configuration(base).unwrap().clone();
    let active = ctx.doc.rocket().active_config_id();
    let revision = ctx.doc.revision();
    let mut picker = Picker::edit(ctx, base).unwrap();
    assert_eq!(ctx.doc.rocket().active_config_id(), active);
    assert_eq!(ctx.doc.revision(), revision, "opening an inactive configuration does not make an undo step");
    assert_eq!((picker.choices[&first].motor, picker.choices[&second].motor, picker.choices[&first].delay), (a, b, 6.0));
    assert_eq!(picker.name, "Base");
    assert_eq!(picker.blocked(ctx), Some("Nothing changed"));
    picker.update(Message::Select(c), ctx);
    assert_eq!(picker.blocked(ctx), None);
    assert_eq!(picker.update(Message::Apply, ctx), Outcome::Close);
    assert_eq!(ctx.doc.undo_label(), Some("Edit configuration"));

    let rocket = ctx.doc.rocket();
    assert_eq!(rocket.active_config_id(), base);
    let after = rocket.configuration(base).unwrap();
    assert_eq!(after.id, base);
    assert_eq!(after.name, "Base");
    assert_eq!(after.slot(first).unwrap().motor.as_ref().unwrap().id, ctx.physics.motors().motors[c].id);
    assert_ne!(after.slot(first).unwrap().motor, before.slot(first).unwrap().motor);
    // Every other slot, the ballast and the other configurations are as they were.
    assert_eq!(after.slot(second), before.slot(second));
    assert_eq!(after.ballast, before.ballast);
    assert_eq!(rocket.configurations().len(), others.len() + 1);
    assert!(others.iter().all(|o| rocket.configuration(o.id) == Some(o)));
    // Undo puts the motor back.
    let _ = ctx.doc.undo();
    assert_eq!(ctx.doc.rocket().configuration(base), Some(&before));
    assert_eq!(ctx.doc.rocket().active_config_id(), active);
}

#[test]
fn editing_renames_without_touching_the_motor_or_its_delay() {
    let mut app = App::new();
    let (base, first, _, _) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let before = ctx.doc.rocket().configuration(base).unwrap().slot(first).unwrap().clone();
    let mut picker = Picker::edit(ctx, base).unwrap();
    picker.update(Message::Name("  Windy  ".into()), ctx);
    picker.update(Message::Apply, ctx);
    let slot = ctx.doc.rocket().configuration(base).unwrap().slot(first).unwrap().clone();
    assert_eq!(ctx.doc.rocket().configuration(base).unwrap().name, "Windy");
    assert_eq!(slot, before, "the picker has no delay or plug control: the Inspector owns them");

    // An empty name goes back to being named after the motors.
    let mut picker = Picker::edit(ctx, base).unwrap();
    picker.update(Message::Name(String::new()), ctx);
    picker.update(Message::Apply, ctx);
    assert!(ctx.doc.rocket().configuration(base).unwrap().name.is_empty());
}

#[test]
fn save_as_copy_applies_the_edit_to_a_duplicate_and_leaves_the_original() {
    let mut app = App::new();
    let (base, first, second, [_, _, c]) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let original = ctx.doc.rocket().configuration(base).unwrap().clone();
    let count = ctx.doc.rocket().configurations().len();
    let active = ctx.doc.rocket().active_config_id();
    let mut picker = Picker::edit(ctx, base).unwrap();
    picker.update(Message::Select(c), ctx);
    picker.update(Message::BallastMass(0.09), ctx);
    picker.update(Message::BallastStation(0.3), ctx);
    assert_eq!(picker.update(Message::SaveCopy, ctx), Outcome::Close);
    let rocket = ctx.doc.rocket();
    assert_eq!(rocket.configurations().len(), count + 1);
    assert_eq!(rocket.configuration(base), Some(&original));
    let copy = rocket.active_configuration();
    assert_ne!(copy.id, base);
    assert_eq!(copy.name, "Base copy");
    assert_eq!(copy.slot(first).unwrap().motor.as_ref().unwrap().id, ctx.physics.motors().motors[c].id);
    assert_eq!(copy.slot(second), original.slot(second));
    assert_eq!(copy.ballast, Some(bowshock_model::Ballast { mass: 0.09, station: 0.3 }));
    // One undo removes the copy.
    let _ = ctx.doc.undo();
    assert_eq!(ctx.doc.rocket().configurations().len(), count);
    assert_eq!(ctx.doc.rocket().active_config_id(), active);
}

#[test]
fn a_staged_rocket_can_set_each_stages_mount() {
    let mut app = App::new();
    let rocket = bowshock_model::Rocket::from_bytes(include_bytes!("../../../assets/examples/two_stage.bowshock")).unwrap();
    app.ctx_mut().doc.replace(rocket, None);
    app.sync();
    let ctx = app.ctx_mut();
    let stages = ctx.physics.stages();
    assert_eq!(stages.len(), 2);
    let mut picker = Picker::open(ctx).unwrap();
    let lower = picker.mount();
    assert!(stages[0].mounts.contains(&lower.id));
    let upper_id = stages[1].mounts[0];
    let one = *picker.listed.last().unwrap();
    picker.update(Message::Select(one), ctx);
    picker.update(Message::Mount(upper_id), ctx);
    let upper = picker.mount();
    assert_ne!(upper.id, lower.id);
    assert!(picker.listed.iter().all(|&m| picker.problems[m].is_none()));
    let two = picker.listed[picker.listed.len() / 2];
    picker.update(Message::Select(two), ctx);
    assert_eq!((picker.choices[&lower.id].motor, picker.choices[&upper.id].motor), (one, two));
    // What the other stage holds is part of what a quick flight is for.
    let key = picker.quick_key(ctx, two).unwrap();
    let alone = quick::digest(std::iter::empty());
    assert_ne!(key.others, alone);
    // Using them sets both mounts of one new configuration.
    let before = ctx.doc.rocket().configurations().len();
    assert_eq!(picker.update(Message::Add, ctx), Outcome::Close);
    let rocket = ctx.doc.rocket();
    assert_eq!(rocket.configurations().len(), before + 1);
    let config = rocket.active_configuration();
    let db = &ctx.physics.motors().motors;
    assert_eq!(config.slot(lower.id).unwrap().motor.as_ref().unwrap().id, db[one].id);
    assert_eq!(config.slot(upper.id).unwrap().motor.as_ref().unwrap().id, db[two].id);
}

#[test]
fn the_chooser_refuses_a_rocket_without_a_mount() {
    let app = App::new();
    assert!(Picker::open(app.ctx()).is_err());
}

#[test]
fn ballast_and_name_apply_as_one_edit_and_undo_together() {
    let mut app = App::new();
    let (base, _, _, _) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let before = ctx.doc.rocket().configuration(base).unwrap().clone();
    let active = ctx.doc.rocket().active_config_id();
    let revision = ctx.doc.revision();
    let mut picker = Picker::edit(ctx, base).unwrap();
    picker.update(Message::BallastMass(0.0), ctx);
    assert_eq!(ctx.doc.rocket().configuration(base), Some(&before));
    picker.update(Message::BallastMass(0.05), ctx);
    let initial = picker.quick_key(ctx, picker.chosen_motor().unwrap()).expect("fitting motor");
    picker.update(Message::BallastStation(0.3), ctx);
    assert_ne!(picker.quick_key(ctx, picker.chosen_motor().unwrap()), Some(initial), "moving draft ballast invalidates quick-flight answers");
    picker.update(Message::Name("Wind setup".into()), ctx);
    assert_eq!(ctx.doc.revision(), revision);
    assert_eq!(picker.update(Message::Apply, ctx), Outcome::Close);
    let applied = ctx.doc.rocket().configuration(base).unwrap();
    assert_eq!(applied.name, "Wind setup");
    assert_eq!(applied.ballast, Some(bowshock_model::Ballast { mass: 0.05, station: 0.3 }));
    let _ = ctx.doc.undo();
    assert_eq!(ctx.doc.rocket().configuration(base), Some(&before));
    assert_eq!(ctx.doc.rocket().active_config_id(), active);
}

/// What the chooser shows of a motor is what the flight flies: the J570W's data file holds 1033.8 N·s and the motor is certified (and flown) at 973.1.
#[test]
fn the_chooser_shows_a_motor_as_it_flies_and_names_the_files_own_impulse() {
    let (mut app, mut picker, _mount) = chooser();
    let ctx = app.ctx_mut();
    let motors = ctx.physics.motors().motors.clone();
    let j570 = motors.iter().position(|m| m.designation == "J570W").unwrap();
    let j530 = motors.iter().position(|m| m.designation == "1115J530-15A").unwrap();
    let cell = |lines: &[detail::Spec], name: &str| lines.iter().find(|l| l.name == name).map(|l| l.cells.clone());
    let one = detail::spec_lines(&picker, ctx, &[j570]);
    assert_eq!(cell(&one, "Total impulse").unwrap(), ["J · 973 N·s"]);
    assert_eq!(cell(&one, "Curve file").unwrap(), ["1034 N·s, flown at the certified 973"]);
    // the J530 file is within a newton-second of its listing: nothing to say
    assert!(cell(&detail::spec_lines(&picker, ctx, &[j530]), "Curve file").is_none());
    // side by side the file's own impulse is a row of its own, empty for a motor whose file reads the same
    let two = detail::spec_lines(&picker, ctx, &[j570, j530]);
    assert_eq!(cell(&two, "Total impulse").unwrap()[0], "973");
    assert_eq!(cell(&two, "Curve file").unwrap(), ["1034", "—"]);
    // the plot is the curve as flown (`from_model::thrust_curve` hands the same points to the flight)
    picker.update(Message::Select(j570), ctx);
    let peak = picker.curve.0.panels[0].series[0].points.iter().map(|p| p.1).fold(0.0, f64::max);
    assert!((peak - motors[j570].max_thrust()).abs() < 1e-6 && (peak - 0.9413 * 1149.795).abs() < 0.1, "{peak}");
}

/// In a 38 mm mount: Fits lists 38 mm motors only, + Adapter adds the 29 mm ones an AeroPack 29→38 adapter holds (never 24 mm),
/// and Any lists every size.
#[test]
fn fits_means_the_bore_and_adapter_adds_one_size_down() {
    let (mut app, mut picker, _) = chooser();
    let ctx = app.ctx_mut();
    let motors = ctx.physics.motors().motors.clone();
    // The size class: catalogue diameters run a little under the nominal (28.7 mm for a 29 mm motor).
    let mm = |m: usize| [24, 29, 38, 54, 75, 98].into_iter().find(|&s| (motors[m].diameter * 1000.0 - f64::from(s)).abs() <= 1.5).unwrap_or(0);
    picker.update(Message::Discontinued(true), ctx);
    assert!(!picker.listed.is_empty());
    assert!(picker.listed.iter().all(|&m| mm(m) == 38), "Fits: only 38 mm");
    picker.update(Message::Size(SizeChoice::Adapter), ctx);
    let sizes: std::collections::BTreeSet<u32> = picker.listed.iter().map(|&m| mm(m)).collect();
    assert_eq!(sizes.into_iter().collect::<Vec<_>>(), [29, 38]);
    let small = picker.listed.iter().copied().find(|&m| mm(m) == 29).unwrap();
    assert_eq!(picker.adapters[small], Some((29, 38)));
    assert!(picker.problems[small].is_none(), "flown and usable");
    picker.update(Message::Size(SizeChoice::Any), ctx);
    let tiny = picker.listed.iter().copied().find(|&m| mm(m) == 24).expect("24 mm motors under Any");
    assert_eq!(picker.problems[tiny], Some("Too narrow for mount"));
    picker.update(Message::Select(small), ctx);
    picker.update(Message::Size(SizeChoice::Fits), ctx);
    assert!(!picker.listed.contains(&small), "Fits only filters the catalogue, it does not make an adapter unusable");
    assert_eq!(picker.update(Message::Add, ctx), Outcome::Close);
}

#[test]
fn cancel_discards_the_name_motor_and_ballast_draft_after_switching_mounts() {
    let mut app = App::new();
    let (base, first, second, [_, _, next]) = base_configuration(&mut app);
    let before = app.ctx().doc.rocket().clone();
    let revision = app.ctx().doc.revision();
    let _ = app.update(AppMessage::Chrome(Chrome::EditConfig(base)));
    assert!(app.chrome.picker_open());
    for message in [Message::Mount(second), Message::Select(next), Message::Mount(first), Message::Name("Draft".into()), Message::BallastMass(0.0)] {
        let _ = app.update(AppMessage::Chrome(Chrome::Picker(message)));
    }
    let _ = app.update(AppMessage::Cancel);
    assert!(!app.chrome.picker_open());
    assert_eq!(app.ctx().doc.rocket(), &before);
    assert_eq!(app.ctx().doc.revision(), revision);
}

#[test]
fn configuration_deletion_requires_the_menu_command_and_explains_the_last_row() {
    use iced::mouse;

    let mut app = App::new();
    let (base, _, _, _) = base_configuration(&mut app);
    let before = app.ctx().doc.rocket().clone();
    let _ = app.update(AppMessage::Chrome(Chrome::ToggleConfigMenu));
    let messages: Vec<_> = {
        let mut ui = iced_test::simulator(app.chrome.overlay(app.ctx()).unwrap());
        let point = ui.find("Base").unwrap().visible_bounds().unwrap().center();
        ui.point_at(point);
        let _ = ui.simulate([iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right))]);
        ui.into_messages().collect()
    };
    for message in messages {
        let _ = app.update(AppMessage::Chrome(message));
    }
    assert_eq!(app.ctx().doc.rocket(), &before, "right-clicking must not delete or switch configurations");
    let messages: Vec<_> = {
        let mut ui = iced_test::simulator(app.chrome.overlay(app.ctx()).unwrap());
        ui.click("Delete").expect("the actions menu offers Delete");
        ui.into_messages().collect()
    };
    for message in messages {
        let _ = app.update(AppMessage::Chrome(message));
    }
    assert!(app.ctx().doc.rocket().configuration(base).is_none());
    let messages: Vec<_> = {
        let mut ui = iced_test::simulator(app.chrome.overlay(app.ctx()).unwrap());
        ui.click("Actions ▾").expect("the remaining row still has its actions");
        ui.into_messages().collect()
    };
    for message in messages {
        let _ = app.update(AppMessage::Chrome(message));
    }
    let mut ui = iced_test::simulator(app.chrome.overlay(app.ctx()).unwrap());
    assert!(ui.find("Keep at least one configuration").is_ok());
    ui.click("Delete").expect("Delete is visible but disabled");
    assert!(!ui.into_messages().any(|m| matches!(m, Chrome::DeleteConfig(_))));
}

#[test]
fn inspector_motor_chooser_targets_the_second_mount_of_the_same_stage() {
    use bowshock_build::build::inspector::Message as Inspector;
    use iced_test::futures::futures::{FutureExt, StreamExt};
    use iced_test::runtime::Action;

    let mut app = App::new();
    let (base, first, second, [_, _, next]) = base_configuration(&mut app);
    let _ = app.update(AppMessage::Chrome(Chrome::SelectConfig(base)));
    app.ctx_mut().select_parts(&[first]);
    let original = app.ctx().doc.rocket().configuration(base).unwrap().clone();
    let next_id = app.ctx().physics.motors().motors[next].id.clone();
    let task = app.update(AppMessage::Inspector(Inspector::OpenChooser(second)));
    let mut stream = iced_test::runtime::task::into_stream(task).unwrap();
    let Some(Some(Action::Output(message))) = stream.next().now_or_never() else { panic!("expected the chooser request") };
    let _ = app.update(message);
    assert!(app.chrome.picker_open());
    let _ = app.update(AppMessage::Chrome(Chrome::Picker(Message::Select(next))));
    let _ = app.update(AppMessage::Chrome(Chrome::Picker(Message::Apply)));
    let applied = app.ctx().doc.rocket().configuration(base).unwrap();
    assert_eq!(applied.slot(first), original.slot(first));
    assert_eq!(applied.slot(second).unwrap().motor.as_ref().unwrap().id, next_id);
}

#[test]
fn a_pod_mount_can_be_selected_and_fitted_without_changing_the_core() {
    let mut app = App::new();
    let (base, first, _, [_, _, next]) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let tube = ctx.doc.rocket().motor_mounts()[0].parent;
    let pod_mount = ctx.doc.edit("Mount in pod", |r| {
        use bowshock_model::{PodBody, RadialKind};
        let pod = r.attach_radial(tube, 0.3, 0.0, 2, RadialKind::Pod { gap: 0.0, body: PodBody::standard(0.1, 1.0) }).unwrap();
        let pod_tube = r.radial(pod).unwrap().kind.pod_body().unwrap().parts()[1].id;
        r.attach_internal(pod_tube, 0.1, InternalKind::InnerTube { outer_diameter: 0.040, thickness: 0.001, length: 0.34, motor_mount: true, overhang: 0.0 })
            .unwrap()
    });
    let original = ctx.doc.rocket().configuration(base).unwrap().clone();
    let mut picker = Picker::edit(ctx, base).unwrap();
    picker.update(Message::Mount(pod_mount), ctx);
    assert!(picker.mount().pod.is_some());
    picker.update(Message::Select(next), ctx);
    assert_eq!(picker.update(Message::Apply, ctx), Outcome::Close);
    let applied = ctx.doc.rocket().configuration(base).unwrap();
    assert_eq!(applied.slot(first), original.slot(first));
    assert_eq!(applied.slot(pod_mount).unwrap().motor.as_ref().unwrap().id, ctx.physics.motors().motors[next].id);
}

#[test]
fn search_enter_does_not_apply_a_hidden_inherited_pick() {
    let mut app = App::new();
    let (base, _, _, _) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let before = ctx.doc.rocket().clone();
    let mut picker = Picker::edit(ctx, base).unwrap();
    picker.update(Message::Name("Draft name".into()), ctx);
    picker.update(Message::Search("no-such-test-motor-42".into()), ctx);
    assert!(picker.listed.is_empty());
    assert!(picker.chosen_motor().is_some());
    assert_eq!(picker.update(Message::Confirm, ctx), Outcome::Stay);
    assert_eq!(press(&mut picker, ctx, named(Named::Enter)), Outcome::Stay);
    assert_eq!(picker.blocked(ctx), Some("Pick a search result or clear the search"));
    assert_eq!(picker.update(Message::Apply, ctx), Outcome::Stay);
    assert_eq!(picker.update(Message::SaveCopy, ctx), Outcome::Stay);
    assert_eq!(ctx.doc.rocket(), &before);
}

#[test]
fn a_download_after_switching_mounts_is_cached_without_changing_either_pick() {
    let mut app = App::new();
    let (base, first, second, [a, b, _]) = base_configuration(&mut app);
    let ctx = app.ctx_mut();
    let mut picker = Picker::edit(ctx, base).unwrap();
    let online = remote("fffffffffffffffffffffffd", "I997Z");
    picker.update(Message::Search(online.designation.clone()), ctx);
    let generation = search_generation(&mut picker, ctx);
    picker.update(Message::Results(generation, Ok(vec![online.clone()])), ctx);
    let target = pick_online(&mut picker, ctx, 0, &online);

    picker.update(Message::Mount(second), ctx);
    picker.update(Message::Search("My other query".into()), ctx);
    let mut motor = ctx.physics.motors().motors[a].clone();
    motor.id = online.id();
    motor.designation.clone_from(&online.designation);
    picker.update(Message::Downloaded(target, Ok(Box::new(motor))), ctx);
    let index = ctx.physics.motors().position(&online.id()).expect("stale completion can still cache the file");
    assert_eq!(ctx.physics.motor_origin(index), MotorOrigin::Downloaded);
    assert_eq!(picker.search, "My other query");
    assert_eq!((picker.choices[&first].motor, picker.choices[&second].motor), (a, b));
    assert_eq!(picker.chosen_motor(), Some(b));
}

#[test]
fn reopening_the_same_mount_cannot_use_the_old_pickers_download() {
    let (mut app, mut first, mount) = chooser();
    let ctx = app.ctx_mut();
    let online = remote("fffffffffffffffffffffffc", "I996Z");
    let request = |picker: &mut Picker, ctx: &mut Ctx| {
        picker.update(Message::Search("I996".into()), ctx);
        let generation = search_generation(picker, ctx);
        picker.update(Message::Results(generation, Ok(vec![online.clone()])), ctx);
        pick_online(picker, ctx, 0, &online)
    };
    let old_target = request(&mut first, ctx);
    first.update(Message::Cancel, ctx);
    let mut reopened = Picker::open(ctx).unwrap();
    let new_target = request(&mut reopened, ctx);
    let mut motor = ctx.physics.motors().find("I284W").unwrap().clone();
    motor.id = online.id();
    motor.designation.clone_from(&online.designation);
    reopened.update(Message::Downloaded(old_target, Ok(Box::new(motor.clone()))), ctx);
    assert_eq!(reopened.search, "I996");
    assert!(!reopened.choices.contains_key(&mount));
    reopened.update(Message::Downloaded(new_target, Ok(Box::new(motor))), ctx);
    assert_eq!(reopened.search, "I996Z");
    assert_eq!(Some(reopened.choices[&mount].motor), ctx.physics.motors().position(&online.id()));
}
