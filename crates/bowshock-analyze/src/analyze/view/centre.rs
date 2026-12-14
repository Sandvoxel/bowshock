//! The centre: the bar of the plots' tools, the linked plots, the landing map and the table.

use std::time::Instant;

use iced::widget::text::{Ellipsis, Wrapping};
use iced::widget::{button, column, container, responsive, row, scrollable, text, tooltip, Space};
use iced::{alignment, Background, Border, Element, Fill, Length, Theme, Widget};

use crate::analyze::plots::{Built, LegendRun};
use crate::analyze::{Message, State};
use bowshock_app_core::aero::{Analysis, Output};
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO, SANS, SANS_SEMIBOLD};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::empty::empty;
use bowshock_ui::widgets::field::rule;
use bowshock_ui::widgets::glyph::Tone;
use bowshock_ui::widgets::ground_track::GroundTrackView;
use bowshock_ui::widgets::plot::{self, PlotView, Readout, SeriesColor};
use bowshock_ui::widgets::tip::Tip;

const NO_PARTS: &str = "the rocket has no parts";

/// What the Flutter analysis is, said once behind its `i`.
const FLUTTER_ABOUT: &str = "Martin (NACA TN 4197) bending–torsion estimate, preliminary-design accuracy. The flutter speed of each fin set comes from its planform, thickness and the shear modulus of its stock, in the air at every moment of the flight up to apogee, and is set against the rocket's speed; the lowest ratio decides. The fin root is taken as clamped, as for a glued or through-the-wall fin; a tab earns no credit.";
/// What the Altitude analysis is, said once behind its `i`.
const ALTITUDE_ABOUT: &str = "The same rocket at 0, 3, 6, 9 and 12 km above sea level in the standard atmosphere, and at the launch site of the selected flight when its air differs (dashed). Only the Reynolds number changes between the curves: thinner air has a lower Reynolds number at the same Mach number, so on a smooth finish skin friction, and with it Cd, is higher aloft (a rough finish is limited by its roughness, not by the Reynolds number, and stays nearly flat), while the wave drag, the normal force slope and the centre of pressure are Mach effects and barely move. Power-on Cd has the first stage's motor burning at its average thrust (Moore and Hymer's jet base-drag correlation) and is drawn when that motor is known. Export > CSV writes the Mach × altitude table: Cd power-off and power-on, CNα and the CP station, a column per altitude.";
/// What the Monte Carlo varies, said once behind its `i`.
const DISPERSION_ABOUT: &str =
    "Each run flies the rocket with its inputs varied at random by one-sigma spreads: wind 1 m/s and 10°, rail tilt 1°, thrust 3 %, dry mass 2 %, plus the aerodynamic model-form uncertainty (drag, normal force and centre of pressure, measured against wind-tunnel and flight data). The thrust is varied about 2.7 % less than the certified impulse, what repeat tests of production motors delivered, so the runs centre a little below the single flight, which flies the certified impulse.";

/// `just now`, `12 s ago`, `3 min ago`.
fn ago(at: Instant) -> String {
    let s = at.elapsed().as_secs();
    match s {
        0..=4 => "just now".to_string(),
        5..=59 => format!("{s} s ago"),
        _ => format!("{} min ago", s / 60),
    }
}

fn framed<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    container(content).width(Fill).height(Fill).style(theme::ground).boxed()
}

fn centred<'a>(message: &'static str) -> Element<'a, Message> {
    container(text(message).size(TEXT_BODY).style(theme::muted)).center(Fill).boxed()
}

fn no_data(analysis: Analysis) -> &'static str {
    match analysis {
        Analysis::Flutter => "No Flutter data",
        Analysis::Dispersion => "No dispersion data",
        _ => "No data",
    }
}

