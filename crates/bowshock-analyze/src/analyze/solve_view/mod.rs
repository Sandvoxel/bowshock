//! The Analyze screen while a CFD solve runs, or after one was cancelled with points solved: progress, the curve as it fills in, the point in
//! flight and the points done. [`plot_data`] is the pure part (what is drawn where); the canvases only draw it.

use iced::widget::canvas;
use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{Color, Element, Fill, Length, Theme, Widget};

use bowshock_model::CfdGrid;

use super::flow_view::{Emphasis, Msg};
use super::solve::{duration_text, eta_text, thousands, Live, MachineRow, MachineState, Phase, Slot, Tracker, Unit};
use super::{Message, State, Stopped};
use bowshock_app_core::aero::Data;
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{Tokens, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY};
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::field::rule;
use bowshock_ui::widgets::glyph::{self, Mark, Tone};
use bowshock_ui::widgets::segmented::segmented;

mod plot;
#[cfg(test)]
mod tests;

pub use plot::plot_data;
use plot::{SolvePlot, Trace};

/// The solve on show: the one running, or the one that was stopped.
struct Shown<'a> {
    tracker: &'a Tracker,
    /// Seconds since the solve began (the whole run of a stopped one).
    elapsed: f64,
    running: bool,
    cancelling: bool,
    grid: CfdGrid,
    /// The grid a draft-first solve goes on to.
    then: Option<CfdGrid>,
    /// The altitude of the Reynolds number; `None` for the Euler 3D solve.
    altitude: Option<f64>,
    stopped: Option<&'a Stopped>,
}

fn shown(state: &State) -> Option<Shown<'_>> {
    let cfd = &state.cfd;
    if let Some(s) = cfd.solving.as_ref() {
        return Some(Shown {
            tracker: &s.tracker,
            elapsed: s.started.elapsed().as_secs_f64().max(s.tracker.clock()),
            running: true,
            cancelling: s.cancelling,
            grid: s.grid,
            then: s.then,
            altitude: s.altitude,
            stopped: None,
        });
    }
    let s = cfd.stopped.as_ref()?;
    Some(Shown {
        tracker: &s.tracker,
        elapsed: s.seconds,
        running: false,
        cancelling: false,
        grid: s.grid,
        then: None,
        altitude: Some(s.altitude),
        stopped: Some(s),
    })
}

/// Whether the solve (or its stopped state) is what the screen shows: the CFD table method on an analysis that uses it.
pub fn active(state: &State) -> bool {
    state.method == super::Method::CfdTable && super::uses_cfd(state.analysis) && shown(state).is_some()
}

fn name(phase: Phase) -> &'static str {
    match phase {
        Phase::Drag => "Cd",
        Phase::Stability => "CN",
    }
}

/// The phase a unit is in.
fn phase_of(unit: &Unit) -> Phase {
    if unit.alpha_deg.is_some() {
        Phase::Stability
    } else {
        Phase::Drag
    }
}

/// `Mach 0.80`, with the angle `Mach 0.80 · 6°`; `word` is `Mach` or `M`.
fn unit_at(unit: &Unit, word: &str) -> String {
    match unit.alpha_deg {
        Some(a) => format!("{word} {:.2} · {a:.0}°", unit.mach),
        None => format!("{word} {:.2}", unit.mach),
    }
}

/// `Mach 0.80 · point 4 of 10`, or with the angle `Mach 0.80 · 6° · run 4 of 16`; with several in flight at once `3 points running ·
/// 4 of 10 done`.
fn headline(t: &Tracker) -> String {
    let mut lives = t.lives();
    match (lives.next(), lives.next()) {
        (Some((u, _)), None) => {
            // counted among the units of its own part of the solve: drag points, then 3D runs
            let same: Vec<&Unit> = t.units().iter().filter(|x| phase_of(x) == phase_of(u)).collect();
            let at = same.iter().position(|x| *x == u).map_or(1, |i| i + 1);
            match u.alpha_deg {
                Some(a) => format!("Mach {:.2} · {a:.0}° · run {at} of {}", u.mach, same.len()),
                None => format!("Mach {:.2} · point {at} of {}", u.mach, same.len()),
            }
        }
        (Some(_), Some(_)) => {
            let n = t.lives().count();
            let what = if t.phase() == Phase::Drag { "points" } else { "runs" };
            format!("{n} {what} running · {} of {} done", t.done_count(), t.total())
        }
        (None, _) if t.done_count() == 0 => "Starting the solver".to_string(),
        (None, _) => format!("{} of {} done", t.done_count(), t.total()),
    }
}

