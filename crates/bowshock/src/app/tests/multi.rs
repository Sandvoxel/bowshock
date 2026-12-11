//! The multi-selection against a real app: plain selection, shift-click toggles and undo keeping the selection valid.

use crate::app::{App, Message, Selection};
use bowshock_build::build::BuildCtx;
use bowshock_build::drag;
use bowshock_build::viewport::pick::Pick;
use bowshock_build::viewport::Message as Vp;
use bowshock_model::{NoseShape, PartId, PartKind};

/// An app holding a nose, a tube and a transition (fore to aft).
fn app() -> (App, Vec<PartId>) {
    let mut app = App::new();
    let ctx = &mut BuildCtx::new(&mut app.ctx, &mut app.drag);
    drag::place(ctx, 0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 });
    drag::place(ctx, 1, PartKind::BodyTube { length: 0.5, diameter: 0.1 });
    drag::place(ctx, 2, PartKind::Transition { length: 0.1, fore_diameter: 0.1, aft_diameter: 0.06 });
    app.after_update();
    let ids = (0..3).map(|i| app.ctx.doc.rocket().parts()[i].id).collect();
    (app, ids)
}

#[test]
fn a_plain_selection_drops_the_extras() {
    let (mut app, ids) = app();
    let ctx = &mut app.ctx;
    ctx.select_parts(&ids[..3]);
    assert_eq!(ctx.selected_parts(), ids[..3].to_vec());
    assert!(ctx.is_multi());
    // Any code that sets the selection directly (the inspector, the parts bin, an undo) makes a single selection.
    ctx.selection = Selection::Part(ids[1]);
    assert_eq!(ctx.selected_parts(), vec![ids[1]]);
    assert!(!ctx.is_multi());
    // ... for good: the app validates after every message, so the old primary coming back does not revive the extras.
    app.after_update();
    app.ctx.selection = Selection::Part(ids[0]);
    assert_eq!(app.ctx.selected_parts(), vec![ids[0]]);
}

#[test]
fn viewport_toggle_and_plain_select() {
    let (mut app, ids) = app();
    let _ = app.update(Message::Viewport(Vp::SelectPart(Some(ids[0]))));
    let _ = app.update(Message::Viewport(Vp::Toggle(Pick::Axial(ids[1]))));
    let _ = app.update(Message::Viewport(Vp::Toggle(Pick::Axial(ids[2]))));
    assert_eq!(app.ctx.selected_parts(), vec![ids[0], ids[1], ids[2]]);
    let _ = app.update(Message::Viewport(Vp::Toggle(Pick::Axial(ids[0]))));
    assert_eq!(app.ctx.selected_parts(), vec![ids[1], ids[2]]);
    let _ = app.update(Message::Viewport(Vp::SelectPart(Some(ids[2]))));
    assert_eq!(app.ctx.selected_parts(), vec![ids[2]]);
    let _ = app.update(Message::Viewport(Vp::Toggle(Pick::Axial(ids[0]))));
    let _ = app.update(Message::Cancel);
    assert_eq!(app.ctx.selection, Selection::None, "Esc clears a multi-selection");
    assert!(app.ctx.selected_parts().is_empty());
}

#[test]
fn undo_keeps_the_selection_valid() {
    let (mut app, ids) = app();
    app.ctx.select_parts(&ids[..3]);
    let _ = app.update(Message::Delete);
    assert!(app.ctx.selected_parts().is_empty());
    assert!(ids[..3].iter().all(|id| app.ctx.doc.rocket().part(*id).is_none()), "all three are deleted");
    let _ = app.update(Message::Undo);
    assert!(ids[..3].iter().all(|id| app.ctx.doc.rocket().part(*id).is_some()), "one undo brings all three back");
    // Select again, then undo something that removes one of them: the survivors stay selected.
    app.ctx.select_parts(&ids[..3]);
    let before = app.ctx.doc.rocket().clone();
    app.ctx.doc.edit("Remove", |r| {
        r.remove(ids[1]);
    });
    app.after_update();
    assert_eq!(app.ctx.selected_parts(), vec![ids[0], ids[2]]);
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket().parts().len(), before.parts().len());
    assert!(app.ctx.selected_parts().iter().all(|id| app.ctx.doc.rocket().kind_of(*id).is_some()));
}
