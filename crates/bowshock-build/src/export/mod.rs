//! File > *Export > 3D model…*: the dialog, its file dialog and the mesh write behind it.
//! `BOWSHOCK_EXPORT_FILE=<path>` skips the file dialog and saves there (headless `drive` runs cannot answer one).

pub mod mesh_export;
pub mod solid;
pub(crate) mod zip;

use std::path::PathBuf;

use iced::widget::{column, row, text, Space};
use iced::{Element, Fill, Task, Widget};

use bowshock_app_core::files_name::file_name;
use bowshock_app_core::{Action, Ctx};
use bowshock_ui::theme;
use bowshock_ui::tokens::{SPACE_2, SPACE_3, TEXT_BODY};
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::field::{checkbox, labeled};
use bowshock_ui::widgets::modal::modal;
use bowshock_ui::widgets::segmented::segmented;
use bowshock_ui::widgets::spinner::spinner;

/// The 3D file format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Wavefront OBJ (text, grouped by system).
    Obj,
    /// Binary STL.
    Stl,
}

/// The dialog's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// Open the dialog.
    Open,
    /// Close it (Esc).
    Close,
    /// A click inside the card: swallowed so the scrim does not take it.
    Nothing,
    /// An info mark was pressed.
    Info(bowshock_ui::widgets::info::Message),
    /// The 3D format.
    Format(Format),
    /// Include the internal parts in the 3D model.
    Internals(bool),
    /// *Save…*: ask for a file.
    Save,
    /// The file dialog answered for this save attempt.
    Path(u64, Option<PathBuf>),
    /// The worker finished for this save attempt.
    Written(u64, Result<String, String>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    Picking(u64),
    Writing(u64),
}

/// The dialog's state.
pub struct State {
    open: bool,
    format: Format,
    internals: bool,
    pending: Option<Pending>,
    ticket: u64,
    error: Option<String>,
    infos: bowshock_ui::widgets::info::Infos,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

impl State {
    /// Closed, OBJ, without internals.
    pub fn new() -> State {
        State { open: false, format: Format::Obj, internals: false, pending: None, ticket: 0, error: None, infos: Default::default() }
    }

    /// Whether the dialog is up (it takes every message but the clock and the cursor).
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the export spinner needs frames.
    pub fn animating(&self) -> bool {
        matches!(self.pending, Some(Pending::Writing(_)))
    }

    fn editable(&self) -> bool {
        self.open && self.pending.is_none()
    }

