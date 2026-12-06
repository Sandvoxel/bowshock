//! File > Import assemblies…: copies assemblies out of another `.bowshock` (or a single `.bowasm`) into this rocket or into the library.
//!
//! The file is read, its assemblies are listed in a small modal (name, kind and parts, a checkbox each) and `Add to this rocket` /
//! `Add to my library` carry out the ticked ones. An assembly this computer already has is told by identity: `already here` (the same
//! version), `newer here` (the copy here is the newer one) or `older here` (the file's is newer, so adding it updates the copy here).
//! Adding an older version over a newer one is refused, in the status strip, and nothing of it is written.

use std::path::{Path, PathBuf};

use bowshock_model::{AssemblyDef, Rocket};
use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{Element, Fill, Task, Widget};

use super::{dialogs, library, Ctx, Message as AppMessage};
use crate::build::parts_bin::shelf::detail;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::field::checkbox;

/// The window's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// File > Import assemblies…: ask for the file (`BOWSHOCK_IMPORT_FILE` answers for a headless run).
    Pick,
    /// The file dialog finished.
    Picked(Option<PathBuf>),
    /// A checkbox: row `n` on or off.
    Toggle(usize, bool),
    /// `Add to this rocket`.
    AddToRocket,
    /// `Add to my library`.
    AddToLibrary,
    /// Close the window.
    Close,
}

/// How the file's copy of an assembly compares with the one this computer has (the newer of this rocket's and the library's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Here {
    /// The same version.
    Already,
    /// The copy here is newer: adding the file's over it is refused.
    Newer,
    /// The copy here is older: adding the file's updates it.
    Older,
}

impl Here {
    /// The words of the row's tag.
    pub fn label(self) -> &'static str {
        match self {
            Here::Already => "already here",
            Here::Newer => "newer here",
            Here::Older => "older here",
        }
    }
}

/// One assembly of the file and whether it is ticked.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The file's definition.
    pub def: AssemblyDef,
    /// Ticked: the buttons carry it out.
    pub checked: bool,
}

/// The open window: the file's name and its assemblies.
#[derive(Debug, Clone, PartialEq)]
pub struct Dialog {
    /// The file's name.
    pub file: String,
    /// What it holds.
    pub rows: Vec<Row>,
}

/// How `def` compares with the copy this computer has: `None` when it has none.
pub fn here(ctx: &Ctx, def: &AssemblyDef) -> Option<Here> {
    let rocket = ctx.doc.rocket().assembly(&def.identity).map(|d| d.version);
    let library = ctx.library.def(&def.identity).map(|d| d.version);
    let have = rocket.into_iter().chain(library).max()?;
    Some(match have.cmp(&def.version) {
        std::cmp::Ordering::Equal => Here::Already,
        std::cmp::Ordering::Greater => Here::Newer,
        std::cmp::Ordering::Less => Here::Older,
    })
}

/// The assemblies in the file at `path`: those of a rocket, or the one of an assembly file.
fn read(path: &Path) -> Result<Vec<AssemblyDef>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if path.extension().is_some_and(|x| x.eq_ignore_ascii_case(library::EXTENSION)) {
        return AssemblyDef::from_bytes(&bytes).map(|d| vec![d]).map_err(|e| e.to_string());
    }
    Rocket::from_bytes(&bytes).map(|r| r.assemblies().to_vec()).map_err(|e| e.to_string())
}

/// Reads `path` and opens the window on what it holds; a file with no assemblies, or none that can be read, is said in the status strip.
pub(super) fn open(ctx: &mut Ctx, path: &Path) {
    let file = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    match read(path) {
        Ok(defs) if defs.is_empty() => ctx.notify(format!("{file} holds no assemblies")),
        Ok(defs) => {
            ctx.library.refresh();
            // What is new, or newer than the copy here, is ticked to begin with; what is already here is not.
            let rows = defs.into_iter().map(|def| Row { checked: matches!(here(ctx, &def), None | Some(Here::Older)), def }).collect();
            ctx.import = Some(Dialog { file, rows });
        }
        Err(e) => ctx.notify(format!("Could not read {}: {e}", path.display())),
    }
}

