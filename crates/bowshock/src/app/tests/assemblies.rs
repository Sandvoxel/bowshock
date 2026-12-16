//! Assemblies in the app: Group / Ungroup, an instance selected and moved as one thing, members that cannot be edited directly, the
//! bin as a way to delete an instance, and the shelf's tiles carried onto the rocket.

use super::*;
use bowshock_build::build::lanes::{self, BarKey};
use bowshock_build::build::{BuildCtx, BuildRef};
use bowshock_build::viewport::manipulate::Edit as HandleEdit;
use bowshock_model::{AssemblyError, AssemblyId, FragmentKind, InstanceId, InternalKind, MassRole, Placement};

fn press(c: &str, shift: bool) -> Message {
    let modifiers = if shift { keyboard::Modifiers::COMMAND | keyboard::Modifiers::SHIFT } else { keyboard::Modifiers::COMMAND };
    Message::Key(KeyPress { key: keyboard::Key::Character(c.into()), modifiers, captured: false })
}

/// Cmd+G.
fn group(app: &mut App) {
    let _ = app.update(press("g", false));
}

fn rocket(app: &App) -> bowshock_model::Rocket {
    app.ctx.doc.rocket().clone()
}

fn notice(app: &App) -> String {
    app.ctx.notice.as_ref().map(|(text, _)| text.clone()).unwrap_or_default()
}

/// The fitted nose, tube, transition with fins on the tube, and the tube (with its fins) grouped as `Assembly 1`.
fn grouped() -> (App, [PartId; 3], PartId, InstanceId) {
    let (mut app, ids) = fitted();
    let fins = finned(&mut app, ids[1], 0.1);
    app.ctx.select_one(Some(ids[1]));
    group(&mut app);
    let instance = app.ctx.doc.rocket().instances()[0].id;
    (app, ids, fins, instance)
}

fn over_bin(app: &mut App, over: bool) {
    let _ = app.update(Message::PartsBin(if over { parts_bin::Message::BinEnter } else { parts_bin::Message::BinExit }));
}

#[test]
fn cmd_g_groups_a_finned_tube_into_an_instance_in_one_undo_step() {
    let (mut app, [_, tube, _]) = fitted();
    let fins = finned(&mut app, tube, 0.1);
    let before = rocket(&app);
    app.ctx.select_one(Some(tube));
    group(&mut app);

    let r = app.ctx.doc.rocket();
    assert_eq!((r.assemblies().len(), r.instances().len()), (1, 1));
    assert_eq!(r.assemblies()[0].name, "Assembly 1");
    assert_eq!(r.assemblies()[0].kind(), FragmentKind::Stack);
    let members = r.members(r.instances()[0].id);
    assert!(members.contains(&tube) && members.contains(&fins), "the group closes over what the tube carries: {members:?}");
    assert_eq!(app.ctx.doc.undo_label(), Some("Group"));
    assert_eq!(app.ctx.selected_instance(), Some(app.ctx.doc.rocket().instances()[0].id), "the new instance is selected as one thing");

    // The Edit menu applies, then does not (an instance is selected: Group is greyed, Ungroup is on).
    assert!(!bowshock_app_core::selection_set::can_group(&app.ctx) && bowshock_app_core::selection_set::can_ungroup(&app.ctx));

    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before, "one undo step takes the group back out");
    assert!(app.ctx.doc.rocket().instances().is_empty() && app.ctx.doc.rocket().assemblies().is_empty());
    let _ = app.update(Message::Redo);
    assert_eq!(app.ctx.doc.rocket().instances().len(), 1);

    // The next group is numbered on from the definitions that exist.
    app.ctx.select_one(Some(app.ctx.doc.rocket().parts()[0].id));
    group(&mut app);
    assert!(app.ctx.doc.rocket().assemblies().iter().any(|d| d.name == "Assembly 2"));
}

#[test]
fn ungroup_keeps_the_definition_on_the_shelf_as_one_undo_step() {
    let (mut app, _, _, instance) = grouped();
    let before = rocket(&app);
    assert!(app.ctx.selected_instance() == Some(instance));
    let _ = app.update(press("g", true));
    assert!(app.ctx.doc.rocket().instances().is_empty());
    assert_eq!(app.ctx.doc.rocket().assemblies().len(), 1, "the definition stays");
    assert_eq!(app.ctx.doc.undo_label(), Some("Ungroup"));
    // Parts are ordinary again, so they can be edited: Ungroup is greyed, Group applies.
    assert!(!bowshock_app_core::selection_set::can_ungroup(&app.ctx) && bowshock_app_core::selection_set::can_group(&app.ctx));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
}

