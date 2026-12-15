//! The top bar (design/components/Navigation): logo, menu labels, the rocket's title with its dirty marker, undo and redo,
//! the Build / Simulate / Analyze switch, Preferences and the one Run control (F5; its caret only when there is a choice).

use iced::widget::{canvas, container, responsive, row, stack, text, text_input, Space};
use iced::{Background, Center, Color, Element, Fill, Theme, Widget};

use super::menu_bar::{self, BAR_PAD, BAR_SPACING, LABEL_W, LOGO_W, RULE_W};
use super::window_controls::{OWN_TITLE_BAR, WINDOW_CONTROLS_W};
use super::Message;
use crate::prefs::about;
use bowshock_app_core::document::{EXTENSION, UNTITLED};
use bowshock_app_core::menu::PrefsSection;
use bowshock_app_core::menu::TopMenu;
use bowshock_app_core::update::{self, UpdateStatus};
use bowshock_app_core::{Ctx, Mode, Request, WindowRequest};
use bowshock_ui::logo;
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{CONTROL_H, SPACE_1, SPACE_2, TEXT_BODY, TEXT_LABEL, TOPBAR_H};
use bowshock_ui::widgets::button::{button, icon_button, Weight};
use bowshock_ui::widgets::glyph::Mark;
use bowshock_ui::widgets::segmented::segmented_flagged;
use bowshock_ui::widgets::window_frame::drag_area;

/// Undo's shortcut as the platform writes it.
const UNDO_TIP: &str = if cfg!(target_os = "macos") { "⌘Z" } else { "Ctrl+Z" };
/// Redo's shortcut as the platform writes it.
const REDO_TIP: &str = if cfg!(target_os = "macos") { "⇧⌘Z" } else { "Ctrl+Shift+Z" };

/// The logo without its wordmark: the mark and the pre-alpha chip, px.
const LOGO_COMPACT_W: f32 = 104.0;
/// The mark alone, px: the tightest logo, without the pre-alpha chip.
const LOGO_MARK_W: f32 = 20.0;
/// The Run control labelled `Run` where it would read `Run flights`, with its caret, px.
const RUN_SHORT_W: f32 = 112.0;
/// Measured widths, px: one mode tab, and the Run control with its caret (`Run flights` is about as wide).
const MODE_TAB_W: f32 = 62.0;
const RUN_W: f32 = 150.0;
/// The update chip and its gap, while one shows.
const UPDATE_W: f32 = 110.0;
/// The window's minimum width, px: the bar, window controls included, fits at its tightest with a short title. Not wider: a window tiled
/// to half of a laptop-sized screen is about this wide.
pub const MIN_WIDTH: f32 = 1120.0;

/// How the bar fits a window `width` px wide: the mode switch stays on the centre line while both sides fit beside it; then
/// the faint file name goes, then the wordmark, and last the title field narrows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub centred: bool,
    pub full_logo: bool,
    pub file_name: bool,
    pub title_w: f32,
    /// The pre-alpha chip shows beside the mark.
    pub chip: bool,
    /// Run reads `Run` even where it would read `Run flights`.
    pub short_run: bool,
}

impl Fit {
    pub fn logo_w(self) -> f32 {
        if self.full_logo {
            LOGO_W
        } else if self.chip {
            LOGO_COMPACT_W
        } else {
            LOGO_MARK_W
        }
    }
}

pub fn fit(ctx: &Ctx, width: f32) -> Fit {
    let title = title_natural_w(ctx);
    let file = file_name_label(ctx).map_or(0.0, |l| l.chars().count() as f32 * TITLE_CHAR_W + TITLE_GAP);
    let left =
        |logo: f32, file: f32, title: f32| logo + 2.0 * RULE_W + TopMenu::ALL.len() as f32 * LABEL_W + 4.0 * BAR_SPACING + title + file + TITLE_GAP + 7.0;
    let modes = MODE_COUNT as f32 * MODE_TAB_W;
    let right = 3.0 * CONTROL_H
        + RULE_W
        + RUN_W
        + 5.0 * BAR_SPACING
        + if matches!(ctx.update, UpdateStatus::Available { .. } | UpdateStatus::Downloading { .. } | UpdateStatus::Installing { .. }) {
            UPDATE_W
        } else {
            0.0
        };
    let inner = width - WINDOW_CONTROLS_W - 2.0 * BAR_PAD;
    let half = (inner - modes) / 2.0 - BAR_SPACING;
    if left(LOGO_W, file, title) <= half && right <= half {
        return Fit { centred: true, full_logo: true, file_name: file > 0.0, title_w: title, chip: true, short_run: false };
    }
    let room = inner - modes - right - 4.0 * BAR_SPACING;
    let wide = Fit { centred: false, full_logo: true, file_name: file > 0.0, title_w: title, chip: true, short_run: false };
    if left(LOGO_W, file, title) <= room {
        return wide;
    }
    if left(LOGO_W, 0.0, title) <= room {
        return Fit { file_name: false, ..wide };
    }
    // Then the wordmark, the pre-alpha chip and the long Run label go, in that order, before the title narrows to its floor.
    let compact = Fit { full_logo: false, file_name: false, ..wide };
    let mut spare = room - left(LOGO_COMPACT_W, 0.0, 0.0);
    let mut fit = compact;
    if spare < title {
        spare += LOGO_COMPACT_W - LOGO_MARK_W;
        fit.chip = false;
    }
    if spare < title {
        spare += RUN_W - RUN_SHORT_W;
        fit.short_run = true;
    }
    Fit { title_w: spare.min(title).max(TITLE_MIN_W), ..fit }
}

