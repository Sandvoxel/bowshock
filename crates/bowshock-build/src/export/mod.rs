//! File > *Export > 3D model…*: the dialog, its file dialog and the mesh write behind it.
//! `BOWSHOCK_EXPORT_FILE=<path>` skips the file dialog and saves there (headless `drive` runs cannot answer one).

pub mod mesh_export;
pub mod solid;
pub(crate) mod zip;

use std::path::PathBuf;

use iced::widget::{column, row, Space};
use iced::{Element, Fill, Task, Widget};

use bowshock_app_core::files_name::file_name;
use bowshock_app_core::{Action, Ctx};
use bowshock_ui::tokens::{SPACE_2, SPACE_3};
use bowshock_ui::widgets::button::{button, Weight};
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
    /// The file dialog answered.
    Path(Option<PathBuf>),
    /// The file was written, or why not: the text for the status strip.
    Written(Result<String, String>),
}

/// The dialog's state.
pub struct State {
    open: bool,
    format: Format,
    internals: bool,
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
        State { open: false, format: Format::Obj, internals: false, infos: Default::default() }
    }

    /// Whether the dialog is up (it takes every message but the clock and the cursor).
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Handles a message.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            Message::Open => {
                if ctx.doc.rocket().parts().is_empty() {
                    ctx.notify("Nothing to export: the rocket has no parts");
                } else {
                    self.open = true;
                }
            }
            Message::Close => {
                self.open = false;
                self.infos.update(bowshock_ui::widgets::info::Message::Close);
            }
            Message::Info(m) => self.infos.update(m),
            Message::Nothing => {}
            Message::Format(format) => self.format = format,
            Message::Internals(on) => self.internals = on,
            Message::Save if self.open => {
                let base = ctx.doc.title();
                let (name, filter) = match self.format {
                    Format::Obj => (format!("{base}.obj"), ("OBJ", &["obj"][..])),
                    Format::Stl => (format!("{base}.stl"), ("STL", &["stl"][..])),
                };
                return bowshock_app_core::dialogs::save_file(ctx.env.export_file.clone(), "Export 3D model", name, filter, |path| {
                    Action::Own(Message::Path(path))
                });
            }
            Message::Save | Message::Path(None) => {}
            Message::Path(Some(path)) => {
                self.open = false;
                let (rocket, format, internals) = (ctx.doc.rocket().clone(), self.format, self.internals);
                return bowshock_app_core::worker::perform(
                    move || {
                        let bytes = match format {
                            Format::Obj => mesh_export::obj(&rocket, internals).into_bytes(),
                            Format::Stl => mesh_export::stl(&rocket, internals),
                        };
                        std::fs::write(&path, bytes)
                            .map(|()| format!("Saved {}", file_name(&path)))
                            .map_err(|e| format!("Could not save {}: {e}", path.display()))
                    },
                    |result| Action::Own(Message::Written(result.unwrap_or_else(|| Err("The export stopped".to_string())))),
                );
            }
            Message::Written(result) => match result {
                Ok(message) => {
                    ctx.file_error = None;
                    ctx.notify(message);
                }
                Err(error) => ctx.file_error = Some(error),
            },
        }
        Task::none()
    }

    /// The dialog over a dimmed backdrop, `None` while closed.
    pub fn view(&self) -> Option<Element<'_, Message>> {
        if !self.open {
            return None;
        }
        let format = segmented(&[(Format::Obj, "OBJ"), (Format::Stl, "STL")], self.format, Message::Format);
        let body = column![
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
        ]
        .spacing(SPACE_3)
        .boxed();
        let cancel: Element<'_, Message> = button("Cancel", Weight::Secondary).key("Esc").on_press(Message::Close).into();
        let save: Element<'_, Message> = button("Save…", Weight::Primary).key("↵").on_press(Message::Save).into();
        let buttons = row![Space::new().width(Fill), cancel, save].spacing(SPACE_2).align_y(iced::Center).boxed();
        Some(modal("Export 3D model", body, buttons, 440.0, Message::Nothing, Message::Nothing).boxed())
    }
}