#[test]
fn a_rejected_group_leaves_the_document_untouched_and_says_why() {
    let (mut app, [nose, tube, transition]) = fitted();
    let before = rocket(&app);
    let undo = app.ctx.doc.undo_label().map(str::to_string);
    // The nose and the transition with the tube between them left out: not one run.
    app.ctx.select_parts(&[nose, transition]);
    group(&mut app);
    assert_eq!(app.ctx.doc.rocket(), &before);
    assert_eq!(app.ctx.doc.undo_label().map(str::to_string), undo, "no undo step");
    assert_eq!(notice(&app), AssemblyError::NotContiguous { gap: tube }.to_string());
    // Nothing selected: a hint, no change.
    app.ctx.select_one(None);
    group(&mut app);
    assert_eq!(app.ctx.doc.rocket(), &before);
    // The menu item greys with nothing to group.
    assert!(!bowshock_app_core::selection_set::can_group(&app.ctx));
}

#[test]
fn clicking_any_member_selects_the_whole_instance_and_a_double_click_opens_one_part() {
    let (mut app, [_, tube, _], fins, instance) = grouped();
    let members = app.ctx.doc.rocket().members(instance);
    assert_eq!(members.len(), 2);
    let _ = app.update(Message::Cancel);
    assert!(app.ctx.selected_parts().is_empty());

    // The viewport: a click on the tube, then (elsewhere) a click on the fins.
    vp(&mut app, Vp::Select(Some(Pick::Axial(tube))));
    let mut selected = app.ctx.selected_parts();
    selected.sort_unstable();
    let mut want = members.clone();
    want.sort_unstable();
    assert_eq!(selected, want);
    assert_eq!(app.ctx.selected_instance(), Some(instance));
    let _ = app.update(Message::Cancel);
    vp(&mut app, Vp::Select(Some(Pick::Radial { id: fins, instance: 0 })));
    assert_eq!(app.ctx.selected_instance(), Some(instance), "the fins stand for their instance too");
    assert_eq!(app.ctx.selected_parts()[0], fins, "the clicked part is the primary");

    // The lanes: a click on a member's bar.
    let _ = app.update(Message::Cancel);
    let _ = app.update(Message::Lanes(lanes::Message::Select(Some(BarKey::Part(tube)))));
    assert_eq!(app.ctx.selected_instance(), Some(instance));

    // A second click on the same member in quick succession (a double click) opens that one part on its own.
    vp(&mut app, Vp::Select(Some(Pick::Axial(tube))));
    assert_eq!(app.ctx.selected_instance(), Some(instance));
    vp(&mut app, Vp::Select(Some(Pick::Axial(tube))));
    assert_eq!((app.ctx.peeked(), app.ctx.selected_parts()), (Some(tube), vec![tube]));
    assert_eq!(app.ctx.selected_instance(), None, "a single part, not the assembly");
    // A plain click again selects the whole instance.
    let _ = app.update(Message::Cancel);
    vp(&mut app, Vp::Select(Some(Pick::Radial { id: fins, instance: 0 })));
    assert_eq!(app.ctx.selected_instance(), Some(instance));

    // Shift-click adds or removes the whole instance at once.
    let _ = app.update(Message::Cancel);
    app.ctx.select_one(Some(app.ctx.doc.rocket().parts()[0].id));
    vp(&mut app, Vp::Toggle(Pick::Radial { id: fins, instance: 0 }));
    assert_eq!(app.ctx.selected_parts().len(), 3, "the nose and both members");
    vp(&mut app, Vp::Toggle(Pick::Axial(tube)));
    assert_eq!(app.ctx.selected_parts().len(), 1, "both members go together");
}

