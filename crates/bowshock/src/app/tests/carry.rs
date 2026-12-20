use super::*;
use bowshock_build::build::BuildCtx;
use bowshock_model::{Bulkhead, Hole};

#[test]
fn a_fin_set_pulled_off_the_body_is_parked_on_empty_space_or_lands_on_another_tube() {
    let (mut app, [_, tube, transition]) = app();
    let fins = finned(&mut app, tube, 0.1);
    let (before, was) = (app.ctx.doc.rocket().clone(), committed(&app));
    // Pulled free of the body over empty space: the preview is the rocket without them, released they are parked beside the rocket (one
    // undo step, with a notice); the status strip gets the CP of the finless rocket while it is carried.
    vp(&mut app, Vp::Grab(Pick::Radial { id: fins, instance: 0 }));
    assert_eq!(app.drag.landing(), None);
    vp(&mut app, Vp::Surface(None, true));
    assert_eq!(app.drag.landing(), Some(drag::Landing::Parked));
    assert!(app.ctx.shown().now.is_some_and(|b| (b.cp - was.cp).abs() > 1e-6), "the preview is the rocket without its fins");
    vp(&mut app, Vp::DropRadial);
    assert!(app.ctx.doc.rocket().radial(fins).is_none() && app.ctx.selection == Selection::None);
    assert!(app.ctx.notice.as_ref().is_some_and(|(text, _)| text.starts_with("Parked Fin set")), "{:?}", app.ctx.notice);
    assert_eq!(app.ctx.doc.undo_label(), Some("Park Fin set"));
    assert_eq!(app.ctx.doc.rocket().parked().len(), 1, "the group is set aside, not lost");
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);

    // Esc after pulling free puts them back exactly, with no notice.
    app.ctx.notice = None;
    vp(&mut app, Vp::Grab(Pick::Radial { id: fins, instance: 0 }));
    vp(&mut app, Vp::Surface(None, true));
    let _ = app.update(Message::Cancel);
    assert_eq!(app.ctx.doc.rocket(), &before);
    assert!(app.ctx.notice.is_none());

    // Back within reach of the body (not detached any more) with no target: it goes back as it was, not removed.
    vp(&mut app, Vp::Grab(Pick::Radial { id: fins, instance: 0 }));
    vp(&mut app, Vp::Surface(None, true));
    vp(&mut app, Vp::Surface(Some(target(tube, 0.2, 0.0)), false));
    vp(&mut app, Vp::DropRadial);
    assert_eq!(app.ctx.doc.rocket().radial(fins).map(|r| (r.parent, r.offset)), Some((tube, 0.2)));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);

    // Pulled free and dropped on another tube (a part of the core, or of a pod): it lands there, one undo step.
    vp(&mut app, Vp::Grab(Pick::Radial { id: fins, instance: 0 }));
    vp(&mut app, Vp::Surface(None, true));
    vp(&mut app, Vp::Surface(Some(target(transition, 0.0, 2.0)), true));
    vp(&mut app, Vp::DropRadial);
    assert_eq!(app.ctx.doc.rocket().radial(fins).map(|r| (r.parent, r.angle, r.count)), Some((transition, 2.0, 3)));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
    let (_, pod_tube) = bare_pod(&mut app, tube);
    let with_pod = app.ctx.doc.rocket().clone();
    vp(&mut app, Vp::Grab(Pick::Radial { id: fins, instance: 0 }));
    vp(&mut app, Vp::Surface(None, true));
    vp(&mut app, Vp::Surface(Some(target(pod_tube, 0.05, 1.0)), true));
    vp(&mut app, Vp::DropRadial);
    assert_eq!(app.ctx.doc.rocket().parent_of(fins), Some(pod_tube));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &with_pod);
}

#[test]
fn a_motor_mount_carried_from_the_nose_into_the_body_keeps_its_station_and_is_one_undo_step() {
    let (mut app, ids) = app();
    let [nose, tube, _] = ids;
    let mount = mount_in_the_nose(&mut app, ids);
    let (before, was) = (app.ctx.doc.rocket().clone(), committed(&app));
    assert_eq!(before.internal(mount).map(|p| p.parent), Some(nose));
    // Pressed on and dragged: the part is selected and one undo step opens; the tube around it is not touched.
    vp(&mut app, Vp::Edit(Edit::Carry(mount)));
    assert_eq!(app.ctx.selection, Selection::Part(mount));
    assert!(app.drag.axial.is_none() && app.drag.radial.is_none() && app.ctx.doc.dragging());
    // Over the tube (station 0.2 to 0.7), 0.35 further aft: the station is kept, the offset is from the tube's fore face.
    vp(&mut app, Vp::Edit(Edit::Place(mount, tube, 0.18)));
    let moved = app.ctx.doc.rocket().internal(mount).unwrap().clone();
    assert_eq!((moved.parent, moved.offset), (tube, 0.18));
    assert!((app.ctx.doc.rocket().part_station(mount).unwrap() - 0.38).abs() < 1e-12);
    // A motor mount is placed from the bottom of its body part, wherever it goes.
    assert_eq!(moved.anchor, Some(bowshock_model::Anchor::Bottom));
    // The CG moves live, before the release.
    assert!((committed(&app).cg - was.cg).abs() > 1e-6 && app.ctx.changing().cg);
    vp(&mut app, Vp::Edit(Edit::End));
    assert_eq!(app.ctx.doc.undo_label(), Some("Move motor mount"));
    assert_eq!(app.ctx.doc.rocket().internal(mount).map(|p| p.parent), Some(tube));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
    assert!((committed(&app).cg - was.cg).abs() < 1e-12);
    // Escape puts it back exactly.
    vp(&mut app, Vp::Edit(Edit::Carry(mount)));
    vp(&mut app, Vp::Edit(Edit::Place(mount, tube, 0.18)));
    vp(&mut app, Vp::Edit(Edit::Cancel));
    assert_eq!(app.ctx.doc.rocket(), &before);
}

