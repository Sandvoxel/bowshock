//! File > *Print / export PDF…* and *Print cutouts…* of the selection: the dialog and the PDF build, drawn with a small writer
//! ([`pdf`]) on a worker thread. `BOWSHOCK_EXPORT_FILE=<path>` skips the file dialog.

pub mod pdf;
pub mod report;
pub mod templates;

use std::path::PathBuf;

use bowshock_model::{PartId, Rocket};
use iced::widget::{column, row, text, Space};
use iced::{Element, Fill, Task, Widget};

use bowshock_app_core::files_name::file_name;
use bowshock_app_core::{Action, Ctx};
use bowshock_ui::theme;
use bowshock_ui::tokens::{SPACE_2, TEXT_BODY};
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::field::{checkbox, labeled};
use bowshock_ui::widgets::modal::modal;
use bowshock_ui::widgets::segmented::segmented;
use bowshock_ui::widgets::spinner::spinner;
use pdf::{PageSize, Pdf};
use templates::Only;

/// What goes into the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// The design report.
    pub report: bool,
    /// The parts list.
    pub parts: bool,
    /// Fin templates.
    pub fins: bool,
    /// Centering rings and bulkheads.
    pub rings: bool,
    /// Flat patterns of cones and transitions.
    pub wraps: bool,
    /// The fin marking guide.
    pub marking: bool,
    /// The fin marking table, for a tape measure.
    pub table: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { report: true, parts: true, fins: true, rings: true, wraps: true, marking: true, table: true }
    }
}

impl Options {
    /// The sections ticked in both.
    fn and(self, o: Options) -> Options {
        Options {
            report: self.report && o.report,
            parts: self.parts && o.parts,
            fins: self.fins && o.fins,
            rings: self.rings && o.rings,
            wraps: self.wraps && o.wraps,
            marking: self.marking && o.marking,
            table: self.table && o.table,
        }
    }

    fn any(self) -> bool {
        self.report || self.parts || self.fins || self.rings || self.wraps || self.marking || self.table
    }

    /// The template sections the parts `ids` of `rocket` have something in.
    fn of_selection(rocket: &Rocket, ids: &[PartId]) -> Options {
        use bowshock_model::{InternalKind, PartKind};
        let mut o = Options { report: false, parts: false, fins: false, rings: false, wraps: false, marking: false, table: false };
        for &id in ids.iter().filter(|&&id| bowshock_app_core::cutouts::has_cutout(rocket, id)) {
            if rocket.radial(id).is_some() {
                (o.fins, o.marking, o.table) = (true, true, true);
            } else if rocket.internal(id).is_some_and(|p| p.kind.bay().is_some() || matches!(p.kind, InternalKind::Bulkhead(_))) {
                o.rings = true;
            } else if let Some(p) = rocket.part(id) {
                match p.kind {
                    PartKind::BodyTube { .. } => (o.marking, o.table) = (true, true),
                    _ => o.wraps = true,
                }
            }
        }
        o
    }
}

/// One checkbox of the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    /// Design report.
    Report,
    /// Parts list.
    Parts,
    /// Fin templates.
    Fins,
    /// Rings and bulkheads.
    Rings,
    /// Cone and transition wraps.
    Wraps,
    /// Fin marking guide.
    Marking,
    /// Fin marking table.
    Table,
}

/// The dialog's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// Open the dialog for the whole rocket.
    Open,
    /// Open it for the cutouts of the selected parts.
    OpenSelection,
    /// Close it (Esc).
    Close,
    /// A click inside the card.
    Nothing,
    /// An info mark was pressed.
    Info(bowshock_ui::widgets::info::Message),
    /// A checkbox.
    Toggle(Section, bool),
    /// The paper size.
    Size(PageSize),
    /// *Save PDF…*.
    Save,
    /// The file dialog answered for this save attempt.
    Path(u64, Option<PathBuf>),
    /// The worker finished for this save attempt.
    Built(u64, Result<String, String>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    Picking(u64),
    Writing(u64),
}

