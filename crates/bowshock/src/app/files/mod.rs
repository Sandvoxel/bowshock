//! File commands: New, Open, Save, Save As and the built-in example, with the unsaved-changes guard.

use std::path::{Path, PathBuf};

use bowshock_app_core::diagnostics::{self, Level};
use bowshock_app_core::document::DocError;
use bowshock_app_core::flight::carried_for_save;
use bowshock_app_core::{history, recovery, thumbnail};
use bowshock_model::ork::OrkImport;
use bowshock_model::{FlightMotor, MotorRef, Rocket, SaveInfo, Summary};
use bowshock_motors::{same_motor_name, Motor};
use bowshock_sim::from_model::{find_motor, motor_ref, Phase};
use iced::Task;

use super::dialogs;
use super::document::{AssemblyDoc, EXTENSION};
use crate::app::{library, Ctx, Message, Mode, Pending};
use bowshock_build::build::BuildCtx;

use bowshock_app_core::examples;

/// The default example's file (tests).
#[cfg(test)]
const EXAMPLE: &[u8] = include_bytes!("../../../assets/examples/hpr_l1_cert.bowshock");
/// The two-stage example's file (tests).
#[cfg(test)]
const TWO_STAGE: &[u8] = include_bytes!("../../../assets/examples/two_stage.bowshock");

/// Whether the command `what` may replace the document now. With unsaved changes it does not: the command is parked in
/// `unsaved` and the "Save changes?" modal opens; its three answers are [`proceed`] (after saving, or without).
pub(super) fn guard(ctx: &Ctx, unsaved: &mut Option<Pending>, what: Pending) -> bool {
    if !ctx.doc.is_dirty() {
        return true;
    }
    *unsaved = Some(what);
    false
}

/// Runs a command the unsaved-changes modal was holding back.
pub(super) fn proceed(ctx: &mut BuildCtx<'_>, recovery: &mut recovery::Recovery, fetch_wanted: &mut bool, what: Pending) -> Task<Message> {
    match what {
        Pending::New => {
            new(ctx);
            *fetch_wanted = false;
        }
        Pending::Open => return pick_open(),
        Pending::Example => *fetch_wanted |= example(ctx),
        Pending::OpenExample(id) => *fetch_wanted |= open_example(ctx, id),
        Pending::Import => return pick_import(),
        Pending::Recent(path) => *fetch_wanted |= open(ctx, &path),
        Pending::Exit => {
            recovery.shutdown();
            return iced::exit();
        }
    }
    Task::none()
}

/// The modal's *Save*: saves to the document's path (or opens Save As) and then runs the held command. A failed save, or a
/// Save As that is cancelled, abandons the command and keeps the document.
pub(super) fn save_then(
    ctx: &mut BuildCtx<'_>,
    saving_for: &mut Option<Pending>,
    recovery: &mut recovery::Recovery,
    fetch_wanted: &mut bool,
    what: Pending,
) -> Task<Message> {
    if ctx.doc.path().is_none() && ctx.assembly_doc.is_none() {
        *saving_for = Some(what);
        return pick_save(ctx);
    }
    let task = save(ctx, recovery);
    if ctx.doc.is_dirty() {
        return task;
    }
    proceed(ctx, recovery, fetch_wanted, what)
}

