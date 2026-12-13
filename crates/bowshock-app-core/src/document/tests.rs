use super::*;
use bowshock_model::{NoseShape, PartKind};

fn nose() -> PartKind {
    PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }
}

fn tube(length: f64) -> PartKind {
    PartKind::BodyTube { length, diameter: 0.1 }
}

#[test]
fn edits_undo_and_redo_one_step_each() {
    let mut doc = Document::default();
    assert!(!doc.is_dirty() && !doc.can_undo());
    doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
    let tube_id = doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
    assert!(doc.is_dirty());
    assert_eq!(doc.rocket().parts().len(), 2);
    assert_eq!(doc.undo().as_deref(), Some("Add tube"));
    assert_eq!(doc.rocket().parts().len(), 1);
    assert_eq!(doc.redo().as_deref(), Some("Add tube"));
    assert!(doc.rocket().part(tube_id).is_some());
    // A new edit clears redo.
    doc.undo();
    doc.edit("Add other", |r| r.insert(1, tube(0.3)).unwrap());
    assert!(!doc.can_redo());
    // An edit that changes nothing records nothing.
    let steps = doc.undo.len();
    doc.edit("Nothing", |_| ());
    assert_eq!(doc.undo.len(), steps);
}

fn cfd_table() -> bowshock_model::CfdTable {
    use bowshock_model::{CfdPoint, CfdQuality, CfdTable};
    let point = |mach: f64| CfdPoint {
        mach,
        cd: 0.4,
        friction: 0.1,
        pressure: 0.1,
        base: 0.1,
        fins: 0.1,
        other: 0.0,
        interference: 0.0,
        quality: CfdQuality::Converged,
        restart: None,
    };
    CfdTable {
        key: 1,
        geometry: 2,
        stage: 1,
        solved_at: 1_700_000_000,
        solve_seconds: 30.0,
        bands: false,
        backend: "GPU (Luma)".into(),
        fallback: None,
        altitude: 120.0,
        notes: Vec::new(),
        points: vec![point(0.5), point(1.0)],
        grid: Default::default(),
        lift: None,
        boattail: false,
        power_on: None,
    }
}

/// A build without the CFD solver still carries a stored table through undo, redo and the file.
#[test]
fn a_stored_cfd_table_survives_undo_and_the_file() {
    let mut doc = Document::default();
    doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
    doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
    let table = cfd_table();
    assert!(doc.rocket.store_cfd_table(table.clone()));
    // Undo and redo swap whole rockets; the table stays.
    doc.undo();
    assert_eq!(doc.rocket().parts().len(), 1);
    assert_eq!(doc.rocket().cfd_table(1), Some(&table));
    doc.redo();
    assert_eq!(doc.rocket().cfd_table(1), Some(&table));
    // And it is written with the document.
    let back = Rocket::from_bytes(&doc.rocket().to_bytes()).unwrap();
    assert_eq!(back.cfd_table(1), Some(&table));
}

#[cfg(feature = "cfd")]
#[test]
fn storing_a_cfd_table_is_not_an_edit() {
    let mut doc = Document::default();
    doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
    let table = cfd_table();
    let (revision, steps) = (doc.revision(), doc.undo.len());
    assert!(doc.store_cfd_table(table.clone()));
    assert_eq!((doc.revision(), doc.undo.len()), (revision, steps), "a table is a cache: no revision bump, no undo step");
    // A document with nothing to save is dirty once a table arrives.
    doc.replace(Rocket::default(), None);
    assert!(!doc.is_dirty());
    assert!(doc.store_cfd_table(table));
    assert!(doc.is_dirty());
}

#[test]
fn merged_edits_are_one_step_and_a_round_trip_is_none() {
    let mut doc = Document::default();
    doc.edit("Add", |r| r.insert(0, nose()).unwrap());
    let id = doc.rocket().parts()[0].id;
    let revision = doc.revision();
    for length in [0.21, 0.22, 0.25, 0.3] {
        let kind = PartKind::NoseCone { shape: NoseShape::TangentOgive, length, diameter: 0.1, tip_radius: 0.0 };
        doc.edit_merging("Resize", "resize", |r| r.set_kind(id, kind));
    }
    assert!(doc.revision() > revision);
    doc.seal();
    assert_eq!(doc.undo.len(), 2);
    assert_eq!(doc.undo().as_deref(), Some("Resize"));
    assert_eq!(doc.rocket().part(id).unwrap().kind.length(), 0.2);

    // A drag that ends where it started leaves no step.
    let steps = doc.undo.len();
    for length in [0.3, 0.2] {
        let kind = PartKind::NoseCone { shape: NoseShape::TangentOgive, length, diameter: 0.1, tip_radius: 0.0 };
        doc.edit_merging("Resize", "resize", |r| r.set_kind(id, kind));
    }
    doc.seal();
    assert_eq!(doc.undo.len(), steps);
}

