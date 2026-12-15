//! File > Import assemblies…: copies assemblies out of another `.bowshock` (or a `.bowasm`) into this rocket or the library via a modal list.
//! Each destination compares versions independently; an older version never replaces a newer one.

use std::path::{Path, PathBuf};

use bowshock_model::{AssemblyDef, Rocket};
use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{Element, Fill, Length, Task, Widget};

use super::overlay::{ImportDialog, ImportFeedback, ImportRow};
use crate::app::{dialogs, library, Ctx, Message as AppMessage};
use bowshock_build::build::parts_bin::shelf::detail;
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

#[derive(Debug, Clone, Copy)]
enum Destination {
    Rocket,
    Library,
}

impl Destination {
    const ALL: [Self; 2] = [Self::Rocket, Self::Library];

    fn title(self) -> &'static str {
        match self {
            Self::Rocket => "Rocket",
            Self::Library => "Library",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Rocket => "this rocket",
            Self::Library => "your library",
        }
    }

    fn unavailable(self, ctx: &Ctx) -> Option<&'static str> {
        match self {
            Self::Rocket if ctx.assembly_doc.is_some() => Some("An assembly cannot hold another assembly."),
            Self::Library if !ctx.library.available() => Some("There is no library folder on this computer."),
            _ => None,
        }
    }

    fn status(self, ctx: &Ctx, row: &ImportRow) -> Status {
        if self.completed(row) {
            return Status::Imported;
        }
        let id = &row.def.identity;
        let current = match self {
            Self::Rocket => ctx.doc.rocket().assembly(id),
            Self::Library => ctx.library.def(id),
        };
        match current.map(|d| d.version.cmp(&row.def.version)) {
            None => Status::New,
            Some(std::cmp::Ordering::Less) => Status::Update,
            Some(std::cmp::Ordering::Equal) => Status::Same,
            Some(std::cmp::Ordering::Greater) => Status::Newer,
        }
    }

    fn completed(self, row: &ImportRow) -> bool {
        match self {
            Self::Rocket => row.to_rocket,
            Self::Library => row.to_library,
        }
    }

    fn complete(self, row: &mut ImportRow) {
        match self {
            Self::Rocket => row.to_rocket = true,
            Self::Library => row.to_library = true,
        }
        row.checked = false;
    }
}

enum Status {
    New,
    Update,
    Same,
    Newer,
    Imported,
}

impl Status {
    fn label(self) -> &'static str {
        match self {
            Self::New => "New",
            Self::Update => "Update available",
            Self::Same => "Already here",
            Self::Newer => "Newer version here",
            Self::Imported => "Imported",
        }
    }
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
pub(super) fn open(ctx: &mut Ctx, import: &mut Option<ImportDialog>, path: &Path) {
    let file = bowshock_app_core::files_name::file_name(path);
    match read(path) {
        Ok(defs) if defs.is_empty() => ctx.notify(format!("{file} holds no assemblies")),
        Ok(defs) => {
            ctx.library.refresh();
            let rows = defs
                .into_iter()
                .map(|def| {
                    let mut row = ImportRow { def, checked: false, to_rocket: false, to_library: false };
                    row.checked =
                        Destination::ALL.into_iter().any(|to| to.unavailable(ctx).is_none() && matches!(to.status(ctx, &row), Status::New | Status::Update));
                    row
                })
                .collect();
            *import = Some(ImportDialog { file, rows, feedback: None });
        }
        Err(e) => ctx.notify(format!("Could not read {}: {e}", path.display())),
    }
}