/// `4 of 10 Mach points`, with the 3D runs when the solve has them: how much of the solve is in.
fn how_far(t: &Tracker) -> String {
    bowshock_app_core::cfd_wording::progress_text(counts(t).0, counts(t).1)
}

/// The toast's form of [`how_far`].
pub(super) fn how_far_brief(t: &Tracker) -> String {
    bowshock_app_core::cfd_wording::progress_brief(counts(t).0, counts(t).1)
}

/// (drag units done, in all), (angle units done, in all).
fn counts(t: &Tracker) -> ((usize, usize), (usize, usize)) {
    ((t.drag_done(), t.drag_count()), (t.done_count() - t.drag_done(), t.total() - t.drag_count()))
}

/// `1 min 12 s elapsed`, and `about 1 min 40 s left` or `estimating…`.
fn clock(t: &Tracker, elapsed: f64) -> (String, String) {
    (format!("{} elapsed", duration_text(elapsed)), t.eta().map_or_else(|| "estimating…".to_string(), |s| format!("{} left", eta_text(s))))
}

/// How one machine reads: `Apple M1 Max · GPU (Luma)`, `CPU`, the set-up step, or why it left.
fn machine_text(m: &MachineRow) -> String {
    match &m.state {
        MachineState::Connecting(step) if step.is_empty() => "starting the solver".to_string(),
        MachineState::Connecting(step) => step.clone(),
        MachineState::Ready(d) if d == "CPU" => "CPU".to_string(),
        MachineState::Ready(gpu) => format!("{gpu} · GPU (Luma)"),
        MachineState::Skipped(why) => format!("left out: {why}"),
        MachineState::Dropped(why) => format!("lost: {why}"),
    }
}

/// Where it runs: `Apple M1 Max · GPU (Luma)`, or `CPU`; with several machines how many are working.
fn device(t: &Tracker) -> String {
    match t.machines() {
        [] => "starting the solver".to_string(),
        [one] => machine_text(one),
        many => {
            let alive = many.iter().filter(|m| m.alive()).count();
            format!("{alive} of {} machines", many.len())
        }
    }
}

/// One line per machine when there are several: its name, what it is doing or why it left, and how many it has finished.
fn machine_lines<'a>(t: &Tracker, running: bool) -> Vec<Element<'a, Message>> {
    if t.machines().len() < 2 {
        return Vec::new();
    }
    t.machines()
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let doing = t.lives().find(|(_, l)| l.machine == i).map(|(u, _)| unit_at(u, "Mach"));
            let state = match (&m.state, doing) {
                (MachineState::Ready(_), Some(at)) => format!("{} · {at}", machine_text(m)),
                (MachineState::Ready(_), None) if running => format!("{} · idle", machine_text(m)),
                _ => machine_text(m),
            };
            let done = if m.done > 0 { format!(" · {} done", m.done) } else { String::new() };
            muted(format!("{} · {state}{done}", m.name), 12.0)
        })
        .collect()
}

fn grid_name(grid: CfdGrid) -> &'static str {
    match grid {
        CfdGrid::Coarse => "coarse grid",
        CfdGrid::Draft => "draft grid",
        CfdGrid::Medium => "medium grid",
    }
}

/// The grid of a solve on show, with the one it goes on to: `draft grid, then coarse`.
fn grid_label(s: &Shown<'_>) -> String {
    match s.then {
        Some(next) => format!("{}, then {}", grid_name(s.grid), grid_name(next).trim_end_matches(" grid")),
        None => grid_name(s.grid).to_string(),
    }
}

fn muted<'a>(s: impl text::IntoFragment<'a>, size: f32) -> Element<'a, Message> {
    text(s).size(size).style(theme::muted).boxed()
}

