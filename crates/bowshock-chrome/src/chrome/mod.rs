//! The window chrome shared by every mode: the [`top_bar`], the [`status_strip`] and the overlays that open from them.
//! Views emit [`Message`] only; what a button asks of the app is a [`Message::Request`] (see `ARCHITECTURE.md`).

pub mod config_picker;
mod menu_bar;
mod run_toast;
pub mod status_strip;
pub mod top_bar;
mod window_controls;

use bowshock_model::{ConfigId, PartId};
use bowshock_sim::from_model::Phase;
use iced::widget::{button, column, container, mouse_area, row, stack, text, text_input, Space};
use iced::{Background, Center, Element, Fill, Padding, Task, Theme, Widget};

use bowshock_app_core::{self as app, Action, Ctx, Request, Selection};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{BIN_W, RAIL_W, SPACE_1, SPACE_2, SPACE_3, STATUSBAR_H, TEXT_BODY, TOPBAR_H};
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::field::rule;
use bowshock_ui::widgets::glyph::{self, Mark, Tone};
use bowshock_ui::widgets::tip::Tip;
pub use menu_bar::overlay as menu_overlay;
pub use run_toast::run_toast;
pub use status_strip::status_strip;
pub use top_bar::{top_bar, MIN_WIDTH, PREFS_ID, RUN_ID};
pub use window_controls::{window_frame, OWN_TITLE_BAR, WINDOW_CONTROLS_W};

/// Id of the rename field, so it can take focus when it appears.
const RENAME_ID: iced::widget::Id = iced::widget::Id::new("rename-configuration");
/// Height of a menu row.
pub const ROW_H: f32 = 26.0;
/// Menu text: the kit's 12.5 px rows with 11.5 px mono hints, 10 px side padding.
const MENU_SIZE: f32 = 12.5;
const MENU_HINT: f32 = 11.5;
const MENU_PAD: f32 = 10.0;
/// Width of the Simulate button's menu.
const RUN_MENU_W: f32 = 240.0;
/// Width of the issues list.
const ISSUES_W: f32 = 420.0;

/// Which menu is open from the status strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Menu {
    Closed,
    Config,
    Issues,
    Run,
}

/// The chrome's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// The CONFIG cell: open or close the configuration menu.
    ToggleConfigMenu,
    /// Open or close the list of issues and import notes.
    ToggleIssues,
    /// The MASS cell: show masses in the next mass unit.
    NextMassUnit,
    /// The Run button's caret: open or close its menu.
    ToggleRunMenu,
    /// "Run selected flights" in that menu.
    RunSelected,
    /// "One flight per configuration" in that menu.
    RunPerConfiguration,
    /// Close whatever is open (Escape, a click outside).
    Dismiss,
    /// Make this configuration current.
    SelectConfig(ConfigId),
    /// Copy the current configuration (timing and motors) and make the copy current.
    DuplicateConfig,
    /// Open the motor picker to edit this configuration.
    EditConfig(ConfigId),
    /// Open the motor picker for a particular mount of this configuration.
    EditMount(ConfigId, PartId),
    /// Delete this configuration; the last one stays.
    DeleteConfig(ConfigId),
    /// "Compare all in lanes".
    ToggleCompare,
    /// Open or close a File-menu flyout group (the menu stays open).
    SetGroup(Option<bowshock_app_core::menu::MenuGroup>),
    /// Start renaming the current configuration (`F2`).
    BeginRename,
    /// The rename field changed.
    RenameInput(String),
    /// Enter in the rename field.
    CommitRename,
    /// Open the motor picker for a new configuration (`Ctrl/Cmd+L`).
    NewConfiguration,
    /// The Phase switch.
    Phase(Phase),
    /// An issue chip was clicked: select the part the first listed cause is about (the screen goes to Build for it) and, when the
    /// warning names one, its field.
    SelectIssue(Option<PartId>, Option<bowshock_sim::from_model::Target>),
    /// An issue's *Apply*: set the ejection delay of a mount to the best its motor can give (one undo step).
    FixDelay(PartId, bowshock_app_core::health::DelayFix),
    /// A message of the motor picker.
    Picker(config_picker::Message),
    /// The top-bar title was edited: the rocket's name, one undo step for the whole edit.
    RenameRocket(String),
    /// Enter in the title: the edit is done.
    TitleDone,
    /// The files chosen in the "Load .eng / .rse…" dialog (empty when it was cancelled).
    MotorFiles(Vec<std::path::PathBuf>),
    /// Swallows a press (so clicking inside a modal panel does not close it).
    Nothing,
    /// A button asks the app for something beyond the chrome's own state (another screen's action, an app command).
    Request(Request),
}