/// Handles one of the window's messages.
pub(super) fn update(ctx: &mut Ctx, import: &mut Option<ImportDialog>, message: Message) -> Task<AppMessage> {
    match message {
        Message::Pick => match ctx.env.import_file.clone() {
            Some(path) => return Task::done(AppMessage::Import(Message::Picked(Some(path)))),
            None => {
                return dialogs::pick_file("Import assemblies", &[("Rocket or assembly", &[super::document::EXTENSION, library::EXTENSION])], |path| {
                    AppMessage::Import(Message::Picked(path))
                })
            }
        },
        Message::Picked(Some(path)) => open(ctx, import, &path),
        Message::Picked(None) => {}
        Message::Toggle(n, on) => {
            if let Some(row) = import.as_mut().and_then(|d| d.rows.get_mut(n)) {
                row.checked = on;
            }
        }
        Message::AddToRocket => add(ctx, import, Destination::Rocket),
        Message::AddToLibrary => add(ctx, import, Destination::Library),
        Message::Close => *import = None,
    }
    Task::none()
}

#[derive(Default)]
struct Outcome {
    succeeded: Vec<usize>,
    added: usize,
    updated: usize,
    refusals: Vec<String>,
}

struct Work<'a> {
    row: usize,
    def: &'a AssemblyDef,
    update: bool,
}

impl Outcome {
    fn record(&mut self, work: Work<'_>, result: Result<(), impl std::fmt::Display>) {
        match result {
            Ok(()) => {
                self.succeeded.push(work.row);
                if work.update {
                    self.updated += 1;
                } else {
                    self.added += 1;
                }
            }
            Err(reason) => self.refusals.push(format!("{}: {reason}", work.def.name)),
        }
    }

    fn summary(&self, to: &str) -> String {
        let result = match (self.added, self.updated) {
            (0, 0) => return format!("Nothing was imported to {to}"),
            (0, n) => format!("Updated {n} in {to}"),
            (n, 0) => format!("Added {n} to {to}"),
            (n, m) => format!("Added {n} to {to} · updated {m}"),
        };
        if self.refusals.is_empty() {
            result
        } else {
            format!("{result} · {} not imported", self.refusals.len())
        }
    }
}

fn add(ctx: &mut Ctx, import: &mut Option<ImportDialog>, to: Destination) {
    if import.is_none() || to.unavailable(ctx).is_some() {
        return;
    }
    if matches!(to, Destination::Library) {
        ctx.library.refresh();
    }
    let dialog = import.as_ref().unwrap();
    let mut outcome = Outcome::default();
    let mut work = Vec::new();
    for (n, row) in dialog.rows.iter().enumerate().filter(|(_, r)| r.checked) {
        match to.status(ctx, row) {
            status @ (Status::New | Status::Update) => work.push(Work { row: n, def: &row.def, update: matches!(status, Status::Update) }),
            Status::Same => outcome.refusals.push(format!("{}: this version is already in {}.", row.def.name, to.name())),
            Status::Newer => outcome.refusals.push(format!("{}: a newer version is already in {}.", row.def.name, to.name())),
            Status::Imported => {}
        }
    }
    if !work.is_empty() {
        match to {
            Destination::Rocket => ctx.doc.edit("Import assemblies", |rocket| {
                for item in work {
                    let result = if item.update { rocket.update_assembly(item.def.clone()).map(|_| ()) } else { rocket.add_assembly(item.def.clone()) };
                    outcome.record(item, result);
                }
            }),
            Destination::Library => {
                for item in work {
                    let result = ctx.library.save(item.def).map(|_| ());
                    outcome.record(item, result);
                }
            }
        }
    }

    if !outcome.refusals.is_empty() {
        let summary = outcome.summary(to.name());
        let dialog = import.as_mut().unwrap();
        for n in outcome.succeeded {
            to.complete(&mut dialog.rows[n]);
        }
        dialog.feedback = Some(ImportFeedback { summary, refusals: outcome.refusals });
    } else if !outcome.succeeded.is_empty() {
        *import = None;
        ctx.notify(outcome.summary(to.name()));
    }
}

