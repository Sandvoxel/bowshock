//! Ghost parking: a part released clear of the rocket is set aside beside it, carried back by its ghost, put at the end or deleted.

use super::*;
use bowshock_model::{Bulkhead, InternalKind, ParkedId, Rocket};
use parts_bin::items::{self, BAY_BAND};

/// A nose, a tube and a fin can (a tube with three fins, a motor mount and a bulkhead); the fin can's id.
fn rig() -> (App, PartId, PartId) {
    let mut app = App::new();
    let ctx = &mut BuildCtx::new(&mut app.ctx, &mut app.drag);
    drag::place(ctx, 0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 });
    drag::place(ctx, 1, PartKind::BodyTube { length: 0.5, diameter: 0.1 });
    drag::place(ctx, 2, PartKind::BodyTube { length: 0.3, diameter: 0.1 });
    app.after_update();
    let [tube, can] = [1, 2].map(|i| app.ctx.doc.rocket().parts()[i].id);
    finned(&mut app, can, 0.1);
    app.ctx.doc.edit("Inside", |r| {
        r.attach_internal(can, 0.1, InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.002, length: 0.2, motor_mount: true, overhang: 0.0 }).unwrap();
        r.attach_internal(can, 0.0, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
    });
    app.after_update();
    (app, tube, can)
}

fn lengths(app: &App) -> Vec<f64> {
    app.ctx.doc.rocket().parts().iter().map(|p| p.kind.length()).collect()
}

/// Presses the avionics bay tile, moves it into the viewport and drops it on node `node`.
fn drop_bay(app: &mut App, node: usize) {
    let row = items::row_named(items::BAY_NAME);
    let _ = app.update(Message::Cursor(Point::new(100.0, 700.0)));
    let _ = app.update(Message::PartsBin(parts_bin::Message::RowPress(row)));
    let _ = app.update(Message::Cursor(Point::new(400.0, 300.0)));
    vp(app, Vp::SnapNode(Some(node)));
    vp(app, Vp::DropAxial);
}

#[test]
fn a_fin_can_dragged_off_the_rocket_parks_as_a_ghost_and_one_undo_puts_it_back() {
    let (mut app, _, can) = rig();
    let before = app.ctx.doc.rocket().clone();
    let station = before.part_station(can).unwrap();
    vp(&mut app, Vp::Grab(Pick::Axial(can)));
    assert_eq!(app.drag.landing(), Some(drag::Landing::Parked), "held clear of the rocket, releasing parks it");
    vp(&mut app, Vp::DropAxial);
    let r = app.ctx.doc.rocket();
    assert_eq!((r.parts().len(), r.radials().len(), r.internals().len()), (2, 0, 0), "the rocket is shorter, with nothing of the can left");
    assert_eq!(r.parked().len(), 1);
    let ghost = &r.parked()[0];
    assert_eq!((ghost.part_count(), ghost.station), (4, station));
    assert!(app.ctx.notice.as_ref().is_some_and(|(text, _)| text.starts_with("Parked ")), "{:?}", app.ctx.notice);
    assert!(app.ctx.doc.undo_label().is_some_and(|l| l.starts_with("Park ")));
    // Nothing of it counts: the rocket weighs what a rocket of the two tubes weighs.
    let mut bare = Rocket::default();
    bare.insert(0, r.parts()[0].kind.clone()).unwrap();
    bare.insert(1, r.parts()[1].kind.clone()).unwrap();
    assert_eq!(r.dry_mass().mass, bare.dry_mass().mass);
    // The ghost is in the 3D mesh beside the rocket, outside its bounds.
    let boxes = &app.viewport.mesh().parked;
    assert_eq!(boxes.len(), 1);
    assert!(boxes[0].max.y < 0.0 && boxes[0].min.z <= station as f32 + 1e-3, "{boxes:?}");
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before, "one undo step");
    let _ = app.update(Message::Redo);
    assert_eq!(app.ctx.doc.rocket().parked().len(), 1);
}