#[test]
fn an_internal_part_dragged_from_the_bin_over_the_viewport_opens_the_airframe_and_lands_inside_the_body_part() {
    use bowshock_app_core::render::scene::InsideView;
    let (mut app, [_, tube, _]) = app();
    let (before, was) = (app.ctx.doc.rocket().clone(), committed(&app));
    let ring = bowshock_model::InternalKind::Bulkhead(Bulkhead::new(0.006));
    let mount = bowshock_model::InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.002, length: 0.15, motor_mount: true, overhang: 0.0 };
    let target = |offset| bowshock_build::drag::InternalTarget { parent: tube, offset };
    assert_eq!(app.viewport.inside(), InsideView::Solid);
    // A centering ring: the view goes to X-ray, the preview moves the CG, the drop inserts it (anchored to the nearer end).
    drag::start_internal(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), Some(0), "Centering ring", ring);
    app.after_update();
    assert_eq!(app.viewport.inside(), InsideView::XRay);
    vp(&mut app, Vp::InternalTarget(Some(target(0.05))));
    assert!(app.ctx.shown().now.is_some_and(|b| (b.cg - was.cg).abs() > 1e-9 && b.mass > was.mass));
    vp(&mut app, Vp::DropInternal);
    let [placed] = app.ctx.doc.rocket().internals() else { panic!("one internal part") };
    assert_eq!((placed.parent, placed.offset, placed.anchor), (tube, 0.05, Some(bowshock_model::Anchor::Top)));
    assert_eq!(app.viewport.inside(), InsideView::Solid, "the view it was before");
    assert_eq!(app.ctx.selection, Selection::Part(placed.id));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
    // A motor mount is anchored to the bottom.
    drag::start_internal(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), Some(1), "Motor mount", mount);
    app.after_update();
    vp(&mut app, Vp::InternalTarget(Some(target(0.3))));
    vp(&mut app, Vp::DropInternal);
    assert_eq!(app.ctx.doc.rocket().internals()[0].anchor, Some(bowshock_model::Anchor::Bottom));
    let _ = app.update(Message::Undo);
    // Esc adds nothing and puts the view back to what it was (here the cutaway).
    vp(&mut app, Vp::InsideView(InsideView::Cutaway));
    drag::start_internal(
        &mut BuildCtx::new(&mut app.ctx, &mut app.drag),
        Some(0),
        "Bulkhead",
        bowshock_model::InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Solid)),
    );
    app.after_update();
    vp(&mut app, Vp::InternalTarget(Some(target(0.1))));
    let _ = app.update(Message::Cancel);
    assert!(app.ctx.doc.rocket().internals().is_empty() && app.viewport.inside() == InsideView::Cutaway);
}

#[test]
fn a_fin_set_pulled_free_takes_the_symmetry_selection_as_its_count_when_it_lands_again() {
    let (mut app, [_, tube, _]) = app();
    let fins = finned(&mut app, tube, 0.1);
    let before = app.ctx.doc.rocket().clone();
    assert_eq!(before.radial(fins).unwrap().count, 3);
    vp(&mut app, Vp::Grab(Pick::Radial { id: fins, instance: 0 }));
    vp(&mut app, Vp::Surface(None, true));
    // X (or the wheel) steps the count and makes it the Symmetry selection; so does the footer.
    let _ = app.update(Message::PartsBin(parts_bin::Message::CycleSymmetry(true)));
    assert_eq!((app.drag.radial.as_ref().unwrap().count, app.drag.symmetry), (4, 4));
    let _ = app.update(Message::PartsBin(parts_bin::Message::Symmetry(6)));
    assert_eq!(app.drag.radial.as_ref().unwrap().count, 6);
    let _ = app.update(Message::PartsBin(parts_bin::Message::Symmetry(4)));
    // Back onto the tube: the group lands with ×4, in one undo step.
    vp(&mut app, Vp::Surface(Some(target(tube, 0.2, 0.0)), true));
    vp(&mut app, Vp::DropRadial);
    let landed = app.ctx.doc.rocket().radial(fins).unwrap();
    assert_eq!((landed.count, landed.offset, landed.parent), (4, 0.2, tube));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
    assert_eq!(app.ctx.doc.rocket().radial(fins).unwrap().count, 3);
    // Still stuck (sliding): the footer does not recount a picked-up group.
    vp(&mut app, Vp::Grab(Pick::Radial { id: fins, instance: 0 }));
    let _ = app.update(Message::PartsBin(parts_bin::Message::Symmetry(8)));
    assert_eq!(app.drag.radial.as_ref().unwrap().count, 3);
    let _ = app.update(Message::Cancel);
}

