//! The inspector's multi-selection edits against a real app.

use crate::app::{App, Message as AppMessage, Selection};
use bowshock_build::build::inspector::edit::Field;
use bowshock_build::build::inspector::multi::*;
use bowshock_build::build::inspector::{Message, State};
use bowshock_model::{Dim, Finish, MaterialId, MaterialKind, PartId};

/// The example app with the nose (index 0) and the first body tube (index 1) selected, and their diameters equal.
fn app() -> (App, State, Vec<PartId>) {
    let mut app = App::with_example();
    let ids: Vec<PartId> = vec![app.ctx().doc.rocket().parts()[0].id, app.ctx().doc.rocket().parts()[1].id];
    let d = app.ctx().doc.rocket().dim(ids[1], Dim::Diameter).unwrap();
    app.ctx_mut().doc.edit("Match", |r| {
        r.set_dim(ids[0], Dim::Diameter, d);
    });
    app.ctx_mut().select_parts(&ids);
    app.sync();
    (app, State::new(), ids)
}

fn send(app: &mut App, state: &mut State, message: Message) {
    let _ = state.update(message, &mut app.build_ctx());
    app.sync();
}

#[test]
fn only_the_fields_every_part_has_are_shown() {
    let (app, _, ids) = app();
    let rocket = app.ctx().doc.rocket();
    let dims = shared_dims(rocket, &ids, &GEOMETRY_DIMS);
    let names: Vec<&str> = dims.iter().map(|f| f.label).collect();
    // A nose cone and a tube share length, diameter and wall; the nose's shape and a tube's missing shape do not.
    assert_eq!(names, ["Length", "Diameter", "Wall"]);
    // A fin set adds nothing in common with an axial part.
    let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).map(|r| r.id).unwrap();
    assert!(shared_dims(rocket, &[ids[1], fins], &GEOMETRY_DIMS).is_empty());
    assert!(shared_dims(rocket, &[ids[1], fins], &POSITION_DIMS).is_empty());
}

#[test]
fn equal_values_show_and_differing_values_are_mixed() {
    let (app, _, ids) = app();
    let rocket = app.ctx().doc.rocket();
    let dims = shared_dims(rocket, &ids, &GEOMETRY_DIMS);
    let by = |label: &str| dims.iter().find(|f| f.label == label).unwrap().value;
    assert!(matches!(by("Diameter"), Shared::Same(_)), "the diameters were made equal");
    assert_eq!(by("Length"), Shared::Mixed, "a nose and a tube differ in length");
    // The widget shows the `—` placeholder (an empty buffer) for a mixed value and the number otherwise.
    assert_eq!(by("Length").value(), None);
}

#[test]
fn typing_a_value_sets_every_part_in_one_undo_step() {
    let (mut app, mut state, ids) = app();
    let before: Vec<f64> = ids.iter().map(|id| app.ctx().doc.rocket().dim(*id, Dim::Wall).unwrap()).collect();
    send(&mut app, &mut state, Message::Edit(Field::Dim(Dim::Wall), 0.0025, false));
    for id in &ids {
        assert_eq!(app.ctx().doc.rocket().dim(*id, Dim::Wall), Some(0.0025));
    }
    assert_eq!(app.ctx().selected_parts(), ids, "the selection survives the edit");
    let _ = app.update(AppMessage::Undo);
    let after: Vec<f64> = ids.iter().map(|id| app.ctx().doc.rocket().dim(*id, Dim::Wall).unwrap()).collect();
    assert_eq!(after, before, "one undo restores both");
    assert_eq!(app.ctx().selected_parts(), ids);
    let _ = app.update(AppMessage::Redo);
    assert_eq!(app.ctx().doc.rocket().dim(ids[0], Dim::Wall), Some(0.0025));
    assert_eq!(app.ctx().doc.rocket().dim(ids[1], Dim::Wall), Some(0.0025));
}

