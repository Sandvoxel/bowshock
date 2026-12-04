//! The sections of a selected part's inspector, in the kit's fixed order: 01 Geometry, 02 Position, 03 Material & finish,
//! 04 Mass (with the part's health chips at its end) and 05 Notes. Each builder returns the section's rows; the view puts
//! them in `widgets::field::section`s.

use std::rc::Rc;

use bowshock_model::{
    materials_of_kind, DeployEvent, Dim, EventKind, FinSection, Finish, InternalKind, InternalPart, MassRole, Material, MaterialKind, Part, PartId, PartKind,
    MotorSlot, PartRef, PodBody, RadialKind, RadialPart, Rocket,
};
use bowshock_motors::Motor;
use iced::widget::{button as plain_button, column, container, mouse_area, row, text, text_input, Space};
use iced::{mouse, Element, Fill, Padding, Widget};

use super::drill::{Limit, Tool};
use super::edit::{Field, Trigger};
use super::form::{choose, text_row, value_row, with_tip, Form};
use super::health::{self, Flight};
use super::separation;
use super::symmetry::{linked, Link};
use super::{Message, State};
use crate::app::ui;
use crate::theme::{self, MONO};
use crate::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use crate::units::Quantity;
use crate::widgets::button::{button, Weight};
use crate::widgets::chip::chip;
use crate::widgets::field::{labeled, rule, section, section_head, section_picking};
use crate::widgets::glyph::{self, Mark, Tone};
use crate::widgets::segmented::segmented_fill;
use bowshock_model::Anchor;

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

/// The fin cross-section options (the hexagonal section stands for any wedge length). Six do not fit a segmented switch in the
/// column, so they are a select.
const SECTIONS: [(FinSection, &str); 6] = [
    (FinSection::Square, "Square"),
    (FinSection::Rounded, "Rounded"),
    (FinSection::Airfoil, "Airfoil"),
    (FinSection::DoubleWedge, "Double wedge"),
    (FinSection::Hexagonal(FinSection::DEFAULT_WEDGE_FRACTION), "Hexagonal"),
    (FinSection::Biconvex, "Biconvex"),
];
/// Symmetry counts offered for a radial group.
const COUNTS: [(u8, &str); 6] = [(1, "1"), (2, "2"), (3, "3"), (4, "4"), (6, "6"), (8, "8")];

/// All sections of part `p.id`, numbered as the kit does (a part without one skips its number).
pub fn view<'a>(p: &Params<'a>) -> Vec<Element<'a, Message>> {
    let picking = p.form.picking_dim();
    let in_position = matches!(picking, Some(Dim::Position | Dim::Angle | Dim::Cant));
    let mut out = vec![section_picking(1, "Geometry", false, picking.is_some() && !in_position, geometry(p))];
    out.push(section_picking(2, "Position", true, in_position, position(p)));
    if let Some(rows) = material_rows(p) {
        out.push(section(3, "Material & finish", true, rows));
    } else if let Some(pod) = p.rocket.radial(p.id).filter(|r| r.kind.is_pod()) {
        // A pod has no stock of its own, but its drag may be overridden as a whole.
        out.push(section(3, "Aerodynamics", true, drag_rows(p, pod.cd_override)));
    }
    out.push(section(4, "Mass", true, mass(p)));
    out.push(notes(p));
    out
}

fn geometry<'a>(p: &Params<'a>) -> Vec<Element<'a, Message>> {
    match p.rocket.kind_of(p.id) {
        Some(PartRef::Axial(part)) => axial(p, part),
        Some(PartRef::Radial(radial)) => radial_rows(p, radial),
        Some(PartRef::Internal(part)) => internal(p, part),
        None => Vec::new(),
    }
}

fn dim(d: Dim) -> Field {
    Field::Dim(d)
}