#[test]
fn pulling_a_fin_set_free_hands_it_the_symmetry_selection_without_pressing_anything() {
    let (mut app, [_, tube, _]) = app();
    let fins = finned(&mut app, tube, 0.1);
    let _ = app.update(Message::PartsBin(parts_bin::Message::Symmetry(4)));
    vp(&mut app, Vp::Grab(Pick::Radial { id: fins, instance: 0 }));
    // Still stuck: the group keeps its own count.
    assert_eq!(app.drag.radial.as_ref().unwrap().count, 3);
    // Fully pulled free: it takes the selection at once, and lands with it.
    vp(&mut app, Vp::Surface(None, true));
    assert_eq!(app.drag.radial.as_ref().unwrap().count, 4);
    vp(&mut app, Vp::Surface(Some(target(tube, 0.2, 0.0)), true));
    vp(&mut app, Vp::DropRadial);
    assert_eq!(app.ctx.doc.rocket().radial(fins).unwrap().count, 4);
}

#[test]
fn the_symmetry_footer_and_x_set_the_count_of_the_next_part_and_leave_a_placed_fin_set_alone() {
    let (mut app, [_, tube, _]) = app();
    let fins = finned(&mut app, tube, 0.1);
    let before = app.ctx.doc.rocket().clone();
    app.ctx.selection = Selection::Part(fins);
    let _ = app.update(Message::PartsBin(parts_bin::Message::Symmetry(4)));
    assert_eq!(app.drag.symmetry, 4);
    let _ = app.update(Message::PartsBin(parts_bin::Message::CycleSymmetry(true)));
    assert_eq!(app.drag.symmetry, 6);
    assert_eq!(app.ctx.doc.rocket(), &before, "the placed set keeps its own count: that is the Inspector's");
    // The next fin set from the bin takes the count.
    let id = parts_bin::items::attach_radial(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), "Trapezoidal fins", parts_bin::radial_catalogue().remove(0).1)
        .unwrap();
    assert_eq!(app.ctx.doc.rocket().radial(id).unwrap().count, 6);
}

#[test]
fn the_angle_snap_footer_is_the_snap_of_the_next_placement_and_turns_nothing_placed() {
    let (mut app, [_, tube, _]) = app();
    let fins = finned(&mut app, tube, 0.1);
    let off = 20f64.to_radians();
    let offset = app.ctx.doc.rocket().radial(fins).unwrap().offset;
    app.ctx.doc.edit("Turn", |r| {
        r.move_radial(fins, tube, offset, off).unwrap();
    });
    app.ctx.selection = Selection::Part(fins);
    let _ = app.update(Message::PartsBin(parts_bin::Message::AngleSnap(15)));
    assert_eq!(app.drag.angle_snap, 15);
    assert!((app.ctx.doc.rocket().radial(fins).unwrap().angle - off).abs() < 1e-9);
}

#[test]
fn the_part_menu_opens_on_a_right_click_renames_and_deletes_in_one_undo_step() {
    use part_menu::Action;
    let (mut app, [_, tube, transition]) = app();
    app.ctx.cursor = Some(Point::new(300.0, 200.0));
    // The viewport: the right-click selects the part under it, then the menu opens at the cursor.
    let _ = app.update(Message::Viewport(Vp::PartMenu(Pick::Axial(tube))));
    assert_eq!(app.ctx.selection, Selection::Part(tube));
    let _ = app.update(Message::OpenPartMenu(tube));
    assert_eq!(app.part_menu, Some(crate::app::overlay::PartMenuOpen { part: tube, at: Point::new(300.0, 200.0) }));
    // Escape closes it.
    let _ = app.update(Message::Cancel);
    assert!(app.part_menu.is_none());
    // The viewport: a right-click on another part moves the selection to it.
    let _ = app.update(Message::Viewport(Vp::PartMenu(Pick::Axial(transition))));
    assert_eq!(app.ctx.selection, Selection::Part(transition));
    let _ = app.update(Message::OpenPartMenu(transition));
    assert_eq!(app.part_menu.map(|m| m.part), Some(transition));
    // Rename starts the inspector's inline rename (the F2 path): the commit renames the part.
    let _ = app.update(Message::PartMenu(Action::Rename));
    assert!(app.part_menu.is_none());
    let _ = app.update(Message::Inspector(inspector::Message::RenameInput("Adapter".to_string())));
    let _ = app.update(Message::Inspector(inspector::Message::RenameCommit));
    assert_eq!(app.ctx.doc.rocket().kind_of(transition).unwrap().name(), "Adapter");
    // Delete removes the part as one undo step.
    let before = app.ctx.doc.rocket().clone();
    let _ = app.update(Message::OpenPartMenu(transition));
    let _ = app.update(Message::PartMenu(Action::Delete));
    assert!(app.ctx.doc.rocket().kind_of(transition).is_none());
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
}