fn mono<'a>(s: impl text::IntoFragment<'a>, size: f32, color: fn(&Tokens) -> Color) -> Element<'a, Message> {
    text(s).font(MONO).size(size).style(theme::colored(color)).boxed()
}

/// The overall bar: a 1 px framed track with an `ink` fill (accent is for what you act on, not for progress).
fn bar<'a>(fraction: f64) -> Element<'a, Message> {
    let filled = (fraction.clamp(0.0, 1.0) * 1000.0).round() as u16;
    let part = |portion: u16, fill: bool| {
        container(Space::new())
            .width(Length::FillPortion(portion))
            .height(6)
            .style(move |t: &Theme| container::Style { background: fill.then(|| theme::tokens(t).ink.into()), ..container::Style::default() })
    };
    container(row![part(filled, true), part(1000 - filled, false)])
        .width(Fill)
        .padding(1)
        .style(|t: &Theme| container::Style {
            background: Some(theme::tokens(t).bg_300.into()),
            border: theme::frame(theme::tokens(t).line_200),
            ..container::Style::default()
        })
        .boxed()
}

/// The lines of the Method section while a solve runs or is stopped: where it is, the bar, the clock and the device. Empty when
/// there is nothing to say.
pub fn compact(state: &State) -> Vec<Element<'_, Message>> {
    let Some(s) = shown(state).filter(|_| state.method == super::Method::CfdTable) else { return Vec::new() };
    let t = s.tracker;
    let mut out: Vec<Element<'_, Message>> = Vec::new();
    if let Some(stopped) = s.stopped {
        out.push(text(format!("Stopped after {}", how_far(t))).size(TEXT_BODY).boxed());
        out.push(muted(format!("{} on {}", duration_text(stopped.seconds), device(t)), 12.0));
        return out;
    }
    out.push(text(headline(t)).size(TEXT_BODY).boxed());
    out.push(bar(t.fraction()));
    let (elapsed, left) = clock(t, s.elapsed);
    out.push(muted(format!("{:.0} % · {elapsed}", 100.0 * t.fraction()), 12.0));
    out.push(muted(left, 12.0));
    out.push(muted(format!("{} · {}", device(t), grid_label(&s)), 12.0));
    out.extend(machine_lines(t, true));
    out
}

/// What a solve on the CPU after the GPU failed says (`GPU unavailable: …`), if it does.
fn fallback_chip<'a>(t: &Tracker) -> Option<Element<'a, Message>> {
    t.machines().iter().any(|m| !m.remote && m.device() == Some("CPU")).then(|| {
        let why = t.fallback.as_deref().unwrap_or("no GPU");
        chip(Severity::Warn, format!("Solving on the CPU · {why}")).into()
    })
}

/// The reference curve: the Cd(Mach) of the method the plots show, for the drag table; `None` for the 3D solve (the plots have no
/// CN(Mach) of another method) and when there is no Mach sweep.
fn reference(state: &State, ctx: &Ctx, phase: Phase) -> Option<(String, Vec<(f64, f64)>)> {
    if phase != Phase::Drag {
        return None;
    }
    let out = state.output()?;
    let active = ctx.doc.rocket().active_config_id();
    let run =
        out.runs.iter().find(|r| r.id == active && matches!(r.data, Data::Mach(_))).or_else(|| out.runs.iter().find(|r| matches!(r.data, Data::Mach(_))))?;
    let Data::Mach(points) = &run.data else { return None };
    let label = if out.method == super::Method::CfdTable { "previous CFD table".to_string() } else { out.method.name().to_string() };
    Some((label, points.iter().map(|p| (p.mach, p.drag.total)).collect()))
}

