//! The results table of the motor chooser: sortable heads, one two-line row per motor with the quick flight's numbers, the
//! recently used heading, and the online search results under the local ones.

use bowshock_model::StabilityBands;
use bowshock_motors::search::{self as motor_search, Sort};
use bowshock_motors::thrustcurve::RemoteMotor;
use iced::widget::{button, column, container, mouse_area, responsive, row, scrollable, text, Space};
use iced::{Background, Center, Element, Fill, Length, Theme, Widget};

use super::{coarse, err_text, number, rail_speed, symbol, Message, Picker, Remote, SizeChoice, HEAD_H, MAX_ROWS, ROW_H, TABLE_ID};
use bowshock_app_core::checks::Id;
use bowshock_app_core::physics::MotorOrigin;
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{Tokens, SPACE_2, SPACE_3, TEXT_BODY};
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::spinner::spinner;

/// Column widths, px, each holding its longest value in metric or imperial units (`M 1500 lbf·s`, `1863 lbf`, `52.3 ft/s`).
const W_IMPULSE: f32 = 92.0;
const W_THRUST: f32 = 62.0;
const W_BURN: f32 = 50.0;
const W_DELAYS: f32 = 50.0;
const W_APOGEE: f32 = 66.0;
const W_RAIL: f32 = 72.0;
const W_STAB: f32 = 62.0;
/// Gap between columns, px.
const GAP: f32 = 10.0;
/// Width of the three performance columns together (where a row that does not fit gives its reason).
const W_PERF: f32 = W_APOGEE + W_RAIL + W_STAB + 2.0 * GAP;
/// The motor column's least width, px: a long designation (`1190J355-17A`) and its maker.
const MOTOR_MIN: f32 = 150.0;

/// The optional columns the table has room for; the motor column and the performance never go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cols {
    thrust: bool,
    burn: bool,
    delays: bool,
}

impl Cols {
    /// The columns a table `width` px wide shows: burn time goes first, then thrust, then delays (the detail pane has them all).
    fn for_width(width: f32) -> Cols {
        let room = |c: Cols| {
            let optional = [(c.thrust, W_THRUST), (c.burn, W_BURN), (c.delays, W_DELAYS)].iter().filter(|(on, _)| *on).map(|(_, w)| w + GAP).sum::<f32>();
            MOTOR_MIN + GAP + W_IMPULSE + GAP + optional + W_PERF + 2.0 * SPACE_3 <= width
        };
        [Cols { thrust: true, burn: true, delays: true }, Cols { thrust: true, burn: false, delays: true }, Cols { thrust: false, burn: false, delays: true }]
            .into_iter()
            .find(|&c| room(c))
            .unwrap_or(Cols { thrust: false, burn: false, delays: false })
    }
}
/// Table text sizes: designations, numbers, the second line and the column heads.
const NAME_SIZE: f32 = 12.5;
const NUM_SIZE: f32 = 11.5;
const SUB_SIZE: f32 = 10.5;
const HEAD_SIZE: f32 = 10.0;
/// Height of the online search row, px.
const ONLINE_H: f32 = 34.0;

/// A chip outlined in `warn`.
fn warn(t: &Tokens) -> iced::Color {
    t.warn
}

/// A chip outlined in `err`.
fn err(t: &Tokens) -> iced::Color {
    t.err
}

/// A value in the table: ink when it is in range, the warning or error colour when it is not (no box, so a column of
/// out-of-range values stays quiet).
fn tinted<'a>(label: String, pick: Option<fn(&Tokens) -> iced::Color>) -> Element<'a, Message> {
    let t = text(label).font(MONO).size(NUM_SIZE).wrapping(iced::widget::text::Wrapping::None);
    match pick {
        Some(pick) => t.style(theme::colored(pick)).boxed(),
        None => t.style(theme::ink).boxed(),
    }
}