#[test]
fn the_scale_overlay_applies_one_undo_step() {
    let (mut app, [_, tube, _]) = app();
    let before = app.ctx.doc.rocket().clone();
    let length = before.length();
    let _ = app.update(Message::Scale(scale::Message::OpenWhole));
    assert!(app.scale.is_some());
    let _ = app.update(Message::Scale(scale::Message::Factor("2".into())));
    let _ = app.update(Message::Scale(scale::Message::Apply));
    assert!(app.scale.is_none());
    assert!((app.ctx.doc.rocket().length() - 2.0 * length).abs() < 1e-9);
    assert_eq!(app.ctx.doc.undo_label(), Some("Scale ×2.000"));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before, "one undo step restores the rocket");
    // An out-of-range factor cannot be applied; the parts form scales only the selection.
    let _ = app.update(Message::Scale(scale::Message::OpenWhole));
    let _ = app.update(Message::Scale(scale::Message::Factor("500".into())));
    let _ = app.update(Message::Scale(scale::Message::Apply));
    assert!(app.scale.is_some());
    let _ = app.update(Message::Cancel);
    assert!(app.scale.is_none());
    // Enter applies the open overlay; anything unrelated is blocked while it is open.
    let before = app.ctx.doc.rocket().clone();
    let _ = app.update(Message::Scale(scale::Message::OpenWhole));
    let _ = app.update(Message::Scale(scale::Message::Factor("2".into())));
    app.ctx.selection = Selection::Part(tube);
    let _ = app.update(Message::Delete);
    assert!(app.scale.is_some());
    assert_eq!(app.ctx.doc.rocket(), &before, "Delete is blocked while the scale overlay is open");
    let _ =
        app.update(Message::Key(KeyPress { key: keyboard::Key::Named(keyboard::key::Named::Enter), modifiers: keyboard::Modifiers::empty(), captured: false }));
    assert!(app.scale.is_none());
    assert!((app.ctx.doc.rocket().length() - 2.0 * length).abs() < 1e-9);
    let _ = app.update(Message::Undo);
    app.ctx.selection = Selection::Part(tube);
    let _ = app.update(Message::Scale(scale::Message::OpenParts));
    let _ = app.update(Message::Scale(scale::Message::Factor("2".into())));
    let _ = app.update(Message::Scale(scale::Message::Apply));
    assert!((app.ctx.doc.rocket().length() - (length + 0.5)).abs() < 1e-9);
}

#[test]
fn the_scale_target_blocks_stale_submissions_and_uses_the_corrected_ratio() {
    use bowshock_ui::units::Quantity;
    use iced::keyboard::key::Named;

    let (mut app, _) = app();
    app.ctx.settings.units = UnitSystem::MM_G_S;
    let before = app.ctx.doc.rocket().clone();
    let revision = app.ctx.doc.revision();
    let _ = app.update(Message::Scale(scale::Message::OpenWhole));
    let _ = app.update(Message::Scale(scale::Message::Factor("2".into())));

    let id = iced::widget::Id::new(scale::TARGET_ID);
    let size = iced::Size::new(440.0, 330.0);
    let target = "1234.56789";
    for (input, error) in [
        ("", Some("Enter a target length greater than zero.")),
        ("-", Some("Enter a target length greater than zero.")),
        ("1e30", Some("Target length must be 0.01× to 100× the current length.")),
        (target, None),
    ] {
        let messages = {
            let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), size, scale::view(&app.ctx, &app.scale).unwrap());
            ui.click(id.clone()).expect("the target fits in the compact dialog");
            ui.operate(&mut iced::advanced::widget::operation::text_input::select_all(id.clone()));
            if input.is_empty() {
                ui.tap_key(Named::Backspace);
            } else {
                ui.typewrite(input);
            }
            ui.into_messages()
        };
        for message in messages {
            let _ = app.update(message);
        }

        let Some(error) = error else { break };
        let (messages, captured) = {
            let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), size, scale::view(&app.ctx, &app.scale).unwrap());
            assert!(ui.find(error).unwrap().visible_bounds().is_some(), "the validation reason is inline");
            ui.click("Apply").expect("the disabled action is visible");
            assert!(!ui.drain().any(|m| matches!(m, Message::Scale(scale::Message::Apply))), "click cannot submit invalid input");
            ui.click(id.clone()).unwrap();
            let captured = ui.tap_key(Named::Enter) == iced::event::Status::Captured;
            (ui.into_messages(), captured)
        };
        for message in messages {
            let _ = app.update(message);
        }
        for captured in [captured, false] {
            let _ = app.update(Message::Key(KeyPress { key: keyboard::Key::Named(Named::Enter), modifiers: keyboard::Modifiers::empty(), captured }));
        }
        assert!(app.scale.is_some(), "Enter leaves invalid input open for correction");
        assert_eq!(app.ctx.doc.rocket(), &before);
        assert_eq!(app.ctx.doc.revision(), revision);
    }

    let messages = {
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), size, scale::view(&app.ctx, &app.scale).unwrap());
        ui.click(id).unwrap();
        ui.tap_key(Named::Enter);
        ui.into_messages()
    };
    for message in messages {
        let _ = app.update(message);
    }
    assert!(app.scale.is_none());
    let expected = Quantity::Length.unit_for(app.ctx.settings.units).to_si(target.parse().unwrap());
    assert!((app.ctx.doc.rocket().length() - expected).abs() < 1e-12, "the result uses the full target ratio, not its four-decimal preview");
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
}

