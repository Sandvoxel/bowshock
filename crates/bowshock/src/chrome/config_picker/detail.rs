//! The detail pane of the motor chooser (its right region): the highlighted motor's thrust curve, what this rocket does with it
//! (the quick flight), its ejection delay (drilling an adjustable motor as the inspector does, with the optimum delay of the quick
//! flight and a one-click suggestion, or the plug) and its specs. With motors pinned the curves overlay and the numbers read side
//! by side, one column each.

use bowshock_motors::search as motor_search;
use bowshock_motors::Motor;
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Background, Center, Element, Fill, Theme, Widget};

use super::quick::Quick;
use super::{coarse, fine, number, symbol, Choice, Message, Picker, MAX_PINS};
use crate::app::ui::label;
use crate::app::Ctx;
use crate::build::inspector::drill::{Limit, Tool};
use crate::build::inspector::health;
use crate::simulate::flight::MIN_RAIL_EXIT;
use crate::theme::{self, MONO, SANS_MEDIUM};
use crate::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use crate::units::Quantity;
use crate::widgets::button::{button as action, Weight};
use crate::widgets::chip::{chip, Severity};
use crate::widgets::field::checkbox;
use crate::widgets::plot::PlotView;
use crate::widgets::spinner::spinner;
use crate::widgets::unit_input::unit_input;

/// Width of the label column of a spec line, px.
const LABEL_W: f32 = 96.0;
/// Width of the label column of the side-by-side table, px.
const COMPARE_LABEL_W: f32 = 112.0;
/// Height of the thrust curve, px.
const CURVE_H: f32 = 156.0;

/// A time as the delay rows show it: whole seconds when it is whole (`4 s`), else one decimal.
fn secs(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{:.0} s", v.round())
    } else {
        format!("{v:.1} s")
    }
}

/// A line of the pane: a muted label and its value.
fn kv<'a>(name: &'static str, value: Element<'a, Message>) -> Element<'a, Message> {
    row![container(text(name).size(TEXT_BODY).style(theme::muted).wrapping(iced::widget::text::Wrapping::None)).width(LABEL_W), value]
        .spacing(SPACE_2)
        .align_y(Center)
        .boxed()
}

/// A mono value.
fn value<'a>(content: String) -> Element<'a, Message> {
    text(content).font(MONO).size(12.0).style(theme::ink).boxed()
}

/// A section: its small label over its lines.
fn section<'a>(name: &'static str, lines: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    column![label(name), column(lines).spacing(SPACE_1 + 2.0)].spacing(SPACE_2).boxed()
}

/// The pane.
pub(super) fn view<'a>(p: &'a Picker, ctx: &'a Ctx) -> Element<'a, Message> {
    let shown = p.shown(ctx);
    if shown.is_empty() {
        let hint = "Pick a motor to see its thrust curve, how this rocket flies with it and its specs. P pins a motor to compare.";
        return container(text(hint).size(TEXT_BODY).style(theme::faint)).padding(SPACE_3).width(Fill).boxed();
    }
    let motors = &ctx.physics.motors().motors;
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    if let Some(choice) = p.chosen(ctx) {
        body.push(head(p, &motors[choice.motor], choice.motor));
    }
    if shown.len() > 1 {
        body.push(columns(p, ctx, &shown));
    }
    body.push(container(PlotView::new(&p.curve.0, &p.curve.1).element().map(Message::Plot)).width(Fill).height(CURVE_H).boxed());
    // One motor: what the rocket does with it, its delay, then its specs. Several: their numbers side by side first.
    if shown.len() == 1 {
        body.push(rocket(p, ctx, shown[0]));
    } else {
        body.push(specs(p, ctx, &shown));
    }
    if let Some(choice) = p.chosen(ctx) {
        body.extend(delay(p, ctx, choice));
    }
    if shown.len() == 1 {
        body.push(specs(p, ctx, &shown));
    }
    scrollable(container(column(body).spacing(SPACE_3 + 2.0)).padding(SPACE_3).width(Fill))
        .direction(theme::thin_scrollbar())
        .style(theme::scroll)
        .width(Fill)
        .height(Fill)
        .boxed()
}

