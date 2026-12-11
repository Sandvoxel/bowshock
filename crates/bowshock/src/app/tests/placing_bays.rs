//! Bulkheads, avionics bays and couplers dropped at joints, and the disc and bay inspector sections.

use super::placing::{bulkhead, TUBE};
use super::*;
use bowshock_build::build::BuildCtx;
use bowshock_model::{Bay, Dim, InternalKind};

fn bulkhead_row() -> parts_bin::RowId {
    let index = parts_bin::structure_catalogue().iter().position(|(n, _)| *n == parts_bin::items::BULKHEAD_NAME).unwrap();
    parts_bin::RowId::new(parts_bin::Category::Internal, index)
}

#[test]
fn a_bulkhead_near_a_coupler_end_lands_flush_inside_it_and_steps_there_by_itself() {
    use parts_bin::items;
    let (mut app, [_, tube, _]) = app();
    // A second tube behind the first: the joint is at station 0.7.
    assert!(drag::place(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 2, TUBE));
    let aft_tube = app.ctx.doc.rocket().parts()[2].id;
    let kind = parts_bin::structure_catalogue()[bulkhead_row().index].1.clone();
    // The one tile is there without a coupler, and with none near the part lands where the cursor is.
    assert!(app.parts_bin.row_unavailable(bulkhead_row(), &app.ctx).is_none());
    assert!(items::coupler_end_landing(app.ctx.doc.rocket(), &kind, 0.7).is_none());

    // A coupler straddling the joint (stations 0.6238 to 0.7762), 2 mm wall, so a bore of 94 mm.
    let coupler = app.ctx.doc.edit("Coupler", |r| {
        r.attach_internal(tube, 0.45, InternalKind::Coupler { outer_diameter: Some(0.098), thickness: 0.002, length: 0.1524, bay: None }).unwrap()
    });
    let (cf, ca) = app.ctx.doc.rocket().part_span(coupler).unwrap();
    assert!((cf - 0.6238).abs() < 1e-9 && (ca - 0.7762).abs() < 1e-9, "{cf} {ca}");
    let t = 0.00635;
    // Far from the coupler's ends, mid-coupler, nowhere special. Near its fore end and its aft end: flush inside each, in the tube that
    // end is in.
    assert!(items::coupler_end_landing(app.ctx.doc.rocket(), &kind, 0.4).is_none());
    assert!(items::coupler_end_landing(app.ctx.doc.rocket(), &kind, 0.7).is_none());
    let (parent, fore) = items::coupler_end_landing(app.ctx.doc.rocket(), &kind, 0.63).unwrap();
    assert_eq!(parent, tube);
    assert!((fore - (cf - 0.2)).abs() < 1e-9, "fore end at {fore}");
    let (aft_parent, aft) = items::coupler_end_landing(app.ctx.doc.rocket(), &kind, 0.77).unwrap();
    assert_eq!(aft_parent, aft_tube);
    assert!((aft - (ca - t - 0.7)).abs() < 1e-9, "aft end at {aft}");

    // Carried and dropped at the aft end: one part, stepped against the coupler.
    drag::start_internal(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), Some(bulkhead_row().index), items::BULKHEAD_NAME, kind.clone());
    app.drag.internal.as_mut().unwrap().target = Some(drag::InternalTarget { parent: aft_parent, offset: aft });
    drag::finish_internal(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), true);
    let r = app.ctx.doc.rocket();
    let id = r.internals().iter().find(|p| matches!(p.kind, InternalKind::Bulkhead(_))).expect("a bulkhead").id;
    // The body fills the coupler's bore flush inside its end; the cap, at the coupler's outer diameter, is against the outside of it.
    let (f, a) = r.part_span(id).unwrap();
    assert!((a - ca).abs() < 1e-9 && (f - (ca - t)).abs() < 1e-9, "{f} {a}");
    assert!((r.resolved(id).unwrap().outer_diameter - 0.094).abs() < 1e-9);
    let pieces = r.bulkhead_pieces(id);
    assert_eq!(pieces.len(), 2);
    assert!((pieces[1].diameter - 0.098).abs() < 1e-9 && (pieces[1].length() - 0.0032).abs() < 1e-9);
    assert!((r.bulkhead_span(id).unwrap().1 - (ca + 0.0032)).abs() < 1e-9);
    assert!(r.instance_of(id).is_none(), "not grouped: a bulkhead is one part");
    assert_eq!(r.internal_label(id).as_deref(), Some("Bulkhead"));
    // Moved off the end it is a plain disc again.
    let mid = app.ctx.doc.edit("Move", |r| r.move_internal(id, aft_parent, aft - 0.05).is_ok());
    assert!(mid && app.ctx.doc.rocket().bulkhead_step(id).is_none());

    // A click with the coupler selected takes the free fore end; the second is numbered.
    app.ctx.selection = Selection::Part(coupler);
    let id = items::attach_internal(&mut app.ctx, items::BULKHEAD_NAME, kind).unwrap();
    let r = app.ctx.doc.rocket();
    assert!((r.part_station(id).unwrap() - cf).abs() < 1e-9);
    assert!(r.bulkhead_step(id).is_some_and(|s| s.outward == bowshock_model::Face::Fore));
    assert_eq!(r.internal(id).unwrap().display_name(), "Bulkhead 2");
}