#[test]
fn a_member_cannot_be_edited_through_the_inspector_the_handles_or_resized_in_the_lanes() {
    let (mut app, [_, tube, _], fins, _) = grouped();
    let before = rocket(&app);
    let note = "Part of Assembly 1. Ungroup to edit.";

    // The inspector, with one member opened on its own and with the instance selected: no field, selector or button changes it.
    for open in [true, false] {
        if open {
            app.ctx.peek_one(tube);
        } else {
            app.ctx.select_one(Some(tube));
        }
        app.ctx.notice = None;
        let edit = inspector::Message::Edit(inspector::Field::Dim(Dim::Length), 0.9, false);
        let _ = app.update(Message::Inspector(edit));
        let _ = app.update(Message::Inspector(inspector::Message::Material(bowshock_model::MaterialId::KEVLAR_LINE)));
        let _ = app.update(Message::Inspector(inspector::Message::Count(5)));
        let _ = app.update(Message::Inspector(inspector::Message::Duplicate));
        let _ = app.update(Message::Inspector(inspector::Message::Note("x".to_string())));
        assert_eq!(app.ctx.doc.rocket(), &before, "open = {open}");
        assert_eq!(notice(&app), note);
    }
    // F2 renames nothing either (a member alone; the instance renames the assembly, see below).
    app.ctx.peek_one(tube);
    let _ = app.update(Message::Rename);
    let _ = app.update(Message::Inspector(inspector::Message::RenameInput("Booster".into())));
    let _ = app.update(Message::Inspector(inspector::Message::RenameCommit));
    assert_eq!(app.ctx.doc.rocket(), &before);

    // The viewport's handles: a stale handle edit is refused.
    for edit in [HandleEdit::Begin(tube, "Resize"), HandleEdit::Dim(tube, Dim::Length, 0.9), HandleEdit::Commit(tube, Dim::Length, 0.9)] {
        vp(&mut app, Vp::Edit(edit));
        assert!(!app.ctx.doc.dragging());
    }
    assert_eq!(app.ctx.doc.rocket(), &before);

    // The lanes: neither a move nor a resize of a member's bar.
    let _ = app.update(Message::Lanes(lanes::Message::ResizeTo { id: tube, end: lanes::End::Aft, station: 1.2 }));
    let _ = app.update(Message::Lanes(lanes::Message::MoveTo { id: fins, start: 0.4 }));
    assert_eq!(app.ctx.doc.rocket(), &before);
    assert_eq!(notice(&app), note);

    // The parts bin's symmetry footer and angle snap do not reach the fins either.
    app.ctx.select_parts(&[fins, tube]);
    let _ = app.update(Message::PartsBin(parts_bin::Message::Symmetry(6)));
    let _ = app.update(Message::PartsBin(parts_bin::Message::AngleSnap(45)));
    assert_eq!(app.ctx.doc.rocket().radial(fins).map(|r| (r.count, r.angle)), before.radial(fins).map(|r| (r.count, r.angle)));
    assert_eq!(app.ctx.doc.undo_label(), Some("Group"), "no step was recorded");

    // Delete on a member opened alone is refused; scaling is too.
    app.ctx.peek_one(tube);
    let _ = app.update(Message::Delete);
    assert_eq!(app.ctx.doc.rocket(), &before);
    let _ = app.update(Message::PartMenu(part_menu::Action::Scale));
    app.ctx.select_one(Some(tube));
    let _ = app.update(Message::Scale(scale::Message::OpenParts));
    assert!(app.scale.is_none());
    let _ = app.update(Message::Scale(scale::Message::OpenWhole));
    assert!(app.scale.is_none(), "the whole rocket is not scaled under its instances");
}

#[test]
fn the_instance_panel_renames_the_definition_as_one_undo_step() {
    let (mut app, _, _, instance) = grouped();
    assert_eq!(app.ctx.selected_instance(), Some(instance));
    let _ = app.update(Message::Rename);
    let _ = app.update(Message::Inspector(inspector::Message::RenameInput("Avionics bay".into())));
    let _ = app.update(Message::Inspector(inspector::Message::RenameCommit));
    assert_eq!(app.ctx.doc.rocket().assemblies()[0].name, "Avionics bay");
    assert_eq!(app.ctx.doc.undo_label(), Some("Rename assembly"));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket().assemblies()[0].name, "Assembly 1");
    // Ungroup from the panel's button, Delete from the panel's: the same commands as the menu.
    // (The panel's buttons hand the command to the app as a task; the tests have no runtime, so they send what the task would.)
    let _ = app.update(Message::Inspector(inspector::Message::Ungroup));
    let _ = app.update(Message::Ungroup);
    assert!(app.ctx.doc.rocket().instances().is_empty());
    let _ = app.update(Message::Undo);
    let _ = app.update(Message::Delete);
    assert!(app.ctx.doc.rocket().instances().is_empty() && app.ctx.doc.rocket().parts().len() == 2);
    assert_eq!(app.ctx.doc.undo_label(), Some("Delete assembly"));
    assert_eq!(app.ctx.doc.rocket().assemblies().len(), 1, "the definition stays on the shelf");
}

