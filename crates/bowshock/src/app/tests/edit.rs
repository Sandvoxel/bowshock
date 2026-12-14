use super::*;

#[test]
fn select_and_delete() {
    let (mut app, [_, tube, _]) = app();
    vp(&mut app, Vp::Select(Some(Pick::Axial(tube))));
    assert_eq!(app.ctx.selection, Selection::Part(tube));
    let _ = app.update(Message::Delete);
    assert!(app.ctx.doc.rocket().part(tube).is_none() && app.ctx.selection == Selection::None);
    assert_eq!(app.ctx.doc.rocket().parts().len(), 2);
    // Clicking empty space deselects.
    vp(&mut app, Vp::Select(None));
    let _ = app.update(Message::Delete);
    assert_eq!(app.ctx.doc.rocket().parts().len(), 2);
    // The delete is one undo step, and the selection is dropped when undo removes what it pointed at.
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket().parts().len(), 3);
}

#[test]
fn grabbing_a_part_moves_it_and_cancelling_puts_it_back() {
    let (mut app, [nose, tube, transition]) = app();
    let before = parts(&app);
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    assert!(app.ctx.doc.rocket().part(tube).is_none() && app.drag.axial.is_some() && app.ctx.selection == Selection::Part(tube));
    let _ = app.update(Message::Cancel);
    assert_eq!(parts(&app), before);

    // No snap target on release: it parks beside the rocket, and one undo puts it back.
    vp(&mut app, Vp::Grab(Pick::Axial(transition)));
    vp(&mut app, Vp::DropAxial);
    assert!(app.ctx.doc.rocket().part(transition).is_none() && app.ctx.doc.rocket().parked().len() == 1);
    let _ = app.update(Message::Undo);
    assert_eq!(parts(&app), before);
    assert!(app.ctx.doc.rocket().parked().is_empty());

    // Dropped on a node: moved, keeping its id, and matched to its new neighbours.
    vp(&mut app, Vp::Grab(Pick::Axial(transition)));
    vp(&mut app, Vp::SnapNode(Some(1)));
    assert!(app.drag.axial.as_ref().is_some_and(|d| d.snap == Some(1)));
    vp(&mut app, Vp::DropAxial);
    let rocket = app.ctx.doc.rocket();
    assert_eq!(rocket.index_of(transition), Some(1));
    assert_eq!(rocket.index_of(nose), Some(0));
    assert_eq!(rocket.part(transition).unwrap().kind.fore_diameter(), 0.1);
    assert_eq!(rocket.part(transition).unwrap().kind.aft_diameter(), 0.1);
    assert!(app.drag.axial.is_none());
}

#[test]
fn a_drop_flashes_the_part_once_and_a_cancel_does_not() {
    let (mut app, [_, tube, transition]) = app();
    assert!(app.ctx.flash.is_none());
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    let _ = app.update(Message::Cancel);
    assert!(app.ctx.flash.is_none());
    vp(&mut app, Vp::Grab(Pick::Axial(transition)));
    assert!(app.ctx.flash.is_none(), "nothing flashes while the part is carried");
    vp(&mut app, Vp::SnapNode(Some(1)));
    vp(&mut app, Vp::DropAxial);
    let (id, since) = app.ctx.flash.expect("the dropped part flashes");
    assert_eq!(id, transition);
    // The flash outlasts the 120 ms settle, runs out after 400 ms, and is cleared by the frame tick that sees it end.
    let levels = app.ctx.flash_levels().expect("flash running");
    assert_eq!(levels.0, transition);
    let _ = app.update(Message::Frame(since + crate::app::flash::SETTLE_TIME));
    assert!(app.ctx.flash.is_some());
    let _ = app.update(Message::Frame(since + crate::app::flash::FLASH_TIME));
    assert!(app.ctx.flash.is_none());
}

