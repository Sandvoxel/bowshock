//! The sections of a selected part's inspector, in the kit's fixed order: 01 Geometry, 02 Position, 03 Material & finish,
//! 04 Mass (with the part's health chips at its end) and 05 Notes. Each builder returns the section's rows; the view puts
//! them in `widgets::field::section`s.

use std::rc::Rc;

use bowshock_model::{
    materials_of_kind, ClusterLayout, DeployEvent, Dim, EventKind, FinSection, Finish, InternalKind, InternalPart, MassRole, Material, MaterialKind,
    MotorMount, MotorSlot, Part, PartId, PartKind, PartRef, PodBody, RadialKind, RadialPart, Rocket,
};
use bowshock_motors::Motor;
use iced::widget::{button as plain_button, container, row, text, text_input, Space};
use iced::{Element, Fill, Widget};

use super::drill::{Limit, Tool};
use super::edit::{Field, Trigger};
use super::form::{choose, text_row, value_row, with_tip, Form};
use super::health;
use super::separation;
use super::symmetry::{linked, Link};
use super::{Message, State};
use bowshock_app_core::checks::Id;
use bowshock_app_core::health::{delay_tip, Flight};
use bowshock_model::Anchor;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_2, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::accordion::Section;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::disclosure::{self, disclosure};
use bowshock_ui::widgets::field::labeled;
use bowshock_ui::widgets::glyph::Tone;
use bowshock_ui::widgets::segmented::segmented_fill;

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
    let open = p.state.accordion.open(key, Some("geometry"));
    let rows = |id: &'static str, build: &dyn Fn() -> Vec<Element<'a, Message>>| if open == Some(id) { build() } else { Vec::new() };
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
    if let Some(summary) = material_summary(p) {
        let body = rows("material", &|| material_rows(p).unwrap_or_default());
        sections.push(Section::new("material", "Material & finish", summary, move || body));
    } else if let Some(pod) = p.rocket.radial(p.id).filter(|r| r.kind.is_pod()) {
        // A pod has no stock of its own, but its drag may be overridden as a whole.
        let summary = pod.cd_override.map_or_else(|| "Computed drag".to_string(), |cd| format!("Cd {cd:.2}"));
        let body = rows("material", &|| drag_rows(p, pod.cd_override));
        sections.push(Section::new("material", "Aerodynamics", summary, move || body));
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

/// The material and finish selects' data for part `p.id`: the stock, its kind, the finish (surfaces only) and whether it is a
/// canopy. `None` for a pod (no stock of its own) and for a part with no material.
fn material_of(p: &Params<'_>) -> Option<(bowshock_model::MaterialId, MaterialKind, Option<Finish>, bool)> {
    if p.rocket.is_pod(p.id) {
        return None;
    }
    Some(match p.rocket.kind_of(p.id)? {
        PartRef::Axial(part) => (part.material, MaterialKind::Bulk, Some(part.finish), false),
        PartRef::Radial(r) => (r.material, MaterialKind::Bulk, Some(r.finish), false),
        PartRef::Internal(i) => (i.material, i.kind.material_kind()?, None, matches!(i.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. })),
    })
}

/// `Birch plywood` for a closed Material & finish section; `None` when the part has no such section.
fn material_summary(p: &Params<'_>) -> Option<String> {
    let (material, kind, ..) = material_of(p)?;
    Some(materials_of_kind(kind).find(|m| m.id == material).map_or_else(String::new, |m| m.name.to_string()))
}