fn axial<'a>(p: &Params<'a>, part: &Part) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let mut rows = Vec::new();
    match &part.kind {
        PartKind::NoseCone { shape, length, diameter, tip_radius } => {
            rows.push(f.num("Length", *length, Quantity::Length, dim(Dim::Length)));
            rows.push(f.num("Base Ø", *diameter, Quantity::Length, dim(Dim::Diameter)));
            if let Some(parameter) = shape.parameter() {
                let label = if matches!(shape, bowshock_model::NoseShape::PowerSeries(_)) { "Exponent n" } else { "Shape C" };
                rows.push(f.num(label, parameter, Quantity::Scalar, dim(Dim::Shape)));
            }
            // The spherical tip: 0 is pointed. A family no sphere is tangent to shows the reason instead of a field.
            rows.push(match part.kind.tip_radius_refusal() {
                Some(reason) => with_tip(f.fixed("Tip radius", 0.0, Quantity::Length), reason),
                None => with_tip(
                    f.num("Tip radius", *tip_radius, Quantity::Length, dim(Dim::TipRadius)),
                    "Radius of the spherical tip, tangent to the profile; 0 is pointed. The length above is the nose as built, from the tip to the base.",
                ),
            });
        }
        PartKind::BodyTube { length, diameter } => {
            rows.push(f.num("Length", *length, Quantity::Length, dim(Dim::Length)));
            rows.push(f.num("Outer Ø", *diameter, Quantity::Length, dim(Dim::Diameter)));
        }
        PartKind::Transition { length, fore_diameter, aft_diameter } => {
            rows.push(f.num("Length", *length, Quantity::Length, dim(Dim::Length)));
            rows.push(f.num("Fore Ø", *fore_diameter, Quantity::Length, dim(Dim::ForeDiameter)));
            rows.push(f.num("Aft Ø", *aft_diameter, Quantity::Length, dim(Dim::Diameter)));
        }
    }
    rows.push(f.num("Wall", part.thickness, Quantity::Length, dim(Dim::Wall)));
    let outer = part.kind.fore_diameter().max(part.kind.aft_diameter());
    rows.push(f.derived("Inner Ø", (outer - 2.0 * part.thickness).max(0.0), Quantity::Length, Field::BoreDiameter));
    for aft in [false, true] {
        let Some(s) = p.rocket.shoulder(part.id, aft) else { continue };
        let (length, diameter, wall) =
            if aft { ("Shoulder length", "Shoulder Ø", "Shoulder wall") } else { ("Fore shoulder length", "Fore shoulder Ø", "Fore shoulder wall") };
        let dims = if aft {
            (Dim::ShoulderLength, Dim::ShoulderDiameter, Dim::ShoulderThickness)
        } else {
            (Dim::ForeShoulderLength, Dim::ForeShoulderDiameter, Dim::ForeShoulderThickness)
        };
        rows.push(f.num(length, s.length, Quantity::Length, dim(dims.0)));
        let resolved = p.rocket.shoulder_diameter(part.id, aft).unwrap_or(0.0);
        rows.push(f.auto_or(diameter, resolved, Quantity::Length, dim(dims.1), s.diameter <= 0.0, Message::ResetAuto(dim(dims.1))));
        rows.push(f.num(wall, s.thickness, Quantity::Length, dim(dims.2)));
    }
    rows.extend(super::ejection::vent_rows(p, part.id));
    rows.extend(super::recovery::joint_rows(p, part.id));
    rows
}

/// The rail-button guidance as one small muted line (where this button is against the common placement rules and what to do);
/// nothing for a button on a pod or a rocket with no body.
fn rail_hint<'a>(p: &Params<'a>, radial: &RadialPart, diameter: f64) -> Option<Element<'a, Message>> {
    p.rocket.radials().iter().find(|r| r.id == radial.id)?;
    let cg = p.form.ctx.shown().now.map(|b| b.cg);
    let site = crate::build::rail::Site::of(p.rocket, cg, Some(radial.id))?;
    let tip = crate::build::rail::Tip::new(&site, p.rocket.radial_station(radial)? + diameter / 2.0, p.form.ctx.units);
    Some(text(tip.headline()).size(TEXT_LABEL).style(theme::muted).width(Fill).boxed())
}