pub(super) fn centre<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    if state.analysis == Analysis::Optimize {
        return state.optimize.centre(ctx);
    }
    // Nothing to analyse: one message and the one way out. The method, conditions and exports have nothing to act on.
    if let Some(why) = &state.error {
        let message = format!("Cannot analyse: {why}");
        let block = empty(message).action("Go to Build", Message::GoToBuild);
        return if why == NO_PARTS { block.into() } else { block.tone(Tone::Err).into() };
    }
    #[cfg(feature = "cfd")]
    if let Some(solving) = crate::analyze::solve_view::centre(state, ctx) {
        return solving;
    }
    #[cfg(feature = "cfd")]
    if let Some(flow) = crate::analyze::flow_view::centre(state, ctx) {
        return flow;
    }
    let (Some(out), Some(built)) = (state.output(), state.built.as_ref()) else {
        return centred("Solving…");
    };
    let body: Element<'a, Message> = if (state.show_table && state.table.as_ref().is_some_and(|t| t.rows.is_empty()))
        || (!state.show_table && built.legend.runs.iter().all(|r| r.no_data || !r.visible))
    {
        centred(no_data(out.analysis))
    } else if state.show_table {
        container(framed(table(state))).padding([0.0, SPACE_3]).height(Fill).boxed()
    } else if out.analysis == Analysis::Dispersion {
        dispersion(state, built)
    } else {
        container(PlotView::new(&built.group, &state.plot).selection_chip(true).readout(Readout::Off).last_x_labels_only(true).element().map(Message::Plot))
            .width(Fill)
            .height(Fill)
            .boxed()
    };
    column![bar(state, out, built), body].height(Fill).boxed()
}

/// The wrapping result legend: config swatches (click to toggle visibility), dashed overlay, and Flutter style key.
fn legend_strip<'a>(built: &'a Built, analysis: Analysis, plots: bool) -> Element<'a, Message> {
    let legend = &built.legend;
    let multi = legend.runs.len() > 1;
    let visible_count = legend.runs.iter().filter(|r| r.visible).count();
    let any_hidden = visible_count < legend.runs.len();
    let mut items: Vec<Element<'a, Message>> = Vec::new();
    for run in &legend.runs {
        items.push(legend_chip(run, multi, any_hidden, visible_count == 1 && run.visible));
    }
    if multi && any_hidden {
        items.push(push("Show all", Weight::Ghost).small().on_press(Message::ShowAllConfigs).into());
    }
    if plots {
        if let Some(label) = &legend.overlay {
            items.push(dashed_entry(label.as_str()));
        }
        let has_data = legend.runs.iter().any(|r| r.visible && !r.no_data);
        if let Some(hint) = legend.style_hint.filter(|_| has_data) {
            items.push(text(hint).font(MONO).size(TEXT_LABEL).wrapping(Wrapping::None).ellipsis(Ellipsis::End).style(theme::faint).boxed());
        } else if analysis == Analysis::Flutter && !multi && has_data {
            items.push(flutter_single_key());
        }
    }
    container(row(items).width(Fill).spacing(SPACE_1 + 2.0).align_y(alignment::Vertical::Center).wrap().vertical_spacing(SPACE_1))
        .padding(iced::Padding { left: SPACE_3, right: SPACE_3, bottom: SPACE_1, ..iced::Padding::ZERO })
        .width(Fill)
        .boxed()
}