pub fn geometry<'a>(p: &Params<'a>) -> Vec<Element<'a, Message>> {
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
    // Open aft end: a hollow skirt or tube whose base is the rim of the wall (the last part of the airframe only matters).
    if !matches!(part.kind, PartKind::NoseCone { .. }) {
        rows.push(with_tip(
            labeled("Aft end", bowshock_ui::widgets::field::checkbox("Open (hollow)", part.open_aft, Message::OpenAft)),
            "A hollow skirt or tube: the base is the rim of the wall and the floor of the hollow at 80 % of the rim's suction, not a closed disc. It matters for the last part of the airframe; the wall sets the rim.",
        ));
    }
    // The shoulders are rarely touched: behind one disclosure row, a `Fore` and an `Aft` triple with labels that fit the column.
    let mut shoulders: Vec<Element<'a, Message>> = Vec::new();
    let mut hint: Vec<String> = Vec::new();
    for aft in [false, true] {
        let Some(s) = p.rocket.shoulder(part.id, aft) else { continue };
        let (length, diameter, wall) = if aft { ("Aft length", "Aft \u{00D8}", "Aft wall") } else { ("Fore length", "Fore \u{00D8}", "Fore wall") };
        let dims = if aft {
            (Dim::ShoulderLength, Dim::ShoulderDiameter, Dim::ShoulderThickness)
        } else {
            (Dim::ForeShoulderLength, Dim::ForeShoulderDiameter, Dim::ForeShoulderThickness)
        };
        shoulders.push(f.num(length, s.length, Quantity::Length, dim(dims.0)));
        let resolved = p.rocket.shoulder_diameter(part.id, aft).unwrap_or(0.0);
        shoulders.push(f.auto_or(diameter, resolved, Quantity::Length, dim(dims.1), s.diameter <= 0.0, Message::ResetAuto(dim(dims.1))));
        shoulders.push(f.num(wall, s.thickness, Quantity::Length, dim(dims.2)));
        hint.push(format!("{} {}", if aft { "aft" } else { "fore" }, ui::bare(s.length, Quantity::Length, p.form.ctx.units)));
    }
    if !shoulders.is_empty() {
        let open = p.state.disclosed.is_open("shoulders");
        rows.push(disclosure("Shoulders", Some(hint.join(" \u{00B7} ")), open, Message::Disclose("shoulders"), shoulders));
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
            if tip_chord > root_chord {
                rows.push(note("Tip chord is longer than the root chord."));
            }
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
        rows.push(labeled("Outline", button("Outline from image…", Weight::Ghost).on_press(Message::OutlineFromImage).into()));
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

/// A fin set's fillet behind a `Fillet` disclosure row: closed it shows the radius (or `none`); open, the radius, profile and
/// material.
fn fillet_rows<'a>(p: &Params<'a>, radial: &RadialPart) -> Vec<Element<'a, Message>> {
    let open = p.state.disclosed.is_open("fillet");
    let hint = if radial.fillet_radius > 0.0 { ui::with_unit(radial.fillet_radius, Quantity::Length, p.form.ctx.units) } else { "none".to_string() };
    let options: Vec<(bowshock_model::MaterialId, String)> = materials_of_kind(MaterialKind::Bulk).map(|m| (m.id, material_label(m))).collect();
    let shapes = [(bowshock_model::FilletShape::Curved, "Curved"), (bowshock_model::FilletShape::Straight, "Straight")];
    let fields = vec![
        p.form.num("Fillet radius", radial.fillet_radius, Quantity::Length, dim(Dim::FilletRadius)),
        labeled("Fillet shape", segmented_fill(&shapes, radial.fillet_shape, Message::FilletShape)),
        labeled("Fillet material", choose(options, &radial.fillet_material, Message::FilletMaterial)),
    ];
    vec![disclosure("Fillet", Some(hint), open, Message::Disclose("fillet"), fields)]
}

/// A fin set's through-the-wall tab behind a `Tab` disclosure row: a toggle, the tab's height, length and position from the root's
/// leading edge, and *To motor mount* (the height that just meets the mount under the fins). Closed it shows `off` or `on`.
fn tab_rows<'a>(p: &Params<'a>, radial: &RadialPart) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let units = f.ctx.units;
    let length = |v: f64| ui::with_unit(v, Quantity::Length, units);
    let target = p.rocket.fin_tab_target(p.id);
    let to_mount = || -> Element<'a, Message> {
        button("To mount", Weight::Ghost).small().tooltip("Set the tab height to meet the motor mount").on_press(Message::TabToMotor).into()
    };
    let mut rows: Vec<Element<'a, Message>> =
        vec![labeled("Fin tab", bowshock_ui::widgets::field::checkbox("Through the wall", radial.tab.is_some(), Message::TabOn))];
    match radial.tab {
        None => {
            if let Some(t) = target {
                let status = text(format!("{} down", length(t.height))).font(MONO).size(12.5).style(theme::muted);
                rows.push(labeled("Motor mount", row![status, Space::new().width(Fill), to_mount()].spacing(SPACE_2).align_y(iced::Center).boxed()));
            }
        }
        Some(tab) => {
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
        }
    }
    let hint = if radial.tab.is_some() { "on" } else { "off" };
    vec![disclosure("Tab", Some(hint.to_string()), p.state.disclosed.is_open("tab"), Message::Disclose("tab"), rows)]
}

