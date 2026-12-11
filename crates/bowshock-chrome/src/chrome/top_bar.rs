//! The top bar (design/components/Navigation, BuilderScreen): logo and name, the File / Edit / View menu labels, the rocket's
//! title (the one place to rename it) with its dirty marker, undo and redo, the Build / Simulate / Analyze switch in the centre, the
//! Preferences button and the one Run control. The theme and the units are set in Preferences only.
//!
//! Beside the logo, the **pre-alpha** chip says the predictions are to be checked independently (its tooltip; a click opens
//! Preferences > About); while a newer release is known, an **Update** chip sits before undo and opens the same page.
//!
//! The Run control is the same button on every screen and the Simulate tab only navigates: *Run* flies every flight in the
//! background (F5); its caret appears only when there is a choice to make (two or more flights or configurations); in Analyze,
//! which computes by itself, it is a quiet secondary button reading *Run flights* and has no caret; with nothing to fly it is
//! disabled and says why.

use iced::widget::{canvas, container, row, stack, text, text_input, Space};
use iced::{Background, Center, Color, Element, Fill, Theme, Widget};

use super::menu_bar::{self, BAR_PAD, BAR_SPACING, LOGO_W, RULE_W};
use super::Message;
use crate::prefs::about;
use bowshock_app_core::document::{EXTENSION, UNTITLED};
use bowshock_app_core::menu::PrefsSection;
use bowshock_app_core::update::{self, UpdateStatus};
use bowshock_app_core::{Ctx, Mode, Request};
use bowshock_ui::logo;
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{CONTROL_H, SPACE_1, SPACE_2, TEXT_BODY, TEXT_LABEL, TOPBAR_H};
use bowshock_ui::widgets::button::{button, icon_button, Weight};
use bowshock_ui::widgets::glyph::Mark;
use bowshock_ui::widgets::segmented::segmented;

/// Undo's shortcut as the platform writes it.
const UNDO_TIP: &str = if cfg!(target_os = "macos") { "⌘Z" } else { "Ctrl+Z" };
/// Redo's shortcut as the platform writes it.
const REDO_TIP: &str = if cfg!(target_os = "macos") { "⇧⌘Z" } else { "Ctrl+Shift+Z" };

/// The bar.
pub fn top_bar(ctx: &Ctx) -> Element<'_, Message> {
    let mark = row![canvas(logo::Mark).width(20).height(20), text("BOWSHOCK").font(SANS_SEMIBOLD).size(TEXT_BODY)].spacing(SPACE_2).align_y(Center);
    // The pre-alpha chip is part of the logo's fixed width, so the menu labels sit where the open menu's overlay redraws them.
    let logo = container(row![mark, stage_chip()].spacing(SPACE_2 + 2.0).align_y(Center)).width(LOGO_W);

    let dirty: Element<'_, Message> = if ctx.doc.is_dirty() {
        container(Space::new())
            .width(7)
            .height(7)
            .style(|t: &Theme| container::Style { background: Some(Background::Color(theme::tokens(t).accent)), ..container::Style::default() })
            .boxed()
    } else {
        Space::new().width(7).boxed()
    };
    let title = row![title_field(ctx), file_name(ctx), dirty].spacing(SPACE_1 + 2.0).align_y(Center);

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
    let modes = segmented(&mode_list, ctx.mode, |mode| Message::Request(Request::Mode(mode)));

    let simulate = run_control(ctx);

    // The two sides take equal shares of the bar, whatever they hold, so the mode switch sits on the window's centre line. Undo
    // and redo sit on the right, where there is room, so the title never pushes them out of the left half.
    let left = row![logo, rule(), menu_bar::labels(ctx.menu), rule(), title].spacing(BAR_SPACING).align_y(Center);
    let right = row![update_chip(ctx), undo, redo, rule(), prefs_button(), simulate].spacing(BAR_SPACING).align_y(Center);
    container(
        row![container(left).width(Fill).clip(true), modes, container(right).width(Fill).align_right(Fill)]
            .spacing(BAR_SPACING)
            .padding([0.0, BAR_PAD])
            .align_y(Center),
    )
    .height(TOPBAR_H)
    .center_y(TOPBAR_H)
    .style(theme::bar)
    .boxed()
}

