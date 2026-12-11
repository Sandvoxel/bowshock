//! File commands: New, Open, Save, Save As and the built-in example, with the unsaved-changes guard.

use std::path::{Path, PathBuf};

use bowshock_app_core::document::DocError;
use bowshock_app_core::flight::carried_for_save;
use bowshock_app_core::{history, recovery, thumbnail};
use bowshock_model::ork::OrkImport;
use bowshock_model::{FlightMotor, MotorRef, Rocket, SaveInfo, Summary};
use bowshock_motors::{same_motor_name, Motor};
use bowshock_sim::from_model::{find_motor, motor_ref};
use iced::Task;

use super::dialogs;
use super::document::{AssemblyDoc, EXTENSION};
use crate::app::{library, Ctx, Message, Mode, Pending};
use bowshock_build::build::BuildCtx;

use bowshock_app_core::examples;

/// The default example's file (tests).
#[cfg(test)]
const EXAMPLE: &[u8] = include_bytes!("../../assets/examples/hpr_l1_cert.bowshock");
/// The two-stage example's file (tests).
#[cfg(test)]
const TWO_STAGE: &[u8] = include_bytes!("../../assets/examples/two_stage.bowshock");

/// Whether the command `what` may replace the document now. With unsaved changes it does not: the command is parked in
/// [`Ctx::unsaved`] and the "Save changes?" modal opens; its three answers are [`proceed`] (after saving, or without).
pub(super) fn guard(ctx: &mut Ctx, what: Pending) -> bool {
    if !ctx.doc.is_dirty() {
        return true;
    }
    ctx.unsaved = Some(what);
    false
}

/// Runs a command the unsaved-changes modal was holding back.
pub(super) fn proceed(ctx: &mut BuildCtx<'_>, what: Pending) -> Task<Message> {
    match what {
        Pending::New => new(ctx),
        Pending::Open => return pick_open(),
        Pending::Example => example(ctx),
        Pending::OpenExample(id) => open_example(ctx, id),
        Pending::Import => return pick_import(),
        Pending::Recent(path) => open(ctx, &path),
        Pending::Exit => {
            ctx.recovery.shutdown();
            return iced::exit();
        }
    }
    Task::none()
}

/// The modal's *Save*: saves to the document's path (or opens Save As) and then runs the held command. A failed save, or a
/// Save As that is cancelled, abandons the command and keeps the document.
pub(super) fn save_then(ctx: &mut BuildCtx<'_>, what: Pending) -> Task<Message> {
    if ctx.doc.path().is_none() && ctx.assembly_doc.is_none() {
        ctx.saving_for = Some(what);
        return pick_save(ctx);
    }
    let task = save(ctx);
    if ctx.doc.is_dirty() {
        return task;
    }
    proceed(ctx, what)
}

/// The save dialog answered while the modal's *Save* waited for it.
pub(super) fn saved_as(ctx: &mut BuildCtx<'_>, path: Option<PathBuf>) -> Task<Message> {
    let pending = ctx.saving_for.take();
    let Some(path) = path else { return Task::none() };
    save_to(ctx, &path);
    match pending {
        Some(what) if !ctx.doc.is_dirty() => proceed(ctx, what),
        _ => Task::none(),
    }
}

/// Starts an empty document.
pub(super) fn new(ctx: &mut BuildCtx<'_>) {
    ctx.doc.new_document();
    ctx.loaded();
    ctx.drag.reload();
}

/// Loads the default example (or the one `BOWSHOCK_EXAMPLE` names) as an unsaved document named after it.
pub(super) fn example(ctx: &mut BuildCtx<'_>) {
    let id = ctx.env.example.clone().and_then(|id| examples::get(&id).map(|e| e.id)).unwrap_or(examples::DEFAULT);
    open_example(ctx, id);
}

/// Loads the example `id` ([`examples::ALL`]) as an unsaved document named after it.
pub(super) fn open_example(ctx: &mut BuildCtx<'_>, id: &str) {
    let Some(example) = examples::get(id) else {
        ctx.notify(format!("There is no example {id}"));
        return;
    };
    match Rocket::from_bytes(example.bytes) {
        Ok(rocket) => {
            ctx.doc.replace(rocket, None);
            ctx.loaded();
            ctx.drag.reload();
            ctx.fetch_wanted = true;
        }
        Err(e) => ctx.notify(format!("The example rocket is not loadable: {e}")),
    }
}

/// Opens the file at `path`, reporting failure in the status strip. An OpenRocket `.ork` is imported as a new untitled document
/// (see `bowshock_model::ork`); the status strip says how many things could not be carried over.
pub(super) fn open(ctx: &mut BuildCtx<'_>, path: &Path) {
    let has_extension = |ext: &str| path.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext));
    if has_extension(library::EXTENSION) {
        open_assembly(ctx, path);
        return;
    }
    if has_extension(recovery::EXTENSION) {
        restore(ctx, path);
        return;
    }
    if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("ork")) {
        match bowshock_model::ork::import_file(path) {
            Ok(imp) => {
                let mut rocket = imp.rocket.clone();
                let mut notes = imp.warnings.clone();
                notes.extend(use_embedded_curves(ctx, &imp, &mut rocket));
                if !rocket.name.ends_with(IMPORTED) {
                    rocket.name = if rocket.name.is_empty() { format!("untitled{IMPORTED}") } else { format!("{}{IMPORTED}", rocket.name) };
                }
                ctx.doc.replace(rocket, None);
                ctx.loaded();
                ctx.drag.reload();
                ctx.fetch_wanted = true;
                ctx.notify(match notes.len() {
                    0 => "Imported from OpenRocket".to_string(),
                    1 => "Imported from OpenRocket · 1 note".to_string(),
                    n => format!("Imported from OpenRocket · {n} notes"),
                });
                ctx.import_notes = notes;
            }
            Err(e) => ctx.notify(format!("Could not import {}: {e}", path.display())),
        }
        return;
    }
    let mut notices = Vec::new();
    let physics = &mut ctx.core.physics;
    let loaded = ctx.core.doc.load(path, |rocket| {
        notices = physics.adopt_motor_copies(rocket);
        plug_delayless_motors(rocket, physics.motors());
    });
    match loaded {
        Ok(()) => {
            ctx.loaded();
            ctx.drag.reload();
            ctx.fetch_wanted = true;
            ctx.recent.push(path);
            if let Some(dir) = ctx.env.history_dir.clone() {
                history::apply_saved(&mut ctx.doc, &dir);
            }
            for notice in notices {
                ctx.notify(notice);
            }
            if let Some(v) = ctx.doc.newer_format() {
                ctx.notify(format!(
                    "Made with a newer Bowshock (file format {v}). Save will ask for a new file so the original keeps what this version doesn't know."
                ));
            }
        }
        Err(e) => ctx.notify(format!("Could not open {}: {e}", path.display())),
    }
}

/// Restores the crash recovery file at `path` into this window (see `bowshock_app_core::recovery`): the document comes back
/// unsaved, with its undo history.
pub(super) fn restore(ctx: &mut BuildCtx<'_>, path: &Path) {
    match recovery::restore(path) {
        Ok((doc, assembly, title)) => {
            ctx.doc = doc;
            ctx.loaded();
            ctx.drag.reload();
            if assembly.is_some() {
                ctx.mode = Mode::Build;
            }
            ctx.assembly_doc = assembly;
            ctx.fetch_wanted = true;
            ctx.notify(format!("Recovered unsaved changes to {title}"));
        }
        Err(e) => ctx.notify(format!("Could not recover {}: {e}", path.display())),
    }
}

