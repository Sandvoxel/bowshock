//! The first-launch welcome: the basics (units, theme, Build view, update check) and what to start with. Shown once, while no
//! settings file exists; every choice is saved as Preferences saves it.

use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{Center, Element, Fill, Task, Widget};

use super::{card, group, setting};
use bowshock_app_core::render::scene::InsideView;
use bowshock_app_core::settings::StartView;
use bowshock_app_core::{examples, Action, Ctx, Request};
use bowshock_ui::theme;
use bowshock_ui::tokens::{SPACE_2, SPACE_3, TEXT_BODY};
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::modal::modal;
use bowshock_ui::widgets::segmented::{segmented, segmented_dense_tips, Dense};

/// The guide's Getting started chapter.
pub const GETTING_STARTED: &str = "https://sandvoxel.github.io/bowshock/getting-started.html";

const CARD_W: f32 = 660.0;
const BODY_H: f32 = 396.0;
const CUSTOM_BODY_H: f32 = 580.0;

/// The per-quantity unit choices in two columns, so the welcome stays short.
fn per_quantity<'a>(units: UnitSystem) -> Element<'a, Message> {
    const ROW_H: f32 = 26.0;
    let strips = super::units::unit_strips(units, Message::QuantityUnits);
    let half = strips.len().div_ceil(2);
    // Labels in a column as wide as the longest of them, beside a column of the selectors, row for row.
    let block = |cells: Vec<(&'static str, Element<'a, Message>)>| -> Element<'a, Message> {
        let (labels, strips): (Vec<_>, Vec<_>) = cells
            .into_iter()
            .map(|(label, strip)| {
                let label = container(text(label).size(TEXT_BODY).style(theme::muted)).height(ROW_H).center_y(ROW_H).boxed();
                (label, container(strip).height(ROW_H).center_y(ROW_H).boxed())
            })
            .unzip();
        row![column(labels).spacing(SPACE_2), column(strips).spacing(SPACE_2)].spacing(SPACE_3).boxed()
    };
    let mut strips = strips.into_iter();
    let left = block(strips.by_ref().take(half).collect());
    let right = block(strips.collect());
    container(row![left, right].spacing(SPACE_3 + 8.0)).padding([SPACE_2, SPACE_3]).width(Fill).boxed()
}

/// What the user starts with when the welcome closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// The default example rocket.
    Example,
    /// A new empty rocket (File > New: unsaved changes to what is open are asked about first).
    Blank,
    /// The file dialog.
    Open,
    /// Nothing: whatever is open stays (Skip and Escape).
    Skip,
}

impl Start {
    /// What the app is asked to do as the welcome closes: nothing for [`Start::Skip`].
    pub fn request(self) -> Option<Request> {
        match self {
            Start::Example => Some(Request::OpenExample(examples::DEFAULT)),
            Start::Open => Some(Request::Open),
            Start::Blank => Some(Request::New),
            Start::Skip => None,
        }
    }
}

/// The welcome's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// Select a named unit set and collapse the per-quantity choices.
    Units(UnitSystem),
    /// Change one quantity without leaving the Custom view.
    QuantityUnits(UnitSystem),
    /// Show the per-quantity unit choices.
    CustomUnits,
    /// Dark (`true`) or light.
    Theme(bool),
    StartView(StartView),
    /// Check for updates at start-up.
    Updates(bool),
    /// Open the guide's Getting started chapter in the browser.
    Guide,
    /// Close, keeping the choices, and start with this (Skip and Escape: [`Start::Skip`]).
    Start(Start),
    Nothing,
}

/// Whether the welcome is up, and whether its per-quantity unit choices are shown.
#[derive(Debug, Default)]
pub struct State {
    open: bool,
    custom: bool,
}

impl State {
    /// Up when `open`.
    pub fn new(open: bool) -> State {
        State { open, custom: false }
    }

