//! The detail pane of the motor chooser: the highlighted motor's thrust curve, the quick flight, its delay (read-only) and its
//! specs. With motors pinned the curves overlay and the numbers read side by side.

use bowshock_motors::search as motor_search;
use bowshock_motors::Motor;
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Background, Center, Element, Fill, Theme, Widget};

use super::quick::Quick;
use super::{coarse, fine, number, rail_speed, symbol, Choice, Message, Picker, MAX_PINS};
use bowshock_app_core::checks::Id;
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO, SANS_MEDIUM};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui::label;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button as action, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::plot::PlotView;
use bowshock_ui::widgets::spinner::spinner;
use bowshock_ui::widgets::unit_input::unit_input;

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
    let shown = p.shown();
    let motors = &ctx.physics.motors().motors;
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    if let Some(choice) = p.chosen() {
        body.push(head(p, &motors[choice.motor], choice.motor));
        if shown.len() > 1 && p.problems[choice.motor].is_some() {
            body.push(rocket(p, ctx, choice.motor));
        }
    }
    if shown.len() > 1 {
        body.push(columns(p, ctx, &shown));
    }
    if shown.is_empty() {
        let hint = "Pick a motor to see its thrust curve, how this rocket flies with it and its specs. P pins a motor to compare.";
        body.push(text(hint).size(TEXT_BODY).style(theme::faint).boxed());
    } else {
        body.push(container(PlotView::new(&p.curve.0, &p.curve.1).element().map(Message::Plot)).width(Fill).height(CURVE_H).boxed());
    }
    // One motor: what the rocket does with it, its delay, then its specs. Several: their numbers side by side first.
    if shown.len() == 1 {
        body.push(rocket(p, ctx, shown[0]));
    } else if !shown.is_empty() {
        body.push(specs(p, ctx, &shown));
    }
    if let Some(choice) = p.chosen() {
        body.extend(delay(p, ctx, choice));
    }
    if shown.len() == 1 {
        body.push(specs(p, ctx, &shown));
    }
    body.extend(ballast(p, ctx));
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
        let swatch = container(Space::new())
            .width(6)
            .height(6)
            .style(move |t: &Theme| container::Style { background: Some(Background::Color(color.resolve(theme::tokens(t)))), ..container::Style::default() });
        let name = button(text(motors[m].designation.clone()).font(MONO).size(11.5).style(theme::ink))
            .padding([2.0, 4.0])
            .style(theme::ghost)
            .on_press(Message::Select(m));
        let mut chip = row![swatch, name].spacing(1).align_y(Center);
        if p.is_pinned(m) {
            chip = chip
                .push(button(text("\u{00D7}").size(TEXT_BODY).style(theme::muted)).padding([0.0, 4.0]).style(theme::ghost).on_press(Message::Pin(m)).boxed());
        }
        chip.boxed()
    });
    row(chips).spacing(SPACE_2).wrap().boxed()
}

/// A chip for a rail-exit speed that is too low, `None` when it is fine.
fn rail_chip<'a>(ctx: &Ctx, rail: f64) -> Option<Element<'a, Message>> {
    if !ctx.effective_checks().on(Id::RailExit) {
        None
    } else if rail <= 0.0 {
        Some(chip(Severity::Err, "never leaves the rail").into())
    } else if rail < ctx.effective_checks().rail_exit() {
        Some(chip(Severity::Warn, "slow off the rail").into())
    } else {
        None
    }
}

/// A chip for a margin outside the document's bands, `None` when it is inside.
fn margin_chip<'a>(ctx: &Ctx, margin: f64) -> Option<Element<'a, Message>> {
    let bands = ctx.doc.rocket().stability_bands();
    if !ctx.effective_checks().on(Id::Stability) {
        None
    } else if margin < bands.marginal {
        Some(chip(Severity::Err, "unstable").into())
    } else if margin < bands.stable {
        Some(chip(Severity::Warn, "marginal").into())
    } else if margin > bands.over {
        Some(chip(Severity::Warn, "over-stable").into())
    } else {
        None
    }
}

/// A value with an optional chip after it; the chip goes under the value when the pane is too narrow for both.
fn with_chip<'a>(content: String, chip: Option<Element<'a, Message>>) -> Element<'a, Message> {
    let mut line = row![value(content)].spacing(SPACE_2).align_y(Center);
    if let Some(chip) = chip {
        line = line.push(chip);
    }
    line.wrap().vertical_spacing(SPACE_1).boxed()
}

/// What this rocket does with the motor: the quick flight's numbers, a spinner while it is on its way, or why it cannot fly.
fn rocket<'a>(p: &Picker, ctx: &Ctx, motor: usize) -> Element<'a, Message> {
    let units = ctx.units;
    if let Some(problem) = p.problems.get(motor).copied().flatten() {
        return section("THIS ROCKET", vec![text(format!("{problem}: cannot be newly assigned.")).size(TEXT_BODY).style(super::err_text).boxed()]);
    }
    let mut lines: Vec<Element<'a, Message>> = match p.quick_of(ctx, motor) {
        None => vec![row![spinner(12.0), text("Flying it…").size(TEXT_BODY).style(theme::faint)].spacing(SPACE_2).align_y(Center).boxed()],
        Some(None) => vec![text("This rocket cannot fly with it.").size(TEXT_BODY).style(theme::muted).boxed()],
        Some(Some(q)) => {
            let with = |n: String, quantity: Quantity| format!("{n} {}", symbol(quantity, units));
            vec![
                kv("Apogee", value(with(coarse(q.apogee, Quantity::Altitude, units), Quantity::Altitude))),
                kv("Max velocity", value(with(coarse(q.max_velocity, Quantity::Velocity, units), Quantity::Velocity))),
                kv(
                    "Rail exit",
                    with_chip(with(rail_speed(q.rail_exit, units, ctx.effective_checks().rail_exit()), Quantity::Velocity), rail_chip(ctx, q.rail_exit)),
                ),
                kv("Off the rail", with_chip(format!("{} cal", number(q.stability, 1)), margin_chip(ctx, q.stability))),
            ]
        }
    };
    if let Some((from, to)) = p.adapters.get(motor).copied().flatten() {
        lines.insert(0, kv("Adapter", value(format!("{from}→{to} mm (AeroPack)"))));
    }
    section("THIS ROCKET", lines)
}