/// The table: heads over a scrolling list, with the columns its width has room for.
pub(super) fn view<'a>(p: &'a Picker, ctx: &'a Ctx) -> Element<'a, Message> {
    responsive(move |size| {
        let cols = Cols::for_width(size.width);
        let rule = || container(Space::new()).width(Fill).height(1).style(theme::hairline);
        let list = scrollable(list(p, ctx, cols))
            .id(TABLE_ID)
            .on_scroll(|s| Message::Scrolled(s.viewport.absolute_offset().y, s.viewport.bounds.height))
            .direction(theme::thin_scrollbar())
            .style(theme::scroll)
            .width(Fill)
            .height(Fill);
        column![head(p, cols), rule(), list].width(Fill).height(Fill).boxed()
    })
    .boxed()
}

/// The column heads: the ones that sort show an arrow on the column the list is ordered by.
fn head<'a>(p: &Picker, cols: Cols) -> Element<'a, Message> {
    let sortable = |label: &'static str, sort: Sort, width: Length| -> Element<'a, Message> {
        let active = p.order.by == sort;
        let arrow = match (active, p.order.descending) {
            (false, _) => "",
            (true, false) => " \u{25B4}",
            (true, true) => " \u{25BE}",
        };
        let shown = text(format!("{label}{arrow}")).font(MONO).size(HEAD_SIZE).wrapping(iced::widget::text::Wrapping::None);
        let shown = if active { shown.style(theme::ink) } else { shown.style(theme::faint) };
        container(button(shown).padding([3.0, 0.0]).style(theme::ghost).on_press(Message::SortBy(sort))).width(width).boxed()
    };
    let plain = |label: &'static str, width: Length| -> Element<'a, Message> {
        container(text(label).font(MONO).size(HEAD_SIZE).style(theme::faint).wrapping(iced::widget::text::Wrapping::None)).width(width).boxed()
    };
    let mut cells = vec![sortable("MOTOR", Sort::Name, Fill), sortable("IMPULSE", Sort::Impulse, W_IMPULSE.into())];
    if cols.thrust {
        cells.push(sortable("THRUST", Sort::Thrust, W_THRUST.into()));
    }
    if cols.burn {
        cells.push(sortable("BURN", Sort::Burn, W_BURN.into()));
    }
    if cols.delays {
        cells.push(sortable("DELAYS", Sort::Delay, W_DELAYS.into()));
    }
    cells.extend([plain("APOGEE", W_APOGEE.into()), plain("RAIL EXIT", W_RAIL.into()), plain("STABILITY", W_STAB.into())]);
    container(row(cells).spacing(GAP).align_y(Center)).padding([0.0, SPACE_3]).height(26).center_y(26).boxed()
}

/// The text of a group heading (`RECENT`, `THRUSTCURVE.ORG`): faint mono capitals.
fn group_head<'a>(label: &'static str) -> Element<'a, Message> {
    container(text(label).font(MONO).size(HEAD_SIZE).style(theme::faint)).padding([0.0, SPACE_3]).width(Fill).height(HEAD_H).center_y(HEAD_H).boxed()
}

/// A one-line note in place of rows, as tall as a row's half.
fn note<'a>(content: impl Into<String>, style: fn(&Theme) -> iced::widget::text::Style) -> Element<'a, Message> {
    container(text(content.into()).size(TEXT_BODY).style(style).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End))
        .padding([0.0, SPACE_3])
        .width(Fill)
        .height(30)
        .center_y(30)
        .boxed()
}

/// A note with a spinner: something is on its way.
fn busy_note<'a>(content: &'static str) -> Element<'a, Message> {
    let line = row![spinner(12.0), text(content).size(TEXT_BODY).style(theme::muted)].spacing(SPACE_2).align_y(Center);
    container(line).padding([0.0, SPACE_3]).width(Fill).height(30).center_y(30).boxed()
}