fn legend_chip<'a>(run: &'a LegendRun, interactive: bool, any_hidden: bool, last_visible: bool) -> Element<'a, Message> {
    let (color, visible, active) = (run.color, run.visible, run.active);
    let dimmed = !visible;
    let swatch = container(Space::new()).width(8).height(8).style(move |theme: &Theme| {
        let c = color.resolve(theme::tokens(theme));
        let c = if dimmed || run.no_data { c.scale_alpha(0.3) } else { c };
        container::Style { background: Some(c.into()), ..container::Style::default() }
    });
    let name = text(run.label.as_str())
        .size(TEXT_LABEL)
        .font(if active || (visible && any_hidden) { SANS_SEMIBOLD } else { SANS })
        .wrapping(Wrapping::None)
        .ellipsis(Ellipsis::End)
        .style(if dimmed {
            theme::faint
        } else if active || any_hidden {
            theme::ink
        } else {
            theme::muted
        });
    let mut parts: Vec<Element<'a, Message>> = vec![swatch.boxed(), name.boxed()];
    if run.no_data {
        parts.push(text("No data").size(TEXT_LABEL).wrapping(Wrapping::None).style(theme::faint).boxed());
    }
    if active && interactive {
        let pip = container(Space::new()).width(4).height(4).style(move |theme: &Theme| {
            let c = theme::tokens(theme).accent;
            let c = if dimmed { c.scale_alpha(0.35) } else { c };
            container::Style { background: Some(c.into()), ..container::Style::default() }
        });
        parts.push(pip.boxed());
    }
    let content = row(parts).spacing(SPACE_1 + 2.0).align_y(alignment::Vertical::Center);
    let tip = if !interactive {
        run.full_name.clone()
    } else if !visible {
        format!("{} (hidden) · click to show", run.full_name)
    } else if last_visible {
        format!("Showing only {} · click to show all", run.full_name)
    } else if active {
        format!("{} (active) · click to hide", run.full_name)
    } else {
        format!("{} · click to hide", run.full_name)
    };
    let bubble = container(text(tip).size(TEXT_LABEL)).width(320).padding([SPACE_1, SPACE_2]).style(theme::tooltip);
    if !interactive {
        return tooltip(content, bubble).position(tooltip::Position::Bottom).gap(SPACE_1).boxed();
    }
    let btn = button(content).padding([2.0, 5.0]).on_press(Message::ToggleConfig(run.id)).style(move |theme: &Theme, status| {
        let t = theme::tokens(theme);
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, border) = if last_visible {
            (Some(Background::Color(t.bg_300)), theme::frame(t.accent))
        } else if visible && (active || any_hidden) {
            (Some(Background::Color(if hovered { t.bg_400 } else { t.bg_300 })), theme::frame(t.line_200))
        } else if hovered {
            (Some(Background::Color(t.bg_400)), Border::default())
        } else {
            (None, Border::default())
        };
        button::Style { background: bg, text_color: t.ink, border, ..button::Style::default() }
    });
    tooltip(btn, bubble).position(tooltip::Position::Bottom).gap(SPACE_1).boxed()
}

fn dashed_entry<'a>(label: &'a str) -> Element<'a, Message> {
    let dash = || {
        container(Space::new()).width(4).height(2).style(|theme: &Theme| container::Style {
            background: Some(SeriesColor::Muted.resolve(theme::tokens(theme)).into()),
            ..container::Style::default()
        })
    };
    let sample = row![dash(), dash()].spacing(2).align_y(alignment::Vertical::Center);
    row![sample, text(label).size(TEXT_LABEL).wrapping(Wrapping::None).ellipsis(Ellipsis::End).style(theme::muted)]
        .spacing(SPACE_1 + 2.0)
        .align_y(alignment::Vertical::Center)
        .boxed()
}

fn flutter_single_key<'a>() -> Element<'a, Message> {
    let bar = |color: SeriesColor| {
        container(Space::new())
            .width(8)
            .height(2)
            .style(move |theme: &Theme| container::Style { background: Some(color.resolve(theme::tokens(theme)).into()), ..container::Style::default() })
    };
    row![
        bar(SeriesColor::Ok),
        text("flutter").font(MONO).size(TEXT_LABEL).wrapping(Wrapping::None).style(theme::faint),
        text("·").font(MONO).size(TEXT_LABEL).wrapping(Wrapping::None).style(theme::faint),
        bar(SeriesColor::Ink),
        text("speed").font(MONO).size(TEXT_LABEL).wrapping(Wrapping::None).style(theme::faint),
    ]
    .spacing(SPACE_1)
    .align_y(alignment::Vertical::Center)
    .boxed()
}

