//! File > *Export > 3D model…*: the dialog, its file dialog and the mesh write behind it.
//! `BOWSHOCK_EXPORT_FILE=<path>` skips the file dialog and saves there (headless `drive` runs cannot answer one).

pub mod mesh_export;
pub mod solid;

use std::path::PathBuf;

use iced::widget::{column, row, text};
use iced::{Element, Fill, Task, Widget};

use bowshock_app_core::files_name::file_name;
use bowshock_app_core::save_flow::SaveFlow;
use bowshock_app_core::{Action, Ctx};
use bowshock_ui::theme;
use bowshock_ui::tokens::{SPACE_2, SPACE_3, TEXT_BODY};
use bowshock_ui::widgets::field::{checkbox, labeled};
use bowshock_ui::widgets::modal::modal;
use bowshock_ui::widgets::segmented::segmented;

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

/// The dialog's state.
pub struct State {
    open: bool,
    format: Format,
    internals: bool,
    flow: SaveFlow,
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
        State { open: false, format: Format::Obj, internals: false, flow: SaveFlow::default(), infos: Default::default() }
    }

    /// Whether the dialog is up (it takes every message but the clock and the cursor).
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the export spinner needs frames.
    pub fn animating(&self) -> bool {
        self.flow.writing()
    }

    fn editable(&self) -> bool {
        self.open && !self.flow.busy()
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
                self.flow.error = None;
                self.infos.update(bowshock_ui::widgets::info::Message::Close);
            }
            Message::Info(m) if self.editable() => self.infos.update(m),
            Message::Format(format) if self.editable() => self.format = format,
            Message::Internals(on) if self.editable() => self.internals = on,
            Message::Save if self.editable() => {
                let ticket = self.flow.begin();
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
            Message::Path(ticket, path) => {
                let Some(path) = self.flow.picked(ticket, path) else { return Task::none() };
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
            Message::Written(ticket, result) => {
                if let Some(message) = self.flow.written(ticket, result) {
                    self.open = false;
                    ctx.notify(message);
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
        if let Some(error) = &self.flow.error {
            body = body.push(text(error.as_str()).size(TEXT_BODY).width(Fill).style(theme::colored(|t| t.err)).boxed());
        }
        let body = body.spacing(SPACE_3).boxed();
        let buttons = self.flow.footer("Save…", "The 3D model is being written", "Writing model…", None, Message::Close, Message::Save);
        Some(modal("Export 3D model", body, buttons, 440.0, Message::Nothing, Message::Nothing).boxed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{PartKind, Rocket};

    #[test]
    fn export_save_launches_one_picker_and_a_failed_write_keeps_the_format_and_internals() {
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
        let first = state.flow.ticket();
        assert_eq!(send(&mut state, &mut ctx, Message::Save), 0, "a second Save must not launch a second picker");
        send(&mut state, &mut ctx, Message::Close);
        assert!(state.is_open(), "Close must not hide an active picker");

        assert_eq!(send(&mut state, &mut ctx, Message::Path(first, Some(PathBuf::from(".")))), 1);
        assert_eq!(send(&mut state, &mut ctx, Message::Save), 0, "a write must block further saves");
        send(&mut state, &mut ctx, Message::Format(Format::Obj));
        send(&mut state, &mut ctx, Message::Internals(false));
        send(&mut state, &mut ctx, Message::Written(first, Err("destination unavailable".into())));
        assert!(state.is_open());
        assert_eq!((state.format, state.internals, state.flow.error.as_deref()), (Format::Stl, true, Some("destination unavailable")));

        assert_eq!(send(&mut state, &mut ctx, Message::Save), 1);
        let retry = state.flow.ticket();
        assert_eq!(send(&mut state, &mut ctx, Message::Path(retry, Some(PathBuf::from(".")))), 1);
        send(&mut state, &mut ctx, Message::Written(retry, Ok("Saved model.stl".into())));
        assert!(!state.is_open());
    }
}