#[cfg(feature = "parts")]
const MODE_COUNT: usize = 4;
#[cfg(not(feature = "parts"))]
const MODE_COUNT: usize = 3;

/// The tab's tip while its screen holds results of an older rocket.
const STALE_TIP: &str = "Results are out of date; they rerun when you open this screen";

/// Which screens hold results that no longer match the rocket: their tabs carry a warning dot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StaleTabs {
    pub simulate: bool,
    pub analyze: bool,
}

impl StaleTabs {
    /// The modes whose tab shows the dot: stale ones, except the screen on show (it says so itself and reruns at once).
    fn modes(self, shown: Mode) -> Vec<Mode> {
        [(Mode::Simulate, self.simulate), (Mode::Analyze, self.analyze)].into_iter().filter(|&(m, stale)| stale && m != shown).map(|(m, _)| m).collect()
    }
}

/// The bar.
pub fn top_bar(ctx: &Ctx, stale: StaleTabs) -> Element<'_, Message> {
    let bar = container(responsive(move |size| bar(ctx, fit(ctx, size.width), stale))).height(TOPBAR_H).boxed();
    if OWN_TITLE_BAR {
        // The bar's empty areas move the window; what is on it keeps its own clicks.
        drag_area(bar)
            .on_drag(Message::Request(Request::Window(WindowRequest::Drag)))
            .on_double_click(Message::Request(Request::Window(WindowRequest::ToggleMaximize)))
            .on_right_click(Message::Request(Request::Window(WindowRequest::SystemMenu)))
            .boxed()
    } else {
        bar
    }
}

