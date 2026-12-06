//! The status strip (design/components/StatusStrip, ConfigPicker, Staging): CONFIG cell (opens the configuration menu), the PHASE
//! switch right after it on a staged rocket, MASS and the compact stability gauge, then the error and warning chips and a short
//! transient message pinned right. Three values, one home each: CG and CP are the markers on the rocket and in the lanes, their
//! numbers show on hover of the stability cell. Every value comes from the physics cache and is formatted in the app's unit
//! system. An empty rocket shows the CONFIG cell only, and no chip until it has a part.

use std::time::Instant;

use bowshock_model::{Dim, PartId};
use bowshock_sim::from_model::{Balance, Level, Phase};
use iced::widget::text::Wrapping;
use iced::widget::{button, container, row, stack, text, tooltip, Space};
use iced::{Center, Element, Fill, Widget};

use super::{Message as ChromeMessage, State};
use crate::app::{Ctx, Message, Mode};
use bowshock_ui::ui;
use bowshock_ui::theme;
use bowshock_ui::tokens::{text as type_scale, SPACE_1, SPACE_2, SPACE_3, STATUSBAR_H, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::glyph::{self, Mark, Tone};
use bowshock_ui::widgets::issue_chip::{count_label, issue_chip, Issue};
use bowshock_ui::widgets::segmented::segmented;
use bowshock_ui::widgets::status;
use bowshock_ui::widgets::tip::Tip;

/// Labels of the phase entries (Full stack, then one per upper stage).
const STAGE_LABELS: [&str; 6] = ["Stage 1", "Stage 2", "Stage 3", "Stage 4", "Stage 5", "Stage 6"];

/// The strip. It measures its own width so the transient message takes only what the cells and the chips leave.
pub fn status_strip<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    iced::widget::responsive(move |size| strip(state, ctx, size.width)).width(Fill).height(STATUSBAR_H).boxed()
}

fn strip<'a>(state: &'a State, ctx: &'a Ctx, width: f32) -> Element<'a, Message> {
    let rocket = ctx.doc.rocket();
    let units = ctx.units;
    let shown = ctx.shown();
    let balance = shown.now.as_ref();

    let name = rocket.configuration_name(rocket.active_config_id()).unwrap_or_default();
    // What the CONFIG cell takes beyond the 150 px `CONFIG_W` counts for it (a staged configuration's name is long).
    let config_w = (name.chars().count() as f32 * 8.0 + 110.0).max(CONFIG_W);
    let mut cells: Vec<Element<'a, Message>> = vec![config_cell(name, state.menu_is_config())];
    let mut used = config_w;

    // The phase switch has one place: right after CONFIG, on every staged rocket, whatever is selected.
    if ctx.physics.is_staged() {
        cells.push(phase_cell(ctx));
        used += PHASE_W;
    }

    // While a drag changes a value, that readout is semibold until the release (StatusStrip), with its change from the
    // committed value after it (`MASS 862.3 g (+10.6)`).
    let changing = ctx.changing();
    let live_now = changing.mass || changing.margin;
    if let Some(b) = balance {
        let delta = |f: fn(&Balance) -> f64, q: Quantity| -> Option<String> {
            let was = shown.committed?;
            let d = f(b) - f(&was);
            // Deltas drop their unit (the readout beside them carries it), to keep the strip short.
            let text = ui::bare(d, q, units);
            if !text.chars().any(|c| c.is_ascii_digit() && c != '0') {
                None
            } else if d > 0.0 {
                Some(format!("+{text}"))
            } else {
                Some(text)
            }
        };
        let d_mass = delta(|b| b.mass, Quantity::Mass);
        let d_margin = shown.committed.map(|was| b.margin_cal - was.margin_cal).filter(|d| d.abs() >= 0.005).map(|d| format!("{d:+.2}"));
        let live = |changing: bool, delta: Option<String>| status::Live { changing, delta, color: None };
        cells.push(status::readout_live("MASS", ui::with_unit(b.mass, Quantity::Mass, units), None, live(changing.mass, d_mass)));
        // A margin that is changing takes its stability band's colour as well.
        let bands = rocket.stability_bands();
        let margin = status::Live {
            changing: changing.margin,
            delta: d_margin,
            color: changing.margin.then(|| super::config_picker::margin_color(ctx.tokens(), bands, b.margin_cal)),
        };
        let cell = status::stability_live(ctx.physics.gauge(), &bands.into(), (ctx.mode != Mode::Analyze).then_some(Message::Mode(Mode::Analyze)), margin);
        cells.push(stability_tip(ctx, b).over(cell, tooltip::Position::Top));
        used += MASS_W + STAB_W;
        // Mass and margin are the build's at liftoff: the other screens say so (the numbers follow the document, not the flight
        // or the curve on show there).
        if ctx.mode != Mode::Build {
            cells.push(container(text("at liftoff").font(theme::MONO).size(TEXT_LABEL).style(theme::faint)).padding([0.0, SPACE_3]).center_y(Fill).boxed());
            used += LIFTOFF_W;
        }
    }

    let mut trailing: Vec<Element<'a, Message>> = Vec::new();
    let chips = chips(ctx);
    let chips_w: f32 = chips.iter().map(|(w, _)| w + SPACE_2).sum();
    // The transient message takes only the room the cells and the chips leave: it is cut to fit, and dropped when even a few words
    // do not fit, so it can never push a chip off the strip's end. A value under a drag needs the room for its deltas.
    let room = ((width - used - chips_w - 24.0) / NOTICE_CHAR_W).floor().max(0.0) as usize;
    let notice = ctx.notice.as_ref().filter(|(_, until)| Instant::now() < *until);
    if let Some((message, _)) = notice.filter(|_| !live_now && room >= NOTICE_MIN) {
        let tone: fn(&bowshock_ui::tokens::Tokens) -> iced::Color = if is_failure(message) { |t| t.err } else { |t| t.ok };
        trailing.push(single_line(message, NOTICE_MAX.min(room), TEXT_BODY, false, theme::colored(tone)));
    }
    trailing.extend(chips.into_iter().map(|(_, chip)| chip));
    status::strip(cells, trailing)
}