#[test]
fn a_part_released_over_the_bin_is_deleted_not_parked() {
    let (mut app, _, can) = rig();
    vp(&mut app, Vp::Grab(Pick::Axial(can)));
    let _ = app.update(Message::PartsBin(parts_bin::Message::Hover(true)));
    let _ = app.update(Message::Released);
    assert_eq!((app.ctx.doc.rocket().parts().len(), app.ctx.doc.rocket().parked().len()), (2, 0));
}

#[test]
fn the_parked_fin_can_comes_back_behind_a_bay_dropped_at_the_end_of_the_tube_one_undo_step_each() {
    let (mut app, _, can) = rig();
    let fin_can = bowshock_model::Part::clone(&app.ctx.doc.rocket().parts()[2]);
    vp(&mut app, Vp::Grab(Pick::Axial(can)));
    vp(&mut app, Vp::DropAxial);
    let id = app.ctx.doc.rocket().parked()[0].id;
    let parked = app.ctx.doc.rocket().clone();

    // The bay at the end of the tube.
    drop_bay(&mut app, 2);
    assert_eq!(lengths(&app), [0.2, 0.5, BAY_BAND]);
    let with_bay = app.ctx.doc.rocket().clone();
    assert_eq!(with_bay.parked().len(), 1, "dropping the bay leaves the ghost alone");

    // The ghost is pressed and dragged: it is in hand, its ghost off the rocket's side meanwhile; dropped behind the bay it lands whole.
    vp(&mut app, Vp::GrabParked(id));
    assert!(app.drag.instance.as_ref().is_some_and(|c| c.loose && c.moving.is_none()) && app.drag.in_hand());
    assert!(app.ctx.doc.rocket().parked().is_empty(), "carried, not beside the rocket");
    vp(&mut app, Vp::SnapNode(Some(3)));
    vp(&mut app, Vp::DropAxial);
    let r = app.ctx.doc.rocket();
    assert_eq!(lengths(&app), [0.2, 0.5, BAY_BAND, fin_can.kind.length()], "nose, tube, bay, fin can");
    let last = r.parts()[3].id;
    assert_eq!((r.radials().len(), r.internals().iter().filter(|i| i.parent == last).count()), (1, 2), "its fins, mount and bulkhead");
    assert!(r.radials().iter().all(|f| f.parent == last && f.count == 3));
    assert!(r.internals().iter().any(|i| i.parent == last && i.kind.is_motor_mount()));
    assert_eq!((r.parked().len(), r.assemblies().len(), r.instances().len()), (0, 0, 0), "plain parts: no assembly, no ghost left");
    assert_eq!(app.ctx.doc.undo_label(), Some(format!("Unpark {}", fin_can.display_name()).as_str()));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &with_bay, "the unpark is one undo step");
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &parked, "and the bay another");
}

#[test]
fn escape_or_a_release_off_the_rocket_puts_a_carried_ghost_back_exactly() {
    let (mut app, _, can) = rig();
    vp(&mut app, Vp::Grab(Pick::Axial(can)));
    vp(&mut app, Vp::DropAxial);
    let parked = app.ctx.doc.rocket().clone();
    let id = parked.parked()[0].id;
    vp(&mut app, Vp::GrabParked(id));
    let _ = app.update(Message::Cancel);
    assert_eq!(app.ctx.doc.rocket(), &parked);
    assert!(!app.drag.in_hand());
    vp(&mut app, Vp::GrabParked(id));
    vp(&mut app, Vp::DropAxial);
    assert_eq!(app.ctx.doc.rocket(), &parked, "released with no node the ghost stays where it was");
}

#[test]
fn a_parked_section_is_selected_unparked_at_the_end_or_deleted_each_in_one_undo_step() {
    let (mut app, _, can) = rig();
    let whole = app.ctx.doc.rocket().clone();
    vp(&mut app, Vp::Grab(Pick::Axial(can)));
    vp(&mut app, Vp::DropAxial);
    let parked = app.ctx.doc.rocket().clone();
    let id = parked.parked()[0].id;

    vp(&mut app, Vp::SelectParked(id));
    assert_eq!(app.ctx.selection, Selection::Parked(id));
    let _ = app.update(Message::Inspector(inspector::Message::UnparkEnd(id)));
    let r = app.ctx.doc.rocket();
    assert_eq!((r.parts().len(), r.radials().len(), r.internals().len(), r.parked().len()), (3, 1, 2, 0));
    assert!(app.ctx.selection.part().is_some_and(|p| r.part(p).is_some()), "what came back is selected");
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &parked);

    vp(&mut app, Vp::SelectParked(id));
    let _ = app.update(Message::Delete);
    assert!(app.ctx.doc.rocket().parked().is_empty() && app.ctx.selection == Selection::None);
    assert!(app.ctx.doc.undo_label().is_some_and(|l| l.starts_with("Delete parked")));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &parked);
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &whole);
}