fn radial_rows<'a>(p: &Params<'a>, radial: &RadialPart) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    let count_label = if radial.kind.is_fin() { "Fin count" } else { "Count" };
    rows.push(labeled(count_label, segmented_fill(&COUNTS, radial.count, Message::Count)));
    // The fields show the copy on show: the group's values with that copy's own overrides on top.
    let own = radial.effective(p.copy);
    match &own.kind {
        RadialKind::FinSet { root_chord, tip_chord, span, sweep, thickness } => {
            rows.push(linked(p, "Root chord", *root_chord, Quantity::Length, Dim::RootChord));
            rows.push(linked(p, "Tip chord", *tip_chord, Quantity::Length, Dim::TipChord));
            rows.push(linked(p, "Height", *span, Quantity::Length, Dim::Span));
            rows.push(linked(p, "Sweep length", *sweep, Quantity::Length, Dim::Sweep));
            rows.push(f.derived("Sweep angle", sweep.atan2(*span), Quantity::Angle, Field::SweepAngle));
            rows.push(linked(p, "Thickness", *thickness, Quantity::Length, Dim::Thickness));
        }
        RadialKind::EllipticalFin { root_chord, span, thickness } => {
            rows.push(linked(p, "Root chord", *root_chord, Quantity::Length, Dim::RootChord));
            rows.push(linked(p, "Height", *span, Quantity::Length, Dim::Span));
            rows.push(linked(p, "Thickness", *thickness, Quantity::Length, Dim::Thickness));
        }
        RadialKind::FreeformFin { points, thickness } => {
            // The outline is edited by its vertices in the viewport; the extents follow from it.
            rows.push(f.fixed("Root chord", own.kind.extent(), Quantity::Length));
            rows.push(f.fixed("Height", own.kind.fin_span().unwrap_or(0.0), Quantity::Length));
            rows.push(text_row("Vertices", format!("{} (drag them in the viewport)", points.len())));
            rows.push(linked(p, "Thickness", *thickness, Quantity::Length, Dim::Thickness));
        }
        RadialKind::LaunchLug { length, diameter } => {
            rows.push(linked(p, "Length", *length, Quantity::Length, Dim::Length));
            rows.push(linked(p, "Outer Ø", *diameter, Quantity::Length, Dim::Diameter));
        }
        RadialKind::RailButton { height, diameter } => {
            rows.push(linked(p, "Height", *height, Quantity::Length, Dim::Height));
            rows.push(linked(p, "Head Ø", *diameter, Quantity::Length, Dim::Diameter));
            rows.extend(rail_hint(p, radial, *diameter));
        }
        RadialKind::Pod { gap, body } => {
            rows.push(f.num("Gap to core", *gap, Quantity::Length, dim(Dim::Gap)));
            rows.push(f.fixed("Pod Ø", body.radius() * 2.0, Quantity::Length));
            rows.push(f.fixed("Pod length", body.length(), Quantity::Length));
            if let Some(frame) = p.rocket.pod_frame(radial) {
                rows.push(f.fixed("Axis from core", frame.axis_radius, Quantity::Length));
            }
            rows.push(text_row("Parts", format!("{}", body.ids().count())));
            rows.push(aero_row(radial));
            rows.push(pod_parts(body));
        }
    }
    if radial.kind.is_fin() {
        rows.push(labeled("Outline", button("Outline from image…", Weight::Secondary).on_press(Message::OutlineFromImage).into()));
        let current = radial.cross_section;
        let shown = if matches!(current, FinSection::Hexagonal(_)) { FinSection::Hexagonal(FinSection::DEFAULT_WEDGE_FRACTION) } else { current };
        // picking Hex again keeps the wedge length the group has
        let pick = move |s: FinSection| {
            Message::CrossSection(if let (FinSection::Hexagonal(_), FinSection::Hexagonal(f)) = (s, current) { FinSection::Hexagonal(f) } else { s })
        };
        rows.push(labeled("Cross-section", choose(SECTIONS.iter().map(|(s, name)| (*s, name.to_string())).collect(), &shown, pick)));
        if let FinSection::Hexagonal(fraction) = current {
            rows.push(p.form.num("Wedge length", fraction, Quantity::Percentage, Field::WedgeLength));
        }
        rows.extend(fillet_rows(p, radial));
        rows.extend(tab_rows(p, radial));
    }
    rows
}

/// A fin set's fillet behind a `Fillet` disclosure row: closed (showing its radius) while the fillet is 0 so the page keeps the
/// kit's density; open, the radius and the fillet's material.
fn fillet_rows<'a>(p: &Params<'a>, radial: &RadialPart) -> Vec<Element<'a, Message>> {
    let open = match p.state.fillet_open {
        Some((id, open)) if id == p.id => open,
        _ => radial.fillet_radius > 0.0,
    };
    let caret = glyph::icon(if open { Mark::CaretDown } else { Mark::CaretUp }, Tone::Faint, 10.0);
    let summary: Element<'a, Message> = if open {
        Space::new().boxed()
    } else {
        let shown = if radial.fillet_radius > 0.0 { ui::with_unit(radial.fillet_radius, Quantity::Length, p.form.ctx.units) } else { "none".to_string() };
        text(shown).font(MONO).size(TEXT_LABEL).style(theme::muted).boxed()
    };
    let head = mouse_area(row![ui::label("FILLET"), caret, Space::new().width(Fill).boxed(), summary].spacing(SPACE_2).align_y(iced::Center))
        .on_press(Message::FilletOpen(!open))
        .interaction(mouse::Interaction::Pointer);
    let mut rows: Vec<Element<'a, Message>> = vec![container(head).padding(Padding { top: SPACE_1, right: 0.0, bottom: 0.0, left: 0.0 }).boxed()];
    if open {
        let options: Vec<(bowshock_model::MaterialId, String)> = materials_of_kind(MaterialKind::Bulk).map(|m| (m.id, material_label(m))).collect();
        rows.push(p.form.num("Fillet radius", radial.fillet_radius, Quantity::Length, dim(Dim::FilletRadius)));
        let shapes = [(bowshock_model::FilletShape::Curved, "Curved"), (bowshock_model::FilletShape::Straight, "Straight")];
        rows.push(labeled("Fillet shape", segmented_fill(&shapes, radial.fillet_shape, Message::FilletShape)));
        rows.push(labeled("Fillet material", choose(options, &radial.fillet_material, Message::FilletMaterial)));
    }
    rows
}

