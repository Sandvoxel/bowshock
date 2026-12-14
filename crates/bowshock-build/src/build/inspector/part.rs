//! The sections of a selected part's inspector: Geometry, Position, Material & finish, Mass (with health chips) and Notes.
//! Each builder returns one section's rows.

mod geometry;
mod internal;
mod material;

use std::rc::Rc;

use bowshock_model::{Dim, InternalKind, MassRole, Part, PartId, PartKind, PartRef, PodBody, RadialKind, RadialPart, Rocket};
use iced::widget::{button as plain_button, text, text_input};
use iced::{Element, Fill, Widget};

use super::edit::Field;
use super::form::{choose, ghost_button, text_row, value_row, with_tip, Form};
use super::health;
use super::symmetry::{linked, Link};
use super::{Message, State};
use bowshock_app_core::health::Flight;
use bowshock_model::Anchor;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_2, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::accordion::Section;
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::field::labeled;
use bowshock_ui::widgets::glyph::Tone;

use self::geometry::geometry;
use self::material::{bulk_material_row, drag_rows, material_rows, material_summary, stiffness_rows};
pub use self::material::{finish_options, material_label};

/// Everything the section builders read.
pub struct Params<'a> {
    /// The field builder (unit system, limit hint).
    pub form: Form<'a>,
    /// The inspector's state (anchor, notes open).
    pub state: &'a State,
    /// The rocket on show.
    pub rocket: &'a Rocket,
    /// The selected part.
    pub id: u64,
    /// The cached flight, if one has been flown for this revision.
    pub flight: Option<Rc<Flight>>,
    /// The selected radial group and the copy on show, when it has two or more copies.
    pub link: Option<Link<'a>>,
    /// The copy of a radial group on show (0 is A); 0 for every other part.
    pub copy: usize,
}

/// The accordion of part `id`'s kind: one memory of which section is open per part type.
pub fn accordion_key(rocket: &Rocket, id: PartId) -> &'static str {
    match rocket.kind_of(id) {
        Some(PartRef::Axial(part)) => match part.kind {
            PartKind::NoseCone { .. } => "nose_cone",
            PartKind::BodyTube { .. } => "body_tube",
            PartKind::Transition { .. } => "transition",
        },
        Some(PartRef::Radial(r)) => match r.kind {
            RadialKind::FinSet { .. } => "fin_set",
            RadialKind::EllipticalFin { .. } => "elliptical_fin",
            RadialKind::FreeformFin { .. } => "freeform_fin",
            RadialKind::LaunchLug { .. } => "launch_lug",
            RadialKind::RailButton { .. } => "rail_button",
            RadialKind::Pod { .. } => "pod",
        },
        Some(PartRef::Internal(i)) => match i.kind {
            InternalKind::InnerTube { .. } => "inner_tube",
            InternalKind::Bulkhead(_) => "bulkhead",
            InternalKind::Coupler { .. } => "coupler",
            InternalKind::Parachute { .. } => "parachute",
            InternalKind::Streamer { .. } => "streamer",
            InternalKind::ShockCord { .. } => "shock_cord",
            InternalKind::MassComponent { .. } => "mass_component",
            InternalKind::EjectionCharge { .. } => "ejection_charge",
        },
        None => "part",
    }
}