fn bar(ctx: &Ctx, fit: Fit, stale: StaleTabs) -> Element<'_, Message> {
    let mark: Element<'_, Message> = if fit.full_logo {
        row![canvas(logo::Mark).width(20).height(20), text("BOWSHOCK").font(SANS_SEMIBOLD).size(TEXT_BODY)].spacing(SPACE_2).align_y(Center).boxed()
    } else {
        canvas(logo::Mark).width(20).height(20).boxed()
    };
    // The pre-alpha chip is part of the logo's fixed width, so the menu labels sit where the open menu's overlay redraws them.
    let chip: Element<'_, Message> = if fit.chip { stage_chip() } else { Space::new().boxed() };
    let logo = container(row![mark, chip].spacing(SPACE_2 + 2.0).align_y(Center)).width(fit.logo_w());

    let dirty: Element<'_, Message> = if ctx.doc.is_dirty() {
        container(Space::new())
            .width(7)
            .height(7)
            .style(|t: &Theme| container::Style { background: Some(Background::Color(theme::tokens(t).accent)), ..container::Style::default() })
            .boxed()
    } else {
        Space::new().width(7).boxed()
    };
    let file: Element<'_, Message> = if fit.file_name { file_name(ctx) } else { Space::new().boxed() };
    let title = row![title_field(ctx, fit.title_w), file, dirty].spacing(TITLE_GAP).align_y(Center);

    let step = |verb: &'static str, label: Option<&str>| -> std::borrow::Cow<'static, str> {
        label.map_or(std::borrow::Cow::Borrowed(verb), |s| std::borrow::Cow::Owned(format!("{verb} {}", s.to_lowercase())))
    };
    let undo = icon_button(Mark::Undo, step("Undo", ctx.doc.undo_label())).shortcut(UNDO_TIP);
    let redo = icon_button(Mark::Redo, step("Redo", ctx.doc.redo_label())).shortcut(REDO_TIP);
    let undo: Element<'_, Message> = if ctx.doc.can_undo() { undo.on_press(Message::Request(Request::Undo)).into() } else { undo.into() };
    let redo: Element<'_, Message> = if ctx.doc.can_redo() { redo.on_press(Message::Request(Request::Redo)).into() } else { redo.into() };
    let (undo, redo) = (with_word(undo, "Undo"), with_word(redo, "Redo"));

    #[cfg(feature = "parts")]
    let mode_list = [(Mode::Build, "Build"), (Mode::Simulate, "Simulate"), (Mode::Analyze, "Analyze"), (Mode::Parts, "Parts")];
    #[cfg(not(feature = "parts"))]
    let mode_list = [(Mode::Build, "Build"), (Mode::Simulate, "Simulate"), (Mode::Analyze, "Analyze")];
    let modes = segmented_flagged(&mode_list, ctx.mode, |mode| Message::Request(Request::Mode(mode)), &stale.modes(ctx.mode), STALE_TIP);

    let simulate = run_control(ctx, fit.short_run);

    // Centred, the sides take equal shares so the switch sits on the window's centre line; otherwise it sits between them.
    let left = row![logo, rule(), menu_bar::labels(ctx.menu, false), rule(), title].spacing(BAR_SPACING).align_y(Center);
    let right = row![update_chip(ctx), undo, redo, rule(), prefs_button(), simulate].spacing(BAR_SPACING).align_y(Center);
    let line = if fit.centred {
        row![container(left).width(Fill).clip(true), modes, container(right).width(Fill).align_right(Fill)]
    } else {
        row![container(left).clip(true), Space::new().width(Fill), modes, Space::new().width(Fill), right]
    };
    let line = line.spacing(BAR_SPACING).padding([0.0, BAR_PAD]).align_y(Center);
    // The controls' room sits outside the padding, under the bar's own background.
    let content: Element<'_, Message> =
        if OWN_TITLE_BAR { row![container(line).width(Fill), Space::new().width(WINDOW_CONTROLS_W)].boxed() } else { line.boxed() };
    container(content).height(TOPBAR_H).center_y(TOPBAR_H).style(theme::bar).boxed()
}

/// Widest and narrowest the title field gets, px: it fits its text between them.
const TITLE_MAX_W: f32 = 300.0;
const TITLE_MIN_W: f32 = 84.0;
/// Advance of one character of the title's mono 13 px text, the field's side padding, and the gap after it, px.
const TITLE_CHAR_W: f32 = 7.9;
const TITLE_PAD: f32 = 8.0;
const TITLE_GAP: f32 = SPACE_1 + 2.0;

fn title_placeholder(ctx: &Ctx) -> &str {
    ctx.doc.path().and_then(|p| p.file_stem()).and_then(|s| s.to_str()).unwrap_or(UNTITLED)
}

/// The width that fits the title's text.
fn title_natural_w(ctx: &Ctx) -> f32 {
    let name = ctx.doc.rocket().name.as_str();
    let chars = if name.is_empty() { title_placeholder(ctx).chars().count() } else { name.chars().count() };
    (chars as f32 * TITLE_CHAR_W + 2.0 * TITLE_PAD + 6.0).clamp(TITLE_MIN_W, TITLE_MAX_W)
}

/// The rocket's name as an inline field `width` px wide, the one place to rename it. Typing is one undo step; an empty name
/// shows the file's name (or `untitled`) as placeholder.
fn title_field(ctx: &Ctx, width: f32) -> Element<'_, Message> {
    let name = ctx.doc.rocket().name.as_str();
    let placeholder = title_placeholder(ctx);
    let field = text_input(placeholder, name)
        .on_input(Message::RenameRocket)
        .on_submit(Message::TitleDone)
        .font(MONO)
        .size(TEXT_BODY)
        .padding([2.0, TITLE_PAD])
        .width(width)
        .style(title_style);
    iced::widget::tooltip(field, container(text("Rename the rocket").size(TEXT_LABEL + 1.0)).padding([SPACE_1, SPACE_2]).style(theme::tooltip))
        .position(iced::widget::tooltip::Position::Bottom)
        .boxed()
}

/// The title field: it reads as the bar's text until the pointer is on it or it has focus.
fn title_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let t = theme::tokens(theme);
    let border = match status {
        text_input::Status::Focused { .. } => t.accent,
        text_input::Status::Hovered => t.line_200,
        text_input::Status::Active | text_input::Status::Disabled => Color::TRANSPARENT,
    };
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: theme::frame(border),
        placeholder: t.ink,
        value: t.ink,
        selection: t.accent_soft,
    }
}

