//! File-lifecycle message routing: New, Open, Save, Import, Export, Print, Recent, Example, and Unsaved prompts.

use iced::Task;

use super::lift;
use crate::app::{files, import, App, Ctx, Message, Pending};
use bowshock_build::build::BuildCtx;

impl App {
    #[allow(clippy::result_large_err)]
    pub(super) fn route_files(&mut self, message: Message) -> Result<Task<Message>, Message> {
        let ctx = &mut self.ctx;
        let carry = &mut self.drag;
        match message {
            Message::New => {
                if files::guard(ctx, &mut self.unsaved, Pending::New) {
                    let prev_ticket = ctx.load_ticket;
                    files::new(&mut BuildCtx::new(ctx, carry));
                    self.fetch_wanted = false;
                    log_doc_loaded(ctx, prev_ticket, "new");
                }
            }
            Message::Open => {
                if files::guard(ctx, &mut self.unsaved, Pending::Open) {
                    return Ok(files::pick_open());
                }
            }
            Message::OpenPath(path) => {
                if let Some(path) = path {
                    let prev_ticket = ctx.load_ticket;
                    self.fetch_wanted |= files::open(&mut BuildCtx::new(ctx, carry), &path);
                    log_doc_loaded(ctx, prev_ticket, "open");
                }
            }
            Message::Save => return Ok(files::save(ctx, &mut self.recovery)),
            Message::SaveAs if ctx.assembly_doc.is_some() => files::save_assembly_as(ctx),
            Message::SaveAs => return Ok(files::pick_save(ctx)),
            Message::SavePath(path) => {
                let prev_ticket = ctx.load_ticket;
                let task = files::saved_as(&mut BuildCtx::new(ctx, carry), &mut self.saving_for, &mut self.recovery, &mut self.fetch_wanted, path);
                log_doc_loaded(ctx, prev_ticket, "load");
                return Ok(task);
            }
            Message::DismissFileError => ctx.file_error = None,
            Message::Example => {
                if files::guard(ctx, &mut self.unsaved, Pending::Example) {
                    let prev_ticket = ctx.load_ticket;
                    self.fetch_wanted |= files::example(&mut BuildCtx::new(ctx, carry));
                    log_doc_loaded(ctx, prev_ticket, "example");
                }
            }
            Message::OpenExample(id) => {
                if files::guard(ctx, &mut self.unsaved, Pending::OpenExample(id)) {
                    let prev_ticket = ctx.load_ticket;
                    self.fetch_wanted |= files::open_example(&mut BuildCtx::new(ctx, carry), id);
                    log_doc_loaded(ctx, prev_ticket, "example");
                }
            }
            Message::Import(m) => return Ok(import::update(ctx, &mut self.import, m)),
            Message::ImportOrk => {
                if files::guard(ctx, &mut self.unsaved, Pending::Import) {
                    return Ok(files::pick_import());
                }
            }
            Message::Export(m) => return Ok(self.export.update(m, ctx).map(lift(Message::Export))),
            Message::ExportOrk => return Ok(files::export_ork(ctx)),
            Message::ExportedOrk(result) => match result {
                Ok(Some((path, warnings))) => {
                    ctx.file_error = None;
                    ctx.notify(bowshock_app_core::ork_export::notice(&path, &warnings));
                }
                Ok(None) => {}
                Err(e) => {
                    log::error!(target: "bowshock::files", "export_ork failed: {e}");
                    ctx.file_error = Some(format!("Export failed: {e}"));
                }
            },
            Message::ExportCdx1 => return Ok(files::export_cdx1(ctx)),
            Message::ExportedCdx1(result) => match result {
                Some(Ok((path, warnings))) => {
                    ctx.file_error = None;
                    ctx.notify(files::cdx1_notice(&path, &warnings));
                }
                None => {}
                Some(Err(e)) => {
                    log::error!(target: "bowshock::files", "export_cdx1 failed: {e}");
                    ctx.file_error = Some(format!("Export failed: {e}"));
                }
            },
            Message::Print(m) => return Ok(self.print.update(m, ctx).map(lift(Message::Print))),
            Message::OpenRecent(path) | Message::OpenDropped(path) => {
                if files::guard(ctx, &mut self.unsaved, Pending::Recent(path.clone())) {
                    let prev_ticket = ctx.load_ticket;
                    self.fetch_wanted |= files::open(&mut BuildCtx::new(ctx, carry), &path);
                    log_doc_loaded(ctx, prev_ticket, "open");
                }
            }
            Message::UnsavedSave => {
                if let Some(what) = self.unsaved.take() {
                    let prev_ticket = ctx.load_ticket;
                    let task = files::save_then(&mut BuildCtx::new(ctx, carry), &mut self.saving_for, &mut self.recovery, &mut self.fetch_wanted, what);
                    log_doc_loaded(ctx, prev_ticket, "load");
                    return Ok(task);
                }
            }
            Message::UnsavedDiscard => {
                if let Some(what) = self.unsaved.take() {
                    let prev_ticket = ctx.load_ticket;
                    let task = files::proceed(&mut BuildCtx::new(ctx, carry), &mut self.recovery, &mut self.fetch_wanted, what);
                    log_doc_loaded(ctx, prev_ticket, "load");
                    return Ok(task);
                }
            }
            Message::UnsavedCancel => self.unsaved = None,
            other => return Err(other),
        }
        Ok(Task::none())
    }
}

/// Logs a document reset/load when `load_ticket` advanced.
fn log_doc_loaded(ctx: &Ctx, prev_ticket: u64, kind: &str) {
    if ctx.load_ticket != prev_ticket {
        let rocket = ctx.doc.rocket();
        let parts = rocket.parts().len() + rocket.radials().len() + rocket.internals().len();
        let config = rocket.active_configuration().display_name();
        log::info!(target: "bowshock::app", "doc={kind} title=\"{}\" parts={parts} config=\"{config}\"", ctx.doc.title());
    }
}