/// A muted one-line note under a field.
fn note<'a>(words: &'a str) -> Element<'a, Message> {
    text(words).size(TEXT_LABEL).style(theme::muted).width(Fill).boxed()
}

fn internal<'a>(p: &Params<'a>, part: &InternalPart) -> Vec<Element<'a, Message>> {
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
            rows.extend(super::ejection::vent_rows(p, part.id));
            if part.kind.bay().is_none() {
                rows.push(super::bay::make_row());
            }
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

/// The `Motor and ejection` disclosure of a motor mount: what the active configuration holds in it (the ejection delay, its
/// charge and, above stage 1, its ignition). Nothing for a mount with no motor (the status strip owns that); a pod's mount, whose
/// motor is chosen in the configuration picker, offers it.
fn motor_section<'a>(p: &Params<'a>) -> Vec<Element<'a, Message>> {
    let config = p.rocket.active_configuration();
    let Some(slot) = config.slot(p.id).filter(|s| s.motor.is_some()) else {
        let in_pod = p.rocket.motor_mounts().into_iter().any(|m| m.id == p.id && m.pod.is_some());
        return if in_pod { vec![labeled("Motor", change_motor("Choose\u{2026}"))] } else { Vec::new() };
    };
    let designation = slot.fitted_label().unwrap_or_default();
    let rows = motor_rows(p, slot);
    let hint = designation;
    vec![disclosure("Motor and ejection", Some(hint), p.state.disclosed.is_open("motor"), Message::Disclose("motor"), rows)]
}

/// The button that opens the configuration picker on the active configuration, where motors are chosen.
fn change_motor<'a>(label: &'static str) -> Element<'a, Message> {
    button(label, Weight::Ghost).small().tooltip("Choose the motor in the configuration picker").on_press(Message::OpenChooser).into()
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
    let motor_line = row![text(shown).size(TEXT_BODY).style(theme::ink).width(Fill), change_motor("Change\u{2026}")].spacing(SPACE_2).align_y(iced::Center);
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

/// The one row under the ejection delay: the optimum (burnout to apogee of the live flight) with a chip for how far the set
/// delay is off, and the one action that fixes it: for an adjustable motor the drill that gets closest ([`Tool::suggest`], with
/// its working in the tooltip), else the nearest delay the motor lists. Empty without a flight, for a stage whose ejection
/// separates it (only the last stage's delay fires at apogee) and for a delay set to infinity.
fn delay_tip_rows<'a>(p: &Params<'a>, set: f64, motor: Option<&Motor>, tool: Option<&Tool>) -> Vec<Element<'a, Message>> {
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
    cells.push(Space::new().width(Fill).boxed());
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    if let Some(tool) = tool {
        let (action, warning) = suggestion(set, optimum, tool);
        cells.extend(action);
        rows.push(labeled("Optimum", row(cells).spacing(SPACE_2).align_y(iced::Center).boxed()));
        rows.extend(warning);
    } else {
        if tip.plugged_only {
            cells.push(text("None listed: plugged only").size(TEXT_LABEL).style(theme::muted).boxed());
        } else if let Some(nearest) = tip.nearest.filter(|n| (n - set).abs() > 1e-9) {
            let use_it = plain_button(text(format!("Use {}", seconds(nearest))).size(TEXT_LABEL).style(theme::colored(|t| t.accent)))
                .padding([2.0, SPACE_2])
                .style(theme::ghost)
                .on_press(Message::UseDelay(nearest));
            cells.push(bowshock_ui::widgets::tip::hover::<Message>(use_it.boxed(), format!("The nearest delay this motor lists: {}", seconds(nearest))));
        }
        rows.push(labeled("Optimum", row(cells).spacing(SPACE_2).align_y(iced::Center).boxed()));
    }
    rows
}

/// What to do about the delay of a drillable motor: an *Apply* button (hidden once it is what is set) whose tooltip says what
/// is drilled, and a warning line when the tool cannot reach the optimum (it would take more off than the tool removes, or the
/// motor is too short even undrilled).
fn suggestion<'a>(set: f64, optimum: f64, tool: &Tool) -> (Option<Element<'a, Message>>, Option<Element<'a, Message>>) {
    let s = tool.suggest(optimum);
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
    let action = (s.limit != Limit::TooShort && (s.fires - set).abs() > 1e-6).then(|| {
        let apply = plain_button(text(format!("Apply {}", secs(s.fires))).size(TEXT_LABEL).style(theme::colored(|t| t.accent)))
            .padding([2.0, SPACE_2])
            .style(theme::ghost)
            .on_press(Message::Drill(tool.shipped, s.fires));
        bowshock_ui::widgets::tip::hover::<Message>(apply.boxed(), line.clone())
    });
    let warning = warn.then(|| text(line).size(TEXT_LABEL).width(Fill).style(theme::colored(|t| t.warn)).boxed());
    (action, warning)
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