/// Plugs the slots of `rocket` that hold a delay of 0 s in a motor whose catalogue entry lists no delays. Such a motor has no
/// ejection charge, and only the configuration picker of earlier versions stored 0 s for it (it now stores a plugged motor), so
/// the 0 means "plugged". A motor that lists delays keeps its 0 s, which is a delay that can be chosen.
fn plug_delayless_motors(rocket: &mut Rocket, db: &bowshock_motors::MotorDb) {
    let mut plug = Vec::new();
    for config in rocket.configurations() {
        for slot in &config.motors {
            let delayless = slot.motor.as_ref().and_then(|m| find_motor(db, m)).is_some_and(|m| m.delays.is_empty());
            if delayless && slot.delay == 0.0 {
                plug.push((config.id, slot.mount));
            }
        }
    }
    for (config, mount) in plug {
        let _ = rocket.set_motor_delay(config, mount, f64::INFINITY);
    }
}

/// Registers the thrust curves an `.ork` stores in its ZIP (`thrustcurves/<digest>.rse`) for the motors the design names that
/// the motor database cannot resolve, so they fly and the ThrustCurve.org lookup is not needed for them.
///
/// Each distinct `(designation, manufacturer, digest)` of `imp.motor_digests` whose digest has an embedded curve becomes a
/// motor (the curve's first engine under the *design's* designation and manufacturer, so one digest carrying `J33N`, `I32N` and
/// `J34N` gives three motors; see [`Motor::renamed`] for its `eng:` id), added through [`Physics::add_embedded`](super::physics::Physics::add_embedded)
/// (a user motor, kept in the motors directory). The references of `rocket` that name them get the new ids. Returns the notes for
/// the import list: what was taken from the file, what could not be read and what could not be kept. A motor of the catalogue
/// stays the catalogue's.
fn use_embedded_curves(ctx: &mut Ctx, imp: &OrkImport, rocket: &mut Rocket) -> Vec<String> {
    let mut notes = Vec::new();
    let mut parsed: Vec<(&str, Option<Motor>)> = Vec::new();
    let mut registered: Vec<MotorRef> = Vec::new();
    let mut names: Vec<&str> = Vec::new();
    for (reference, digest) in &imp.motor_digests {
        if find_motor(ctx.physics.motors(), reference).is_some() {
            continue;
        }
        let Some(curve) = imp.embedded_curves.iter().find(|c| &c.digest == digest) else { continue };
        if !parsed.iter().any(|(d, _)| *d == digest.as_str()) {
            let motor = match bowshock_motors::parse_rse(&curve.rse) {
                Ok(engines) => engines.into_iter().next(),
                Err(e) => {
                    let prefix: String = digest.chars().take(8).collect();
                    notes.push(format!("thrust curve {prefix}… in the file could not be read: {e}"));
                    None
                }
            };
            parsed.push((digest.as_str(), motor));
        }
        let Some((_, Some(curve))) = parsed.iter().find(|(d, _)| *d == digest.as_str()) else { continue };
        let motor = curve.renamed(&reference.designation, &reference.manufacturer);
        registered.push(motor_ref(&motor));
        names.push(&reference.designation);
        notes.extend(ctx.physics.add_embedded(motor));
    }
    if !registered.is_empty() {
        let n = registered.len();
        notes.push(if n == 1 {
            format!("1 motor uses a thrust curve stored in the file ({})", names[0])
        } else {
            format!("{n} motors use thrust curves stored in the file ({})", names.join(", "))
        });
        carry_ids(rocket, &registered);
    }
    notes
}

/// Makes the references of `rocket` (every configuration's motors and every flight's own motor) that name one of `motors` and
/// carry no id name it exactly.
fn carry_ids(rocket: &mut Rocket, motors: &[MotorRef]) {
    let exact = |m: &MotorRef| -> Option<MotorRef> {
        if !m.id.is_empty() {
            return None;
        }
        motors.iter().find(|r| same_motor_name(&r.designation, &r.manufacturer, &m.designation, &m.manufacturer)).cloned()
    };
    let mut slots = Vec::new();
    for config in rocket.configurations() {
        for slot in &config.motors {
            if let Some(motor) = slot.motor.as_ref().and_then(exact) {
                slots.push((config.id, slot.mount, motor));
            }
        }
    }
    for (config, mount, motor) in slots {
        let _ = rocket.set_motor(config, mount, Some(motor));
    }
    let mut flights = rocket.flights().to_vec();
    for flight in &mut flights {
        if let FlightMotor::Motor(m) = &flight.motor {
            if let Some(motor) = exact(m) {
                flight.motor = FlightMotor::Motor(motor);
            }
        }
    }
    rocket.set_flights(flights);
}

/// Opens the assembly file at `path` as a document of its own (`AssemblyDef::to_rocket`): Save writes the next version back to it.
/// An assembly from elsewhere (a manufacturer's download) that the library lacks, or has at an older version, is added to the
/// library first and edited there.
fn open_assembly(ctx: &mut BuildCtx<'_>, path: &Path) {
    let def = std::fs::read(path).map_err(|e| e.to_string()).and_then(|bytes| bowshock_model::AssemblyDef::from_bytes(&bytes).map_err(|e| e.to_string()));
    match def {
        Ok(def) => {
            let mut path = path.to_path_buf();
            let outside = ctx.library.dir().is_some_and(|dir| !path.starts_with(dir));
            if outside && ctx.library.get(&def.identity).is_none_or(|e| e.def.version < def.version) {
                match ctx.library.save(&def) {
                    Ok(saved) => {
                        ctx.notify(format!("Added {} to your library", def.name));
                        path = saved;
                    }
                    Err(e) => ctx.notify(format!("Could not add {} to your library: {e}", def.name)),
                }
            }
            ctx.doc.replace(def.to_rocket(), None);
            ctx.loaded();
            ctx.drag.reload();
            ctx.mode = Mode::Build;
            ctx.assembly_doc = Some(AssemblyDoc { identity: def.identity, version: def.version, path });
        }
        Err(e) => ctx.notify(format!("Could not open {}: {e}", path.display())),
    }
}

/// Save in an assembly document: the edited document becomes the next version of the assembly, written over its file (renamed to
/// follow the name when the file is in the library). A document that no longer forms an assembly is refused in the error's words and
/// nothing is written.
pub(super) fn save_assembly(ctx: &mut Ctx) {
    let Some(open) = ctx.assembly_doc.clone() else { return };
    if !ctx.doc.is_dirty() {
        ctx.notify("No changes to save");
        return;
    }
    let name = ctx.doc.rocket().name.clone();
    let version = open.version + 1;
    let def = match bowshock_model::AssemblyDef::from_rocket(open.identity.clone(), version, &name, ctx.doc.rocket()) {
        Ok(def) => def,
        Err(e) => {
            ctx.notify(format!("Not saved: {e}"));
            return;
        }
    };
    let in_library = ctx.library.dir().is_some_and(|dir| open.path.parent() == Some(dir));
    let written = if in_library {
        ctx.library.save(&def)
    } else {
        library::write_atomic(&open.path, &library::file_bytes(&def)).map(|()| open.path.clone()).map_err(|e| e.to_string())
    };
    match written {
        Ok(path) => {
            ctx.library.refresh();
            ctx.assembly_doc = Some(AssemblyDoc { identity: def.identity, version, path });
            ctx.doc.mark_saved();
            ctx.notify(format!("Saved {name} · version {version}"));
        }
        Err(e) => ctx.notify(format!("Could not save {name}: {e}")),
    }
}

