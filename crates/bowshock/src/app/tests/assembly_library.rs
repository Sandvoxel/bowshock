//! The assemblies library in the app: grouping saves, the shelf's `Library` section, placing, Update, Edit and Import from file.
//! Every test owns a scratch folder (`Env::for_tests` has no library), so none touches `~/.config/bowshock`.

use super::*;
use crate::app::{import, library, Mode};
use bowshock_build::assembly;
use bowshock_build::build::lanes;
use bowshock_build::build::parts_bin::shelf::MenuAction;
use bowshock_build::build::BuildCtx;
use bowshock_model::{AssemblyDef, AssemblyId, FragmentKind, InstanceId, Rocket};
use std::path::{Path, PathBuf};

/// A fresh, empty scratch folder under the system temp dir.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bowshock_assembly_library_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn assembly_files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> =
        std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".bowasm")).collect();
    names.sort();
    names
}

fn notice(app: &App) -> String {
    app.ctx.notice.as_ref().map(|(text, _)| text.clone()).unwrap_or_default()
}

/// The fitted nose, tube, transition of [`app`], over the library folder `dir`.
fn lib_app(dir: &Path) -> (App, [PartId; 3]) {
    let mut app = App::with_library(dir.to_path_buf());
    let ctx = &mut BuildCtx::new(&mut app.ctx, &mut app.drag);
    drag::place(ctx, 0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 });
    drag::place(ctx, 1, PartKind::BodyTube { length: 0.5, diameter: 0.1 });
    drag::place(ctx, 2, PartKind::Transition { length: 0.1, fore_diameter: 0.1, aft_diameter: 0.06 });
    app.after_update();
    let ids = [0, 1, 2].map(|i| app.ctx.doc.rocket().parts()[i].id);
    land(&mut app, Vp::Fit(iced::Size::new(900.0, 560.0)));
    (app, ids)
}

/// Cmd+G on `ids`.
fn group_of(app: &mut App, ids: &[PartId]) {
    app.ctx.select_parts(ids);
    let _ = app.update(Message::Key(KeyPress { key: keyboard::Key::Character("g".into()), modifiers: keyboard::Modifiers::COMMAND, captured: false }));
}

/// The tube with fins on it, grouped as `Assembly 1`: saved to the library by the grouping.
fn grouped_in(dir: &Path) -> (App, [PartId; 3], AssemblyId) {
    let (mut app, ids) = lib_app(dir);
    finned(&mut app, ids[1], 0.1);
    group_of(&mut app, &[ids[1]]);
    let id = app.ctx.doc.rocket().assemblies()[0].identity.clone();
    (app, ids, id)
}

fn rocket(app: &App) -> Rocket {
    app.ctx.doc.rocket().clone()
}

fn bin(app: &mut App, message: parts_bin::Message) {
    let task = app.update(Message::PartsBin(message));
    deliver(app, task);
}

/// Feeds back what `task` produces at once (a request the screen sent, such as opening the file `Edit` names), as the runtime
/// does on the next update.
fn deliver(app: &mut App, task: iced::Task<Message>) {
    use iced_test::futures::futures::{FutureExt, StreamExt};
    use iced_test::runtime::Action;
    let Some(mut stream) = iced_test::runtime::task::into_stream(task) else { return };
    while let Some(Some(action)) = stream.next().now_or_never() {
        if let Action::Output(message) = action {
            let next = app.update(message);
            deliver(app, next);
        }
    }
}

/// Right click on a `This rocket` tile and choose `action`.
fn rocket_menu(app: &mut App, id: &AssemblyId, action: MenuAction) {
    bin(app, parts_bin::Message::TileMenu(id.clone()));
    bin(app, parts_bin::Message::MenuAction(action));
}

/// Right click on a `Library` tile and choose `action`.
fn library_menu(app: &mut App, id: &AssemblyId, action: MenuAction) {
    bin(app, parts_bin::Message::LibraryTileMenu(id.clone()));
    bin(app, parts_bin::Message::MenuAction(action));
}

/// Another Bowshock opens the library's file of `id`, lengthens its first part and saves: the library holds version + 1.
fn edit_elsewhere(dir: &Path, id: &AssemblyId) {
    let mut other = App::with_library(dir.to_path_buf());
    let path = other.ctx.library.get(id).expect("the library has it").path.clone();
    let _ = other.update(Message::OpenPath(Some(path)));
    assert!(other.ctx.assembly_doc.is_some());
    let first = other.ctx.doc.rocket().parts()[0].id;
    other.ctx.doc.edit("Longer", |r| r.set_dim(first, Dim::Length, 0.9));
    let _ = other.update(Message::Save);
    assert!(!other.ctx.doc.is_dirty(), "saved: {}", notice(&other));
}

/// Places an instance of `id` at the aft end of the stack, as a drag out of a tile does.
fn place_aft(app: &mut App, id: &AssemblyId) -> InstanceId {
    assert!(drag::start_assembly(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), id));
    app.after_update();
    let aft = app.ctx.doc.rocket().parts().len();
    vp(app, Vp::SnapNode(Some(aft)));
    vp(app, Vp::DropAxial);
    app.ctx.doc.rocket().instances().last().unwrap().id
}