/// All sections of part `p.id` as one accordion (01 Geometry open, then Position, Material & finish, Mass and Notes as one-line
/// summaries; a part without a section skips its number). Only the open section's rows are built.
pub fn view<'a>(p: &Params<'a>) -> Vec<Element<'a, Message>> {
    let picking = p.form.picking_dim();
    let in_position = matches!(picking, Some(Dim::Position | Dim::Angle | Dim::Cant));
    let key = accordion_key(p.rocket, p.id);
    let rows = |id: &'static str, build: &dyn Fn() -> Vec<Element<'a, Message>>| {
        if p.state.accordion.is_open(key, id, Some("geometry")) {
            build()
        } else {
            Vec::new()
        }
    };
    let units = p.form.ctx.units;
    let checks = health::checks(p.rocket, p.id, p.flight.as_deref(), p.form.ctx);

    let mut sections = vec![
        Section::new("geometry", "Geometry", geometry_summary(p), {
            let body = rows("geometry", &|| geometry(p));
            move || body
        })
        .picking(picking.is_some() && !in_position),
        Section::new("position", "Position", position_summary(p), {
            let body = rows("position", &|| position(p));
            move || body
        })
        .picking(in_position),
    ];
    // The bay coupler's own section, and the same section on the airframe part that holds it (the switch band).
    if let Some(bay) = p.rocket.internal(super::bay::target(p.rocket, p.id)).filter(|i| super::bay::is_bay(&i.kind)) {
        let body = rows("bay", &|| super::bay::rows(p, bay));
        sections.insert(1, Section::new("bay", "Bay", super::bay::summary(p.rocket, bay.id), move || body));
    }
    // A bulkhead's own section: its hole, step and hardware.
    if let Some(disc) = p.rocket.internal(p.id).filter(|i| super::disc::is_disc(&i.kind)) {
        let body = rows("disc", &|| super::disc::rows(p, disc));
        sections.insert(1, Section::new("disc", "Disc", super::disc::summary(p.rocket, disc.id), move || body));
    }
    // An ejection charge's ground-test plan and log.
    if let Some(setup) = p.rocket.charge_setup(p.id) {
        let tested = super::ground_tests::tested(setup);
        let (_, summary) = super::ground_tests::status(tested);
        let tone = if tested { Tone::Ok } else { Tone::Warn };
        let body = rows("ground_tests", &|| super::ground_tests::part_rows(p.id, setup, units));
        sections.insert(1, Section::new("ground_tests", "Ground tests", summary, move || body).tone(tone));
    }
    if let Some(summary) = material_summary(p) {
        let body = rows("material", &|| material_rows(p).unwrap_or_default());
        sections.push(Section::new("material", "Material & finish", summary, move || body));
    } else if let Some(pod) = p.rocket.radial(p.id).filter(|r| r.kind.is_pod()) {
        // A pod has no stock of its own, but its drag may be overridden as a whole.
        let summary = pod.cd_override.map_or_else(|| "Computed drag".to_string(), |cd| format!("Cd {cd:.2}"));
        let body = rows("material", &|| drag_rows(p, pod.cd_override));
        sections.push(Section::new("material", "Aerodynamics", summary, move || body));
    }
    if let Some(fin) = p.rocket.radial(p.id).filter(|r| r.kind.is_fin()) {
        let check = checks.iter().find(|c| c.row == "Flutter");
        let (summary, tone) = match check {
            Some(c) => (
                c.text.split_once(" \u{00B7} ").map_or(c.text.as_str(), |(h, _)| h).to_string(),
                match c.severity {
                    Severity::Err => Tone::Err,
                    Severity::Warn => Tone::Warn,
                    Severity::Ok => Tone::Faint,
                    Severity::Info => Tone::Faint,
                },
            ),
            None => ("No flight yet".to_string(), Tone::Faint),
        };
        let body = rows("flutter", &|| flutter_rows(p, fin, check));
        sections.push(Section::new("flutter", "Flutter", summary, move || body).tone(tone));
    }
    let worst = checks.iter().map(|c| c.severity).find(|s| *s == Severity::Err).or_else(|| checks.iter().map(|c| c.severity).find(|s| *s == Severity::Warn));
    let mass_text = ui::with_unit(p.rocket.component_mass(p.id).map_or(0.0, |m| m.mass), Quantity::Mass, units);
    let (mass_summary, mass_tone) = match (worst, checks.iter().find(|c| c.severity != Severity::Ok)) {
        (Some(Severity::Err), Some(c)) => (format!("{mass_text} \u{00B7} {}", c.text), Tone::Err),
        (Some(_), Some(c)) => (format!("{mass_text} \u{00B7} {}", c.text), Tone::Warn),
        _ => (mass_text, Tone::Faint),
    };
    let mass_body = rows("mass", &|| mass(p, &checks));
    sections.push(Section::new("mass", "Mass", mass_summary, move || mass_body).tone(mass_tone));
    let note = p.rocket.note(p.id);
    let note_summary = note.lines().next().unwrap_or("").to_string();
    let notes_body = rows("notes", &|| vec![notes(p)]);
    sections.push(Section::new("notes", "Notes", note_summary, move || notes_body));
    vec![p.state.accordion.view(key, Some("geometry"), sections, Message::Section)]
}