#[test]
fn dragging_a_member_moves_the_whole_stack_instance_to_another_node_in_one_undo_step() {
    let (mut app, [nose, tube, transition], fins, instance) = grouped();
    let before = rocket(&app);
    assert_eq!(before.placement(instance), Some(Placement::Stack { pod: None, index: 1 }));
    let mass = committed(&app).mass;

    // Press the fins and pull: the whole instance (tube and fins) is in hand, out of the rocket, one undo step open.
    vp(&mut app, Vp::Grab(Pick::Radial { id: fins, instance: 0 }));
    assert!(app.drag.axial.is_some() && app.drag.instance.as_ref().is_some_and(|c| c.moving == Some(instance)));
    assert!(app.ctx.doc.rocket().part(tube).is_none() && app.ctx.doc.rocket().radial(fins).is_none() && app.ctx.doc.dragging());
    assert_eq!(app.ctx.doc.rocket().parts().len(), 2, "the stack closed up");

    // Its nodes are the assembly's own: the rocket without it has a node before the transition and one aft (not the nose's fore).
    let nodes: Vec<usize> = app.ctx.doc.rocket().assembly_nodes(&app.drag.instance.as_ref().unwrap().assembly, None, None).iter().map(|n| n.0).collect();
    assert_eq!(nodes, vec![1, 2]);
    // Over no node it is held in the air; over the aft node it is a ghost there and the status strip shows the landed rocket.
    vp(&mut app, Vp::SnapNode(Some(2)));
    assert!(app.drag.landing().is_some());
    assert!(app.ctx.shown().now.is_some_and(|b| (b.mass - mass).abs() < 1e-9), "the same parts, the same mass");
    vp(&mut app, Vp::DropAxial);

    assert!(app.drag.instance.is_none() && !app.drag.in_hand() && !app.ctx.doc.dragging());
    let r = app.ctx.doc.rocket();
    assert_eq!(r.placement(instance), Some(Placement::Stack { pod: None, index: 2 }));
    assert_eq!(r.parts().iter().map(|p| p.id).collect::<Vec<_>>(), vec![nose, transition, tube]);
    assert_eq!(r.members(instance).len(), 2, "same members, same ids");
    assert_eq!(app.ctx.doc.undo_label(), Some("Move Assembly 1"));
    assert_eq!(app.ctx.selected_instance(), Some(instance), "still one selected instance");
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before, "one step back to exactly where it was");
    let _ = app.update(Message::Redo);
    assert_eq!(app.ctx.doc.rocket().placement(instance), Some(Placement::Stack { pod: None, index: 2 }));
}

#[test]
fn escape_puts_a_carried_instance_back_exactly_and_a_drop_on_no_node_does_too() {
    let (mut app, [_, tube, _], _, instance) = grouped();
    let before = rocket(&app);
    let steps = app.ctx.doc.undo_label().map(str::to_string);

    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    vp(&mut app, Vp::SnapNode(Some(2)));
    let _ = app.update(Message::Cancel);
    assert_eq!(app.ctx.doc.rocket(), &before, "Esc restores it exactly: record, ids, order");
    assert!(app.drag.instance.is_none() && !app.drag.in_hand() && !app.ctx.doc.dragging());
    assert_eq!(app.ctx.doc.undo_label().map(str::to_string), steps, "no undo step");
    assert!(app.ctx.doc.rocket().instance(instance).is_some());

    // Released over no node (the cursor off any target): it goes back where it was, with no step either.
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    vp(&mut app, Vp::DropAxial);
    assert_eq!(app.ctx.doc.rocket(), &before);
    assert_eq!(app.ctx.doc.undo_label().map(str::to_string), steps);
}

#[test]
fn dropping_an_instance_on_the_parts_bin_deletes_it_in_one_undo_step() {
    let (mut app, [_, tube, _], fins, _) = grouped();
    let before = rocket(&app);
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    assert_eq!(app.parts_bin.cue_words(BuildRef { core: &app.ctx, drag: &app.drag }), None, "no cue until the cursor is over the bin");
    over_bin(&mut app, true);
    assert_eq!(
        app.parts_bin.cue_words(BuildRef { core: &app.ctx, drag: &app.drag }),
        Some((parts_bin::DROP_TO_DELETE, true)),
        "over the bin an instance is deleted"
    );
    let _ = app.update(Message::Released);
    assert!(app.ctx.doc.rocket().part(tube).is_none() && app.ctx.doc.rocket().radial(fins).is_none());
    assert!(app.ctx.doc.rocket().instances().is_empty() && app.ctx.doc.rocket().assemblies().len() == 1, "the definition stays");
    assert_eq!(app.ctx.doc.undo_label(), Some("Delete assembly"));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before, "one step brings it all back");
    over_bin(&mut app, false);
}

#[test]
fn delete_on_a_selected_instance_deletes_it_whole() {
    let (mut app, [nose, _, transition], _, _) = grouped();
    let before = rocket(&app);
    let _ = app.update(Message::Delete);
    assert_eq!(app.ctx.doc.rocket().parts().iter().map(|p| p.id).collect::<Vec<_>>(), vec![nose, transition]);
    assert_eq!(app.ctx.doc.undo_label(), Some("Delete assembly"));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
}

/// The definition of the grouped tube, and a second way to place it: a tile carried off the shelf.
fn identity(app: &App) -> AssemblyId {
    app.ctx.doc.rocket().assemblies()[0].identity.clone()
}