/// Handles one of the window's messages.
pub(super) fn update(ctx: &mut Ctx, message: Message) -> Task<AppMessage> {
    match message {
        Message::Pick => match ctx.env.import_file.clone() {
            Some(path) => return Task::done(AppMessage::Import(Message::Picked(Some(path)))),
            None => {
                return dialogs::pick_file("Import assemblies", &[("Rocket or assembly", &[super::document::EXTENSION, library::EXTENSION])], |path| {
                    AppMessage::Import(Message::Picked(path))
                })
            }
        },
        Message::Picked(Some(path)) => open(ctx, &path),
        Message::Picked(None) => {}
        Message::Toggle(n, on) => {
            if let Some(row) = ctx.import.as_mut().and_then(|d| d.rows.get_mut(n)) {
                row.checked = on;
            }
        }
        Message::AddToRocket => add_to_rocket(ctx),
        Message::AddToLibrary => add_to_library(ctx),
        Message::Close => ctx.import = None,
    }
    Task::none()
}

/// What carrying out the ticked rows did.
#[derive(Debug, Default, PartialEq)]
struct Outcome {
    added: usize,
    updated: usize,
    /// Names of the ones that were already here at that version.
    same: Vec<String>,
    /// Names of the ones refused because the copy here is newer.
    newer: Vec<String>,
    /// Names and reasons of the ones the model or the disk refused.
    failed: Vec<(String, String)>,
}

impl Outcome {
    fn changed(&self) -> bool {
        self.added + self.updated > 0
    }

    /// `Added 2 to this rocket · updated 1 · Booster: a newer version is already here, not replaced`.
    fn summary(&self, to: &str) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.added > 0 {
            parts.push(format!("Added {} to {to}", self.added));
        }
        if self.updated > 0 {
            parts.push(if self.added > 0 { format!("updated {}", self.updated) } else { format!("Updated {} in {to}", self.updated) });
        }
        if !self.same.is_empty() {
            parts.push(format!("{} already here", self.same.join(", ")));
        }
        for name in &self.newer {
            parts.push(format!("{name}: a newer version is already here, not replaced"));
        }
        for (name, why) in &self.failed {
            parts.push(format!("{name}: {why}"));
        }
        if parts.is_empty() {
            "Nothing was added".to_string()
        } else {
            parts.join(" · ")
        }
    }
}

/// The ticked rows' definitions.
fn chosen(ctx: &Ctx) -> Vec<AssemblyDef> {
    ctx.import.as_ref().map(|d| d.rows.iter().filter(|r| r.checked).map(|r| r.def.clone()).collect()).unwrap_or_default()
}

/// `Add to this rocket`: each ticked assembly the rocket lacks is added to its shelf; one it has at an older version is updated (the
/// rocket's own Update, instances re-made); one it has at the same or a newer version is left alone and said so. One undo step.
pub(super) fn add_to_rocket(ctx: &mut Ctx) {
    if ctx.assembly_doc.is_some() {
        ctx.notify("An assembly cannot hold another assembly");
        return;
    }
    let defs = chosen(ctx);
    if defs.is_empty() {
        ctx.notify("Tick the assemblies to add");
        return;
    }
    let outcome = ctx.doc.edit("Import assemblies", |rocket| {
        let mut out = Outcome::default();
        for def in defs {
            let name = def.name.clone();
            match rocket.assembly(&def.identity).map(|d| d.version) {
                None => match rocket.add_assembly(def) {
                    Ok(()) => out.added += 1,
                    Err(e) => out.failed.push((name, e.to_string())),
                },
                Some(have) if have == def.version => out.same.push(name),
                Some(have) if have > def.version => out.newer.push(name),
                Some(_) => match rocket.update_assembly(def) {
                    Ok(_) => out.updated += 1,
                    Err(e) => out.failed.push((name, e.to_string())),
                },
            }
        }
        out
    });
    finish(ctx, &outcome, "this rocket");
}

