//! Assemblies in the app: grouping the selection, the commands on an instance and the one rule that keeps members whole.
//!
//! The document layer is `bowshock_model::assembly` (`Rocket::group`, `place`, `move_instance`, ...). Here, in the order a
//! person meets them:
//!
//! * **Group / Ungroup** (Edit menu, Cmd/Ctrl+G and Shift+Cmd/Ctrl+G, the Inspector's panel, the shelf): one undo step each, an
//!   [`AssemblyError`] changes nothing and is shown in the status strip in the error's own words.
//! * **An instance is one thing.** Selecting any member selects the whole instance ([`Ctx::select_one`], [`Ctx::toggle_part`]);
//!   [`Ctx::selected_instance`] says when the selection is exactly one. A double click opens one member on its own
//!   ([`Ctx::peeked`]), which the inspector shows read-only.
//! * **Members are never edited directly.** The model leaves the setters alone and the UI asks [`Ctx::is_member`] at the few
//!   places a selection becomes an edit: [`refuse_member`] is the answer they all use (the status strip says
//!   `Part of <name>. Ungroup to edit.`). Their list is in `ARCHITECTURE.md`.
//! * **Moving** an instance is a drag (`app::drag`): it rides the ordinary axial / radial / internal carries.
//! * **The library** (`app::library`): grouping writes the definition to the library folder; the shelf's `Library` section lists it;
//!   a newer library version marks the `This rocket` tile and [`update`] / [`update_all`] bring the rocket up to it
//!   (`Rocket::update_assembly`, one undo step); [`rename`] on a rocket copy that came from the library writes the new name back;
//!   [`add_to_library`], [`library_rename`], [`library_duplicate`] and [`library_delete`] are the library side of the tile menu.
//! * **Edit** opens an assembly as a document of its own ([`edit`]): a second Bowshock on its `.bowasm` file, or (headless, tests) this
//!   window with `files::open`. The document is `AssemblyDef::to_rocket`; [`AssemblyDoc`] remembers which assembly it is and the file
//!   Save writes (`files::save_assembly`). The stand-in host tube of such a document is locked like a member ([`Ctx::is_member`]).
//!
//! A definition is *saved* once it exists; the shelf at the foot of the parts bin lists the definitions of the open document
//! (`This rocket`) and of the library (`Library`) with the instances placed of each.

use std::path::PathBuf;

use bowshock_model::{AssemblyDef, AssemblyError, AssemblyId, FragmentKind, InstanceId, InstanceUpdate, PartId, Rocket};

use super::{drag, files, library, Ctx, Pending};

/// The name a new group gets: `Assembly 1`, or the next number no definition of the document has.
pub fn default_name(rocket: &Rocket) -> String {
    let mut n = rocket.assemblies().len() + 1;
    while rocket.assemblies().iter().any(|d| d.name == format!("Assembly {n}")) {
        n += 1;
    }
    format!("Assembly {n}")
}

/// The word for a kind of assembly in the inspector and on the shelf.
pub fn kind_label(kind: FragmentKind) -> &'static str {
    match kind {
        FragmentKind::Stack => "Stack",
        FragmentKind::Internal => "Internal",
        FragmentKind::Surface => "Surface",
    }
}

/// The name of the definition the instance holding part `id` is a use of.
pub fn name_of_member(rocket: &Rocket, id: PartId) -> Option<&str> {
    let instance = rocket.instance_of(id)?;
    Some(rocket.assembly(&instance.assembly)?.name.as_str())
}

/// The note when the stand-in host tube of an assembly document is touched.
const STAND_IN_NOTE: &str = "The host tube only shows where this assembly goes. It cannot be edited.";

/// Why Simulate and Analyze are greyed (and what the status strip says if they are asked for) in an assembly document.
pub const NO_FLIGHTS: &str = "An assembly has no flights";

/// What the status strip says when a member (or the stand-in host of an assembly document) is edited: `Part of <name>. Ungroup to
/// edit.`
pub fn locked_note(rocket: &Rocket, id: PartId) -> Option<String> {
    if rocket.stand_in() == Some(id) {
        return Some(STAND_IN_NOTE.to_string());
    }
    name_of_member(rocket, id).map(|name| format!("Part of {name}. Ungroup to edit."))
}

