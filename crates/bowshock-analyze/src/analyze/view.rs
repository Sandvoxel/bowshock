//! Drawing of the Analyze screen: the left panel (analyses and their view, method, conditions), the centre (a bar of the plots'
//! tools, the linked plots, the landing map, the table) and the right panel (values at the cursor, an accordion).
//!
//! One home for each thing: the numbers are the right panel's (the plots carry none), its rows are the legend, the view switch
//! (Plots, Table) sits under the analyses it changes, exports are one menu, comparisons one menu, and what a screen has to say once
//! (a rocket with nothing to analyse, what the keys do) is said once.

use std::time::Instant;

use iced::widget::{button, column, container, popover, responsive, row, scrollable, text, tooltip, Space};
use iced::{alignment, Element, Fill, Length, Theme, Widget};

use super::import::Source;
use super::plots::Built;
use super::readout::{Row, Tag};
use super::{MachField, Message, State};
use bowshock_app_core::aero::{Analysis, FinishChoice, Method, Output};
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{BIN_W, CONTROL_H, RAIL_W, RIGHT_PANEL_W, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::accordion;
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::empty::empty;
use bowshock_ui::widgets::field::{self, rule};
use bowshock_ui::widgets::glyph::Tone;
use bowshock_ui::widgets::ground_track::GroundTrackView;
use bowshock_ui::widgets::plot::{self, PlotView, Readout, SeriesColor};
use bowshock_ui::widgets::segmented::{segmented_dense_tips, Dense};
use bowshock_ui::widgets::tip::Tip;
use bowshock_ui::widgets::unit_input::unit_input;

/// Width of the label column of the Conditions rows (wider than the inspector's: "Angle of attack" must fit).
const LABEL_W: f32 = 112.0;
/// Height of an analyses list row.
const ROW_H: f32 = 36.0;
/// Width of an open menu (`Export`, `Compare`).
const MENU_W: f32 = 232.0;
/// A value longer than this many characters is set under its label, wrapped, instead of beside it.
const LONG_VALUE: usize = 16;

static FINISHES: [FinishChoice; 6] = FinishChoice::ALL;

/// A finish select entry: the choice it makes and the words it shows (equal when the choice is).
#[derive(Clone, Debug)]
struct FinishItem(FinishChoice, String);

impl PartialEq for FinishItem {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl std::fmt::Display for FinishItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

#[cfg(feature = "cfd")]
mod cfd;

#[cfg(feature = "cfd")]
const NO_CFD_TABLE: &str = "Solve the CFD table first: choose CFD table";
const NO_PARTS: &str = "the rocket has no parts";

/// What the Flutter analysis is, said once behind its `i`.
const FLUTTER_ABOUT: &str = "Martin (NACA TN 4197) bending–torsion estimate, preliminary-design accuracy. The flutter speed of each fin set comes from its planform, thickness and the shear modulus of its stock, in the air at every moment of the flight up to apogee, and is set against the rocket's speed; the lowest ratio decides. The fin root is taken as clamped, as for a glued or through-the-wall fin; a tab earns no credit.";
/// What the Altitude analysis is, said once behind its `i`.
const ALTITUDE_ABOUT: &str = "The same rocket at 0, 3, 6, 9 and 12 km above sea level in the standard atmosphere, and at the launch site of the selected flight when its air differs (dashed). Only the Reynolds number changes between the curves: thinner air has a lower Reynolds number at the same Mach number, so on a smooth finish skin friction, and with it Cd, is higher aloft (a rough finish is limited by its roughness, not by the Reynolds number, and stays nearly flat), while the wave drag, the normal force slope and the centre of pressure are Mach effects and barely move. Power-on Cd has the first stage's motor burning at its average thrust (Moore and Hymer's jet base-drag correlation) and is drawn when that motor is known. Export > CSV writes the Mach × altitude table: Cd power-off and power-on, CNα and the CP station, a column per altitude.";
/// What the Monte Carlo varies, said once behind its `i`.
const DISPERSION_ABOUT: &str =
    "Each run flies the rocket with its inputs varied at random by one-sigma spreads: wind 1 m/s and 10°, rail tilt 1°, thrust 3 %, dry mass 2 %, plus the aerodynamic model-form uncertainty (drag, normal force and centre of pressure, measured against wind-tunnel and flight data). The thrust is varied about 2.7 % less than the certified impulse, what repeat tests of production motors delivered, so the runs centre a little below the single flight, which flies the certified impulse.";

/// Whether there is nothing to analyse (the rocket cannot be built): the screen says so once and shows nothing else of the analysis.
fn nothing(state: &State) -> bool {
    state.analysis != Analysis::Optimize && state.error.is_some()
}

/// The whole screen.
pub fn screen<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let panel = |content: Element<'a, Message>, width: f32| container(content).width(width).height(Fill).style(theme::panel);
    let mut cells = vec![panel(left(state, ctx), RAIL_W + BIN_W).boxed(), container(centre(state, ctx)).width(Fill).height(Fill).style(plot::surface).boxed()];
    // The values at the cursor have nothing to say before a result and none in the table, where there is no cursor.
    if state.analysis == Analysis::Optimize || (state.readout.is_some() && !state.show_table) {
        cells.push(panel(right(state, ctx), RIGHT_PANEL_W).boxed());
    }
    row(cells).height(Fill).boxed()
}

fn muted<'a>(s: impl text::IntoFragment<'a>, size: f32) -> Element<'a, Message> {
    text(s).size(size).style(theme::muted).boxed()
}

