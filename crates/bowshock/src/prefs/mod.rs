//! Preferences: one modal window (Edit > Preferences…, the top bar's Preferences button, `⌘,` / `Ctrl+,`) with a list of sections on the left and
//! the section on the right. Every control applies at once and is kept in the user's settings (`app/settings.rs`); there is
//! nothing to confirm except clearing a cache.
//!
//! Sections: [`Section::Appearance`] (theme), [`Section::Editor`] (how parts are placed, in [`editor`]), [`Section::Units`] (the
//! unit set), [`Section::Compute`] (where solves run, in
//! [`compute`]), [`Section::Storage`] (where files live and what the caches hold, in [`storage`]) and [`Section::Experimental`]
//! (switches for unfinished features, in [`experimental`]). Compute and Experimental exist only in a build with the `cfd` feature,
//! and Compute is listed only while Experimental > CFD is on.
//!
//! Module contract (see `ARCHITECTURE.md`): [`State`] is the window's state, [`Message`] its messages (wrapped in
//! `app::Message::Prefs`); the app intercepts every other message while it is open and Escape closes it.

mod appearance;
mod checks;
#[cfg(feature = "cfd")]
pub mod compute;
mod editor;
#[cfg(feature = "cfd")]
mod experimental;
mod nav;
mod registry;
pub mod storage;
mod units;

use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{Background, Element, Fill, Task, Theme, Widget};

use crate::app::checks::Id;
#[cfg(feature = "cfd")]
use crate::app::settings::LocalSolver;
use crate::app::{self, Ctx};
use bowshock_ui::ui;
use bowshock_ui::theme::{self, SANS_MEDIUM};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY};
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::empty::empty;
use bowshock_ui::widgets::modal::modal;
#[cfg(feature = "cfd")]
use bowshock_ui::widgets::segmented::segmented;

/// Width of the window's card.
const CARD_W: f32 = 780.0;
/// Height of the card's body (the section list and the section).
const BODY_H: f32 = 520.0;

/// A page of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    /// The theme.
    #[default]
    Appearance,
    /// How parts are placed.
    Editor,
    /// The display unit set.
    Units,
    /// The warnings and verdicts: which are on, and their thresholds.
    Checks,
    /// Where solves run (listed while CFD is switched on).
    #[cfg(feature = "cfd")]
    Compute,
    /// Files and caches.
    Storage,
    /// Switches for unfinished features.
    #[cfg(feature = "cfd")]
    Experimental,
}

impl Section {
    /// Every section of this build, in the order of the list.
    #[cfg(feature = "cfd")]
    pub const ALL: [Section; 7] =
        [Section::Appearance, Section::Editor, Section::Units, Section::Checks, Section::Compute, Section::Storage, Section::Experimental];
    /// Every section of this build, in the order of the list.
    #[cfg(not(feature = "cfd"))]
    pub const ALL: [Section; 5] = [Section::Appearance, Section::Editor, Section::Units, Section::Checks, Section::Storage];

    /// The sections the list shows: [`Section::Compute`] only while CFD is switched on.
    pub fn listed(ctx: &Ctx) -> Vec<Section> {
        Section::ALL.into_iter().filter(|s| s.shown(ctx)).collect()
    }

    /// Whether the list has the section.
    fn shown(self, _ctx: &Ctx) -> bool {
        match self {
            #[cfg(feature = "cfd")]
            Section::Compute => _ctx.cfd_enabled(),
            _ => true,
        }
    }

    /// The name in the list and over the page.
    pub fn label(self) -> &'static str {
        match self {
            Section::Appearance => "Appearance",
            Section::Editor => "Editor",
            Section::Units => "Units",
            Section::Checks => "Checks",
            #[cfg(feature = "cfd")]
            Section::Compute => "Compute",
            Section::Storage => "Storage",
            #[cfg(feature = "cfd")]
            Section::Experimental => "Experimental",
        }
    }

    fn blurb(self) -> &'static str {
        match self {
            Section::Appearance => "How Bowshock looks.",
            Section::Editor => "How you work in the Build screen.",
            Section::Units => "The units every length, mass, pressure and speed is shown in.",
            Section::Checks => "Which warnings the app raises, and the thresholds they judge by.",
            #[cfg(feature = "cfd")]
            Section::Compute => "Where the CFD solve runs.",
            Section::Storage => "Where Bowshock keeps its files, and the caches you can clear.",
            #[cfg(feature = "cfd")]
            Section::Experimental => "Features that are not finished. They can change or go away.",
        }
    }
}

