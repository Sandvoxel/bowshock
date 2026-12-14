//! Preferences: one modal window with a list of sections at the left and the section at the right. Every control applies at
//! once and is kept in the user's settings; Compute and Experimental exist only in a `cfd` build (see `ARCHITECTURE.md`).

pub mod about;
mod appearance;
mod checks;
#[cfg(feature = "cfd")]
pub mod compute;
pub mod editor;
#[cfg(feature = "cfd")]
mod experimental;
mod nav;
mod registry;
pub mod storage;
mod units;
pub mod welcome;

use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{Background, Element, Fill, Length, Task, Theme, Widget};

use bowshock_app_core::checks::Id;
use bowshock_app_core::menu::PrefsSection;
#[cfg(feature = "cfd")]
use bowshock_app_core::settings::LocalSolver;
use bowshock_app_core::{self as app, Action, Ctx, Request};
use bowshock_ui::theme::{self, SANS_MEDIUM};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY};
use bowshock_ui::ui;
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::empty::empty;
use bowshock_ui::widgets::modal::modal;
#[cfg(feature = "cfd")]
use bowshock_ui::widgets::segmented::segmented;

/// Width of the window's card.
const CARD_W: f32 = 780.0;
/// Maximum height of the scrolling panes between the header and footer.
const BODY_H: f32 = 520.0;
const CONTENT_ID: &str = "prefs-content";

/// The line under a page's title.
fn blurb(section: PrefsSection) -> &'static str {
    match section {
        PrefsSection::Appearance => "How Bowshock looks.",
        PrefsSection::Editor => "How you work in the Build screen.",
        PrefsSection::Units => "The units every length, mass, pressure and speed is shown in.",
        PrefsSection::Checks => "Which warnings the app raises, and the thresholds they judge by.",
        #[cfg(feature = "cfd")]
        PrefsSection::Compute => "Where the CFD solve runs.",
        PrefsSection::Storage => "Where Bowshock keeps its files, and the caches you can clear.",
        #[cfg(feature = "cfd")]
        PrefsSection::Experimental => "Features that are not finished. They can change or go away.",
        PrefsSection::About => "The version, updates, and where to report a problem.",
    }
}

/// The window's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// Open the window on the page it was last left on (Edit menu, the top bar's Preferences button, `⌘,`).
    Show,
    /// Open the window on this page.
    Open(PrefsSection),
    /// Close it (Escape, Done, a click outside).
    Close,
    /// A click inside the card.
    Nothing,
    /// A page of the list.
    Select(PrefsSection),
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
    /// Editor: how the Build view starts.
    StartView(bowshock_app_core::settings::StartView),
    /// Editor: the symmetry count and angle snap Build starts with.
    Placement(bowshock_app_core::settings::Placement),
    /// Units: the unit set.
    Units(UnitSystem),
    /// Checks: a check on or off.
    CheckOn(Id, bool),
    /// Checks: a threshold, SI.
    CheckValue(Id, f64),
    /// Checks: one check back to its default.
    CheckReset(Id),
    /// Checks, This rocket: the open rocket follows the settings for a check, or forces it on or off (one undo step).
    RocketCheck(Id, bowshock_app_core::checks::Stance),
    /// Checks, This rocket: the open rocket's own threshold for a check, SI; `None` follows the settings again.
    RocketCheckValue(Id, Option<f64>),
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
    /// About: look for a newer release now (also sent once at start-up, see the app's boot).
    CheckUpdates,
    /// About: what the check found.
    UpdateChecked(bowshock_app_core::update::UpdateStatus),
    /// About: download, verify, and install the available update, then restart.
    InstallUpdate,
    /// About: check for updates at start-up (`true`) or not.
    CheckUpdatesAtStart(bool),
    /// About: open a web page (the release, the credits) in the browser.
    OpenUrl(String),
    /// About: close the window and open the bug report form (Help > Found an issue…).
    ReportBug,
}