/// The motor's name, its maker and type, and the pin button.
fn head<'a>(p: &Picker, motor: &Motor, index: usize) -> Element<'a, Message> {
    let kind = match motor.thrustcurve.as_ref().map(|i| i.motor_type.to_ascii_lowercase()).as_deref() {
        Some("su") => "single-use",
        Some("reload") => "reload",
        Some("hybrid") => "hybrid",
        _ => "",
    };
    let sub = [motor.manufacturer.as_str(), kind].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ");
    let names = column![
        text(motor.designation.clone()).font(SANS_MEDIUM).size(15).wrapping(iced::widget::text::Wrapping::None),
        text(sub).size(TEXT_BODY).style(theme::muted).wrapping(iced::widget::text::Wrapping::None),
    ]
    .spacing(1);
    let pinned = p.is_pinned(index);
    let pin: Element<'a, Message> = if pinned {
        action("Unpin", Weight::Ghost).key("P").on_press(Message::Pin(index)).into()
    } else if p.pinned.len() >= MAX_PINS {
        action("Pin", Weight::Ghost).key("P").disabled("Three motors are pinned: unpin one first").into()
    } else {
        action("Pin", Weight::Ghost).key("P").tooltip("Pin to compare: curves overlay and numbers read side by side").on_press(Message::Pin(index)).into()
    };
    row![container(names).width(Fill).clip(true), pin].align_y(Center).spacing(SPACE_2).boxed()
}

/// The motors compared, each with the colour of its curve: the picked one, then the pinned ones, a click on a pinned name
/// highlights it and a mark unpins it.
fn columns<'a>(p: &Picker, ctx: &Ctx, shown: &[usize]) -> Element<'a, Message> {
    let motors = &ctx.physics.motors().motors;
    let chips = shown.iter().enumerate().map(|(at, &m)| {
        let color = Picker::column_color(at, shown.len());
        let swatch = container(Space::new()).width(6).height(6).style(move |t: &Theme| container::Style {
            background: Some(Background::Color(color.resolve(theme::tokens(t)))),
            ..container::Style::default()
        });
        let name = button(text(motors[m].designation.clone()).font(MONO).size(11.5).style(theme::ink))
            .padding([2.0, 4.0])
            .style(theme::ghost)
            .on_press(Message::Select(m));
        let mut chip = row![swatch, name].spacing(1).align_y(Center);
        if p.is_pinned(m) {
            chip = chip.push(button(text("\u{00D7}").size(TEXT_BODY).style(theme::muted)).padding([0.0, 4.0]).style(theme::ghost).on_press(Message::Pin(m)).boxed());
        }
        chip.boxed()
    });
    row(chips).spacing(SPACE_2).wrap().boxed()
}

/// A chip for a rail-exit speed that is too low, `None` when it is fine.
fn rail_chip<'a>(rail: f64) -> Option<Element<'a, Message>> {
    if rail <= 0.0 {
        Some(chip(Severity::Err, "never leaves the rail").into())
    } else if rail < MIN_RAIL_EXIT {
        Some(chip(Severity::Warn, "slow off the rail").into())
    } else {
        None
    }
}

/// A chip for a margin outside the document's bands, `None` when it is inside.
fn margin_chip<'a>(ctx: &Ctx, margin: f64) -> Option<Element<'a, Message>> {
    let bands = ctx.doc.rocket().stability_bands();
    if margin < bands.marginal {
        Some(chip(Severity::Err, "unstable").into())
    } else if margin < bands.stable {
        Some(chip(Severity::Warn, "marginal").into())
    } else if margin > bands.over {
        Some(chip(Severity::Warn, "over-stable").into())
    } else {
        None
    }
}