// ---------------------------------------------------------------------------------------------------------------------
// Left
// ---------------------------------------------------------------------------------------------------------------------

fn left<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let head = |title: &'a str, ruled: bool| -> Element<'a, Message> {
        let label = container(ui::label(title)).padding([SPACE_2, SPACE_3]);
        if ruled {
            column![rule(), label].boxed()
        } else {
            label.boxed()
        }
    };
    let padded = |e: Element<'a, Message>| -> Element<'a, Message> { container(e).padding([0.0, SPACE_3]).boxed() };
    let mut body: Vec<Element<'a, Message>> = vec![head("ANALYSES", false), analyses(state)];
    if state.analysis == Analysis::Optimize {
        body.extend([head("OPTIMIZE", true), state.optimize.left(ctx), Space::new().height(SPACE_3).boxed()]);
    } else if !nothing(state) {
        // With nothing to analyse the analyses are all the panel has: no method, no conditions, no views.
        if state.output().is_some() {
            body.push(
                container(view_switch(
                    state,
                    #[cfg(feature = "cfd")]
                    ctx,
                ))
                .padding([SPACE_2, SPACE_3])
                .boxed(),
            );
        }
        if super::has_method(state.analysis, ctx.cfd_enabled()) {
            body.extend([
                head("METHOD", true),
                padded(method(
                    state,
                    #[cfg(feature = "cfd")]
                    ctx,
                )),
            ]);
        }
        // Fin flutter has no conditions: the screen has nothing to ask for.
        if state.analysis != Analysis::Flutter {
            body.extend([head("CONDITIONS", true), padded(conditions(state, ctx))]);
        }
        body.push(Space::new().height(SPACE_3).boxed());
    }
    scrollable(column(body).spacing(SPACE_1)).direction(theme::thin_scrollbar()).style(theme::scroll).width(Fill).height(Fill).boxed()
}

fn analyses(state: &State) -> Element<'_, Message> {
    let rows: Vec<Element<'_, Message>> = Analysis::ALL
        .iter()
        .map(|&a| {
            let active = a == state.analysis;
            let content = row![text(a.name()).size(TEXT_BODY), Space::new().width(Fill), text(a.hint()).font(MONO).size(TEXT_LABEL).style(theme::faint)]
                .align_y(iced::Center);
            let entry = button(content).width(Fill).height(ROW_H).padding([0.0, SPACE_3]).on_press(Message::Select(a)).style(move |theme: &Theme, status| {
                let t = theme::tokens(theme);
                let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: if active {
                        Some(t.bg_300.into())
                    } else if hot {
                        Some(t.bg_400.into())
                    } else {
                        None
                    },
                    text_color: t.ink,
                    border: iced::Border::default(),
                    ..button::Style::default()
                }
            });
            let edge = container(Space::new()).width(2).height(ROW_H).style(theme::underline(active));
            column![row![edge, entry], rule()].boxed()
        })
        .collect();
    column![rule(), column(rows)].boxed()
}