/// The dialog's state.
pub struct State {
    open: bool,
    /// The selected parts whose cutouts print, `None` for the whole rocket.
    only: Option<Vec<PartId>>,
    /// The sections offered: all for the whole rocket, those the selection has for a selection.
    shown: Options,
    options: Options,
    size: PageSize,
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
    /// Closed, everything on, Letter.
    pub fn new() -> State {
        State {
            open: false,
            only: None,
            shown: Options::default(),
            options: Options::default(),
            size: PageSize::Letter,
            pending: None,
            ticket: 0,
            error: None,
            infos: Default::default(),
        }
    }

    /// Whether the dialog is up.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether a PDF is being built (the spinner needs frames).
    pub fn animating(&self) -> bool {
        matches!(self.pending, Some(Pending::Writing(_)))
    }

    fn editable(&self) -> bool {
        self.open && self.pending.is_none()
    }

    fn can_save(&self) -> bool {
        self.editable() && self.options.and(self.shown).any()
    }

    /// Handles a message.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            Message::Open | Message::OpenSelection if !self.open => {
                let only = matches!(message, Message::OpenSelection).then(|| ctx.selected_parts());
                if ctx.doc.rocket().parts().is_empty() {
                    ctx.notify("Nothing to print: the rocket has no parts");
                } else if only.as_ref().is_some_and(|ids| !bowshock_app_core::cutouts::any_cutout(ctx.doc.rocket(), ids)) {
                    ctx.notify("The selection has no cutouts: select fins, a nose, a transition, a bulkhead or a bay");
                } else {
                    // Letter where the length unit is imperial, A4 elsewhere.
                    let imperial = matches!(Quantity::Length.unit_for(ctx.units).symbol, "in" | "ft");
                    self.size = if imperial { PageSize::Letter } else { PageSize::A4 };
                    self.shown = only.as_deref().map_or_else(Options::default, |ids| Options::of_selection(ctx.doc.rocket(), ids));
                    self.only = only;
                    self.open = true;
                }
            }
            Message::Close if self.editable() => {
                self.open = false;
                self.error = None;
                self.infos.update(bowshock_ui::widgets::info::Message::Close);
            }
            Message::Info(m) if self.editable() => self.infos.update(m),
            Message::Toggle(section, on) if self.editable() => match section {
                Section::Report => self.options.report = on,
                Section::Parts => self.options.parts = on,
                Section::Fins => self.options.fins = on,
                Section::Rings => self.options.rings = on,
                Section::Wraps => self.options.wraps = on,
                Section::Marking => self.options.marking = on,
                Section::Table => self.options.table = on,
            },
            Message::Size(size) if self.editable() => self.size = size,
            Message::Save if self.can_save() => {
                self.ticket = self.ticket.wrapping_add(1);
                let ticket = self.ticket;
                self.pending = Some(Pending::Picking(ticket));
                self.infos.update(bowshock_ui::widgets::info::Message::Close);
                let name = if self.only.is_some() { format!("{} cutouts.pdf", ctx.doc.title()) } else { format!("{}.pdf", ctx.doc.title()) };
                return bowshock_app_core::dialogs::save_file(ctx.env.export_file.clone(), "Print / export PDF", name, ("PDF", &["pdf"]), move |path| {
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
                let (rocket, size, only) = (ctx.doc.rocket().clone(), self.size, self.only.clone());
                let options = self.options.and(self.shown);
                let inputs = report::gather(ctx, options.report);
                let title = ctx.doc.title();
                return bowshock_app_core::worker::perform(
                    move || {
                        let flown = options.report.then(|| report::Flown::fly(&rocket, &inputs));
                        let pdf = build(&rocket, &inputs, flown.as_ref(), options, size, &title, Only(only.as_deref()));
                        let pages = pdf.page_count();
                        if pages == 0 {
                            return Err("There is nothing to print for these choices".to_string());
                        }
                        std::fs::write(&path, pdf.to_bytes())
                            .map(|()| format!("Saved {} ({pages} {})", file_name(&path), if pages == 1 { "page" } else { "pages" }))
                            .map_err(|e| format!("Could not save the PDF: {e}"))
                    },
                    move |result| Action::Own(Message::Built(ticket, result.unwrap_or_else(|| Err("The PDF build stopped".to_string())))),
                );
            }
            Message::Built(ticket, result) if self.pending == Some(Pending::Writing(ticket)) => {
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
        let (o, shown) = (self.options, self.shown);
        let sizes = segmented(&[(PageSize::Letter, "Letter"), (PageSize::A4, "A4")], self.size, Message::Size);
        let mut items: Vec<Element<'_, Message>> = Vec::new();
        if let Some(ids) = &self.only {
            let n = ids.len();
            items.push(text(format!("Cutouts of the {n} selected part{}", if n == 1 { "" } else { "s" })).size(TEXT_BODY).boxed());
        }
        let boxes = [
            ("Design report", o.report, shown.report, Section::Report),
            ("Parts list", o.parts, shown.parts, Section::Parts),
            ("Fin templates", o.fins, shown.fins, Section::Fins),
            ("Rings & bulkheads", o.rings, shown.rings, Section::Rings),
            ("Cone & transition wraps", o.wraps, shown.wraps, Section::Wraps),
            ("Fin marking guide", o.marking, shown.marking, Section::Marking),
            ("Fin marking table (tape measure)", o.table, shown.table, Section::Table),
        ];
        items.extend(boxes.into_iter().filter(|b| b.2).map(|(label, on, _, s)| checkbox(label, on, move |v| Message::Toggle(s, v)).boxed()));
        items.extend([labeled(
            "Paper",
            row![
                sizes,
                self.infos.view(
                    "print_scale",
                    "Templates print at full size: set the printer to 100 % (no scaling). Pages with a 25 mm and a 1 in square check it.",
                    Message::Info
                )
            ]
            .spacing(SPACE_2)
            .align_y(iced::Center)
            .boxed(),
        )]);
        if let Some(error) = &self.error {
            items.push(text(error.as_str()).size(TEXT_BODY).width(Fill).style(theme::colored(|t| t.err)).boxed());
        }
        let body = column(items).spacing(SPACE_2 + 2.0).boxed();
        let busy_reason = match self.pending {
            Some(Pending::Picking(_)) => Some("The save location is being chosen"),
            Some(Pending::Writing(_)) => Some("The PDF is being built"),
            None => None,
        };
        let save = button(if self.error.is_some() { "Retry…" } else { "Save PDF…" }, Weight::Primary);
        let save: Element<'_, Message> = if self.can_save() {
            save.key("↵").on_press(Message::Save).into()
        } else {
            save.disabled(busy_reason.unwrap_or("Choose something to print")).into()
        };
        let cancel = button("Cancel", Weight::Secondary);
        let cancel: Element<'_, Message> =
            if let Some(reason) = busy_reason { cancel.disabled(reason).into() } else { cancel.key("Esc").on_press(Message::Close).into() };
        let status = match self.pending {
            Some(Pending::Picking(_)) => text("Choosing location…").size(TEXT_BODY).boxed(),
            Some(Pending::Writing(_)) => row![spinner(14.0), text("Building PDF…").size(TEXT_BODY)].spacing(SPACE_2).align_y(iced::Center).boxed(),
            None => Space::new().boxed(),
        };
        let buttons = row![status, Space::new().width(Fill), cancel, save].spacing(SPACE_2).align_y(iced::Center).boxed();
        let title = if self.only.is_some() { "Print cutouts" } else { "Print / export PDF" };
        Some(modal(title, body, buttons, 440.0, Message::Nothing, Message::Nothing))
    }
}