/// The window's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// Open the window on the page it was last left on (Edit menu, the top bar's Preferences button, `⌘,`).
    Show,
    /// Open the window on this page.
    #[cfg_attr(not(any(feature = "cfd", test)), allow(dead_code))]
    Open(Section),
    /// Close it (Escape, Done, a click outside).
    Close,
    /// A click inside the card.
    Nothing,
    /// A page of the list.
    Select(Section),
    /// The search box's text changed.
    Search(String),
    /// Empty the search box (Escape while it has text).
    ClearSearch,
    /// Appearance: dark (`true`) or light.
    Theme(bool),
    /// Appearance: satellite imagery on (`true`) or off.
    Imagery(bool),
    /// Appearance: terrain on (`true`) or off.
    Terrain(bool),
    /// Editor: parts are placed by clicking (`true`) or by dragging and dropping.
    Placing(bool),
    /// Units: the unit set.
    Units(UnitSystem),
    /// Checks: a check on or off.
    CheckOn(Id, bool),
    /// Checks: a threshold, SI.
    CheckValue(Id, f64),
    /// Checks: one check back to its default.
    CheckReset(Id),
    /// Checks: every check back to its default.
    CheckResetAll,
    /// Checks: close Preferences and show the rocket's stability limits.
    StabilityLimits,
    /// Compute: the device local solves use.
    #[cfg(feature = "cfd")]
    Solver(LocalSolver),
    /// A message of the Compute page's control.
    #[cfg(feature = "cfd")]
    Compute(compute::ComputeMessage),
    /// Experimental: CFD on (`true`) or off.
    #[cfg(feature = "cfd")]
    Cfd(bool),
    /// A message of the Storage page.
    Storage(storage::Message),
}

/// The window's state.
#[derive(Default)]
pub struct State {
    open: bool,
    section: Section,
    /// What the search box holds; a non-empty query replaces the page with the matching settings.
    query: String,
    #[cfg(feature = "cfd")]
    compute: compute::ComputeState,
    storage: storage::State,
}

impl State {
    /// Closed, on Appearance.
    pub fn new() -> State {
        State::default()
    }

    /// Whether the window is up.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the search box holds a query (Escape then clears it instead of closing the window).
    pub fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// Whether the search results list the Storage page's setting.
    fn storage_listed(&self, ctx: &Ctx) -> bool {
        self.searching() && registry::find(&self.query, ctx).iter().any(|e| e.body == registry::Body::Storage)
    }

    /// Whether the window draws with the query as it is (tests).
    #[cfg(test)]
    fn view_for_test(&mut self, ctx: &Ctx) -> bool {
        self.open = true;
        self.view(ctx).is_some()
    }

    /// The Storage page's unanswered `Clear` question (tests).
    #[cfg(test)]
    fn storage_confirm(&self) -> Option<storage::Kind> {
        self.storage.confirm()
    }

    /// The page on show (tests).
    #[cfg(test)]
    fn section(&self) -> Section {
        self.section
    }

    /// Shows `section`: leaving Storage drops an unanswered `Clear` question, entering it measures the places again.
    fn go(&mut self, section: Section, ctx: &Ctx) -> Task<app::Message> {
        self.query.clear();
        if self.section == Section::Storage && section != Section::Storage {
            self.storage.leave();
        }
        self.section = section;
        if section == Section::Storage {
            return self.storage.refresh(ctx);
        }
        Task::none()
    }