/// Save As in an assembly document: the document becomes a new assembly (a new identity, version 1, `<name> copy`) in the library;
/// the original is left as it was.
pub(super) fn save_assembly_as(ctx: &mut Ctx) {
    if ctx.assembly_doc.is_none() {
        return;
    }
    let name = format!("{} copy", ctx.doc.rocket().name);
    let def = match bowshock_model::AssemblyDef::from_rocket(bowshock_model::AssemblyId::random(), 1, &name, ctx.doc.rocket()) {
        Ok(def) => def,
        Err(e) => {
            ctx.notify(format!("Not saved: {e}"));
            return;
        }
    };
    match ctx.library.save(&def) {
        Ok(path) => {
            ctx.doc.edit("Rename", |r| r.name = name.clone());
            ctx.doc.mark_saved();
            ctx.assembly_doc = Some(AssemblyDoc { identity: def.identity, version: 1, path });
            ctx.notify(format!("Saved as {name} in your library"));
        }
        Err(e) => ctx.notify(format!("Could not save {name}: {e}")),
    }
}

/// What a save adds to the file: the time, a summary of the design and a thumbnail.
fn save_info(ctx: &Ctx) -> (String, Option<Summary>, Vec<u8>) {
    let rocket = ctx.doc.rocket();
    let balance = ctx.physics.balance();
    let motors = rocket.active_configuration().motors.iter().filter_map(|s| s.motor.as_ref()).map(|m| m.designation.clone()).collect();
    let summary = Summary {
        length: rocket.length(),
        diameter: rocket.reference_diameter().unwrap_or(0.0),
        mass: balance.map(|b| b.mass),
        margin_cal: balance.map(|b| b.margin_cal),
        motors,
    };
    let (width, height) = thumbnail::SIZE;
    (bowshock_motors::now_utc(), Some(summary), thumbnail::render(rocket, width, height))
}

/// Writes the document to `path` (its own path when `None`) with the copies of the motors and products it uses, then keeps its
/// undo history on this computer.
fn write_document(ctx: &mut Ctx, path: Option<&Path>) -> Result<(), DocError> {
    #[cfg_attr(not(feature = "parts"), allow(unused_mut))]
    let mut carried = carried_for_save(ctx.doc.rocket(), ctx.physics.motors());
    #[cfg(feature = "parts")]
    bowshock_parts::carry_products(ctx.doc.rocket(), &mut carried);
    ctx.doc.set_carried(carried);
    let (now, summary, png) = save_info(ctx);
    let save = SaveInfo { app_version: env!("CARGO_PKG_VERSION"), now: &now, summary, thumbnail: Some(&png) };
    match path {
        Some(path) => ctx.doc.save_as(path, &save)?,
        None => ctx.doc.save(&save)?,
    }
    ctx.recovery.save_history(&ctx.doc);
    Ok(())
}

/// Saves to the document's path, or asks for one. A document from a newer Bowshock is not written over: Save asks for a new
/// file, so the original keeps what this version dropped.
pub(super) fn save(ctx: &mut Ctx) -> Task<Message> {
    if ctx.assembly_doc.is_some() {
        save_assembly(ctx);
        return Task::none();
    }
    if ctx.doc.path().is_none() || ctx.doc.newer_format().is_some() {
        return pick_save(ctx);
    }
    match write_document(ctx, None) {
        Ok(()) => ctx.notify(format!("Saved {}.{EXTENSION}", ctx.doc.title())),
        Err(e) => ctx.notify(format!("Could not save: {e}")),
    }
    Task::none()
}

/// Saves to `path` and makes it the document's path.
pub(super) fn save_to(ctx: &mut Ctx, path: &Path) {
    match write_document(ctx, Some(path)) {
        Ok(()) => {
            ctx.notify(format!("Saved {}.{EXTENSION}", ctx.doc.title()));
            ctx.recent.push(path);
        }
        Err(e) => ctx.notify(format!("Could not save: {e}")),
    }
}

/// The import dialog (OpenRocket `.ork` only); the answer arrives as [`Message::OpenPath`], which imports by extension.
pub(super) fn pick_import() -> Task<Message> {
    dialogs::pick_file("Import OpenRocket design", &[("OpenRocket design", &["ork"])], Message::OpenPath)
}

/// File > Export OpenRocket (.ork)…: asks where, then writes the document as an OpenRocket design ([`bowshock_app_core::ork_export`]). The answer arrives as
/// [`Message::ExportedOrk`].
pub(super) fn export_ork(ctx: &Ctx) -> Task<Message> {
    let rocket = ctx.doc.rocket();
    if rocket.parts().is_empty() {
        return Task::done(Message::ExportedOrk(Err("the rocket has no parts".to_string())));
    }
    let export = bowshock_app_core::ork_export::export(rocket, ctx.physics.motors());
    let name = format!("{}.ork", ctx.doc.title());
    dialogs::save_file(ctx.env.export_file.clone(), "Export OpenRocket design", name, ("OpenRocket design", &["ork"]), move |path| {
        Message::ExportedOrk(match path {
            Some(p) => std::fs::write(&p, &export.bytes).map(|()| Some((p, export.warnings))).map_err(|e| e.to_string()),
            None => Ok(None),
        })
    })
}

/// The suffix an imported design's name gets, so the top bar says where the untitled document came from.
const IMPORTED: &str = " (imported)";

/// The open dialog; the answer arrives as [`Message::OpenPath`].
pub(super) fn pick_open() -> Task<Message> {
    dialogs::pick_file(
        "Open rocket",
        &[
            ("Bowshock, assembly or OpenRocket", &[EXTENSION, library::EXTENSION, "ork"]),
            ("Bowshock document", &[EXTENSION]),
            ("Bowshock assembly", &[library::EXTENSION]),
            ("OpenRocket design", &["ork"]),
        ],
        Message::OpenPath,
    )
}

/// The save dialog; the answer arrives as [`Message::SavePath`].
pub(super) fn pick_save(ctx: &Ctx) -> Task<Message> {
    let name = format!("{}.{EXTENSION}", ctx.doc.title());
    dialogs::save_file(None, "Save rocket", name, ("Bowshock document", &[EXTENSION]), Message::SavePath)
}