#[test]
fn the_lanes_parked_bar_carries_a_section_back_and_a_click_selects_it() {
    let (mut app, _, can) = rig();
    vp(&mut app, Vp::Grab(Pick::Axial(can)));
    vp(&mut app, Vp::DropAxial);
    let id = app.ctx.doc.rocket().parked()[0].id;
    let _ = app.update(Message::Cursor(Point::new(100.0, 700.0)));
    let _ = app.update(Message::Lanes(bowshock_build::build::lanes::Message::ParkedPress(id)));
    let _ = app.update(Message::Released);
    assert_eq!(app.ctx.selection, Selection::Parked(id), "a click selects");
    assert!(!app.drag.in_hand());
    let _ = app.update(Message::Lanes(bowshock_build::build::lanes::Message::ParkedPress(id)));
    let _ = app.update(Message::Cursor(Point::new(160.0, 700.0)));
    assert!(app.drag.instance.as_ref().is_some_and(|c| c.loose), "a drag carries it back");
    let _ = app.update(Message::Cancel);
    assert_eq!(app.ctx.doc.rocket().parked().len(), 1);
}

#[test]
fn parked_sections_are_saved_with_the_file_and_an_old_file_has_none() {
    let (mut app, _, can) = rig();
    let plain = app.ctx.doc.rocket().to_bytes();
    assert!(Rocket::from_bytes(&plain).unwrap().parked().is_empty());
    vp(&mut app, Vp::Grab(Pick::Axial(can)));
    vp(&mut app, Vp::DropAxial);
    let bytes = app.ctx.doc.rocket().to_bytes();
    let back = Rocket::from_bytes(&bytes).unwrap();
    assert_eq!(&back, app.ctx.doc.rocket());
    assert_eq!(back.parked().len(), 1);
    assert_eq!(back.parked_section(ParkedId(0)).map(|p| p.part_count()), Some(4));
}

/// The example's mount tube with a second configuration (another motor, drilled delay) and a parachute whose deployment differs in it.
fn example_with_two_configurations() -> (App, PartId, PartId, PartId, bowshock_model::ConfigId) {
    let mut app = App::with_example();
    let rocket = app.ctx.doc.rocket().clone();
    let (mount, tube) = rocket.internals().iter().find(|p| p.kind.is_motor_mount()).map(|p| (p.id, p.parent)).expect("the example has a motor mount");
    let first = rocket.active_config_id();
    let chute_kind = parts_bin::items::recovery_catalogue()[0].1.clone();
    let (second, chute) = app.ctx.doc.edit("Second configuration", |r| {
        let second = r.add_configuration("Big");
        r.set_motor(second, mount, Some(bowshock_model::MotorRef::new("I284W", "AeroTech"))).unwrap();
        r.set_motor_delay(second, mount, 14.0).unwrap();
        let chute = r.attach_internal(tube, 0.05, chute_kind).unwrap();
        let deploy = bowshock_model::Deployment { event: bowshock_model::DeployEvent::Apogee, delay: 2.5 };
        r.set_deployment(second, chute, deploy).unwrap();
        (second, chute)
    });
    app.after_update();
    assert!(app.ctx.doc.rocket().configuration(first).unwrap().slot(mount).is_some());
    (app, tube, mount, chute, second)
}