/// All flutter levers in one section: live margin chip, thickness, span, material, shear G and tip-to-tip lamination.
fn flutter_rows<'a>(p: &Params<'a>, radial: &RadialPart, check: Option<&health::Check>) -> Vec<Element<'a, Message>> {
    let mut out: Vec<Element<'a, Message>> = Vec::new();
    if let Some(c) = check {
        let (head, detail) = c.text.split_once(" \u{00B7} ").map_or((c.text.as_str(), None), |(h, d)| (h, Some(d)));
        let badge: Element<'a, Message> = chip(c.severity, head).into();
        out.push(if head.chars().count() <= 20 { labeled("Margin", badge) } else { badge });
        if let Some(detail) = detail {
            out.push(text(detail.to_string()).size(TEXT_LABEL).style(theme::muted).width(Fill).boxed());
        }
    }
    let eff = radial.effective(p.copy);
    match &eff.kind {
        RadialKind::FinSet { span, thickness, .. } | RadialKind::EllipticalFin { span, thickness, .. } => {
            out.push(p.form.num("Thickness", *thickness, Quantity::Length, Field::Dim(Dim::Thickness)));
            out.push(p.form.num("Height", *span, Quantity::Length, Field::Dim(Dim::Span)));
        }
        RadialKind::FreeformFin { thickness, .. } => {
            out.push(p.form.num("Thickness", *thickness, Quantity::Length, Field::Dim(Dim::Thickness)));
        }
        _ => {}
    }
    out.push(bulk_material_row(radial.material));
    out.extend(stiffness_rows(p, radial));
    out
}

/// The one line a closed Geometry section shows: the part's main dimensions.
fn geometry_summary(p: &Params<'_>) -> String {
    let units = p.form.ctx.units;
    let l = |v: f64| ui::bare(v, Quantity::Length, units);
    let dia = "\u{00D8}";
    match p.rocket.kind_of(p.id) {
        Some(PartRef::Axial(part)) => match &part.kind {
            PartKind::NoseCone { length, diameter, .. } | PartKind::BodyTube { length, diameter } => format!("{dia}{} \u{00B7} {}", l(*diameter), l(*length)),
            PartKind::Transition { length, fore_diameter, aft_diameter } => {
                format!("{dia}{}\u{2192}{} \u{00B7} {}", l(*fore_diameter), l(*aft_diameter), l(*length))
            }
        },
        Some(PartRef::Radial(r)) => match &r.effective(p.copy).kind {
            RadialKind::FinSet { root_chord, span, .. } | RadialKind::EllipticalFin { root_chord, span, .. } => {
                format!("Root {} \u{00B7} Height {}", l(*root_chord), l(*span))
            }
            RadialKind::FreeformFin { .. } => format!("Height {}", l(r.kind.fin_span().unwrap_or(0.0))),
            RadialKind::LaunchLug { length, diameter } => format!("{dia}{} \u{00B7} {}", l(*diameter), l(*length)),
            RadialKind::RailButton { height, diameter } => format!("{dia}{} \u{00B7} {}", l(*diameter), l(*height)),
            RadialKind::Pod { body, .. } => format!("{} parts", body.ids().count()),
        },
        Some(PartRef::Internal(i)) => match &i.kind {
            InternalKind::InnerTube { outer_diameter, length, .. } => format!("{dia}{} \u{00B7} {}", l(*outer_diameter), l(*length)),
            InternalKind::Bulkhead(b) => format!("{dia}{} \u{00B7} {}", l(p.rocket.resolved(p.id).map_or(0.0, |s| s.outer_diameter)), l(b.disc.thickness)),
            InternalKind::Coupler { length, .. } | InternalKind::ShockCord { length, .. } => l(*length),
            InternalKind::Parachute { diameter, .. } => format!("Canopy {dia}{}", l(*diameter)),
            InternalKind::Streamer { length, width, .. } => format!("{} \u{00D7} {}", l(*length), l(*width)),
            InternalKind::MassComponent { mass, .. } => ui::with_unit(*mass, Quantity::Mass, units),
            InternalKind::EjectionCharge { .. } => String::new(),
        },
        None => String::new(),
    }
}