/// The "Save changes to <name>?" modal, centred over a dimmed backdrop that takes every click; `None` while no command waits on
/// an answer. Save (Enter) is the one primary action, Don't save is destructive, Cancel (Esc) goes back to the document.
pub(super) fn unsaved_modal(ctx: &Ctx) -> Option<iced::Element<'_, Message>> {
    use iced::widget::{row, text, Space};
    use iced::{Fill, Widget};

    use bowshock_ui::theme;
    use bowshock_ui::tokens::{SPACE_2, TEXT_BODY};
    use bowshock_ui::widgets::button::{button, Weight};

    ctx.unsaved.as_ref()?;
    let nothing = || Message::Chrome(bowshock_chrome::chrome::Message::Nothing);
    let body = text("Your changes will be lost if you don't save them.").size(TEXT_BODY).style(theme::muted);
    let discard: iced::Element<'_, Message> = button("Don't save", Weight::Destructive).on_press(Message::UnsavedDiscard).into();
    let cancel: iced::Element<'_, Message> = button("Cancel", Weight::Secondary).key("Esc").on_press(Message::UnsavedCancel).into();
    let save: iced::Element<'_, Message> = button("Save", Weight::Primary).key("↵").on_press(Message::UnsavedSave).into();
    let buttons = row![discard, Space::new().width(Fill), cancel, save].spacing(SPACE_2).align_y(iced::Center);
    Some(bowshock_ui::widgets::modal::modal(format!("Save changes to {}?", ctx.doc.title()), body.boxed(), buttons.boxed(), 420.0, nothing(), nothing()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_build::drag::Drags;
    use bowshock_model::Bulkhead;

    /// Opening an `.ork` imports it as a new untitled document and says so in the status strip.
    #[test]
    fn opening_an_ork_imports_it_as_an_untitled_document() {
        let ork = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bowshock-model/tests/data/mini_two_stage.ork");
        let mut ctx = Ctx::new();
        open(&mut BuildCtx::new(&mut ctx, &mut Drags::default()), &ork);
        assert_eq!(ctx.doc.rocket().name, "Mini two-stage (imported)");
        assert_eq!(ctx.doc.title(), "Mini two-stage (imported)");
        assert!(ctx.doc.path().is_none(), "an import has no .bowshock path until it is saved");
        assert!(!ctx.doc.is_dirty());
        assert_eq!(ctx.doc.rocket().configurations().len(), 2);
        let notice = ctx.notice.as_ref().map(|n| n.0.clone()).unwrap_or_default();
        assert!(notice.starts_with("Imported from OpenRocket"), "{notice}");
        // A file that is not an OpenRocket design is reported, and the document is kept.
        let bad = std::env::temp_dir().join(format!("bowshock-bad-{}.ork", std::process::id()));
        std::fs::write(&bad, "nope").unwrap();
        open(&mut BuildCtx::new(&mut ctx, &mut Drags::default()), &bad);
        std::fs::remove_file(&bad).ok();
        assert_eq!(ctx.doc.rocket().name, "Mini two-stage (imported)");
        assert!(ctx.notice.as_ref().is_some_and(|n| n.0.starts_with("Could not import")));
    }
    use bowshock_model::{DeployEvent, Deployment, InternalKind, MassRole, MaterialId, NoseShape, PartKind, RadialKind};
    use bowshock_motors::MotorDb;
    use bowshock_sim::from_model::{self, Level, Phase};

    /// The example rocket, built through the model API: the kit's `hpr_l1_cert`, a 76.2 mm high-power rocket on an H128W.
    fn build_example() -> Rocket {
        let mut r = Rocket::default();
        r.name = "hpr_l1_cert".to_string();
        r.designer = "Bowshock".to_string();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.9134, diameter: 0.0762 }).unwrap();
        r.set_name(tube, Some("Body tube".to_string()));

        // Three trapezoidal fins of 1/8 in G10 fiberglass (plywood that thin would flutter on the H128W) flush with the aft end of
        // the airframe, a pair of rail buttons.
        let fins = RadialKind::FinSet { root_chord: 0.120, tip_chord: 0.050, span: 0.0762, sweep: 0.060, thickness: 0.00318 };
        let fin_set = r.attach_radial(tube, 0.9134 - 0.120, 0.0, 3, fins).unwrap();
        r.set_material(fin_set, MaterialId::FIBERGLASS);
        let button = RadialKind::RailButton { height: 0.008, diameter: 0.011 };
        r.attach_radial(tube, 0.380, 0.0, 1, button.clone()).unwrap();
        r.attach_radial(tube, 0.620, 0.0, 1, button).unwrap();

        // The 38 mm motor mount with a centering ring at each end.
        let mount = r
            .attach_internal(tube, 0.5734, InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.340, motor_mount: true, overhang: 0.0 })
            .unwrap();
        let ring = InternalKind::Bulkhead(Bulkhead::new(0.006));
        r.attach_internal(tube, 0.5734, ring.clone()).unwrap();
        r.attach_internal(tube, 0.9134 - 0.006, ring).unwrap();

        // Recovery: a 36 in chute on the ejection charge, shock cord, an altimeter and ballast in the bay.
        let chute = InternalKind::Parachute {
            diameter: 0.9144,
            cd: 0.8,
            line_count: 6,
            line_length: 0.9144,
            line_material: MaterialId::BRAIDED_NYLON_2MM,
            packed_length: 0.200,
            packed_diameter: None,
            deploy: Deployment { event: DeployEvent::Ejection, delay: 0.0 },
        };
        r.attach_internal(tube, 0.250, chute).unwrap();
        r.attach_internal(tube, 0.150, InternalKind::ShockCord { length: 2.0, packed_length: 0.080 }).unwrap();
        r.attach_internal(tube, 0.470, InternalKind::MassComponent { mass: 0.045, length: 0.060, diameter: Some(0.030), role: MassRole::Altimeter }).unwrap();
        r.attach_internal(tube, 0.020, InternalKind::MassComponent { mass: 0.120, length: 0.040, diameter: None, role: MassRole::Ballast }).unwrap();

        // Configuration H128W (named after its motor).
        let db = MotorDb::bundled();
        let motor = db.find("H128W").expect("H128W is bundled");
        let id = r.active_config_id();
        r.set_motor(id, mount, Some(bowshock_model::MotorRef::new(motor.designation.clone(), motor.manufacturer.clone()))).unwrap();
        // Supplied with a 10 s delay (the longest listed) and drilled to 8 s, near the flight's optimum.
        r.set_motor_shipped(id, mount, motor.shipped_delay()).unwrap();
        r.set_motor_delay(id, mount, 8.0).unwrap();
        // The kit's four flights (Nominal, Windy, Hot day, Bigger motor) ship with the example; a new document has only Nominal.
        r.set_flights(bowshock_model::example_flights());
        r
    }

    /// A 4" rocket whose one motor mount is a ring of three 29 mm tubes holding the same motor: the fixture of `scripts/cluster.drive`.
    /// Regenerate it with `BOWSHOCK_WRITE_CLUSTER=crates/bowshock/scripts/fixtures/cluster.bowshock cargo test -p bowshock --bin bowshock --
    /// --ignored write_the_cluster_fixture`.
    #[test]
    #[ignore = "writes a fixture for screenshots"]
    fn write_the_cluster_fixture() {
        let Some(path) = std::env::var_os("BOWSHOCK_WRITE_CLUSTER") else { return };
        let mut r = Rocket::default();
        r.name = "Cluster of three".to_string();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.35, diameter: 0.1016, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 1.0, diameter: 0.1016 }).unwrap();
        r.set_name(tube, Some("Airframe".to_string()));
        let fins = r
            .attach_radial(tube, 1.0 - 0.2, 0.0, 3, RadialKind::FinSet { root_chord: 0.2, tip_chord: 0.08, span: 0.14, sweep: 0.12, thickness: 0.004 })
            .unwrap();
        r.set_material(fins, MaterialId::FIBERGLASS);
        let mount = r
            .attach_internal(tube, 0.6, InternalKind::InnerTube { outer_diameter: 0.0315, thickness: 0.0015, length: 0.4, motor_mount: true, overhang: 0.0 })
            .unwrap();
        r.set_name(mount, Some("Cluster mount".to_string()));
        assert!(r.set_cluster(mount, Some(bowshock_model::MotorCluster::new(bowshock_model::ClusterLayout::Ring, 3))));
        r.attach_internal(tube, 0.05, InternalKind::MassComponent { mass: 0.45, length: 0.08, diameter: None, role: MassRole::Ballast }).unwrap();
        let chute = InternalKind::Parachute {
            diameter: 0.9,
            cd: 0.8,
            line_count: 6,
            line_length: 0.9,
            line_material: MaterialId::BRAIDED_NYLON_2MM,
            packed_length: 0.15,
            packed_diameter: None,
            deploy: Deployment { event: DeployEvent::Apogee, delay: 1.0 },
        };
        r.attach_internal(tube, 0.2, chute).unwrap();
        let ring = InternalKind::Bulkhead(bowshock_model::Bulkhead::new(0.006));
        r.attach_internal(tube, 0.6, ring.clone()).unwrap();
        r.attach_internal(tube, 0.99 - 0.006, ring).unwrap();
        let db = MotorDb::bundled();
        let motor = db
            .motors
            .iter()
            .find(|m| (m.diameter - 0.029).abs() < 5e-4 && m.designation.starts_with('G') && m.length < 0.4 && !m.delays.is_empty())
            .expect("a 29 mm G motor is bundled");
        let config = r.active_config_id();
        r.set_motor(config, mount, Some(bowshock_model::MotorRef::new(motor.designation.clone(), motor.manufacturer.clone()))).unwrap();
        r.set_motor_delay(config, mount, motor.delays[motor.delays.len() / 2]).unwrap();
        std::fs::write(path, r.to_bytes()).unwrap();
    }

    /// Writes a dual-deploy rocket for screenshots of the recovery plan: `BOWSHOCK_WRITE_DUAL=/tmp/dual.bowshock cargo test -p
    /// bowshock --bin bowshock -- --ignored write_the_dual_deploy_fixture`.
    #[test]
    #[ignore = "writes a fixture for screenshots"]
    fn write_the_dual_deploy_fixture() {
        let Some(path) = std::env::var_os("BOWSHOCK_WRITE_DUAL") else { return };
        let mut r = Rocket::default();
        r.name = "dual_deploy".to_string();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        let main_bay = r.insert(1, PartKind::BodyTube { length: 0.40, diameter: 0.0762 }).unwrap();
        let av_bay = r.insert(2, PartKind::BodyTube { length: 0.25, diameter: 0.0762 }).unwrap();
        let booster = r.insert(3, PartKind::BodyTube { length: 0.65, diameter: 0.0762 }).unwrap();
        r.set_name(main_bay, Some("Main bay".to_string()));
        r.set_name(av_bay, Some("Av bay".to_string()));
        r.set_name(booster, Some("Booster".to_string()));
        let fins = RadialKind::FinSet { root_chord: 0.120, tip_chord: 0.050, span: 0.0762, sweep: 0.060, thickness: 0.00318 };
        r.attach_radial(booster, 0.65 - 0.120, 0.0, 3, fins).unwrap();
        let mount = r
            .attach_internal(
                booster,
                0.30,
                InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.340, motor_mount: true, overhang: 0.0 },
            )
            .unwrap();
        let chute = |d: f64, event: DeployEvent| InternalKind::Parachute {
            diameter: d,
            cd: 0.8,
            line_count: 6,
            line_length: d,
            line_material: MaterialId::BRAIDED_NYLON_2MM,
            packed_length: 0.15,
            packed_diameter: None,
            deploy: Deployment { event, delay: 0.0 },
        };
        let main = r.attach_internal(main_bay, 0.04, chute(0.9144, DeployEvent::Altitude(152.4))).unwrap();
        let drogue = r.attach_internal(booster, 0.04, chute(0.3, DeployEvent::Apogee)).unwrap();
        r.set_name(main, Some("Main".to_string()));
        r.set_name(drogue, Some("Drogue".to_string()));
        r.attach_internal(main_bay, 0.22, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
        r.attach_internal(booster, 0.22, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
        r.attach_internal(av_bay, 0.10, InternalKind::MassComponent { mass: 0.06, length: 0.07, diameter: Some(0.03), role: MassRole::Altimeter }).unwrap();
        // The av bay: a coupler through the main bay | av bay joint and the altimeter make it an avionics bay, pinned to both
        // bays, so the main comes out between the main bay and the av bay and the drogue between the av bay and the booster.
        let coupler = r.attach_internal(av_bay, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
        r.move_internal(coupler, av_bay, -0.1).unwrap();
        let id = r.active_config_id();
        r.set_motor(id, mount, Some(bowshock_model::MotorRef::new("H128W", "AeroTech"))).unwrap();
        r.set_motor_shipped(id, mount, Some(10.0)).unwrap();
        r.set_motor_delay(id, mount, 8.0).unwrap();
        std::fs::write(&path, r.to_bytes()).unwrap();
        // The loose variant: the main chosen to come out of the nose joint and no cord in the main bay, so the nose comes down
        // untethered.
        assert!(r.set_device_joint(main, bowshock_model::JointChoice::Joint(main_bay)));
        let cord = r.internals().iter().find(|p| p.parent == main_bay && matches!(p.kind, InternalKind::ShockCord { .. })).map(|p| p.id).unwrap();
        r.remove_internal(cord);
        let mut loose = std::path::PathBuf::from(path);
        loose.set_file_name("dual_loose.bowshock");
        std::fs::write(&loose, r.to_bytes()).unwrap();
        // The split variant: the nose comes down on its own under the main (it hangs from the nose), the rest on the drogue.
        let nose = r.parts()[0].id;
        assert!(r.set_device_hangs_from(main, Some(nose)));
        loose.set_file_name("dual_split.bowshock");
        std::fs::write(loose, r.to_bytes()).unwrap();
    }

    /// The example with its motor mount hanging 40 mm out of the back of its tube (`aft.bowshock`) and 80 mm up out of the front of it
    /// (`fore.bowshock`), written into `$BOWSHOCK_WRITE_OVERHANG` for screenshots (`BOWSHOCK_OPEN`): `BOWSHOCK_WRITE_OVERHANG=/tmp/overhang
    /// cargo test -p bowshock --bin bowshock -- --ignored write_the_overhanging_mount_fixtures`.
    #[test]
    #[ignore = "writes fixtures for screenshots"]
    fn write_the_overhanging_mount_fixtures() {
        let Some(dir) = std::env::var_os("BOWSHOCK_WRITE_OVERHANG").map(std::path::PathBuf::from) else { return };
        std::fs::create_dir_all(&dir).unwrap();
        for (name, offset) in [("aft", 0.5734 + 0.04), ("fore", -0.08)] {
            let mut r = build_example();
            let mount = r.motor_mounts()[0];
            r.move_internal(mount.id, mount.parent, offset).unwrap();
            let (_, tube_aft) = r.part_span(mount.parent).unwrap();
            let (fore, aft) = r.part_span(mount.id).unwrap();
            assert!(if name == "aft" { (aft - tube_aft - 0.04).abs() < 1e-9 } else { fore < r.stations()[1] - 0.079 }, "{name}: {fore}..{aft}");
            std::fs::write(dir.join(format!("{name}.bowshock")), r.to_bytes()).unwrap();
        }
    }

    /// A saved 0 s delay in a motor that lists no delays came from the old picker and means plugged; a motor that lists delays
    /// keeps its 0 s. Opening a file applies this and leaves the document unsaved-clean.
    #[test]
    fn opening_a_file_plugs_a_zero_delay_on_a_motor_with_no_delays() {
        let mut ctx = Ctx::new();
        let db = MotorDb::bundled();
        let plugged_only = db.motors.iter().find(|m| m.delays.is_empty()).expect("a plugged-only motor").clone();
        let with_delays = db.find("H128W").unwrap().clone();
        let mut r = Rocket::default();
        let tube = r.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        let mount = |r: &mut Rocket, at: f64| {
            r.attach_internal(tube, at, InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.1, motor_mount: true, overhang: 0.0 })
                .unwrap()
        };
        let (a, b) = (mount(&mut r, 0.1), mount(&mut r, 0.3));
        let id = r.active_config_id();
        for (m, motor) in [(a, &plugged_only), (b, &with_delays)] {
            r.set_motor(id, m, Some(bowshock_model::MotorRef::new(motor.designation.clone(), motor.manufacturer.clone()))).unwrap();
            r.set_motor_delay(id, m, 0.0).unwrap();
        }
        let path = std::env::temp_dir().join(format!("bowshock-plug-{}.bowshock", std::process::id()));
        std::fs::write(&path, r.to_bytes()).unwrap();
        open(&mut BuildCtx::new(&mut ctx, &mut Drags::default()), &path);
        std::fs::remove_file(&path).ok();
        let slot = |m| ctx.doc.rocket().active_configuration().slot(m).unwrap().delay;
        assert!(slot(a).is_infinite(), "no delays listed: the 0 s was the old picker's, so plugged");
        assert_eq!(slot(b), 0.0, "a motor that lists delays keeps its 0 s");
        assert!(!ctx.doc.is_dirty());
    }

    /// A file carries the motors it flies: opened where the motor database lacks one, the carried copy flies.
    #[test]
    fn a_file_flies_the_motor_it_carries_when_the_database_lacks_it() {
        let mut rocket = build_example();
        let mut motor = MotorDb::bundled().find("H128W").unwrap().clone();
        motor.designation = "Z128Q".to_string();
        motor.manufacturer = "Nowhere Motors".to_string();
        motor.id = "eng:carried-only-test".to_string();
        let reference = from_model::motor_ref(&motor);
        let config = rocket.active_config_id();
        let mount = rocket.motor_mounts()[0].id;
        rocket.set_motor(config, mount, Some(reference.clone())).unwrap();
        rocket.set_carried(bowshock_model::Carried { motors: vec![from_model::motor_copy(&motor)], products: Vec::new() });
        let path = std::env::temp_dir().join(format!("bowshock-carried-{}.bowshock", std::process::id()));
        std::fs::write(&path, rocket.to_bytes()).unwrap();
        let mut ctx = Ctx::new();
        assert!(find_motor(ctx.physics.motors(), &reference).is_none(), "the database does not have it");
        open(&mut BuildCtx::new(&mut ctx, &mut Drags::default()), &path);
        std::fs::remove_file(&path).ok();
        assert_eq!(ctx.doc.rocket().active_configuration().slot(mount).unwrap().motor.as_ref(), Some(&reference));
        ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.units, false);
        assert!(!ctx.physics.warnings().iter().any(|w| w.message.contains("not in the motor database")), "{:?}", ctx.physics.warnings());
        assert!(super::super::motor_fetch::missing(ctx.doc.rocket(), ctx.physics.motors()).is_empty());
    }

    /// Keeps `assets/examples/hpr_l1_cert.bowshock` in step with [`build_example`] and the model's save format. Regenerate it
    /// with `BOWSHOCK_WRITE_EXAMPLE=1 cargo test -p bowshock example_is_current`.
    #[test]
    fn example_is_current() {
        let built = build_example();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/examples/hpr_l1_cert.bowshock");
        if std::env::var_os("BOWSHOCK_WRITE_EXAMPLE").is_some() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, built.to_bytes()).unwrap();
        }
        let shipped = Rocket::from_bytes(EXAMPLE).expect("the shipped example loads");
        assert_eq!(shipped, built, "assets/examples/hpr_l1_cert.bowshock is stale: regenerate it (see this test's docs)");
    }

    #[test]
    fn the_example_is_the_kits_rocket_and_flies_stable() {
        let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
        assert!((rocket.length() - 1.142).abs() < 1e-9 && rocket.reference_diameter() == Some(0.0762));
        let db = MotorDb::bundled();
        let balance = from_model::balance(&rocket, &db, Phase::Full, 0.3, 0.0, true).unwrap();
        // A well-built 3-fin rocket on this motor: stable between 1 and 6 calibers, no errors.
        assert!(balance.margin_cal > 1.0 && balance.margin_cal < 6.0, "margin {}", balance.margin_cal);
        let warnings = from_model::warnings(&rocket, &db, &balance);
        assert!(warnings.iter().all(|w| w.level != Level::Err), "{warnings:?}");
    }

    /// The two-stage example (the kit's `two_stage`): an I284W booster under an H128W sustainer, separating at the joint behind
    /// the sustainer's motor.
    fn build_two_stage() -> Rocket {
        let mut r = Rocket::default();
        r.name = "two_stage".to_string();
        r.designer = "Bowshock".to_string();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        let sustainer = r.insert(1, PartKind::BodyTube { length: 0.642, diameter: 0.0762 }).unwrap();
        let booster = r.insert(2, PartKind::BodyTube { length: 0.530, diameter: 0.0762 }).unwrap();
        r.set_name(sustainer, Some("Sustainer tube".to_string()));
        r.set_name(booster, Some("Booster tube".to_string()));
        // Fiberglass fins, 4.8 mm: the sustainer passes Mach 1 and plywood of 3.2 mm would flutter. The booster's larger set keeps the
        // full stack's margin above 1 caliber.
        let upper_fins = r
            .attach_radial(
                sustainer,
                0.642 - 0.120,
                0.0,
                3,
                RadialKind::FinSet { root_chord: 0.120, tip_chord: 0.050, span: 0.0762, sweep: 0.060, thickness: 0.0048 },
            )
            .unwrap();
        let lower_fins = r
            .attach_radial(
                booster,
                0.530 - 0.150,
                0.0,
                4,
                RadialKind::FinSet { root_chord: 0.150, tip_chord: 0.060, span: 0.100, sweep: 0.080, thickness: 0.0048 },
            )
            .unwrap();
        r.set_material(upper_fins, MaterialId::FIBERGLASS);
        r.set_material(lower_fins, MaterialId::FIBERGLASS);
        let mount_kind = InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.340, motor_mount: true, overhang: 0.0 };
        let upper = r.attach_internal(sustainer, 0.302, mount_kind.clone()).unwrap();
        let lower = r.attach_internal(booster, 0.190, mount_kind).unwrap();
        let ring = InternalKind::Bulkhead(Bulkhead::new(0.006));
        for (tube, offsets) in [(sustainer, [0.302, 0.636]), (booster, [0.190, 0.524])] {
            for offset in offsets {
                r.attach_internal(tube, offset, ring.clone()).unwrap();
            }
        }
        r.attach_internal(
            sustainer,
            0.080,
            InternalKind::Parachute {
                diameter: 0.762,
                cd: 0.8,
                line_count: 6,
                line_length: 0.762,
                line_material: MaterialId::BRAIDED_NYLON_2MM,
                packed_length: 0.180,
                packed_diameter: None,
                deploy: Deployment { event: DeployEvent::Ejection, delay: 0.0 },
            },
        )
        .unwrap();
        r.attach_internal(sustainer, 0.020, InternalKind::MassComponent { mass: 0.045, length: 0.040, diameter: Some(0.030), role: MassRole::Altimeter })
            .unwrap();
        // Nose ballast: brings the full stack's margin above 1 caliber with the booster's fins.
        r.attach_internal(sustainer, 0.005, InternalKind::MassComponent { mass: 0.180, length: 0.030, diameter: None, role: MassRole::Ballast }).unwrap();
        let db = MotorDb::bundled();
        let id = r.active_config_id();
        for (mount, name) in [(upper, "H128W"), (lower, "I284W")] {
            let motor = db.find(name).expect("bundled");
            r.set_motor(id, mount, Some(bowshock_model::MotorRef::new(motor.designation.clone(), motor.manufacturer.clone()))).unwrap();
            // Supplied with the longest listed delay; the sustainer's is drilled to 8 s, the booster's charge is left at its 10 s.
            r.set_motor_shipped(id, mount, motor.shipped_delay()).unwrap();
            r.set_motor_delay(id, mount, if name == "H128W" { 8.0 } else { 10.0 }).unwrap();
        }
        r.set_flights(bowshock_model::example_flights().into_iter().take(3).collect());
        r
    }

    /// Keeps `assets/examples/two_stage.bowshock` in step with [`build_two_stage`] (regenerate like the first example) and checks
    /// the model finds the separation behind the sustainer's motor.
    #[test]
    fn two_stage_example_is_current() {
        let built = build_two_stage();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/examples/two_stage.bowshock");
        if std::env::var_os("BOWSHOCK_WRITE_EXAMPLE").is_some() {
            std::fs::write(&path, built.to_bytes()).unwrap();
        }
        let shipped = Rocket::from_bytes(TWO_STAGE).expect("the shipped example loads");
        assert_eq!(shipped, built, "assets/examples/two_stage.bowshock is stale: regenerate it (see example_is_current)");
        let stages = shipped.stages();
        assert_eq!(stages.len(), 2);
        let separation = stages[0].separation.expect("a joint behind the sustainer's motor");
        assert!((separation.station - 0.8706).abs() < 1e-9);
    }
}

