//! Section 01 for internal parts: their rows, cluster, motor and ejection delay, and parachute deployment.

use bowshock_model::{ClusterLayout, DeployEvent, Dim, EventKind, InternalKind, InternalPart, MotorMount, MotorSlot, PartId};
use bowshock_motors::Motor;
use iced::widget::{container, row, text};
use iced::{Element, Fill, Widget};

use crate::build::inspector::edit::{Field, Trigger};
use crate::build::inspector::form::{choose, text_row};
use crate::build::inspector::separation;
use crate::build::inspector::Message;
use bowshock_app_core::checks::Id;
use bowshock_app_core::drill::{Limit, Suggestion, Tool};
use bowshock_app_core::health::{best_delay, delay_tip};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_2, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::{secs, Quantity};
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::chip::chip;
use bowshock_ui::widgets::disclosure::disclosure;
use bowshock_ui::widgets::field::labeled;
use bowshock_ui::widgets::segmented::segmented_fill;

use super::{dim, link_button, note, Params};

pub(super) fn internal<'a>(p: &Params<'a>, part: &InternalPart) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let res = p.rocket.resolved(part.id);
    let (outer, outer_auto, inner) = res.map_or((0.0, false, 0.0), |r| (r.outer_diameter, r.outer_auto, r.inner_diameter));
    let auto_outer = |label: &'static str| f.auto_or(label, outer, Quantity::Length, Field::AutoDiameter, outer_auto, Message::ResetAuto(Field::AutoDiameter));
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    match &part.kind {
        InternalKind::InnerTube { outer_diameter, thickness, length, motor_mount, overhang } => {
            rows.push(f.num("Length", *length, Quantity::Length, dim(Dim::Length)));
            rows.push(f.num("Outer Ø", *outer_diameter, Quantity::Length, dim(Dim::Diameter)));
            rows.push(f.num("Wall", *thickness, Quantity::Length, dim(Dim::Wall)));
            rows.push(f.derived("Inner Ø", inner, Quantity::Length, Field::BoreDiameter));
            rows.push(labeled("Motor mount", bowshock_ui::widgets::field::checkbox("Holds a motor", *motor_mount, Message::MotorMount)));
            if *motor_mount {
                rows.push(f.num("Overhang", *overhang, Quantity::Length, dim(Dim::Overhang)));
                rows.extend(motor_section(p));
            }
            rows.extend(cluster_section(p, part));
        }
        // The hole, the step and the hardware are in the Disc section.
        InternalKind::Bulkhead(b) => {
            rows.push(auto_outer("Outer Ø"));
            rows.push(f.num("Thickness", b.disc.thickness, Quantity::Length, dim(Dim::Thickness)));
        }
        InternalKind::Coupler { thickness, length, .. } => {
            rows.push(f.num("Length", *length, Quantity::Length, dim(Dim::Length)));
            rows.push(auto_outer("Outer Ø"));
            rows.push(f.num("Wall", *thickness, Quantity::Length, dim(Dim::Wall)));
            rows.push(f.derived("Inner Ø", inner, Quantity::Length, Field::BoreDiameter));
            rows.extend(crate::build::inspector::ejection::vent_rows(p, part.id));
            if part.kind.bay().is_none() {
                rows.push(crate::build::inspector::bay::make_row());
            }
        }
        InternalKind::Parachute { diameter, cd, line_count, line_length, packed_length, .. } => {
            rows.push(f.num("Canopy Ø", *diameter, Quantity::Length, Field::CanopyDiameter));
            if let Some(hint) = chute_size_hint(p, part, *diameter, *cd) {
                rows.push(ui::muted(hint, TEXT_LABEL));
            }
            rows.push(f.num("Drag coeff.", *cd, Quantity::Scalar, Field::Cd));
            rows.push(f.num("Lines", f64::from(*line_count), Quantity::Count, Field::LineCount));
            rows.push(f.num("Line length", *line_length, Quantity::Length, Field::LineLength));
            rows.push(f.num("Packed length", *packed_length, Quantity::Length, dim(Dim::PackedLength)));
            rows.push(auto_outer("Packed Ø"));
            rows.extend(deployment_rows(p, part.id));
            rows.extend(crate::build::inspector::recovery::device_rows(p, part.id));
        }
        InternalKind::Streamer { length, width, cd, .. } => {
            rows.push(f.num("Length", *length, Quantity::Length, Field::StreamerLength));
            rows.push(f.num("Width", *width, Quantity::Length, Field::StreamerWidth));
            rows.push(f.num("Drag coeff.", *cd, Quantity::Scalar, Field::Cd));
            rows.extend(deployment_rows(p, part.id));
            rows.extend(crate::build::inspector::recovery::device_rows(p, part.id));
        }
        InternalKind::ShockCord { length, packed_length } => {
            rows.push(f.num("Length", *length, Quantity::Length, Field::CordLength));
            rows.push(f.num("Packed length", *packed_length, Quantity::Length, dim(Dim::PackedLength)));
            rows.extend(crate::build::inspector::recovery::cord_rows(p, part.id));
        }
        InternalKind::MassComponent { mass, length, .. } => {
            rows.push(f.num("Mass", *mass, Quantity::Mass, Field::MassValue));
            rows.push(f.num("Length", *length, Quantity::Length, dim(Dim::Length)));
            rows.push(auto_outer("Diameter"));
        }
        InternalKind::EjectionCharge { .. } => {
            rows.extend(crate::build::inspector::ejection::rows(p, part.id));
        }
    }
    rows
}