#[test]
fn a_parked_mount_keeps_its_motors_in_every_configuration_and_its_chute_timing_through_save_load_and_unpark() {
    let (mut app, tube, mount, chute, second) = example_with_two_configurations();
    let before = app.ctx.doc.rocket().clone();
    let first = before.active_config_id();
    let slot = |r: &Rocket, config, part| {
        r.configuration(config).and_then(|c| c.slot(part)).map(|s| (s.motor.as_ref().map(|m| m.designation.clone()), s.delay, s.shipped))
    };
    let want = [(first, slot(&before, first, mount)), (second, slot(&before, second, mount))];
    assert!(want.iter().all(|(_, s)| s.is_some()));
    let deploy = before.configuration(second).unwrap().deployment(chute).expect("the second configuration times the chute");

    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    vp(&mut app, Vp::DropAxial);
    let parked = app.ctx.doc.rocket().clone();
    assert_eq!(parked.parked().len(), 1);
    assert!(parked.internals().iter().all(|i| !i.kind.is_motor_mount()), "the mount left with its tube");
    assert!(!parked.parked()[0].settings.is_empty());
    let id = parked.parked()[0].id;

    // Saved and loaded: the settings travel with the file.
    let loaded = Rocket::from_bytes(&parked.to_bytes()).unwrap();
    assert_eq!(loaded, parked);
    app.ctx.doc.replace(loaded, None);
    app.after_update();

    // Carried back onto the aft end: every configuration has its slot again, on the new mount.
    let nodes = app.ctx.doc.rocket().parts().len();
    vp(&mut app, Vp::GrabParked(id));
    vp(&mut app, Vp::SnapNode(Some(nodes)));
    vp(&mut app, Vp::DropAxial);
    let r = app.ctx.doc.rocket();
    let new_mount = r.internals().iter().find(|i| i.kind.is_motor_mount()).expect("the mount is back").id;
    for (config, slot_before) in &want {
        assert_eq!(&slot(r, *config, new_mount), slot_before, "configuration {config}");
    }
    let host = r.internal(new_mount).unwrap().parent;
    let timed: Vec<_> = r.internals().iter().filter(|i| i.parent == host).filter_map(|i| r.configuration(second).unwrap().deployment(i.id)).collect();
    assert!(timed.contains(&deploy), "the chute's timing in the second configuration is back: {timed:?}");
    assert!(r.parked().is_empty());
    let after = r.clone();
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket().parked().len(), 1, "one undo step puts the ghost back");
    let _ = app.update(Message::Redo);
    assert_eq!(app.ctx.doc.rocket(), &after);

    // Put at the end by the inspector's button: the same.
    let _ = app.update(Message::Undo);
    let _ = app.update(Message::Inspector(inspector::Message::UnparkEnd(id)));
    let r = app.ctx.doc.rocket();
    let new_mount = r.internals().iter().find(|i| i.kind.is_motor_mount()).unwrap().id;
    assert!(want.iter().all(|(config, s)| &slot(r, *config, new_mount) == s));
}

#[test]
fn a_ghost_dropped_with_no_drop_point_stands_two_body_diameters_clear_of_the_airframe() {
    let (mut app, _, can) = rig();
    vp(&mut app, Vp::Grab(Pick::Axial(can)));
    vp(&mut app, Vp::DropAxial);
    let r = app.ctx.doc.rocket();
    let body = r.reference_diameter().unwrap();
    let side = r.parked()[0].side;
    assert!(-side[1] - 0.1 / 2.0 - body / 2.0 >= 2.0 * body - 1e-9, "{side:?}");
    let nearest = app.viewport.mesh().parked[0].max.y;
    assert!(f64::from(nearest) < -1.5 * body, "even its fins stay clear of the rocket's surface: {nearest}");
}

/// Puts the viewport at (0, 0) 900 x 560 and the cursor at `at`.
fn point_at(app: &mut App, at: Point) {
    vp(app, Vp::Resized(iced::Rectangle::new(Point::ORIGIN, iced::Size::new(900.0, 560.0))));
    let _ = app.update(Message::Cursor(at));
}