/// A line of the table that is a button: its words in `ink` (`faint` when `quiet`), what a click does in `accent` at the right.
fn action_row<'a>(label: String, quiet: bool, hint: &'static str, on_press: Message) -> Element<'a, Message> {
    let words = text(label).size(TEXT_BODY).style(if quiet { theme::faint } else { theme::ink }).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End);
    let line = row![
        words,
        Space::new().width(Fill),
        text(hint).font(MONO).size(HEAD_SIZE).style(theme::colored(|t| t.accent)).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End),
    ]
    .align_y(Center);
    let body = container(line).padding([0.0, SPACE_3]).width(Fill).height(ONLINE_H).center_y(ONLINE_H);
    mouse_area(body).on_press(on_press).interaction(iced::mouse::Interaction::Pointer).boxed()
}

/// Everything under the heads, in order: the recent motors, the listed ones, what is held back or cut off, and the online search.
fn list<'a>(p: &'a Picker, ctx: &'a Ctx, cols: Cols) -> Element<'a, Message> {
    let bands = ctx.doc.rocket().stability_bands();
    let shown = p.shown();
    let mut lines: Vec<Element<'a, Message>> = Vec::new();
    if p.n_recent > 0 {
        lines.push(group_head("RECENT"));
    }
    for (position, &motor) in p.listed.iter().take(MAX_ROWS).enumerate() {
        if p.n_recent > 0 && position == p.n_recent {
            lines.push(group_head("ALL MOTORS"));
        }
        lines.push(motor_row(p, ctx, motor, &shown, bands, cols));
    }
    let more = p.listed.len().saturating_sub(MAX_ROWS);
    if more > 0 {
        lines.push(note(format!("{more} more · narrow by class, maker or search"), theme::faint));
    }
    if p.listed.is_empty() {
        let any = p.size == SizeChoice::Any;
        let message = if !any && p.elsewhere > 0 {
            format!("No motor that fits the mount matches · {} at other sizes", p.elsewhere)
        } else {
            "No motors match".to_string()
        };
        lines.push(note(message, theme::faint));
        if !any && p.elsewhere > 0 {
            lines.push(action_row("Show motors of every size".to_string(), false, "any size", Message::Size(SizeChoice::Any)));
        }
    }
    if p.hidden > 0 {
        let plural = if p.hidden == 1 { "" } else { "s" };
        lines.push(action_row(format!("{} discontinued motor{plural} hidden", p.hidden), true, "show", Message::Discontinued(true)));
    }
    lines.extend(online(p, ctx, cols));
    column(lines).width(Fill).boxed()
}

/// The online part: the offer to search ThrustCurve.org (when the local results are few), the search running, why it failed, or
/// what it found that is not already listed.
fn online<'a>(p: &'a Picker, ctx: &'a Ctx, cols: Cols) -> Vec<Element<'a, Message>> {
    let query = p.search.trim();
    let asked = p.online_asked();
    if !p.offers_online() && !asked {
        return Vec::new();
    }
    let mut lines = vec![group_head("THRUSTCURVE.ORG")];
    if !asked {
        lines.push(action_row(format!("Search ThrustCurve.org for \u{201C}{query}\u{201D}"), false, "online", Message::SearchOnline));
        return lines;
    }
    if let Some(why) = &p.download_error {
        lines.push(note(why.clone(), err_text));
    }
    match &p.remote {
        Remote::Idle => {}
        Remote::Searching => lines.push(busy_note("Searching ThrustCurve.org…")),
        Remote::Failed(why) => {
            lines.push(note(why.clone(), err_text));
            lines.push(action_row("Try again".to_string(), false, "retry", Message::SearchOnline));
        }
        Remote::Results(found) => {
            let motors = ctx.physics.motors();
            let listed: std::collections::HashSet<usize> = p.listed.iter().copied().collect();
            let pending = p.downloading.as_ref().map(|(_, id)| id.as_str());
            let mut shown = 0;
            for (i, remote) in found.iter().enumerate().take(MAX_ROWS) {
                let known = motors.position(&remote.id());
                if known.is_some_and(|k| listed.contains(&k)) {
                    continue;
                }
                let problem = p.remote_problem(ctx, remote, known);
                lines.push(remote_row(i, remote, known.map(|k| ctx.physics.motor_origin(k)), pending, problem, ctx, cols));
                shown += 1;
            }
            if shown == 0 {
                lines.push(note(if found.is_empty() { "ThrustCurve.org has no such motor" } else { "ThrustCurve.org has nothing more" }, theme::faint));
            }
        }
    }
    lines
}