/// What the hover on the stability cell says: the margin, and the CG and CP whose markers the rocket and the lanes already draw,
/// so their numbers live here and nowhere else on the strip.
fn stability_tip(ctx: &Ctx, b: &Balance) -> Tip {
    let units = ctx.units;
    let basis = match ctx.physics.phase() {
        Phase::UpperFrom(k) if k > 1 => format!("{} and above, at liftoff", STAGE_LABELS[(k - 1).min(STAGE_LABELS.len() - 1)]),
        _ => "Whole rocket at liftoff".to_string(),
    };
    // A CP beyond the nose or the tail is a fault (the chip says so), not a position: no number.
    let cp = if b.cp < 0.0 || b.cp > b.length { "outside the rocket".to_string() } else { ui::with_unit(b.cp, Quantity::Length, units) };
    let mut tip = Tip::new("Stability")
        .row("Margin", format!("{:.2} cal", b.margin_cal))
        .row("CG", ui::with_unit(b.cg, Quantity::Length, units))
        .row("CP", cp)
        .line(basis);
    if ctx.mode != Mode::Analyze {
        tip = tip.line("Click to open Analyze");
    }
    tip
}

/// The error and warning chips with the width each needs (they never wrap), then the neutral chip of an OpenRocket import's notes.
/// Hovering a chip lists its issues; pressing it selects the first cause that has a part (the screen goes to Build for it). A
/// rocket with no parts has no issue to show: the empty screens say what to do, and the strip does not call a new rocket an error.
pub(super) fn chips<'a>(ctx: &'a Ctx) -> Vec<(f32, Element<'a, Message>)> {
    let width_of = |label: &str| 36.0 + label.chars().count() as f32 * 6.8;
    let mut out: Vec<(f32, Element<'a, Message>)> = Vec::new();
    if !ctx.doc.rocket().parts().is_empty() && ctx.physics.worst() != Level::Ok {
        let issues: Vec<Issue<(PartId, Option<Dim>)>> = ctx
            .physics
            .issues()
            .map(|w| {
                let severity = if w.level == Level::Err { Severity::Err } else { Severity::Warn };
                let issue = Issue::new(severity, w.message.clone());
                match w.part {
                    Some(part) => issue.cause((part, w.field)),
                    None => issue,
                }
            })
            .collect();
        for severity in [Severity::Err, Severity::Warn] {
            let count = issues.iter().filter(|i| i.severity == severity).count();
            if let Some(chip) = issue_chip(severity, &issues, |(part, field)| Message::Chrome(ChromeMessage::SelectIssue(Some(part), field))) {
                let w = width_of(&count_label(severity, count));
                out.push((w, container(chip).width(w).boxed()));
            }
        }
    }
    let notes = ctx.import_notes.len();
    if notes > 0 {
        let label = format!("{notes} import note{}", if notes == 1 { "" } else { "s" });
        let w = width_of(&label);
        let chip: Element<'a, Message> = chip(Severity::Info, label).on_press(Message::Chrome(ChromeMessage::ToggleIssues)).into();
        out.push((w, container(chip).width(w).boxed()));
    }
    out
}

/// Whether a transient message reports a failure (it is drawn in the error colour, not the success one).
fn is_failure(message: &str) -> bool {
    let lower = message.to_lowercase();
    ["cannot", "could not", "failed", "not saved", "stopped", "unreachable", "not loadable", "error"].iter().any(|w| lower.contains(w))
}

/// `PHASE  [Full stack | Stage 2 …]`: what is flying (Staging).
fn phase_cell<'a>(ctx: &'a Ctx) -> Element<'a, Message> {
    let mut options: Vec<(Phase, &str)> = vec![(Phase::Full, "Full stack")];
    for stage in ctx.physics.stages().iter().skip(1) {
        options.push((Phase::UpperFrom(stage.index), STAGE_LABELS[(stage.index - 1).min(STAGE_LABELS.len() - 1)]));
    }
    let switch = segmented(&options, ctx.physics.phase(), |p| Message::Chrome(ChromeMessage::Phase(p)));
    status::cell(row![ui::label("PHASE"), switch].spacing(SPACE_2).align_y(Center).boxed(), None)
}