/// The bar over the plots, the tools of the plots and the only words about them: what the analysis is (behind an `i`), the zoom
/// breadcrumb while zoomed, what the shading is, the CP and CG overlay, `Export` and the `?` with what the keys do.
fn bar<'a>(state: &'a State, out: &'a Output, built: &'a Built) -> Element<'a, Message> {
    let fill = |t: iced::widget::Text<'a>| t.size(TEXT_LABEL).width(Fill).wrapping(Wrapping::None).ellipsis(Ellipsis::End).boxed();
    let about = match out.analysis {
        Analysis::Flutter => Some(("how this is estimated", "flutter_about", FLUTTER_ABOUT)),
        Analysis::Dispersion => Some(("what varies", "dispersion_about", DISPERSION_ABOUT)),
        Analysis::Altitude => Some(("what changes with altitude", "altitude_about", ALTITUDE_ABOUT)),
        _ => None,
    };
    let beyond = built.beyond.as_ref().filter(|_| !state.show_table);

    // The wrapping legend owns its row; secondary details clip before they can push Export or `?` away.
    let mut flex: Vec<Element<'a, Message>> = Vec::new();
    if let Some((label, key, paragraph)) = about {
        flex.push(state.infos.view(key, paragraph, Message::Info));
        flex.push(fill(text(label).style(theme::muted)));
    }
    if !state.output_is_current() && matches!(out.analysis, Analysis::Aerodynamics | Analysis::Drag | Analysis::Stability) {
        flex.push(fill(text(format!("Previous result · {}", out.method.name())).style(theme::muted)));
    }
    // The zoom breadcrumb is there only while zoomed: the full range is what the axis already says.
    if !state.show_table && state.plot.is_zoomed() {
        flex.push(plot::header_parts(&built.group, &state.plot, true).0.map(Message::Plot).boxed());
    }
    if let Some(beyond) = beyond {
        flex.push(fill(text(beyond.as_str()).font(MONO).style(theme::faint).align_x(alignment::Horizontal::Right)));
    }
    if state.omitted > 0 {
        let kind = if out.analysis == Analysis::Dispersion { "flights" } else { "configurations" };
        flex.push(chip(Severity::Info, format!("Showing {} of {} {kind}", out.runs.len(), out.runs.len() + state.omitted)).into());
    }
    if let Some(note) = &state.skipped_note {
        flex.push(chip(Severity::Warn, note.as_str()).into());
    }

    let mut cells: Vec<Element<'a, Message>> = vec![container(row(flex).spacing(SPACE_3).align_y(alignment::Vertical::Center)).width(Fill).clip(true).boxed()];
    if !state.output_is_current() {
        cells.insert(0, chip(Severity::Info, "Updating").into());
    }
    if !state.show_table && matches!(out.analysis, Analysis::Aerodynamics | Analysis::Stability) {
        let on = state.show_cpcg;
        let toggle = push("CP · CG", if on { Weight::Secondary } else { Weight::Ghost })
            .small()
            .tooltip(if on { "Hide the CP and CG curves" } else { "Draw the CP and CG curves under the margin plot" })
            .on_press(Message::CpCg(!on));
        cells.push(toggle.into());
    }
    let export = push("Export CSV", Weight::Ghost).small();
    let export: Element<'a, Message> = match state.csv_blocker() {
        Some(why) => export.disabled(why).into(),
        None => export.tooltip("Export the table as CSV").on_press(Message::ExportCsv).into(),
    };
    cells.push(export);
    if !state.show_table {
        cells.push(help_mark(state, out, built));
    }
    column![
        container(row(cells).spacing(SPACE_3).align_y(alignment::Vertical::Center)).padding([SPACE_2, SPACE_3]).width(Fill),
        legend_strip(built, out.analysis, !state.show_table),
    ]
    .boxed()
}

/// The `?`: what the keys and the pointer do on the plots, what the lines are that the panel does not list, and how the numbers
/// were made.
fn help_mark<'a>(state: &State, out: &Output, built: &Built) -> Element<'a, Message> {
    let mut tip = Tip::new("Reading the plots");
    if out.analysis != Analysis::Dispersion {
        tip = tip.body("Move over a plot: the guide line follows, and the values at that point are in the right panel.");
    }
    tip = tip.body("Drag along the x axis to select a range, Enter zooms to it, Esc steps back, a double-click returns to the full range.");
    for line in &built.help {
        tip = tip.body(line.clone());
    }
    let age = state.computed_at.map_or_else(String::new, ago);
    let took = if out.elapsed.as_millis() < 1000 { format!("{} ms", out.elapsed.as_millis().max(1)) } else { format!("{:.1} s", out.elapsed.as_secs_f64()) };
    if let Some(run) = state.shown_run() {
        tip = tip.line(format!("{} · computed on CPU in {took} · {age}", out.points_text(run)));
    }
    let mark: Element<'a, Message> =
        container(text("?").font(MONO).size(TEXT_LABEL).style(theme::muted)).padding([2.0, SPACE_2]).style(theme::outlined(|t| t.line_200)).boxed();
    tip.over(mark, tooltip::Position::Bottom)
}