/// A fin set's through-the-wall tab: a toggle, the tab's height, length and position from the root's leading edge, and *To motor
/// mount* (the height that just meets the mount under the fins). Closed it is the toggle and, when a mount lies under the fins, the
/// one-click way to glue the fins to it.
fn tab_rows<'a>(p: &Params<'a>, radial: &RadialPart) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let units = f.ctx.units;
    let length = |v: f64| ui::with_unit(v, Quantity::Length, units);
    let target = p.rocket.fin_tab_target(p.id);
    let to_mount = || -> Element<'a, Message> {
        button("To mount", Weight::Ghost).small().tooltip("Set the tab height to meet the motor mount").on_press(Message::TabToMotor).into()
    };
    let mut rows: Vec<Element<'a, Message>> = vec![
        container(ui::label("TAB · THROUGH THE WALL")).padding(Padding { top: SPACE_1, right: 0.0, bottom: 0.0, left: 0.0 }).boxed(),
        labeled("Fin tab", crate::widgets::field::checkbox("Through the wall", radial.tab.is_some(), Message::TabOn)),
    ];
    let Some(tab) = radial.tab else {
        if let Some(t) = target {
            let status = text(format!("{} down", length(t.height))).font(MONO).size(12.5).style(theme::muted);
            rows.push(labeled("Motor mount", row![status, Space::new().width(Fill), to_mount()].spacing(SPACE_2).align_y(iced::Center).boxed()));
        }
        return rows;
    };
    rows.push(f.num("Tab height", tab.height, Quantity::Length, Field::TabHeight));
    rows.push(f.num("Tab length", tab.length, Quantity::Length, Field::TabLength));
    rows.push(f.num("Tab position", tab.position, Quantity::Length, Field::TabPosition));
    match target {
        Some(t) => {
            let gap = t.height - tab.height;
            if gap.abs() < 1.0e-4 {
                rows.push(text_row("Motor mount", "reached".to_string()));
            } else {
                let state = if gap > 0.0 { format!("{} short", length(gap)) } else { format!("{} too deep", length(-gap)) };
                let status = text(state).font(MONO).size(12.5).style(theme::muted);
                rows.push(labeled("Motor mount", row![status, Space::new().width(Fill), to_mount()].spacing(SPACE_2).align_y(iced::Center).boxed()));
            }
        }
        None => rows.push(text_row("Motor mount", "none under the fins".to_string())),
    }
    rows.push(container(text("Adds mass, no drag. Flutter takes the root as clamped either way.").size(TEXT_LABEL).style(theme::muted)).boxed());
    rows
}

fn internal<'a>(p: &Params<'a>, part: &InternalPart) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let res = p.rocket.resolved(part.id);
    let (outer, outer_auto, inner, inner_auto) = res.map_or((0.0, false, 0.0, false), |r| (r.outer_diameter, r.outer_auto, r.inner_diameter, r.inner_auto));
    let auto_outer = |label: &'static str| f.auto_or(label, outer, Quantity::Length, Field::AutoDiameter, outer_auto, Message::ResetAuto(Field::AutoDiameter));
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    match &part.kind {
        InternalKind::InnerTube { outer_diameter, thickness, length, motor_mount, overhang } => {
            rows.push(f.num("Length", *length, Quantity::Length, dim(Dim::Length)));
            rows.push(f.num("Outer Ø", *outer_diameter, Quantity::Length, dim(Dim::Diameter)));
            rows.push(f.num("Wall", *thickness, Quantity::Length, dim(Dim::Wall)));
            rows.push(f.derived("Inner Ø", inner, Quantity::Length, Field::BoreDiameter));
            rows.push(labeled("Motor mount", crate::widgets::field::checkbox("Holds a motor", *motor_mount, Message::MotorMount)));
            if *motor_mount {
                rows.push(f.num("Overhang", *overhang, Quantity::Length, dim(Dim::Overhang)));
                rows.extend(motor_rows(p));
            }
        }
        InternalKind::CenteringRing { thickness, .. } => {
            rows.push(auto_outer("Outer Ø"));
            rows.push(f.auto_or("Inner Ø", inner, Quantity::Length, dim(Dim::InnerDiameter), inner_auto, Message::ResetAuto(dim(Dim::InnerDiameter))));
            rows.push(f.num("Thickness", *thickness, Quantity::Length, dim(Dim::Thickness)));
        }
        InternalKind::Bulkhead { thickness, .. } => {
            rows.push(auto_outer("Diameter"));
            rows.push(f.num("Thickness", *thickness, Quantity::Length, dim(Dim::Thickness)));
        }
        InternalKind::Coupler { thickness, length, .. } => {
            rows.push(f.num("Length", *length, Quantity::Length, dim(Dim::Length)));
            rows.push(auto_outer("Outer Ø"));
            rows.push(f.num("Wall", *thickness, Quantity::Length, dim(Dim::Wall)));
            rows.push(f.derived("Inner Ø", inner, Quantity::Length, Field::BoreDiameter));
            rows.extend(super::ejection::vent_rows(p, part.id));
        }
        InternalKind::Parachute { diameter, cd, line_count, line_length, packed_length, .. } => {
            rows.push(f.num("Canopy Ø", *diameter, Quantity::Length, Field::CanopyDiameter));
            rows.push(f.num("Drag coeff.", *cd, Quantity::Scalar, Field::Cd));
            rows.push(f.num("Lines", f64::from(*line_count), Quantity::Count, Field::LineCount));
            rows.push(f.num("Line length", *line_length, Quantity::Length, Field::LineLength));
            rows.push(f.num("Packed length", *packed_length, Quantity::Length, dim(Dim::PackedLength)));
            rows.push(auto_outer("Packed Ø"));
            rows.extend(deployment_rows(p, part.id));
            rows.extend(super::recovery::device_rows(p, part.id));
        }
        InternalKind::Streamer { length, width, cd, .. } => {
            rows.push(f.num("Length", *length, Quantity::Length, Field::StreamerLength));
            rows.push(f.num("Width", *width, Quantity::Length, Field::StreamerWidth));
            rows.push(f.num("Drag coeff.", *cd, Quantity::Scalar, Field::Cd));
            rows.extend(deployment_rows(p, part.id));
            rows.extend(super::recovery::device_rows(p, part.id));
        }
        InternalKind::ShockCord { length, packed_length } => {
            rows.push(f.num("Length", *length, Quantity::Length, Field::CordLength));
            rows.push(f.num("Packed length", *packed_length, Quantity::Length, dim(Dim::PackedLength)));
            rows.extend(super::recovery::cord_rows(p, part.id));
        }
        InternalKind::MassComponent { mass, length, .. } => {
            rows.push(f.num("Mass", *mass, Quantity::Mass, Field::MassValue));
            rows.push(f.num("Length", *length, Quantity::Length, dim(Dim::Length)));
            rows.push(auto_outer("Diameter"));
        }
        InternalKind::EjectionCharge { .. } => {
            rows.extend(super::ejection::rows(p, part.id));
        }
    }
    rows
}