#[test]
fn ghosts_stay_where_they_were_dropped_across_save_and_load_and_moving_one_is_one_undo_step() {
    let (mut app, tube, can) = rig();
    // The fin can let go far to the left, the tube far to the right of the rocket.
    vp(&mut app, Vp::Grab(Pick::Axial(can)));
    point_at(&mut app, Point::new(120.0, 420.0));
    vp(&mut app, Vp::DropAxial);
    let first = app.ctx.doc.rocket().parked()[0].clone();
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    point_at(&mut app, Point::new(780.0, 200.0));
    vp(&mut app, Vp::DropAxial);
    let r = app.ctx.doc.rocket().clone();
    assert_eq!(r.parked().len(), 2);
    let (a, b) = (r.parked_section(first.id).unwrap(), r.parked().iter().find(|p| p.id != first.id).unwrap());
    assert_eq!(a.side, first.side);
    assert!(a.side[1] != b.side[1] || a.side[0] != b.side[0], "two different drop points: {:?} {:?}", a.side, b.side);
    assert!(a.side[1] < 0.0 && b.side[1] > 0.0, "left and right of the rocket in the home view: {:?} {:?}", a.side, b.side);
    assert!((a.station - b.station).abs() > 1e-6, "{} {}", a.station, b.station);
    assert_eq!(mesh_of(&app).len(), 2);

    // Saved and loaded: both stay put.
    let loaded = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(loaded.parked_section(a.id).map(|p| (p.station, p.side)), Some((a.station, a.side)));
    assert_eq!(loaded.parked_section(b.id).map(|p| (p.station, p.side)), Some((b.station, b.side)));

    // Moved: pressed, carried and let go in the air somewhere else; one undo step puts it back; the ghost keeps its id and settings.
    let (id, name) = (a.id, a.name().to_string());
    let undo_before = app.ctx.doc.undo_label().map(str::to_string);
    vp(&mut app, Vp::GrabParked(id));
    assert!(app.ctx.doc.rocket().parked_section(id).is_none(), "in hand");
    point_at(&mut app, Point::new(300.0, 500.0));
    vp(&mut app, Vp::DropAxial);
    let moved = app.ctx.doc.rocket().parked_section(id).expect("the ghost is back, under its own id");
    assert_ne!((moved.station, moved.side), (a.station, a.side));
    assert_eq!(moved.settings, a.settings);
    assert!(app.ctx.doc.rocket().assemblies().is_empty(), "no stand-in definition is left in the document");
    assert_eq!(app.ctx.doc.undo_label().map(str::to_string), Some(format!("Move parked {name}")));
    assert_eq!(app.ctx.doc.rocket().parts().len(), 1);
    vp(&mut app, Vp::GrabParked(id));
    assert!(app.drag.in_hand(), "a moved ghost is carried again");
    let _ = app.update(Message::Cancel);
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &r, "one undo step");
    assert_eq!(app.ctx.doc.undo_label().map(str::to_string), undo_before);
}

fn mesh_of(app: &App) -> Vec<bowshock_app_core::render::mesh::ParkedBox> {
    app.viewport.mesh().parked.clone()
}

/// Presses bin row `row`, drags it into the viewport and lets go in the air at `at` (no target under it).
fn bin_drop_in_the_air(app: &mut App, press: Message, at: Point, drop: Vp) {
    let _ = app.update(Message::Cursor(Point::new(100.0, 700.0)));
    let _ = app.update(press);
    let _ = app.update(Message::Cursor(Point::new(130.0, 700.0)));
    assert!(app.drag.in_hand(), "the press became a carry");
    point_at(app, at);
    vp(app, drop);
}

fn only_ghost(app: &App) -> bowshock_model::Parked {
    let r = app.ctx.doc.rocket();
    assert_eq!(r.parked().len(), 1, "one ghost");
    r.parked()[0].clone()
}

/// Carries ghost `id` onto the aft end of the stack and lets go.
fn carry_back_to_the_end(app: &mut App, id: ParkedId) {
    let nodes = app.ctx.doc.rocket().parts().len();
    vp(app, Vp::GrabParked(id));
    vp(app, Vp::SnapNode(Some(nodes)));
    vp(app, Vp::DropAxial);
}