#[test]
fn a_shelf_tile_placed_twice_gives_two_instances_with_independent_ids_each_one_undo_step() {
    let (mut app, _, _, first) = grouped();
    let id = identity(&app);
    let parts_before = app.ctx.doc.rocket().parts().len();

    for expected in [2, 3] {
        assert!(drag::start_assembly(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), &id));
        app.after_update();
        assert!(app.drag.axial.is_some() && app.drag.instance.as_ref().is_some_and(|c| c.moving.is_none()));
        // A tile in hand is the rocket as it is: nothing is out of it, and its step is open.
        assert_eq!(app.ctx.doc.rocket().parts().len(), parts_before + expected - 2);
        let aft = app.ctx.doc.rocket().parts().len();
        vp(&mut app, Vp::SnapNode(Some(aft)));
        vp(&mut app, Vp::DropAxial);
        assert_eq!(app.ctx.doc.rocket().instances().len(), expected);
        assert_eq!(app.ctx.doc.undo_label(), Some("Place Assembly 1"));
    }
    let r = app.ctx.doc.rocket();
    let members: Vec<Vec<PartId>> = r.instances().iter().map(|i| r.members(i.id)).collect();
    let all: std::collections::BTreeSet<PartId> = members.iter().flatten().copied().collect();
    assert_eq!(all.len(), members.iter().map(Vec::len).sum::<usize>(), "no part belongs to two instances: {members:?}");
    assert!(r.instances().iter().map(|i| i.id).collect::<std::collections::BTreeSet<_>>().len() == 3 && r.instance(first).is_some());
    assert_eq!(r.parts().len(), parts_before + 2);
    // Each placement is one undo step.
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket().instances().len(), 2);
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket().instances().len(), 1);
}

#[test]
fn click_to_place_puts_a_shelf_tile_down_by_a_click_and_escape_puts_it_back() {
    let (mut app, _, _, _) = grouped();
    let id = identity(&app);
    let before = rocket(&app);
    app.ctx.set_click_to_place(true);
    assert!(drag::start_assembly(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), &id));
    // The release of the button that picked it up does nothing: it stays in hand.
    let _ = app.update(Message::Released);
    assert!(app.drag.instance.is_some());
    // A click with no target puts nothing down; with a node under the cursor it lands.
    vp(&mut app, Vp::PlaceHere);
    assert!(app.drag.instance.is_some() && app.ctx.doc.rocket().instances().len() == 1);
    vp(&mut app, Vp::SnapNode(Some(3)));
    vp(&mut app, Vp::PlaceHere);
    assert!(app.drag.instance.is_none());
    assert_eq!(app.ctx.doc.rocket().instances().len(), 2);
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);

    assert!(drag::start_assembly(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), &id));
    let _ = app.update(Message::Cancel);
    assert_eq!(app.ctx.doc.rocket(), &before);
    assert!(app.drag.instance.is_none());
}

fn over_shelf(app: &mut App, over: bool) {
    let _ = app.update(Message::PartsBin(if over { parts_bin::Message::ShelfEnter } else { parts_bin::Message::ShelfExit }));
}

#[test]
fn dropped_on_the_shelf_an_instance_goes_back_and_a_picked_part_is_grouped_in_place() {
    let (mut app, [nose, tube, transition], _, _) = grouped();
    let before = rocket(&app);
    // The cue: over the bin an instance in hand reads `Drop to delete`, over the shelf (inside the bin) `Drop to save`.
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    over_bin(&mut app, true);
    assert_eq!(app.parts_bin.cue_words(BuildRef { core: &app.ctx, drag: &app.drag }), Some((parts_bin::DROP_TO_DELETE, true)));
    over_shelf(&mut app, true);
    assert_eq!(app.parts_bin.cue_words(BuildRef { core: &app.ctx, drag: &app.drag }), Some((parts_bin::DROP_TO_SAVE, false)));
    // An instance released over the shelf is put back where it was, exactly: it is already saved.
    let _ = app.update(Message::Released);
    assert_eq!(app.ctx.doc.rocket(), &before);
    assert!(!app.drag.in_hand());
    assert_eq!(notice(&app), "Assembly 1 is already saved");
    assert_eq!(app.ctx.doc.undo_label(), Some("Group"), "no step was recorded");

    // Ungrouped parts picked out of a selection and released over the shelf are grouped in place, as Cmd+G does.
    over_shelf(&mut app, false);
    let _ = app.update(Message::Ungroup);
    app.ctx.select_parts(&[nose, transition]);
    vp(&mut app, Vp::Grab(Pick::Axial(nose)));
    assert_eq!(app.ctx.selected_parts(), vec![nose, transition], "the selection is kept while one of them is carried");
    over_shelf(&mut app, true);
    assert_eq!(app.parts_bin.cue_words(BuildRef { core: &app.ctx, drag: &app.drag }), Some((parts_bin::DROP_TO_SAVE, false)));
    let _ = app.update(Message::Released);
    // Nose and transition are not one run (the tube is between them): refused, in the error's own words, nothing changes.
    assert_eq!(app.ctx.doc.rocket().instances().len(), 0);
    assert_eq!(notice(&app), AssemblyError::NotContiguous { gap: tube }.to_string());
    app.ctx.select_parts(&[tube]);
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    over_shelf(&mut app, true);
    let _ = app.update(Message::Released);
    assert_eq!(app.ctx.doc.rocket().instances().len(), 1);
    assert_eq!(app.ctx.doc.undo_label(), Some("Group"));
    assert_eq!(app.ctx.doc.rocket().assemblies().len(), 2, "grouped again: a new definition");

    // A part from the bin released over the shelf is discarded, with no cue: only a part picked up off the rocket is told what the
    // bin does to it.
    over_shelf(&mut app, true);
    let rocket_now = rocket(&app);
    drag::start_axial(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 5, "Body tube", PartKind::BodyTube { length: 0.3, diameter: 0.1 });
    assert_eq!(app.parts_bin.cue_words(BuildRef { core: &app.ctx, drag: &app.drag }), None);
    let _ = app.update(Message::Released);
    assert_eq!(app.ctx.doc.rocket(), &rocket_now);
    over_shelf(&mut app, false);
    over_bin(&mut app, false);
}