/// How many instances of definition `identity` the document holds.
pub fn used(rocket: &Rocket, identity: &AssemblyId) -> usize {
    rocket.instances_of(identity).count()
}

/// The mass of an instance: its members' (a pod set is its parts, so it is not counted twice), kg.
pub fn instance_mass(rocket: &Rocket, instance: InstanceId) -> f64 {
    rocket.members(instance).into_iter().filter(|&id| !rocket.is_pod(id)).filter_map(|id| rocket.component_mass(id)).map(|m| m.mass).sum()
}

/// The one answer to an edit of a member: the status strip says why it did not happen. `true` when `id` is a member (the caller
/// does nothing). Cheap enough to ask first at every place a selection turns into an edit.
pub fn refuse_member(ctx: &mut Ctx, id: PartId) -> bool {
    match locked_note(ctx.doc.rocket(), id) {
        Some(note) => {
            ctx.notify(note);
            true
        }
        None => false,
    }
}

impl Ctx {
    /// Whether part `id` is a member of an assembly instance: its edits are refused (see the module docs).
    pub fn is_member(&self, id: PartId) -> bool {
        self.doc.rocket().is_member(id) || self.doc.rocket().stand_in() == Some(id)
    }

    /// Whether any selected part is a member.
    pub fn selection_has_member(&self) -> bool {
        self.selected_parts().iter().any(|&id| self.is_member(id))
    }

    /// Decides `over_bin` and `over_shelf` from the cursor against the laid-out bounds of the bin and the shelf (when the views have
    /// recorded them; before that the bin's hover messages decide). The shelf is inside the bin. Called on every cursor move and
    /// before a release is acted on, so the cue and the action read the same answer.
    pub fn refresh_over(&mut self) {
        let (Some(bin), Some(at)) = (self.bin_bounds.get(), self.cursor) else { return };
        self.over_bin = bin.contains(at);
        self.over_shelf = self.over_bin && self.shelf_bounds.get().is_some_and(|s| s.contains(at));
    }
}

/// Edit > Group applies: parts are selected, none of them is a member already, and nothing is being dragged.
pub fn can_group(ctx: &Ctx) -> bool {
    let parts = ctx.selected_parts();
    ctx.mode == super::Mode::Build
        && ctx.assembly_doc.is_none()
        && !ctx.drag.in_hand()
        && !ctx.doc.dragging()
        && !parts.is_empty()
        && !ctx.selection_has_member()
}

/// Edit > Ungroup applies: a whole instance is selected.
pub fn can_ungroup(ctx: &Ctx) -> bool {
    ctx.mode == super::Mode::Build && !ctx.drag.in_hand() && !ctx.doc.dragging() && ctx.selected_instance().is_some()
}

/// Groups `ids` as a new assembly called `name`, in place: one undo step, `Group`. On an error the document is untouched and the
/// status strip shows the error. Returns the instance made.
pub fn group(ctx: &mut Ctx, ids: &[PartId], name: &str) -> Option<InstanceId> {
    match ctx.doc.edit("Group", |r| r.group(ids, name)) {
        Ok(instance) => {
            let first = ctx.doc.rocket().members(instance).first().copied();
            let identity = ctx.doc.rocket().instance(instance).map(|i| i.assembly.clone());
            ctx.select_one(first);
            // Saving to the library is the default: the definition is written at once (a rocket without a library folder keeps it only
            // in the document, as it always has).
            let saved = match identity {
                Some(identity) if ctx.library.available() => save_to_library(ctx, &identity),
                _ => false,
            };
            if saved {
                ctx.notify("Saved to library");
            } else if !ctx.library.available() {
                ctx.notify(format!("{name} saved"));
            }
            Some(instance)
        }
        Err(e) => {
            ctx.notify(e.to_string());
            None
        }
    }
}

/// Cmd/Ctrl+G, Edit > Group: the selected parts become one assembly named `Assembly n`.
pub fn group_selection(ctx: &mut Ctx) {
    if ctx.drag.in_hand() || ctx.doc.dragging() {
        return;
    }
    if ctx.assembly_doc.is_some() {
        ctx.notify("An assembly cannot hold another assembly");
        return;
    }
    let ids = ctx.selected_parts();
    if ids.is_empty() {
        ctx.notify("Select the parts to group first");
        return;
    }
    let name = default_name(ctx.doc.rocket());
    group(ctx, &ids, &name);
}

