//! Cross-window copy/paste of rocket fragments (axial with carried parts, radial, internal), click-to-place, ghost parking,
//! escape cancel, undo, and text-input focus guards.

use super::*;
use bowshock_app_core::clipboard;
use bowshock_app_core::Request;
use bowshock_build::drag::InternalTarget;
use bowshock_model::{Bulkhead, InternalKind};

/// A nose, a body tube, and a fin can (tube + 3 fins + motor mount + bulkhead); returns `(app, tube, can, fins, mount)`.
fn rig() -> (App, PartId, PartId, PartId, PartId) {
    let mut app = App::new();
    let ctx = &mut BuildCtx::new(&mut app.ctx, &mut app.drag);
    drag::place(ctx, 0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 });
    drag::place(ctx, 1, PartKind::BodyTube { length: 0.5, diameter: 0.1 });
    drag::place(ctx, 2, PartKind::BodyTube { length: 0.3, diameter: 0.1 });
    app.after_update();
    let [tube, can] = [1, 2].map(|i| app.ctx.doc.rocket().parts()[i].id);
    app.ctx.doc.edit("Name can", |r| r.set_name(can, Some("Fin can".into())));
    let fins = finned(&mut app, can, 0.12);
    let mount = app.ctx.doc.edit("Inside", |r| {
        let mount = r
            .attach_internal(can, 0.08, InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.002, length: 0.2, motor_mount: true, overhang: 0.0 })
            .unwrap();
        r.attach_internal(can, 0.01, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
        mount
    });
    app.after_update();
    (app, tube, can, fins, mount)
}

fn cmd_key(c: &str, captured: bool) -> Message {
    Message::Key(KeyPress { key: keyboard::Key::Character(c.into()), modifiers: keyboard::Modifiers::COMMAND, captured })
}

#[test]
fn copy_and_paste_axial_part_with_fins_and_internals_in_hand_then_undo() {
    clipboard::clear_test_clipboard();
    let (mut app, _, can, _, _) = rig();
    assert!(!app.ctx.settings.click_to_place, "default mode is drag-and-drop");
    let before = app.ctx.doc.rocket().clone();

    app.ctx.select_one(Some(can));
    let _ = app.update(cmd_key("c", false));
    assert_eq!(clipboard::read_test_summary().as_deref(), Some("Bowshock: Fin can"));
    assert_eq!(app.ctx.notice.as_ref().map(|(t, _)| t.as_str()), Some("Copied Fin can"));

    // Cmd+V puts the fragment in hand in click-to-place mode without mutating the committed document yet.
    let _ = app.update(cmd_key("v", false));
    assert!(app.drag.in_hand() && app.drag.click_held);
    assert!(app.drag.instance.as_ref().is_some_and(|c| c.loose && c.pasted));

    // Snap to the aft end (node 3) and click to place.
    vp(&mut app, Vp::SnapNode(Some(3)));
    vp(&mut app, Vp::PlaceHere);
    assert!(!app.drag.in_hand() && !app.drag.click_held);

    let r = app.ctx.doc.rocket();
    assert_eq!(r.parts().len(), 4);
    assert_eq!(r.radials().len(), 2, "copied fin set came along");
    assert_eq!(r.internals().len(), 4, "copied motor mount and bulkhead came along");
    assert!(r.assemblies().is_empty() && r.instances().is_empty(), "landed as ordinary parts");
    let pasted_id = r.parts()[3].id;
    assert_eq!(app.ctx.selection, Selection::Part(pasted_id));
    assert_eq!(app.ctx.notice.as_ref().map(|(t, _)| t.as_str()), Some("Pasted Fin can"));
    assert_eq!(app.ctx.doc.undo_label(), Some("Paste Fin can"));

    // One undo reverts the whole pasted stack (tube + fins + internals).
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
    clipboard::clear_test_clipboard();
}

