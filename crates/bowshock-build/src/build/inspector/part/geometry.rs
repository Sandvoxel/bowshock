//! Section 01 for axial and radial parts: the geometry rows, fin sections, fillet and tab.

use bowshock_model::{materials_of_kind, Dim, FinSection, MaterialKind, Part, PartKind, PartRef, PodBody, RadialKind, RadialPart};
use iced::widget::{row, text, Space};
use iced::{Element, Fill, Widget};

use crate::build::inspector::edit::Field;
use crate::build::inspector::form::{choose, ghost_button, text_row, with_tip};
use crate::build::inspector::symmetry::linked;
use crate::build::inspector::Message;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_2, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::disclosure::disclosure;
use bowshock_ui::widgets::field::labeled;
use bowshock_ui::widgets::segmented::segmented_fill;

use super::internal::internal;
use super::material::material_label;
use super::{aero_row, dim, link_button, note, Params};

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

pub(super) fn geometry<'a>(p: &Params<'a>) -> Vec<Element<'a, Message>> {
    match p.rocket.kind_of(p.id) {
        Some(PartRef::Axial(part)) => axial(p, part),
        Some(PartRef::Radial(radial)) => radial_rows(p, radial),
        Some(PartRef::Internal(part)) => internal(p, part),
        None => Vec::new(),
    }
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
    rows.extend(crate::build::inspector::ejection::vent_rows(p, part.id));
    rows.extend(crate::build::inspector::recovery::joint_rows(p, part.id));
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
        rows.push(labeled("Outline", ghost_button("Outline from image…", Message::OutlineFromImage)));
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
        if !matches!(current, FinSection::Square | FinSection::Rounded) {
            rows.push(p.form.num("Edge radius", radial.edge_radius, Quantity::Length, Field::EdgeRadius));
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
/// leading edge, and *To motor mount* (meets the mount under the fins, between its centering rings). Closed it shows `off` or `on`.
fn tab_rows<'a>(p: &Params<'a>, radial: &RadialPart) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let units = f.ctx.units;
    let length = |v: f64| ui::with_unit(v, Quantity::Length, units);
    let target = p.rocket.fin_tab_target(p.id);
    let to_mount = || -> Element<'a, Message> {
        button("To mount", Weight::Ghost).small().tooltip("Reach the motor mount, between the centering rings").on_press(Message::TabToMotor).into()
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
                    let ring = p.rocket.fin_tab_issues(p.id).iter().any(|i| matches!(i, bowshock_model::TabIssue::HitsRing(_)));
                    if gap.abs() < 1.0e-4 && !ring {
                        rows.push(text_row("Motor mount", "reached".to_string()));
                    } else {
                        let state = if ring {
                            "through a ring".to_string()
                        } else if gap > 0.0 {
                            format!("{} short", length(gap))
                        } else {
                            format!("{} too deep", length(-gap))
                        };
                        let status = text(state).font(MONO).size(12.5).style(theme::muted);
                        rows.push(labeled("Motor mount", row![status, Space::new().width(Fill), to_mount()].spacing(SPACE_2).align_y(iced::Center).boxed()));
                    }
                }
                None => rows.push(text_row("Motor mount", "none under the fins, or rings fill the root".to_string())),
            }
        }
    }
    let hint = if radial.tab.is_some() { "on" } else { "off" };
    vec![disclosure("Tab", Some(hint.to_string()), p.state.disclosed.is_open("tab"), Message::Disclose("tab"), rows)]
}

/// The parts inside a pod, each a link that selects it.
fn pod_parts<'a>(body: &PodBody) -> Element<'a, Message> {
    let names = body
        .parts()
        .iter()
        .map(|part| (part.id, part.display_name()))
        .chain(body.radials().iter().map(|r| (r.id, r.display_name())))
        .chain(body.internals().iter().map(|i| (i.id, i.display_name())));
    let links: Vec<Element<'a, Message>> = names.map(|(id, name)| link_button(format!("{name} ›"), Message::SelectPart(id))).collect();
    labeled("Inside", row(links).spacing(SPACE_2).wrap().boxed())
}