    /// Handles a message.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            Message::Open if !self.open => {
                if ctx.doc.rocket().parts().is_empty() {
                    ctx.notify("Nothing to export: the rocket has no parts");
                } else {
                    self.open = true;
                }
            }
            Message::Close if self.editable() => {
                self.open = false;
                self.error = None;
                self.infos.update(bowshock_ui::widgets::info::Message::Close);
            }
            Message::Info(m) if self.editable() => self.infos.update(m),
            Message::Format(format) if self.editable() => self.format = format,
            Message::Internals(on) if self.editable() => self.internals = on,
            Message::Save if self.editable() => {
                self.ticket = self.ticket.wrapping_add(1);
                let ticket = self.ticket;
                self.pending = Some(Pending::Picking(ticket));
                self.infos.update(bowshock_ui::widgets::info::Message::Close);
                let base = ctx.doc.title();
                let (name, filter) = match self.format {
                    Format::Obj => (format!("{base}.obj"), ("OBJ", &["obj"][..])),
                    Format::Stl => (format!("{base}.stl"), ("STL", &["stl"][..])),
                };
                return bowshock_app_core::dialogs::save_file(ctx.env.export_file.clone(), "Export 3D model", name, filter, move |path| {
                    Action::Own(Message::Path(ticket, path))
                });
            }
            Message::Path(ticket, path) if self.pending == Some(Pending::Picking(ticket)) => {
                let Some(path) = path else {
                    self.pending = None;
                    return Task::none();
                };
                self.pending = Some(Pending::Writing(ticket));
                self.error = None;
                let (rocket, format, internals) = (ctx.doc.rocket().clone(), self.format, self.internals);
                return bowshock_app_core::worker::perform(
                    move || {
                        let bytes = match format {
                            Format::Obj => mesh_export::obj(&rocket, internals).into_bytes(),
                            Format::Stl => mesh_export::stl(&rocket, internals),
                        };
                        std::fs::write(&path, bytes).map(|()| format!("Saved {}", file_name(&path))).map_err(|e| format!("Could not save the 3D model: {e}"))
                    },
                    move |result| Action::Own(Message::Written(ticket, result.unwrap_or_else(|| Err("The export stopped".to_string())))),
                );
            }
            Message::Written(ticket, result) if self.pending == Some(Pending::Writing(ticket)) => {
                self.pending = None;
                match result {
                    Ok(message) => {
                        self.open = false;
                        ctx.notify(message);
                    }
                    Err(error) => self.error = Some(error),
                }
            }
            _ => {}
        }
        Task::none()
    }

    /// The dialog over a dimmed backdrop, `None` while closed.
    pub fn view(&self) -> Option<Element<'_, Message>> {
        if !self.open {
            return None;
        }
        let format = segmented(&[(Format::Obj, "OBJ"), (Format::Stl, "STL")], self.format, Message::Format);
        let mut body = column![
            labeled(
                "Format",
                row![
                    format,
                    self.infos.view(
                        "model_note",
                        "Millimetres, nose along +Z. The airframe is the shell with its wall; fins, lugs and buttons are separate solids.",
                        Message::Info
                    )
                ]
                .spacing(SPACE_2)
                .align_y(iced::Center)
                .boxed()
            ),
            checkbox("Include internal parts", self.internals, Message::Internals),
        ];
        if let Some(error) = &self.error {
            body = body.push(text(error.as_str()).size(TEXT_BODY).width(Fill).style(theme::colored(|t| t.err)).boxed());
        }
        let body = body.spacing(SPACE_3).boxed();
        let cancel = button("Cancel", Weight::Secondary);
        let save = button(if self.error.is_some() { "Retry…" } else { "Save…" }, Weight::Primary);
        let busy_reason = match self.pending {
            Some(Pending::Picking(_)) => Some("The save location is being chosen"),
            Some(Pending::Writing(_)) => Some("The 3D model is being written"),
            None => None,
        };
        let (cancel, save): (Element<'_, Message>, Element<'_, Message>) = if let Some(reason) = busy_reason {
            (cancel.disabled(reason).into(), save.disabled(reason).into())
        } else {
            (cancel.key("Esc").on_press(Message::Close).into(), save.key("↵").on_press(Message::Save).into())
        };
        let status = match self.pending {
            Some(Pending::Picking(_)) => text("Choosing location…").size(TEXT_BODY).boxed(),
            Some(Pending::Writing(_)) => row![spinner(14.0), text("Writing model…").size(TEXT_BODY)].spacing(SPACE_2).align_y(iced::Center).boxed(),
            None => Space::new().boxed(),
        };
        let buttons = row![status, Space::new().width(Fill), cancel, save].spacing(SPACE_2).align_y(iced::Center).boxed();
        Some(modal("Export 3D model", body, buttons, 440.0, Message::Nothing, Message::Nothing).boxed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{PartKind, Rocket};

    #[test]
    fn export_save_is_single_flight_and_retry_keeps_the_format_and_internals() {
        let mut ctx = Ctx::new();
        let mut rocket = Rocket::default();
        rocket.insert(0, PartKind::BodyTube { length: 0.6, diameter: 0.076 }).unwrap();
        ctx.doc.replace(rocket, None);
        let mut state = State::new();
        let send = |state: &mut State, ctx: &mut Ctx, message| state.update(message, ctx).units();

        assert_eq!(send(&mut state, &mut ctx, Message::Save), 0);
        send(&mut state, &mut ctx, Message::Open);
        send(&mut state, &mut ctx, Message::Format(Format::Stl));
        send(&mut state, &mut ctx, Message::Internals(true));
        assert_eq!(send(&mut state, &mut ctx, Message::Save), 1);
        let first = state.ticket;
        assert_eq!(send(&mut state, &mut ctx, Message::Save), 0, "a second Save must not launch a second picker");
        send(&mut state, &mut ctx, Message::Close);
        assert!(state.is_open(), "Close must not hide an active picker");

        let path = PathBuf::from(".");
        assert_eq!(send(&mut state, &mut ctx, Message::Path(first, Some(path.clone()))), 1);
        assert_eq!(send(&mut state, &mut ctx, Message::Path(first, Some(path.clone()))), 0, "a duplicate path must not launch a second write");
        assert_eq!(send(&mut state, &mut ctx, Message::Save), 0, "a write must block further saves");
        send(&mut state, &mut ctx, Message::Close);
        assert!(state.is_open(), "Close must not hide an active write");
        send(&mut state, &mut ctx, Message::Format(Format::Obj));
        send(&mut state, &mut ctx, Message::Internals(false));
        send(&mut state, &mut ctx, Message::Written(first, Err("destination unavailable".into())));
        assert!(state.is_open());
        assert_eq!((state.format, state.internals, state.error.as_deref()), (Format::Stl, true, Some("destination unavailable")));

        assert_eq!(send(&mut state, &mut ctx, Message::Save), 1);
        let cancelled = state.ticket;
        assert_eq!(send(&mut state, &mut ctx, Message::Path(first, Some(path.clone()))), 0, "a stale path must not claim a new picker");
        send(&mut state, &mut ctx, Message::Path(cancelled, None));
        assert_eq!(state.error.as_deref(), Some("destination unavailable"), "cancelling the retry picker must leave the error visible");
        assert_eq!(send(&mut state, &mut ctx, Message::Save), 1);
        let retry = state.ticket;
        assert_eq!(send(&mut state, &mut ctx, Message::Path(retry, Some(path))), 1);
        send(&mut state, &mut ctx, Message::Written(first, Ok("stale success".into())));
        assert!(state.is_open() && state.animating(), "a stale outcome must not close the retry");
        send(&mut state, &mut ctx, Message::Written(retry, Ok("Saved model.stl".into())));
        assert!(!state.is_open());
    }
}