#[test]
fn a_chosen_unit_set_is_kept_in_the_settings_file_and_not_in_the_rocket() {
    use bowshock_ui::units::{Family, Quantity};
    let file = std::env::temp_dir().join(format!("bowshock_app_units_{}.json", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let (mut app, _) = app();
    app.ctx.settings_file = Some(file.clone());
    let rocket_before = app.ctx.doc.rocket().clone();

    let mixed = UnitSystem::MM_G_S.with(Family::Length, "in").with(Family::Mass, "kg");
    let _ = app.update(Message::Prefs(bowshock_chrome::prefs::Message::Units(mixed)));
    assert_eq!(app.ctx.settings.units.label(), "in · kg · s");
    // Lengths read in inches and masses in kilograms through the same set.
    assert_eq!(ui::with_unit(0.0762, Quantity::Length, app.ctx.settings.units), "3 in");
    assert_eq!(ui::with_unit(1.284, Quantity::Mass, app.ctx.settings.units), "1.284 kg");
    // The next launch reads the choice back; the document is untouched (not dirty from a display preference).
    assert_eq!(settings::Settings::load(Some(&file)).units, mixed);
    assert_eq!(app.ctx.doc.rocket(), &rocket_before);

    // A preset replaces it, and so does a project-wide chip choice (cleared when the set changes).
    bowshock_ui::units::set_unit_override(Quantity::Length, &Quantity::Length.units()[4]);
    let _ = app.update(Message::Prefs(bowshock_chrome::prefs::Message::Units(UnitSystem::M_KG_S)));
    assert_eq!(Quantity::Length.unit_for(app.ctx.settings.units).symbol, "m");
    assert_eq!(settings::Settings::load(Some(&file)).units, UnitSystem::M_KG_S);
    let _ = std::fs::remove_file(&file);
}

/// The vertices of the mesh on show in the ghost state, on `layer`.
fn ghost_on(app: &App, layer: f32) -> Vec<[f32; 3]> {
    app.viewport.mesh().vertices.iter().filter(|v| v.state == bowshock_app_core::render::scene::GHOST && v.layer == layer).map(|v| v.position).collect()
}

fn z_range(points: &[[f32; 3]]) -> (f32, f32) {
    points.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[2]), hi.max(p[2])))
}

#[test]
fn a_picked_up_tube_is_ghosted_with_its_fins_and_internals_where_a_drop_would_put_them() {
    use bowshock_app_core::render::solids::{LAYER_INTERNAL, LAYER_RADIAL};
    let (mut app, [_, tube, _]) = app();
    let fins = finned(&mut app, tube, 0.1);
    let bulkhead = app
        .ctx
        .doc
        .edit("Bulkhead", |r| r.attach_internal(tube, 0.05, bowshock_model::InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Solid))).unwrap());
    app.after_update();
    let before = app.ctx.doc.rocket().clone();
    let fin_vertices = app.viewport.mesh().vertices.iter().filter(|v| v.layer == LAYER_RADIAL).count();
    assert!(fin_vertices > 0 && ghost_on(&app, LAYER_RADIAL).is_empty());

    // Held at the node behind the transition (station 0.3): the fin set (0.1 behind the tube's fore face) and the bulkhead
    // (0.05 behind it) stand at 0.4 and 0.35, in the ghost state, not at their old stations.
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    vp(&mut app, Vp::SnapNode(Some(2)));
    app.after_update();
    let ghost_fins = ghost_on(&app, LAYER_RADIAL);
    assert_eq!(ghost_fins.len(), fin_vertices, "every copy of the fin set is drawn");
    let (lo, _) = z_range(&ghost_fins);
    assert!((lo - 0.4).abs() < 1e-4, "fins at the ghost's station: {lo}");
    let (lo, hi) = z_range(&ghost_on(&app, LAYER_INTERNAL));
    assert!(lo > 0.3499 && hi < 0.3561, "bulkhead at {lo}..{hi}");

    // Released there: the real parts land where the ghost showed them, relative to the tube as before.
    vp(&mut app, Vp::DropAxial);
    let rocket = app.ctx.doc.rocket();
    let (tube_at, fins_at) = (rocket.part_station(tube).unwrap(), rocket.radial_station(rocket.radial(fins).unwrap()).unwrap());
    assert!((tube_at - 0.3).abs() < 1e-9 && (fins_at - tube_at - 0.1).abs() < 1e-9);
    assert!((rocket.part_station(bulkhead).unwrap() - tube_at - 0.05).abs() < 1e-9);
    app.after_update();
    assert!(ghost_on(&app, LAYER_RADIAL).is_empty());

    // Esc puts everything back exactly.
    let _ = app.update(Message::Undo);
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    vp(&mut app, Vp::SnapNode(Some(2)));
    let _ = app.update(Message::Cancel);
    assert_eq!(app.ctx.doc.rocket(), &before);
}