/// The save dialog answered while the modal's *Save* waited for it.
pub(super) fn saved_as(
    ctx: &mut BuildCtx<'_>,
    saving_for: &mut Option<Pending>,
    recovery: &mut recovery::Recovery,
    fetch_wanted: &mut bool,
    path: Option<PathBuf>,
) -> Task<Message> {
    let pending = saving_for.take();
    let Some(path) = path else { return Task::none() };
    save_to(ctx, recovery, &path);
    match pending {
        Some(what) if !ctx.doc.is_dirty() => proceed(ctx, recovery, fetch_wanted, what),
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
pub(super) fn example(ctx: &mut BuildCtx<'_>) -> bool {
    let id = ctx.env.example.clone().and_then(|id| examples::get(&id).map(|e| e.id)).unwrap_or(examples::DEFAULT);
    open_example(ctx, id)
}

/// Loads the example `id` ([`examples::ALL`]) as an unsaved document named after it.
pub(super) fn open_example(ctx: &mut BuildCtx<'_>, id: &str) -> bool {
    let Some(example) = examples::get(id) else {
        ctx.notify(format!("There is no example {id}"));
        return false;
    };
    match Rocket::from_bytes(example.bytes) {
        Ok(rocket) => {
            ctx.doc.replace(rocket, None);
            ctx.loaded();
            ctx.drag.reload();
            log::info!("opened example {id}");
            true
        }
        Err(e) => {
            log::error!("example {id} is not loadable: {e}");
            ctx.notify(format!("The example rocket is not loadable: {e}"));
            false
        }
    }
}

/// Opens the file at `path`, reporting failure in the status strip. An OpenRocket `.ork` is imported as a new untitled document
/// (see `bowshock_model::ork`); the status strip says how many things could not be carried over.
pub(super) fn open(ctx: &mut BuildCtx<'_>, path: &Path) -> bool {
    let has_extension = |ext: &str| path.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext));
    if has_extension(library::EXTENSION) {
        open_assembly(ctx, path);
        return false;
    }
    if has_extension(recovery::EXTENSION) {
        return restore(ctx, path);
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
                ctx.notify(match notes.len() {
                    0 => "Imported from OpenRocket".to_string(),
                    1 => "Imported from OpenRocket · 1 note".to_string(),
                    n => format!("Imported from OpenRocket · {n} notes"),
                });
                ctx.import_notes = notes;
                diagnostics::log(Level::Info, "files", format!("Imported OpenRocket {}", path.display()));
                return true;
            }
            Err(e) => {
                diagnostics::log(Level::Error, "files", format!("Could not import {}: {e}", path.display()));
                ctx.file_error = Some(format!("Could not import {}: {e}", path.display()));
                return false;
            }
        }
    }
    let mut notices = Vec::new();
    let physics = &mut ctx.core.physics;
    let loaded = ctx.core.doc.load(path, |rocket| {
        notices = physics.adopt_motor_copies(rocket);
        plug_delayless_motors(rocket, physics.motors());
    });
    match loaded {
        Ok(()) => {
            diagnostics::log(Level::Info, "files", format!("Opened {}", path.display()));
            ctx.loaded();
            ctx.drag.reload();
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
            true
        }
        Err(e) => {
            diagnostics::log(Level::Error, "files", format!("Could not open {}: {e}", path.display()));
            ctx.file_error = Some(format!("Could not open {}: {e}", path.display()));
            false
        }
    }
}

/// Restores the crash recovery file at `path` into this window (see `bowshock_app_core::recovery`): the document comes back
/// unsaved, with its undo history.
pub(super) fn restore(ctx: &mut BuildCtx<'_>, path: &Path) -> bool {
    match recovery::restore(path) {
        Ok((doc, assembly, title)) => {
            ctx.doc = doc;
            ctx.loaded();
            ctx.drag.reload();
            if assembly.is_some() {
                ctx.mode = Mode::Build;
            }
            ctx.assembly_doc = assembly;
            ctx.notify(format!("Recovered unsaved changes to {title}"));
            diagnostics::log(Level::Info, "recovery", format!("Restored {}", path.display()));
            true
        }
        Err(e) => {
            diagnostics::log(Level::Error, "recovery", format!("Could not recover {}: {e}", path.display()));
            ctx.file_error = Some(format!("Could not recover {}: {e}", path.display()));
            false
        }
    }
}

/// Plugs the slots of `rocket` holding a 0 s delay in a motor whose catalogue entry lists no delays (no ejection charge): older picker
/// versions stored 0 s for a plugged motor. A motor that lists delays keeps its 0 s.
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

/// Registers the thrust curves an `.ork` stores (`thrustcurves/<digest>.rse`) for motors the database cannot resolve, as user motors via
/// `Physics::add_embedded` (see `Motor::renamed` for the `eng:` id), and points `rocket` at them. Returns the import-list notes.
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