/// The ejection delay the picked motor goes in with, read-only: the Inspector's Motor and ejection section is the one place a
/// delay is edited.
fn delay<'a>(p: &Picker, ctx: &Ctx, choice: Choice) -> Option<Element<'a, Message>> {
    let motor = &ctx.physics.motors().motors[choice.motor];
    if p.problems.get(choice.motor).copied().flatten().is_some() {
        return None;
    }
    let fires = if motor.delays.is_empty() || choice.delay.is_infinite() { "Plugged (no ejection charge)".to_string() } else { secs(choice.delay) };
    let hint = text("Change it in the Inspector, under Motor and ejection.").size(TEXT_LABEL).style(theme::faint);
    Some(section("EJECTION", vec![kv("Fires at", value(fires)), hint.boxed()]))
}

/// The ballast of the configuration being edited: a mass and its station, the only editor of it. A new configuration starts
/// without ballast, so the section only exists when editing.
fn ballast<'a>(p: &Picker, ctx: &Ctx) -> Option<Element<'a, Message>> {
    let ballast = p.editing.as_ref()?.ballast;
    let mass = unit_input("Mass", ballast.map_or(0.0, |b| b.mass), Quantity::Mass, &ctx.units).label_width(LABEL_W).on_commit(Message::BallastMass).boxed();
    let mut lines = vec![mass];
    if let Some(b) = ballast {
        lines.push(unit_input("Station", b.station, Quantity::Length, &ctx.units).label_width(LABEL_W).on_commit(Message::BallastStation).boxed());
    }
    Some(section("BALLAST", lines))
}

/// One line of the spec table: a label, its unit and a cell per motor.
pub struct Spec {
    pub name: &'static str,
    /// The unit shown with the label when several motors share a row (a single motor's cell carries its own).
    pub(super) unit: String,
    pub cells: Vec<String>,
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
pub fn spec_lines(p: &Picker, ctx: &Ctx, motors: &[usize]) -> Vec<Spec> {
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
    // The numbers above and below are the motor as it flies (`Motor::certified_scale`); where the data file's own impulse reads differently it is shown too.
    let file_differs = |m: &Motor| differs(m.file_impulse(), m.total_impulse());
    if several && motors.iter().any(|&m| file_differs(&db[m])) {
        add("Curve file", Some(Quantity::Impulse), &|m| if file_differs(m) { coarse(m.file_impulse(), Quantity::Impulse, units) } else { "—".to_string() });
    }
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
            format!(
                "\u{00D8}{} × {} {}",
                coarse(m.diameter, Quantity::Length, units),
                coarse(m.length, Quantity::Length, units),
                symbol(Quantity::Length, units)
            )
        });
    }
    add("Delays", None, &|m| {
        let label = motor_search::delays_label(m);
        // Side by side there is no room for the `adj` of an adjustable delay: the detail's delay section says it.
        if several {
            label.trim_end_matches(" adj").to_string()
        } else {
            label
        }
    });
    if several {
        let flights: Vec<_> = motors.iter().map(|&m| if p.problems[m].is_some() { Some(None) } else { p.quick_of(ctx, m) }).collect();
        let mut quick = |name: &'static str, quantity: Quantity, f: &dyn Fn(Quick) -> String| {
            let cells = flights.iter().map(|&a| quick_cell(a, f)).collect();
            lines.push(Spec { name, unit: symbol(quantity, units).to_string(), cells });
        };
        quick("Apogee", Quantity::Altitude, &|q| coarse(q.apogee, Quantity::Altitude, units));
        quick("Max velocity", Quantity::Velocity, &|q| coarse(q.max_velocity, Quantity::Velocity, units));
        quick("Rail exit", Quantity::Velocity, &|q| rail_speed(q.rail_exit, units, ctx.effective_checks().rail_exit()));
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
        let m = &db[motors[0]];
        let unit = symbol(Quantity::Impulse, units);
        if differs(m.file_impulse(), m.total_impulse()) {
            // the file was scaled to the certified impulse
            extra(
                "Curve file",
                format!(
                    "{} {unit}, flown at the certified {}",
                    coarse(m.file_impulse(), Quantity::Impulse, units),
                    coarse(m.total_impulse(), Quantity::Impulse, units)
                ),
            );
        } else if info.listed_impulse > 0.0 && differs(info.listed_impulse, m.total_impulse()) {
            // file and listing are too far apart to be the same motor's tests: the file is flown as it is
            extra("Listed", format!("{} {unit}; the curve file is flown as it is", coarse(info.listed_impulse, Quantity::Impulse, units)));
        }
    }
    lines
}

/// Whether two impulses of one motor (its data file's, its listing's, the one it flies) are worth telling apart: more than 1 % (most files are within that of
/// their listing, and the motor flies the listing).
fn differs(a: f64, b: f64) -> bool {
    (a - b).abs() > 0.01 * b.abs()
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
            let t = text(db[m].designation.clone())
                .font(MONO)
                .size(11.0)
                .wrapping(iced::widget::text::Wrapping::None)
                .style(move |th: &Theme| iced::widget::text::Style { color: Some(color.resolve(theme::tokens(th))), selection: None });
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
