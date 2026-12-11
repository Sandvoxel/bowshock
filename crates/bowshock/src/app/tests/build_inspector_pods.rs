//! Pod sets, accordions, fillets, fin tabs and the aft end of the last tube.

use bowshock_model::{Dim, InternalKind, PartId};

use super::build_inspector_fx::Fx;
use crate::app::Selection;
use bowshock_build::build::inspector::edit::Field;
use bowshock_build::build::inspector::{part, Message};

/// The example with a two-copy pod standing on its first body tube, selected.
fn with_pod() -> (Fx, PartId) {
    let mut fx = Fx::new();
    let tube = fx.rocket().parts().iter().find(|p| matches!(p.kind, bowshock_model::PartKind::BodyTube { .. })).map(|p| p.id).unwrap();
    let pod = fx
        .app
        .ctx_mut()
        .doc
        .edit("Add pod", |r| {
            let kind = r.default_pod();
            r.attach_radial(tube, 0.02, 0.0, 2, kind).ok()
        })
        .unwrap();
    fx.app.sync();
    fx.select(pod);
    (fx, pod)
}

#[test]
fn a_pod_set_edits_its_count_gap_and_position_and_has_no_symmetry_actions() {
    let (mut fx, pod) = with_pod();
    assert_eq!(part::first_field(fx.rocket(), pod), Some(Field::Dim(Dim::Gap)));
    fx.send(Message::Count(3));
    assert_eq!(fx.rocket().radial(pod).unwrap().count, 3);
    fx.send(Message::Edit(Field::Dim(Dim::Gap), 0.01, false));
    assert_eq!(fx.rocket().dim(pod, Dim::Gap), Some(0.01));
    fx.send(Message::Edit(Field::Dim(Dim::Angle), 0.5, false));
    assert!((fx.rocket().radial(pod).unwrap().angle - 0.5).abs() < 1e-9);
    // Its copies cannot be detached or split: the bar has nothing to show, and the messages change nothing.
    assert!(bowshock_build::build::inspector::symmetry::bar(&fx.state, fx.app.ctx(), pod).is_none());
    let before = fx.rocket().clone();
    fx.send(Message::Detach);
    fx.send(Message::SplitAll);
    assert_eq!(fx.rocket().radials().len(), before.radials().len());
    // The parts list selects a part of the pod.
    let inside = fx.rocket().radial(pod).and_then(|r| r.kind.pod_body()).map(|b| b.parts()[1].id).unwrap();
    fx.send(Message::SelectPart(inside));
    assert_eq!(fx.app.ctx().selection, Selection::Part(inside));
    // The mass of the set is the total of its parts, every copy.
    assert!(fx.rocket().component_mass(pod).unwrap().mass > 0.0);
}

#[test]
fn the_parts_of_a_pod_label_their_station_order_and_pod() {
    let (mut fx, pod) = with_pod();
    let parts: Vec<PartId> = fx.rocket().radial(pod).and_then(|r| r.kind.pod_body()).map(|b| b.parts().iter().map(|p| p.id).collect()).unwrap();
    assert_eq!(part::order_label(fx.rocket(), parts[0]), "First in the pod");
    let nose_name = fx.rocket().part(parts[0]).unwrap().display_name();
    assert_eq!(part::order_label(fx.rocket(), parts[1]), format!("After {nose_name}"));
    // Core parts keep their own labels.
    let core = fx.rocket().parts()[0].id;
    assert_eq!(part::order_label(fx.rocket(), core), "First (nose)");
    // Every part inside the pod (and the pod) builds a view without panicking, with an anchor and an override.
    for id in fx.rocket().ids() {
        fx.select(id);
        let _ = fx.state.view(fx.app.ctx());
    }
    fx.select(parts[1]);
    fx.send(Message::StartOverride(Field::MassOverride));
    let one = fx.rocket().part(parts[1]).unwrap().mass_override.unwrap();
    let all = fx.rocket().component_mass(parts[1]).unwrap().mass;
    assert!((all - 2.0 * one).abs() < 1e-9 * all.max(1.0), "the override is per copy: {all} vs 2 x {one}");
    // Duplicating a tube of the pod puts the copy in the pod's stack.
    fx.send(Message::Duplicate);
    assert_eq!(fx.rocket().radial(pod).and_then(|r| r.kind.pod_body()).map(|b| b.parts().len()), Some(3));
}

#[test]
fn a_pod_count_change_reads_set_pod_count_and_a_fin_count_set_fin_count() {
    let (mut fx, pod) = with_pod();
    fx.send(Message::Count(3));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set pod count"));
    let fin = fx.fins();
    fx.select(fin);
    let count = fx.rocket().radial(fin).unwrap().count;
    fx.send(Message::Count(if count == 4 { 3 } else { 4 }));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set fin count"));
    assert_ne!(fin, pod);
}