#[test]
fn a_tile_is_carried_off_the_shelf_by_a_press_and_a_drag() {
    let (mut app, _, _, _) = grouped();
    let id = identity(&app);
    let _ = app.update(Message::Cursor(Point::new(100.0, 700.0)));
    let _ = app.update(Message::PartsBin(parts_bin::Message::TilePress(id.clone())));
    assert!(!app.drag.in_hand(), "a press alone is not a carry");
    let _ = app.update(Message::Cursor(Point::new(103.0, 700.0)));
    assert!(!app.drag.in_hand(), "inside the slop");
    let _ = app.update(Message::Cursor(Point::new(300.0, 400.0)));
    assert!(app.drag.instance.as_ref().is_some_and(|c| c.assembly == id && c.moving.is_none()), "a new instance is in hand");
    let _ = app.update(Message::Cancel);
    assert!(!app.drag.in_hand());
}

#[test]
fn a_tile_clicked_in_click_to_place_mode_is_picked_up_and_a_plain_click_places_nothing() {
    let (mut app, _, _, _) = grouped();
    let id = identity(&app);
    let before = rocket(&app);
    let _ = app.update(Message::PartsBin(parts_bin::Message::TilePress(id.clone())));
    let _ = app.update(Message::Released);
    assert!(!app.drag.in_hand() && app.ctx.doc.rocket() == &before, "drag and drop: a click on a tile does nothing");
    app.ctx.set_click_to_place(true);
    let _ = app.update(Message::PartsBin(parts_bin::Message::TilePress(id.clone())));
    let _ = app.update(Message::Released);
    assert!(app.drag.instance.is_some(), "clicking to place: the click picks the instance up");
    vp(&mut app, Vp::SnapNode(Some(3)));
    vp(&mut app, Vp::PlaceHere);
    assert_eq!(app.ctx.doc.rocket().instances().len(), 2);
    // A click on the shelf with an instance in hand is the shelf drop: the tile goes back to the shelf, nothing placed.
    let _ = app.update(Message::PartsBin(parts_bin::Message::TilePress(id.clone())));
    let _ = app.update(Message::Released);
    over_shelf(&mut app, true);
    let _ = app.update(Message::PartsBin(parts_bin::Message::TilePress(id)));
    assert!(!app.drag.in_hand());
    assert_eq!(app.ctx.doc.rocket().instances().len(), 2);
}

#[test]
fn the_tile_menu_renames_duplicates_and_deletes_but_refuses_while_the_assembly_is_used() {
    let (mut app, _, _, instance) = grouped();
    let id = identity(&app);
    let menu = |app: &mut App, action| app.update(Message::PartsBin(parts_bin::Message::MenuAction(action)));
    let open = |app: &mut App, id: &AssemblyId| app.update(Message::PartsBin(parts_bin::Message::TileMenu(id.clone())));
    use bowshock_build::build::parts_bin::shelf::MenuAction;

    // Rename: the tile's name becomes a field; Enter renames the definition (one undo step).
    let _ = open(&mut app, &id);
    assert_eq!(app.parts_bin.shelf().menu_open(), Some(&id));
    let _ = menu(&mut app, MenuAction::Rename);
    assert_eq!(app.parts_bin.shelf().renaming(), Some(&id));
    let _ = app.update(Message::PartsBin(parts_bin::Message::RenameInput("Booster".into())));
    let _ = app.update(Message::PartsBin(parts_bin::Message::RenameCommit));
    assert_eq!(app.ctx.doc.rocket().assemblies()[0].name, "Booster");
    assert_eq!(app.ctx.doc.undo_label(), Some("Rename assembly"));
    assert!(app.parts_bin.shelf().renaming().is_none());

    // Duplicate as new assembly: a variant under a new identity, unused.
    let _ = open(&mut app, &id);
    let _ = menu(&mut app, MenuAction::Duplicate);
    let r = app.ctx.doc.rocket();
    assert_eq!(r.assemblies().len(), 2);
    let copy = r.assemblies()[1].identity.clone();
    assert!(copy != id && r.assemblies()[1].name == "Booster copy" && r.instances_of(&copy).count() == 0);

    // Delete is refused while instances use it (the entry is disabled with `Used 1 time`): nothing changes, the menu stays.
    let before = rocket(&app);
    let _ = open(&mut app, &id);
    let _ = menu(&mut app, MenuAction::Delete);
    assert_eq!(app.ctx.doc.rocket(), &before);
    assert_eq!(bowshock_build::assembly::used_hint(1), "Used 1 time");
    assert_eq!(bowshock_build::assembly::used_hint(2), "Used 2 times");
    assert_eq!(app.parts_bin.shelf().menu_open(), Some(&id), "the refused entry leaves the menu open");
    assert_eq!(rocket(&app).remove_assembly(&id), Err(AssemblyError::InUse { instances: 1 }));
    // The unused copy deletes; and the original does too once its instance is gone.
    let _ = app.update(Message::PartsBin(parts_bin::Message::MenuAction(MenuAction::Close)));
    let _ = open(&mut app, &copy);
    let _ = menu(&mut app, MenuAction::Delete);
    assert_eq!(app.ctx.doc.rocket().assemblies().len(), 1);
    assert_eq!(app.ctx.doc.undo_label(), Some("Delete assembly"));
    app.ctx.select_one(app.ctx.doc.rocket().members(instance).first().copied());
    let _ = app.update(Message::Delete);
    let _ = open(&mut app, &id);
    let _ = menu(&mut app, MenuAction::Delete);
    assert!(app.ctx.doc.rocket().assemblies().is_empty());
}