/// The chrome's state.
pub struct State {
    menu: Menu,
    /// The name being typed while renaming the current configuration.
    rename: Option<String>,
    picker: Option<config_picker::Picker>,
    /// What the motor chooser keeps between openings: the motors used lately and the quick flights done.
    session: config_picker::Session,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

impl State {
    /// Everything closed.
    pub fn new() -> Self {
        State { menu: Menu::Closed, rename: None, picker: None, session: config_picker::Session::default() }
    }

    /// Whether the motor chooser is up (it takes the keyboard and every click).
    pub fn picker_open(&self) -> bool {
        self.picker.is_some()
    }

    /// Opens `picker` over the session's memory and starts what it asks for.
    fn open_picker(&mut self, mut picker: config_picker::Picker, ctx: &Ctx) -> Task<Action<Message>> {
        picker.resume(ctx, std::mem::take(&mut self.session));
        let effects = picker.take_effects();
        self.picker = Some(picker);
        effect_tasks(effects, ctx)
    }

    /// Closes the motor chooser, keeping what it remembers for the next opening.
    fn close_picker(&mut self) {
        if let Some(picker) = self.picker.take() {
            self.session = picker.into_session();
        }
    }

    /// Whether the configuration menu is open (the CONFIG cell lights its caret).
    fn menu_is_config(&self) -> bool {
        self.menu == Menu::Config
    }

    /// Closes menus and the picker (Escape, switching mode).
    pub fn dismiss(&mut self) {
        self.menu = Menu::Closed;
        self.rename = None;
        self.close_picker();
    }

    /// Whether the chrome needs frames: the motor chooser is waiting on ThrustCurve.org or on its quick flights (its spinners turn).
    pub fn animating(&self) -> bool {
        self.picker.as_ref().is_some_and(config_picker::Picker::busy)
    }