/// What the centre shows of the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Plots,
    Table,
    #[cfg(feature = "cfd")]
    Flow,
}

/// The view switch under the analyses: Plots, Table and, with CFD on, the Flow field of a solved table.
fn view_switch<'a>(state: &'a State, #[cfg(feature = "cfd")] ctx: &Ctx) -> Element<'a, Message> {
    let shown = if state.show_table { Shown::Table } else { Shown::Plots };
    #[cfg(feature = "cfd")]
    let shown = if state.flow.open { Shown::Flow } else { shown };
    #[cfg_attr(not(feature = "cfd"), allow(unused_mut))]
    let mut options = vec![(Shown::Plots, "Plots".to_string(), None), (Shown::Table, "Table".to_string(), None)];
    #[cfg(feature = "cfd")]
    let flow = cfd::flow_reason(state);
    #[cfg(feature = "cfd")]
    if ctx.cfd_enabled() {
        options.push((Shown::Flow, "Flow field".to_string(), flow.map(str::to_string)));
    }
    #[cfg(feature = "cfd")]
    let blocked = flow.is_some();
    segmented_dense_tips(
        options,
        shown,
        move |s| match s {
            Shown::Plots => Message::Table(false),
            Shown::Table => Message::Table(true),
            #[cfg(feature = "cfd")]
            Shown::Flow if blocked => Message::Ignore,
            #[cfg(feature = "cfd")]
            Shown::Flow => Message::Flow(super::flow_view::Msg::Open(true)),
        },
        Dense { height: CONTROL_H, pad: SPACE_3 - 2.0, size: 12.0 },
    )
}

fn bubble<'a>(tip: &'a str) -> Element<'a, Message> {
    container(text(tip).size(TEXT_BODY)).width(260).padding([SPACE_1, SPACE_2]).style(|t: &Theme| theme::tooltip(t)).boxed()
}

/// The methods the analysis offers (the Monte Carlo flies on Extended, or on the CFD table).
pub(crate) fn methods_for(analysis: Analysis, cfd: bool) -> Vec<Method> {
    let mut methods = vec![Method::Barrowman, Method::Extended];
    if analysis == Analysis::Dispersion {
        methods = vec![Method::Extended];
    }
    #[cfg(feature = "cfd")]
    if cfd {
        methods.push(Method::CfdTable);
    }
    #[cfg(not(feature = "cfd"))]
    let _ = cfd;
    methods
}

fn method<'a>(state: &'a State, #[cfg(feature = "cfd")] ctx: &'a Ctx) -> Element<'a, Message> {
    let mut cells: Vec<Element<'_, Message>> = Vec::new();
    #[cfg(feature = "cfd")]
    let methods = methods_for(state.analysis, ctx.cfd_enabled());
    #[cfg(not(feature = "cfd"))]
    let methods = methods_for(state.analysis, false);
    // Barrowman is not a choice of the Monte Carlo: Extended is what it flies on without a table.
    let current = if state.analysis == Analysis::Dispersion && state.method == Method::Barrowman { Method::Extended } else { state.method };
    for (i, m) in methods.iter().copied().enumerate() {
        if i > 0 {
            cells.push(container(Space::new()).width(1).height(CONTROL_H - 2.0).style(theme::hairline).boxed());
        }
        let active = m == current;
        // Every option an equal share of the strip, whichever are offered (CFD table only with CFD on).
        let b = button(text(m.name()).size(TEXT_BODY).width(Fill).align_x(iced::Center))
            .width(Fill)
            .height(CONTROL_H - 4.0)
            .padding([0.0, SPACE_3])
            .style(move |theme: &Theme, status| theme::segment(active)(theme, status))
            .on_press(Message::Method(m));
        let cell = column![b, container(Space::new()).width(Fill).height(2).style(theme::underline(active))].width(Fill);
        cells.push(tooltip(cell, bubble(m.tip())).position(tooltip::Position::Bottom).gap(SPACE_1).boxed());
    }
    let strip = container(row(cells).width(Fill)).width(Fill).padding(1).style(|theme: &Theme| theme::segmented_frame(theme));

    let compare = compare_menu(state, &methods);
    #[cfg(feature = "cfd")]
    let (lines, buttons, tail) = {
        let (lines, mut buttons, tail) = cfd::method_extras(state, ctx);
        buttons.push(compare);
        (lines, buttons, tail)
    };
    #[cfg(not(feature = "cfd"))]
    let buttons = vec![compare];
    let actions = row(buttons).spacing(SPACE_2).align_y(iced::Center);
    let mut col = column![strip].spacing(SPACE_2);
    #[cfg(feature = "cfd")]
    if !lines.is_empty() {
        col = col.push(column(lines).spacing(SPACE_1).boxed());
    }
    col = col.push(actions.boxed());
    #[cfg(feature = "cfd")]
    for element in tail {
        col = col.push(element);
    }
    col.boxed()
}