#[test]
fn a_part_from_the_bin_is_ghosted_alone() {
    use bowshock_app_core::render::solids::{LAYER_INTERNAL, LAYER_RADIAL};
    let (mut app, _) = app();
    drag::start_axial(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 0, "Body tube", PartKind::BodyTube { length: 0.3, diameter: 0.1 });
    vp(&mut app, Vp::SnapNode(Some(3)));
    app.after_update();
    assert!(app.viewport.mesh().vertices.iter().any(|v| v.state == bowshock_app_core::render::scene::GHOST));
    assert!(ghost_on(&app, LAYER_RADIAL).is_empty() && ghost_on(&app, LAYER_INTERNAL).is_empty());
}

#[test]
fn a_picked_up_tube_pulled_free_follows_the_cursor_with_its_fins() {
    use bowshock_app_core::render::solids::LAYER_RADIAL;
    let (mut app, [_, tube, _]) = fitted();
    finned(&mut app, tube, 0.1);
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    let _ = app.update(Message::Cursor(Point::new(300.0, 100.0)));
    app.after_update();
    let near = ghost_on(&app, LAYER_RADIAL);
    assert!(!near.is_empty(), "the fins are in hand");
    let _ = app.update(Message::Cursor(Point::new(600.0, 100.0)));
    app.after_update();
    let far = ghost_on(&app, LAYER_RADIAL);
    assert_eq!(near.len(), far.len());
    assert!(near.iter().zip(&far).any(|(a, b)| a != b), "the ghost moved with the cursor");
    // Snapped to a node it is drawn there instead, and the free ghost is gone.
    vp(&mut app, Vp::SnapNode(Some(2)));
    app.after_update();
    assert_eq!(ghost_on(&app, LAYER_RADIAL).len(), near.len());
}

fn preset_row(index: usize) -> parts_bin::RowId {
    parts_bin::RowId::new(parts_bin::Category::Presets, index)
}

#[test]
fn a_preset_tile_pressed_moved_and_dropped_adds_its_parts_at_the_drop_in_one_undo_step() {
    let (mut app, _) = app();
    let before = app.ctx.doc.rocket().clone();
    // The fin can: a body tube with three fins.
    let _ = app.update(Message::Cursor(Point::new(100.0, 700.0)));
    let _ = app.update(Message::PartsBin(parts_bin::Message::RowPress(preset_row(0))));
    assert!(!app.drag.in_hand(), "a press alone is not a carry");
    let _ = app.update(Message::Cursor(Point::new(300.0, 400.0)));
    assert!(app.drag.instance.as_ref().is_some_and(|c| c.loose && c.moving.is_none()) && app.drag.axial.is_some(), "the preset's parts are in hand");
    // Dropped between the nose cone and the tube.
    vp(&mut app, Vp::SnapNode(Some(1)));
    vp(&mut app, Vp::DropAxial);
    assert!(!app.drag.in_hand());
    let r = app.ctx.doc.rocket();
    assert_eq!((r.parts().len(), r.radials().len(), r.instances().len(), r.assemblies().len()), (4, 1, 0, 0), "plain parts, no assembly left behind");
    assert_eq!(r.radials()[0].count, 3);
    let added = r.radials()[0].parent;
    assert_eq!(r.parts().iter().position(|p| p.id == added), Some(1), "at the drop position");
    assert_eq!(app.ctx.selection, Selection::Part(added));
    assert_eq!(app.ctx.doc.undo_label(), Some("Add 3-fin can"));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);

    // Esc, or a release over nothing, puts everything back.
    let _ = app.update(Message::PartsBin(parts_bin::Message::RowPress(preset_row(0))));
    let _ = app.update(Message::Cursor(Point::new(300.0, 500.0)));
    assert!(app.drag.in_hand());
    let _ = app.update(Message::Cancel);
    assert!(!app.drag.in_hand() && app.ctx.doc.rocket() == &before);

    // A click without a drag still adds it, at the aft end.
    let _ = app.update(Message::PartsBin(parts_bin::Message::RowPress(preset_row(0))));
    let _ = app.update(Message::Released);
    assert!(!app.drag.in_hand());
    assert_eq!((app.ctx.doc.rocket().parts().len(), app.ctx.doc.rocket().radials().len()), (4, 1));
}