/// The one line a closed Position section shows: where the part is.
fn position_summary(p: &Params<'_>) -> String {
    format!("Station {}", ui::with_unit(p.rocket.part_station(p.id).unwrap_or(0.0), Quantity::Length, p.form.ctx.units))
}

/// The parent's name and length, the part's extent and its offset from the parent's fore face.
pub(super) fn placement(rocket: &Rocket, id: u64) -> Option<(String, f64, f64, f64)> {
    let (parent, extent, offset) = match rocket.kind_of(id)? {
        PartRef::Radial(r) => (r.parent, r.kind.extent(), r.offset),
        PartRef::Internal(i) => (i.parent, i.kind.extent(), i.offset),
        PartRef::Axial(_) => return None,
    };
    let parent = rocket.part(parent)?;
    Some((parent.display_name(), parent.kind.length(), extent, offset))
}

/// Where an axial part sits in its stack: `After <previous part>`, or `First (nose)` / `First in the pod` for the first.
pub fn order_label(rocket: &Rocket, id: PartId) -> String {
    let (stack, index, first): (Vec<&Part>, Option<usize>, &str) = match rocket.pod_part_index(id) {
        Some((pod, index)) => {
            (rocket.radial(pod).and_then(|r| r.kind.pod_body()).map_or_else(Vec::new, |b| b.parts().iter().collect()), Some(index), "First in the pod")
        }
        None => (rocket.parts().iter().collect(), rocket.index_of(id), "First (nose)"),
    };
    index.and_then(|i| i.checked_sub(1)).and_then(|i| stack.get(i)).map_or_else(|| first.to_string(), |part| format!("After {}", part.display_name()))
}

fn position<'a>(p: &Params<'a>) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let rocket = p.rocket;
    let station = rocket.part_station(p.id).unwrap_or(0.0);
    let Some((parent, parent_length, extent, offset)) = placement(rocket, p.id) else {
        // An axial part sits in the stack: its station follows from what is ahead of it (in the pod's stack for a pod's part).
        let mut rows = vec![f.fixed("Station", station, Quantity::Length), text_row("Order", order_label(rocket, p.id))];
        if let Some(pod) = rocket.pod_of(p.id) {
            rows.extend(pod_rows(rocket, pod));
        }
        return rows;
    };
    let anchor = p.state.anchor(rocket, p.id);
    let options: Vec<(Anchor, String)> = Anchor::ALL.iter().map(|a| (*a, a.label(&parent))).collect();
    let is_pod = rocket.is_pod(p.id);
    let mut rows = vec![
        labeled("Relative to", choose(options, &anchor, Message::Anchor)),
        f.num(if is_pod { "Along parent" } else { "Offset" }, anchor.shown(offset, extent, parent_length), Quantity::Length, dim(Dim::Position)),
    ];
    if let Some(radial) = rocket.radial(p.id) {
        rows.push(f.num("Rotation", radial.angle, Quantity::Angle, dim(Dim::Angle)));
        if radial.kind.is_fin() {
            let tip = "Cant spins the rocket: + is clockwise seen from behind. It tilts the fin about its span (within 15°); the roll rate shows in Simulate. Hold Alt on the model to drag it in the aft view.";
            rows.push(with_tip(linked(p, "Cant", radial.effective(p.copy).cant, Quantity::Angle, Dim::Cant), tip));
        }
    }
    if let Some(pod) = rocket.pod_of(p.id) {
        // A part's parent may be another part of the pod; say what the pod it stands in is mounted on.
        rows.extend(pod_rows(rocket, pod));
    }
    rows
}