/// A parachute's or streamer's trigger, altitude and delay in the active configuration (the part's own value is what a
/// configuration without one of its own gets): the same event-plus-delay pattern as the staging sections, under a head that
/// carries the `PER CONFIG` badge.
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

/// What the active configuration holds in a motor mount: the motor, its ejection delay and (above stage 1) its ignition.
fn motor_rows<'a>(p: &Params<'a>) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let config = p.rocket.active_configuration();
    let slot = config.slot(p.id);
    let designation = slot.and_then(|s| s.motor.as_ref()).map_or_else(|| "None".to_string(), |m| m.designation.clone());
    let mount = p.rocket.motor_mounts().into_iter().find(|m| m.id == p.id);
    let pod_copies = mount.as_ref().filter(|m| m.pod.is_some()).map(|m| m.copies);
    let shown = match pod_copies {
        Some(n) if slot.is_some_and(|s| s.motor.is_some()) => format!("{designation} ×{n}"),
        _ => designation.clone(),
    };
    let mut rows = vec![text_row("Motor", shown)];
    let Some(slot) = slot.filter(|s| s.motor.is_some()) else {
        if pod_copies.is_some() {
            rows.push(text("Pick the motor in the parts bin (Motors)").size(TEXT_LABEL).style(theme::muted).boxed());
        }
        return rows;
    };
    let ctx = p.form.ctx;
    let motor = slot.motor.as_ref().and_then(|m| bowshock_sim::from_model::find_motor(ctx.physics.motors(), m));
    // A motor that lists no delays comes plugged: it has no ejection charge to set, plug or drill.
    let plugged_motor = motor.is_some_and(|m| m.delays.is_empty());
    if plugged_motor {
        rows.push(text_row("Ejection", "None (plugged motor)".to_string()));
    } else {
        rows.push(labeled("Ejection", crate::widgets::field::checkbox("Plugged (no charge)", slot.is_plugged(), Message::Plug)));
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
        rows.extend(delay_tip_rows(p, slot.delay, motor, tool.as_ref()));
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

/// A time as the drilling rows show it: whole seconds when it is whole (`4 s`), else one decimal.
fn secs(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{:.0} s", v.round())
    } else {
        format!("{v:.1} s")
    }
}

/// The rows of an adjustable-delay motor, for the delay it ships with and the cuts its drilling tool makes (see [`drill`]):
/// `Shipped delay` (the database's, `AUTO` until typed), `Drill off` (a stepper over the tool's stops) and `Fires at` (the
/// ejection delay the simulation flies, still typeable), with a muted note when it is not one of the tool's stops.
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
    .align_y(iced::Center);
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