/// A text button that opens a menu: its caption and a caret.
fn menu_trigger<'a>(caption: String, id: &'static str, on_press: Message) -> Element<'a, Message> {
    let trigger = button(text(format!("{caption} ▾")).size(TEXT_BODY))
        .padding([SPACE_1, SPACE_2])
        .on_press(on_press)
        .style(|theme: &Theme, status| theme::ghost(theme, status));
    container(trigger).id(iced::widget::Id::new(id)).boxed()
}

/// A menu: `trigger` and, while `open`, `items` under it; a press anywhere else closes it.
fn menu<'a>(trigger: Element<'a, Message>, open: bool, items: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let list = open.then(move || container(column(items).spacing(SPACE_1)).width(MENU_W).padding(SPACE_1).style(|t: &Theme| theme::tooltip(t)));
    popover(trigger, list).position(popover::Position::Bottom).gap(SPACE_1).on_close(Message::CloseMenus).boxed()
}

/// One row of a menu: `label`, publishing `message`, or inert with `reason` as its tooltip.
fn menu_item<'a>(label: &'a str, message: Message, reason: Option<&'a str>) -> Element<'a, Message> {
    let item = push(label, Weight::Ghost).small().width(Fill);
    match reason {
        Some(reason) => item.disabled(reason).into(),
        None => item.on_press(message).into(),
    }
}

/// `Compare ▾`, the one entry point of a comparison: the other methods, another tool's results, and clearing it. What is compared
/// with is the caption.
fn compare_menu<'a>(state: &'a State, methods: &[Method]) -> Element<'a, Message> {
    let caption = state.compare.as_ref().map_or_else(|| "Compare".to_string(), |c| format!("Comparing with {}", c.label()));
    let mut items: Vec<Element<'a, Message>> = Vec::new();
    for m in methods.iter().copied().filter(|m| *m != state.method) {
        #[cfg(feature = "cfd")]
        let reason = (m == Method::CfdTable && !state.cfd_ready()).then_some(NO_CFD_TABLE);
        #[cfg(not(feature = "cfd"))]
        let reason = None;
        let label = match m {
            Method::Barrowman => "With Barrowman",
            Method::Extended => "With Extended",
            #[cfg(feature = "cfd")]
            Method::CfdTable => "With the CFD table",
        };
        items.push(menu_item(label, Message::CompareWith(m), reason));
    }
    items.push(rule());
    items.push(menu_item("OpenRocket results CSV…", Message::ImportCompare(Source::OpenRocket), None));
    items.push(menu_item("RASAero results CSV…", Message::ImportCompare(Source::RasAero), None));
    if state.compare.is_some() {
        items.push(rule());
        items.push(menu_item("Clear comparison", Message::ClearCompare, None));
    }
    menu(menu_trigger(caption, "compare-menu", Message::CompareMenu), state.compare_open, items)
}

