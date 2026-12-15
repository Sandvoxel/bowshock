//! The save flow of an export dialog: pick a file, write it on a worker, report. One attempt at a time; a ticket tells a
//! stale answer from the current one.

use std::path::PathBuf;

use iced::widget::{row, text, Space};
use iced::{Element, Fill, Widget};

use bowshock_ui::tokens::{SPACE_2, TEXT_BODY};
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::spinner::spinner;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    Picking(u64),
    Writing(u64),
}

/// Where a dialog's save attempt stands.
#[derive(Default)]
pub struct SaveFlow {
    pending: Option<Pending>,
    ticket: u64,
    /// Why the last write failed, shown until the next attempt.
    pub error: Option<String>,
}

impl SaveFlow {
    /// Whether the file dialog or the write is running.
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// Whether the write is running (the spinner needs frames).
    pub fn writing(&self) -> bool {
        matches!(self.pending, Some(Pending::Writing(_)))
    }

    /// The ticket of the latest attempt.
    pub fn ticket(&self) -> u64 {
        self.ticket
    }

    /// Starts an attempt (the file dialog is about to open) and returns its ticket.
    pub fn begin(&mut self) -> u64 {
        self.ticket = self.ticket.wrapping_add(1);
        self.pending = Some(Pending::Picking(self.ticket));
        self.ticket
    }

    /// The file dialog of `ticket` answered: the path to write, or `None` for a stale answer or a cancelled dialog. A path starts the write.
    pub fn picked(&mut self, ticket: u64, path: Option<PathBuf>) -> Option<PathBuf> {
        if self.pending != Some(Pending::Picking(ticket)) {
            return None;
        }
        self.pending = path.is_some().then_some(Pending::Writing(ticket));
        if path.is_some() {
            self.error = None;
        }
        path
    }

    /// The write of `ticket` finished: the message to report on success (the dialog closes); a failure stays in [`SaveFlow::error`]. A stale answer is ignored.
    pub fn written(&mut self, ticket: u64, result: Result<String, String>) -> Option<String> {
        if self.pending != Some(Pending::Writing(ticket)) {
            return None;
        }
        self.pending = None;
        result.map_err(|e| self.error = Some(e)).ok()
    }

    /// The footer: a status on the left, then Cancel and Save. `writing` names the busy write (also the status), `save_blocked` why Save is off when idle.
    pub fn footer<'a, M: Clone + 'a>(
        &self,
        save: &'a str,
        writing: &'static str,
        status: &'static str,
        save_blocked: Option<&'static str>,
        close: M,
        press: M,
    ) -> Element<'a, M> {
        let reason = match self.pending {
            Some(Pending::Picking(_)) => Some("The save location is being chosen"),
            Some(Pending::Writing(_)) => Some(writing),
            None => save_blocked,
        };
        let save = button(if self.error.is_some() { "Retry…" } else { save }, Weight::Primary);
        let save: Element<'a, M> = if let Some(r) = reason { save.disabled(r).into() } else { save.key("↵").on_press(press).into() };
        let cancel = button("Cancel", Weight::Secondary);
        let cancel: Element<'a, M> = if self.busy() { cancel.disabled(reason.unwrap_or_default()).into() } else { cancel.key("Esc").on_press(close).into() };
        let status = match self.pending {
            Some(Pending::Picking(_)) => text("Choosing location…").size(TEXT_BODY).boxed(),
            Some(Pending::Writing(_)) => row![spinner(14.0), text(status).size(TEXT_BODY)].spacing(SPACE_2).align_y(iced::Center).boxed(),
            None => Space::new().boxed(),
        };
        row![status, Space::new().width(Fill), cancel, save].spacing(SPACE_2).align_y(iced::Center).boxed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_attempt_at_a_time_and_stale_answers_change_nothing() {
        let mut flow = SaveFlow::default();
        let path = PathBuf::from("a");
        let first = flow.begin();
        assert!(flow.busy() && !flow.writing());
        assert_eq!(flow.picked(first + 1, Some(path.clone())), None, "a stale path starts no write");
        assert_eq!(flow.picked(first, Some(path.clone())), Some(path.clone()));
        assert!(flow.writing());
        assert_eq!(flow.picked(first, Some(path.clone())), None, "a duplicate path starts no second write");
        assert_eq!(flow.written(first, Err("destination unavailable".into())), None);
        assert_eq!((flow.busy(), flow.error.as_deref()), (false, Some("destination unavailable")));

        let retry = flow.begin();
        assert_eq!(flow.picked(retry, None), None, "a cancelled dialog ends the attempt");
        assert_eq!((flow.busy(), flow.error.as_deref()), (false, Some("destination unavailable")), "cancelling leaves the error visible");
        let retry = flow.begin();
        assert!(flow.picked(retry, Some(path)).is_some() && flow.error.is_none());
        assert_eq!(flow.written(first, Ok("stale".into())), None, "a stale outcome does not finish the retry");
        assert!(flow.writing());
        assert_eq!(flow.written(retry, Ok("Saved".into())).as_deref(), Some("Saved"));
        assert!(!flow.busy());
    }
}
