//! The starting size: the first part placed on an empty rocket offers its size in a card; a click sizes it.

use super::*;
use bowshock_build::build::inspector::start_size::{self, Message as Size};
use bowshock_build::build::inspector::Message as Inspector;
use bowshock_build::build::BuildCtx;

fn card(app: &App) -> Option<PartId> {
    start_size::showing(&app.ctx)
}

fn add(app: &mut App, kind: PartKind) -> PartId {
    parts_bin::items::attach_axial(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), "Body tube", kind).expect("placed")
}

#[test]
fn the_first_part_offers_its_size_and_a_click_sizes_it_in_one_undo_step() {
    let mut app = App::new();
    let tube = add(&mut app, PartKind::BodyTube { length: 0.3, diameter: 0.041 });
    assert_eq!(card(&app), Some(tube), "the card shows for the first part");
    let _ = app.update(Message::Inspector(Inspector::StartSize(Size::Diameter(0.0762))));
    let _ = app.update(Message::Inspector(Inspector::StartSize(Size::Motor(Some(0.038)))));
    let r = app.ctx.doc.rocket();
    assert!(matches!(r.parts()[0].kind, PartKind::BodyTube { diameter, .. } if (diameter - 0.0762).abs() < 1e-12));
    assert_eq!(r.motor_mounts().len(), 1);
    assert_eq!(card(&app), Some(tube), "still open to try another size");
    let _ = app.update(Message::Undo);
    let r = app.ctx.doc.rocket();
    assert!(matches!(r.parts()[0].kind, PartKind::BodyTube { diameter, .. } if (diameter - 0.041).abs() < 1e-12), "one step back to the dropped size");
    assert!(r.motor_mounts().is_empty());
}

#[test]
fn the_card_goes_with_done_a_second_part_or_another_selection() {
    let mut app = App::new();
    let tube = add(&mut app, PartKind::BodyTube { length: 0.3, diameter: 0.041 });
    let _ = app.update(Message::Inspector(Inspector::StartSize(Size::Done)));
    assert_eq!(card(&app), None);
    let mut app = App::new();
    let _ = add(&mut app, PartKind::BodyTube { length: 0.3, diameter: 0.041 });
    let _ = add(&mut app, PartKind::BodyTube { length: 0.2, diameter: 0.041 });
    assert_eq!(card(&app), None, "a second part");
    let mut app = App::new();
    let _ = add(&mut app, PartKind::BodyTube { length: 0.3, diameter: 0.041 });
    app.ctx.selection = Selection::None;
    assert_eq!(card(&app), None, "deselected");
    let _ = tube;
    // A rocket that already has parts never offers it.
    let mut app = App::with_example();
    let _ = add(&mut app, PartKind::BodyTube { length: 0.2, diameter: 0.0762 });
    assert_eq!(card(&app), None);
}