/// The body tube of the fixture carrying fins and a bulkhead, for the copy drags.
fn dressed_tube(app: &mut App, tube: PartId) -> (PartId, PartId) {
    let fins = finned(app, tube, 0.1);
    let bulkhead = app
        .ctx
        .doc
        .edit("Bulkhead", |r| r.attach_internal(tube, 0.05, bowshock_model::InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Solid))).unwrap());
    app.after_update();
    (fins, bulkhead)
}

#[test]
fn a_ctrl_dragged_tube_leaves_the_original_and_lands_a_copy_with_what_it_carries_as_one_undo_step() {
    let (mut app, [nose, tube, transition]) = app();
    let (fins, bulkhead) = dressed_tube(&mut app, tube);
    let before = app.ctx.doc.rocket().clone();

    vp(&mut app, Vp::GrabCopy(Pick::Axial(tube)));
    // The original never leaves the rocket while the copy is in hand.
    assert_eq!(app.ctx.doc.rocket().parts().len(), 3);
    assert!(app.ctx.doc.rocket().radial(fins).is_some() && app.ctx.doc.rocket().internal(bulkhead).is_some());
    vp(&mut app, Vp::SnapNode(Some(3)));
    vp(&mut app, Vp::DropAxial);

    let rocket = app.ctx.doc.rocket();
    let ids: Vec<_> = rocket.parts().iter().map(|p| p.id).collect();
    assert_eq!(ids[..3], [nose, tube, transition]);
    let copy = ids[3];
    assert!(matches!(rocket.parts()[3].kind, PartKind::BodyTube { length, .. } if length == 0.5));
    assert_eq!(rocket.radials().iter().filter(|r| r.parent == copy).count(), 1);
    assert_eq!(rocket.internals().iter().filter(|i| i.parent == copy).count(), 1);
    // The original keeps its own.
    assert_eq!(rocket.radials().iter().filter(|r| r.parent == tube).map(|r| r.id).collect::<Vec<_>>(), [fins]);
    assert_eq!(rocket.internals().iter().filter(|i| i.parent == tube).map(|i| i.id).collect::<Vec<_>>(), [bulkhead]);
    let mut all = rocket.ids();
    let n = all.len();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), n, "every id is fresh");
    assert_eq!(app.ctx.selection, Selection::Part(copy));
    assert_eq!(app.ctx.doc.undo_label(), Some("Copy body tube"));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
}

#[test]
fn a_ctrl_dragged_fin_set_lands_a_copy_on_another_tube_and_the_original_stays() {
    let (mut app, [_, tube, transition]) = app();
    let fins = finned(&mut app, tube, 0.1);
    let before = app.ctx.doc.rocket().clone();
    vp(&mut app, Vp::GrabCopy(Pick::Radial { id: fins, instance: 0 }));
    assert!(app.ctx.doc.rocket().radial(fins).is_some());
    vp(&mut app, Vp::Surface(Some(target(transition, 0.0, 2.0)), false));
    vp(&mut app, Vp::DropRadial);
    let rocket = app.ctx.doc.rocket();
    assert_eq!(rocket.radial(fins).map(|r| (r.parent, r.offset)), Some((tube, 0.1)));
    let copy = rocket.radials().iter().find(|r| r.id != fins && r.kind.is_fin()).expect("the copy");
    assert_eq!((copy.parent, copy.angle, copy.count), (transition, 2.0, 3));
    assert_eq!(app.ctx.selection, Selection::Part(copy.id));
    assert_eq!(app.ctx.doc.undo_label(), Some("Copy fin set"));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
}

#[test]
fn a_ctrl_dragged_internal_part_leaves_the_original_and_lands_a_copy_in_the_next_body_part() {
    let (mut app, [_, tube, transition]) = app();
    let (_, bulkhead) = dressed_tube(&mut app, tube);
    let before = app.ctx.doc.rocket().clone();
    vp(&mut app, Vp::Edit(Edit::CarryCopy(bulkhead)));
    vp(&mut app, Vp::Edit(Edit::Place(bulkhead, transition, 0.02)));
    vp(&mut app, Vp::Edit(Edit::End));
    let rocket = app.ctx.doc.rocket();
    assert_eq!(rocket.internal(bulkhead).map(|p| (p.parent, p.offset)), Some((tube, 0.05)));
    let copy = rocket.internals().iter().find(|p| p.id != bulkhead).expect("the copy");
    assert_eq!((copy.parent, copy.offset), (transition, 0.02));
    assert_eq!(app.ctx.doc.undo_label(), Some("Copy bulkhead"));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
}