/// A value with an optional chip after it.
fn with_chip<'a>(content: String, chip: Option<Element<'a, Message>>) -> Element<'a, Message> {
    let mut line = row![value(content)].spacing(SPACE_2).align_y(Center);
    if let Some(chip) = chip {
        line = line.push(chip);
    }
    line.boxed()
}

/// What this rocket does with the motor: the quick flight's numbers, a spinner while it is on its way, or why it cannot fly.
fn rocket<'a>(p: &Picker, ctx: &Ctx, motor: usize) -> Element<'a, Message> {
    let units = ctx.units;
    if let Some(problem) = p.problems.get(motor).copied().flatten() {
        return section("THIS ROCKET", vec![text(format!("{problem}: it cannot be used in this mount.")).size(TEXT_BODY).style(super::err_text).boxed()]);
    }
    let lines: Vec<Element<'a, Message>> = match p.quick_of(ctx, motor) {
        None => vec![row![spinner(12.0), text("Flying it…").size(TEXT_BODY).style(theme::faint)].spacing(SPACE_2).align_y(Center).boxed()],
        Some(None) => vec![text("This rocket cannot fly with it.").size(TEXT_BODY).style(theme::muted).boxed()],
        Some(Some(q)) => {
            let with = |n: String, quantity: Quantity| format!("{n} {}", symbol(quantity, units));
            vec![
                kv("Apogee", value(with(coarse(q.apogee, Quantity::Altitude, units), Quantity::Altitude))),
                kv("Max velocity", value(with(coarse(q.max_velocity, Quantity::Velocity, units), Quantity::Velocity))),
                kv("Rail exit", with_chip(with(coarse(q.rail_exit, Quantity::Velocity, units), Quantity::Velocity), rail_chip(q.rail_exit))),
                kv("Off the rail", with_chip(format!("{} cal", number(q.stability, 1)), margin_chip(ctx, q.stability))),
            ]
        }
    };
    section("THIS ROCKET", lines)
}

/// The ejection delay of the picked motor: the plug, and for a motor with a delay element the drilling (an adjustable one) or
/// the listed delays, the time it fires at, and the optimum of the quick flight with a suggestion.
fn delay<'a>(p: &Picker, ctx: &Ctx, choice: Choice) -> Option<Element<'a, Message>> {
    let motor = &ctx.physics.motors().motors[choice.motor];
    if p.problems.get(choice.motor).copied().flatten().is_some() {
        return None;
    }
    if motor.delays.is_empty() {
        return Some(section("EJECTION DELAY", vec![text("No ejection charge is listed: it flies plugged.").size(TEXT_BODY).style(theme::muted).boxed()]));
    }
    let plugged = choice.delay.is_infinite();
    let mut lines: Vec<Element<'a, Message>> = vec![checkbox("Plugged (no ejection charge)", plugged, Message::Plugged)];
    if plugged {
        return Some(section("EJECTION DELAY", lines));
    }
    let set = choice.delay;
    let tool = Tool::of(motor, p.shipped_of(ctx, choice));
    match &tool {
        Some(tool) => {
            lines.push(kv("Shipped delay", value(secs(tool.shipped))));
            let step = |mark: &'static str, tip: &'static str, to: Option<f64>| -> Element<'a, Message> {
                let mut b = action(mark, Weight::Ghost).tooltip(tip);
                if let Some(to) = to {
                    b = b.on_press(Message::Delay(to));
                }
                b.into()
            };
            let off = tool.off(set);
            let drilled = value(off.map_or_else(|| "—".to_string(), secs));
            let drilled = if off.is_some() { drilled } else { text("—").font(MONO).size(12.0).style(theme::muted).boxed() };
            let max = text(format!("max {}", secs(tool.max_off()))).size(TEXT_LABEL).style(theme::faint).wrapping(iced::widget::text::Wrapping::None);
            lines.push(kv(
                "Drill off",
                row![
                    step("\u{2212}", "Drill less: a longer delay", tool.step(set, false)),
                    container(drilled).center_x(34),
                    step("+", "Drill more: a shorter delay", tool.step(set, true)),
                    max,
                ]
                .spacing(SPACE_1)
                .align_y(Center)
                .boxed(),
            ));
        }
        None => {
            let stops = motor.delays.iter().map(|&d| {
                let active = (d - set).abs() < 1e-9;
                let t = text(secs(d)).font(MONO).size(11.5).style(theme::ink);
                button(t).padding([2.0, 6.0]).style(theme::segment(active)).on_press(Message::Delay(d)).boxed()
            });
            lines.push(kv("Listed", row(stops).spacing(1).wrap().boxed()));
        }
    }
    lines.push(
        unit_input("Fires at", set, Quantity::Time, &ctx.units)
            .label_width(LABEL_W)
            .on_commit(Message::Delay)
            .boxed(),
    );
    // The optimum matters for the stage whose ejection fires at apogee: the last one.
    let last = ctx.physics.stages().last().map_or(1, |s| s.index);
    if p.stage == last {
        if let Some(Some(q)) = p.quick_of(ctx, choice.motor).filter(|q| q.is_some_and(|q| q.optimum_delay.is_finite())) {
            lines.extend(optimum(set, q, motor, tool.as_ref()));
        }
    }
    Some(section("EJECTION DELAY", lines))
}