/// `Export ▾`: the numbers as a CSV, and the other tools' formats.
fn export_menu<'a>(state: &'a State, #[cfg(feature = "cfd")] ctx: &Ctx) -> Element<'a, Message> {
    #[cfg_attr(not(feature = "cfd"), allow(unused_mut))]
    let mut items: Vec<Element<'a, Message>> = vec![menu_item("CSV", Message::ExportCsv, None), menu_item("RASAero .CDX1", Message::ExportCdx1, None)];
    #[cfg(feature = "cfd")]
    if ctx.cfd_enabled() {
        let reason = state.cfd.table.is_none().then_some("Solve a CFD table first");
        items.push(menu_item("OpenRocket CFD tables", Message::ExportOpenRocket, reason));
    }
    menu(menu_trigger("Export".to_string(), "export-menu", Message::ExportMenu), state.export_open, items)
}

/// A Conditions row: the label column and `control`.
fn row_of<'a>(name: &'a str, control: Element<'a, Message>) -> Element<'a, Message> {
    let label = container(text(name).size(TEXT_BODY).style(theme::muted)).width(LABEL_W).height(CONTROL_H).center_y(CONTROL_H);
    row![label, container(control).width(Fill)].spacing(SPACE_2).align_y(iced::Center).boxed()
}

fn mach_input<'a>(state: &'a State, field: MachField) -> Element<'a, Message> {
    iced::widget::text_input("", &state.mach_text[field as usize])
        .on_input(move |s| Message::MachText(field, s))
        .on_submit(Message::MachCommit)
        .font(MONO)
        .size(TEXT_BODY)
        .padding([4.0, SPACE_2])
        .style(theme::input)
        .width(Fill)
        .boxed()
}

fn conditions<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let c = &state.cond;
    let units = &ctx.units;
    let burnout = row_of("CG for margin", bowshock_ui::widgets::segmented::segmented(&[(false, "Liftoff"), (true, "Burnout")], c.burnout, Message::Burnout));
    // The presets, then the custom roughness: as it is when one is chosen (`Custom (60 µm)`), else `Custom…`, which starts at 60 µm.
    let mut finishes: Vec<FinishItem> = FINISHES.iter().map(|f| FinishItem(*f, f.to_string())).collect();
    finishes.push(match c.finish.custom() {
        Some(_) => FinishItem(c.finish, c.finish.to_string()),
        None => FinishItem(FinishChoice::CUSTOM_START, "Custom…".to_string()),
    });
    let mut finish =
        vec![row_of("Finish", field::select(finishes, Some(FinishItem(c.finish, c.finish.to_string())), |item: FinishItem| Message::Finish(item.0)))];
    if let Some(nm) = c.finish.custom() {
        finish.push(
            unit_input("Roughness", f64::from(nm) * 1e-9, Quantity::Roughness, units)
                .label_width(LABEL_W)
                .on_commit(Message::FinishRoughness)
                .on_scrub(Message::FinishRoughness)
                .into(),
        );
    }
    let input = |label: &'static str, value: f64, quantity: Quantity, on: fn(f64) -> Message| -> Element<'a, Message> {
        unit_input(label, value, quantity, units).label_width(LABEL_W).on_commit(on).on_scrub(on).into()
    };
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    match state.analysis {
        Analysis::Aerodynamics | Analysis::Drag => {
            rows.push(row_of(
                "Mach range",
                row![mach_input(state, MachField::Low), muted("–", TEXT_BODY), mach_input(state, MachField::High)]
                    .spacing(SPACE_2)
                    .align_y(iced::Center)
                    .boxed(),
            ));
            let alpha = unit_input("Angle of attack", c.alpha, Quantity::Angle, units).label_width(LABEL_W).on_commit(Message::Alpha).on_scrub(Message::Alpha);
            rows.push(match state.method {
                Method::Barrowman => alpha.hint("Barrowman ignores the angle (α = 0)").into(),
                #[cfg(feature = "cfd")]
                Method::CfdTable => alpha.hint(bowshock_app_core::cfd_wording::alpha_hint(state.cfd.angles)).into(),
                Method::Extended => alpha.into(),
            });
            rows.push(input("Altitude", c.altitude, Quantity::Altitude, Message::Altitude));
            #[cfg(feature = "cfd")]
            rows.extend(cfd::angles_row(state));
            rows.push(burnout);
            rows.extend(finish);
        }
        Analysis::Stability => {
            rows.push(row_of("Mach", mach_input(state, MachField::Fixed)));
            #[cfg(feature = "cfd")]
            rows.extend(cfd::angles_row(state));
            rows.push(input("Largest angle", c.alpha_max, Quantity::Angle, Message::AlphaMax));
            rows.push(burnout);
            rows.extend(finish);
        }
        Analysis::Altitude => {
            rows.push(row_of(
                "Mach range",
                row![mach_input(state, MachField::Low), muted("–", TEXT_BODY), mach_input(state, MachField::High)]
                    .spacing(SPACE_2)
                    .align_y(iced::Center)
                    .boxed(),
            ));
            rows.push(
                unit_input("Angle of attack", c.alpha, Quantity::Angle, units).label_width(LABEL_W).on_commit(Message::Alpha).on_scrub(Message::Alpha).into(),
            );
            rows.extend(finish);
        }
        Analysis::Dispersion => {
            rows.push(row_of("Runs", bowshock_ui::widgets::segmented::segmented(&[(50, "50"), (100, "100"), (200, "200")], c.runs, Message::Runs)));
            rows.push(input("Mean wind", c.wind, Quantity::Velocity, Message::Wind));
        }
        Analysis::Flutter | Analysis::Optimize => {}
    }
    column(rows).spacing(SPACE_2).boxed()
}