/// Ungroups `instance`: its members become ordinary parts again and the definition stays on the shelf (one undo step, `Ungroup`).
/// The parts stay selected.
pub fn ungroup(ctx: &mut Ctx, instance: InstanceId) -> bool {
    let name = ctx.doc.rocket().instance(instance).and_then(|i| ctx.doc.rocket().assembly(&i.assembly)).map(|d| d.name.clone()).unwrap_or_default();
    match ctx.doc.edit("Ungroup", |r| r.ungroup(instance, true)) {
        Ok(_) => {
            ctx.notify(format!("Ungrouped {name} · it stays on the shelf"));
            true
        }
        Err(e) => {
            ctx.notify(e.to_string());
            false
        }
    }
}

/// Shift+Cmd/Ctrl+G, Edit > Ungroup: the selected instance goes back to ordinary parts.
pub fn ungroup_selection(ctx: &mut Ctx) {
    if ctx.drag.in_hand() || ctx.doc.dragging() {
        return;
    }
    match ctx.selected_instance() {
        Some(instance) => {
            ungroup(ctx, instance);
        }
        None => ctx.notify("Select an assembly to ungroup"),
    }
}

/// Deletes `instance` with its members (one undo step, `Delete assembly`). The definition stays on the shelf.
pub fn delete_instance(ctx: &mut Ctx, instance: InstanceId) -> bool {
    match ctx.doc.edit("Delete assembly", |r| r.delete_instance(instance)) {
        Ok(()) => {
            ctx.select_one(None);
            true
        }
        Err(e) => {
            ctx.notify(e.to_string());
            false
        }
    }
}

/// Renames definition `identity` (every instance shows the new name): one undo step, `Rename assembly`. An empty name is
/// refused quietly.
pub fn rename(ctx: &mut Ctx, identity: &AssemblyId, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    match ctx.doc.edit("Rename assembly", |r| r.rename_assembly(identity, name)) {
        // A copy that came from the library takes the library with it: the library's file gets the new name and the newer version.
        // (One the library has a newer version of is left alone: Update brings that one here.)
        Ok(()) => {
            let renamed = ctx.doc.rocket().assembly(identity).map(|d| d.version);
            if renamed.zip(ctx.library.def(identity)).is_some_and(|(mine, lib)| mine > lib.version) {
                save_to_library(ctx, identity);
            }
        }
        Err(e) => ctx.notify(e.to_string()),
    }
}

/// `Duplicate as new assembly`: a copy of definition `identity` under a new identity, named `<name> copy`. One undo step.
pub fn duplicate(ctx: &mut Ctx, identity: &AssemblyId) -> Option<AssemblyId> {
    let name = format!("{} copy", ctx.doc.rocket().assembly(identity)?.name);
    match ctx.doc.edit("Duplicate assembly", |r| r.duplicate_assembly(identity, &name)) {
        Ok(fresh) => Some(fresh),
        Err(e) => {
            ctx.notify(e.to_string());
            None
        }
    }
}

/// `Delete` on the shelf: removes definition `identity`. While instances use it nothing changes and the status strip says
/// how many (`InUse`); returns whether it went.
pub fn remove(ctx: &mut Ctx, identity: &AssemblyId) -> bool {
    match ctx.doc.edit("Delete assembly", |r| r.remove_assembly(identity)) {
        Ok(()) => true,
        Err(AssemblyError::InUse { instances }) => {
            ctx.notify(used_hint(instances));
            false
        }
        Err(e) => {
            ctx.notify(e.to_string());
            false
        }
    }
}

/// The hint on a shelf tile's disabled Delete: `Used 2 times`.
pub fn used_hint(instances: usize) -> String {
    if instances == 1 {
        "Used 1 time".to_string()
    } else {
        format!("Used {instances} times")
    }
}

// ---- the library ------------------------------------------------------------------------------------------------------------