/// The optimum delay with how far the set delay is off, and for an adjustable motor the cut that gets closest with an Apply
/// button, else the listed delay nearest it with a button.
fn optimum<'a>(set: f64, q: Quick, motor: &Motor, tool: Option<&Tool>) -> Vec<Element<'a, Message>> {
    let tip = health::delay_tip(q.optimum_delay, set, Some(&motor.delays));
    let (severity, words) = tip.chip.clone();
    let tag: Element<'a, Message> = chip(severity, words).into();
    let head = row![value(secs(tip.optimum)), tag].spacing(SPACE_2).align_y(Center);
    let mut lines = vec![kv("Optimum", head.boxed())];
    if let Some(tool) = tool {
        let s = tool.suggest(q.optimum_delay);
        let how = if s.early.abs() < 0.05 {
            "on time".to_string()
        } else if s.early > 0.0 {
            format!("{:.1} s early", s.early)
        } else {
            format!("{:.1} s late", -s.early)
        };
        let (line, warn) = match s.limit {
            Limit::None if s.off < 1e-9 => (format!("Leave undrilled: {} ({how})", secs(s.fires)), false),
            Limit::None => (format!("Drill {} off \u{2192} {} ({how})", secs(s.off), secs(s.fires)), false),
            Limit::NeedsMore { needs } => (format!("It needs {} off, the tool takes {}: shortest is {} ({how})", secs(needs), secs(s.off), secs(s.fires)), true),
            Limit::TooShort => (format!("Past the {} supplied ({how}): pick a longer-delay motor", secs(s.fires)), true),
        };
        let line = text(line).size(TEXT_LABEL).width(Fill);
        let line = if warn { line.style(theme::colored(|t| t.warn)) } else { line.style(theme::muted) };
        let mut parts: Vec<Element<'a, Message>> = vec![line.boxed()];
        if s.limit != Limit::TooShort && (s.fires - set).abs() > 1e-6 {
            parts.push(action("Apply", Weight::Secondary).tooltip(format!("Fire at {}", secs(s.fires))).on_press(Message::Delay(s.fires)).into());
        }
        lines.push(row(parts).spacing(SPACE_2).align_y(Center).boxed());
    } else if let Some(nearest) = tip.nearest.filter(|n| (n - set).abs() > 1e-9) {
        let note = text(format!("{} is the nearest listed delay", secs(nearest))).size(TEXT_LABEL).style(theme::muted).width(Fill);
        let use_it: Element<'a, Message> = action("Use it", Weight::Secondary).on_press(Message::Delay(nearest)).into();
        lines.push(row![note, use_it].spacing(SPACE_2).align_y(Center).boxed());
    }
    lines
}