/// The tip under the ejection delay: the optimum (burnout to apogee of the live flight) with a chip for how far the set delay is
/// off; then, for an adjustable motor, the drill that gets closest ([`Tool::suggest`]) with an Apply button, else the nearest
/// delay the motor lists with a one-click button. Empty without a flight, for a stage whose ejection separates it (only the
/// last stage's delay fires at apogee) and for a delay set to infinity.
fn delay_tip_rows<'a>(p: &Params<'a>, set: f64, motor: Option<&Motor>, tool: Option<&Tool>) -> Vec<Element<'a, Message>> {
    let stage = p.state.stage_of_mount(p.rocket, p.id);
    let Some(optimum) = p.flight.as_ref().and_then(|f| f.optimum_delay).filter(|_| stage == p.rocket.stages().len()) else {
        return Vec::new();
    };
    let ctx = p.form.ctx;
    let tip = health::delay_tip(optimum, set, motor.map(|m| m.delays.as_slice()));
    let seconds = |v: f64| ui::with_unit(v, Quantity::Time, ctx.units);
    let (severity, label) = tip.chip.clone();
    let chip: Element<'a, Message> = chip(severity, label).into();
    let head = row![text(seconds(tip.optimum)).size(TEXT_BODY).style(theme::ink), chip].spacing(SPACE_2).align_y(iced::Center);
    let mut rows = vec![labeled("Optimum", head.boxed())];
    if let Some(tool) = tool {
        rows.push(suggestion_row(set, optimum, tool));
    } else if tip.plugged_only {
        rows.push(labeled("Delays", text("None listed: plugged only").size(TEXT_LABEL).style(theme::muted).boxed()));
    } else if let Some(nearest) = tip.nearest.filter(|n| (n - set).abs() > 1e-9) {
        let use_it = plain_button(text(format!("Use {}", seconds(nearest))).size(TEXT_LABEL).style(theme::colored(|t| t.accent)))
            .padding([2.0, SPACE_2])
            .style(theme::ghost)
            .on_press(Message::UseDelay(nearest));
        rows.push(labeled(
            "Nearest",
            row![text(format!("{} listed", seconds(nearest))).size(TEXT_LABEL).style(theme::muted), use_it].spacing(SPACE_2).align_y(iced::Center).boxed(),
        ));
    }
    rows
}

/// `Drill off 4 s → 10 s (optimum 9.6 s, 0.4 s late)` with an Apply button (hidden once it is what is set), or the warning
/// when the tool cannot reach the optimum: it would take more off than the tool removes, or the motor is too short even
/// undrilled.
fn suggestion_row<'a>(set: f64, optimum: f64, tool: &Tool) -> Element<'a, Message> {
    let s = tool.suggest(optimum);
    let how = if s.early.abs() < 0.05 {
        "on time".to_string()
    } else if s.early > 0.0 {
        format!("{:.1} s early", s.early)
    } else {
        format!("{:.1} s late", -s.early)
    };
    let (line, warn) = match s.limit {
        Limit::None if s.off < 1e-9 => (format!("Leave undrilled: {} (optimum {optimum:.1} s, {how})", secs(s.fires)), false),
        Limit::None => (format!("Drill off {} \u{2192} {} (optimum {optimum:.1} s, {how})", secs(s.off), secs(s.fires)), false),
        Limit::NeedsMore { needs } => {
            (format!("Optimum {optimum:.1} s needs {} off, the tool takes {} max: shortest is {} ({how})", secs(needs), secs(s.off), secs(s.fires)), true)
        }
        Limit::TooShort => (format!("Optimum {optimum:.1} s is past the {} supplied ({how}): pick a longer-delay motor", secs(s.fires)), true),
    };
    let line = text(line).size(TEXT_LABEL).width(Fill);
    let line = if warn { line.style(theme::colored(|t| t.warn)) } else { line.style(theme::muted) };
    let mut parts: Vec<Element<'a, Message>> = vec![line.boxed()];
    if s.limit != Limit::TooShort && (s.fires - set).abs() > 1e-6 {
        let tip = format!("Fire at {}: drill {} off the {} delay", secs(s.fires), secs(s.off), secs(tool.shipped));
        parts.push(button("Apply", Weight::Secondary).tooltip(tip).on_press(Message::Drill(tool.shipped, s.fires)).into());
    }
    row(parts).spacing(SPACE_2).align_y(iced::Center).boxed()
}