    /// Handles one of the chrome's messages.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            Message::ToggleConfigMenu => {
                self.menu = if self.menu == Menu::Config { Menu::Closed } else { Menu::Config };
                self.rename = None;
            }
            Message::ToggleIssues => self.menu = if self.menu == Menu::Issues { Menu::Closed } else { Menu::Issues },
            Message::NextMassUnit => {
                let family = bowshock_ui::units::Family::Mass;
                let units = family.quantity().units();
                let next = (family.quantity().unit_index(ctx.settings.units.unit(family)) + 1) % units.len();
                ctx.set_units(ctx.settings.units.with(family, units[next].symbol));
            }
            Message::ToggleRunMenu => self.menu = if self.menu == Menu::Run { Menu::Closed } else { Menu::Run },
            Message::RunSelected => {
                self.dismiss();
                return Task::done(Action::Request(Request::RunSelected));
            }
            Message::RunPerConfiguration => {
                self.dismiss();
                return Task::done(Action::Request(Request::RunPerConfiguration));
            }
            Message::Dismiss => self.dismiss(),
            Message::SelectConfig(id) => {
                ctx.doc.edit("Switch configuration", |r| r.select_configuration(id));
                self.dismiss();
            }
            Message::DuplicateConfig => {
                ctx.doc.edit("Duplicate configuration", |r| {
                    if let Some(copy) = r.duplicate_configuration(r.active_config_id()) {
                        r.select_configuration(copy);
                    }
                });
                self.dismiss();
            }
            Message::EditConfig(id) => {
                self.dismiss();
                match config_picker::Picker::edit(ctx, id) {
                    Ok(picker) => return self.open_picker(picker, ctx),
                    Err(why) => ctx.notify(why),
                }
            }
            Message::EditMount(id, mount) => {
                self.dismiss();
                match config_picker::Picker::edit_on(ctx, id, Some(mount)) {
                    Ok(picker) => return self.open_picker(picker, ctx),
                    Err(why) => ctx.notify(why),
                }
            }
            Message::DeleteConfig(id) => {
                if let Err(e) = ctx.doc.edit("Delete configuration", |r| r.remove_configuration(id).map(|_| ())) {
                    ctx.notify(format!("Cannot delete: {e}"));
                }
            }
            Message::ToggleCompare => ctx.compare_configs = !ctx.compare_configs,
            Message::SetGroup(g) => ctx.menu_group = g,
            Message::BeginRename => {
                let rocket = ctx.doc.rocket();
                self.rename = Some(rocket.configuration_name(rocket.active_config_id()).unwrap_or_default());
                self.menu = Menu::Config;
                // The whole name is selected, so typing replaces it (rather than being put in front of it).
                return Task::batch([iced::widget::operation::focus(RENAME_ID), iced::widget::operation::text_input::select_all(RENAME_ID)]);
            }
            Message::RenameInput(name) => self.rename = Some(name),
            Message::CommitRename => {
                if let Some(name) = self.rename.take() {
                    ctx.doc.edit("Rename configuration", |r| r.rename_configuration(r.active_config_id(), name.trim()));
                }
                self.dismiss();
            }
            Message::NewConfiguration => {
                self.dismiss();
                match config_picker::Picker::open(ctx) {
                    Ok(picker) => return self.open_picker(picker, ctx),
                    Err(why) => ctx.notify(why),
                }
            }
            Message::Phase(phase) => ctx.physics.set_phase(phase),
            Message::SelectIssue(part, target) => {
                self.dismiss();
                // A target with no part is the rocket's own (its stability limits): the inspector shows the rocket when nothing is selected.
                match (part, target) {
                    (Some(id), _) => ctx.selection = Selection::Part(id),
                    (None, Some(_)) => ctx.selection = Selection::None,
                    (None, None) => return Task::none(),
                }
                // The part and its fields are in Build.
                if ctx.mode != app::Mode::Build {
                    let to_build = Task::done(Action::Request(Request::Mode(app::Mode::Build)));
                    return match target {
                        Some(target) => to_build.chain(Task::done(Action::Request(Request::InspectorFocus(target)))),
                        None => to_build,
                    };
                }
                // The inspector opens the section that holds the fix, scrolls to it and focuses it, once it shows the part.
                if let Some(target) = target {
                    return Task::done(Action::Request(Request::InspectorFocus(target)));
                }
            }
            Message::FixDelay(mount, fix) => {
                ctx.doc.edit(fix.undo_label(), |r| fix.apply(r, mount));
            }
            Message::Picker(m) => {
                if let Some(picker) = self.picker.as_mut() {
                    let outcome = picker.update(m, ctx);
                    let effects = picker.take_effects();
                    if outcome == config_picker::Outcome::Close {
                        self.close_picker();
                    }
                    return effect_tasks(effects, ctx);
                } else if let config_picker::Message::Downloaded(_, Ok(motor)) = m {
                    self.session.cache_downloaded(ctx, *motor);
                }
            }
            Message::MotorFiles(paths) => {
                if !paths.is_empty() {
                    let notice = ctx.physics.load_user_motors(&paths);
                    ctx.notify(notice);
                    if let Some(picker) = self.picker.as_mut() {
                        picker.refresh(ctx);
                        return effect_tasks(picker.take_effects(), ctx);
                    }
                }
            }
            Message::RenameRocket(name) => ctx.doc.edit_merging("Rename rocket", "rename-rocket", |r| r.name = name),
            Message::TitleDone => ctx.doc.seal(),
            Message::Request(request) => return Task::done(Action::Request(request)),
            Message::Nothing => {}
        }
        Task::none()
    }

    /// What floats over the screen: the motor chooser, the configuration menu or the issues list; `None` when all are closed.
    pub fn overlay<'a>(&'a self, ctx: &'a Ctx) -> Option<Element<'a, Message>> {
        let overlay: Element<'a, Message> = if let Some(picker) = &self.picker {
            picker.view(ctx)
        } else {
            match self.menu {
                Menu::Closed => return None,
                Menu::Config => self.config_menu(ctx),
                Menu::Issues => issues_list(ctx),
                Menu::Run if run_menu_wanted(ctx) => run_menu(ctx),
                Menu::Run => return None,
            }
        };
        Some(overlay)
    }

    /// The configuration menu: one row per configuration (name, and its margin once there is more than one to tell apart), then the
    /// commands. It opens upward from the CONFIG cell, as wide as the parts bin. Shortcuts are in the tooltips, not in the rows.
    fn config_menu<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let rocket = ctx.doc.rocket();
        let active = rocket.active_config_id();
        let bands = rocket.stability_bands();
        let several = rocket.configurations().len() > 1;
        let mut rows = column![];
        for config in rocket.configurations() {
            let id = config.id;
            let name = rocket.configuration_name(id).unwrap_or_default();
            // The margin of the only configuration is the strip's stability: it is shown here only to compare.
            let margin: Element<'a, Message> = match ctx.physics.config_margin(id).filter(|_| several) {
                Some(m) => text(format!("{m:.2} cal"))
                    .font(MONO)
                    .size(MENU_HINT)
                    .style(move |t: &Theme| text::Style { color: Some(config_picker::margin_color(theme::tokens(t), bands, m)), selection: None })
                    .boxed(),
                None => Space::new().boxed(),
            };
            let current = id == active;
            let ballast: Element<'a, Message> = match config.ballast {
                Some(b) => {
                    text(format!("+{}", ui::with_unit(b.mass, Quantity::Mass, ctx.settings.units))).font(MONO).size(MENU_HINT).style(theme::faint).boxed()
                }
                None => Space::new().boxed(),
            };
            let name = text(name).size(MENU_SIZE).width(Fill).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End);
            let line = row![name, ballast, Space::new().width(SPACE_3), margin].align_y(Center);
            let item = button(line).width(Fill).height(ROW_H).padding([0.0, MENU_PAD]).style(menu_item(current, false)).on_press(Message::SelectConfig(id));
            // Edit and Delete sit in the row itself, where they are seen; the last configuration's Delete is greyed with why.
            let action = |label, style: fn(&Theme) -> text::Style| {
                button(container(text(label).size(MENU_HINT).style(style)).center_y(Fill))
                    .height(ROW_H)
                    .padding([0.0, SPACE_2])
                    .style(menu_item(current, false))
            };
            let edit: Element<'a, Message> = Tip::text("Change this configuration's motors and timing")
                .over(action("Edit", theme::ink).on_press(Message::EditConfig(id)).boxed(), iced::widget::tooltip::Position::Right);
            let delete: Element<'a, Message> = if several {
                action("Delete", theme::ink).on_press(Message::DeleteConfig(id)).boxed()
            } else {
                Tip::text("Keep at least one configuration").over(action("Delete", theme::faint).boxed(), iced::widget::tooltip::Position::Right)
            };
            rows = rows.push(row![item, edit, delete].boxed());
            rows = rows.push(rule());
        }

        // One command row: the label, a check mark at the end when `checked` is `Some(true)`, the shortcut in a tooltip.
        let command = |label: &'static str, tip: &'static str, accent: bool, checked: Option<bool>, message: Message| -> Element<'a, Message> {
            let mark: Element<'a, Message> = if checked == Some(true) { glyph::icon(Mark::Check, Tone::Accent, 13.0) } else { Space::new().boxed() };
            let line = row![text(label).size(MENU_SIZE), Space::new().width(Fill), mark].align_y(Center);
            let item = button(line).width(Fill).height(ROW_H).padding([0.0, MENU_PAD]).style(menu_item(false, accent)).on_press(message);
            let item = Tip::text(tip).over(item.boxed(), iced::widget::tooltip::Position::Right);
            column![item, rule()].boxed()
        };
        let renaming: Element<'a, Message> = match &self.rename {
            Some(name) => container(
                text_input("Configuration name", name)
                    .id(RENAME_ID)
                    .on_input(Message::RenameInput)
                    .on_submit(Message::CommitRename)
                    .size(TEXT_BODY)
                    .padding([3.0, SPACE_2])
                    .style(theme::input),
            )
            .padding([SPACE_1, SPACE_3])
            .boxed(),
            None => command("Rename…", "Rename this configuration  F2", false, None, Message::BeginRename),
        };
        let new_tip = if cfg!(target_os = "macos") { "Pick motors for a new configuration  ⌘L" } else { "Pick motors for a new configuration  Ctrl+L" };
        let mut menu = column![
            rows,
            command("New configuration…", new_tip, true, None, Message::NewConfiguration),
            command("Duplicate current", "Copy this configuration's motors and timing", false, None, Message::DuplicateConfig),
            renaming,
        ];
        // Drawing every configuration's motor and CG in the lanes only means something with two or more.
        if several {
            menu = menu.push(command(
                "Compare all in lanes",
                "Draw every configuration's motor and CG in the lanes",
                false,
                Some(ctx.compare_configs),
                Message::ToggleCompare,
            ));
        }
        let panel = container(mouse_area(menu).on_press(Message::Nothing)).width(RAIL_W + BIN_W).style(theme::overlay);
        floating(panel.boxed(), Anchor::BottomLeft)
    }
}