    /// Whether the welcome is up.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Applies a choice; [`Message::Start`] closes the welcome and saves the settings, so it never shows again.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            Message::Units(units) => {
                self.custom = false;
                ctx.set_units(units);
            }
            Message::QuantityUnits(units) => {
                self.custom = true;
                ctx.set_units(units);
            }
            Message::CustomUnits => self.custom = true,
            Message::Theme(dark) => ctx.set_dark(dark),
            Message::StartView(start) => ctx.set_start_view(start),
            Message::Updates(on) => ctx.set_check_updates(on),
            Message::Guide => {
                let url = GETTING_STARTED.to_string();
                return bowshock_app_core::worker::perform(move || bowshock_app_core::open::open(&url), |_| Action::Own(Message::Nothing));
            }
            Message::Start(start) => {
                self.open = false;
                ctx.save_settings();
                return start.request().map_or_else(Task::none, |r| Task::done(Action::Request(r)));
            }
            Message::Nothing => {}
        }
        Task::none()
    }

    /// The welcome over the window, when up.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Option<Element<'a, Message>> {
        if !self.open {
            return None;
        }
        // The named sets and Custom (`None`), which shows a selector per quantity; a mix already chosen shows them too.
        let custom = self.custom || ctx.settings.units.preset().is_none();
        let mut sets: Vec<(Option<UnitSystem>, String, Option<String>)> = UnitSystem::PRESETS.iter().map(|u| (Some(*u), u.label(), None)).collect();
        sets.push((None, "Custom".to_string(), Some("A unit for each quantity".to_string())));
        let chosen = if custom { None } else { Some(ctx.settings.units) };
        let units = segmented_dense_tips(sets, chosen, |s| s.map_or(Message::CustomUnits, Message::Units), Dense { height: 22.0, pad: 6.0, size: 11.5 });
        let start = ctx.settings.start_view;
        let projection = segmented(&[(false, "2D"), (true, "3D")], start.three_d, move |three_d| Message::StartView(StartView { three_d, ..start }));
        let shells = [(InsideView::Solid, "Solid"), (InsideView::Cutaway, "Cutaway"), (InsideView::XRay, "X-ray")];
        let shell = segmented(&shells, start.shell, move |shell| Message::StartView(StartView { shell, ..start }));
        let mut rows = vec![setting("Units", Some("What lengths and masses read in. Files always store SI units."), units)];
        if custom {
            rows.push(per_quantity(ctx.settings.units));
        }
        rows.extend([
            setting("Theme", None, segmented(&[(true, "Dark"), (false, "Light")], ctx.settings.dark, Message::Theme)),
            setting("Build view", Some("How the Build view opens: 2D or 3D."), projection),
            setting("Shell", Some("Solid, cut in half, or see-through."), shell),
            setting(
                "Check for updates",
                Some("At start-up, asks GitHub for the latest release and shows UPDATE in the top bar when there is one."),
                segmented(&[(true, "On"), (false, "Off")], ctx.settings.check_updates, Message::Updates),
            ),
        ]);
        let basics = card(rows);
        let button = |label: &'static str, weight: Weight, message: Message| -> Element<'a, Message> { push(label, weight).on_press(message).into() };
        let starts = row![
            button("Open the example rocket", Weight::Primary, Message::Start(Start::Example)),
            button("Blank rocket", Weight::Secondary, Message::Start(Start::Blank)),
            button("Open a file…", Weight::Secondary, Message::Start(Start::Open)),
        ]
        .spacing(SPACE_2)
        .align_y(Center);
        let intro = text("A few basics before you start. Every one of them can be changed later in Preferences.").size(TEXT_BODY).style(theme::muted);
        let skip: Element<'a, Message> = push("Skip", Weight::Ghost).key("Esc").on_press(Message::Start(Start::Skip)).into();
        let guide = button("Getting started guide", Weight::Ghost, Message::Guide);
        let buttons = row![guide, Space::new().width(Fill), skip].align_y(Center);
        let body = column![intro, group("THE BASICS", basics, None)].spacing(SPACE_3 + 4.0);
        let body = scrollable(container(body).padding(iced::Padding::ZERO.right(SPACE_3)))
            .height(Fill.max(if custom { CUSTOM_BODY_H } else { BODY_H }))
            .direction(theme::thin_scrollbar())
            .style(theme::scroll)
            .boxed();
        let footer = column![group("START WITH", starts.boxed(), Some("More example rockets are in File > Examples.")), buttons].spacing(SPACE_2).boxed();
        Some(modal("Welcome to Bowshock", body, footer, CARD_W, Message::Nothing, Message::Nothing))
    }
}