/// A framed table row: the picked edge and tint, its hairline; a click picks, a double click uses and a right click pins (when the
/// row says what they send).
fn framed<'a>(
    content: Element<'a, Message>,
    picked: bool,
    on_press: Option<Message>,
    on_right: Option<Message>,
    on_double: Option<Message>,
) -> Element<'a, Message> {
    let edge = container(Space::new()).width(2).height(Fill).style(move |t: &Theme| container::Style {
        background: Some(Background::Color(if picked { theme::tokens(t).accent } else { iced::Color::TRANSPARENT })),
        ..container::Style::default()
    });
    let body = container(row![edge, container(content).padding([0.0, SPACE_3 - 2.0]).center_y(Fill).width(Fill)]).width(Fill).height(ROW_H - 1.0).style(
        move |t: &Theme| container::Style { background: picked.then_some(Background::Color(theme::tokens(t).accent_soft)), ..container::Style::default() },
    );
    let rule = container(Space::new()).width(Fill).height(1).style(theme::hairline);
    let mut area = mouse_area(column![body, rule]);
    if let Some(message) = on_press {
        area = area.on_press(message).interaction(iced::mouse::Interaction::Pointer);
    }
    if let Some(message) = on_right {
        area = area.on_right_press(message);
    }
    if let Some(message) = on_double {
        area = area.on_double_click(message);
    }
    area.boxed()
}

/// Text in the `accent` colour.
fn accent(t: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style { color: Some(theme::tokens(t).accent), selection: None }
}

/// Text in `ink`, or `ink-faint` for a row that does not fit.
fn tone(dim: bool) -> fn(&Theme) -> iced::widget::text::Style {
    if dim {
        theme::faint
    } else {
        theme::ink
    }
}

/// A fixed-width number cell.
fn cell<'a>(content: String, width: f32, dim: bool) -> Element<'a, Message> {
    container(text(content).font(MONO).size(NUM_SIZE).style(tone(dim)).wrapping(iced::widget::text::Wrapping::None)).width(width).boxed()
}

/// The chip colour of a margin against the document's bands, `None` when it is in them.
fn margin_chip(bands: StabilityBands, margin: f64) -> Option<fn(&Tokens) -> iced::Color> {
    if margin < bands.marginal {
        Some(err)
    } else if margin < bands.stable || margin > bands.over {
        Some(warn)
    } else {
        None
    }
}

/// The three performance cells of a row: apogee, rail exit and margin off the rail, a spinner while the flight is on its way, or
/// the reason the motor does not fit.
fn performance<'a>(p: &Picker, ctx: &Ctx, motor: usize, bands: StabilityBands) -> Element<'a, Message> {
    if let Some(reason) = p.problems.get(motor).copied().flatten() {
        return container(text(reason).font(MONO).size(NUM_SIZE).style(theme::faint)).width(W_PERF).boxed();
    }
    let units = ctx.units;
    match p.quick_of(ctx, motor) {
        None => container(row![spinner(10.0)].align_y(Center)).width(W_PERF).boxed(),
        Some(None) => container(text("—").font(MONO).size(NUM_SIZE).style(theme::faint)).width(W_PERF).boxed(),
        Some(Some(q)) => {
            let apogee = cell(format!("{} {}", coarse(q.apogee, Quantity::Altitude, units), symbol(Quantity::Altitude, units)), W_APOGEE, false);
            let speed = format!("{} {}", rail_speed(q.rail_exit, units, ctx.effective_checks().rail_exit()), symbol(Quantity::Velocity, units));
            let rail: Element<'a, Message> = if q.rail_exit <= 0.0 {
                tinted("no exit".to_string(), Some(err))
            } else if ctx.effective_checks().on(Id::RailExit) && q.rail_exit < ctx.effective_checks().rail_exit() {
                tinted(speed, Some(warn))
            } else {
                tinted(speed, None)
            };
            let margin = format!("{} cal", number(q.stability, 1));
            let stability = tinted(margin, ctx.effective_checks().on(Id::Stability).then(|| margin_chip(bands, q.stability)).flatten());
            row![apogee, container(rail).width(W_RAIL), container(stability).width(W_STAB)].spacing(GAP).align_y(Center).boxed()
        }
    }
}