/// Required canopy diameter for the active landing speed and energy limits (`D * v / v_target` from the flight, else dry-mass sea-level estimate).
fn chute_size_hint(p: &Params<'_>, part: &InternalPart, diameter: f64, cd: f64) -> Option<String> {
    let checks = p.form.ctx.effective_checks();
    let speed_on = checks.on(Id::LandingSpeed);
    let energy_on = checks.on(Id::LandingEnergy);
    if (!speed_on && !energy_on) || cd <= 0.0 {
        return None;
    }
    let name = part.display_name();
    let rates = p.flight.as_deref().map(|f| f.descent_rates.as_slice()).unwrap_or(&[]);
    let found = rates.iter().enumerate().find(|(_, (n, _))| *n == name);
    if name.to_ascii_lowercase().contains("drogue") || found.is_some_and(|(i, _)| i + 1 < rates.len()) {
        return None;
    }
    let mass = p.rocket.dry_mass().mass;
    let v_max = if speed_on { checks.landing_speed() } else { f64::INFINITY };
    let v_energy = if energy_on && mass > 0.0 { (2.0 * checks.value(Id::LandingEnergy) / mass).sqrt() } else { f64::INFINITY };
    let v_target = v_max.min(v_energy);
    if !v_target.is_finite() || v_target <= 0.0 {
        return None;
    }
    let needed = if let Some((_, (_, rate))) = found.filter(|(_, (_, r))| *r > 0.0 && diameter > 0.0) {
        diameter * (*rate / v_target)
    } else {
        if mass <= 0.0 {
            return None;
        }
        (8.0 * mass * 9.80665 / (std::f64::consts::PI * 1.225 * cd * v_target * v_target)).sqrt()
    };
    let u = p.form.ctx.units;
    let cap = if v_energy < v_max { " (energy cap)" } else { "" };
    Some(format!("Needs \u{2265} {} for \u{2264} {}{cap}", ui::with_unit(needed, Quantity::Length, u), ui::with_unit(v_target, Quantity::Velocity, u)))
}

/// A parachute's or streamer's trigger, altitude and delay in the active configuration, under a `PER CONFIG` head (the part's
/// own value is what a configuration without one gets).
fn deployment_rows<'a>(p: &Params<'a>, id: PartId) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let deploy = p.rocket.active_deployment(id).unwrap_or_default();
    let options: Vec<(Trigger, String)> = Trigger::ALL.iter().map(|t| (*t, t.name().to_string())).collect();
    let head = row![text("DEPLOYMENT").font(MONO).size(9.5).style(theme::muted), separation::badge("PER CONFIG")].spacing(SPACE_2).align_y(iced::Center);
    let mut rows = vec![container(head).padding([SPACE_2, 0.0]).boxed(), labeled("Deploys on", choose(options, &Trigger::of(deploy.event), Message::Trigger))];
    match deploy.event {
        DeployEvent::Altitude(h) => rows.push(f.num("Altitude", h, Quantity::Altitude, Field::DeployAltitude)),
        DeployEvent::SpeedBelow(v) => rows.push(f.num("Below speed", v, Quantity::Velocity, Field::DeploySpeed)),
        DeployEvent::TiltAbove(a) => rows.push(f.num("Tilt above", a, Quantity::Angle, Field::DeployTilt)),
        _ => {}
    }
    rows.push(f.num("Delay", deploy.delay, Quantity::Time, Field::DeployDelay));
    rows
}