#[test]
fn an_internal_assembly_moves_to_another_tube_and_reports_what_does_not_fit() {
    let (mut app, [_, tube, _]) = fitted();
    drag::place(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 3, PartKind::BodyTube { length: 0.4, diameter: 0.04 });
    app.after_update();
    let narrow = app.ctx.doc.rocket().parts()[3].id;
    let kind = InternalKind::MassComponent { mass: 0.2, length: 0.08, diameter: Some(0.09), role: MassRole::Payload };
    let part = app.ctx.doc.edit("Payload", |r| r.attach_internal(tube, 0.1, kind).unwrap());
    app.after_update();
    app.ctx.select_one(Some(part));
    group(&mut app);
    let instance = app.ctx.doc.rocket().instances()[0].id;
    assert_eq!(app.ctx.doc.rocket().assemblies()[0].kind(), FragmentKind::Internal);
    let before = rocket(&app);

    // An internal member is picked up by pressing it in the viewport (the manipulation overlay's carry), and the instance is what moves.
    vp(&mut app, Vp::Edit(HandleEdit::Carry(part)));
    assert!(app.drag.internal.is_some() && app.drag.lifted.is_none() && app.drag.instance.is_some());
    assert!(app.ctx.doc.rocket().internal(part).is_none(), "out of the rocket while carried");
    vp(&mut app, Vp::InternalTarget(Some(drag::InternalTarget { parent: narrow, offset: 0.05 })));
    vp(&mut app, Vp::DropInternal);
    let moved = app.ctx.doc.rocket().internal(part).unwrap();
    assert_eq!((moved.parent, moved.offset), (narrow, 0.05));
    assert_eq!(app.ctx.doc.rocket().placement(instance), Some(Placement::Internal { host: narrow, offset: 0.05 }));
    assert!(notice(&app).contains("1 part of Assembly 1 does not fit this tube"), "{:?}", notice(&app));
    assert_eq!(app.ctx.doc.undo_label(), Some("Move Assembly 1"));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
}

#[test]
fn a_surface_assembly_moves_to_another_tube_with_its_angle() {
    let (mut app, [_, tube, transition]) = fitted();
    let fins = finned(&mut app, tube, 0.1);
    app.ctx.select_one(Some(fins));
    group(&mut app);
    let instance = app.ctx.doc.rocket().instances()[0].id;
    assert_eq!(app.ctx.doc.rocket().assemblies()[0].kind(), FragmentKind::Surface);
    let before = rocket(&app);

    vp(&mut app, Vp::Grab(Pick::Radial { id: fins, instance: 0 }));
    assert!(app.drag.radial.is_some() && app.drag.instance.is_some() && app.ctx.doc.rocket().radial(fins).is_none());
    vp(&mut app, Vp::Surface(Some(target(transition, 0.0, 1.0)), false));
    vp(&mut app, Vp::DropRadial);
    let moved = app.ctx.doc.rocket().radial(fins).unwrap();
    assert_eq!((moved.parent, moved.count), (transition, 3));
    assert!((moved.angle - 1.0).abs() < 1e-9);
    assert!(matches!(app.ctx.doc.rocket().placement(instance), Some(Placement::Surface { host, .. }) if host == transition));
    assert_eq!(app.ctx.doc.undo_label(), Some("Move Assembly 1"));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
}