/// The Run button's menu: the commands that only make sense with more than one flight or configuration. It hangs from the top bar's
/// right end. [`run_menu_wanted`] says whether there is anything to put in it (the button has no caret otherwise).
fn run_menu<'a>(ctx: &'a Ctx) -> Element<'a, Message> {
    let item = |label: &'static str, message: Message| -> Element<'a, Message> {
        let line = row![text(label).size(MENU_SIZE)].align_y(Center);
        let item = button(line).width(Fill).height(ROW_H).padding([0.0, MENU_PAD]).style(menu_item(false, false)).on_press(message);
        column![item, rule()].boxed()
    };
    let (selected, configurations) = run_menu_choices(ctx);
    let mut menu = column![];
    if selected {
        menu = menu.push(item("Run selected flights", Message::RunSelected));
    }
    if configurations {
        menu = menu.push(item("One flight per configuration", Message::RunPerConfiguration));
    }
    let panel = container(mouse_area(menu).on_press(Message::Nothing)).width(RUN_MENU_W).style(theme::overlay);
    floating(panel.boxed(), Anchor::TopRight)
}

/// Selected flights are only a visible choice in Simulate; per-configuration runs do not use that selection.
fn run_menu_choices(ctx: &Ctx) -> (bool, bool) {
    let rocket = ctx.doc.rocket();
    (ctx.mode == app::Mode::Simulate && rocket.flights().len() >= 2, rocket.configurations().len() >= 2)
}

