//! Tests of the motor chooser: the table (sort, search, filters, recent, discontinued), quick flights and their cache,
//! keyboard navigation, pinning, and size/adapter fit rules.

mod editing_and_online;

use bowshock_model::{InternalKind, NoseShape, PartId, PartKind};
use bowshock_motors::search::{self as motor_search, Kind, Order, Sort};
use iced::keyboard::{key::Named, Key, Modifiers};

use crate::app::{App, Ctx};
use bowshock_chrome::chrome::config_picker::{
    default_filter, detail, quick, Effect, Message, Outcome, Picker, SizeChoice, MAX_PINS, MAX_ROWS, QUICK_BATCH, QUICK_PENDING, ROW_H,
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

#[test]
fn the_chooser_refuses_a_rocket_without_a_mount() {
    let app = App::new();
    assert!(Picker::open(app.ctx()).is_err());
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