/// Widest and narrowest the title field gets, px: it fits its text between them.
const TITLE_MAX_W: f32 = 300.0;
const TITLE_MIN_W: f32 = 84.0;
/// Advance of one character of the title's mono 13 px text, and the field's side padding, px.
const TITLE_CHAR_W: f32 = 7.9;
const TITLE_PAD: f32 = 8.0;

/// The rocket's name as an inline field: the one place to rename it (the inspector shows it, it does not edit it). Typing is one
/// undo step; an empty name shows the file's name (or `untitled`) as its placeholder. The field is as wide as its text, so a long
/// name is never clipped to a few letters.
fn title_field<'a>(ctx: &'a Ctx) -> Element<'a, Message> {
    let name = ctx.doc.rocket().name.as_str();
    let placeholder: &'a str = ctx.doc.path().and_then(|p| p.file_stem()).and_then(|s| s.to_str()).unwrap_or(UNTITLED);
    let chars = if name.is_empty() { placeholder.chars().count() } else { name.chars().count() };
    let width = (chars as f32 * TITLE_CHAR_W + 2.0 * TITLE_PAD + 6.0).clamp(TITLE_MIN_W, TITLE_MAX_W);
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

/// The saved file's name after the title (`.bowshock` when the title is the file's name), faint; nothing for an unsaved document.
fn file_name<'a>(ctx: &'a Ctx) -> Element<'a, Message> {
    let Some(path) = ctx.doc.path() else { return Space::new().boxed() };
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = &ctx.doc.rocket().name;
    let label = if name.is_empty() || *name == stem { format!(".{EXTENSION}") } else { format!("{stem}.{EXTENSION}") };
    text(label).font(MONO).size(TEXT_BODY).style(theme::faint).wrapping(iced::widget::text::Wrapping::None).boxed()
}

/// The one Run control (see the module's notes): `Run` and its caret in Build and Simulate, `Run flights` in Analyze.
fn run_control<'a>(ctx: &'a Ctx) -> Element<'a, Message> {
    let weight = if ctx.mode == Mode::Analyze { Weight::Secondary } else { Weight::Primary };
    let label = if ctx.mode == Mode::Analyze { "Run flights" } else { "Run" };
    let blocked = ctx.physics.cannot_fly(ctx.doc.rocket());
    let nothing_to_fly = blocked.is_some();
    let run: Element<'a, Message> = if ctx.run_pending() {
        button("Running…", weight).icon(Mark::Play).key("F5").disabled("Flights are flying").into()
    } else if ctx.assembly_doc.is_some() {
        button(label, weight).icon(Mark::Play).key("F5").disabled(bowshock_app_core::document::NO_FLIGHTS).into()
    } else if let Some(why) = blocked {
        button(label, weight).icon(Mark::Play).key("F5").disabled(why).into()
    } else {
        button(label, weight).icon(Mark::Play).key("F5").tooltip("Fly every flight").on_press(Message::Request(Request::Run)).into()
    };
    let caret_wanted = ctx.mode != Mode::Analyze && !nothing_to_fly && ctx.assembly_doc.is_none() && !ctx.run_pending() && super::run_menu_wanted(ctx);
    if !caret_wanted {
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

/// A small outlined label that is a button: `pick` is its colour; a click opens Preferences > About.
fn chip<'a>(label: String, pick: fn(&bowshock_ui::tokens::Tokens) -> Color) -> Element<'a, Message> {
    let body = container(text(label).font(SANS_SEMIBOLD).size(TEXT_LABEL)).padding([1.0, SPACE_1 + 2.0]).style(theme::outlined(pick));
    iced::widget::button(body).padding(0).style(theme::ghost).on_press(Message::Request(Request::PrefsOpen(PrefsSection::About))).boxed()
}

/// The pre-alpha chip and its tooltip (see the module's notes).
fn stage_chip<'a>() -> Element<'a, Message> {
    let tip = container(text(about::VERIFY_NOTE).size(TEXT_LABEL + 1.0)).width(320).padding([SPACE_1, SPACE_2]).style(theme::tooltip);
    iced::widget::tooltip(chip(update::STAGE.to_uppercase(), |t| t.warn), tip).position(iced::widget::tooltip::Position::Bottom).boxed()
}

/// `Update` while a newer release is known, else nothing.
fn update_chip(ctx: &Ctx) -> Element<'_, Message> {
    match &ctx.update {
        UpdateStatus::Available { version, .. } => chip(format!("UPDATE {version}"), |t| t.accent),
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