/// `just now`, `12 s ago`, `3 min ago`.
fn ago(at: Instant) -> String {
    let s = at.elapsed().as_secs();
    match s {
        0..=4 => "just now".to_string(),
        5..=59 => format!("{s} s ago"),
        _ => format!("{} min ago", s / 60),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Centre
// ---------------------------------------------------------------------------------------------------------------------

fn framed<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    container(content).width(Fill).height(Fill).style(theme::ground).boxed()
}

fn centred<'a>(message: &'static str) -> Element<'a, Message> {
    container(text(message).size(TEXT_BODY).style(theme::muted)).center(Fill).boxed()
}

fn centre<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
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
    if let Some(solving) = super::solve_view::centre(state, ctx) {
        return solving;
    }
    #[cfg(feature = "cfd")]
    if let Some(flow) = super::flow_view::centre(state, ctx) {
        return flow;
    }
    let (Some(out), Some(built)) = (state.output(), state.built.as_ref()) else {
        return centred("Solving…");
    };
    let body: Element<'a, Message> = if state.show_table {
        container(framed(table(state))).padding([0.0, SPACE_3]).height(Fill).boxed()
    } else if out.analysis == Analysis::Dispersion {
        dispersion(state, built)
    } else {
        container(
            PlotView::new(&built.group, &state.plot)
                .selection_chip(true)
                .readout(Readout::Off)
                .names_on_hover(true)
                .last_x_labels_only(true)
                .element()
                .map(Message::Plot),
        )
        .width(Fill)
        .height(Fill)
        .boxed()
    };
    column![
        bar(
            state,
            #[cfg(feature = "cfd")]
            ctx,
            out,
            built
        ),
        body
    ]
    .height(Fill)
    .boxed()
}