/// An assembly document: the document is an assembly opened for editing (see `AssemblyDef::to_rocket`).
#[derive(Debug, Clone, PartialEq)]
pub struct AssemblyDoc {
    /// Which assembly.
    pub identity: AssemblyId,
    /// The version the document was opened at (Save writes the next one).
    pub version: u32,
    /// The file Save writes back to.
    pub path: PathBuf,
}

/// Writes this rocket's definition `identity` to the library (a new file, or a newer version over the one of the same identity). The
/// status strip says why when it cannot.
fn save_to_library(ctx: &mut Ctx, identity: &AssemblyId) -> bool {
    let Some(def) = ctx.doc.rocket().assembly(identity).cloned() else { return false };
    match ctx.library.save(&def) {
        Ok(_) => true,
        Err(e) => {
            ctx.notify(format!("Could not save {} to your library: {e}", def.name));
            false
        }
    }
}

/// The library's definition of `identity` when it is newer than this rocket's copy (the tile shows the update mark).
pub fn update_for<'a>(ctx: &'a Ctx, identity: &AssemblyId) -> Option<&'a AssemblyDef> {
    let mine = ctx.doc.rocket().assembly(identity)?;
    ctx.library.def(identity).filter(|lib| lib.version > mine.version)
}

/// The assemblies of this rocket the library has a newer version of.
pub fn outdated(ctx: &Ctx) -> Vec<AssemblyId> {
    ctx.doc.rocket().assemblies().iter().filter(|d| update_for(ctx, &d.identity).is_some()).map(|d| d.identity.clone()).collect()
}

/// How many places an update touched: `updated in 3 places`.
fn places(n: usize) -> String {
    if n == 1 {
        "1 place".to_string()
    } else {
        format!("{n} places")
    }
}

/// What the status strip says after an update: `Bay updated in 2 places`, with the notice for members that do not fit their tube.
fn updated_notice(name: &str, report: &[InstanceUpdate]) -> String {
    let mut text =
        if report.is_empty() { format!("{name} updated · not placed in this rocket") } else { format!("{name} updated in {}", places(report.len())) };
    let unfit: usize = report.iter().map(|u| u.fit.unfit.len()).sum();
    if unfit > 0 {
        text.push_str(" · ");
        text.push_str(&drag::unfit_notice(name, unfit));
    }
    text
}

/// `Update`: brings this rocket's copy of `identity` up to the library's newer version, every instance in place (one undo step,
/// `Update <name>`). Returns whether it did.
pub fn update(ctx: &mut Ctx, identity: &AssemblyId) -> bool {
    ctx.library.refresh();
    let Some(def) = update_for(ctx, identity).cloned() else {
        ctx.notify("Already up to date");
        return false;
    };
    let name = def.name.clone();
    match ctx.doc.edit(&format!("Update {name}"), |r| r.update_assembly(def)) {
        Ok(report) => {
            ctx.notify(updated_notice(&name, &report));
            true
        }
        Err(e) => {
            ctx.notify(format!("Could not update {name}: {e}"));
            false
        }
    }
}

/// `Update all` on the shelf's heading: every out-of-date assembly in one undo step. One the model refuses (the new content does not
/// fit where an instance is) stays as it was and is named in the status strip.
pub fn update_all(ctx: &mut Ctx) {
    ctx.library.refresh();
    let defs: Vec<AssemblyDef> = outdated(ctx).iter().filter_map(|id| ctx.library.def(id).cloned()).collect();
    if defs.is_empty() {
        return;
    }
    let results: Vec<(String, Result<Vec<InstanceUpdate>, AssemblyError>)> = ctx.doc.edit("Update all", |r| {
        defs.into_iter()
            .map(|def| {
                let name = def.name.clone();
                (name, r.update_assembly(def))
            })
            .collect()
    });
    let done: Vec<&Vec<InstanceUpdate>> = results.iter().filter_map(|(_, r)| r.as_ref().ok()).collect();
    let mut text = format!(
        "{} updated in {}",
        if done.len() == 1 { "1 assembly".to_string() } else { format!("{} assemblies", done.len()) },
        places(done.iter().map(|r| r.len()).sum())
    );
    let unfit: usize = done.iter().flat_map(|r| r.iter()).map(|u| u.fit.unfit.len()).sum();
    if unfit > 0 {
        text.push_str(&format!(" · {unfit} parts do not fit their tube"));
    }
    if let Some((name, Err(e))) = results.iter().find(|(_, r)| r.is_err()) {
        text.push_str(&format!(" · {name} not updated: {e}"));
    }
    ctx.notify(text);
}