#[test]
fn only_a_committed_inspector_edit_flashes_the_part() {
    use bowshock_build::build::inspector::{Field, Message as Insp};
    let (mut app, [_, tube, _]) = app();
    vp(&mut app, Vp::Select(Some(Pick::Axial(tube))));
    let field = Field::Dim(bowshock_model::Dim::Length);
    let _ = app.update(Message::Inspector(Insp::Edit(field, 0.4, true)));
    assert!(app.ctx.flash.is_none(), "a scrub tick does not flash");
    let _ = app.update(Message::Inspector(Insp::Edit(field, 0.42, false)));
    assert_eq!(app.ctx.flash.map(|(id, _)| id), Some(tube));
}

#[test]
fn tab_and_shift_tab_traverse_build_fields() {
    use iced::advanced::widget::operation::{self, focusable, Operation, Outcome};
    use iced_test::futures::futures::{FutureExt, StreamExt};
    use iced_test::runtime::{task, Action};
    use keyboard::{key::Named, Key, Modifiers};

    let (mut app, [_, tube, _]) = app();
    app.ctx.select_one(Some(tube));
    let _ = app.update(Message::Inspector(inspector::Message::Focus(Dim::Length)));
    let tasks = [(Modifiers::empty(), false), (Modifiers::empty(), true), (Modifiers::empty(), false), (Modifiers::SHIFT, false)]
        .map(|(modifiers, captured)| app.update(Message::Key(KeyPress { key: Key::Named(Named::Tab), modifiers, captured })));
    assert!(!app.layout.sides_hidden());
    let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1120.0, 640.0), app.view());
    for (task, expected) in tasks.into_iter().zip([0, 0, 1, 0]) {
        if let Some(mut stream) = task::into_stream(task) {
            while let Some(Some(action)) = stream.next().now_or_never() {
                let Action::Widget(mut op) = action else { continue };
                loop {
                    sim.operate(op.as_mut());
                    match op.finish() {
                        Outcome::Chain(next) => op = next,
                        _ => break,
                    }
                }
            }
        }
        let mut count = focusable::count();
        sim.operate(&mut operation::black_box(&mut count));
        assert!(matches!(count.finish(), Outcome::Some(count) if count.focused == Some(expected)));
    }
}

#[test]
fn escape_dismisses_the_inspector_before_the_build_fallback() {
    use bowshock_app_core::render::scene::InsideView;
    use keyboard::{key::Named, Key, Modifiers};

    let (mut app, [_, tube, _]) = app();
    app.ctx.select_one(Some(tube));
    vp(&mut app, Vp::InsideView(InsideView::Exploded));
    let _ = app.update(Message::Inspector(inspector::Message::StartRename));
    let _ = app.update(Message::Inspector(inspector::Message::RenameInput("Not applied".into())));
    let escape = |captured| Message::Key(KeyPress { key: Key::Named(Named::Escape), modifiers: Modifiers::empty(), captured });

    let _ = app.update(escape(true));
    assert!(app.inspector.renaming.is_some(), "the widget already handled Escape");
    assert_eq!(app.viewport.inside(), InsideView::Exploded);

    let _ = app.update(Message::New);
    assert!(app.ctx.unsaved.is_some());
    let _ = app.update(escape(false));
    assert!(app.ctx.unsaved.is_none() && app.inspector.renaming.is_some(), "the modal gets Escape first");

    let status = {
        let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1120.0, 640.0), app.view());
        sim.operate(&mut iced::advanced::widget::operation::focusable::focus(iced::widget::Id::new("inspector-rename")));
        sim.tap_key(Named::Escape)
    };
    let _ = app.update(escape(status == iced::event::Status::Captured));
    assert!(app.inspector.renaming.is_none());
    assert_eq!(app.ctx.doc.rocket().part(tube).unwrap().name, None);
    assert_eq!(app.viewport.inside(), InsideView::Exploded, "one Escape closes only the innermost interaction");

    let _ = app.update(escape(false));
    assert_eq!(app.viewport.inside(), InsideView::Solid);
}

#[test]
fn redo_feedback_clears_on_the_next_document_edit() {
    let (mut app, [_, tube, _]) = app();
    app.ctx.select_one(Some(tube));
    let _ = app.update(Message::Inspector(inspector::Message::Edit(inspector::Field::Dim(Dim::Length), 0.4, false)));
    let _ = app.update(Message::Undo);
    let _ = app.update(Message::Redo);
    assert!(app.ctx.notice.as_ref().is_some_and(|(text, _)| text.starts_with("Redid ")));
    let _ = app.update(Message::Inspector(inspector::Message::Edit(inspector::Field::Dim(Dim::Length), 0.42, false)));
    assert!(!app.ctx.notice.as_ref().is_some_and(|(text, _)| text.starts_with("Redid ")));
}