/// The PDF for `rocket`: the chosen sections in order (report, parts list, fins, rings, wraps, marking guide), templates for `only`.
pub fn build(rocket: &Rocket, inputs: &report::Inputs, flown: Option<&report::Flown>, options: Options, size: PageSize, title: &str, only: Only) -> Pdf {
    let units = inputs.units;
    let name = if rocket.name.trim().is_empty() { title.to_string() } else { rocket.name.trim().to_string() };
    let mut pdf = Pdf::new(&name);
    if options.report {
        report::design_report(&mut pdf, rocket, inputs, flown, size);
    }
    if options.parts {
        report::parts_list(&mut pdf, rocket, units, size);
    }
    if options.fins {
        templates::emit(&mut pdf, size, &format!("{name} - Fin templates"), &templates::fin_drawings(rocket, units, only));
    }
    if options.rings {
        templates::emit(&mut pdf, size, &format!("{name} - Rings and bulkheads"), &templates::ring_drawings(rocket, units, only));
    }
    if options.wraps {
        let (mut drawings, notes) = templates::wrap_drawings(rocket, units, only);
        drawings.extend(templates::notes_drawing(&notes));
        templates::emit(&mut pdf, size, &format!("{name} - Cone and transition wraps"), &drawings);
    }
    if options.marking {
        templates::emit(&mut pdf, size, &format!("{name} - Fin marking guide"), &templates::marking_drawings(rocket, units, only));
    }
    if options.table {
        templates::emit(&mut pdf, size, &format!("{name} - Fin marking table"), &templates::marking_table_drawings(rocket, units, only));
    }
    pdf
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_ui::units::UnitSystem;

    fn example() -> Rocket {
        Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).expect("the example loads")
    }

    #[test]
    fn pdf_save_rejects_empty_selection_and_duplicate_or_stale_responses() {
        let mut ctx = Ctx::new();
        ctx.doc.replace(example(), None);
        let mut state = State::new();
        let send = |state: &mut State, ctx: &mut Ctx, message| state.update(message, ctx).units();
        assert_eq!(send(&mut state, &mut ctx, Message::Save), 0);
        send(&mut state, &mut ctx, Message::Open);
        for section in [Section::Report, Section::Parts, Section::Fins, Section::Rings, Section::Wraps, Section::Marking, Section::Table] {
            send(&mut state, &mut ctx, Message::Toggle(section, false));
        }
        assert_eq!(send(&mut state, &mut ctx, Message::Save), 0, "Enter must not open a picker with no sections selected");
        send(&mut state, &mut ctx, Message::Toggle(Section::Parts, true));
        send(&mut state, &mut ctx, Message::Size(PageSize::A4));

        assert_eq!(send(&mut state, &mut ctx, Message::Save), 1);
        let first = state.ticket;
        assert_eq!(send(&mut state, &mut ctx, Message::Save), 0, "a second Save must not launch a second picker");
        send(&mut state, &mut ctx, Message::Close);
        assert!(state.is_open(), "Close must not hide an active picker");
        send(&mut state, &mut ctx, Message::Size(PageSize::Letter));
        let path = PathBuf::from(".");
        assert_eq!(send(&mut state, &mut ctx, Message::Path(first, Some(path.clone()))), 1);
        assert_eq!(send(&mut state, &mut ctx, Message::Path(first, Some(path.clone()))), 0, "a duplicate path must not start a second PDF build");
        assert_eq!(send(&mut state, &mut ctx, Message::Save), 0, "a PDF build must block further saves");
        send(&mut state, &mut ctx, Message::Close);
        assert!(state.is_open(), "Close must not hide an active PDF build");
        send(&mut state, &mut ctx, Message::Toggle(Section::Parts, false));
        send(&mut state, &mut ctx, Message::Built(first, Err("destination unavailable".into())));
        assert!(state.is_open() && state.options.parts && state.size == PageSize::A4);
        assert_eq!(state.error.as_deref(), Some("destination unavailable"));

        assert_eq!(send(&mut state, &mut ctx, Message::Save), 1);
        let retry = state.ticket;
        assert_eq!(send(&mut state, &mut ctx, Message::Path(first, None)), 0);
        assert_eq!(send(&mut state, &mut ctx, Message::Path(retry, Some(path))), 1, "a stale picker cancellation must not cancel the retry");
        send(&mut state, &mut ctx, Message::Built(first, Ok("stale success".into())));
        assert!(state.is_open() && state.animating(), "a stale outcome must not close the retry");
        send(&mut state, &mut ctx, Message::Built(retry, Ok("Saved report.pdf (1 page)".into())));
        assert!(!state.is_open());
    }

    #[test]
    fn the_example_prints_every_section() {
        let rocket = example();
        let inputs = report::Inputs {
            units: UnitSystem::MM_G_S,
            balance: Err("none".into()),
            configs: Vec::new(),
            warnings: Vec::new(),
            flights: Vec::new(),
            motors: Default::default(),
        };
        let all = build(&rocket, &inputs, None, Options::default(), PageSize::Letter, "x", Only::ALL);
        let report_only = build(
            &rocket,
            &inputs,
            None,
            Options { parts: false, fins: false, rings: false, wraps: false, marking: false, table: false, ..Options::default() },
            PageSize::A4,
            "x",
            Only::ALL,
        );
        assert_eq!(report_only.page_count(), 2);
        assert!(all.page_count() > report_only.page_count());
        let bytes = all.to_bytes();
        assert!(bytes.starts_with(b"%PDF-1.4") && bytes.ends_with(b"%%EOF"));
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("Fin templates") && text.contains("Fin marking guide"));
    }

    #[test]
    fn a_selection_prints_only_its_own_cutouts() {
        let rocket = example();
        let units = UnitSystem::MM_G_S;
        let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).expect("the example has fins").id;
        let nose = rocket.parts()[0].id;
        let tube = rocket.radials().iter().find(|r| r.id == fins).unwrap().parent;
        let only_fins = [fins];
        let only = Only(Some(&only_fins));
        assert_eq!(templates::fin_drawings(&rocket, units, only).len(), templates::fin_drawings(&rocket, units, Only::ALL).len());
        assert!(templates::ring_drawings(&rocket, units, only).is_empty());
        assert!(templates::wrap_drawings(&rocket, units, only).0.is_empty());
        assert_eq!(templates::marking_drawings(&rocket, units, only).len(), 1, "the fins' tube gets its marking guide");
        let only_nose = [nose];
        let only = Only(Some(&only_nose));
        assert!(templates::fin_drawings(&rocket, units, only).is_empty() && templates::marking_drawings(&rocket, units, only).is_empty());
        assert_eq!(templates::wrap_drawings(&rocket, units, only).0.len(), 1);
        assert!(!templates::ring_drawings(&rocket, units, Only::ALL).is_empty());

        use bowshock_app_core::cutouts::{any_cutout, has_cutout};
        assert!(has_cutout(&rocket, fins) && has_cutout(&rocket, nose) && has_cutout(&rocket, tube));
        let mut finless = Rocket::default();
        let bare = finless.insert(0, bowshock_model::PartKind::BodyTube { length: 0.6, diameter: 0.076 }).unwrap();
        assert!(!has_cutout(&finless, bare), "a tube without fins has no cutout");
        assert!(!any_cutout(&finless, &[bare]) && any_cutout(&rocket, &[tube, fins]));

        let none = Options { report: false, parts: false, fins: false, rings: false, wraps: false, marking: false, table: false };
        assert_eq!(Options::of_selection(&rocket, &[fins]), Options { fins: true, marking: true, table: true, ..none });
        assert_eq!(Options::of_selection(&rocket, &[nose, tube]), Options { wraps: true, marking: true, table: true, ..none });
        assert!(!Options::of_selection(&finless, &[bare]).any());
    }

    #[test]
    fn the_example_wraps_page_shows_the_nose_and_the_guide_covers_the_fins_only() {
        let rocket = example();
        let (drawings, notes) = templates::wrap_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(drawings.len(), 1, "the example's ogive nose is drawn as gores");
        assert!(drawings[0].path_bbox().is_some_and(|(x0, y0, x1, y1)| y1 - y0 > 10.0 && x1 - x0 > 100.0));
        let guide = templates::marking_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
        assert_eq!(guide.len(), 1);
        // The 120 mm roots end at the aft end; the rail buttons far forward do not stretch the band past 130 mm.
        let mut pdf = Pdf::new("t");
        assert!(templates::emit(&mut pdf, PageSize::Letter, "Guide", &guide) <= 2, "{} x {}", guide[0].w, guide[0].h);
    }

    /// Writes the example's PDF to `$BOWSHOCK_PDF_OUT` (default `/tmp/bowshock-example.pdf`): `cargo test -p bowshock write_the_example_pdf -- --ignored`.
    #[test]
    #[ignore = "writes a file"]
    fn write_the_example_pdf() {
        let rocket = example();
        let inputs = report::Inputs {
            units: UnitSystem::MM_G_S,
            balance: Err("none".into()),
            configs: Vec::new(),
            warnings: Vec::new(),
            flights: Vec::new(),
            motors: Default::default(),
        };
        let pdf = build(&rocket, &inputs, None, Options::default(), PageSize::Letter, "x", Only::ALL);
        let out = std::env::var("BOWSHOCK_PDF_OUT").unwrap_or_else(|_| "/tmp/bowshock-example.pdf".into());
        std::fs::write(out, pdf.to_bytes()).unwrap();
    }
}