#[test]
fn grouping_writes_one_library_file_and_a_rescan_lists_it() {
    let dir = scratch("group");
    let (mut app, _, id) = grouped_in(&dir);
    let def = app.ctx.doc.rocket().assembly(&id).unwrap().clone();

    // One file, named after the assembly and the first eight digits of its identity, holding the definition.
    let files = assembly_files(&dir);
    assert_eq!(files, [format!("assembly-1-{}.bowasm", &id.as_str()[..8])]);
    assert_eq!(files[0], library::file_name(&def));
    assert_eq!(AssemblyDef::from_bytes(&std::fs::read(dir.join(&files[0])).unwrap()).unwrap(), def);
    assert_eq!(app.ctx.library.entries().len(), 1);
    assert_eq!(app.ctx.library.def(&id), Some(&def));
    assert_eq!(notice(&app), "Saved to library");
    // No temporary file is left beside it (the write is a temporary file renamed over the target).
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);

    // Another app on the same folder lists it at start-up.
    assert_eq!(App::with_library(dir.clone()).ctx.library.def(&id), Some(&def));

    // A file another window adds is seen by a rescan (the window gaining focus), not before; one that is not an assembly is ignored.
    let mut other = def.clone();
    other.identity = AssemblyId::random();
    other.name = "Second".into();
    std::fs::write(dir.join(library::file_name(&other)), other.to_bytes()).unwrap();
    std::fs::write(dir.join("notes.txt"), "not an assembly").unwrap();
    assert_eq!(app.ctx.library.entries().len(), 1, "nothing watches the folder");
    let _ = app.update(Message::Focused);
    assert_eq!(app.ctx.library.entries().len(), 2);
    assert_eq!(app.ctx.library.skipped(), 0);
    // Cheap: with nothing changed a refresh reads nothing and says so.
    assert!(!app.ctx.library.refresh());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_cannot_be_read_is_skipped_and_counted_never_fatal() {
    let dir = scratch("unreadable");
    let (mut app, _, id) = grouped_in(&dir);
    std::fs::write(dir.join("junk.bowasm"), b"this is not an assembly").unwrap();
    let mut truncated = std::fs::read(dir.join(&assembly_files(&dir)[0])).unwrap();
    truncated.truncate(truncated.len() / 2);
    std::fs::write(dir.join("half.bowasm"), truncated).unwrap();
    std::fs::write(dir.join("rocket.bowasm"), rocket(&app).to_bytes()).unwrap();
    let _ = app.update(Message::Focused);
    assert_eq!(app.ctx.library.skipped(), 3);
    assert_eq!(app.ctx.library.entries().len(), 1, "the good one is listed");
    assert!(app.ctx.library.def(&id).is_some());
    // A fresh scan of the same folder says the same, and the Storage page counts them.
    let fresh = App::with_library(dir.clone());
    assert_eq!((fresh.ctx.library.entries().len(), fresh.ctx.library.skipped()), (1, 3));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_second_app_on_the_same_folder_places_the_library_assembly_into_an_empty_rocket_in_one_undo_step() {
    let dir = scratch("place");
    let (_, _, id) = grouped_in(&dir);

    let mut second = App::with_library(dir.clone());
    land(&mut second, Vp::Fit(iced::Size::new(900.0, 560.0)));
    let empty = rocket(&second);
    assert!(empty.assemblies().is_empty());
    // Carried off the library tile: the rocket has the definition for the length of the drag (the overlays read it there) ...
    assert!(drag::start_assembly(&mut BuildCtx::new(&mut second.ctx, &mut second.drag), &id));
    assert!(second.ctx.doc.rocket().assembly(&id).is_some());
    // ... and a drag that does not land leaves the rocket exactly as it was.
    let _ = second.update(Message::Cancel);
    assert_eq!(second.ctx.doc.rocket(), &empty);

    place_aft(&mut second, &id);
    let r = second.ctx.doc.rocket();
    assert_eq!((r.assemblies().len(), r.instances().len()), (1, 1), "the definition came with the placement");
    assert_eq!(r.assemblies()[0].identity, id);
    assert_eq!(second.ctx.doc.undo_label(), Some("Place Assembly 1"));
    let _ = second.update(Message::Undo);
    assert_eq!(second.ctx.doc.rocket(), &empty, "one undo step takes the placement and the definition out");
    let _ = second.update(Message::Redo);
    assert_eq!(second.ctx.doc.rocket().instances().len(), 1);
    // The library is as it was (placing writes nothing to it).
    assert_eq!(assembly_files(&dir).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clicking_a_library_tile_to_place_picks_it_up_and_the_rockets_own_version_is_what_is_placed() {
    let dir = scratch("clickplace");
    let (mut app, _, id) = grouped_in(&dir);
    // The library moves on to version 2 while this rocket keeps version 1.
    edit_elsewhere(&dir, &id);
    let _ = app.update(Message::Focused);
    assert_eq!(app.ctx.library.def(&id).unwrap().version, 2);
    let mine = app.ctx.doc.rocket().assembly(&id).unwrap().clone();
    assert_eq!(mine.version, 1);

    app.ctx.set_click_to_place(true);
    bin(&mut app, parts_bin::Message::TilePress(id.clone()));
    let _ = app.update(Message::Released);
    let carry = app.drag.instance.as_ref().expect("clicking to place picks the instance up");
    assert!(carry.library.is_none(), "the rocket has the assembly: its own version is placed, updating is Update's business");
    let at = app.ctx.doc.rocket().parts().len();
    vp(&mut app, Vp::SnapNode(Some(at)));
    vp(&mut app, Vp::PlaceHere);
    let r = app.ctx.doc.rocket();
    assert_eq!(r.assembly(&id).unwrap().version, 1);
    assert!(r.instances().iter().all(|i| i.version == 1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn deleting_the_library_file_leaves_the_open_rockets_assembly_and_instances_alone() {
    let dir = scratch("delete");
    let (mut app, _, id) = grouped_in(&dir);
    place_aft(&mut app, &id);
    let before = rocket(&app);
    assert_eq!(app.ctx.doc.rocket().instances().len(), 2);

    // Delete on the Library tile's menu: the file goes at once, with no check for use.
    library_menu(&mut app, &id, MenuAction::Delete);
    assert!(assembly_files(&dir).is_empty());
    assert!(app.ctx.library.entries().is_empty(), "the Library tile is gone");
    assert_eq!(notice(&app), "Assembly 1 deleted from your library · rockets keep their copy");
    assert_eq!(app.ctx.doc.rocket(), &before, "the rocket is not touched");
    assert_eq!(app.ctx.doc.undo_label(), Some("Place Assembly 1"), "deleting from the library is no step of the rocket");
    // It stays a This rocket assembly, no update mark, and Add to my library puts it back under the same identity.
    assert!(assembly::update_for(&app.ctx, &id).is_none());
    rocket_menu(&mut app, &id, MenuAction::AddToLibrary);
    assert_eq!(app.ctx.library.def(&id), app.ctx.doc.rocket().assembly(&id));
    assert_eq!(notice(&app), "Assembly 1 added to your library");
    // Offered only while the library has none: a second Add says so and writes nothing.
    assert!(!assembly::add_to_library(&mut app.ctx, &id));
    assert_eq!(assembly_files(&dir).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_newer_library_version_marks_the_tile_and_update_changes_every_instance_in_one_undo_step() {
    let dir = scratch("update");
    let (mut app, [_, tube, _], id) = grouped_in(&dir);
    place_aft(&mut app, &id);
    assert_eq!(app.ctx.doc.rocket().instances().len(), 2);
    // Equal versions: no mark.
    assert!(assembly::update_for(&app.ctx, &id).is_none() && assembly::outdated(&app.ctx).is_empty());
    let before = rocket(&app);

    // Another window saves a longer tube; this one picks it up when it is focused.
    edit_elsewhere(&dir, &id);
    assert!(assembly::update_for(&app.ctx, &id).is_none(), "nothing happens until the folder is looked at");
    let _ = app.update(Message::Focused);
    let newer = assembly::update_for(&app.ctx, &id).expect("the tile shows the update mark").clone();
    assert_eq!(newer.version, 2);
    assert_eq!(assembly::outdated(&app.ctx), std::slice::from_ref(&id));
    assert_eq!(app.ctx.doc.rocket(), &before, "nothing happens automatically");

    rocket_menu(&mut app, &id, MenuAction::Update);
    assert_eq!(app.ctx.doc.undo_label(), Some("Update Assembly 1"));
    assert_eq!(notice(&app), "Assembly 1 updated in 2 places");
    let r = app.ctx.doc.rocket();
    assert_eq!(r.assembly(&id).unwrap().version, 2);
    let lengths: Vec<f64> = r.instances().iter().flat_map(|i| r.members(i.id)).filter_map(|m| r.part(m)).map(|p| p.kind.length()).collect();
    assert_eq!(lengths, [0.9, 0.9], "every instance has the new tube: {lengths:?}");
    assert!(r.instances().iter().all(|i| i.version == 2));
    assert!(assembly::update_for(&app.ctx, &id).is_none(), "up to date: the mark is gone");
    let _ = tube;
    // One undo step puts all of it back.
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
    assert!(assembly::update_for(&app.ctx, &id).is_some(), "and the mark is back");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_mark_when_the_rockets_version_is_newer_or_the_same() {
    let dir = scratch("nomark");
    let (mut app, _, id) = grouped_in(&dir);
    // Edited here: the rocket's copy is newer than the library's (a document edit that does not push).
    app.ctx.doc.edit("Rename", |r| r.rename_assembly(&id, "Booster").unwrap());
    assert_eq!(app.ctx.doc.rocket().assembly(&id).unwrap().version, 2);
    assert_eq!(app.ctx.library.def(&id).unwrap().version, 1);
    assert!(assembly::update_for(&app.ctx, &id).is_none());
    // The tile menu then has no Update (the rows are chosen by `update_for`), and Update says it is up to date.
    assert!(!assembly::update(&mut app.ctx, &id));
    assert_eq!(notice(&app), "Already up to date");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn renaming_a_rocket_copy_that_came_from_the_library_updates_the_library_copy_and_each_side_otherwise_acts_alone() {
    let dir = scratch("rename");
    let (mut app, _, id) = grouped_in(&dir);

    // This rocket's tile: the library's copy follows (same identity, newer version), so there is no update mark.
    rocket_menu(&mut app, &id, MenuAction::Rename);
    let _ = app.update(Message::PartsBin(parts_bin::Message::RenameInput("Avionics bay".into())));
    let _ = app.update(Message::PartsBin(parts_bin::Message::RenameCommit));
    let (mine, lib) = (app.ctx.doc.rocket().assembly(&id).unwrap().clone(), app.ctx.library.def(&id).unwrap().clone());
    assert_eq!((mine.name.as_str(), mine.version), ("Avionics bay", 2));
    assert_eq!(lib, mine);
    assert_eq!(assembly_files(&dir), [format!("avionics-bay-{}.bowasm", &id.as_str()[..8])], "one file, named after the new name");
    assert!(assembly::update_for(&app.ctx, &id).is_none());

    // The Library tile: only the library's copy is renamed; the rocket shows the update mark.
    library_menu(&mut app, &id, MenuAction::Rename);
    assert_eq!(app.parts_bin.shelf().renaming(), Some(&id));
    let _ = app.update(Message::PartsBin(parts_bin::Message::RenameInput("Payload bay".into())));
    let _ = app.update(Message::PartsBin(parts_bin::Message::RenameCommit));
    assert_eq!(app.ctx.library.def(&id).unwrap().name, "Payload bay");
    assert_eq!(app.ctx.doc.rocket().assembly(&id).unwrap().name, "Avionics bay");
    assert!(assembly::update_for(&app.ctx, &id).is_some());

    // Duplicate on the Library tile: a new identity in the library only; on the rocket's tile: in the rocket only.
    library_menu(&mut app, &id, MenuAction::Duplicate);
    assert_eq!(app.ctx.library.entries().len(), 2);
    assert_eq!(app.ctx.doc.rocket().assemblies().len(), 1);
    rocket_menu(&mut app, &id, MenuAction::Duplicate);
    assert_eq!(app.ctx.doc.rocket().assemblies().len(), 2);
    assert_eq!(app.ctx.library.entries().len(), 2);
    let copy = app.ctx.doc.rocket().assemblies()[1].identity.clone();
    assert!(app.ctx.library.def(&copy).is_none(), "a duplicate here is not in the library until it is added");
    rocket_menu(&mut app, &copy, MenuAction::AddToLibrary);
    assert_eq!(app.ctx.library.entries().len(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn library_rename_touches_the_library_entry_only() {
    let dir = scratch("librename");
    let (mut app, _, id) = grouped_in(&dir);
    let before = app.ctx.doc.rocket().assembly(&id).unwrap().clone();
    assert!(assembly::update_for(&app.ctx, &id).is_none());

    assembly::library_rename(&mut app.ctx, &id, "  Payload bay ");
    let lib = app.ctx.library.def(&id).unwrap();
    assert_eq!((lib.name.as_str(), lib.version), ("Payload bay", before.version + 1));
    assert_eq!(app.ctx.doc.rocket().assembly(&id), Some(&before), "the rocket's copy is untouched");
    assert_eq!(assembly::update_for(&app.ctx, &id).map(|d| d.name.as_str()), Some("Payload bay"), "the rocket's tile shows the update mark");
    assert_eq!(assembly::outdated(&app.ctx), std::slice::from_ref(&id));

    // Same name or an empty one changes nothing.
    assembly::library_rename(&mut app.ctx, &id, "Payload bay");
    assembly::library_rename(&mut app.ctx, &id, "   ");
    assert_eq!(app.ctx.library.def(&id).unwrap().version, before.version + 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn update_all_brings_every_out_of_date_assembly_up_in_one_undo_step() {
    let dir = scratch("updateall");
    let (mut app, [_, tube, transition], first) = grouped_in(&dir);
    group_of(&mut app, &[transition]);
    let second = app.ctx.doc.rocket().assemblies()[1].identity.clone();
    assert_eq!(app.ctx.library.entries().len(), 2);
    place_aft(&mut app, &second);
    let _ = tube;
    let before = rocket(&app);

    // The library's copies are renamed (a newer version each).
    for (id, name) in [(&first, "Booster"), (&second, "Boat tail")] {
        library_menu(&mut app, id, MenuAction::Rename);
        let _ = app.update(Message::PartsBin(parts_bin::Message::RenameInput(name.into())));
        let _ = app.update(Message::PartsBin(parts_bin::Message::RenameCommit));
    }
    assert_eq!(assembly::outdated(&app.ctx).len(), 2);
    bin(&mut app, parts_bin::Message::UpdateAll);
    let r = app.ctx.doc.rocket();
    assert_eq!((r.assembly(&first).unwrap().name.as_str(), r.assembly(&second).unwrap().name.as_str()), ("Booster", "Boat tail"));
    assert!(assembly::outdated(&app.ctx).is_empty());
    assert_eq!(app.ctx.doc.undo_label(), Some("Update all"));
    assert_eq!(notice(&app), "2 assemblies updated in 3 places");
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before, "one step undoes both");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_stack_assembly_opens_as_a_document_of_just_its_parts_and_saving_bumps_the_version() {
    let dir = scratch("editstack");
    let (mut app, [_, tube, _], id) = grouped_in(&dir);
    app.ctx.doc.mark_saved();
    let def = app.ctx.library.def(&id).unwrap().clone();
    assert_eq!(def.kind(), FragmentKind::Stack);

    // Edit, in-process (no second window in a test): the window becomes the assembly.
    rocket_menu(&mut app, &id, MenuAction::Edit);
    let open = app.ctx.assembly_doc.clone().expect("the document is the assembly");
    assert_eq!((open.identity.clone(), open.version), (id.clone(), 1));
    assert_eq!(open.path, app.ctx.library.get(&id).unwrap().path);
    let doc = app.ctx.doc.rocket();
    assert_eq!(doc, &def.to_rocket(), "the fragment, nothing else");
    assert!(doc.stand_in().is_none() && doc.instances().is_empty() && doc.assemblies().is_empty());
    assert_eq!(app.ctx.doc.title(), "Assembly 1");
    assert!(!app.ctx.doc.is_dirty());
    let _ = tube;

    // Simulate and Analyze are refused (the top bar greys them); Build stays.
    let _ = app.update(Message::Mode(Mode::Simulate));
    let _ = app.update(Message::Mode(Mode::Analyze));
    assert_eq!(app.ctx.mode, Mode::Build);
    assert_eq!(notice(&app), crate::app::document::NO_FLIGHTS);
    let _ = app.update(Message::Run);
    assert_eq!(notice(&app), "An assembly has no flights");
    // Group is not offered, and nothing can be placed into an assembly.
    app.ctx.select_one(Some(app.ctx.doc.rocket().parts()[0].id));
    assert!(!bowshock_app_core::selection_set::can_group(&app.ctx));
    assert!(!drag::start_assembly(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), &id));

    // Edit (lengthen the tube) and Save: the same file, version 2, the document clean.
    let first = app.ctx.doc.rocket().parts()[0].id;
    app.ctx.doc.edit("Longer", |r| r.set_dim(first, Dim::Length, 0.9));
    assert!(app.ctx.doc.is_dirty());
    let _ = app.update(Message::Save);
    assert!(!app.ctx.doc.is_dirty());
    assert_eq!(notice(&app), "Saved Assembly 1 · version 2");
    let saved = AssemblyDef::from_bytes(&std::fs::read(&open.path).unwrap()).unwrap();
    assert_eq!((saved.identity.clone(), saved.version, saved.name.as_str()), (id.clone(), 2, "Assembly 1"));
    assert_eq!(saved.fragment.parts()[0].kind.length(), 0.9);
    assert_eq!(assembly_files(&dir).len(), 1, "the same file, not a second one");
    assert_eq!(app.ctx.library.def(&id), Some(&saved), "the library picked the new version up at once");
    // It round-trips: the saved definition opened again is the document.
    assert_eq!(saved.to_rocket().parts(), app.ctx.doc.rocket().parts());
    assert_eq!(app.ctx.assembly_doc.as_ref().unwrap().version, 2);
    // Saving again with nothing changed writes nothing.
    let _ = app.update(Message::Save);
    assert_eq!(notice(&app), "No changes to save");
    assert_eq!(AssemblyDef::from_bytes(&std::fs::read(&open.path).unwrap()).unwrap().version, 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_edit_in_the_first_window_picks_up_what_the_second_saved_through_the_library() {
    // The two-window story, in one process: the second window is a second app on the folder.
    let dir = scratch("twowindows");
    let (mut first, _, id) = grouped_in(&dir);
    let before = rocket(&first);
    edit_elsewhere(&dir, &id);
    assert_eq!(first.ctx.doc.rocket(), &before);
    let _ = first.update(Message::Focused);
    assert!(assembly::update_for(&first.ctx, &id).is_some());
    rocket_menu(&mut first, &id, MenuAction::Update);
    assert_eq!(first.ctx.doc.rocket().assembly(&id).unwrap().version, 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_surface_assembly_opens_with_a_locked_stand_in_host_and_an_invalid_edit_is_refused_with_the_errors_text() {
    let dir = scratch("editsurface");
    let (mut app, [_, tube, _]) = lib_app(&dir);
    let fins = finned(&mut app, tube, 0.1);
    group_of(&mut app, &[fins]);
    let id = app.ctx.doc.rocket().assemblies()[0].identity.clone();
    assert_eq!(app.ctx.doc.rocket().assemblies()[0].kind(), FragmentKind::Surface);
    app.ctx.doc.mark_saved();

    library_menu(&mut app, &id, MenuAction::Edit);
    assert!(app.ctx.assembly_doc.is_some());
    let host = app.ctx.doc.rocket().stand_in().expect("a surface assembly is edited on a stand-in host tube");
    assert_eq!(app.ctx.doc.rocket().parts().len(), 1);
    assert_eq!(app.ctx.doc.rocket().radials().len(), 1);

    // The host cannot be selected, moved, resized or deleted.
    let before = rocket(&app);
    app.ctx.select_one(Some(host));
    app.sync();
    assert_eq!(app.ctx.selection, Selection::None);
    app.ctx.selection = Selection::Part(host);
    app.sync();
    assert_eq!(app.ctx.selection, Selection::None, "a selection of the host is dropped");
    vp(&mut app, Vp::Grab(Pick::Axial(host)));
    assert!(!app.drag.in_hand() && !app.ctx.doc.dragging());
    assert_eq!(notice(&app), "The host tube only shows where this assembly goes. It cannot be edited.");
    let _ = app.update(Message::Lanes(lanes::Message::MoveTo { id: host, start: 0.3 }));
    let _ = app.update(Message::Lanes(lanes::Message::ResizeTo { id: host, end: lanes::End::Aft, station: 1.0 }));
    let _ = app.update(Message::Delete);
    let _ = app.update(Message::OpenPartMenu(host));
    assert!(app.ctx.part_menu.is_none());
    assert_eq!(app.ctx.doc.rocket(), &before);

    // Opening the fins' own edits is fine: lengthen the fins' root chord is a document edit; Save writes version 2.
    let fins_id = app.ctx.doc.rocket().radials()[0].id;
    app.ctx.doc.edit("Edit fins", |r| r.set_dim(fins_id, Dim::RootChord, 0.1));
    let _ = app.update(Message::Save);
    let saved = app.ctx.library.def(&id).unwrap().clone();
    assert_eq!(saved.version, 2);
    assert!(saved.fragment.host().is_some(), "the stand-in became the recorded host again");
    assert!(saved.to_rocket().stand_in().is_some());

    // Leave nothing that forms a fragment (the fins deleted, only the host left): refused in the error's own words, nothing written.
    let file = app.ctx.library.get(&id).unwrap().path.clone();
    let bytes = std::fs::read(&file).unwrap();
    app.ctx.select_one(Some(fins_id));
    let _ = app.update(Message::Delete);
    assert!(app.ctx.doc.rocket().radials().is_empty() && app.ctx.doc.is_dirty());
    let _ = app.update(Message::Save);
    let error = AssemblyDef::from_rocket(id.clone(), 3, "Assembly 1", app.ctx.doc.rocket()).unwrap_err().to_string();
    assert_eq!(app.ctx.file_error, Some(format!("Not saved: {error}")));
    assert_eq!(std::fs::read(&file).unwrap(), bytes, "the file is unchanged");
    assert!(app.ctx.doc.is_dirty() && app.ctx.assembly_doc.as_ref().unwrap().version == 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_as_in_an_assembly_document_makes_a_new_assembly_in_the_library() {
    let dir = scratch("saveas");
    let (mut app, _, id) = grouped_in(&dir);
    app.ctx.doc.mark_saved();
    library_menu(&mut app, &id, MenuAction::Edit);
    let _ = app.update(Message::SaveAs);
    let open = app.ctx.assembly_doc.clone().unwrap();
    assert!(open.identity != id && open.version == 1);
    assert_eq!(notice(&app), "Saved as Assembly 1 copy in your library");
    assert_eq!(app.ctx.doc.title(), "Assembly 1 copy");
    assert!(!app.ctx.doc.is_dirty());
    assert_eq!(app.ctx.library.entries().len(), 2);
    assert_eq!(app.ctx.library.def(&id).unwrap().version, 1, "the original is as it was");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn editing_a_rocket_assembly_the_library_lacks_adds_it_first_and_asks_before_replacing_unsaved_work() {
    let dir = scratch("editlocal");
    let (mut app, _, id) = grouped_in(&dir);
    library_menu(&mut app, &id, MenuAction::Delete);
    assert!(assembly_files(&dir).is_empty());
    // The document has unsaved work: Edit asks first (in the windowed app a second window opens and this one is left alone).
    rocket_menu(&mut app, &id, MenuAction::Edit);
    assert_eq!(assembly_files(&dir).len(), 1, "it was added to the library first");
    assert!(app.ctx.unsaved.is_some() && app.ctx.assembly_doc.is_none());
    let _ = app.update(Message::UnsavedDiscard);
    assert_eq!(app.ctx.assembly_doc.as_ref().map(|d| d.identity.clone()), Some(id));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A `.bowshock` holding two assemblies (the tube with fins, the transition), and the rocket's library (a different folder).
fn two_assemblies(name: &str) -> (PathBuf, PathBuf, [AssemblyId; 2]) {
    let source = scratch(&format!("{name}_source"));
    let (mut app, [_, _, transition], first) = grouped_in(&source);
    group_of(&mut app, &[transition]);
    let second = app.ctx.doc.rocket().assemblies()[1].identity.clone();
    let file = source.join("two.bowshock");
    std::fs::write(&file, app.ctx.doc.rocket().to_bytes()).unwrap();
    (source, file, [first, second])
}

#[test]
fn import_lists_the_assemblies_of_a_file_and_adds_the_ticked_ones_to_the_rocket_or_the_library() {
    let (source, file, [first, second]) = two_assemblies("import");
    let dir = scratch("import_lib");
    let mut app = App::with_library(dir.clone());

    let _ = app.update(Message::Import(import::Message::Picked(Some(file.clone()))));
    let rows = app.ctx.import.as_ref().expect("the window is open").rows.clone();
    assert_eq!(rows.iter().map(|r| r.def.identity.clone()).collect::<Vec<_>>(), [first.clone(), second.clone()]);
    assert!(rows.iter().all(|r| r.checked), "new ones are ticked to begin with");
    // Untick the second; Add to this rocket adds the first only, as one undo step.
    let _ = app.update(Message::Import(import::Message::Toggle(1, false)));
    let _ = app.update(Message::Import(import::Message::AddToRocket));
    assert!(app.ctx.import.is_none());
    assert_eq!(app.ctx.doc.rocket().assemblies().iter().map(|d| d.identity.clone()).collect::<Vec<_>>(), std::slice::from_ref(&first));
    assert_eq!(app.ctx.doc.undo_label(), Some("Import assemblies"));
    assert_eq!(notice(&app), "Added 1 to this rocket");
    assert!(app.ctx.library.entries().is_empty(), "adding to the rocket does not touch the library");
    let _ = app.update(Message::Undo);
    assert!(app.ctx.doc.rocket().assemblies().is_empty());

    // Add to my library writes both files.
    let _ = app.update(Message::Import(import::Message::Picked(Some(file.clone()))));
    let _ = app.update(Message::Import(import::Message::AddToLibrary));
    assert_eq!(app.ctx.library.entries().len(), 2);
    assert_eq!(notice(&app), "Added 2 to your library");

    // Neither library copy needs replacing, but both are new to the rocket. Refusing both stays local to the dialog.
    let _ = app.update(Message::Import(import::Message::Picked(Some(file.clone()))));
    assert!(app.ctx.import.as_ref().unwrap().rows.iter().all(|r| r.checked));
    let prior_notice = notice(&app);
    click_import(&mut app, "Add to my library");
    let feedback = app.ctx.import.as_ref().unwrap().feedback.as_ref().unwrap();
    assert_eq!(feedback.refusals.len(), 2);
    assert_eq!(notice(&app), prior_notice);
    let mut ui = import_ui(&app);
    for label in
        ["Nothing was imported to your library", "Assembly 1: this version is already in your library.", "Rocket: New", "Library: Already here", "Close"]
    {
        assert!(ui.find(label).unwrap().visible_bounds().is_some(), "{label}");
    }
    drop(ui);
    let _ = app.update(Message::Cancel);
    assert!(app.ctx.import.is_none(), "Esc closes the window");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&source);
}

fn import_ui(app: &App) -> iced_test::Simulator<'_, Message> {
    iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(560.0, 420.0), import::view(&app.ctx).unwrap())
}

fn click_import(app: &mut App, label: &str) {
    let messages = {
        let mut ui = import_ui(app);
        ui.click(label).unwrap();
        ui.into_messages()
    };
    for message in messages {
        let _ = app.update(message);
    }
}

#[test]
fn a_partial_rocket_import_keeps_the_refusal_visible_and_records_one_undo() {
    let (source, file, [_, second]) = two_assemblies("import_partial_rocket");
    let mut app = App::new();
    let _ = app.update(Message::Import(import::Message::Picked(Some(file.clone()))));
    let _ = app.update(Message::Import(import::Message::Toggle(1, false)));
    click_import(&mut app, "Add to this rocket");
    let before = rocket(&app);
    let revision = app.ctx.doc.revision();

    let _ = app.update(Message::Import(import::Message::Picked(Some(file))));
    let _ = app.update(Message::Import(import::Message::Toggle(0, true)));
    click_import(&mut app, "Add to this rocket");
    assert!(app.ctx.doc.rocket().assembly(&second).is_some());
    assert_eq!(app.ctx.doc.revision(), revision + 1);
    let mut ui = import_ui(&app);
    for label in ["Added 1 to this rocket · 1 not imported", "Assembly 1: this version is already in this rocket.", "Rocket: Imported"] {
        assert!(ui.find(label).unwrap().visible_bounds().is_some(), "{label}");
    }
    drop(ui);

    click_import(&mut app, "Add to this rocket");
    assert_eq!(app.ctx.doc.revision(), revision + 1, "an all-refused retry never touches the document");
    click_import(&mut app, "Close");
    let _ = app.update(Message::Undo);
    assert_eq!(app.ctx.doc.rocket(), &before);
    let _ = std::fs::remove_dir_all(&source);
}

#[test]
fn a_partial_library_import_reports_the_failure_and_retries_only_the_remaining_row() {
    let (source, file, [first, second]) = two_assemblies("import_partial");
    let dir = scratch("import_partial_lib");
    let mut app = App::with_library(dir.clone());
    let _ = app.update(Message::Import(import::Message::Picked(Some(file))));
    let dialog = app.ctx.import.as_ref().unwrap();
    let first_path = dir.join(library::file_name(&dialog.rows[0].def));
    let blocked = dir.join(library::file_name(&dialog.rows[1].def));
    std::fs::create_dir(&blocked).unwrap();

    click_import(&mut app, "Add to my library");
    assert!(app.ctx.library.def(&first).is_some());
    assert!(app.ctx.library.def(&second).is_none());
    assert!(notice(&app).is_empty());
    let dialog = app.ctx.import.as_ref().unwrap();
    assert!(!dialog.rows[0].checked && dialog.rows[1].checked);
    let feedback = dialog.feedback.as_ref().unwrap();
    assert!(feedback.refusals[0].contains(&blocked.display().to_string()));
    let mut ui = import_ui(&app);
    for label in ["Added 1 to your library · 1 not imported", "Library: Imported", "Rocket: New", "Close", "Add to my library"] {
        assert!(ui.find(label).unwrap().visible_bounds().is_some(), "{label}");
    }
    drop(ui);

    // Reticking the first row is useful for the rocket, but must never repeat a completed library write.
    let _ = app.update(Message::Import(import::Message::Toggle(0, true)));
    std::fs::remove_file(&first_path).unwrap();
    std::fs::remove_dir(&blocked).unwrap();
    click_import(&mut app, "Add to my library");
    assert!(app.ctx.import.is_none());
    assert!(app.ctx.library.def(&second).is_some());
    assert!(!first_path.exists(), "the completed row was not written again");
    assert_eq!(notice(&app), "Added 1 to your library");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&source);
}

#[test]
fn import_refuses_an_older_version_over_a_newer_one_and_updates_an_older_copy() {
    let (source, file, [first, _]) = two_assemblies("importver");
    let dir = scratch("importver_lib");
    let mut app = App::with_library(dir.clone());
    // The library holds version 2 of the first assembly (renamed there); the file has version 1.
    let _ = app.update(Message::Import(import::Message::Picked(Some(file.clone()))));
    let _ = app.update(Message::Import(import::Message::AddToLibrary));
    library_menu(&mut app, &first, MenuAction::Rename);
    let _ = app.update(Message::PartsBin(parts_bin::Message::RenameInput("Booster".into())));
    let _ = app.update(Message::PartsBin(parts_bin::Message::RenameCommit));
    assert_eq!(app.ctx.library.def(&first).unwrap().version, 2);

    let _ = app.update(Message::Import(import::Message::Picked(Some(file.clone()))));
    let mut ui = import_ui(&app);
    assert!(ui.find("Library: Newer version here").unwrap().visible_bounds().is_some());
    drop(ui);
    assert!(app.ctx.import.as_ref().unwrap().rows[0].checked, "the older source is still eligible for the rocket");
    let _ = app.update(Message::Import(import::Message::AddToLibrary));
    assert_eq!(app.ctx.library.def(&first).unwrap().name, "Booster", "refused: the newer copy stays");
    assert_eq!(app.ctx.library.def(&first).unwrap().version, 2);
    let feedback = app.ctx.import.as_ref().expect("a refusal keeps the dialog open").feedback.as_ref().unwrap();
    assert_eq!(feedback.refusals, ["Assembly 1: a newer version is already in your library.", "Assembly 2: this version is already in your library."]);
    // The rocket has none: adding is fine whatever the library holds (the library's newer copy then shows as an update).
    let _ = app.update(Message::Import(import::Message::Close));
    let _ = app.update(Message::Import(import::Message::Picked(Some(file.clone()))));
    let _ = app.update(Message::Import(import::Message::AddToRocket));
    assert_eq!(app.ctx.doc.rocket().assembly(&first).unwrap().version, 1);
    assert!(assembly::update_for(&app.ctx, &first).is_some());
    // A file whose copy is newer than the rocket's updates it: the rocket's own Update, instances and all, one undo step.
    let mut newer_rocket = Rocket::from_bytes(&std::fs::read(&file).unwrap()).unwrap();
    newer_rocket.rename_assembly(&first, "Booster v3").unwrap();
    newer_rocket.rename_assembly(&first, "Booster v3b").unwrap();
    let newer_file = source.join("newer.bowshock");
    std::fs::write(&newer_file, newer_rocket.to_bytes()).unwrap();
    let _ = app.update(Message::Import(import::Message::Picked(Some(newer_file))));
    let mut ui = import_ui(&app);
    assert!(ui.find("Rocket: Update available").unwrap().visible_bounds().is_some());
    drop(ui);
    let _ = app.update(Message::Import(import::Message::AddToRocket));
    assert_eq!(app.ctx.doc.rocket().assembly(&first).unwrap().version, 3);
    assert_eq!(app.ctx.doc.rocket().assembly(&first).unwrap().name, "Booster v3b");
    assert_eq!(app.ctx.doc.undo_label(), Some("Import assemblies"));
    assert!(notice(&app).starts_with("Updated 1 in this rocket"), "{}", notice(&app));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&source);
}

#[test]
fn import_reads_a_single_assembly_file_and_says_so_when_a_file_has_none() {
    let dir = scratch("importone");
    let (app, _, id) = grouped_in(&dir);
    let mut other = App::new();
    let file = dir.join(library::file_name(app.ctx.library.def(&id).unwrap()));
    let _ = other.update(Message::Import(import::Message::Picked(Some(file.clone()))));
    assert_eq!(other.ctx.import.as_ref().map(|d| d.rows.len()), Some(1));
    let mut ui = import_ui(&other);
    assert!(ui.find("There is no library folder on this computer.").unwrap().visible_bounds().is_some());
    ui.click("Add to my library").expect("the unavailable destination is visible");
    assert!(!ui.drain().any(|m| matches!(m, Message::Import(import::Message::AddToLibrary))));
    drop(ui);
    let _ = other.update(Message::Import(import::Message::Close));

    // A destination that cannot store assemblies explains why without asking the user to hover.
    let _ = other.update(Message::OpenPath(Some(file.clone())));
    assert!(other.ctx.assembly_doc.is_some());
    let _ = other.update(Message::Import(import::Message::Picked(Some(file))));
    let mut ui = import_ui(&other);
    assert!(ui.find("An assembly cannot hold another assembly.").unwrap().visible_bounds().is_some());
    ui.click("Add to this rocket").expect("the unavailable destination is visible");
    assert!(!ui.drain().any(|m| matches!(m, Message::Import(import::Message::AddToRocket))));
    drop(ui);
    let _ = other.update(Message::Import(import::Message::Close));
    // A rocket with no assemblies: said in the status strip, no window.
    let empty = dir.join("empty.bowshock");
    std::fs::write(&empty, Rocket::default().to_bytes()).unwrap();
    let _ = other.update(Message::Import(import::Message::Picked(Some(empty))));
    assert!(other.ctx.import.is_none());
    assert_eq!(notice(&other), "empty.bowshock holds no assemblies");
    let _ = other.update(Message::Import(import::Message::Picked(Some(dir.join("missing.bowshock")))));
    assert!(notice(&other).starts_with("Could not read"), "{}", notice(&other));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_import_window_takes_over_the_keyboard_and_file_menu_asks_the_picker() {
    let (source, file, _) = two_assemblies("importmodal");
    let mut app = App::new();
    app.ctx.env.import_file = Some(file.clone());
    let _ = app.update(Message::Import(import::Message::Picked(Some(file))));
    // While it is open a click on the page behind does nothing (the window intercepts), Esc closes it.
    let before = rocket(&app);
    let _ = app.update(Message::New);
    assert_eq!(app.ctx.doc.rocket(), &before);
    assert!(app.ctx.import.is_some());
    let _ = app.update(Message::Cancel);
    assert!(app.ctx.import.is_none());
    let _ = std::fs::remove_dir_all(&source);
}

#[test]
fn a_file_is_written_atomically_and_the_library_names_follow_the_slug_rule() {
    let dir = scratch("atomic");
    let path = dir.join("sub").join("x.bowasm");
    library::write_atomic(&path, b"first").unwrap();
    library::write_atomic(&path, b"second, longer").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"second, longer");
    let names: Vec<String> = std::fs::read_dir(path.parent().unwrap()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["x.bowasm"], "no temporary file is left");
    // A library whose folder does not exist yet makes it on the first save.
    let (app, _, id) = grouped_in(&dir.join("lib"));
    assert!(dir.join("lib").is_dir() && app.ctx.library.def(&id).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn two_files_of_one_identity_count_once_and_the_newer_version_wins() {
    let dir = scratch("duplicates");
    let (mut app, _, id) = grouped_in(&dir);
    let mut newer = app.ctx.library.def(&id).unwrap().clone();
    newer.version = 5;
    newer.name = "Renamed elsewhere".into();
    std::fs::write(dir.join("stray-copy.bowasm"), newer.to_bytes()).unwrap();
    let _ = app.update(Message::Focused);
    assert_eq!(app.ctx.library.entries().len(), 1);
    assert_eq!(app.ctx.library.def(&id).unwrap().version, 5);
    assert_eq!(app.ctx.library.skipped(), 0);
    // Saving an assembly renames its file to follow the name and removes the other copies.
    let mut now = newer.clone();
    now.version = 6;
    app.ctx.library.save(&now).unwrap();
    assert_eq!(assembly_files(&dir), [library::file_name(&now)]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn headless_apps_and_tests_keep_no_library_unless_told_to() {
    // Env::for_tests has none: grouping saves nothing anywhere and says so as it always did.
    let (mut app, ids) = fitted();
    finned(&mut app, ids[1], 0.1);
    group_of(&mut app, &[ids[1]]);
    assert!(!app.ctx.library.available() && app.ctx.library.entries().is_empty());
    assert_eq!(notice(&app), "Assembly 1 saved");
    // Without a library the shelf has only This rocket, and Edit has nowhere to add the assembly to.
    let id = app.ctx.doc.rocket().assemblies()[0].identity.clone();
    app.ctx.doc.mark_saved();
    rocket_menu(&mut app, &id, MenuAction::Edit);
    assert!(app.ctx.assembly_doc.is_none());
    assert!(notice(&app).starts_with("Could not add Assembly 1 to your library to edit it"), "{}", notice(&app));
}
