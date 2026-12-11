//! Separation joints and the recovery plan.

use bowshock_model::{InternalKind, PartId};

use super::build_inspector_fx::Fx;
use crate::app::{Message as AppMessage, Selection};
use bowshock_build::build::inspector::{separation, Message};

/// The two-stage fixture with an interstage tube between the stages: three airframe joints, two of them eligible. Returns
/// the interstage and the booster tube (the parts just aft of the two joints).
fn staged_with_interstage(fx: &mut Fx) -> (PartId, PartId) {
    let mut r = separation::two_stage();
    let inter = r.insert(2, bowshock_model::PartKind::BodyTube { length: 0.2, diameter: 0.0762 }).unwrap();
    let booster = r.parts()[3].id;
    fx.app.ctx_mut().doc.replace(r, None);
    fx.app.ctx_mut().selection = Selection::Separation(1);
    fx.app.sync();
    (inter, booster)
}

#[test]
fn the_separation_select_chooses_the_joint_as_one_undo_step() {
    let mut fx = Fx::new();
    let (inter, booster) = staged_with_interstage(&mut fx);
    assert!(separation::view(fx.app.ctx(), 1).is_some());
    assert_eq!(fx.rocket().separation_choice(1), None);
    let joints: Vec<PartId> = fx.rocket().separation_joints(1).iter().map(|j| j.between.1).collect();
    assert_eq!(joints, vec![inter, booster]);
    fx.send(Message::SeparationJoint(1, Some(booster)));
    assert_eq!(fx.rocket().separation_choice(1), Some(booster));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Move separation"));
    assert!(separation::view(fx.app.ctx(), 1).is_some());
    fx.undo();
    assert_eq!(fx.rocket().separation_choice(1), None);
    fx.redo();
    assert_eq!(fx.rocket().separation_choice(1), Some(booster));
    fx.send(Message::SeparationJoint(1, None));
    assert_eq!(fx.rocket().separation_choice(1), None);
}

#[test]
fn dragging_the_separation_over_two_joints_commits_one_step_and_escape_puts_it_back() {
    use bowshock_build::viewport;
    let mut fx = Fx::new();
    let (inter, booster) = staged_with_interstage(&mut fx);
    let before = fx.rocket().clone();
    let view = |fx: &mut Fx, message| {
        let _ = fx.app.update(AppMessage::Viewport(message));
    };
    view(&mut fx, viewport::Message::SeparationTo(1, Some(booster)));
    view(&mut fx, viewport::Message::SeparationTo(1, Some(inter)));
    view(&mut fx, viewport::Message::SeparationTo(1, Some(booster)));
    assert!(fx.app.ctx().doc.dragging());
    view(&mut fx, viewport::Message::SeparationEnd(true));
    assert_eq!(fx.rocket().separation_choice(1), Some(booster));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Move separation"));
    fx.undo();
    assert_eq!(*fx.rocket(), before, "one undo step undoes the whole drag");
    // Escape: the rocket goes back and no step is recorded.
    view(&mut fx, viewport::Message::SeparationTo(1, Some(booster)));
    view(&mut fx, viewport::Message::SeparationEnd(false));
    assert_eq!(*fx.rocket(), before);
    assert!(!fx.app.ctx().doc.dragging());
}

#[test]
fn the_recovery_rows_edit_the_plan_one_undo_step_each() {
    use bowshock_model::{DeployEvent, JointChoice};
    let mut fx = Fx::new();
    let chute = fx.internal(|p| matches!(p.kind, InternalKind::Parachute { .. }));
    let nose = fx.rocket().parts()[0].id;
    let tube = fx.rocket().parts()[1].id;
    fx.select(chute);
    // The example: the chute opens the nose joint, tied by its cord.
    let plan = fx.rocket().recovery_plan();
    assert_eq!(plan.device(chute).unwrap().opens.unwrap().between, (nose, tube));
    assert!(plan.joints[0].tethered);
    assert!(fx.rocket().recovery_issues().is_empty());

    fx.send(Message::DeviceJoint(JointChoice::Closed));
    assert_eq!(fx.rocket().device_joint_choice(chute), JointChoice::Closed);
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set opened joint"));
    fx.undo();
    assert_eq!(fx.rocket().device_joint_choice(chute), JointChoice::Auto);

    fx.send(Message::DeviceHangsFrom(Some(nose)));
    assert!(fx.rocket().recovery_plan().device(chute).unwrap().hang_chosen);
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set hangs from"));
    fx.undo();
    assert!(!fx.rocket().recovery_plan().device(chute).unwrap().hang_chosen);

    // Tether and the joint's separation are the rocket's, whatever is selected.
    fx.send(Message::JointTether(tube, Some(false)));
    assert!(!fx.rocket().recovery_plan().joints[0].tethered);
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set tether"));
    assert_eq!(fx.rocket().recovery_issues().len(), 1, "the loose nose is flagged");
    fx.undo();
    fx.send(Message::JointSeparation(tube, Some(DeployEvent::Apogee)));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set joint separation"));
    fx.undo();
    assert_eq!(fx.rocket().joint_separation(tube), None);
}