/// One line of the spec table: a label, its unit and a cell per motor.
pub(super) struct Spec {
    pub(super) name: &'static str,
    /// The unit shown with the label when several motors share a row (a single motor's cell carries its own).
    pub(super) unit: String,
    pub(super) cells: Vec<String>,
}

/// The cell of one motor's quick flight: `f` of the answer, `…` while it is on its way and `—` when there is none.
fn quick_cell(answer: Option<Option<Quick>>, f: impl Fn(Quick) -> String) -> String {
    match answer {
        None => "…".to_string(),
        Some(None) => "—".to_string(),
        Some(Some(q)) => f(q),
    }
}

/// The spec lines of `motors`. With one motor the cells carry their units and the lines are what is known about it; with several
/// the units move to the labels and the quick flights' numbers join the table.
pub(super) fn spec_lines(p: &Picker, ctx: &Ctx, motors: &[usize]) -> Vec<Spec> {
    let db = &ctx.physics.motors().motors;
    let units = ctx.units;
    let several = motors.len() > 1;
    let mut lines: Vec<Spec> = Vec::new();
    let mut add = |name: &'static str, quantity: Option<Quantity>, cell: &dyn Fn(&Motor) -> String| {
        let unit = if several { quantity.map_or_else(String::new, |q| symbol(q, units).to_string()) } else { String::new() };
        let cells = motors
            .iter()
            .map(|&m| {
                let c = cell(&db[m]);
                match (several, quantity) {
                    (false, Some(q)) => format!("{c} {}", symbol(q, units)),
                    _ => c,
                }
            })
            .collect();
        lines.push(Spec { name, unit, cells });
    };
    add("Total impulse", Some(Quantity::Impulse), &|m| {
        let class = motor_search::class_of(m);
        if several {
            coarse(m.total_impulse(), Quantity::Impulse, units)
        } else {
            format!("{class} · {}", coarse(m.total_impulse(), Quantity::Impulse, units))
        }
    });
    add("Average thrust", Some(Quantity::Force), &|m| coarse(m.average_thrust(), Quantity::Force, units));
    add("Peak thrust", Some(Quantity::Force), &|m| coarse(m.max_thrust(), Quantity::Force, units));
    add("Burn time", Some(Quantity::Time), &|m| fine(m.burn_time(), Quantity::Time, units));
    add("Propellant", Some(Quantity::Mass), &|m| fine(m.propellant_mass, Quantity::Mass, units));
    add("Loaded mass", Some(Quantity::Mass), &|m| fine(m.total_mass, Quantity::Mass, units));
    if several {
        add("Length", Some(Quantity::Length), &|m| coarse(m.length, Quantity::Length, units));
        add("Diameter", Some(Quantity::Length), &|m| coarse(m.diameter, Quantity::Length, units));
    } else {
        add("Size", None, &|m| {
            format!("\u{00D8}{} × {} {}", coarse(m.diameter, Quantity::Length, units), coarse(m.length, Quantity::Length, units), symbol(Quantity::Length, units))
        });
    }
    add("Delays", None, &|m| {
        let label = motor_search::delays_label(m);
        // Side by side there is no room for the `adj` of an adjustable delay: the detail's delay section says it.
        if several { label.trim_end_matches(" adj").to_string() } else { label }
    });
    if several {
        let flights: Vec<Option<Option<Quick>>> = motors.iter().map(|&m| p.quick_of(ctx, m)).collect();
        let mut quick = |name: &'static str, quantity: Quantity, f: &dyn Fn(Quick) -> String| {
            let cells = flights.iter().map(|&a| quick_cell(a, f)).collect();
            lines.push(Spec { name, unit: symbol(quantity, units).to_string(), cells });
        };
        quick("Apogee", Quantity::Altitude, &|q| coarse(q.apogee, Quantity::Altitude, units));
        quick("Max velocity", Quantity::Velocity, &|q| coarse(q.max_velocity, Quantity::Velocity, units));
        quick("Rail exit", Quantity::Velocity, &|q| coarse(q.rail_exit, Quantity::Velocity, units));
        quick("Off the rail", Quantity::Calibers, &|q| number(q.stability, 1));
        quick("Optimum delay", Quantity::Time, &|q| if q.optimum_delay.is_finite() { number(q.optimum_delay, 1) } else { "—".to_string() });
    } else if let Some(info) = db[motors[0]].thrustcurve.as_ref() {
        let kind = match info.motor_type.to_ascii_lowercase().as_str() {
            "su" => "single-use",
            "reload" => "reload",
            "hybrid" => "hybrid",
            _ => "",
        };
        let mut extra = |name: &'static str, text: String| {
            if !text.is_empty() {
                lines.push(Spec { name, unit: String::new(), cells: vec![text] });
            }
        };
        extra("Maker", if info.manufacturer_name.is_empty() { db[motors[0]].manufacturer.clone() } else { info.manufacturer_name.clone() });
        extra("Case", if info.case_info.is_empty() { kind.to_string() } else { format!("{} ({kind})", info.case_info) });
        extra("Propellant type", info.propellant.clone());
        extra("Certified by", short_org(&info.cert_org));
        extra("Availability", if info.out_of_production() { "discontinued".to_string() } else { info.availability.clone() });
        extra(
            "Curve from",
            match info.data_source.as_str() {
                "cert" => "certification test".to_string(),
                "mfr" => "the manufacturer".to_string(),
                "user" => "a user".to_string(),
                other => other.to_string(),
            },
        );
    }
    lines
}