/// The window's state.
#[derive(Default)]
pub struct State {
    open: bool,
    section: PrefsSection,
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

    /// Whether the search box holds a query.
    pub fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// Dismiss only the innermost interaction on Escape.
    pub fn escape_message(&self) -> Message {
        if self.storage.confirm().is_some() {
            Message::Storage(storage::Message::Cancel)
        } else if self.searching() {
            Message::ClearSearch
        } else {
            Message::Close
        }
    }

    fn storage_visible(&self) -> bool {
        if self.searching() {
            registry::matches_storage(&self.query)
        } else {
            self.section == PrefsSection::Storage
        }
    }

    fn set_query(&mut self, query: String, ctx: &Ctx) -> Task<Action<Message>> {
        let was_visible = self.storage_visible();
        self.query = query;
        let visible = self.storage_visible();
        if !visible {
            self.storage.leave();
        }
        let scroll = reset_scroll();
        if visible && !was_visible {
            Task::batch([self.storage.refresh(ctx), scroll])
        } else {
            scroll
        }
    }

    /// Whether the window draws with the query as it is (tests).
    #[cfg(test)]
    fn view_for_test(&mut self, ctx: &Ctx) -> bool {
        self.open = true;
        self.view(ctx).is_some()
    }

    /// The page on show (tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn section(&self) -> PrefsSection {
        self.section
    }

    /// Shows `section`: leaving Storage drops an unanswered `Clear` question, entering it measures the places again.
    fn go(&mut self, section: PrefsSection, ctx: &Ctx) -> Task<Action<Message>> {
        self.query.clear();
        self.section = section;
        let scroll = reset_scroll();
        if section == PrefsSection::Storage {
            Task::batch([self.storage.refresh(ctx), scroll])
        } else {
            self.storage.leave();
            scroll
        }
    }

    /// Handles a message.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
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
            Message::Search(query) => return self.set_query(query, ctx),
            Message::ClearSearch => {
                return Task::batch([self.set_query(String::new(), ctx), iced::widget::operation::focus(nav::SEARCH_ID)]);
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
            Message::StartView(start) => ctx.set_start_view(start),
            Message::Placement(placement) => ctx.set_placement(placement),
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
            Message::RocketCheck(id, stance) => ctx.set_check_stance(id, stance),
            Message::RocketCheckValue(id, value) => ctx.set_check_threshold(id, value),
            Message::CheckResetAll => {
                let mut checks = ctx.checks.clone();
                checks.reset_all();
                ctx.set_checks(checks);
            }
            Message::StabilityLimits => {
                self.open = false;
                ctx.selection = app::Selection::None;
                return Task::done(Action::Request(Request::Mode(app::Mode::Build)));
            }
            #[cfg(feature = "cfd")]
            Message::Solver(solver) => {
                ctx.local_solver = solver;
                ctx.save_settings();
            }
            #[cfg(feature = "cfd")]
            Message::Compute(m) => return self.compute.update(m, ctx).map(|m| Action::Own(Message::Compute(m))),
            #[cfg(feature = "cfd")]
            Message::Cfd(on) => {
                ctx.set_experimental_cfd(on);
                // Compute leaves the list with CFD: a page that is gone is not left open.
                if !on && self.section == PrefsSection::Compute {
                    self.section = PrefsSection::Experimental;
                }
            }
            Message::Storage(m) => {
                let refocus = matches!(m, storage::Message::Cancel) && self.searching();
                let task = self.storage.update(m, ctx);
                return if refocus { Task::batch([task, iced::widget::operation::focus(nav::SEARCH_ID)]) } else { task };
            }
            Message::CheckUpdates => {
                if matches!(
                    ctx.update,
                    bowshock_app_core::update::UpdateStatus::Checking
                        | bowshock_app_core::update::UpdateStatus::Downloading { .. }
                        | bowshock_app_core::update::UpdateStatus::Installing { .. }
                ) {
                    return Task::none();
                }
                ctx.update = bowshock_app_core::update::UpdateStatus::Checking;
                let api = ctx.env.update_url.clone().unwrap_or_else(|| bowshock_app_core::update::LATEST_API.to_string());
                return bowshock_app_core::worker::perform(
                    move || bowshock_app_core::update::latest(&api),
                    |outcome| {
                        let outcome = outcome.unwrap_or_else(|| Err("The check stopped".to_string()));
                        Action::Own(Message::UpdateChecked(bowshock_app_core::update::status(outcome)))
                    },
                );
            }
            Message::UpdateChecked(status) => ctx.update = status,
            Message::InstallUpdate => return Task::done(Action::Request(Request::InstallUpdate)),
            Message::CheckUpdatesAtStart(on) => ctx.set_check_updates(on),
            Message::OpenUrl(url) => {
                return bowshock_app_core::worker::perform(move || bowshock_app_core::open::open(&url), |_| Action::Own(Message::Nothing));
            }
            Message::ReportBug => {
                self.open = false;
                return Task::done(Action::Request(Request::ReportBug));
            }
        }
        Task::none()
    }

    /// The window over a dimmed backdrop, `None` while closed.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Option<Element<'a, Message>> {
        if !self.open {
            return None;
        }
        let hits = if self.searching() { registry::find(&self.query, ctx) } else { Vec::new() };
        let sections: Vec<PrefsSection> = hits.iter().map(|e| e.section).collect();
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
            (self.section.label(), blurb(self.section).to_string(), self.page(ctx))
        };
        let head = column![text(title).font(SANS_MEDIUM).size(16), text(blurb).size(TEXT_BODY).style(theme::muted)].spacing(SPACE_1);
        let rule = container(Space::new()).width(Fill).height(1).style(theme::hairline);
        let content = scrollable(column![head, rule, page].spacing(SPACE_3 + 4.0).width(Fill).padding(iced::Padding { right: SPACE_3, ..iced::Padding::ZERO }))
            .id(CONTENT_ID)
            .direction(theme::thin_scrollbar())
            .width(Fill)
            .height(Fill)
            .style(theme::scroll);
        let body = row![list, content].spacing(SPACE_3 + 4.0).height(Length::Fill.max(BODY_H)).boxed();
        let mut done = push("Done", Weight::Primary).on_press(Message::Close);
        if matches!(self.escape_message(), Message::Close) {
            done = done.key("Esc");
        }
        let buttons = row![
            text("Settings apply to every rocket at once; \"This rocket\" overrides are saved in the rocket file.").size(TEXT_BODY).style(theme::faint),
            Space::new().width(Fill),
            Element::from(done)
        ]
        .align_y(iced::Center)
        .boxed();
        Some(modal("Preferences", body, buttons, CARD_W, Message::Nothing, Message::Close))
    }

    /// The body of the page on show: its settings in order (the Checks page groups its rows).
    fn page<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        if self.section == PrefsSection::Checks {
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
            Body::StartView => editor::start_view(ctx),
            Body::UnitSet => units::unit_set(ctx),
            Body::PerQuantity => units::per_quantity(ctx),
            Body::Check(id) => checks::card_of(ctx, id),
            Body::Storage => self.storage.view(),
            #[cfg(feature = "cfd")]
            Body::Compute => self.compute_page(ctx),
            #[cfg(feature = "cfd")]
            Body::Cfd => experimental::cfd(ctx),
            Body::Updates => about::updates(ctx),
            Body::Report => about::report(),
            Body::Credits => about::credits(),
        }
    }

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

fn reset_scroll() -> Task<Action<Message>> {
    use iced::advanced::widget::operation::Animation;
    use iced::widget::operation::scrollable::{scroll_to, AbsoluteOffset};
    scroll_to(CONTENT_ID, AbsoluteOffset { x: None, y: Some(0.0) }, Animation::Instant)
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