#[test]
fn copy_and_paste_radial_and_internal_parts_across_windows_with_undo() {
    clipboard::clear_test_clipboard();
    let (mut src, _, _, fins, mount) = rig();

    // Separate target window with a single body tube.
    let mut dst = App::new();
    let ctx = &mut BuildCtx::new(&mut dst.ctx, &mut dst.drag);
    drag::place(ctx, 0, PartKind::BodyTube { length: 0.6, diameter: 0.1 });
    dst.after_update();
    let dst_tube = dst.ctx.doc.rocket().parts()[0].id;
    let dst_initial = dst.ctx.doc.rocket().clone();

    // Copy radial fin set from src and paste onto dst_tube.
    src.ctx.select_one(Some(fins));
    let _ = src.update(Message::Request(Request::Copy));
    let _ = dst.update(Message::Request(Request::Paste));
    assert!(dst.drag.in_hand() && dst.drag.radial.is_some());
    vp(&mut dst, Vp::Surface(Some(SurfaceTarget { parent: dst_tube, offset: 0.4, angle: 0.5, copy: 0 }), false));
    vp(&mut dst, Vp::PlaceHere);
    assert!(!dst.drag.in_hand());
    assert_eq!(dst.ctx.doc.rocket().radials().len(), 1);
    assert_eq!(dst.ctx.doc.rocket().radials()[0].count, 3);
    let pasted_fins = dst.ctx.doc.rocket().radials()[0].id;
    assert_eq!(dst.ctx.selection, Selection::Part(pasted_fins));
    assert!(dst.ctx.notice.as_ref().is_some_and(|(t, _)| t.starts_with("Pasted ")));
    let after_fins = dst.ctx.doc.rocket().clone();

    // Copy internal motor mount from src and paste inside dst_tube.
    src.ctx.select_one(Some(mount));
    let _ = src.update(cmd_key("c", false));
    let _ = dst.update(cmd_key("v", false));
    assert!(dst.drag.in_hand() && dst.drag.internal.is_some());
    vp(&mut dst, Vp::InternalTarget(Some(InternalTarget { parent: dst_tube, offset: 0.35 })));
    vp(&mut dst, Vp::PlaceHere);
    assert!(!dst.drag.in_hand());
    assert_eq!(dst.ctx.doc.rocket().internals().len(), 1);
    assert!(dst.ctx.doc.rocket().internals()[0].kind.is_motor_mount());
    let pasted_mount = dst.ctx.doc.rocket().internals()[0].id;
    assert_eq!(dst.ctx.selection, Selection::Part(pasted_mount));

    // One undo removes the motor mount; second undo removes the fins.
    let _ = dst.update(Message::Undo);
    assert_eq!(dst.ctx.doc.rocket(), &after_fins);
    let _ = dst.update(Message::Undo);
    assert_eq!(dst.ctx.doc.rocket(), &dst_initial);
    clipboard::clear_test_clipboard();
}

#[test]
fn paste_parks_in_empty_space_and_escape_cancels_cleanly() {
    clipboard::clear_test_clipboard();
    let (mut app, _, can, _, _) = rig();
    let before = app.ctx.doc.rocket().clone();

    app.ctx.select_one(Some(can));
    let _ = app.update(cmd_key("c", false));

    // Escape cancels the carry and leaves the rocket untouched with no undo step.
    let _ = app.update(cmd_key("v", false));
    assert!(app.drag.in_hand());
    let _ = app.update(Message::Cancel);
    assert!(!app.drag.in_hand() && !app.drag.click_held);
    assert_eq!(app.ctx.doc.rocket(), &before);
    assert_ne!(app.ctx.doc.undo_label(), Some("Paste Fin can"));

    // Clicking in empty space (free_at set, no snap target) parks the pasted fragment as a ghost.
    let _ = app.update(cmd_key("v", false));
    app.drag.free_at = Some(glam::Vec3::new(0.0, -0.3, 0.4));
    vp(&mut app, Vp::PlaceHere);
    assert!(!app.drag.in_hand());
    assert_eq!(app.ctx.doc.rocket().parked().len(), 1);
    assert_eq!(app.ctx.doc.rocket().parts().len(), 3, "parked beside rocket, not attached");
    assert!(app.ctx.doc.rocket().assemblies().is_empty());

    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
    clipboard::clear_test_clipboard();
}

#[test]
fn captured_text_input_and_non_build_modes_ignore_copy_paste_shortcuts() {
    clipboard::clear_test_clipboard();
    let (mut app, _, can, _, _) = rig();
    app.ctx.select_one(Some(can));

    // Focused text input captures Cmd+C / Cmd+V: part clipboard is untouched.
    let _ = app.update(cmd_key("c", true));
    assert!(!clipboard::has_fragment(), "captured Cmd+C must belong to the text input");

    // Copy for real, then verify captured Cmd+V does not put a part in hand.
    let _ = app.update(cmd_key("c", false));
    assert!(clipboard::has_fragment());
    let _ = app.update(cmd_key("v", true));
    assert!(!app.drag.in_hand(), "captured Cmd+V must belong to the text input");

    // Simulate mode ignores part Copy/Paste.
    let _ = app.update(Message::Mode(crate::app::Mode::Simulate));
    let _ = app.update(cmd_key("v", false));
    assert!(!app.drag.in_hand());
    clipboard::clear_test_clipboard();
}