#[test]
fn a_new_axial_tile_let_go_off_the_rocket_parks_there_and_comes_back_onto_it() {
    let (mut app, _, _) = rig();
    let before = app.ctx.doc.rocket().clone();
    let row = items::row_named("Body tube");
    bin_drop_in_the_air(&mut app, Message::PartsBin(parts_bin::Message::RowPress(row)), Point::new(150.0, 300.0), Vp::DropAxial);
    assert_eq!(app.ctx.doc.rocket().parts().len(), 3, "nothing was placed");
    let ghost = only_ghost(&app);
    assert_eq!((ghost.name(), ghost.part_count(), ghost.assembly), ("Body tube", 1, false));
    assert!(ghost.side[1] < 0.0, "where it was let go: left of the rocket {:?}", ghost.side);
    assert_eq!(app.ctx.doc.undo_label(), Some("Park Body tube"));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before, "one undo step");
    let _ = app.update(Message::Redo);
    carry_back_to_the_end(&mut app, ghost.id);
    let r = app.ctx.doc.rocket();
    assert_eq!((r.parts().len(), r.parked().len()), (4, 0));
    assert_eq!(app.ctx.doc.undo_label(), Some("Unpark Body tube"));
}

#[test]
fn the_avionics_bay_tile_parks_as_a_band_with_its_coupler() {
    let (mut app, _, _) = rig();
    bin_drop_in_the_air(&mut app, Message::PartsBin(parts_bin::Message::RowPress(items::row_named(items::BAY_NAME))), Point::new(150.0, 300.0), Vp::DropAxial);
    let ghost = only_ghost(&app);
    assert_eq!((ghost.name(), ghost.part_count()), (items::BAY_NAME, 2));
    carry_back_to_the_end(&mut app, ghost.id);
    let r = app.ctx.doc.rocket();
    assert_eq!(r.parts().len(), 4);
    assert!(r.internals().iter().any(|i| i.display_name().starts_with("Avionics bay") && i.kind.bay().is_some()));
}

#[test]
fn a_fin_set_tile_let_go_off_the_rocket_parks_as_a_lone_group_and_lands_on_a_tube_later() {
    let (mut app, tube, _) = rig();
    let before = app.ctx.doc.rocket().clone();
    let row = parts_bin::RowId::new(parts_bin::Category::Fins, 0);
    bin_drop_in_the_air(&mut app, Message::PartsBin(parts_bin::Message::RowPress(row)), Point::new(150.0, 300.0), Vp::DropRadial);
    assert_eq!(app.ctx.doc.rocket().radials().len(), before.radials().len(), "no fins were placed");
    let ghost = only_ghost(&app);
    assert_eq!((ghost.part_count(), ghost.def.kind()), (1, bowshock_model::FragmentKind::Surface));
    assert!(app.ctx.doc.undo_label().is_some_and(|l| l.starts_with("Park ")));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
    let _ = app.update(Message::Redo);
    let id = ghost.id;
    vp(&mut app, Vp::GrabParked(id));
    assert!(app.drag.radial.is_some());
    vp(&mut app, Vp::Surface(Some(SurfaceTarget { parent: tube, offset: 0.1, angle: 0.0, copy: 0 }), false));
    vp(&mut app, Vp::DropRadial);
    let r = app.ctx.doc.rocket();
    assert_eq!((r.radials().len(), r.parked().len()), (before.radials().len() + 1, 0));
    assert!(r.radials().iter().any(|f| f.parent == tube && f.kind.is_fin()));
}

#[test]
fn a_preset_let_go_off_the_rocket_parks_with_its_parts_and_comes_back() {
    let (mut app, _, _) = rig();
    let before = app.ctx.doc.rocket().clone();
    let row = parts_bin::RowId::new(parts_bin::Category::Presets, 0);
    bin_drop_in_the_air(&mut app, Message::PartsBin(parts_bin::Message::RowPress(row)), Point::new(150.0, 300.0), Vp::DropAxial);
    assert_eq!((app.ctx.doc.rocket().parts().len(), app.ctx.doc.rocket().assemblies().len()), (3, 0), "nothing placed, no stand-in definition left");
    let ghost = only_ghost(&app);
    assert!(ghost.part_count() >= 2 && !ghost.assembly);
    assert!(app.ctx.doc.undo_label().is_some_and(|l| l.starts_with("Park ")));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
    let _ = app.update(Message::Redo);
    carry_back_to_the_end(&mut app, ghost.id);
    let r = app.ctx.doc.rocket();
    assert_eq!((r.parts().len(), r.parked().len(), r.instances().len()), (4, 0, 0));
    assert!(!r.radials().is_empty());
}