/// The CONFIG cell: `CONFIG H128W ▴`, like [`status::config`] but owning its name (the name is computed, not stored). The caret
/// points up because the menu opens upward.
fn config_cell<'a>(name: String, open: bool) -> Element<'a, Message> {
    let tone = if open { Tone::Accent } else { Tone::Muted };
    // The kit's cell is at least 150 px wide with the caret at its right edge. It keeps that width while its menu is open (the
    // menu is as wide as the bin on its own) so that opening it never squeezes the cells and the warnings chip beside it.
    let natural = name.chars().count() as f32 * 8.0 + 110.0;
    let width = natural.max(150.0);
    let content = row![
        ui::label("CONFIG"),
        text(name).font(theme::MONO).size(type_scale::NUM_BODY.size).wrapping(Wrapping::None).style(theme::ink),
        Space::new().width(Fill),
        glyph::icon(Mark::CaretUp, tone, 10.0)
    ]
    .spacing(SPACE_2)
    .align_y(Center);
    let body = container(content).padding([0.0, SPACE_3]).width(width).height(Fill).center_y(Fill);
    let press = Message::Chrome(ChromeMessage::ToggleConfigMenu);
    let cell: Element<'a, Message> = if open {
        let held = button(body).padding(0).height(Fill).on_press(press).style(|t: &iced::Theme, _| button::Style {
            background: Some(iced::Background::Color(theme::tokens(t).bg_300)),
            text_color: theme::tokens(t).ink,
            ..button::Style::default()
        });
        let edge = container(Space::new())
            .width(Fill)
            .height(2)
            .style(|t: &iced::Theme| container::Style { background: Some(iced::Background::Color(theme::tokens(t).accent)), ..container::Style::default() });
        stack![held, edge].boxed()
    } else {
        button(body).padding(0).height(Fill).style(theme::ghost).on_press(press).boxed()
    };
    row![cell, container(Space::new()).width(1).height(Fill).style(theme::hairline)].height(Fill).boxed()
}

/// Longest notice shown before it is cut with an ellipsis (characters).
const NOTICE_MAX: usize = 44;
/// Fewest characters of a notice worth showing; with less room than that it is left out.
const NOTICE_MIN: usize = 10;
/// Average advance of the notice's 13 px sans text, px (on the generous side, so the estimate errs towards cutting).
const NOTICE_CHAR_W: f32 = 7.2;
/// Widths of the cells the notice shares the strip with, px (generous: the notice gives way before it would touch them).
const CONFIG_W: f32 = 150.0;
const PHASE_W: f32 = 240.0;
const MASS_W: f32 = 170.0;
const STAB_W: f32 = 230.0;
const LIFTOFF_W: f32 = 90.0;

/// `full` on one line, cut to `max` characters with an ellipsis; the cut text has a tooltip with all of it. Never wraps, so the
/// strip keeps its height.
fn single_line<'a>(full: &str, max: usize, size: f32, mono: bool, style: impl Fn(&iced::Theme) -> text::Style + 'a) -> Element<'a, Message> {
    let cut = full.chars().count() > max;
    let shown: String = if cut { full.chars().take(max.saturating_sub(1)).collect::<String>().trim_end().to_string() + "…" } else { full.to_string() };
    let mut line = text(shown).size(size).wrapping(Wrapping::None).style(style);
    if mono {
        line = line.font(theme::MONO);
    }
    if !cut {
        return line.boxed();
    }
    let bubble = container(text(full.to_string()).size(TEXT_BODY)).padding([SPACE_1, SPACE_2]).style(|t: &iced::Theme| theme::tooltip(t));
    tooltip(line, bubble).position(tooltip::Position::Top).gap(SPACE_1).boxed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_are_told_from_confirmations() {
        for failure in ["Cannot fly: the rocket has no parts", "Could not save x: disk full", "Export failed: no space", "CFD solve stopped: x"] {
            assert!(is_failure(failure), "{failure}");
        }
        for fine in ["Saved hpr.bowshock", "Undid add body tube", "Wrote /tmp/x.csv"] {
            assert!(!is_failure(fine), "{fine}");
        }
    }
}