#[test]
fn a_ctrl_dragged_copy_is_parked_off_the_rocket_and_cancelled_changes_nothing() {
    let (mut app, [_, tube, _]) = app();
    let (fins, bulkhead) = dressed_tube(&mut app, tube);
    let before = app.ctx.doc.rocket().clone();
    let undo = app.ctx.doc.undo_label().map(str::to_string);

    // An axial copy with no node under it is parked as a ghost; the original stays as it was.
    vp(&mut app, Vp::GrabCopy(Pick::Axial(tube)));
    vp(&mut app, Vp::SnapNode(None));
    vp(&mut app, Vp::DropAxial);
    let r = app.ctx.doc.rocket();
    assert_eq!((r.parts(), r.radials(), r.internals(), r.parked().len()), (before.parts(), before.radials(), before.internals(), 1));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
    // A radial copy pulled free over empty space is parked too (the original is not touched).
    vp(&mut app, Vp::GrabCopy(Pick::Radial { id: fins, instance: 0 }));
    vp(&mut app, Vp::Surface(None, true));
    assert_eq!(app.drag.landing(), Some(drag::Landing::Parked));
    vp(&mut app, Vp::DropRadial);
    let r = app.ctx.doc.rocket();
    assert_eq!((r.radials(), r.parked().len()), (before.radials(), 1));
    assert!(app.ctx.notice.as_ref().is_some_and(|(text, _)| text.starts_with("Parked a copy of")), "{:?}", app.ctx.notice);
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
    // An internal copy carried and put back by Esc, or dropped on the bin: the original survives both.
    vp(&mut app, Vp::Edit(Edit::CarryCopy(bulkhead)));
    let _ = app.update(Message::Cancel);
    assert_eq!(app.ctx.doc.rocket(), &before);
    vp(&mut app, Vp::GrabCopy(Pick::Axial(tube)));
    vp(&mut app, Vp::SnapNode(Some(3)));
    let _ = app.update(Message::Cancel);
    assert_eq!(app.ctx.doc.rocket(), &before);
    assert_eq!(app.ctx.doc.undo_label().map(str::to_string), undo);
    assert!(!app.drag.copy);
}

#[test]
fn a_plain_drag_still_moves_the_part() {
    let (mut app, [nose, tube, transition]) = app();
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    vp(&mut app, Vp::SnapNode(Some(2)));
    vp(&mut app, Vp::DropAxial);
    let ids: Vec<_> = app.ctx.doc.rocket().parts().iter().map(|p| p.id).collect();
    assert_eq!(ids, [nose, transition, tube]);
    assert_eq!(app.ctx.doc.undo_label(), Some("Move part"));
}

#[test]
fn a_ctrl_dragged_fin_can_copies_its_motor_mount_with_the_motors_of_every_configuration() {
    let mut app = App::with_example();
    let mount = app.ctx.doc.rocket().internals().iter().find(|p| p.kind.is_motor_mount()).map(|p| p.id).expect("the example has a motor mount");
    // A second configuration with another motor in it, drilled to a shorter delay.
    app.ctx.doc.edit("Second configuration", |r| {
        let config = r.add_configuration("Bigger");
        r.set_motor(config, mount, Some(bowshock_model::MotorRef::new("I284W", "Aerotech"))).unwrap();
        r.set_motor_delay(config, mount, 10.0).unwrap();
        r.set_motor_shipped(config, mount, Some(14.0)).unwrap();
    });
    app.after_update();
    let rocket = app.ctx.doc.rocket().clone();
    let tube = rocket.internal(mount).unwrap().parent;
    assert!(rocket.configurations().len() > 1);
    let nodes = rocket.parts().len();
    vp(&mut app, Vp::GrabCopy(Pick::Axial(tube)));
    vp(&mut app, Vp::SnapNode(Some(nodes)));
    vp(&mut app, Vp::DropAxial);
    let after = app.ctx.doc.rocket();
    assert_eq!(after.parts().len(), nodes + 1);
    let copy = after.internals().iter().find(|p| p.kind.is_motor_mount() && p.id != mount).expect("the copy's mount");
    assert!(copy.parent != tube);
    for config in after.configurations() {
        let (old, new) = (config.slot(mount), config.slot(copy.id));
        assert!(old.is_some());
        assert_eq!(old.map(|s| (&s.motor, s.delay, s.shipped)), new.map(|s| (&s.motor, s.delay, s.shipped)), "{}", config.display_name());
    }
    let active = after.active_configuration();
    assert_eq!(active.slot(copy.id).and_then(|s| s.motor.as_ref()).map(|m| m.designation.as_str()), Some("H128W"));
    assert_eq!(active.slot(copy.id).map(|s| s.delay), Some(8.0));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &rocket);
}