#[test]
fn a_bulkhead_dropped_clicked_or_snapped_on_a_motor_mounts_fore_end_is_a_cup() {
    use parts_bin::items;
    let (mut app, [_, tube, _]) = app();
    let mount = app.ctx.doc.edit("Mount", |r| {
        r.attach_internal(tube, 0.2, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 })
            .unwrap()
    });
    let kind = parts_bin::structure_catalogue()[bulkhead_row().index].1.clone();
    let t = kind.extent();
    let (tube_at, mount_at) = (app.ctx.doc.rocket().part_station(tube).unwrap(), app.ctx.doc.rocket().part_station(mount).unwrap());
    // Near the mount's fore end the carried bulkhead lands with its aft face on it; farther off it lands where the cursor is.
    let (parent, offset) = items::end_landing(app.ctx.doc.rocket(), &kind, mount_at - t / 2.0 + 0.01).expect("on the mount's fore end");
    assert_eq!(parent, tube);
    assert!((tube_at + offset + t - mount_at).abs() < 1e-9);
    assert!(items::end_landing(app.ctx.doc.rocket(), &kind, mount_at - 0.1).is_none());
    assert!(items::end_landing(app.ctx.doc.rocket(), &structure_motor_mount(), mount_at - t / 2.0).is_none(), "only a bulkhead caps");

    // Dropped there: one part, a cup over the mount, its top as wide as the tube's bore, sides in to the mount's outer diameter.
    drag::start_internal(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), Some(bulkhead_row().index), items::BULKHEAD_NAME, kind.clone());
    app.drag.internal.as_mut().unwrap().target = Some(drag::InternalTarget { parent, offset });
    drag::finish_internal(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), true);
    let r = app.ctx.doc.rocket();
    let id = r.internals().iter().find(|p| matches!(p.kind, InternalKind::Bulkhead(_))).expect("a bulkhead").id;
    let cup = r.bulkhead_cup(id).expect("a cup by itself");
    assert_eq!((cup.mount, r.internal_label(id).as_deref()), (mount, Some("Cup")));
    assert!((r.part_span(id).unwrap().1 - mount_at).abs() < 1e-9);
    assert!((cup.depth - 0.054).abs() < 1e-12 && r.resolved(id).unwrap().inner_diameter == 0.0);
    assert_eq!(r.bulkhead_pieces(id)[1].kind, bowshock_model::PieceKind::Wall);
    // Moved off the end it is a plain disc again.
    assert!(app.ctx.doc.edit("Move", |r| r.move_internal(id, tube, offset - 0.05).is_ok()));
    assert!(app.ctx.doc.rocket().bulkhead_cup(id).is_none() && app.ctx.doc.rocket().internal_label(id).as_deref() == Some("Bulkhead"));
    app.ctx.doc.edit("Back", |r| r.move_internal(id, tube, offset).is_ok());

    // A click with the mount selected caps it as well, once: the end is taken, the second goes where a click puts it by default.
    app.ctx.doc.edit("Remove", |r| r.remove_internal(id).is_some());
    app.ctx.selection = Selection::Part(mount);
    let first = items::attach_internal(&mut app.ctx, items::BULKHEAD_NAME, kind.clone()).unwrap();
    assert_eq!(app.ctx.doc.rocket().bulkhead_cup(first).map(|c| c.mount), Some(mount));
    app.ctx.selection = Selection::Part(mount);
    let second = items::attach_internal(&mut app.ctx, items::BULKHEAD_NAME, kind).unwrap();
    assert!(app.ctx.doc.rocket().bulkhead_cup(second).is_none() || second == first);
    assert_eq!(app.ctx.doc.rocket().bulkhead_cup(first).map(|c| c.mount), Some(mount));
}