/// `Pod on  Booster tube` (where the pod a part stands in is mounted, not the pod's own name, which the header already says) and
/// `Aero  Tube fins (open)` / `Body`: how the simulation flies the pod (see [`PodBody::is_open_tube`]).
fn pod_rows<'a>(rocket: &Rocket, pod: &RadialPart) -> Vec<Element<'a, Message>> {
    vec![text_row("Pod on", rocket.part(pod.parent).map_or_else(|| pod.display_name(), |p| p.display_name())), aero_row(pod)]
}

/// `Aero  Tube fins (open)` for a pod of only open tubes, `Body` for any other pod.
fn aero_row<'a>(pod: &RadialPart) -> Element<'a, Message> {
    text_row("Aero", if pod.kind.pod_body().is_some_and(PodBody::is_open_tube) { "Tube fins (open)" } else { "Body" }.to_string())
}
fn dim(d: Dim) -> Field {
    Field::Dim(d)
}

/// A muted one-line note under a field.
fn note<'a>(words: &'a str) -> Element<'a, Message> {
    text(words).size(TEXT_LABEL).style(theme::muted).width(Fill).boxed()
}

/// A part or action as accent text without a chip frame.
fn link_button<'a>(label: String, message: Message) -> Element<'a, Message> {
    plain_button(text(label).size(TEXT_LABEL).style(theme::colored(|t| t.accent))).padding([2.0, SPACE_2]).style(theme::ghost).on_press(message).boxed()
}

fn mass<'a>(p: &Params<'a>, checks: &[health::Check]) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let rocket = p.rocket;
    let units = p.form.ctx.units;
    let props = rocket.component_mass(p.id);
    let (mass_override, cg_override, is_mass_component) = match rocket.kind_of(p.id) {
        Some(PartRef::Axial(part)) => (part.mass_override, part.cg_override, false),
        Some(PartRef::Radial(r)) => (r.mass_override, r.cg_override, false),
        Some(PartRef::Internal(i)) => (i.mass_override, i.cg_override, matches!(i.kind, InternalKind::MassComponent { .. })),
        None => (None, None, false),
    };
    let mut rows: Vec<Element<'a, Message>> = Vec::new();

    let computed = props.map_or(0.0, |m| m.mass);
    // A pod set has no override of its own: its mass is its parts' (every copy), read only.
    if rocket.is_pod(p.id) {
        rows.push(value_row("Total", ui::with_unit(computed, Quantity::Mass, units), None));
        rows.push(value_row("CG", ui::with_unit(props.map_or(0.0, |m| m.cg), Quantity::Length, units), None));
        return rows;
    }
    let group = rocket.radial(p.id).filter(|r| r.count > 1).map(|r| r.count);
    // A group's computed mass is the whole set's: say so, with what one copy weighs.
    let mut computed_text = match group {
        Some(n) => {
            format!("{} ({n} \u{00D7} {})", ui::with_unit(computed, Quantity::Mass, units), ui::with_unit(computed / f64::from(n), Quantity::Mass, units))
        }
        None => ui::with_unit(computed, Quantity::Mass, units),
    };
    let computed_label = if group.is_some() { "Set total" } else { "Computed" };
    // The mass of a pod's part is that of every copy of the pod; overrides are per copy.
    let in_pod = rocket.pod_of(p.id).map(|pod| pod.count);
    if let Some(copies) = in_pod.filter(|n| *n > 1) {
        computed_text = format!("{computed_text} ×{copies}");
    }
    let override_label = if in_pod.is_some() { "Mass / copy" } else { "Mass" };
    match (is_mass_component, mass_override) {
        // A mass component's mass is its own number in 01 Geometry: not repeated here.
        (true, _) => {}
        (false, None) => rows.push(value_row(computed_label, computed_text, Some(ghost_button("Override…", Message::StartOverride(Field::MassOverride))))),
        (false, Some(m)) => {
            rows.push(f.overridden(override_label, m, Quantity::Mass, Field::MassOverride));
            rows.push(value_row(
                computed_label,
                ui::with_unit(computed_unset(p), Quantity::Mass, units),
                Some(ghost_button("Clear", Message::ClearOverride(Field::MassOverride))),
            ));
        }
    }

    let station = rocket.part_station(p.id).unwrap_or(0.0);
    let cg = props.map_or(station, |m| m.cg);
    match cg_override {
        None => {
            rows.push(value_row("CG", ui::with_unit(cg, Quantity::Length, units), Some(ghost_button("Override…", Message::StartOverride(Field::CgOverride)))))
        }
        Some(c) => {
            rows.push(f.overridden("CG from fore", c, Quantity::Length, Field::CgOverride));
            rows.push(value_row("CG", ui::with_unit(cg, Quantity::Length, units), Some(ghost_button("Clear", Message::ClearOverride(Field::CgOverride)))));
        }
    }

    for check in checks {
        // A chip that would not fit beside its label takes the whole row under it.
        let mut badge = chip(check.severity, check.text.clone());
        if let Some(target) = check.target {
            badge = badge.on_press(Message::Reveal(target));
        }
        let element: Element<'a, Message> = badge.into();
        rows.push(if check.text.chars().count() <= 22 { labeled(check.row, element) } else { element });
    }
    rows
}