/// Opens the assembly file at `path` as a document of its own (`AssemblyDef::to_rocket`); Save writes the next version back to it.
/// An assembly the library lacks, or has at an older version, is added to the library first.
fn open_assembly(ctx: &mut BuildCtx<'_>, path: &Path) {
    let def = std::fs::read(path).map_err(|e| e.to_string()).and_then(|bytes| bowshock_model::AssemblyDef::from_bytes(&bytes).map_err(|e| e.to_string()));
    match def {
        Ok(def) => {
            log::info!("opened assembly {} (version {}) from {}", def.name, def.version, path.display());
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
        Err(e) => {
            log::error!("could not open assembly {}: {e}", path.display());
            ctx.file_error = Some(format!("Could not open {}: {e}", path.display()));
        }
    }
}

/// Save in an assembly document: the edit becomes the assembly's next version, written over its file (renamed to follow the name in
/// the library). A document that no longer forms an assembly is refused with the reason and nothing is written.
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
            log::warn!("assembly {name} not saved: {e}");
            ctx.file_error = Some(format!("Not saved: {e}"));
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
            log::info!("saved assembly {name} version {version} to {}", path.display());
            ctx.assembly_doc = Some(AssemblyDoc { identity: def.identity, version, path });
            ctx.doc.mark_saved();
            ctx.file_error = None;
            ctx.notify(format!("Saved {name} · version {version}"));
        }
        Err(e) => {
            log::error!("could not save assembly {name}: {e}");
            ctx.file_error = Some(format!("Could not save {name}: {e}"));
        }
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
            log::warn!("assembly {name} not saved: {e}");
            ctx.file_error = Some(format!("Not saved: {e}"));
            return;
        }
    };
    match ctx.library.save(&def) {
        Ok(path) => {
            ctx.doc.edit("Rename", |r| r.name = name.clone());
            ctx.doc.mark_saved();
            ctx.file_error = None;
            log::info!("saved assembly {name} as a new library entry at {}", path.display());
            ctx.assembly_doc = Some(AssemblyDoc { identity: def.identity, version: 1, path });
            ctx.notify(format!("Saved as {name} in your library"));
        }
        Err(e) => {
            log::error!("could not save assembly {name} to the library: {e}");
            ctx.file_error = Some(format!("Could not save {name}: {e}"));
        }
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
fn write_document(ctx: &mut Ctx, recovery: &mut recovery::Recovery, path: Option<&Path>) -> Result<(), DocError> {
    let carried = carried_for_save(ctx.doc.rocket(), ctx.physics.motors());
    #[cfg(feature = "parts")]
    let carried = {
        let mut carried = carried;
        bowshock_parts::carry_products(ctx.doc.rocket(), &mut carried);
        carried
    };
    ctx.doc.set_carried(carried);
    let (now, summary, png) = save_info(ctx);
    let save = SaveInfo { app_version: env!("CARGO_PKG_VERSION"), now: &now, summary, thumbnail: Some(&png) };
    match path {
        Some(path) => ctx.doc.save_as(path, &save)?,
        None => ctx.doc.save(&save)?,
    }
    recovery.save_history(&ctx.doc);
    ctx.file_error = None;
    Ok(())
}

/// Saves to the document's path, or asks for one. A document from a newer Bowshock is not written over: Save asks for a new
/// file, so the original keeps what this version dropped.
pub(super) fn save(ctx: &mut Ctx, recovery: &mut recovery::Recovery) -> Task<Message> {
    if ctx.assembly_doc.is_some() {
        save_assembly(ctx);
        return Task::none();
    }
    if ctx.doc.path().is_none() || ctx.doc.newer_format().is_some() {
        return pick_save(ctx);
    }
    match write_document(ctx, recovery, None) {
        Ok(()) => {
            diagnostics::log(Level::Info, "files", format!("Saved {}.{EXTENSION}", ctx.doc.title()));
            ctx.notify(format!("Saved {}.{EXTENSION}", ctx.doc.title()));
        }
        Err(e) => {
            diagnostics::log(Level::Error, "files", format!("Could not save: {e}"));
            ctx.file_error = Some(format!("Could not save: {e}"));
        }
    }
    Task::none()
}

/// Saves to `path` and makes it the document's path.
pub(super) fn save_to(ctx: &mut Ctx, recovery: &mut recovery::Recovery, path: &Path) {
    match write_document(ctx, recovery, Some(path)) {
        Ok(()) => {
            diagnostics::log(Level::Info, "files", format!("Saved {}", path.display()));
            ctx.notify(format!("Saved {}.{EXTENSION}", ctx.doc.title()));
            ctx.recent.push(path);
        }
        Err(e) => {
            diagnostics::log(Level::Error, "files", format!("Could not save {}: {e}", path.display()));
            ctx.file_error = Some(format!("Could not save: {e}"));
        }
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
    let (size, warnings) = (export.bytes.len(), export.warnings);
    dialogs::save_bytes(ctx.env.export_file.clone(), "Export OpenRocket design", name, ("OpenRocket design", &["ork"]), export.bytes, move |res| {
        Message::ExportedOrk(res.transpose().map(|p| {
            p.map(|p| {
                log::info!("exported OpenRocket design {} ({size} bytes, {} warning(s))", p.display(), warnings.len());
                (p, warnings)
            })
        }))
    })
}

/// File > Export RASAero II (.CDX1)…: asks where, then writes the airframe as a RASAero II file ([`bowshock_model::cdx1`]).
/// The answer arrives as [`Message::ExportedCdx1`].
pub(super) fn export_cdx1(ctx: &Ctx) -> Task<Message> {
    let rocket = ctx.doc.rocket();
    let nozzle_exit = bowshock_sim::from_model::vehicle(rocket, ctx.physics.motors(), Phase::Full)
        .map(|v| v.stages.iter().rev().map(|s| s.motor.as_ref().map_or(0.0, |m| m.curve.nozzle_exit_diameter())).collect())
        .unwrap_or_default();
    let export = match bowshock_model::cdx1::export(rocket, &bowshock_model::cdx1::Options { nozzle_exit, ..Default::default() }) {
        Ok(e) => e,
        Err(e) => return Task::done(Message::ExportedCdx1(Some(Err(e)))),
    };
    let name = format!("{}.CDX1", ctx.doc.title());
    let (size, warnings) = (export.xml.len(), export.warnings);
    dialogs::save_bytes(ctx.env.export_file.clone(), "Export RASAero II file", name, ("RASAero II", &["CDX1", "cdx1"]), export.xml, move |res| {
        Message::ExportedCdx1(res.map(|r| {
            r.map(|p| {
                log::info!(target: "bowshock::files", "exported RASAero II file {} ({size} bytes, {} warning(s))", p.display(), warnings.len());
                (p, warnings)
            })
        }))
    })
}

/// The status line after a `.CDX1` export: the file's name, how many things RASAero II could not hold and the first of them.
pub(super) fn cdx1_notice(path: &Path, warnings: &[String]) -> String {
    let name = bowshock_app_core::files_name::file_name(path);
    match warnings.first() {
        None => format!("Wrote {name}"),
        Some(first) => format!("Wrote {name}; {} not carried over (listed in its Comments): {first}", warnings.len()),
    }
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
pub(super) fn unsaved_modal<'a>(ctx: &'a Ctx, unsaved: &Option<Pending>) -> Option<iced::Element<'a, Message>> {
    use iced::widget::{row, text, Space};
    use iced::{Fill, Widget};

    use bowshock_ui::theme;
    use bowshock_ui::tokens::{SPACE_2, TEXT_BODY};
    use bowshock_ui::widgets::button::{button, Weight};

    unsaved.as_ref()?;
    let nothing = || Message::Chrome(bowshock_chrome::chrome::Message::Nothing);
    let body = text("Your changes will be lost if you don't save them.").size(TEXT_BODY).style(theme::muted);
    let discard: iced::Element<'_, Message> = button("Don't save", Weight::Destructive).on_press(Message::UnsavedDiscard).into();
    let cancel: iced::Element<'_, Message> = button("Cancel", Weight::Secondary).key("Esc").on_press(Message::UnsavedCancel).into();
    let save: iced::Element<'_, Message> = button("Save", Weight::Primary).key("↵").on_press(Message::UnsavedSave).into();
    let buttons = row![discard, Space::new().width(Fill), cancel, save].spacing(SPACE_2).align_y(iced::Center);
    Some(bowshock_ui::widgets::modal::modal(format!("Save changes to {}?", ctx.doc.title()), body.boxed(), buttons.boxed(), 420.0, nothing(), nothing()))
}

pub(super) fn error_banner(ctx: &Ctx) -> Option<iced::Element<'_, Message>> {
    use bowshock_ui::theme;
    use bowshock_ui::tokens::{SPACE_2, SPACE_3, TEXT_BODY};
    use bowshock_ui::widgets::button::{button, Weight};
    use iced::widget::{container, row, text};
    use iced::{Fill, Widget};

    let message = ctx.file_error.as_deref()?;
    let detail = text(message).size(TEXT_BODY).width(Fill).style(theme::colored(|t| t.err));
    let dismiss: iced::Element<'_, Message> = button("Dismiss", Weight::Secondary).on_press(Message::DismissFileError).into();
    Some(container(row![detail, dismiss].spacing(SPACE_3).align_y(iced::Center)).padding([SPACE_2, SPACE_3]).width(Fill).style(theme::panel).boxed())
}

#[cfg(test)]
mod menu_tests;
#[cfg(test)]
mod tests;