#[test]
fn a_saved_assembly_let_go_off_the_rocket_parks_and_comes_back_as_an_instance() {
    let (mut app, _, can) = rig();
    let id = app.ctx.doc.edit("Group", |r| r.group(&[can], "Fin can")).unwrap();
    app.after_update();
    let identity = app.ctx.doc.rocket().instance(id).unwrap().assembly.clone();
    let before = app.ctx.doc.rocket().clone();
    bin_drop_in_the_air(&mut app, Message::PartsBin(parts_bin::Message::TilePress(identity.clone())), Point::new(150.0, 300.0), Vp::DropAxial);
    let r = app.ctx.doc.rocket();
    assert_eq!((r.instances().len(), r.assemblies().len()), (1, 1), "the shelf keeps its definition and nothing new is placed");
    let ghost = only_ghost(&app);
    assert!(ghost.assembly && ghost.name() == "Fin can");
    assert_eq!(app.ctx.doc.undo_label(), Some("Park Fin can"));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
    let _ = app.update(Message::Redo);
    carry_back_to_the_end(&mut app, ghost.id);
    let r = app.ctx.doc.rocket();
    assert_eq!((r.instances().len(), r.parked().len()), (2, 0), "it lands as a second instance of the saved assembly");
}

#[test]
fn releasing_a_new_part_over_the_bin_still_cancels() {
    let (mut app, _, _) = rig();
    let before = app.ctx.doc.rocket().clone();
    let row = items::row_named("Body tube");
    let _ = app.update(Message::Cursor(Point::new(100.0, 700.0)));
    let _ = app.update(Message::PartsBin(parts_bin::Message::RowPress(row)));
    let _ = app.update(Message::Cursor(Point::new(130.0, 700.0)));
    let _ = app.update(Message::PartsBin(parts_bin::Message::Hover(true)));
    let _ = app.update(Message::Released);
    assert_eq!(app.ctx.doc.rocket(), &before);
}

#[test]
fn a_ctrl_dragged_copy_released_off_the_rocket_parks_the_copy_with_its_settings_and_the_original_stays() {
    let (mut app, tube, mount, _, second) = example_with_two_configurations();
    let before = app.ctx.doc.rocket().clone();
    let first = before.active_config_id();
    let slot = |r: &Rocket, config, part| {
        r.configuration(config).and_then(|c| c.slot(part)).map(|s| (s.motor.as_ref().map(|m| m.designation.clone()), s.delay, s.shipped))
    };
    let want = [(first, slot(&before, first, mount)), (second, slot(&before, second, mount))];

    vp(&mut app, Vp::GrabCopy(Pick::Axial(tube)));
    assert_eq!(app.drag.landing(), Some(drag::Landing::Parked), "released clear of the rocket, the copy parks");
    point_at(&mut app, Point::new(150.0, 300.0));
    vp(&mut app, Vp::DropAxial);
    let r = app.ctx.doc.rocket().clone();
    assert_eq!((r.parts(), r.internals()), (before.parts(), before.internals()), "the original stays on the rocket, untouched");
    assert_eq!(slot(&r, first, mount), want[0].1);
    let ghost = only_ghost(&app);
    assert!(!ghost.settings.is_empty());
    assert!(app.ctx.doc.undo_label().is_some_and(|l| l.starts_with("Park copy of ")), "{:?}", app.ctx.doc.undo_label());
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before, "one undo step");
    let _ = app.update(Message::Redo);

    // Saved and loaded, then unparked: the copy's mount has the motors of every configuration, the original keeps its own.
    let loaded = Rocket::from_bytes(&app.ctx.doc.rocket().to_bytes()).unwrap();
    assert_eq!(&loaded, app.ctx.doc.rocket());
    app.ctx.doc.replace(loaded, None);
    app.after_update();
    carry_back_to_the_end(&mut app, ghost.id);
    let r = app.ctx.doc.rocket();
    let mounts: Vec<PartId> = r.internals().iter().filter(|i| i.kind.is_motor_mount()).map(|i| i.id).collect();
    assert_eq!(mounts.len(), 2, "the original's and the copy's");
    for new in mounts.iter().copied().filter(|&m| m != mount) {
        for (config, expected) in &want {
            assert_eq!(&slot(r, *config, new), expected, "configuration {config}");
        }
    }
    assert_eq!(slot(r, second, mount), want[1].1);
}