    /// Handles a message.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<app::Message> {
        #[cfg(feature = "cfd")]
        self.compute.sync(ctx);
        match message {
            Message::Show => {
                self.open = true;
                return Task::batch([self.go(self.section, ctx), iced::widget::operation::focus(nav::SEARCH_ID)]);
            }
            Message::Open(section) => {
                self.open = true;
                return Task::batch([self.go(section, ctx), iced::widget::operation::focus(nav::SEARCH_ID)]);
            }
            Message::Search(query) => {
                let was = self.storage_listed(ctx);
                self.query = query;
                let now = self.storage_listed(ctx);
                if now && !was {
                    return self.storage.refresh(ctx);
                }
                if was && !now && self.section != Section::Storage {
                    self.storage.leave();
                }
            }
            Message::ClearSearch => {
                self.query.clear();
                if self.section != Section::Storage {
                    self.storage.leave();
                }
            }
            Message::Close => {
                self.open = false;
                self.query.clear();
                self.storage.leave();
            }
            Message::Nothing => {}
            Message::Select(section) => return self.go(section, ctx),
            Message::Theme(dark) => ctx.set_dark(dark),
            Message::Placing(click) => ctx.set_click_to_place(click),
            Message::Imagery(on) => ctx.set_satellite_imagery(on),
            Message::Terrain(on) => ctx.set_terrain(on),
            Message::Units(units) => ctx.set_units(units),
            Message::CheckOn(id, on) => {
                let mut checks = ctx.checks.clone();
                checks.set_on(id, on);
                ctx.set_checks(checks);
            }
            Message::CheckValue(id, value) => {
                let mut checks = ctx.checks.clone();
                checks.set_value(id, value);
                ctx.set_checks(checks);
            }
            Message::CheckReset(id) => {
                let mut checks = ctx.checks.clone();
                checks.reset(id);
                ctx.set_checks(checks);
            }
            Message::CheckResetAll => {
                let mut checks = ctx.checks.clone();
                checks.reset_all();
                ctx.set_checks(checks);
            }
            Message::StabilityLimits => {
                self.open = false;
                ctx.selection = app::Selection::None;
                return Task::done(app::Message::Mode(app::Mode::Build));
            }
            #[cfg(feature = "cfd")]
            Message::Solver(solver) => {
                ctx.local_solver = solver;
                ctx.save_settings();
            }
            #[cfg(feature = "cfd")]
            Message::Compute(m) => return self.compute.update(m, ctx).map(|m| app::Message::Prefs(Message::Compute(m))),
            #[cfg(feature = "cfd")]
            Message::Cfd(on) => {
                ctx.set_experimental_cfd(on);
                // Compute leaves the list with CFD: a page that is gone is not left open.
                if !on && self.section == Section::Compute {
                    self.section = Section::Experimental;
                }
            }
            Message::Storage(m) => return self.storage.update(m, ctx),
        }
        Task::none()
    }

    /// The window over a dimmed backdrop, `None` while closed.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Option<Element<'a, app::Message>> {
        if !self.open {
            return None;
        }
        let hits = if self.searching() { registry::find(&self.query, ctx) } else { Vec::new() };
        let sections: Vec<Section> = hits.iter().map(|e| e.section).collect();
        let list = nav::list(self.section, ctx, &self.query, &sections);
        let (title, blurb, page) = if self.searching() {
            let title = "Search";
            let blurb = match hits.len() {
                0 => "No settings match.".to_string(),
                1 => "1 setting".to_string(),
                n => format!("{n} settings"),
            };
            (title, blurb, self.results(&hits, ctx))
        } else {
            (self.section.label(), self.section.blurb().to_string(), self.page(ctx))
        };
        let head = column![text(title).font(SANS_MEDIUM).size(16), text(blurb).size(TEXT_BODY).style(theme::muted)].spacing(SPACE_1);
        let rule = container(Space::new()).width(Fill).height(1).style(theme::hairline);
        let content = scrollable(column![head, rule, page].spacing(SPACE_3 + 4.0).width(Fill).padding(iced::Padding { right: SPACE_3, ..iced::Padding::ZERO }))
            .width(Fill)
            .height(Fill)
            .style(theme::scroll);
        let body = row![list, content].spacing(SPACE_3 + 4.0).height(BODY_H).boxed();
        let done: Element<'_, Message> = push("Done", Weight::Primary).key("Esc").on_press(Message::Close).into();
        let buttons = row![text("Changes apply at once and are kept for every rocket.").size(TEXT_BODY).style(theme::faint), Space::new().width(Fill), done]
            .align_y(iced::Center)
            .boxed();
        Some(modal("Preferences", body, buttons, CARD_W, Message::Nothing, Message::Close).map(app::Message::Prefs).boxed())
    }

    /// The body of the page on show: its settings in order (the Checks page groups its rows).
    fn page<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        if self.section == Section::Checks {
            return checks::view(ctx);
        }
        let mut page = column![].spacing(SPACE_3 + 4.0);
        for entry in registry::all().iter().filter(|e| e.section == self.section) {
            page = page.push(self.draw(entry, ctx));
        }
        page.boxed()
    }

    /// The matching settings, each under its page's name.
    fn results<'a>(&'a self, hits: &[registry::Entry], ctx: &'a Ctx) -> Element<'a, Message> {
        if hits.is_empty() {
            let note = format!("Nothing matches \u{201c}{}\u{201d}.", self.query.trim());
            return container(Element::from(empty(note))).width(Fill).height(220).center_x(Fill).center_y(220).boxed();
        }
        let mut page = column![].spacing(SPACE_3 + 4.0);
        let mut last = None;
        for entry in hits {
            if last != Some(entry.section) {
                last = Some(entry.section);
                page = page.push(text(entry.section.label()).font(SANS_MEDIUM).size(TEXT_BODY).style(theme::muted).boxed());
            }
            page = page.push(self.draw(entry, ctx));
        }
        page.boxed()
    }

    /// One setting, the same on its page and in the search results.
    fn draw<'a>(&'a self, entry: &registry::Entry, ctx: &'a Ctx) -> Element<'a, Message> {
        use registry::Body;
        match entry.body {
            Body::Theme => appearance::theme(ctx),
            Body::Maps => appearance::maps(ctx),
            Body::Placing => editor::placing(ctx),
            Body::UnitSet => units::unit_set(ctx),
            Body::PerQuantity => units::per_quantity(ctx),
            Body::Check(id) => checks::card_of(ctx, id),
            Body::Storage => self.storage.view(),
            #[cfg(feature = "cfd")]
            Body::Compute => self.compute_page(ctx),
            #[cfg(feature = "cfd")]
            Body::Cfd => experimental::cfd(ctx),
        }
    }

    #[cfg(feature = "cfd")]
    #[cfg(feature = "cfd")]
    fn compute_page<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let device = segmented(&[(LocalSolver::Auto, "Auto"), (LocalSolver::Cpu, "CPU only")], ctx.local_solver, Message::Solver);
        let local = card(vec![setting(
            "Local solver",
            Some("Auto uses the GPU when there is one and falls back to the CPU. CPU only is slower, but never touches the GPU."),
            device,
        )]);
        column![Element::map(compute::view(&self.compute, ctx), Message::Compute), group("ON THIS COMPUTER", local, None)].spacing(SPACE_3 + 4.0).boxed()
    }
}