/// The material and finish selects: bulk stock for tubes, fins and discs, fabric for a canopy, cord for the lines. A mass
/// component has no material of its own (its mass is the number), so it has no section.
fn material_rows<'a>(p: &Params<'a>) -> Option<Vec<Element<'a, Message>>> {
    let (material, kind, finish, canopy) = material_of(p)?;
    let options = |kind: MaterialKind| -> Vec<(bowshock_model::MaterialId, String)> { materials_of_kind(kind).map(|m| (m.id, material_label(m))).collect() };
    let mut rows = vec![labeled(if canopy { "Canopy" } else { "Material" }, choose(options(kind), &material, Message::Material))];
    if let Some(InternalPart { kind: InternalKind::Parachute { line_material, .. }, .. }) = p.rocket.internal(p.id) {
        rows.push(labeled("Lines", choose(options(MaterialKind::Line), line_material, Message::LineMaterial)));
    }
    if let Some(radial) = p.rocket.radial(p.id).filter(|r| r.kind.is_fin()) {
        rows.extend(stiffness_rows(p, radial));
    }
    if let Some(finish) = finish {
        rows.push(labeled("Finish", choose(finish_options(Some(finish)), &finish, Message::Finish)));
        if let Finish::Custom(_) = finish {
            rows.push(p.form.num("Roughness", finish.roughness(), Quantity::Roughness, Field::Roughness));
        }
        let cd = match p.rocket.kind_of(p.id)? {
            PartRef::Axial(part) => part.cd_override,
            PartRef::Radial(r) => r.cd_override,
            PartRef::Internal(_) => None,
        };
        // The drag override is for the few who know the part's Cd: behind `Advanced`.
        rows.push(disclosure::advanced(p.state.disclosed.is_open("advanced"), Message::Disclose("advanced"), drag_rows(p, cd)));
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

/// The material's name: the select is one column wide, so the density (which truncated the label) is not in it.
pub fn material_label(m: &Material) -> String {
    m.name.to_string()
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
            // Where the number comes from is for hovering, not for the layout.
            let row = value_row("Shear G", gpa(material_g), Some(ghost("Override…", Message::StartOverride(Field::ShearModulus))));
            rows.push(bowshock_ui::widgets::tip::hover(row, material_source.to_string()));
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

/// The finish select's options: the five presets, then the custom one. A part (or selection) with a custom finish lists it as it is
/// (`Custom (60 µm)`); otherwise the entry is `Custom…`, which starts from the finish the part has now (`current`; with a mixed
/// selection, `None`, from [`CUSTOM_START`]), so choosing it changes nothing but gives the roughness field to edit.
pub fn finish_options(current: Option<Finish>) -> Vec<(Finish, String)> {
    let mut options: Vec<(Finish, String)> = Finish::ALL.iter().map(|f| (*f, finish_label(*f))).collect();
    options.push(match current {
        Some(custom @ Finish::Custom(_)) => (custom, finish_label(custom)),
        Some(preset) => (Finish::custom(preset.roughness()), "Custom…".to_string()),
        None => (CUSTOM_START, "Custom…".to_string()),
    });
    options
}

/// Where a `Custom…` finish starts for a selection whose parts disagree: 60 µm, OpenRocket's regular paint.
const CUSTOM_START: Finish = Finish::Custom(60_000);

/// `Regular paint · 20 µm`; a roughness under 10 µm keeps its decimal (`Polished · 0.5 µm`); `Custom (60 µm)`.
pub fn finish_label(f: Finish) -> String {
    if let Finish::Custom(_) = f {
        return f.label();
    }
    let um = f.roughness() * 1e6;
    if um < 10.0 {
        format!("{} · {:.1} µm", f.name(), um)
    } else {
        format!("{} · {:.0} µm", f.name(), um)
    }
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
        (false, None) => rows.push(value_row(computed_label, computed_text, Some(ghost("Override…", Message::StartOverride(Field::MassOverride))))),
        (false, Some(m)) => {
            rows.push(f.overridden(override_label, m, Quantity::Mass, Field::MassOverride));
            rows.push(value_row(
                computed_label,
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

    for check in checks {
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