#[test]
fn no_part_is_dropped_inside_an_instance_and_the_part_menu_of_a_member_is_the_assemblys() {
    let (mut app, [_, tube, _]) = fitted();
    drag::place(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 3, PartKind::BodyTube { length: 0.3, diameter: 0.1 });
    app.after_update();
    app.ctx.select_parts(&[tube, app.ctx.doc.rocket().parts()[3].id]);
    // Tube and the transition between them are not one run, but the transition is too: group the last two instead.
    let (transition, last) = (app.ctx.doc.rocket().parts()[2].id, app.ctx.doc.rocket().parts()[3].id);
    app.ctx.select_parts(&[transition, last]);
    group(&mut app);
    assert_eq!(app.ctx.doc.rocket().instances().len(), 1);
    // The node between the two members is not offered to a part from the bin.
    let kind = PartKind::BodyTube { length: 0.1, diameter: 0.1 };
    assert!(app.ctx.doc.rocket().nodes_for(&kind).iter().all(|&(i, _)| i != 3), "{:?}", app.ctx.doc.rocket().nodes_for(&kind));
    // Right-click on a member: the menu is Ungroup / Focus / Delete assembly; Ungroup selects the instance first.
    let _ = app.update(Message::Cursor(Point::new(300.0, 300.0)));
    app.ctx.peek_one(last);
    let _ = app.update(Message::OpenPartMenu(last));
    let _ = app.update(Message::PartMenu(part_menu::Action::Ungroup));
    assert!(app.ctx.doc.rocket().instances().is_empty(), "the menu's Ungroup worked on the whole instance");
}

#[test]
fn the_cue_and_the_drop_follow_the_cursor_against_the_bins_bounds_not_hover_order() {
    let (mut app, [_, tube, _]) = fitted();
    // As drawn: the bin down the left, its shelf in the lower part (window coordinates).
    let _ = app.update(Message::PartsBin(parts_bin::Message::BinBounds(iced::Rectangle::new(Point::new(0.0, 40.0), iced::Size::new(276.0, 720.0)))));
    let _ = app.update(Message::PartsBin(parts_bin::Message::ShelfBounds(iced::Rectangle::new(Point::new(0.0, 570.0), iced::Size::new(276.0, 190.0)))));
    let before = rocket(&app);
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));

    // Over the shelf: the save cue. Then over the list rows: the delete cue, whatever stale hover messages say.
    let _ = app.update(Message::Cursor(Point::new(100.0, 650.0)));
    assert_eq!(app.parts_bin.cue_words(BuildRef { core: &app.ctx, drag: &app.drag }), Some((parts_bin::DROP_TO_SAVE, false)));
    let _ = app.update(Message::Cursor(Point::new(100.0, 300.0)));
    over_shelf(&mut app, true);
    assert_eq!(app.parts_bin.cue_words(BuildRef { core: &app.ctx, drag: &app.drag }), Some((parts_bin::DROP_TO_DELETE, true)));
    // Released there: deleted, not grouped (the same answer the cue gave).
    let _ = app.update(Message::Released);
    assert!(app.ctx.doc.rocket().part(tube).is_none() && app.ctx.doc.rocket().instances().is_empty());
    assert_eq!(app.ctx.doc.undo_label(), Some("Delete part"));
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);

    // Released over the shelf: grouped.
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    let _ = app.update(Message::Cursor(Point::new(100.0, 650.0)));
    let _ = app.update(Message::Released);
    assert_eq!(app.ctx.doc.rocket().instances().len(), 1);
    // Out of the bin altogether: no cue, and a release puts the part back.
    let _ = app.update(Message::Undo);
    vp(&mut app, Vp::Grab(Pick::Axial(tube)));
    let _ = app.update(Message::Cursor(Point::new(600.0, 300.0)));
    assert_eq!(app.parts_bin.cue_words(BuildRef { core: &app.ctx, drag: &app.drag }), None);
    vp(&mut app, Vp::DropAxial);
}

#[test]
fn hovering_a_member_lights_the_whole_instance_in_the_viewport() {
    use bowshock_app_core::render::scene::HOVERED;
    use bowshock_app_core::render::solids::{LAYER_RADIAL, LAYER_SHELL};
    use bowshock_build::viewport::manipulate::Hover;
    let (mut app, [_, tube, _], _, _) = grouped();
    let _ = app.update(Message::Cancel);
    let lit = |app: &App, layer: f32| app.viewport.mesh().vertices.iter().any(|v| v.state == HOVERED && v.layer == layer);
    // Hovering the tube lights its fins too (they are one instance).
    vp(&mut app, Vp::Hover(Hover::Part(tube)));
    app.after_update();
    assert!(lit(&app, LAYER_SHELL) && lit(&app, LAYER_RADIAL), "the tube and its fins are both hovered");
    // A part that is not a member lights alone.
    let nose = app.ctx.doc.rocket().parts()[0].id;
    vp(&mut app, Vp::Hover(Hover::Part(nose)));
    app.after_update();
    assert!(lit(&app, LAYER_SHELL) && !lit(&app, LAYER_RADIAL), "only the nose");
}