#[test]
fn a_copy_released_over_the_bin_is_still_discarded() {
    let (mut app, _, can) = rig();
    let before = app.ctx.doc.rocket().clone();
    vp(&mut app, Vp::GrabCopy(Pick::Axial(can)));
    let _ = app.update(Message::PartsBin(parts_bin::Message::Hover(true)));
    let _ = app.update(Message::Released);
    assert_eq!(app.ctx.doc.rocket(), &before);
}

#[test]
fn a_ctrl_dragged_ghost_carries_a_copy_that_lands_on_the_rocket_or_parks_a_second_ghost() {
    let (mut app, _, mount, _, second) = example_with_two_configurations();
    let tube = app.ctx.doc.rocket().internal(mount).unwrap().parent;
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    point_at(&mut app, Point::new(150.0, 300.0));
    vp(&mut app, Vp::DropAxial);
    let ghost = only_ghost(&app);
    let parked = app.ctx.doc.rocket().clone();
    let slot =
        |r: &Rocket, config, part| r.configuration(config).and_then(|c| c.slot(part)).map(|s| (s.motor.as_ref().map(|m| m.designation.clone()), s.delay));

    // Dropped on the rocket: the copy lands (settings and all), the ghost stays.
    let nodes = parked.parts().len();
    vp(&mut app, Vp::GrabParkedCopy(ghost.id));
    assert_eq!(app.ctx.doc.rocket().parked().len(), 1, "the ghost stays while its copy is in hand");
    vp(&mut app, Vp::SnapNode(Some(nodes)));
    vp(&mut app, Vp::DropAxial);
    let r = app.ctx.doc.rocket();
    assert_eq!((r.parked().len(), r.parts().len()), (1, nodes + 1));
    assert_eq!(r.parked()[0], ghost, "the ghost is untouched");
    let landed = r.internals().iter().find(|i| i.kind.is_motor_mount()).unwrap().id;
    assert_eq!(slot(r, second, landed), Some((Some("I284W".to_string()), 14.0)));
    assert!(app.ctx.doc.undo_label().is_some_and(|l| l.starts_with("Copy ")), "{:?}", app.ctx.doc.undo_label());
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &parked);

    // Let go in the air: a second ghost with its own identity and the same settings; one undo step.
    vp(&mut app, Vp::GrabParkedCopy(ghost.id));
    point_at(&mut app, Point::new(700.0, 400.0));
    vp(&mut app, Vp::DropAxial);
    let r = app.ctx.doc.rocket().clone();
    assert_eq!(r.parked().len(), 2);
    let copy = r.parked().iter().find(|p| p.id != ghost.id).unwrap();
    assert_ne!(copy.def.identity, ghost.def.identity);
    assert_eq!(copy.settings, ghost.settings);
    assert!(copy.side != ghost.side && copy.side[1] > 0.0, "{:?} {:?}", copy.side, ghost.side);
    assert!(r.assemblies().is_empty());
    assert!(app.ctx.doc.undo_label().is_some_and(|l| l.starts_with("Park copy of ")));
    let loaded = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(loaded, r, "both ghosts save and load");
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &parked);
}

#[test]
fn a_selected_ghost_is_drawn_more_opaque_not_framed() {
    use bowshock_app_core::render::scene::{GHOST, GHOST_LIT};
    let (mut app, _, can) = rig();
    vp(&mut app, Vp::Grab(Pick::Axial(can)));
    vp(&mut app, Vp::DropAxial);
    let id = app.ctx.doc.rocket().parked()[0].id;
    let state = |app: &App, lit| app.viewport.mesh().vertices.iter().any(|v| v.state == if lit { GHOST_LIT } else { GHOST });
    assert!(state(&app, false) && !state(&app, true));
    vp(&mut app, Vp::SelectParked(id));
    assert!(state(&app, true) && !state(&app, false), "the selected ghost is brighter");
}
