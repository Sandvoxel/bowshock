//! The CSV and RASAero II exports.

use super::{Message, State};
use bowshock_app_core::{Action, Ctx};
use bowshock_sim::from_model::Phase;
use iced::Task;

impl State {
    pub(super) fn export(&self, ctx: &Ctx) -> Task<Action<Message>> {
        if self.csv_blocker().is_some() {
            return Task::none();
        }
        let (Some(out), Some(table)) = (self.output(), self.table.as_ref()) else { return Task::none() };
        let csv = table.csv();
        let name = format!("{}-{}.csv", ctx.doc.title(), out.analysis.name().to_lowercase().replace(' ', "-"));
        bowshock_app_core::dialogs::save_file(ctx.env.export_file.clone(), "Export analysis", name, ("CSV", &["csv"]), move |path| {
            let res = match path {
                Some(p) => std::fs::write(&p, &csv).map(|()| Some(p)).map_err(|e| e.to_string()),
                None => Ok(None),
            };
            Action::Own(Message::Exported(res))
        })
    }

    /// Export > *RASAero .CDX1*: the airframe as a RASAero II file ([`bowshock_model::cdx1`]). The nozzle exit diameters are the motors' (the
    /// estimate the drag uses), top stage first. What RASAero II cannot hold is in the notice and in the file's Comments.
    pub(super) fn export_cdx1(&self, ctx: &Ctx) -> Task<Action<Message>> {
        let rocket = ctx.doc.rocket();
        let nozzle_exit = bowshock_sim::from_model::vehicle(rocket, ctx.physics.motors(), Phase::Full)
            .map(|v| v.stages.iter().rev().map(|s| s.motor.as_ref().map_or(0.0, |m| m.curve.nozzle_exit_diameter())).collect())
            .unwrap_or_default();
        let export = match bowshock_model::cdx1::export(rocket, &bowshock_model::cdx1::Options { nozzle_exit, ..Default::default() }) {
            Ok(e) => e,
            Err(e) => {
                return Task::done(Action::Own(Message::ExportedCdx1(Err(e))));
            }
        };
        let name = format!("{}.CDX1", ctx.doc.title());
        bowshock_app_core::dialogs::save_file(ctx.env.export_file.clone(), "Export RASAero II file", name, ("RASAero II", &["CDX1", "cdx1"]), move |path| {
            let res = match path {
                Some(p) => std::fs::write(&p, &export.xml).map(|()| Some((p, export.warnings))).map_err(|e| e.to_string()),
                None => Ok(None),
            };
            Action::Own(Message::ExportedCdx1(res))
        })
    }
}

/// The status line after a `.CDX1` export: the file's name, how many things RASAero II could not hold and the first of them (all are in the file's Comments).
pub(super) fn cdx1_notice(path: &std::path::Path, warnings: &[String]) -> String {
    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    match warnings.first() {
        None => format!("Wrote {name}"),
        Some(first) => format!("Wrote {name}; {} not carried over (listed in its Comments): {first}", warnings.len()),
    }
}