/// One setting: an uppercase head, the control, and a note under it.
pub(super) fn group<'a, M: 'a>(title: &'a str, control: Element<'a, M>, note: Option<&'a str>) -> Element<'a, M> {
    let mut group = column![ui::label(title), control].spacing(SPACE_2);
    if let Some(note) = note {
        group = group.push(text(note).size(12.0).style(theme::muted).boxed());
    }
    group.boxed()
}

/// A panel one surface step above the modal card's ground, in a 1 px `line-100` frame, its rows split by hairlines.
pub(super) fn card<'a, M: 'a>(rows: Vec<Element<'a, M>>) -> Element<'a, M> {
    let mut body = iced::widget::Column::new().width(Fill);
    for (i, row) in rows.into_iter().enumerate() {
        if i > 0 {
            body = body.push(container(Space::new()).width(Fill).height(1).style(theme::hairline).boxed());
        }
        body = body.push(row);
    }
    container(body).width(Fill).style(card_style).boxed()
}

fn card_style(theme: &Theme) -> container::Style {
    let t = theme::tokens(theme);
    container::Style { background: Some(Background::Color(t.bg_300)), border: theme::frame(t.line_100), ..container::Style::default() }
}

/// One row of a [`card`]: the label (with an optional note under it) on the left, the control on the right, centred.
pub(super) fn setting<'a, M: 'a>(label: &'a str, note: Option<&'a str>, control: Element<'a, M>) -> Element<'a, M> {
    let mut names = column![text(label).size(TEXT_BODY).style(theme::ink).boxed()].spacing(2).width(Fill);
    if let Some(note) = note {
        names = names.push(text(note).size(12.0).style(theme::muted).boxed());
    }
    // The spacer holds the row to a 44 px minimum (its height plus the padding) and keeps the control off the label.
    let body = row![names, Space::new().width(SPACE_3).height(20), control].align_y(iced::Center);
    container(body).padding([SPACE_3, SPACE_3]).width(Fill).boxed()
}

#[cfg(test)]
mod tests;