/// The parts inside a pod, each a link that selects it.
fn pod_parts<'a>(body: &PodBody) -> Element<'a, Message> {
    let names = body
        .parts()
        .iter()
        .map(|part| (part.id, part.display_name()))
        .chain(body.radials().iter().map(|r| (r.id, r.display_name())))
        .chain(body.internals().iter().map(|i| (i.id, i.display_name())));
    let links: Vec<Element<'a, Message>> = names
        .map(|(id, name)| {
            // A link to the part (accent text, trailing chevron, no chip frame): clicking selects it.
            plain_button(text(format!("{name} ›")).size(TEXT_LABEL).style(theme::colored(|t| t.accent)))
                .padding([2.0, SPACE_2])
                .style(theme::ghost)
                .on_press(Message::SelectPart(id))
                .boxed()
        })
        .collect();
    labeled("Inside", row(links).spacing(SPACE_2).wrap().boxed())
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
pub(super) fn order_label(rocket: &Rocket, id: PartId) -> String {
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

/// The material and finish selects: bulk stock for tubes, fins and discs, fabric for a canopy, cord for the lines. A mass
/// component has no material of its own (its mass is the number), so it has no section.
fn material_rows<'a>(p: &Params<'a>) -> Option<Vec<Element<'a, Message>>> {
    if p.rocket.is_pod(p.id) {
        return None;
    }
    let (material, kind, finish, canopy) = match p.rocket.kind_of(p.id)? {
        PartRef::Axial(part) => (part.material, MaterialKind::Bulk, Some(part.finish), false),
        PartRef::Radial(r) => (r.material, MaterialKind::Bulk, Some(r.finish), false),
        PartRef::Internal(i) => (i.material, i.kind.material_kind()?, None, matches!(i.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. })),
    };
    let options = |kind: MaterialKind| -> Vec<(bowshock_model::MaterialId, String)> { materials_of_kind(kind).map(|m| (m.id, material_label(m))).collect() };
    let mut rows = vec![labeled(if canopy { "Canopy" } else { "Material" }, choose(options(kind), &material, Message::Material))];
    if let Some(InternalPart { kind: InternalKind::Parachute { line_material, .. }, .. }) = p.rocket.internal(p.id) {
        rows.push(labeled("Lines", choose(options(MaterialKind::Line), line_material, Message::LineMaterial)));
    }
    if let Some(radial) = p.rocket.radial(p.id).filter(|r| r.kind.is_fin()) {
        rows.extend(stiffness_rows(p, radial));
    }
    if let Some(finish) = finish {
        let finishes: Vec<(Finish, String)> = Finish::ALL.iter().map(|f| (*f, finish_label(*f))).collect();
        rows.push(labeled("Finish", choose(finishes, &finish, Message::Finish)));
        let cd = match p.rocket.kind_of(p.id)? {
            PartRef::Axial(part) => part.cd_override,
            PartRef::Radial(r) => r.cd_override,
            PartRef::Internal(_) => None,
        };
        rows.extend(drag_rows(p, cd));
    }
    Some(rows)
}

/// `Drag Cd  Computed  Override…`, or the override field and a Clear: the drag coefficient (on the rocket's reference area)
/// that replaces the part's computed drag in the Extended drag build-up.
fn drag_rows<'a>(p: &Params<'a>, cd: Option<f64>) -> Vec<Element<'a, Message>> {
    let ghost = |label: &'static str, message: Message| -> Element<'a, Message> { button(label, Weight::Ghost).on_press(message).into() };
    match cd {
        None => vec![value_row("Drag Cd", "Computed".to_string(), Some(ghost("Override…", Message::StartOverride(Field::CdOverride))))],
        Some(cd) => vec![
            p.form.overridden("Drag Cd", cd, Quantity::Scalar, Field::CdOverride),
            value_row("Computed", "Replaced".to_string(), Some(ghost("Clear", Message::ClearOverride(Field::CdOverride)))),
        ],
    }
}

/// `Basswood · 500 kg/m³`.
pub fn material_label(m: &Material) -> String {
    let density = if m.density < 1.0 { format!("{:.3}", m.density) } else { format!("{:.0}", m.density) };
    format!("{} · {density} {}", m.name, m.kind.density_unit())
}

/// What the fin flutter estimate takes of the fin stock: the material's shear modulus (with its source), a value of the fin's own
/// in its place, and the tip-to-tip allowance.
fn stiffness_rows<'a>(p: &Params<'a>, radial: &RadialPart) -> Vec<Element<'a, Message>> {
    let (material_g, material_source) = radial.material_shear();
    let gpa = |pa: f64| format!("{:.2} GPa", pa / 1.0e9);
    let ghost = |label: &'static str, message: Message| -> Element<'a, Message> { button(label, Weight::Ghost).on_press(message).into() };
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    match radial.shear_modulus {
        None => {
            rows.push(value_row("Shear G", gpa(material_g), Some(ghost("Override…", Message::StartOverride(Field::ShearModulus)))));
            rows.push(container(text(material_source).size(TEXT_LABEL).style(theme::muted)).boxed());
        }
        Some(g) => {
            rows.push(p.form.overridden("G (GPa)", g / 1.0e9, Quantity::Scalar, Field::ShearModulus));
            rows.push(value_row("From material", gpa(material_g), Some(ghost("Clear", Message::ClearOverride(Field::ShearModulus)))));
        }
    }
    rows.push(labeled("Laminate", segmented_fill(&[(false, "Plain"), (true, "Tip-to-tip")], radial.tip_to_tip, Message::TipToTip)));
    if radial.tip_to_tip {
        rows.push(text_row("Flutter G", format!("{} (×2, an estimate)", gpa(radial.flutter_shear_modulus()))));
    }
    rows
}

/// `Regular paint · 60 µm`.
pub fn finish_label(f: Finish) -> String {
    format!("{} · {:.0} µm", f.name(), f.roughness() * 1e6)
}