#[test]
fn modal_tab_stays_in_scale_and_background_cannot_capture_escape() {
    use iced::advanced::widget::operation::{self, focusable, Operation, Outcome};
    use keyboard::{key::Named, Key, Modifiers};

    let editor = || {
        let (mut app, [_, tube, _]) = app();
        app.ctx.select_one(Some(tube));
        let _ = app.update(Message::Inspector(inspector::Message::StartRename));
        app
    };
    let base = editor();
    let size = iced::Size::new(1120.0, 640.0);
    let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), size, base.view());
    let rename = iced::widget::Id::new("inspector-rename");
    sim.operate(&mut focusable::focus(rename.clone()));
    let mut app = editor();
    let _ = app.update(Message::Scale(scale::Message::OpenWhole));
    let mut sim = sim.rebuild(app.view());
    assert!(sim.find(rename.clone()).is_err());
    let mut count = focusable::count();
    sim.operate(&mut operation::black_box(&mut count));
    assert!(matches!(count.finish(), Outcome::Some(count) if count.total == 2));
    let captured = sim.tap_key(Named::Escape) == iced::event::Status::Captured;
    assert!(!captured, "a previously focused background editor must not see Escape");
    let mut sim = sim.rebuild(base.view());
    let mut focused = focusable::find_focused();
    sim.operate(&mut operation::black_box(&mut focused));
    assert!(matches!(focused.finish(), Outcome::Some(id) if id == rename));
    drop(sim);
    let _ = app.update(Message::Key(KeyPress { key: Key::Named(Named::Escape), modifiers: Modifiers::empty(), captured }));
    assert!(app.ctx.scale.is_none());
    assert!(app.inspector.renaming.is_some(), "Escape closes only the foreground dialog");
}

#[test]
fn native_close_dismisses_the_dialog_before_requesting_document_exit() {
    let (mut app, _) = app();
    app.ctx.doc.edit("Rename", |r| r.name = "Unsaved".into());
    let _ = app.update(Message::Export(crate::app::export::Message::Open));
    assert!(app.export.is_open());
    let _ = app.update(Message::CloseRequested);
    assert!(!app.export.is_open());
    assert!(app.ctx.unsaved.is_none());
    let _ = app.update(Message::CloseRequested);
    assert_eq!(app.ctx.unsaved, Some(Pending::Exit));
}

#[test]
fn lane_moves_and_resizes_rollback_or_commit_as_one_step() {
    use bowshock_build::build::lanes::{End, Message as Lane};
    use bowshock_model::{InternalKind, MassRole};

    let (mut app, [_, tube, _]) = app();
    let ballast = app.ctx.doc.edit("Add ballast", |r| {
        r.attach_internal(tube, 0.1, InternalKind::MassComponent { mass: 0.1, length: 0.08, diameter: None, role: MassRole::Ballast }).unwrap()
    });
    let before = app.ctx.doc.rocket().clone();
    let move_to = |start| Lane::MoveTo { id: ballast, start };
    let resize_to = |station| Lane::ResizeTo { id: tube, end: End::Aft, station };
    let edits =
        [(move_to(0.43), move_to(0.48), "Move part", Message::Cancel), (resize_to(0.8), resize_to(0.9), "Resize part", Message::Lanes(Lane::EditCancel))];
    for (first, second, label, cancel) in edits {
        let _ = app.update(Message::Lanes(first.clone()));
        assert_ne!(app.ctx.doc.rocket(), &before);
        assert!(app.ctx.doc.undo().is_none(), "a live edit is not yet in history");
        let _ = app.update(cancel);
        assert_eq!(app.ctx.doc.rocket(), &before);
        assert_eq!(app.ctx.doc.undo().as_deref(), Some("Add ballast"), "cancel didn't leave an undo step");
        let _ = app.update(Message::Redo);

        let _ = app.update(Message::Lanes(first));
        let _ = app.update(Message::Lanes(second));
        let changed = app.ctx.doc.rocket().clone();
        assert_ne!(changed, before);
        let _ = app.update(Message::Lanes(Lane::EditEnd));
        assert_eq!(app.ctx.doc.undo().as_deref(), Some(label));
        assert_eq!(app.ctx.doc.rocket(), &before);
        let _ = app.update(Message::Redo);
        assert_eq!(app.ctx.doc.rocket(), &changed);
        let _ = app.update(Message::Undo);
    }
}