fn dispersion<'a>(state: &'a State, built: &'a Built) -> Element<'a, Message> {
    let map: Element<'a, Message> = match &built.ground {
        Some(ground) => {
            framed(GroundTrackView::new(ground, None).ring_labels(false).scale_bar(true).names_on_hover(true).element().map(|_| Message::Ignore).boxed())
        }
        None => Space::new().boxed(),
    };
    let caption = |s: &'static str| -> Element<'a, Message> { container(ui::label(s)).padding([SPACE_2, SPACE_3]).boxed() };
    column![
        caption("LANDING SCATTER · 95 % ELLIPSE · PAD AT CENTRE"),
        container(map).padding([0.0, SPACE_3]).height(Length::FillPortion(3)),
        container(
            PlotView::new(&built.group, &state.plot)
                .selection_chip(true)
                .readout(Readout::Off)
                .names_on_hover(true)
                .last_x_labels_only(true)
                .element()
                .map(Message::Plot)
        )
        .padding([SPACE_2, 0.0])
        .width(Fill)
        .height(Length::FillPortion(2)),
    ]
    .height(Fill)
    .boxed()
}

/// Width in px of a character of the table's 12 px mono text, and the padding each side of a column: roomy while the table fits
/// the centre, tight when it would not (it then scrolls sideways for the rest).
const CHAR_W: f32 = 7.4;
const CELL_PAD: f32 = 8.0;
const CELL_PAD_TIGHT: f32 = 4.0;
/// Room kept at the right of the table for the vertical scroll bar, so the last column is never under it.
const SCROLL_GUTTER: f32 = 12.0;

fn table<'a>(state: &'a State) -> Element<'a, Message> {
    let Some(table) = &state.table else { return Space::new().boxed() };
    // Each column is as wide as its widest cell or heading, padded, so neighbours never touch; numbers are right-aligned under
    // right-aligned headings, the configuration's name on the left.
    let content = move |pad: f32| -> Vec<f32> {
        (0..table.headers.len())
            .map(|c| {
                let longest =
                    table.rows.iter().filter_map(|r| r.get(c)).map(|s| s.chars().count()).chain([table.headers[c].chars().count()]).max().unwrap_or(1);
                longest as f32 * CHAR_W + 2.0 * pad
            })
            .collect()
    };
    responsive(move |size: iced::Size| -> Element<'a, Message> {
        let roomy = content(CELL_PAD);
        let pad = if roomy.iter().sum::<f32>() + SCROLL_GUTTER <= size.width { CELL_PAD } else { CELL_PAD_TIGHT };
        let widths = content(pad);
        let cell = |s: &str, c: usize, header: bool| -> Element<'a, Message> {
            let t = text(s.to_string())
                .font(MONO)
                .size(if header { TEXT_LABEL } else { 12.0 })
                .width(Length::Fixed(widths[c] - 2.0 * pad))
                .wrapping(text::Wrapping::None)
                .align_x(if c == 0 { alignment::Horizontal::Left } else { alignment::Horizontal::Right });
            let t = container(t).padding([0.0, pad]);
            (if header {
                t.style(|theme: &Theme| container::Style { text_color: Some(theme::tokens(theme).ink_faint), ..container::Style::default() })
            } else {
                t
            })
            .boxed()
        };
        let head = row(table.headers.iter().enumerate().map(|(c, h)| cell(h, c, true)).collect::<Vec<_>>()).padding([SPACE_2, 0.0]);
        let rows = column(table.rows.iter().map(|r| row(r.iter().enumerate().map(|(c, s)| cell(s, c, false)).collect::<Vec<_>>()).boxed()).collect::<Vec<_>>())
            .spacing(2)
            .padding(iced::Padding { top: 0.0, right: 0.0, bottom: SPACE_3, left: 0.0 });
        let both = scrollable::Direction::Both {
            vertical: scrollable::Scrollbar::new().width(4).scroller_width(4).margin(1),
            horizontal: scrollable::Scrollbar::new().width(4).scroller_width(4).margin(1),
        };
        let grid = container(column![head, rule(), rows]).padding(iced::Padding { right: SCROLL_GUTTER, ..iced::Padding::ZERO });
        scrollable(grid).direction(both).style(theme::scroll).width(Fill).height(Fill).boxed()
    })
    .boxed()
}