/// `Add to my library`: each ticked assembly the library lacks, or has at an older version, is written to it; one it has at the same or
/// a newer version is left alone and said so.
pub(super) fn add_to_library(ctx: &mut Ctx) {
    if !ctx.library.available() {
        ctx.notify("There is no library folder on this computer");
        return;
    }
    let defs = chosen(ctx);
    if defs.is_empty() {
        ctx.notify("Tick the assemblies to add");
        return;
    }
    ctx.library.refresh();
    let mut out = Outcome::default();
    for def in defs {
        let name = def.name.clone();
        match ctx.library.def(&def.identity).map(|d| d.version) {
            Some(have) if have == def.version => out.same.push(name),
            Some(have) if have > def.version => out.newer.push(name),
            have => match ctx.library.save(&def) {
                Ok(_) if have.is_none() => out.added += 1,
                Ok(_) => out.updated += 1,
                Err(e) => out.failed.push((name, e)),
            },
        }
    }
    finish(ctx, &out, "your library");
}

/// Says what happened and closes the window if anything was added; a window whose rows were all refused stays, for another try.
fn finish(ctx: &mut Ctx, outcome: &Outcome, to: &str) {
    ctx.notify(outcome.summary(to));
    if outcome.changed() {
        ctx.import = None;
    }
}

/// The window over a dimmed backdrop, while it is open.
pub(super) fn view(ctx: &Ctx) -> Option<Element<'_, AppMessage>> {
    let dialog = ctx.import.as_ref()?;
    let nothing = || AppMessage::Chrome(crate::chrome::Message::Nothing);
    let mut list = column![].spacing(SPACE_1);
    for (n, row_) in dialog.rows.iter().enumerate() {
        let name = checkbox(row_.def.name.as_str(), row_.checked, move |on| Message::Toggle(n, on)).map(AppMessage::Import);
        let line = text(detail(row_.def.kind(), row_.def.fragment.ids().len())).font(MONO).size(TEXT_LABEL).style(theme::muted);
        let mut cells: Vec<Element<'_, AppMessage>> = vec![container(name).width(Fill).clip(true).boxed(), line.boxed()];
        if let Some(state) = here(ctx, &row_.def) {
            cells.push(tag(state.label()));
        }
        list = list.push(container(row(cells).spacing(SPACE_2).align_y(iced::Center)).padding([SPACE_1 + 1.0, 0.0]).width(Fill));
    }
    // The list is as tall as its rows (about 36 px each), up to six of them, then it scrolls; a gutter keeps the scrollbar off the tags.
    let list_h = (dialog.rows.len() as f32 * 36.0).min(216.0);
    let list = container(list).padding(iced::Padding { right: SPACE_2 + 4.0, ..iced::Padding::ZERO });
    let body = column![text(format!("In {}", dialog.file)).size(TEXT_BODY).style(theme::muted), scrollable(list).height(list_h).style(theme::scroll),]
        .spacing(SPACE_2 + 2.0);
    let any = dialog.rows.iter().any(|r| r.checked);
    let close: Element<'_, AppMessage> = button("Cancel", Weight::Ghost).key("Esc").on_press(AppMessage::Import(Message::Close)).into();
    let library_button: Element<'_, AppMessage> = if !any {
        button("Add to my library", Weight::Secondary).disabled("Tick an assembly first").into()
    } else if !ctx.library.available() {
        button("Add to my library", Weight::Secondary).disabled("There is no library folder on this computer").into()
    } else {
        button("Add to my library", Weight::Secondary).on_press(AppMessage::Import(Message::AddToLibrary)).into()
    };
    let rocket_button: Element<'_, AppMessage> = if !any {
        button("Add to this rocket", Weight::Primary).disabled("Tick an assembly first").into()
    } else if ctx.assembly_doc.is_some() {
        button("Add to this rocket", Weight::Primary).disabled("An assembly cannot hold another assembly").into()
    } else {
        button("Add to this rocket", Weight::Primary).on_press(AppMessage::Import(Message::AddToRocket)).into()
    };
    let buttons = row![close, Space::new().width(Fill), library_button, rocket_button].spacing(SPACE_2).align_y(iced::Center);
    Some(bowshock_ui::widgets::modal::modal("Import assemblies", body.boxed(), buttons.boxed(), 560.0, nothing(), AppMessage::Import(Message::Close)))
}

/// A word in a 1 px `line-200` frame, in mono: how the assembly stands against the copy here.
fn tag<'a>(word: &'static str) -> Element<'a, AppMessage> {
    container(text(word).font(MONO).size(11.0).style(theme::muted))
        .padding([2.0, 6.0])
        .style(|t: &iced::Theme| container::Style { border: theme::frame(theme::tokens(t).line_200), ..container::Style::default() })
        .boxed()
}