/// The mass the part would have with its override removed.
fn computed_unset(p: &Params<'_>) -> f64 {
    let mut copy = p.rocket.clone();
    copy.set_mass_override(p.id, None);
    copy.component_mass(p.id).map_or(0.0, |m| m.mass)
}

/// The first editable numeric field of part `id`: it takes the id the parts bin focuses on a double click.
pub fn first_field(rocket: &Rocket, id: u64) -> Option<Field> {
    Some(match rocket.kind_of(id)? {
        PartRef::Axial(_) => dim(Dim::Length),
        PartRef::Radial(r) => match &r.kind {
            RadialKind::FinSet { .. } | RadialKind::EllipticalFin { .. } => dim(Dim::RootChord),
            RadialKind::FreeformFin { .. } => dim(Dim::Thickness),
            RadialKind::LaunchLug { .. } => dim(Dim::Length),
            RadialKind::RailButton { .. } => dim(Dim::Height),
            RadialKind::Pod { .. } => dim(Dim::Gap),
        },
        PartRef::Internal(i) => match &i.kind {
            InternalKind::InnerTube { .. } | InternalKind::Coupler { .. } => dim(Dim::Length),
            InternalKind::Bulkhead(_) => Field::AutoDiameter,
            InternalKind::Parachute { .. } => Field::CanopyDiameter,
            InternalKind::Streamer { .. } => Field::StreamerLength,
            InternalKind::ShockCord { .. } => Field::CordLength,
            InternalKind::MassComponent { .. } => Field::MassValue,
            InternalKind::EjectionCharge { .. } => return None,
        },
    })
}

/// The note field of the Notes section.
fn notes<'a>(p: &Params<'a>) -> Element<'a, Message> {
    text_input("Notes about this part", p.rocket.note(p.id))
        .on_input(Message::Note)
        .size(TEXT_BODY)
        .font(MONO)
        .padding([4.0, SPACE_2])
        .style(theme::input)
        .boxed()
}

/// The material row labels, exposed for the header's sub-type select of a mass component.
pub fn role_options() -> Vec<(MassRole, String)> {
    MassRole::ALL.iter().map(|r| (*r, r.name().to_string())).collect()
}