/// The solve view for the centre column, when a solve (or its stopped state) is what is on show.
pub fn centre<'a>(state: &'a State, ctx: &'a Ctx) -> Option<Element<'a, Message>> {
    if !active(state) {
        return None;
    }
    let s = shown(state)?;
    let t = s.tracker;
    let pad = |e: Element<'a, Message>| container(e).padding([SPACE_2, SPACE_3]).width(Fill).boxed();

    // Headline row: what it is, and the button.
    let title =
        if s.running { bowshock_app_core::cfd_wording::solving_title(t.phase() == Phase::Stability) } else { bowshock_app_core::cfd_wording::STOPPED_TITLE };
    let action: Element<'a, Message> = match (s.running, s.stopped) {
        (true, _) if s.cancelling => push("Cancelling…", Weight::Secondary).disabled("The solver is ending the run in flight").into(),
        (true, _) => push("Cancel", Weight::Secondary).on_press(Message::CfdCancel).into(),
        (false, Some(stopped)) => {
            let keep: Element<'a, Message> = match &stopped.table {
                Some(_) => push(&stopped.keep_label, Weight::Primary).on_press(Message::CfdKeep).into(),
                None => push("Keep solved points", Weight::Secondary).disabled("A table needs at least two solved points").into(),
            };
            let discard: Element<'a, Message> = push("Discard", Weight::Secondary).on_press(Message::CfdDiscard).into();
            row![keep, discard].spacing(SPACE_2).boxed()
        }
        (false, None) => Space::new().boxed(),
    };
    // A solve has a picture of its flow (the drag solve's meridian, the stability solve's 3D scene): how the room is shared with the
    // curve is the user's to say.
    let live = s.running;
    let emphasis = state.flow.emphasis;
    let toggle: Element<'a, Message> = if live {
        segmented(&[(Emphasis::Flow, "Flow"), (Emphasis::Curve, "Curve")], emphasis, |e| Message::Flow(Msg::Emphasis(e)))
    } else {
        Space::new().boxed()
    };
    let head = row![ui::label(title), Space::new().width(Fill), toggle, Space::new().width(SPACE_2), action].align_y(iced::Center);

    let line = if s.running {
        text(headline(t)).size(20).font(SANS_SEMIBOLD).boxed()
    } else {
        text(format!("{} solved", how_far(t))).size(20).font(SANS_SEMIBOLD).boxed()
    };

    let (elapsed, left) = clock(t, s.elapsed);
    let figures = if s.running {
        row![mono(format!("{:.0} %", 100.0 * t.fraction()), 13.0, |t| t.ink), muted(elapsed, 12.0), muted("·", 12.0), muted(left, 12.0)]
            .spacing(SPACE_2)
            .align_y(iced::Center)
    } else {
        row![muted(format!("ran {}", duration_text(s.elapsed)), 12.0)]
    };
    let altitude = bowshock_ui::units::with_unit_scaled(s.altitude.unwrap_or_default(), Quantity::Altitude, ctx.units, 0);
    let place = bowshock_app_core::cfd_wording::place(&device(t), &grid_label(&s), &altitude, s.running && t.phase() == Phase::Stability);
    let mut place_row: Vec<Element<'a, Message>> = vec![muted(place, 12.0)];
    place_row.extend(fallback_chip(t));
    let machines = machine_lines(t, s.running);

    let mut top: Vec<Element<'a, Message>> = vec![head.boxed(), line];
    if s.running {
        top.push(bar(t.fraction()));
    }
    top.push(figures.boxed());
    top.push(row(place_row).spacing(SPACE_3).align_y(iced::Center).boxed());
    if !machines.is_empty() {
        top.push(column(machines).spacing(2).boxed());
    }
    let header = column(top).spacing(SPACE_2);

    let data = plot_data(t, reference(state, ctx, t.phase()));
    let curve = container(canvas::Canvas::new(SolvePlot { data }).width(Fill).height(Fill)).width(Fill).padding([0.0, SPACE_3]);

    let mut body: Vec<Element<'a, Message>> = vec![pad(header.boxed())];
    let mut rows = 10;
    if live {
        let compact = emphasis == Emphasis::Curve;
        let caption = state.flow.caption();
        let flow = container(state.flow.viewer(ctx, caption, live_notice(state, t), compact).map(Message::Flow)).padding([0.0, SPACE_3]).width(Fill);
        match emphasis {
            Emphasis::Flow => {
                body.push(flow.height(Fill).boxed());
                body.push(curve.height(Length::Fixed(CURVE_STRIP)).boxed());
                rows = 4;
            }
            Emphasis::Curve => {
                body.push(flow.height(Length::Fixed(FLOW_STRIP)).boxed());
                body.push(curve.height(Fill).boxed());
            }
        }
    } else {
        body.push(curve.height(Fill).boxed());
    }
    if s.running {
        let named = t.machines().len() > 1;
        for (unit, live) in t.lives() {
            let machine = named.then(|| t.machines()[live.machine].name.as_str());
            body.push(pad(now(unit, live, machine)));
        }
    }
    body.push(rule());
    body.push(container(points(t)).height(Length::Fixed(list_height(t, rows))).padding([0.0, SPACE_3]).boxed());
    Some(column(body).height(Fill).boxed())
}