/// The window over a dimmed backdrop, while it is open.
pub(super) fn view<'a>(ctx: &'a Ctx, import: &'a Option<ImportDialog>) -> Option<Element<'a, AppMessage>> {
    let dialog = import.as_ref()?;
    let nothing = || AppMessage::Chrome(bowshock_chrome::chrome::Message::Nothing);
    let mut body = column![text(format!("In {}", dialog.file)).size(TEXT_BODY).style(theme::muted)].spacing(SPACE_2 + 2.0);
    for to in Destination::ALL {
        if let Some(reason) = to.unavailable(ctx) {
            body = body.push(text(reason).size(TEXT_BODY).style(theme::colored(|t| t.err)).boxed());
        }
    }
    if let Some(feedback) = &dialog.feedback {
        let refusals = column(feedback.refusals.iter().map(|line| text(line.as_str()).size(TEXT_BODY).style(theme::muted).boxed())).spacing(SPACE_1);
        body = body.push(
            column![text(feedback.summary.as_str()).size(TEXT_BODY).style(theme::colored(|t| t.err)), bounded_list(refusals.boxed(), 96.0),]
                .spacing(SPACE_1)
                .boxed(),
        );
    }

    let list = column(dialog.rows.iter().enumerate().map(|(n, row_)| {
        let name = checkbox(row_.def.name.as_str(), row_.checked, move |on| AppMessage::Import(Message::Toggle(n, on)));
        let info = text(detail(row_.def.kind(), row_.def.fragment.ids().len())).font(MONO).size(TEXT_LABEL).style(theme::muted);
        let header = row![container(name).width(Fill), info].spacing(SPACE_2).align_y(iced::Center);
        let statuses = row(Destination::ALL
            .into_iter()
            .filter(|to| to.unavailable(ctx).is_none())
            .map(|to| tag(format!("{}: {}", to.title(), to.status(ctx, row_).label()))))
        .spacing(SPACE_2)
        .wrap()
        .vertical_spacing(SPACE_1);
        column![header, statuses].spacing(SPACE_1).boxed()
    }))
    .spacing(SPACE_2 + 2.0);
    let body = body.push(bounded_list(list.boxed(), 216.0));
    let close: Element<'_, AppMessage> =
        button(if dialog.feedback.is_some() { "Close" } else { "Cancel" }, Weight::Ghost).key("Esc").on_press(AppMessage::Import(Message::Close)).into();
    let add_button = |to: Destination, label: &'static str, weight, message| -> Element<'_, AppMessage> {
        let action = button(label, weight);
        if let Some(reason) = to.unavailable(ctx) {
            action.disabled(reason).into()
        } else if !dialog.rows.iter().any(|r| r.checked && !to.completed(r)) {
            action.disabled("Tick an assembly not yet imported to this destination").into()
        } else {
            action.on_press(AppMessage::Import(message)).into()
        }
    };
    let library_button = add_button(Destination::Library, "Add to my library", Weight::Secondary, Message::AddToLibrary);
    let rocket_button = add_button(Destination::Rocket, "Add to this rocket", Weight::Primary, Message::AddToRocket);
    let buttons = row![close, Space::new().width(Fill), library_button, rocket_button].spacing(SPACE_2).align_y(iced::Center);
    Some(bowshock_ui::widgets::modal::modal("Import assemblies", body.boxed(), buttons.boxed(), 560.0, nothing(), AppMessage::Import(Message::Close)))
}

fn bounded_list(content: Element<'_, AppMessage>, max: f32) -> Element<'_, AppMessage> {
    let gutter = iced::Padding { right: SPACE_2 + 4.0, ..iced::Padding::ZERO };
    scrollable(container(content).padding(gutter)).width(Fill).height(Length::Fit.max(max)).style(theme::scroll).boxed()
}

/// A word in a 1 px `line-200` frame, in mono: how the assembly stands at one destination.
fn tag<'a>(word: String) -> Element<'a, AppMessage> {
    container(text(word).font(MONO).size(11.0).style(theme::muted))
        .padding([2.0, 6.0])
        .style(|t: &iced::Theme| container::Style { border: theme::frame(theme::tokens(t).line_200), ..container::Style::default() })
        .boxed()
}