/// The `Cluster` disclosure of an inner tube: its layout (a lone tube, or a row, ring, star or grid of identical tubes), the count, the pitch in tube
/// diameters and the turn, and a line when the tubes do not fit the airframe. A motor mount's motor is the motor of every tube.
fn cluster_section<'a>(p: &Params<'a>, part: &InternalPart) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let cluster = part.cluster_of();
    let layouts: Vec<(Option<ClusterLayout>, &str)> = std::iter::once((None, "Single")).chain(ClusterLayout::ALL.map(|l| (Some(l), l.name()))).collect();
    let mut rows = vec![labeled("Layout", segmented_fill(&layouts, cluster.map(|c| c.layout), Message::ClusterLayout))];
    if let Some(c) = cluster {
        rows.push(f.num("Motors", f64::from(c.count), Quantity::Count, Field::ClusterCount));
        rows.push(f.num("Spacing", c.spacing, Quantity::Scalar, Field::ClusterSpacing));
        rows.push(note("Pitch in tube diameters: 1 is touching"));
        rows.push(f.num("Rotation", c.rotation, Quantity::Angle, Field::ClusterRotation));
        let across = 2.0 * c.reach(p.rocket.resolved(part.id).map_or(0.0, |r| r.outer_diameter));
        let bore = p.rocket.inner_diameter_at(part.parent, part.offset + 0.5 * part.kind.extent()).unwrap_or(0.0);
        if bore > 0.0 && across > bore + 1e-4 {
            let words = format!("The tubes are {:.1} mm across: the bore is {:.1} mm", across * 1000.0, bore * 1000.0);
            rows.push(text(words).size(TEXT_LABEL).style(theme::colored(|t| t.warn)).width(Fill).boxed());
        }
    }
    let hint = cluster.map_or_else(|| "single".to_string(), |c| c.label().to_lowercase());
    vec![disclosure("Cluster", Some(hint), p.state.disclosed.is_open("cluster"), Message::Disclose("cluster"), rows)]
}

/// The `Motor and ejection` disclosure of a mount holding a motor, or the chooser for an empty mount.
fn motor_section<'a>(p: &Params<'a>) -> Vec<Element<'a, Message>> {
    let config = p.rocket.active_configuration();
    let Some(slot) = config.slot(p.id).filter(|s| s.motor.is_some()) else {
        let is_mount = p.rocket.motor_mounts().into_iter().any(|m| m.id == p.id);
        return if is_mount { vec![labeled("Motor", change_motor("Choose…", p.id))] } else { Vec::new() };
    };
    let designation = slot.fitted_label().unwrap_or_default();
    let rows = motor_rows(p, slot);
    let hint = designation;
    vec![disclosure("Motor and ejection", Some(hint), p.state.disclosed.is_open("motor"), Message::Disclose("motor"), rows)]
}

/// The button that opens the configuration picker on the active configuration, where motors are chosen.
fn change_motor<'a>(label: &'static str, mount: PartId) -> Element<'a, Message> {
    button(label, Weight::Ghost).small().tooltip("Choose the motor in the configuration picker").on_press(Message::OpenChooser(mount)).into()
}