/// Whether the Run menu has a row (the top bar draws the caret only then).
pub fn run_menu_wanted(ctx: &Ctx) -> bool {
    let (selected, configurations) = run_menu_choices(ctx);
    matches!(ctx.mode, app::Mode::Build | app::Mode::Simulate) && ctx.run_blocked().is_none() && (selected || configurations)
}

/// Where an overlay panel sits: above the status strip, or below the top bar.
enum Anchor {
    BottomLeft,
    BottomRight,
    TopRight,
}

/// `panel` floated over the screen at `anchor`, against the status strip or the top bar, on a transparent layer that closes it
/// when clicked.
fn floating<'a>(panel: Element<'a, Message>, anchor: Anchor) -> Element<'a, Message> {
    let scrim = bowshock_ui::widgets::modal::scrim(Message::Dismiss);
    let pad = match anchor {
        Anchor::TopRight => Padding { top: TOPBAR_H, ..Padding::ZERO },
        _ => Padding { bottom: STATUSBAR_H, ..Padding::ZERO },
    };
    let placed = container(panel).width(Fill).height(Fill).padding(pad);
    let placed = match anchor {
        Anchor::BottomLeft => placed.align_left(Fill).align_bottom(Fill),
        Anchor::BottomRight => placed.align_right(Fill).align_bottom(Fill),
        Anchor::TopRight => placed.align_right(Fill).align_top(Fill),
    };
    stack![scrim, placed].boxed()
}

/// A menu row: `bg-300` with an `accent` inside edge when current, `bg-400` on hover, the accent colour for the primary command.
fn menu_item(current: bool, accent: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = theme::tokens(theme);
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let background = if current {
            Some(Background::Color(t.accent_soft))
        } else if hovered {
            Some(Background::Color(t.bg_400))
        } else {
            None
        };
        button::Style { background, text_color: if accent { t.accent } else { t.ink }, border: iced::Border::default(), ..button::Style::default() }
    }
}