/// The saved file's name after the title (`.bowshock` when the title is the file's name); none for an unsaved document.
fn file_name_label(ctx: &Ctx) -> Option<String> {
    let path = ctx.doc.path()?;
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = &ctx.doc.rocket().name;
    Some(if name.is_empty() || *name == stem { format!(".{EXTENSION}") } else { format!("{stem}.{EXTENSION}") })
}

/// [`file_name_label`] in faint mono.
fn file_name(ctx: &Ctx) -> Element<'_, Message> {
    let Some(label) = file_name_label(ctx) else { return Space::new().boxed() };
    text(label).font(MONO).size(TEXT_BODY).style(theme::faint).wrapping(iced::widget::text::Wrapping::None).boxed()
}

/// Run is primary in Build and Simulate; other modes identify the operation as running saved flights.
fn run_control<'a>(ctx: &'a Ctx, short: bool) -> Element<'a, Message> {
    let primary = matches!(ctx.mode, Mode::Build | Mode::Simulate);
    let weight = if primary { Weight::Primary } else { Weight::Secondary };
    let label = if primary || short { "Run" } else { "Run flights" };
    let run: Element<'a, Message> = if let Some(why) = ctx.run_blocked() {
        let label = if ctx.run_pending() { "Running…" } else { label };
        button(label, weight).icon(Mark::Play).key("F5").disabled(why).into()
    } else {
        button(label, weight)
            .icon(Mark::Play)
            .key("F5")
            .tooltip("Run every saved flight using the current design")
            .on_press(Message::Request(Request::Run))
            .into()
    };
    if !super::run_menu_wanted(ctx) {
        return run;
    }
    let caret: Element<'a, Message> = button("", weight).icon(Mark::CaretDown).tooltip("Run options").on_press(Message::ToggleRunMenu).into();
    let menu = container(caret).id(iced::widget::Id::new("run-menu")).boxed();
    // The caret is its own cell, divided from Run by a hairline of the accent's shadow.
    let divider = container(Space::new())
        .width(1)
        .height(26)
        .style(|t: &Theme| container::Style { background: Some(Background::Color(theme::tokens(t).bg_000.scale_alpha(0.45))), ..container::Style::default() });
    row![run, divider, menu].spacing(0).boxed()
}

/// A vertical hairline between regions of the bar.
fn rule<'a>() -> Element<'a, Message> {
    container(Space::new()).width(RULE_W).height(20).style(theme::hairline).boxed()
}

/// `body` with `word` laid over it, fully transparent, so a drive script can `click "<word>"`.
fn with_word<'a>(body: Element<'a, Message>, word: &'static str) -> Element<'a, Message> {
    let hidden = container(text(word).size(8).style(|_: &Theme| text::Style { color: Some(iced::Color::TRANSPARENT), selection: None })).center(Fill);
    stack![body, hidden].width(CONTROL_H).height(CONTROL_H).boxed()
}

/// A small outlined label that is a button: `pick` is its colour; `on_press` is its action (`None` = disabled).
fn chip_with<'a>(label: String, pick: fn(&bowshock_ui::tokens::Tokens) -> Color, on_press: Option<Message>) -> Element<'a, Message> {
    let body = container(text(label).font(SANS_SEMIBOLD).size(TEXT_LABEL)).padding([1.0, SPACE_1 + 2.0]).style(theme::outlined(pick));
    let mut b = iced::widget::button(body).padding(0).style(theme::ghost);
    if let Some(msg) = on_press {
        b = b.on_press(msg);
    }
    b.boxed()
}

fn chip<'a>(label: String, pick: fn(&bowshock_ui::tokens::Tokens) -> Color) -> Element<'a, Message> {
    chip_with(label, pick, Some(Message::Request(Request::PrefsOpen(PrefsSection::About))))
}

/// The pre-alpha chip and its tooltip (see the module's notes).
fn stage_chip<'a>() -> Element<'a, Message> {
    let tip = container(text(about::VERIFY_NOTE).size(TEXT_LABEL + 1.0)).width(320).padding([SPACE_1, SPACE_2]).style(theme::tooltip);
    iced::widget::tooltip(chip(update::STAGE.to_uppercase(), |t| t.warn), tip).position(iced::widget::tooltip::Position::Bottom).boxed()
}