#[test]
fn a_scrub_across_the_selection_is_one_step() {
    let (mut app, mut state, ids) = app();
    let before: Vec<f64> = ids.iter().map(|id| app.ctx().doc.rocket().dim(*id, Dim::Wall).unwrap()).collect();
    for w in [0.0021, 0.0022, 0.0024] {
        send(&mut app, &mut state, Message::Edit(Field::Dim(Dim::Wall), w, true));
    }
    send(&mut app, &mut state, Message::Edit(Field::Dim(Dim::Wall), 0.0024, false));
    let _ = app.update(AppMessage::Undo);
    let after: Vec<f64> = ids.iter().map(|id| app.ctx().doc.rocket().dim(*id, Dim::Wall).unwrap()).collect();
    assert_eq!(after, before);
}

#[test]
fn material_and_finish_apply_to_all() {
    let (mut app, mut state, ids) = app();
    send(&mut app, &mut state, Message::Material(MaterialId::FIBERGLASS));
    send(&mut app, &mut state, Message::Finish(Finish::ALL[1]));
    let rocket = app.ctx().doc.rocket();
    assert_eq!(shared_material(rocket, &ids), Some((MaterialKind::Bulk, Shared::Same(MaterialId::FIBERGLASS))));
    assert_eq!(shared_finish(rocket, &ids), Some(Shared::Same(Finish::ALL[1])));
    let _ = app.update(AppMessage::Undo);
    let rocket = app.ctx().doc.rocket();
    assert_eq!(shared_finish(rocket, &ids).map(Shared::value), Some(Some(rocket.part(ids[0]).unwrap().finish)));
    assert_ne!(shared_finish(rocket, &ids), Some(Shared::Same(Finish::ALL[1])), "the finish step is undone on its own");
    // Different materials read as mixed.
    let mut r = rocket.clone();
    r.set_material(ids[0], MaterialId::BALSA);
    r.set_material(ids[1], MaterialId::CARDBOARD);
    assert_eq!(shared_material(&r, &ids), Some((MaterialKind::Bulk, Shared::Mixed)));
}

#[test]
fn the_mass_override_applies_to_all_and_totals_sum() {
    let (mut app, mut state, ids) = app();
    let rocket = app.ctx().doc.rocket();
    let row = mass_row(rocket, &ids).unwrap();
    let sum: f64 = ids.iter().map(|id| rocket.component_mass(*id).unwrap().mass).sum();
    assert!((row.total - sum).abs() < 1e-12);
    assert!(!row.any_overridden);
    send(&mut app, &mut state, Message::Edit(Field::MassOverride, 0.05, false));
    let row = mass_row(app.ctx().doc.rocket(), &ids).unwrap();
    assert!(row.all_overridden);
    assert_eq!(row.mass, Shared::Same(0.05));
    send(&mut app, &mut state, Message::ClearOverride(Field::MassOverride));
    assert!(!mass_row(app.ctx().doc.rocket(), &ids).unwrap().any_overridden);
}

#[test]
fn the_view_builds_for_a_multi_selection() {
    let (app, state, _) = app();
    assert!(app.ctx().is_multi() && matches!(app.ctx().selection, Selection::Part(_)));
    let _ = state.view(app.ctx());
}

#[test]
fn a_custom_finish_applies_to_all_and_its_roughness_edits_all() {
    let (mut app, mut state, ids) = app();
    // Mixed finishes: `Custom…` starts at 60 µm.
    send(&mut app, &mut state, Message::Finish(Finish::ALL[0]));
    app.ctx_mut().doc.edit("Differ", |r| {
        r.set_finish(ids[1], Finish::Polished);
    });
    app.sync();
    assert_eq!(shared_finish(app.ctx().doc.rocket(), &ids), Some(Shared::Mixed));
    let options = bowshock_build::build::inspector::part::finish_options(None);
    assert_eq!((options[5].0, options[5].1.as_str()), (Finish::Custom(60_000), "Custom…"));
    send(&mut app, &mut state, Message::Finish(options[5].0));
    assert_eq!(shared_finish(app.ctx().doc.rocket(), &ids), Some(Shared::Same(Finish::Custom(60_000))));
    send(&mut app, &mut state, Message::Edit(Field::Roughness, 12.5e-6, false));
    assert_eq!(shared_finish(app.ctx().doc.rocket(), &ids), Some(Shared::Same(Finish::Custom(12_500))));
    let _ = app.update(AppMessage::Undo);
    assert_eq!(shared_finish(app.ctx().doc.rocket(), &ids), Some(Shared::Same(Finish::Custom(60_000))));
}