#[test]
fn a_drag_is_one_step_and_cancelling_restores_everything() {
    let mut doc = Document::default();
    doc.edit("Add", |r| {
        r.insert(0, nose()).unwrap();
        let t = r.insert(1, tube(0.5)).unwrap();
        r.set_name(t, Some("Payload".to_string()));
        r.set_thickness(t, 0.004);
    });
    let tube_id = doc.rocket().parts()[1].id;
    let before = doc.rocket().clone();

    doc.begin_drag("Move part");
    assert!(doc.dragging() && !doc.can_undo());
    doc.drag_update(|r| r.remove(tube_id));
    assert!(doc.rocket().part(tube_id).is_none());
    assert!(!doc.end_drag(false));
    assert_eq!(doc.rocket(), &before);
    // The name and wall survived because the whole rocket came back.
    assert_eq!(doc.rocket().part(tube_id).unwrap().name.as_deref(), Some("Payload"));

    doc.begin_drag("Move part");
    doc.drag_update(|r| r.remove(tube_id));
    assert!(doc.end_drag(true));
    assert_eq!(doc.undo().as_deref(), Some("Move part"));
    assert_eq!(doc.rocket(), &before);
}

#[test]
fn save_and_load_round_trip() {
    let dir = std::env::temp_dir().join(format!("bowshock-document-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut doc = Document::default();
    assert!(matches!(doc.save(&SaveInfo::anonymous()), Err(DocError::NoPath)));
    doc.edit("Add", |r| {
        r.insert(0, nose()).unwrap();
        r.insert(1, tube(0.5)).unwrap();
    });
    assert!(doc.is_dirty());
    // The extension is added when missing.
    doc.save_as(&dir.join("rocket"), &SaveInfo::anonymous()).unwrap();
    assert!(!doc.is_dirty());
    assert_eq!(doc.path().unwrap(), dir.join("rocket.bowshock"));
    assert_eq!(doc.title(), "rocket");

    let mut other = Document::default();
    other.load(&dir.join("rocket.bowshock"), |_| {}).unwrap();
    assert_eq!(other.rocket(), doc.rocket());
    assert!(!other.is_dirty() && !other.can_undo());

    // Edit, save again in place; a bad file leaves the open document alone.
    other.edit("Longer", |r| {
        let id = r.parts()[1].id;
        r.set_kind(id, tube(0.6));
    });
    assert!(other.is_dirty());
    other.save(&SaveInfo::anonymous()).unwrap();
    assert!(!other.is_dirty());
    // Plain text (including the old JSON format) is refused with the plain message.
    std::fs::write(dir.join("bad.bowshock"), "{\"format_version\":2}").unwrap();
    let refused = other.load(&dir.join("bad.bowshock"), |_| {});
    assert!(matches!(refused, Err(DocError::Format(FormatError::NotBowshock))));
    assert_eq!(refused.unwrap_err().to_string(), "Not a Bowshock document");
    assert_eq!(other.rocket().parts()[1].kind.length(), 0.6);
    let _ = std::fs::remove_dir_all(&dir);
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bowshock-document-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn stamped<'a>(app_version: &'a str, now: &'a str) -> SaveInfo<'a> {
    SaveInfo { app_version, now, ..SaveInfo::default() }
}

#[test]
fn saving_and_reopening_keeps_the_id_and_creation_and_updates_modified() {
    let dir = temp_dir("meta");
    let path = dir.join("a.bowshock");
    let mut doc = Document::default();
    doc.edit("Add", |r| {
        r.insert(0, nose()).unwrap();
        r.insert(1, tube(0.5)).unwrap();
    });
    let steps = doc.undo.len();
    doc.save_as(&path, &stamped("1.0.0", "2026-12-06T18:21:34Z")).unwrap();
    // The first save names the document; that is not an edit.
    let id = doc.rocket().info.id.clone();
    assert_eq!(id.len(), 32);
    assert_eq!((doc.rocket().info.created.as_str(), doc.rocket().info.created_with.as_str()), ("2026-12-06T18:21:34Z", "1.0.0"));
    assert!(!doc.is_dirty() && doc.undo.len() == steps);
    let first = Rocket::from_file(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!((first.meta.id.as_str(), first.meta.modified.as_str()), (id.as_str(), "2026-12-06T18:21:34Z"));

    // Opened and saved again (by a later version a day on): same id, same creation, new modification.
    let mut again = Document::open(&path).unwrap();
    assert_eq!(again.rocket().info.id, id);
    again.edit("Longer", |r| {
        let tube_id = r.parts()[1].id;
        r.set_kind(tube_id, tube(0.6));
    });
    again.save(&stamped("1.1.0", "2026-12-07T09:00:00Z")).unwrap();
    let second = Rocket::from_file(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(second.meta.id, id);
    assert_eq!((second.meta.created.as_str(), second.meta.created_with.as_str()), ("2026-12-06T18:21:34Z", "1.0.0"));
    assert_eq!((second.meta.modified.as_str(), second.meta.written_with.as_str()), ("2026-12-07T09:00:00Z", "1.1.0"));
    assert_eq!(second.rocket.info.id, id);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn undoing_past_the_first_save_keeps_the_documents_id() {
    let dir = temp_dir("undo-id");
    let mut doc = Document::default();
    doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
    doc.save_as(&dir.join("a.bowshock"), &stamped("1.0.0", "2026-12-06T18:21:34Z")).unwrap();
    let id = doc.rocket().info.id.clone();
    doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
    assert_eq!(doc.undo().as_deref(), Some("Add tube"));
    assert_eq!(doc.undo().as_deref(), Some("Add nose"));
    assert_eq!(doc.rocket().info.id, id, "the snapshot before the first save has no id; the document keeps its own");
    assert_eq!(doc.rocket().info.created, "2026-12-06T18:21:34Z");
    assert_eq!(doc.redo().as_deref(), Some("Add nose"));
    assert_eq!(doc.rocket().info.id, id);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_from_a_newer_minor_is_noted_until_it_is_saved_over() {
    let dir = temp_dir("newer");
    let path = dir.join("n.bowshock");
    let mut doc = Document::default();
    doc.edit("Add", |r| r.insert(0, nose()).unwrap());
    doc.save_as(&path, &SaveInfo::anonymous()).unwrap();
    assert_eq!(doc.newer_format(), None);
    assert_eq!(doc.file_hash(), Some(fnv1a(&std::fs::read(&path).unwrap())));

    // A 1.9 writer (the version is the header's minor at bytes 10..12; it still requires only what this app reads).
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[10..12].copy_from_slice(&9u16.to_le_bytes());
    std::fs::write(&path, &bytes).unwrap();
    let mut opened = Document::open(&path).unwrap();
    assert_eq!(opened.newer_format(), Some(FormatVersion { major: 1, minor: 9 }));
    assert_eq!(opened.file_hash(), Some(fnv1a(&bytes)));
    // `load` keeps both; a replacement clears them.
    let mut loaded = Document::default();
    loaded.load(&path, |_| {}).unwrap();
    assert_eq!((loaded.newer_format(), loaded.file_hash()), (opened.newer_format(), opened.file_hash()));
    opened.save(&SaveInfo::anonymous()).unwrap();
    assert_eq!(opened.newer_format(), None);
    loaded.new_document();
    assert_eq!((loaded.newer_format(), loaded.file_hash()), (None, None));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn history_is_shared_trimmed_and_restorable() {
    let mut doc = Document::default();
    doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
    doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
    doc.undo();
    let history = doc.history();
    assert_eq!((history.undo.len(), history.redo.len()), (1, 1));
    assert!(Arc::ptr_eq(&history.undo[0].rocket, &doc.history().undo[0].rocket), "no rocket is copied");

    // A restored document is dirty, at its path, with the history it was given.
    let restored = Document::restored(doc.rocket().clone(), Some(PathBuf::from("/x/a.bowshock")), history.clone());
    assert!(restored.is_dirty() && restored.can_undo() && restored.can_redo());
    assert_eq!(restored.path(), Some(Path::new("/x/a.bowshock")));
    assert_eq!((restored.undo_label(), restored.redo_label()), (Some("Add nose"), Some("Add tube")));
    assert_ne!(restored.revision(), Document::default().revision());

    // Setting a history keeps the rocket, path and dirty flag, and only the most recent steps.
    let step = |n: usize| HistoryStep { rocket: Arc::new(Rocket::default()), label: format!("step {n}"), shift: 0.0 };
    let long = History { undo: (0..MAX_UNDO + 5).map(step).collect(), redo: Vec::new() };
    let mut clean = Document::default();
    let revision = clean.revision();
    clean.set_history(long);
    assert_eq!(clean.undo.len(), MAX_UNDO);
    assert_eq!(clean.undo_label(), Some(format!("step {}", MAX_UNDO + 4).as_str()));
    assert_eq!(clean.undo[0].label, "step 5");
    assert!(!clean.is_dirty() && clean.revision() == revision);
}

/// A centering ring dropped across a fin tab (a drag) moves the tab between the rings, with no need to toggle the tab.
#[test]
fn a_ring_dragged_across_a_fin_tab_moves_the_tab() {
    use bowshock_model::{Bulkhead, Hole, InternalKind, PartKind, RadialKind};
    let mut r = Rocket::default();
    let tube = r.insert(0, PartKind::BodyTube { diameter: 0.1, length: 0.4 }).unwrap();
    r.attach_internal(tube, 0.1, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 }).unwrap();
    let fins = r.attach_radial(tube, 0.2, 0.0, 3, RadialKind::FinSet { root_chord: 0.2, tip_chord: 0.08, span: 0.08, sweep: 0.08, thickness: 0.004 }).unwrap();
    assert!(r.add_fin_tab(fins));
    let mut doc = Document::new(r);
    doc.begin_drag("Place ring");
    doc.drag_update(|r| r.attach_internal(tube, 0.33, InternalKind::Bulkhead(Bulkhead::new(0.003).with_hole(Hole::Custom(0.054)))).unwrap());
    assert!(doc.end_drag(true));
    assert!(doc.rocket().fin_tab_issues(fins).is_empty(), "{:?}", doc.rocket().radial(fins).unwrap().tab);
}