/// `Update` while a newer release is known (1-click install when signed manifest present, else opens About).
fn update_chip(ctx: &Ctx) -> Element<'_, Message> {
    match &ctx.update {
        UpdateStatus::Available { version, asset, .. } => {
            let msg = if asset.is_some() { Request::InstallUpdate } else { Request::PrefsOpen(PrefsSection::About) };
            chip_with(format!("UPDATE {version}"), |t| t.accent, Some(Message::Request(msg)))
        }
        UpdateStatus::Downloading { .. } => chip_with("UPDATING…".into(), |t| t.accent, None),
        UpdateStatus::Installing { .. } => chip_with("RESTARTING…".into(), |t| t.accent, None),
        _ => Space::new().width(0).boxed(),
    }
}

/// The Preferences button (⌘, / Ctrl+,): a sliders glyph. Its (transparent) word is also in the button so a script can
/// `click "Prefs"`.
fn prefs_button<'a>() -> Element<'a, Message> {
    let glyph = canvas(SlidersGlyph).width(CONTROL_H).height(CONTROL_H);
    let body = with_word(glyph.boxed(), "Prefs");
    let button = iced::widget::button(body).padding(0).style(theme::ghost).on_press(Message::Request(Request::PrefsShow));
    let tip = if cfg!(target_os = "macos") { "Preferences  ⌘," } else { "Preferences  Ctrl+," };
    iced::widget::tooltip(button, container(text(tip).size(TEXT_LABEL + 1.0)).padding([SPACE_1, SPACE_2]).style(theme::tooltip))
        .position(iced::widget::tooltip::Position::Bottom)
        .boxed()
}

/// Three horizontal lines, each with a knob on it, in the button's text colour.
struct SlidersGlyph;

impl canvas::Program<Message> for SlidersGlyph {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, theme: &Theme, bounds: iced::Rectangle, cursor: iced::mouse::Cursor) -> Vec<canvas::Geometry> {
        let t = theme::tokens(theme);
        let hovered = cursor.is_over(bounds);
        let color = if hovered { t.ink } else { t.ink_muted };
        let surface = if hovered { t.bg_400 } else { t.bg_100 };
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let c = iced::Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let stroke = canvas::Stroke::default().with_color(color).with_width(1.4);
        let lines = [(-5.0, -3.0), (0.0, 3.5), (5.0, -0.5)];
        for (dy, _) in lines {
            frame.stroke(&canvas::Path::line(iced::Point::new(c.x - 7.0, c.y + dy), iced::Point::new(c.x + 7.0, c.y + dy)), stroke);
        }
        for (dy, dx) in lines {
            let knob = canvas::Path::circle(iced::Point::new(c.x + dx, c.y + dy), 2.2);
            frame.fill(&knob, surface);
            frame.stroke(&knob, stroke);
        }
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx_named(name: &str) -> Ctx {
        let mut ctx = Ctx::new();
        let name = name.to_string();
        ctx.doc.edit("Rename rocket", move |r| r.name = name);
        ctx
    }

    /// A wide bar keeps the switch centred; the default 1280 px bar (beside the window controls) shows a long name in full by moving it aside.
    #[test]
    fn the_title_wins_over_centring() {
        let short = fit(&ctx_named("Lark"), 1440.0 + WINDOW_CONTROLS_W);
        assert!(short.centred && short.full_logo);
        let long = ctx_named("Minimum-diameter Mach 2");
        let at_default = fit(&long, 1280.0 + WINDOW_CONTROLS_W);
        assert!(!at_default.centred);
        assert_eq!(at_default.title_w, title_natural_w(&long), "the whole name shows");
    }

    /// At the minimum window width, with the longest name and an update chip, the bar compacts but its title keeps its floor.
    #[test]
    fn the_minimum_width_still_fits() {
        let mut ctx = ctx_named(&"x".repeat(80));
        ctx.update = UpdateStatus::Available { version: "0.10.0".into(), url: String::new(), asset: None };
        let f = fit(&ctx, MIN_WIDTH);
        assert!(!f.full_logo && !f.file_name);
        assert!(f.title_w >= TITLE_MIN_W && f.title_w < TITLE_MAX_W);
        let wide = fit(&ctx, 1600.0 + WINDOW_CONTROLS_W);
        assert!(wide.full_logo && wide.title_w > f.title_w, "the name gets its room back");
    }
}

#[cfg(test)]
mod stale_tests {
    use super::*;

    #[test]
    fn the_dot_goes_on_stale_tabs_other_than_the_one_on_show() {
        let both = StaleTabs { simulate: true, analyze: true };
        assert_eq!(both.modes(Mode::Build), [Mode::Simulate, Mode::Analyze]);
        assert_eq!(both.modes(Mode::Simulate), [Mode::Analyze]);
        assert!(StaleTabs::default().modes(Mode::Build).is_empty());
    }
}