/// The bar over the plots, the tools of the plots and the only words about them: what the analysis is (behind an `i`), the zoom
/// breadcrumb while zoomed, what the shading is, the CP and CG overlay, `Export` and the `?` with what the keys do.
fn bar<'a>(state: &'a State, #[cfg(feature = "cfd")] ctx: &Ctx, out: &'a Output, built: &'a Built) -> Element<'a, Message> {
    let mut cells: Vec<Element<'a, Message>> = Vec::new();
    let about = match out.analysis {
        Analysis::Flutter => Some(("how this is estimated", "flutter_about", FLUTTER_ABOUT)),
        Analysis::Dispersion => Some(("what varies", "dispersion_about", DISPERSION_ABOUT)),
        Analysis::Altitude => Some(("what changes with altitude", "altitude_about", ALTITUDE_ABOUT)),
        _ => None,
    };
    if let Some((label, key, paragraph)) = about {
        cells.push(muted(label, TEXT_LABEL));
        cells.push(state.infos.view(key, paragraph, Message::Info));
    }
    // The zoom breadcrumb is there only while zoomed: the full range is what the axis already says.
    if !state.show_table && state.plot.is_zoomed() {
        cells.push(plot::header_parts(&built.group, &state.plot, true).0.map(Message::Plot).boxed());
    }
    cells.push(Space::new().width(Fill).boxed());
    if !state.show_table {
        if let Some(beyond) = &built.beyond {
            cells.push(text(beyond.as_str()).font(MONO).size(TEXT_LABEL).style(theme::faint).boxed());
        }
    }
    if state.omitted > 0 {
        cells.push(chip(Severity::Info, format!("Showing {} of {} configurations", out.runs.len(), out.runs.len() + state.omitted)).into());
    }
    if let Some(note) = &state.skipped_note {
        cells.push(chip(Severity::Warn, note.as_str()).into());
    }
    if !state.show_table && matches!(out.analysis, Analysis::Aerodynamics | Analysis::Stability) {
        let on = state.show_cpcg;
        let toggle = push("CP · CG", if on { Weight::Secondary } else { Weight::Ghost })
            .small()
            .tooltip(if on { "Hide the CP and CG curves" } else { "Draw the CP and CG curves under the margin plot" })
            .on_press(Message::CpCg(!on));
        cells.push(toggle.into());
    }
    cells.push(export_menu(
        state,
        #[cfg(feature = "cfd")]
        ctx,
    ));
    if !state.show_table {
        cells.push(help_mark(state, out, built));
    }
    container(row(cells).spacing(SPACE_3).align_y(alignment::Vertical::Center)).padding([SPACE_2, SPACE_3]).width(Fill).boxed()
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
    let busy = if state.pending { "solving…".to_string() } else { state.computed_at.map_or_else(String::new, ago) };
    let took = if out.elapsed.as_millis() < 1000 { format!("{} ms", out.elapsed.as_millis().max(1)) } else { format!("{:.1} s", out.elapsed.as_secs_f64()) };
    tip = tip.line(format!("{} · computed on CPU in {took} · {busy}", out.points_text()));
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

// ---------------------------------------------------------------------------------------------------------------------
// Right
// ---------------------------------------------------------------------------------------------------------------------

/// The right panel of the Optimize analysis: the best design against the current one, the goal and the constraints.
fn optimize_right<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let head = container(text("Best design").size(15).font(SANS_SEMIBOLD)).padding([SPACE_3, SPACE_3]).width(Fill);
    let mut sections: Vec<Element<'a, Message>> = vec![head.boxed(), rule()];
    for (i, sec) in state.optimize.readout(ctx).into_iter().enumerate() {
        let rows: Vec<Element<'a, Message>> = sec.rows.into_iter().map(row_view).collect();
        sections.push(section(i + 1, &sec.title, i > 0, rows));
    }
    scrollable(column(sections)).direction(theme::thin_scrollbar()).style(theme::scroll).width(Fill).height(Fill).boxed()
}

/// The values at the cursor, an accordion led by the analysis on show: one section open, the others one line each.
fn right<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    if state.analysis == Analysis::Optimize {
        return optimize_right(state, ctx);
    }
    let Some(readout) = state.readout.as_ref() else { return Space::new().boxed() };
    let mut head = row![text(readout.heading).size(15).font(SANS_SEMIBOLD), Space::new().width(Fill)].align_y(iced::Center);
    if !readout.cursor.is_empty() {
        head = head.push(text(readout.cursor.as_str()).font(MONO).size(12).style(theme::colored(|t| t.accent)).boxed());
    }
    let sections: Vec<accordion::Section<'a, Message>> = readout
        .sections
        .iter()
        .map(|s| {
            accordion::Section::new(s.id, s.title.as_str(), s.summary.clone(), move || s.rows.iter().cloned().map(row_view).collect::<Vec<_>>()).tone(s.tone)
        })
        .collect();
    let first = readout.sections.first().map(|s| s.id);
    let panel = state.accordion.view(super::accordion_key(state.analysis), first, sections, Message::Section);
    scrollable(column![container(head).padding([SPACE_3, SPACE_3]), rule(), panel])
        .direction(theme::thin_scrollbar())
        .style(theme::scroll)
        .width(Fill)
        .height(Fill)
        .boxed()
}