#[test]
fn moving_a_part_keeps_its_material_and_undo_is_one_step() {
    let (mut app, [_, tube, transition]) = app();
    app.ctx.doc.edit("Name", |r| r.set_name(tube, Some("Payload".to_string())));
    app.ctx.doc.edit("Wall", |r| r.set_thickness(tube, 0.004));
    let before = parts(&app);
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    vp(&mut app, Vp::SnapNode(Some(2)));
    vp(&mut app, Vp::DropAxial);
    let rocket = app.ctx.doc.rocket();
    assert_eq!(rocket.index_of(tube), Some(2));
    let moved = rocket.part(tube).unwrap();
    assert_eq!((moved.name.as_deref(), moved.thickness), (Some("Payload"), 0.004));
    assert_eq!(rocket.index_of(transition), Some(1));
    // The whole move is one undo step.
    let _ = app.update(Message::Undo);
    assert_eq!(parts(&app), before);
}

#[test]
fn resizing_changes_only_that_part_and_a_resize_drag_is_one_undo_step() {
    let (mut app, [_, tube, transition]) = app();
    let before = parts(&app);
    vp(&mut app, Vp::Edit(Edit::Begin(tube, "Drag face")));
    for length in [0.55, 0.6, 0.7] {
        vp(&mut app, Vp::Edit(Edit::Dim(tube, Dim::Length, length)));
    }
    vp(&mut app, Vp::Edit(Edit::Dim(tube, Dim::Diameter, 0.12)));
    vp(&mut app, Vp::Edit(Edit::End));
    let kind = PartKind::BodyTube { length: 0.7, diameter: 0.12 };
    assert_eq!(app.ctx.doc.rocket().part(tube).unwrap().kind, kind);
    // The transition behind it follows the tube's new diameter at their joint.
    assert_eq!(app.ctx.doc.rocket().part(transition).unwrap().kind.fore_diameter(), 0.12);
    // Cancelled, a drag puts everything back.
    vp(&mut app, Vp::Edit(Edit::Begin(tube, "Drag face")));
    vp(&mut app, Vp::Edit(Edit::Dim(tube, Dim::Length, 0.3)));
    vp(&mut app, Vp::Edit(Edit::Cancel));
    assert_eq!(app.ctx.doc.rocket().part(tube).unwrap().kind, kind);
    let _ = app.update(Message::Undo);
    assert_eq!(parts(&app), before);
}

#[test]
fn undo_and_redo_of_a_fore_end_drag_keep_the_aft_end_still_on_screen() {
    let (mut app, [_, tube, _]) = app();
    let start = app.viewport.camera().target.z;
    let before = app.ctx.doc.rocket().dim(tube, Dim::Length).unwrap();
    vp(&mut app, Vp::Edit(Edit::Begin(tube, "Drag fore face")));
    for length in [before + 0.05, before + 0.2] {
        vp(&mut app, Vp::Edit(Edit::Dim(tube, Dim::ForeLength, length)));
    }
    vp(&mut app, Vp::Edit(Edit::End));
    let grown = app.viewport.camera().target.z;
    let delta = (app.ctx.doc.rocket().dim(tube, Dim::Length).unwrap() - before) as f32;
    assert!(delta > 0.1 && (grown - start - delta).abs() < 1e-5, "the camera follows the aft end");
    let _ = app.update(Message::Undo);
    assert!((app.viewport.camera().target.z - start).abs() < 1e-5, "undo moves the camera back");
    let _ = app.update(Message::Redo);
    assert!((app.viewport.camera().target.z - grown).abs() < 1e-5, "redo moves it forward again");
}