#[test]
fn a_motor_mount_in_a_pod_belongs_to_the_stage_the_pod_stands_on() {
    let (mut fx, pod) = with_pod();
    let tube = fx.rocket().radial(pod).and_then(|r| r.kind.pod_body()).map(|b| b.parts()[1].id).unwrap();
    let kind = InternalKind::InnerTube { outer_diameter: 0.03, thickness: 0.002, length: 0.2, motor_mount: true, overhang: 0.0 };
    let mount = fx.app.ctx_mut().doc.edit("Add mount", |r| r.attach_internal(tube, 0.02, kind).ok()).unwrap();
    fx.app.sync();
    let found = fx.rocket().motor_mounts().into_iter().find(|m| m.id == mount).unwrap();
    assert_eq!((found.pod, found.copies), (Some(pod), 2));
    assert!(fx.rocket().stages().iter().all(|s| !s.mounts.contains(&mount)), "a pod's mount is not a stage's");
    assert_eq!(fx.state.stage_of_mount(fx.rocket(), mount), fx.rocket().stage_of(mount).unwrap());
    // Without and with a motor the inspector builds.
    fx.select(mount);
    let _ = fx.state.view(fx.app.ctx());
    let config = fx.rocket().active_config_id();
    let motor = bowshock_model::MotorRef::new("H128W", "Aerotech");
    fx.app.ctx_mut().doc.edit("Set motor", |r| r.set_motor(config, mount, Some(motor)).ok());
    fx.app.sync();
    let _ = fx.state.view(fx.app.ctx());
    let ctx = fx.app.ctx();
    let _ = bowshock_build::build::inspector::health::motor(fx.rocket(), mount, ctx.physics.warnings());
}

#[test]
fn a_disclosure_row_stays_closed_until_it_is_opened_and_a_handle_reveals_its_field() {
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    assert!(!fx.state.disclosed.is_open("fillet"));
    fx.send(Message::Disclose("fillet"));
    assert!(fx.state.disclosed.is_open("fillet"));
    fx.send(Message::Disclose("fillet"));
    assert!(!fx.state.disclosed.is_open("fillet"));
    // Focusing the fillet radius opens its disclosure and the section that holds it.
    fx.send(Message::Focus(Dim::FilletRadius));
    assert!(fx.state.disclosed.is_open("fillet"));
    assert_eq!(fx.state.accordion.open("fin_set", None), Some("geometry"));
}

#[test]
fn the_accordion_keeps_one_open_section_per_part_type() {
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    fx.send(Message::Section(bowshock_ui::widgets::accordion::Message::Set { key: "fin_set", open: Some("mass") }));
    assert_eq!(fx.state.accordion.open("fin_set", Some("geometry")), Some("mass"));
    assert_eq!(fx.state.accordion.open("body_tube", Some("geometry")), Some("geometry"));
    let _ = fx.state.view(fx.app.ctx());
}

#[test]
fn the_fillet_shape_is_one_undo_step() {
    use bowshock_model::FilletShape;
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    assert_eq!(fx.rocket().radial(fin).unwrap().fillet_shape, FilletShape::Curved);
    fx.send(Message::FilletShape(FilletShape::Straight));
    assert_eq!(fx.rocket().radial(fin).unwrap().fillet_shape, FilletShape::Straight);
    fx.undo();
    assert_eq!(fx.rocket().radial(fin).unwrap().fillet_shape, FilletShape::Curved);
}

#[test]
fn a_fin_tab_is_toggled_reached_to_the_motor_mount_and_edited_with_undo() {
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    assert!(fx.rocket().radial(fin).unwrap().tab.is_none());
    let target = fx.rocket().fin_tab_target(fin).expect("the example's fins stand over its motor mount");
    fx.send(Message::TabOn(true));
    let tab = fx.rocket().radial(fin).unwrap().tab.expect("the toggle adds a tab");
    assert_eq!(tab, target.tab);
    // Typing a height (a field) changes only the height; the button brings it back to the mount.
    fx.send(Message::Edit(Field::TabHeight, 0.004, false));
    assert_eq!(fx.rocket().radial(fin).unwrap().tab.map(|t| (t.height, t.length, t.position)), Some((0.004, tab.length, tab.position)));
    fx.send(Message::TabToMotor);
    assert_eq!(fx.rocket().radial(fin).unwrap().tab, Some(tab));
    fx.undo();
    assert_eq!(fx.rocket().radial(fin).unwrap().tab.map(|t| t.height), Some(0.004));
    fx.send(Message::TabOn(false));
    assert!(fx.rocket().radial(fin).unwrap().tab.is_none());
}

#[test]
fn the_aft_end_of_the_last_tube_opens_and_closes_with_undo_and_a_nose_stays_closed() {
    let mut fx = Fx::new();
    let (nose, tube) = (fx.rocket().parts()[0].id, fx.rocket().parts().last().unwrap().id);
    fx.select(tube);
    assert!(!fx.rocket().part(tube).unwrap().open_aft);
    fx.send(Message::OpenAft(true));
    assert!(fx.rocket().part(tube).unwrap().open_aft);
    assert!(fx.rocket().part(tube).unwrap().aft_bore_radius().is_some());
    fx.undo();
    assert!(!fx.rocket().part(tube).unwrap().open_aft);
    fx.select(nose);
    fx.send(Message::OpenAft(true));
    assert!(!fx.rocket().part(nose).unwrap().open_aft, "a nose cone has no open end");
    // the row is drawn for a tube
    fx.select(tube);
    let _ = fx.state.view(fx.app.ctx());
}