fn swatch<'a>(color: SeriesColor) -> Element<'a, Message> {
    container(Space::new())
        .width(10)
        .height(10)
        .style(move |theme: &Theme| container::Style { background: Some(color.resolve(theme::tokens(theme)).into()), ..container::Style::default() })
        .boxed()
}

/// A tooltip in the kit's style: a raised surface, 1 px border, 11 px text wrapped at about 320 px.
fn help_bubble<'a>(tip: &'static str) -> Element<'a, Message> {
    container(text(tip).size(TEXT_LABEL)).width(320).padding([SPACE_1, SPACE_2]).style(|t: &Theme| theme::tooltip(t)).boxed()
}

/// One `label … value unit` row of a section. A long text value (where a source comes from) is set under its label, wrapped,
/// instead of running off the panel's edge.
fn row_view<'a>(r: Row) -> Element<'a, Message> {
    let label_style: fn(&Theme) -> text::Style = if r.muted { theme::faint } else { theme::muted };
    let long = r.value.chars().count() > LONG_VALUE && r.unit.is_empty() && r.tag.is_none() && r.share.is_none();
    let line: Element<'a, Message> = if long {
        let mut label: Vec<Element<'a, Message>> = Vec::new();
        label.extend(r.swatch.map(swatch));
        label.push(text(r.label).size(TEXT_BODY).style(label_style).boxed());
        let value = text(r.value).font(MONO).size(12.0).style(if r.muted { theme::muted } else { theme::ink }).wrapping(text::Wrapping::Word);
        column![row(label).spacing(SPACE_2).align_y(iced::Center), value].spacing(2).padding([SPACE_1, 0.0]).width(Fill).boxed()
    } else {
        let mut parts: Vec<Element<'a, Message>> = Vec::new();
        parts.extend(r.swatch.map(swatch));
        parts.push(text(r.label).size(TEXT_BODY).style(label_style).boxed());
        parts.push(Space::new().width(Fill).boxed());
        match r.tag {
            Some(Tag::Chip(severity, label)) => parts.push(chip(severity, label).into()),
            Some(Tag::Plain(label)) => parts.push(text(label).font(MONO).size(TEXT_LABEL).style(theme::muted).boxed()),
            None => {}
        }
        if let Some(share) = r.share {
            parts.push(text(share).font(MONO).size(TEXT_LABEL).style(theme::faint).boxed());
        }
        let value = text(r.value).font(MONO).style(if r.muted { theme::muted } else { theme::ink });
        parts.push(if r.big { value.size(20).boxed() } else { value.size(12.5).boxed() });
        if !r.unit.is_empty() {
            parts.push(text(r.unit).font(MONO).size(TEXT_LABEL).style(theme::muted).boxed());
        }
        container(row(parts).spacing(SPACE_2).align_y(iced::Center)).height(if r.big { 30.0 } else { 26.0 }).width(Fill).boxed()
    };
    match r.help {
        Some(tip) => tooltip(line, help_bubble(tip)).position(tooltip::Position::Bottom).gap(SPACE_1).boxed(),
        None => line,
    }
}

/// A numbered section of the Optimize panel: tighter than the inspector's so the whole readout fits in 800 px.
fn section<'a>(index: usize, title: &str, ruled: bool, rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    if ruled {
        body.push(rule());
    }
    body.push(container(field::section_head(index, title)).padding([SPACE_2, 0.0]).boxed());
    body.extend(rows);
    container(column(body)).padding([SPACE_1, SPACE_3]).width(Fill).boxed()
}

#[cfg(test)]
mod method_tests {
    use super::*;

    #[test]
    fn the_curves_offer_barrowman_and_extended() {
        for a in [Analysis::Aerodynamics, Analysis::Stability, Analysis::Drag] {
            assert_eq!(&methods_for(a, false)[..], &[Method::Barrowman, Method::Extended]);
        }
        assert_eq!(methods_for(Analysis::Dispersion, false), vec![Method::Extended], "the Monte Carlo flies on Extended");
    }
}