/// The second line of a motor cell: the maker, the diameter when the mount is not its size, and where it came from or that it is
/// out of production.
fn subline(p: &Picker, ctx: &Ctx, motor: usize) -> String {
    let m = &ctx.physics.motors().motors[motor];
    let mut parts = vec![m.manufacturer.clone()];
    if let Some((from, to)) = p.adapters.get(motor).copied().flatten() {
        parts.push(format!("{from}→{to} mm adapter"));
    } else if p.size == SizeChoice::Any || p.problems.get(motor).copied().flatten().is_some() {
        parts.push(format!("{} {}", coarse(m.diameter, Quantity::Length, ctx.units), symbol(Quantity::Length, ctx.units)));
    }
    match ctx.physics.motor_origin(motor) {
        MotorOrigin::File => parts.push("your file".to_string()),
        MotorOrigin::Downloaded => parts.push("downloaded".to_string()),
        MotorOrigin::Catalogue => {}
    }
    if m.discontinued() {
        parts.push("discontinued".to_string());
    }
    parts.join(" · ")
}

/// One motor of the list.
fn motor_row<'a>(p: &'a Picker, ctx: &'a Ctx, motor: usize, shown: &[usize], bands: StabilityBands, cols: Cols) -> Element<'a, Message> {
    let m = &ctx.physics.motors().motors[motor];
    let units = ctx.units;
    let dim = p.problems.get(motor).copied().flatten().is_some();
    let picked = p.chosen_motor() == Some(motor);
    let name = text(m.designation.clone()).font(MONO).size(NAME_SIZE).style(tone(dim)).wrapping(iced::widget::text::Wrapping::None);
    let mut parts: Vec<Element<'a, Message>> = Vec::new();
    // A motor in the detail's columns carries the colour of its curve.
    if let Some(i) = shown.iter().position(|&s| s == motor).filter(|_| shown.len() > 1) {
        let color = Picker::column_color(i, shown.len());
        parts.push(
            container(Space::new())
                .width(6)
                .height(6)
                .style(move |t: &Theme| container::Style {
                    background: Some(Background::Color(color.resolve(theme::tokens(t)))),
                    ..container::Style::default()
                })
                .boxed(),
        );
    }
    parts.push(name.boxed());
    let first = row(parts).spacing(SPACE_2 - 2.0).align_y(Center);
    let second = text(subline(p, ctx, motor)).size(SUB_SIZE).style(theme::faint).wrapping(iced::widget::text::Wrapping::None);
    let motor_cell = container(column![first, second].spacing(1)).width(Fill).clip(true);
    let impulse = format!("{} {} {}", motor_search::class_of(m), coarse(m.total_impulse(), Quantity::Impulse, units), symbol(Quantity::Impulse, units));
    let mut cells: Vec<Element<'a, Message>> = vec![motor_cell.boxed(), cell(impulse, W_IMPULSE, dim)];
    if cols.thrust {
        cells.push(cell(format!("{} {}", coarse(m.average_thrust(), Quantity::Force, units), symbol(Quantity::Force, units)), W_THRUST, dim));
    }
    if cols.burn {
        cells.push(cell(format!("{} {}", coarse(m.burn_time(), Quantity::Time, units), symbol(Quantity::Time, units)), W_BURN, dim));
    }
    if cols.delays {
        cells.push(cell(motor_search::delays_label(m).trim_end_matches(" adj").to_string(), W_DELAYS, dim));
    }
    cells.push(performance(p, ctx, motor, bands));
    let content = row(cells).spacing(GAP).align_y(Center);
    framed(content.boxed(), picked, Some(Message::Select(motor)), Some(Message::Pin(motor)), (!dim).then_some(Message::UseMotor(motor)))
}