/// `Add to my library`: writes this rocket's definition `identity` to the library when the library has no assembly of that identity.
pub fn add_to_library(ctx: &mut Ctx, identity: &AssemblyId) -> bool {
    ctx.library.refresh();
    let Some(name) = ctx.doc.rocket().assembly(identity).map(|d| d.name.clone()) else { return false };
    if ctx.library.def(identity).is_some() {
        ctx.notify(format!("{name} is already in your library"));
        return false;
    }
    let saved = save_to_library(ctx, identity);
    if saved {
        ctx.notify(format!("{name} added to your library"));
    }
    saved
}

/// Renames the library's copy of `identity` (the library only: rockets keep the name they have until they are updated). The name is
/// part of the definition, so the version goes up and the rockets holding the old name show the update mark. An empty name is refused
/// quietly.
pub fn library_rename(ctx: &mut Ctx, identity: &AssemblyId, name: &str) {
    let name = name.trim();
    let Some(mut def) = ctx.library.def(identity).cloned() else { return };
    if name.is_empty() || def.name == name {
        return;
    }
    def.name = name.to_string();
    def.version += 1;
    if let Err(e) = ctx.library.save(&def) {
        ctx.notify(format!("Could not rename {} in your library: {e}", def.name));
    }
}

/// `Duplicate as new assembly` on a library tile: a copy under a new identity at version 1, named `<name> copy`, in the library only.
pub fn library_duplicate(ctx: &mut Ctx, identity: &AssemblyId) -> Option<AssemblyId> {
    let mut def = ctx.library.def(identity)?.clone();
    def.identity = AssemblyId::random();
    def.version = 1;
    def.name = format!("{} copy", def.name);
    match ctx.library.save(&def) {
        Ok(_) => Some(def.identity),
        Err(e) => {
            ctx.notify(format!("Could not save {} to your library: {e}", def.name));
            None
        }
    }
}

/// `Delete` on a library tile: the library's file goes at once, with no check for use. Rockets are not touched: one that holds the
/// assembly keeps it, as a `This rocket` assembly.
pub fn library_delete(ctx: &mut Ctx, identity: &AssemblyId) -> bool {
    let Some(name) = ctx.library.def(identity).map(|d| d.name.clone()) else { return false };
    match ctx.library.delete(identity) {
        Ok(()) => {
            ctx.notify(format!("{name} deleted from your library · rockets keep their copy"));
            true
        }
        Err(e) => {
            ctx.notify(format!("Could not delete {name}: {e}"));
            false
        }
    }
}

/// `Edit`: opens assembly `identity` as a document of its own. The library's file is what is edited; an assembly of this rocket the
/// library lacks is added to it first. The windowed app starts a second Bowshock on the file (this window is not touched; it picks the
/// change up when it is focused again, shows the update mark and waits for `Update`); where that is not done (headless runs, tests) the
/// assembly opens in this window, asking about unsaved changes first.
pub fn edit(ctx: &mut Ctx, identity: &AssemblyId) {
    ctx.library.refresh();
    let path = match ctx.library.get(identity) {
        Some(entry) => entry.path.clone(),
        None => {
            let Some(name) = ctx.doc.rocket().assembly(identity).map(|d| d.name.clone()) else { return };
            let Some(def) = ctx.doc.rocket().assembly(identity).cloned() else { return };
            match ctx.library.save(&def) {
                Ok(path) => path,
                Err(e) => {
                    ctx.notify(format!("Could not add {name} to your library to edit it: {e}"));
                    return;
                }
            }
        }
    };
    if ctx.env.spawn_windows {
        match library::open_in_new_window(&path) {
            Ok(()) => ctx.notify("Editing in a new window · Save there, then Update here"),
            Err(e) => ctx.notify(format!("Could not open a second window: {e}")),
        }
    } else if files::guard(ctx, Pending::Recent(path.clone())) {
        files::open(ctx, &path);
    }
}