/// All current issues, with a separate action for each issue that names a part.
fn issues_list<'a>(ctx: &'a Ctx) -> Element<'a, Message> {
    let close = button(text("×").size(TEXT_BODY + 4.0)).padding([0.0, SPACE_2]).style(theme::ghost).on_press(Message::Dismiss);
    let header = container(row![ui::label("ISSUES & IMPORT NOTES"), Space::new().width(Fill), close].align_y(Center)).padding([SPACE_2, SPACE_3]);
    let rocket = ctx.doc.rocket();
    let optimum = ctx.physics.flight().and_then(|f| f.optimum_delay);
    let mut notes = column(ctx.physics.issues().map(|issue| {
        let (label, ink): (_, fn(&bowshock_ui::tokens::Tokens) -> iced::Color) =
            if issue.level == bowshock_sim::from_model::Level::Err { ("Error", |t| t.err) } else { ("Warning", |t| t.warn) };
        let body = text(format!("{label}: {}", issue.message)).size(TEXT_BODY).width(Fill).style(theme::colored(ink));
        let mut line = row![body].spacing(SPACE_2).align_y(Center);
        if let Some(part) = issue.part {
            let fix = issue.check.filter(|c| *c == bowshock_sim::from_model::Check::EjectionDelay).and(optimum);
            if let Some(fix) = fix.and_then(|o| bowshock_app_core::health::delay_fix(rocket, ctx.physics.motors(), o, part)) {
                let words = ui::with_unit(fix.delay, Quantity::Time, ctx.settings.units);
                let verb = if fix.shipped.is_some() { "Apply" } else { "Use" };
                let apply: Element<'_, Message> = bowshock_ui::widgets::button::button(format!("{verb} {words}"), bowshock_ui::widgets::button::Weight::Ghost)
                    .tooltip("Set the best ejection delay this motor can give")
                    .on_press(Message::FixDelay(part, fix))
                    .into();
                line = line.push(apply);
            }
        }
        if issue.part.is_some() || issue.target.is_some() {
            let reveal: Element<'_, Message> = bowshock_ui::widgets::button::button("Show in Build", bowshock_ui::widgets::button::Weight::Ghost)
                .on_press(Message::SelectIssue(issue.part, issue.target))
                .into();
            line = line.push(reveal);
        }
        container(line).width(Fill).padding([SPACE_1 + 2.0, SPACE_3]).boxed()
    }));
    for note in &ctx.import_notes {
        let line = text(format!("Import: {note}")).size(TEXT_BODY).style(theme::muted);
        notes = notes.push(container(line).width(Fill).padding([SPACE_1 + 2.0, SPACE_3]).boxed());
    }
    let notes = iced::widget::scrollable(notes).direction(theme::thin_scrollbar()).style(theme::scroll);
    let panel = container(mouse_area(column![header, notes]).on_press(Message::Nothing))
        .id(iced::widget::Id::new("issues-panel"))
        .width(ISSUES_W)
        .height(iced::Length::Fit.max(360))
        .style(theme::overlay);
    floating(panel.boxed(), Anchor::BottomRight)
}

/// The "Load .eng / .rse…" dialog (multi-select); the answer arrives as [`Message::MotorFiles`].
fn pick_motor_files() -> Task<Action<Message>> {
    app::dialogs::pick_files("Load motor files", ("RASP or RockSim motor file", &["eng", "rse"]), |paths| Action::Own(Message::MotorFiles(paths)))
}

/// The tasks for the work the motor chooser asked of the app (see [`config_picker::Effect`]).
fn effect_tasks(effects: Vec<config_picker::Effect>, ctx: &Ctx) -> Task<Action<Message>> {
    use config_picker::Effect;
    Task::batch(effects.into_iter().map(|effect| match effect {
        Effect::LoadFiles => pick_motor_files(),
        Effect::FocusSearch => config_picker::focus_search(),
        Effect::ScrollTo(offset) => config_picker::scroll_table(offset),
        Effect::Search(generation, text) => config_picker::search(generation, text, ctx.env.thrustcurve_api.clone()),
        Effect::Download(target, motor) => config_picker::download(target, motor, ctx.env.thrustcurve_api.clone()),
        Effect::Quick(batch) => config_picker::quick_task(batch),
    }))
}