/// Height of the Cd curve while the flow has the room, and of the flow while the curve has it (px).
const CURVE_STRIP: f32 = 126.0;
const FLOW_STRIP: f32 = 150.0;

/// What the live picture says when it is not the flow of the point in flight: a remote machine sends no snapshots (its final field of
/// each point arrives when the point ends), and before the first one there is nothing yet.
pub fn live_notice(state: &State, t: &Tracker) -> Option<String> {
    let shown = state.flow.picture_mach();
    let flying: Vec<(usize, f64)> = t.lives().map(|(u, l)| (l.machine, u.mach)).collect();
    let on = |m: &usize| t.machines().get(*m);
    let elsewhere = !flying.is_empty() && flying.iter().all(|(m, _)| on(m).is_some_and(|r| r.remote));
    let current = shown.is_some_and(|pm| flying.iter().any(|(_, m)| (m - pm).abs() < 1e-9));
    match (elsewhere, shown) {
        (true, _) if !current => {
            let name = flying.first().and_then(|(m, _)| on(m)).map_or("a remote machine", |r| r.name.as_str());
            Some(format!("No live picture: solving on {name}. The field of each point arrives when it ends."))
        }
        (_, None) => Some("Waiting for the first picture".to_string()),
        _ => None,
    }
}

/// Height of the list of points: every row up to `rows`, then it scrolls.
fn list_height(t: &Tracker, rows: usize) -> f32 {
    (ROW_H * (t.total().min(rows) as f32 + 1.0) + SPACE_2).max(120.0)
}

const ROW_H: f32 = 20.0;

/// A point in flight: iteration, residual, the monitor and its range against the tolerance, and the monitor's trace; with several
/// machines working there is one of these per busy machine, headed with its name.
fn now<'a>(unit: &Unit, live: &'a Live, machine: Option<&'a str>) -> Element<'a, Message> {
    let q = name(phase_of(unit));
    let at = unit_at(unit, "Mach");
    let value = if live.monitor.is_finite() { format!("{q} {:.4}", live.monitor) } else { format!("{q} not sampled yet") };
    let settle = match (live.spread, live.tolerance) {
        (Some(s), Some(tol)) => format!("{q} range {:.2} % over the last 500 iterations · the point ends when it is under {:.2} %", 100.0 * s, 100.0 * tol),
        (None, Some(tol)) => format!("collecting the first 500 iterations · the point ends when the {q} range is under {:.2} %", 100.0 * tol),
        _ => "the point ends when the residual has dropped enough".to_string(),
    };
    let head = row![ui::label(machine.unwrap_or("NOW")), mono(at, 12.5, |t| t.ink), mono(format!("iteration {}", thousands(live.iteration)), 12.5, |t| t.ink)]
        .spacing(SPACE_2)
        .align_y(iced::Center);
    let figures = row![
        muted(format!("residual down {:.1} orders", live.residual_orders), 12.0),
        muted("·", 12.0),
        mono(value, 12.0, |t| t.ink_muted),
        muted(format!("· cap {}", thousands(live.max_iterations)), 12.0)
    ]
    .spacing(SPACE_1);
    // With several machines at work each strip is short: the stop rule's sentence is left to the single-machine screen.
    let text_col = if machine.is_some() { column![head, figures] } else { column![head, figures, muted(settle, 12.0)] }.spacing(SPACE_1).width(Fill);
    let trace_h = if machine.is_some() { 40.0 } else { 56.0 };
    let trace = canvas::Canvas::new(Trace { history: &live.history, tolerance: live.tolerance }).width(Length::Fixed(220.0)).height(Length::Fixed(trace_h));
    row![text_col, trace].spacing(SPACE_3).align_y(iced::Center).boxed()
}