fn mass<'a>(p: &Params<'a>) -> Vec<Element<'a, Message>> {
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
    let ghost = |label: &'static str, message: Message| -> Element<'a, Message> { button(label, Weight::Ghost).on_press(message).into() };
    let mut rows: Vec<Element<'a, Message>> = Vec::new();

    let computed = props.map_or(0.0, |m| m.mass);
    // A pod set has no override of its own: its mass is its parts' (every copy), read only.
    if rocket.is_pod(p.id) {
        rows.push(value_row("Total", ui::with_unit(computed, Quantity::Mass, units), None));
        rows.push(value_row("CG", ui::with_unit(props.map_or(0.0, |m| m.cg), Quantity::Length, units), None));
        return rows;
    }
    let group = rocket.radial(p.id).filter(|r| r.count > 1).map(|r| r.count);
    let mut computed_text = match group {
        Some(n) => format!("{} ×{n}", ui::with_unit(computed, Quantity::Mass, units)),
        None => ui::with_unit(computed, Quantity::Mass, units),
    };
    // The mass of a pod's part is that of every copy of the pod; overrides are per copy.
    let in_pod = rocket.pod_of(p.id).map(|pod| pod.count);
    if let Some(copies) = in_pod.filter(|n| *n > 1) {
        computed_text = format!("{computed_text} ×{copies}");
    }
    let override_label = if in_pod.is_some() { "Mass / copy" } else { "Mass" };
    match (is_mass_component, mass_override) {
        // A mass component's mass is its own number in 01 Geometry; here it is only read.
        (true, _) => rows.push(value_row("Mass", computed_text, None)),
        (false, None) => rows.push(value_row("Computed", computed_text, Some(ghost("Override…", Message::StartOverride(Field::MassOverride))))),
        (false, Some(m)) => {
            rows.push(f.overridden(override_label, m, Quantity::Mass, Field::MassOverride));
            rows.push(value_row(
                "Computed",
                ui::with_unit(computed_unset(p), Quantity::Mass, units),
                Some(ghost("Clear", Message::ClearOverride(Field::MassOverride))),
            ));
        }
    }

    let station = rocket.part_station(p.id).unwrap_or(0.0);
    let cg = props.map_or(station, |m| m.cg);
    match cg_override {
        None => rows.push(value_row("CG", ui::with_unit(cg, Quantity::Length, units), Some(ghost("Override…", Message::StartOverride(Field::CgOverride))))),
        Some(c) => {
            rows.push(f.overridden("CG from fore", c, Quantity::Length, Field::CgOverride));
            rows.push(value_row("CG", ui::with_unit(cg, Quantity::Length, units), Some(ghost("Clear", Message::ClearOverride(Field::CgOverride)))));
        }
    }

    for check in health::checks(rocket, p.id, p.flight.as_deref(), p.form.ctx) {
        // A chip that would not fit beside its label takes the whole row under it.
        let element: Element<'a, Message> = chip(check.severity, check.text.clone()).into();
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
            InternalKind::CenteringRing { .. } | InternalKind::Bulkhead { .. } => Field::AutoDiameter,
            InternalKind::Parachute { .. } => Field::CanopyDiameter,
            InternalKind::Streamer { .. } => Field::StreamerLength,
            InternalKind::ShockCord { .. } => Field::CordLength,
            InternalKind::MassComponent { .. } => Field::MassValue,
            InternalKind::EjectionCharge { .. } => return None,
        },
    })
}

/// `05 NOTES`, collapsed by default; open it to edit the part's note.
fn notes<'a>(p: &Params<'a>) -> Element<'a, Message> {
    let open = p.state.notes_open;
    let note = p.rocket.note(p.id);
    let caret = glyph::icon(if open { Mark::CaretDown } else { Mark::CaretUp }, Tone::Faint, 10.0);
    let summary: Element<'a, Message> = if open || note.is_empty() {
        Space::new().boxed()
    } else {
        let first = note.lines().next().unwrap_or("");
        text(first.chars().take(24).collect::<String>()).size(TEXT_LABEL).style(theme::muted).boxed()
    };
    let head = mouse_area(row![section_head(5, "Notes"), caret, Space::new().width(Fill).boxed(), summary].spacing(SPACE_2).align_y(iced::Center))
        .on_press(Message::NotesOpen(!open))
        .interaction(mouse::Interaction::Pointer);
    let mut cells: Vec<Element<'a, Message>> = vec![rule(), container(head).padding([SPACE_2, 0.0]).boxed()];
    if open {
        cells.push(
            text_input("Notes about this part", note).on_input(Message::Note).size(TEXT_BODY).font(MONO).padding([4.0, SPACE_2]).style(theme::input).boxed(),
        );
    }
    container(column(cells).spacing(SPACE_2)).padding([SPACE_3, SPACE_3]).width(Fill).boxed()
}

/// The material row labels, exposed for the header's sub-type select of a mass component.
pub fn role_options() -> Vec<(MassRole, String)> {
    MassRole::ALL.iter().map(|r| (*r, r.name().to_string())).collect()
}