/// One live search result: the same columns as a local row, and its status where the performance goes (to download, already
/// here, downloading, discontinued, or no curve to download). A result that would not fit the mount is faint.
fn remote_row<'a>(
    index: usize,
    m: &RemoteMotor,
    known: Option<MotorOrigin>,
    pending: Option<&str>,
    problem: Option<&'static str>,
    ctx: &Ctx,
    cols: Cols,
) -> Element<'a, Message> {
    let dim = problem.is_some() || (m.data_files == 0 && known != Some(MotorOrigin::Downloaded));
    let units = ctx.units;
    let status: Element<'a, Message> = if pending == Some(m.motor_id.as_str()) {
        row![spinner(10.0), text("Downloading").font(MONO).size(NUM_SIZE).style(theme::muted)].spacing(SPACE_2).align_y(Center).boxed()
    } else if let Some(reason) = problem {
        text(reason).font(MONO).size(NUM_SIZE).style(theme::faint).boxed()
    } else {
        let (word, style): (&str, fn(&Theme) -> iced::widget::text::Style) = match known {
            Some(MotorOrigin::Downloaded) => ("downloaded", theme::muted),
            _ if m.data_files == 0 => ("no curve", theme::faint),
            Some(_) => ("in catalogue", theme::muted),
            None if m.availability.eq_ignore_ascii_case("oop") => ("discontinued", theme::faint),
            None => ("download", accent),
        };
        text(word).font(MONO).size(NUM_SIZE).style(style).boxed()
    };
    let name = text(m.designation.clone()).font(MONO).size(NAME_SIZE).style(tone(dim)).wrapping(iced::widget::text::Wrapping::None);
    let sub = format!("{} · {} × {}", m.manufacturer, coarse(m.diameter, Quantity::Length, units), coarse(m.length, Quantity::Length, units));
    let second = text(sub).size(SUB_SIZE).style(theme::faint).wrapping(iced::widget::text::Wrapping::None);
    let impulse = format!("{} {} {}", m.impulse_class, coarse(m.total_impulse, Quantity::Impulse, units), symbol(Quantity::Impulse, units));
    let mut cells: Vec<Element<'a, Message>> = vec![container(column![name, second].spacing(1)).width(Fill).clip(true).boxed(), cell(impulse, W_IMPULSE, dim)];
    if cols.thrust {
        cells.push(cell(format!("{} {}", coarse(m.average_thrust, Quantity::Force, units), symbol(Quantity::Force, units)), W_THRUST, dim));
    }
    if cols.burn {
        cells.push(cell(format!("{} {}", coarse(m.burn_time, Quantity::Time, units), symbol(Quantity::Time, units)), W_BURN, dim));
    }
    if cols.delays {
        cells.push(cell(remote_delays(m), W_DELAYS, dim));
    }
    cells.push(container(status).width(W_PERF).boxed());
    framed(row(cells).spacing(GAP).align_y(Center).boxed(), false, (!dim && pending.is_none()).then_some(Message::Pick(index)), None, None)
}

/// A live result's delays in a few characters, as the table writes a local motor's: `P`, `7`, `4–10`.
fn remote_delays(m: &RemoteMotor) -> String {
    let listed: Vec<&str> = m.delays.split(',').map(str::trim).filter(|d| !d.is_empty()).collect();
    match listed.as_slice() {
        [] => "P".to_string(),
        [only] => (*only).to_string(),
        [first, .., last] => format!("{first}–{last}"),
    }
}