/// Every unit with its state: a mark, Mach (and angle), outcome, value, iterations and time.
fn points<'a>(t: &'a Tracker) -> Element<'a, Message> {
    let cell = |s: String, width: Length, color: fn(&Tokens) -> Color| -> Element<'a, Message> {
        container(text(s).font(MONO).size(12.0).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).style(theme::colored(color))).width(width).boxed()
    };
    let several = t.machines().len() > 1;
    let machine_of = |i: usize| -> String {
        match t.slot(i) {
            Slot::Done(d) => t.machines().get(d.machine).map(|m| m.name.clone()),
            Slot::Running { machine, .. } => t.machines().get(*machine).map(|m| m.name.clone()),
            Slot::Pending => None,
        }
        .unwrap_or_default()
    };
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    for (i, u) in t.units().iter().enumerate() {
        let what = unit_at(u, "M");
        let running = t.lives().any(|(l, _)| l == u);
        let (mark, state, value, iters, time): (Element<'a, Message>, (String, fn(&Tokens) -> Color), String, String, String) = match t.slot(i) {
            Slot::Done(d) => {
                // a point the solver had to restart at a lower CFL limit says so, in the warning tone
                let restart = d.point.and_then(|p| p.restart);
                let (mark, tone): (Element<'a, Message>, fn(&Tokens) -> Color) = if d.outcome.is_settled() && restart.is_none() {
                    (glyph::icon(Mark::Check, Tone::Ok, 12.0), |t| t.ink)
                } else {
                    (glyph::icon(Mark::Warning, Tone::Warn, 12.0), |t| t.warn)
                };
                let value = d.value.map_or_else(|| "interpolated".to_string(), |v| format!("{} {v:.4}", name(phase_of(u))));
                let value = match d.cp {
                    Some(cp) => format!("{value} · CP {cp:.3} m"),
                    None => value,
                };
                let word = match &restart {
                    Some(r) => format!("{} · {}", d.outcome.word(), bowshock_app_core::cfd_wording::restart_tag(r)),
                    None => d.outcome.word().to_string(),
                };
                (mark, (word, tone), value, format!("{} it", thousands(d.iterations)), duration_text(d.seconds))
            }
            Slot::Running { iterations, ended, .. } => {
                let it = if running { t.lives().find(|(l, _)| *l == u).map_or(*iterations, |(_, l)| l.iteration) } else { *iterations };
                let (tone, word): (Tone, &str) = match (running, ended) {
                    (true, _) => (Tone::Accent, "solving"),
                    (false, Some(_)) => (Tone::Muted, "finishing"),
                    (false, None) => (Tone::Faint, "stopped"),
                };
                (
                    glyph::icon(Mark::Play, tone, 12.0),
                    (word.to_string(), if running { |t| t.ink } else { |t| t.ink_muted }),
                    String::new(),
                    format!("{} it", thousands(it)),
                    String::new(),
                )
            }
            Slot::Pending => (Space::new().width(12).height(12).boxed(), ("waiting".to_string(), |t| t.ink_faint), String::new(), String::new(), String::new()),
        };
        let dim: fn(&Tokens) -> Color = if matches!(t.slot(i), Slot::Pending) { |t| t.ink_faint } else { |t| t.ink };
        rows.push(
            container(
                row![
                    mark,
                    cell(what, 112.0.into(), dim),
                    cell(state.0, if several { 80.0 } else { 88.0 }.into(), state.1),
                    cell(if several { machine_of(i) } else { String::new() }, if several { Length::Fixed(104.0) } else { Length::Shrink }, |t| t.ink_muted),
                    cell(value, Fill, |t| t.ink_muted),
                    cell(iters, if several { 74.0 } else { 84.0 }.into(), |t| t.ink_muted),
                    cell(time, if several { 64.0 } else { 76.0 }.into(), |t| t.ink_muted)
                ]
                .spacing(SPACE_2)
                .align_y(iced::Center),
            )
            .height(ROW_H)
            .center_y(ROW_H)
            .boxed(),
        );
    }
    scrollable(column(rows)).direction(theme::thin_scrollbar()).style(theme::scroll).width(Fill).height(Fill).boxed()
}
