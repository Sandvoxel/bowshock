//! CSV export of the current analysis table.

use super::{Message, State};
use bowshock_app_core::{Action, Ctx};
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
}