#[cfg(test)]
mod menu_tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("bowshock-{}-{name}", std::process::id()))
    }

    /// Saving clears the dirty dot and says what was saved; the saved file enters the recent list.
    #[test]
    fn save_clears_dirty_and_reports() {
        let path = temp("hpr_l1_cert.bowshock");
        let mut ctx = Ctx::new();
        example(&mut BuildCtx::new(&mut ctx, &mut bowshock_build::drag::Drags::default()));
        ctx.doc.edit("Rename", |r| r.name = "x".to_string());
        assert!(ctx.doc.is_dirty());
        save_to(&mut ctx, &path);
        std::fs::remove_file(&path).ok();
        assert!(!ctx.doc.is_dirty());
        assert_eq!(ctx.notice.as_ref().map(|n| n.0.clone()), Some(format!("Saved {}.{EXTENSION}", ctx.doc.title())));
        assert_eq!(ctx.recent.paths().len(), 1);
    }

    /// The export and print dialogs hold the app: other commands are swallowed, Escape closes them, and an empty rocket opens none.
    #[test]
    fn the_export_and_print_dialogs_are_modal() {
        use crate::app::App;
        use bowshock_build::export;
        use bowshock_chrome::print;
        let mut app = App::with_example();
        let _ = app.update(Message::Export(export::Message::Open(crate::app::menu::ExportKind::Image)));
        assert!(app.export.is_open());
        let _ = app.update(Message::New);
        assert!(!app.ctx().doc.rocket().parts().is_empty(), "New is swallowed while the dialog is up");
        let _ = app.update(Message::Cancel);
        assert!(!app.export.is_open());
        let _ = app.update(Message::Print(print::Message::Open));
        assert!(app.print.is_open());
        let _ = app.update(Message::Cancel);
        assert!(!app.print.is_open());
        let _ = app.update(Message::New);
        let _ = app.update(Message::Export(export::Message::Open(crate::app::menu::ExportKind::Model)));
        assert!(!app.export.is_open(), "nothing to export from an empty rocket");
    }

    /// A ZIP of stored entries (the importer does not check CRCs).
    fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut zip, mut central) = (Vec::new(), Vec::new());
        for (name, data) in entries {
            let offset = zip.len() as u32;
            for (bytes, header) in [(&mut zip, true), (&mut central, false)] {
                bytes.extend_from_slice(if header { &[0x50, 0x4b, 3, 4] } else { &[0x50, 0x4b, 1, 2, 20, 0] });
                bytes.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
                bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
                bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
                bytes.extend_from_slice(&(name.len() as u16).to_le_bytes());
                bytes.extend_from_slice(&[0, 0]);
                if !header {
                    bytes.extend_from_slice(&[0; 10]);
                    bytes.extend_from_slice(&offset.to_le_bytes());
                }
                bytes.extend_from_slice(name.as_bytes());
                if header {
                    bytes.extend_from_slice(data);
                }
            }
        }
        let start = zip.len() as u32;
        zip.extend_from_slice(&central);
        zip.extend_from_slice(&[0x50, 0x4b, 5, 6, 0, 0, 0, 0]);
        zip.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        zip.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        zip.extend_from_slice(&(central.len() as u32).to_le_bytes());
        zip.extend_from_slice(&start.to_le_bytes());
        zip.extend_from_slice(&[0, 0]);
        zip
    }

    /// A design whose configurations fly the given `(designation, manufacturer, digest)` motors from one mount.
    fn ork_with(motors: &[(&str, &str, &str)]) -> String {
        let ids = ["c1", "c2", "c3", "c4"];
        let configs: String = ids
            .iter()
            .take(motors.len())
            .enumerate()
            .map(|(i, id)| format!("<motorconfiguration configid=\"{id}\"{}/>", if i == 0 { " default=\"true\"" } else { "" }))
            .collect();
        let motors: String = motors
            .iter()
            .zip(ids)
            .map(|((d, m, g), id)| {
                format!("<motor configid=\"{id}\"><manufacturer>{m}</manufacturer><digest>{g}</digest><designation>{d}</designation><diameter>0.038</diameter><length>0.356</length><delay>none</delay></motor>")
            })
            .collect();
        format!(
            "<openrocket version=\"1.11\"><rocket><name>t</name>{configs}<subcomponents><stage><name>s</name><subcomponents>\
             <nosecone><name>n</name><material type=\"bulk\" density=\"1050\">p</material><length>0.2</length><thickness>0.002</thickness><shape>ogive</shape><shapeparameter>1.0</shapeparameter><aftradius>0.025</aftradius></nosecone>\
             <bodytube><name>body</name><material type=\"bulk\" density=\"680.0\">Cardboard</material><length>0.86</length><radius>0.0508</radius><thickness>0.0013</thickness><subcomponents>\
             <innertube><name>mount</name><axialoffset method=\"bottom\">0.0</axialoffset><length>0.6</length><outerradius>0.0205</outerradius><thickness>0.0015</thickness>\
             <motormount><ignitionevent>automatic</ignitionevent><overhang>0.0</overhang>{motors}</motormount></innertube>\
             </subcomponents></bodytube></subcomponents></stage></subcomponents></rocket></openrocket>"
        )
    }

    const RSE: &str = "<engine-database><engine-list><engine mfg=\"AeroTech\" code=\"Q32N\" dia=\"38\" len=\"356\" initWt=\"647\" propWt=\"380.5\" delays=\"1000\">\
        <data><eng-data t=\"0\" f=\"0\" m=\"647\"/><eng-data t=\"1\" f=\"30\" m=\"500\"/><eng-data t=\"20\" f=\"0\" m=\"266.5\"/></data></engine></engine-list></engine-database>";

    fn open_zip(ctx: &mut Ctx, tag: &str, ork: &str, curves: &[(&str, &str)]) {
        let names: Vec<String> = curves.iter().map(|(d, _)| format!("thrustcurves/{d}.rse")).collect();
        let mut entries: Vec<(&str, &[u8])> = vec![("rocket.ork", ork.as_bytes())];
        entries.extend(names.iter().zip(curves).map(|(n, (_, text))| (n.as_str(), text.as_bytes())));
        let path = std::env::temp_dir().join(format!("bowshock-embedded-{tag}-{}.ork", std::process::id()));
        std::fs::write(&path, stored_zip(&entries)).unwrap();
        open(&mut BuildCtx::new(ctx, &mut bowshock_build::drag::Drags::default()), &path);
        std::fs::remove_file(&path).ok();
    }

    /// The thrust curves stored in an `.ork` fly the motors that carry their digest: every name of the digest is a user motor with
    /// the curve's data, the document's references name them by id, and nothing is fetched for them.
    #[test]
    fn an_ork_with_stored_thrust_curves_flies_them_without_a_lookup() {
        let mut ctx = Ctx::new();
        ctx.env.fetch_motors = true;
        let ork = ork_with(&[("Q33N", "AeroTech", "d1"), ("Q32N", "AeroTech", "d1"), ("Q34N", "Kuhns", "d1")]);
        open_zip(&mut ctx, "all", &ork, &[("d1", RSE)]);
        let rocket = ctx.doc.rocket();
        assert_eq!(rocket.configurations().len(), 3);
        let db = ctx.physics.motors();
        let curve = bowshock_motors::parse_rse(RSE).unwrap().remove(0);
        for (designation, manufacturer) in [("Q33N", "AeroTech"), ("Q32N", "AeroTech"), ("Q34N", "Kuhns")] {
            let reference = rocket
                .configurations()
                .iter()
                .flat_map(|c| c.motors.iter().filter_map(|s| s.motor.clone()))
                .find(|m| m.designation == designation)
                .unwrap_or_else(|| panic!("{designation} is not in a configuration"));
            assert!(reference.id.starts_with("eng:") && reference.manufacturer == manufacturer, "{reference:?}");
            let motor = find_motor(db, &reference).unwrap_or_else(|| panic!("{designation} does not resolve"));
            assert_eq!(motor.id, reference.id);
            assert_eq!((motor.designation.as_str(), motor.manufacturer.as_str()), (designation, manufacturer));
            assert_eq!(motor.points, curve.points);
            assert!((motor.total_impulse() - curve.total_impulse()).abs() < 1e-9 && motor.total_impulse() > 100.0);
            assert!((motor.total_mass - 0.647).abs() < 1e-9 && (motor.propellant_mass - 0.3805).abs() < 1e-9);
            let index = db.position(&motor.id).unwrap();
            assert_eq!(ctx.physics.motor_origin(index), super::super::physics::MotorOrigin::File);
        }
        assert!(super::super::motor_fetch::missing(rocket, db).is_empty());
        ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.units, false);
        assert!(!ctx.physics.warnings().iter().any(|w| w.message.contains("not in the motor database")), "{:?}", ctx.physics.warnings());
        assert!(ctx.import_notes.iter().any(|n| n == "3 motors use thrust curves stored in the file (Q33N, Q32N, Q34N)"), "{:?}", ctx.import_notes);
        let _ = super::super::motor_fetch::start(&mut ctx);
        assert!(!ctx.notice.as_ref().is_some_and(|n| n.0.starts_with("Fetching")), "no lookup for motors the file carries");
    }

    /// A catalogue motor keeps the catalogue entry, and a digest without a stored curve stays missing (and is looked up).
    #[test]
    fn a_catalogue_motor_or_an_unstored_digest_is_not_taken_from_the_file() {
        let mut ctx = Ctx::new();
        let ork = ork_with(&[("H128W", "AeroTech", "d1"), ("X999Q", "Nobody", "d9"), ("Q32N", "AeroTech", "d1")]);
        open_zip(&mut ctx, "mixed", &ork, &[("d1", RSE)]);
        let rocket = ctx.doc.rocket();
        let named =
            |d: &str| rocket.configurations().iter().flat_map(|c| c.motors.iter().filter_map(|s| s.motor.clone())).find(|m| m.designation == d).unwrap();
        assert!(named("H128W").id.is_empty(), "the catalogue's H128W stays a name");
        assert!(named("X999Q").id.is_empty());
        assert!(named("Q32N").id.starts_with("eng:"));
        assert_eq!(super::super::motor_fetch::missing(rocket, ctx.physics.motors()), vec![MotorRef::new("X999Q", "Nobody")]);
        assert!(ctx.import_notes.iter().any(|n| n == "1 motor uses a thrust curve stored in the file (Q32N)"), "{:?}", ctx.import_notes);
        // A curve that cannot be read is noted, and its motor is left to the lookup.
        let ork = ork_with(&[("Q35N", "AeroTech", "0123456789abcdef")]);
        open_zip(&mut ctx, "broken", &ork, &[("0123456789abcdef", "<engine-database/>")]);
        assert!(ctx.import_notes.iter().any(|n| n.starts_with("thrust curve 01234567… in the file could not be read: ")), "{:?}", ctx.import_notes);
        assert_eq!(super::super::motor_fetch::missing(ctx.doc.rocket(), ctx.physics.motors()), vec![MotorRef::new("Q35N", "AeroTech")]);
    }
}