fn structure_motor_mount() -> InternalKind {
    parts_bin::structure_catalogue()[0].1.clone()
}

const BAND: PartKind = PartKind::BodyTube { length: parts_bin::items::BAY_BAND, diameter: 0.0762 };

fn bay_row() -> parts_bin::RowId {
    parts_bin::RowId::new(parts_bin::Category::Airframe, parts_bin::items::airframe_row(parts_bin::items::BAY_NAME))
}

#[test]
fn an_avionics_bay_dropped_at_a_joint_is_a_band_and_one_centred_bay_coupler() {
    use parts_bin::items;
    let (mut app, [_, tube, _]) = app();
    // Two more tubes: the bay goes between them, node 3 (the joint of the second tube and the third).
    assert!(drag::place(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 2, TUBE));
    assert!(drag::place(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 3, TUBE));
    let joint = app.ctx.doc.rocket().stations()[3];
    assert!(app.parts_bin.row_unavailable(bay_row(), &app.ctx).is_none());
    assert!(drag::place_bay(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 3, BAND));
    let r = app.ctx.doc.rocket();
    let band = r.parts()[3].clone();
    // 25.4 mm long at the drop, matched to the 100 mm airframe, named.
    assert!((band.kind.length() - 0.0254).abs() < 1e-12 && (band.kind.fore_diameter() - 0.1).abs() < 1e-12);
    assert!((r.stations()[3] - joint).abs() < 1e-12);
    assert_eq!(band.display_name(), "Switch band");
    let coupler = r.internals().iter().find(|p| p.display_name() == "Avionics bay").expect("a coupler").clone();
    // Centred on the band, a body diameter (0.1) of shoulder each side, as wide as the airframe's bore.
    let (cf, ca) = r.part_span(coupler.id).unwrap();
    assert!((cf - (joint - 0.1)).abs() < 1e-9 && (ca - (joint + 0.0254 + 0.1)).abs() < 1e-9, "{cf} {ca}");
    assert!(matches!(coupler.kind, InternalKind::Coupler { length, .. } if (length - 0.2254).abs() < 1e-9));
    let bore = r.parts()[2].inner_diameter_at(0.0);
    assert!((r.resolved(coupler.id).unwrap().outer_diameter - bore).abs() < 1e-9);
    // The closures are the bay's own, not parts: one coupler, both ends closed, and nothing else inside the airframe.
    assert_eq!(r.bay(coupler.id), Some(&Bay::default_for(r.resolved(coupler.id).unwrap().inner_diameter)));
    assert_eq!(parts_bin::items::BayPreset::of(r.bay(coupler.id).expect("a bay")), Some(parts_bin::items::BayPreset::Both));
    assert!(r.internals().iter().all(|p| matches!(p.kind, InternalKind::Coupler { .. })), "no bulkhead parts");
    assert_eq!(r.internals().len(), 1);
    // No assembly locks it: the coupler is the band's internal part, and the band is selected.
    assert!(r.instance_of(band.id).is_none() && r.instance_of(coupler.id).is_none());
    assert_eq!(app.ctx.selection, Selection::Part(band.id));
    // A second one is numbered.
    let _ = (tube, items::BAY_NAME);
    assert!(drag::place_bay(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 2, BAND));
    let r = app.ctx.doc.rocket();
    assert!(r.internals().iter().any(|p| p.display_name() == "Avionics bay 2"));
    assert!(r.parts().iter().any(|p| p.display_name() == "Switch band 2"));
}

#[test]
fn an_avionics_bay_at_the_end_of_the_stack_works_and_a_click_selects_it() {
    use parts_bin::items;
    let (mut app, _) = app();
    let n = app.ctx.doc.rocket().parts().len();
    app.ctx.selection = Selection::None;
    let id = items::attach_axial(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), items::BAY_NAME, BAND).expect("placed");
    let r = app.ctx.doc.rocket();
    assert_eq!(r.parts().len(), n + 1);
    assert_eq!(r.parts().last().unwrap().id, id);
    assert!(r.instance_of(id).is_none());
    assert_eq!(app.ctx.selection, Selection::Part(id));
    // The coupler reaches past the rocket's end, and is still the one bay coupler with both ends closed.
    assert_eq!(r.internals().len(), 1);
    assert!(r.bay(r.bay_in(id).unwrap()).is_some());
}