/// The rows inside that disclosure for a mount holding a motor: the motor, one delay and its single fix, the ejection charge.
fn motor_rows<'a>(p: &Params<'a>, slot: &MotorSlot) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let config = p.rocket.active_configuration();
    let designation = slot.fitted_label().unwrap_or_default();
    let mount = p.rocket.motor_mounts().into_iter().find(|m| m.id == p.id);
    let pod_copies = mount.as_ref().filter(|m| m.pod.is_some()).map(|m| m.copies);
    // A pod's mount holds one motor per copy of the pod, a cluster one per tube.
    let shown = match mount.as_ref().map(MotorMount::motors) {
        Some(n) if n > 1 => format!("{designation} \u{00D7}{n}"),
        _ => designation,
    };
    let motor_line = row![text(shown).size(TEXT_BODY).style(theme::ink).width(Fill), change_motor("Change…", p.id)].spacing(SPACE_2).align_y(iced::Center);
    let mut rows = vec![labeled("Motor", motor_line.boxed())];
    let ctx = p.form.ctx;
    let motor = slot.motor.as_ref().and_then(|m| bowshock_sim::from_model::find_motor(ctx.physics.motors(), m));
    // A motor that lists no delays comes plugged: it has no ejection charge to set, plug or drill.
    let plugged_motor = motor.is_some_and(|m| m.delays.is_empty());
    if plugged_motor {
        rows.push(text_row("Ejection", "None (plugged motor)".to_string()));
    } else {
        rows.push(labeled("Ejection", bowshock_ui::widgets::field::checkbox("Plugged (no charge)", slot.is_plugged(), Message::Plug)));
    }
    if !slot.is_plugged() && !plugged_motor {
        let tool = motor.and_then(|m| Tool::of(m, slot.shipped));
        match (motor, &tool) {
            (Some(motor), Some(tool)) => rows.extend(drill_rows(p, slot, motor, tool)),
            _ => {
                rows.push(f.per_config("Ejection delay", slot.delay, Quantity::Time, Field::EjectionDelay));
                rows.extend(fixed_delay_note(motor, slot.delay));
            }
        }
        rows.extend(delay_tip_rows(p, slot.delay, slot.shipped, motor, tool.as_ref()));
    }
    let stage = p.state.stage_of_mount(p.rocket, p.id);
    if pod_copies.is_some() {
        rows.push(text_row("Ignition", format!("Lit with stage {stage}")));
    } else if stage > 1 {
        let lower = separation::stage_name(stage - 1, p.rocket.stages().len());
        rows.extend(separation::timing_rows(f, config, stage, EventKind::Ignition, &lower, true));
    }
    rows
}

/// The rows of an adjustable-delay motor (see [`drill`]): `Shipped delay`, a `Drill off` stepper over the tool's stops and
/// `Fires at`, with a muted note when it is not a stop.
fn drill_rows<'a>(p: &Params<'a>, slot: &MotorSlot, motor: &Motor, tool: &Tool) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let delay = slot.delay;
    let shipped = tool.shipped;
    let supplied = motor.shipped_delay().unwrap_or(shipped);
    let auto = slot.shipped.is_none_or(|s| (s - supplied).abs() < 1e-9);
    let mut rows = vec![f.auto_or("Shipped delay", shipped, Quantity::Time, Field::ShippedDelay, auto, Message::ResetAuto(Field::ShippedDelay))];
    let step = |label: &'static str, tip: &'static str, to: Option<f64>| -> Element<'a, Message> {
        let mut b = button(label, Weight::Ghost).tooltip(tip);
        if let Some(to) = to {
            b = b.on_press(Message::Drill(shipped, to));
        }
        b.into()
    };
    let on_stop = tool.off(delay).is_some();
    let drilled = (delay - shipped < 1e-9).then(|| (shipped - delay).max(0.0));
    let value = text(drilled.map_or_else(|| "\u{2014}".to_string(), secs)).font(MONO).size(TEXT_BODY);
    let value = if on_stop { value.style(theme::ink) } else { value.style(theme::muted) };
    let max = text(format!("max {}", secs(tool.max_off()))).size(TEXT_LABEL).style(theme::faint).wrapping(iced::widget::text::Wrapping::None);
    let stepper = row![
        step("\u{2212}", "Drill less: a longer delay", tool.step(delay, false)),
        container(value).center_x(36),
        step("+", "Drill more: a shorter delay", tool.step(delay, true)),
        max,
    ]
    .spacing(SPACE_2)
    .align_y(iced::Center)
    // At the narrowest Inspector the limit goes under the stepper instead of past the edge.
    .wrap();
    rows.push(labeled("Drill off", stepper.boxed()));
    rows.push(f.per_config("Fires at", delay, Quantity::Time, Field::EjectionDelay));
    if !on_stop {
        let note = format!("Not a drill step: the tool sets {} to {}", secs(tool.shortest()), secs(shipped));
        rows.push(text(note).size(TEXT_LABEL).style(theme::muted).boxed());
    }
    rows
}

/// For a motor with fixed delays, the note that it cannot be drilled when the set delay is not one it comes with (`Not
/// adjustable: comes in 5, 7 s`); nothing for a delay it does come with, an unknown motor or one with no delays at all.
fn fixed_delay_note<'a>(motor: Option<&Motor>, delay: f64) -> Option<Element<'a, Message>> {
    let motor = motor.filter(|m| !m.delays.is_empty() && !m.delays.iter().any(|d| (d - delay).abs() < 1e-9))?;
    let listed: Vec<String> = motor.delays.iter().map(|d| secs(*d).trim_end_matches(" s").to_string()).collect();
    Some(text(format!("Not adjustable: comes in {} s", listed.join(", "))).size(TEXT_LABEL).style(theme::colored(|t| t.warn)).boxed())
}