/// A certifying organisation in a word or two.
fn short_org(org: &str) -> String {
    let lower = org.to_ascii_lowercase();
    if lower.contains("tripoli") {
        "Tripoli".to_string()
    } else if lower.contains("national association of rocketry") {
        "NAR".to_string()
    } else if lower.contains("canadian") {
        "CAR".to_string()
    } else {
        org.to_string()
    }
}

/// The specs: one column per motor, named in its plot colour when there are several.
fn specs<'a>(p: &Picker, ctx: &Ctx, shown: &[usize]) -> Element<'a, Message> {
    let db = &ctx.physics.motors().motors;
    let several = shown.len() > 1;
    let mut lines: Vec<Element<'a, Message>> = Vec::new();
    if several {
        let names = shown.iter().enumerate().map(|(i, &m)| {
            let color = Picker::column_color(i, shown.len());
            let t = text(db[m].designation.clone()).font(MONO).size(11.0).wrapping(iced::widget::text::Wrapping::None).style(move |th: &Theme| {
                iced::widget::text::Style { color: Some(color.resolve(theme::tokens(th))), selection: None }
            });
            container(t).width(Fill).clip(true).boxed()
        });
        lines.push(row![Space::new().width(COMPARE_LABEL_W)].extend(names).spacing(SPACE_2).boxed());
    }
    for spec in spec_lines(p, ctx, shown) {
        let wide = if several { COMPARE_LABEL_W } else { LABEL_W };
        let unit = text(spec.unit.clone()).font(MONO).size(10.0).style(theme::faint).wrapping(iced::widget::text::Wrapping::None);
        let name = text(spec.name).size(TEXT_BODY).style(theme::muted).wrapping(iced::widget::text::Wrapping::None);
        let cells = spec.cells.into_iter().map(|c| {
            let t = text(c).font(MONO).size(if several { 11.5 } else { 12.0 }).style(theme::ink);
            let t = if several { t.wrapping(iced::widget::text::Wrapping::None) } else { t };
            container(t).width(Fill).clip(several).boxed()
        });
        let label = container(row![name, unit].spacing(SPACE_1).align_y(Center)).width(wide).clip(true);
        lines.push(row![label].extend(cells).spacing(SPACE_2).align_y(Center).boxed());
    }
    section("SPECS", lines)
}