#[test]
fn the_avionics_bay_needs_a_body_tube() {
    let mut app = App::new();
    // An empty rocket has nowhere to put it at all.
    assert!(app.parts_bin.row_unavailable(bay_row(), &app.ctx).is_some());
    drag::place(
        &mut BuildCtx::new(&mut app.ctx, &mut app.drag),
        0,
        PartKind::NoseCone { shape: NoseShape::Conical, length: 0.2, diameter: 0.1, tip_radius: 0.0 },
    );
    assert_eq!(app.parts_bin.row_unavailable(bay_row(), &app.ctx).as_deref(), Some(parts_bin::items::BAY_NEEDS_TUBE));
}

fn nose_app(shape: NoseShape) -> (App, [PartId; 2]) {
    let mut app = App::new();
    drag::place(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 0, PartKind::NoseCone { shape, length: 0.2, diameter: 0.1, tip_radius: 0.0 });
    drag::place(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 1, TUBE);
    app.after_update();
    let ids = [0, 1].map(|i| app.ctx.doc.rocket().parts()[i].id);
    (app, ids)
}

fn tube_coupler() -> (&'static str, InternalKind) {
    parts_bin::airframe_items()
        .into_iter()
        .find_map(|i| match i {
            parts_bin::items::Item::Internal(n, k) if n == parts_bin::items::COUPLER_NAME => Some((n, k)),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_coupler_at_the_nose_joint_reaches_a_body_diameter_into_the_tube_and_as_deep_into_the_nose_as_its_bore_allows() {
    for shape in [NoseShape::TangentOgive, NoseShape::Conical] {
        let (mut app, [nose, tube]) = nose_app(shape);
        // A thin-walled nose, so its bore at the base is wider than the coupler.
        app.ctx.doc.edit("Wall", |r| r.set_dim(nose, Dim::Wall, 0.0005));
        app.ctx.selection = Selection::Part(tube);
        let (name, kind) = tube_coupler();
        let id = parts_bin::items::attach_internal(&mut app.ctx, name, kind).unwrap();
        let r = app.ctx.doc.rocket();
        let outer = r.resolved(id).unwrap().outer_diameter;
        let n = r.part(nose).unwrap();
        // Where the nose's bore is as wide as the coupler, measured from the nose's base: the coupler stops 2 mm short of it.
        let (fore, aft) = r.part_span(id).unwrap();
        let joint = 0.2;
        let reach = joint - fore;
        assert!((aft - (joint + 0.1)).abs() < 1e-9, "{shape:?}: tube side {}", aft - joint);
        assert!((n.inner_diameter_at(joint - reach - 0.002) - outer).abs() < 1e-6, "{shape:?}: {reach}");
        assert!(matches!(r.internal(id).unwrap().kind, InternalKind::Coupler { length, .. } if (length - (0.1 + reach)).abs() < 1e-9));
        assert!(reach > 0.0 && reach < 0.2);
    }
}

#[test]
fn a_coupler_at_a_tube_tube_joint_keeps_its_default_length() {
    let (mut app, [_, _, _]) = app();
    assert!(drag::place(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 2, TUBE));
    let second = app.ctx.doc.rocket().parts()[2].id;
    app.ctx.selection = Selection::Part(second);
    let (name, kind) = tube_coupler();
    let id = parts_bin::items::attach_internal(&mut app.ctx, name, kind).unwrap();
    assert!(matches!(app.ctx.doc.rocket().internal(id).unwrap().kind, InternalKind::Coupler { length, .. } if (length - 0.1524).abs() < 1e-12));
}

#[test]
fn a_coupler_at_a_shouldered_noses_joint_is_left_at_its_length() {
    let (mut app, [nose, tube]) = nose_app(NoseShape::Conical);
    app.ctx.doc.edit("Shoulder", |r| r.set_dim(nose, Dim::ShoulderLength, 0.03));
    app.ctx.selection = Selection::Part(tube);
    let (name, kind) = tube_coupler();
    let id = parts_bin::items::attach_internal(&mut app.ctx, name, kind).unwrap();
    assert!(matches!(app.ctx.doc.rocket().internal(id).unwrap().kind, InternalKind::Coupler { length, .. } if (length - 0.1524).abs() < 1e-12));
}

#[test]
fn an_avionics_bay_dropped_at_the_nose_joint_is_one_aft_only_bay_coupler_without_a_band() {
    use parts_bin::items::{self, BayPreset};
    let (mut app, [nose, tube]) = nose_app(NoseShape::Conical);
    app.ctx.doc.edit("Wall", |r| r.set_dim(nose, Dim::Wall, 0.0005));
    app.ctx.selection = Selection::None;
    let parts = app.ctx.doc.rocket().parts().len();
    assert!(drag::place_bay(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 1, BAND));
    let r = app.ctx.doc.rocket();
    // No switch band: the airframe is as it was, and the bay coupler is the only new part.
    assert_eq!(r.parts().len(), parts);
    assert_eq!(r.internals().len(), 1);
    let coupler = r.internals()[0].clone();
    assert_eq!(coupler.parent, tube);
    assert_eq!(BayPreset::of(r.bay(coupler.id).unwrap()), Some(BayPreset::Aft));
    assert!(!r.bay(coupler.id).unwrap().fore.closed);
    // Sized for the joint like the plain coupler: a body diameter into the tube, into the nose as its bore allows.
    let (fore, aft) = r.part_span(coupler.id).unwrap();
    let joint = r.stations()[1];
    assert!(fore < joint - 1e-3 && (aft - (joint + 0.1)).abs() < 1e-9, "{fore} {aft}");
    // Named "Avionics bay", not an assembly (its settings stay editable), selected.
    assert_eq!(coupler.display_name(), items::BAY_NAME);
    assert!(r.instance_of(coupler.id).is_none());
    assert_eq!(app.ctx.selection, Selection::Part(coupler.id));
}

#[test]
fn an_avionics_bay_at_a_shouldered_nose_joint_goes_inside_the_shoulder() {
    use parts_bin::items::{self, BayPreset};
    let (mut app, [nose, tube]) = nose_app(NoseShape::Conical);
    app.ctx.doc.edit("Wall", |r| r.set_dim(nose, Dim::Wall, 0.0005));
    app.ctx.doc.edit("Shoulder", |r| r.set_dim(nose, Dim::ShoulderLength, 0.05));
    app.ctx.selection = Selection::None;
    let parts = app.ctx.doc.rocket().parts().len();
    assert!(drag::place_bay(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 1, BAND));
    let r = app.ctx.doc.rocket();
    // No switch band: the bay coupler alone, on the tube, aft end closed, named and selected as at a shoulderless nose.
    assert_eq!(r.parts().len(), parts);
    assert_eq!(r.internals().len(), 1);
    let coupler = r.internals()[0].clone();
    assert_eq!((coupler.parent, coupler.display_name()), (tube, items::BAY_NAME.to_string()));
    assert_eq!(BayPreset::of(r.bay(coupler.id).unwrap()), Some(BayPreset::Aft));
    assert_eq!(app.ctx.selection, Selection::Part(coupler.id));
    // As wide as the shoulder's bore, so it sits inside the shoulder's wall.
    let shoulder = r.shoulder(nose, true).unwrap();
    let bore = r.shoulder_diameter(nose, true).unwrap() - 2.0 * shoulder.thickness;
    assert!((r.resolved(coupler.id).unwrap().outer_diameter - bore).abs() < 1e-12);
    // Its aft closure, cap and all, is flush with the shoulder's end; its fore end reaches into the nose.
    let (fore, aft) = r.part_span(coupler.id).unwrap();
    let joint = r.stations()[1];
    assert!((aft + coupler.kind.bay_cap(bowshock_model::Face::Aft) - (joint + 0.05)).abs() < 1e-9, "{aft}");
    assert!(fore < joint - 1e-3, "{fore}");
    assert_eq!(r.shoulder_housing(coupler.id), Some(nose));
    // Joints and ejection work as for any bay at the nose joint: the joint is not coupled, the tube is an avionics bay, and the gas
    // of a charge behind it starts at the shoulder's end and pushes the shoulder (with the bay in it) out of the tube.
    assert!(!r.recovery_joints()[0].coupled, "a bay's joints are never coupled");
    let compartment = r.ejection_compartment(tube).expect("a compartment behind the nose joint");
    assert!(!compartment.fore && (compartment.start - (joint + 0.05)).abs() < 1e-9 && (compartment.stroke - 0.05).abs() < 1e-9, "{compartment:?}");
    // One undo step takes it away.
    let _ = app.update(Message::Undo);
    assert!(app.ctx.doc.rocket().internals().is_empty());
}

#[test]
fn an_avionics_bay_at_a_nose_joint_with_a_solid_shoulder_stays_a_band_bay() {
    let (mut app, [nose, _]) = nose_app(NoseShape::Conical);
    app.ctx.doc.edit("Shoulder", |r| {
        r.set_dim(nose, Dim::ShoulderLength, 0.03);
        r.set_dim(nose, Dim::ShoulderThickness, 1.0)
    });
    let parts = app.ctx.doc.rocket().parts().len();
    assert!(drag::place_bay(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 1, BAND));
    assert_eq!(app.ctx.doc.rocket().parts().len(), parts + 1, "no bore to put a bay in: a switch band takes it");
}

#[test]
fn a_bay_end_left_open_to_an_ejection_charge_is_an_issue_until_closed_or_switched_off() {
    use bowshock_app_core::checks::{Checks, Id};
    use parts_bin::items::BayPreset;
    let (mut app, [nose, tube]) = nose_app(NoseShape::Conical);
    app.ctx.doc.edit("Wall", |r| r.set_dim(nose, Dim::Wall, 0.0005));
    app.ctx.doc.edit("Shoulder", |r| r.set_dim(nose, Dim::ShoulderLength, 0.05));
    assert!(drag::place_bay(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 1, BAND));
    let bay = app.ctx.doc.rocket().internals()[0].id;
    app.ctx.doc.edit("Charge", |r| r.attach_internal(tube, 0.15, InternalKind::EjectionCharge { setup: Default::default() }).unwrap());
    let issue = |app: &mut App| {
        app.after_update();
        app.ctx.physics.issues().find(|w| w.message.contains("open aft end facing")).map(|w| (w.part, w.message.clone()))
    };
    // The nose bay's aft end is closed and its open fore end faces the nose cone: nothing to say.
    assert_eq!(issue(&mut app), None);
    // Open its aft end, which faces the compartment the charge fires into.
    app.ctx.doc.edit("Bay", |r| r.set_bay(bay, BayPreset::Fore.apply(r.bay(bay).unwrap().clone())));
    let (part, message) = issue(&mut app).expect("the aft end is open to the charge");
    assert_eq!(part, Some(bay));
    assert!(message.starts_with("Avionics bay has an open aft end facing"), "{message}");
    // Switched off in Preferences > Checks, the line goes.
    let mut checks = Checks::default();
    checks.set_on(Id::BayOpenEnd, false);
    app.ctx.set_checks(checks);
    assert_eq!(issue(&mut app), None);
}

#[test]
fn the_bay_presets_and_field_edits_change_the_model_and_undo_in_one_step() {
    use bowshock_build::build::inspector::bay::BayEdit;
    use parts_bin::items::BayPreset;
    let (mut app, _) = app();
    app.ctx.selection = Selection::None;
    parts_bin::items::attach_axial(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), parts_bin::items::BAY_NAME, BAND).expect("placed");
    let coupler = app.ctx.doc.rocket().internals()[0].id;
    app.ctx.selection = Selection::Part(coupler);
    let bay = |app: &App| app.ctx.doc.rocket().bay(coupler).cloned().unwrap();
    let both = bay(&app);
    let _ = app.update(Message::Inspector(inspector::Message::Bay(BayEdit::Preset(BayPreset::Aft))));
    assert!(!bay(&app).fore.closed);
    assert_eq!(bay(&app).aft, both.aft);
    let _ = app.update(Message::Inspector(inspector::Message::Bay(BayEdit::Preset(BayPreset::Fore))));
    assert_eq!((bay(&app).fore, bay(&app).aft.closed), (both.fore, false));
    let _ = app.update(Message::Undo);
    assert_eq!(BayPreset::of(&bay(&app)), Some(BayPreset::Aft), "one preset, one step");
    let _ = app.update(Message::Undo);
    assert_eq!(bay(&app), both);
    // A scrubbed field edit is one step too.
    for v in [0.007, 0.008, 0.009] {
        let _ = app.update(Message::Inspector(inspector::Message::Edit(inspector::Field::Dim(Dim::BayAftThickness), v, true)));
    }
    let _ = app.update(Message::Inspector(inspector::Message::Edit(inspector::Field::Dim(Dim::BayAftThickness), 0.009, false)));
    assert!((bay(&app).aft.disc.thickness - 0.009).abs() < 1e-12);
    let _ = app.update(Message::Undo);
    assert_eq!(bay(&app), both);
    // A plain coupler and back.
    let _ = app.update(Message::Inspector(inspector::Message::Bay(BayEdit::Plain)));
    assert!(app.ctx.doc.rocket().bay(coupler).is_none());
    let _ = app.update(Message::Inspector(inspector::Message::Bay(BayEdit::Make)));
    assert_eq!(bay(&app).fore, both.fore);
}

#[test]
fn the_switch_band_shows_and_edits_its_bay() {
    use bowshock_build::build::inspector::bay::BayEdit;
    use parts_bin::items::BayPreset;
    let (mut app, _) = app();
    app.ctx.selection = Selection::None;
    let band = parts_bin::items::attach_axial(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), parts_bin::items::BAY_NAME, BAND).expect("placed");
    let coupler = app.ctx.doc.rocket().bay_in(band).expect("a bay coupler in the band");
    // A click on the bay in the viewport selects the band: its Bay section edits the coupler.
    app.ctx.selection = Selection::Part(band);
    let _ = app.update(Message::Inspector(inspector::Message::Bay(BayEdit::Preset(BayPreset::Aft))));
    assert_eq!(BayPreset::of(app.ctx.doc.rocket().bay(coupler).unwrap()), Some(BayPreset::Aft));
    let _ = app.update(Message::Inspector(inspector::Message::Edit(inspector::Field::Dim(Dim::BayRodDiameter), 0.005, false)));
    assert!((app.ctx.doc.rocket().bay(coupler).unwrap().rods.unwrap().diameter - 0.005).abs() < 1e-12);
    let _ = app.update(Message::Inspector(inspector::Message::Edit(inspector::Field::BandLength, 0.03, false)));
    assert!((app.ctx.doc.rocket().part(band).unwrap().kind.length() - 0.03).abs() < 1e-12);
}

#[test]
fn the_disc_section_edits_the_selected_bulkhead_one_undo_step_each() {
    use bowshock_build::build::inspector::disc::{DiscEdit, HoleChoice};
    use bowshock_model::{Face, Hardware, Hole, Stepped};
    let (mut app, [_, tube, _]) = app();
    let id = bulkhead(&mut app, tube);
    app.ctx.selection = Selection::Part(id);
    let b = |app: &App| *app.ctx.doc.rocket().bulkhead(id).unwrap();
    let was = b(&app);
    for edit in [DiscEdit::Hole(HoleChoice::Custom), DiscEdit::Stepped(Stepped::Off), DiscEdit::Hardware(Hardware::Eyebolt), DiscEdit::Face(Face::Fore)] {
        let _ = app.update(Message::Inspector(inspector::Message::Disc(edit)));
    }
    let now = b(&app);
    assert!(matches!(now.hole, Hole::Custom(_)) && now.disc.stepped == Stepped::Off && (now.disc.hardware, now.face) == (Hardware::Eyebolt, Face::Fore));
    // A cap thickness is a scrubbed field like any other, one step.
    let _ = app.update(Message::Inspector(inspector::Message::Edit(inspector::Field::Dim(Dim::Thickness), 0.009, false)));
    assert!((b(&app).disc.thickness - 0.009).abs() < 1e-12);
    for _ in 0..5 {
        let _ = app.update(Message::Undo);
    }
    assert_eq!(b(&app), was);
    // The hole row's badge puts an explicit hole back to automatic.
    let _ = app.update(Message::Inspector(inspector::Message::Disc(DiscEdit::Hole(HoleChoice::Custom))));
    let _ = app.update(Message::Inspector(inspector::Message::ResetAuto(inspector::Field::Dim(Dim::InnerDiameter))));
    assert_eq!(b(&app).hole, Hole::Auto);
}