/// The row under the ejection delay: the optimum with a chip for how far the set delay is off, and the one fixing action (the
/// closest drill, else the nearest listed delay). Empty without a flight, for a non-last stage or an infinite delay.
fn delay_tip_rows<'a>(p: &Params<'a>, set: f64, shipped: Option<f64>, motor: Option<&Motor>, tool: Option<&Tool>) -> Vec<Element<'a, Message>> {
    let stage = p.state.stage_of_mount(p.rocket, p.id);
    let Some(optimum) = p.flight.as_ref().and_then(|f| f.optimum_delay).filter(|_| stage == p.rocket.stages().len()) else {
        return Vec::new();
    };
    let ctx = p.form.ctx;
    let tip = delay_tip(optimum, set, motor.map(|m| m.delays.as_slice()), &ctx.effective_checks());
    let seconds = |v: f64| ui::with_unit(v, Quantity::Time, ctx.units);
    let (severity, label) = tip.chip.clone();
    let mut cells: Vec<Element<'a, Message>> = vec![text(seconds(tip.optimum)).size(TEXT_BODY).style(theme::ink).boxed()];
    if ctx.effective_checks().on(Id::EjectionDelay) {
        cells.push(chip(severity, label).into());
    }
    let mut rows: Vec<Element<'a, Message>> = vec![labeled("Optimum", row(cells).spacing(SPACE_2).align_y(iced::Center).boxed())];
    let best = motor.and_then(|m| best_delay(m, shipped, optimum));
    if let Some((tool, suggested)) = tool.zip(best.and_then(|b| b.suggestion)) {
        let (action, warning) = suggestion(set, optimum, tool, suggested);
        if let Some(action) = action {
            rows.push(labeled("", action));
        }
        rows.extend(warning);
    } else if tip.plugged_only {
        rows.push(labeled("", text("None listed: plugged only").size(TEXT_LABEL).style(theme::muted).boxed()));
    } else if let Some(nearest) = best.map(|b| b.fix.delay).filter(|n| (n - set).abs() > 1e-9) {
        let use_it = link_button(format!("Use {}", seconds(nearest)), Message::UseDelay(nearest));
        let link = bowshock_ui::widgets::tip::hover::<Message>(use_it, format!("The nearest delay this motor lists: {}", seconds(nearest)));
        rows.push(labeled("", link));
    }
    rows
}

/// What to do about a drillable motor's delay: an *Apply* button (hidden once set) and a warning when the tool cannot reach
/// the optimum.
fn suggestion<'a>(set: f64, optimum: f64, tool: &Tool, s: Suggestion) -> (Option<Element<'a, Message>>, Option<Element<'a, Message>>) {
    let how = if s.early.abs() < 0.05 {
        "on time".to_string()
    } else if s.early > 0.0 {
        format!("{:.1} s early", s.early)
    } else {
        format!("{:.1} s late", -s.early)
    };
    let (line, warn) = match s.limit {
        Limit::None if s.off < 1e-9 => (format!("Leave undrilled: {} ({how})", secs(s.fires)), false),
        Limit::None => (format!("Drill off {} \u{2192} {} ({how})", secs(s.off), secs(s.fires)), false),
        Limit::NeedsMore { needs } => {
            (format!("Optimum {optimum:.1} s needs {} off, the tool takes {} max: shortest is {} ({how})", secs(needs), secs(s.off), secs(s.fires)), true)
        }
        Limit::TooShort => (format!("Optimum {optimum:.1} s is past the {} supplied ({how}): pick a longer-delay motor", secs(s.fires)), true),
    };
    let action = ((s.fires - set).abs() > 1e-6).then(|| {
        let apply = link_button(format!("Apply {}", secs(s.fires)), Message::Drill(tool.shipped, s.fires));
        bowshock_ui::widgets::tip::hover::<Message>(apply, line.clone())
    });
    let warning = warn.then(|| text(line).size(TEXT_LABEL).width(Fill).style(theme::colored(|t| t.warn)).boxed());
    (action, warning)
}
