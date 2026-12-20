//! Section 03: material and finish, the stiffness rows and the drag override.

use bowshock_model::{
    materials_of_kind, Finish, InternalKind, InternalPart, Material, MaterialKind, PartRef, RadialPart, TipToTipCloth, TipToTipLayup, TipToTipWeave,
};
use iced::Element;

use crate::build::inspector::edit::Field;
use crate::build::inspector::form::{choose, text_row, value_row};
use crate::build::inspector::Message;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::disclosure::{self};
use bowshock_ui::widgets::field::labeled;
use bowshock_ui::widgets::segmented::segmented_fill;

use super::{ghost_button, Params};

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
pub(super) fn material_summary(p: &Params<'_>) -> Option<String> {
    let (material, kind, ..) = material_of(p)?;
    Some(materials_of_kind(kind).find(|m| m.id == material).map_or_else(String::new, |m| m.name.to_string()))
}

/// The material and finish selects: bulk stock for tubes, fins and discs, fabric for a canopy, cord for the lines. A mass
/// component has no material of its own (its mass is the number), so it has no section.
pub(super) fn material_rows<'a>(p: &Params<'a>) -> Option<Vec<Element<'a, Message>>> {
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
pub(super) fn drag_rows<'a>(p: &Params<'a>, cd: Option<f64>) -> Vec<Element<'a, Message>> {
    match cd {
        None => vec![value_row("Drag Cd", "Computed".to_string(), Some(ghost_button("Override…", Message::StartOverride(Field::CdOverride))))],
        Some(cd) => vec![
            p.form.overridden("Drag Cd", cd, Quantity::Scalar, Field::CdOverride),
            value_row("Computed", "Replaced".to_string(), Some(ghost_button("Clear", Message::ClearOverride(Field::CdOverride)))),
        ],
    }
}

/// The material's name: the select is one column wide, so the density (which truncated the label) is not in it.
pub fn material_label(m: &Material) -> String {
    m.name.to_string()
}
/// Bulk material picker row for a part (reused by the Fin Flutter section).
pub(super) fn bulk_material_row<'a>(material: bowshock_model::MaterialId) -> Element<'a, Message> {
    let options: Vec<(bowshock_model::MaterialId, String)> = materials_of_kind(MaterialKind::Bulk).map(|m| (m.id, material_label(m))).collect();
    labeled("Material", choose(options, &material, Message::Material))
}

/// What the fin flutter estimate takes of the fin stock: the material's shear modulus (with its source), a value of the fin's own
/// in its place, and the tip-to-tip allowance.
pub(super) fn stiffness_rows<'a>(p: &Params<'a>, radial: &RadialPart) -> Vec<Element<'a, Message>> {
    let (material_g, material_source) = radial.material_shear();
    let gpa = |pa: f64| format!("{:.2} GPa", pa / 1.0e9);
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    match radial.shear_modulus {
        None => {
            // Where the number comes from is for hovering, not for the layout.
            let row = value_row("Shear G", gpa(material_g), Some(ghost_button("Override…", Message::StartOverride(Field::ShearModulus))));
            rows.push(bowshock_ui::widgets::tip::hover(row, material_source.to_string()));
        }
        Some(g) => {
            rows.push(p.form.overridden("G (GPa)", g / 1.0e9, Quantity::Scalar, Field::ShearModulus));
            rows.push(value_row("From material", gpa(material_g), Some(ghost_button("Clear", Message::ClearOverride(Field::ShearModulus)))));
        }
    }
    let current = radial.tip_to_tip;
    let cloth_options = vec![
        (None, "None".to_string()),
        (Some(TipToTipCloth::Fiberglass), TipToTipCloth::Fiberglass.label().to_string()),
        (Some(TipToTipCloth::Carbon), TipToTipCloth::Carbon.label().to_string()),
    ];
    rows.push(labeled(
        "Tip-to-tip",
        choose(cloth_options, &current.map(|l| l.cloth), move |cloth| {
            Message::TipToTip(cloth.map(|c| match current {
                Some(l) => TipToTipLayup { cloth: c, ..l },
                None => TipToTipLayup::new(c, 1, TipToTipWeave::ZeroNinety),
            }))
        }),
    ));
    if let Some(layup) = current {
        const PLIES: [(u8, &str); 6] = [(1, "1"), (2, "2"), (3, "3"), (4, "4"), (5, "5"), (6, "6")];
        rows.push(labeled("Plies", segmented_fill(&PLIES, layup.clamped_plies(), move |plies| Message::TipToTip(Some(TipToTipLayup { plies, ..layup })))));
        rows.push(labeled(
            "Weave",
            segmented_fill(
                &[(TipToTipWeave::ZeroNinety, TipToTipWeave::ZeroNinety.label()), (TipToTipWeave::PlusMinus45, TipToTipWeave::PlusMinus45.label())],
                layup.weave,
                move |weave| Message::TipToTip(Some(TipToTipLayup { weave, ..layup })),
            ),
        ));
        let core_t = radial.effective(p.copy).kind.thickness().unwrap_or(0.0);
        let (t_eff, g_eff) = radial.flutter_thickness_and_shear(core_t);
        rows.push(text_row("CLT", format!("{} \u{00B7} {}", bowshock_ui::ui::with_unit(t_eff, Quantity::Length, p.form.ctx.settings.units), gpa(g_eff))));
    }
    rows
}

/// The finish select's options: the presets, then the custom one (listed as is when the part has it, else `Custom…` from the
/// current finish, or from [`CUSTOM_START`] for a mixed selection).
pub fn finish_options(current: Option<Finish>) -> Vec<(Finish, String)> {
    let mut options: Vec<(Finish, String)> = Finish::ALL.iter().map(|f| (*f, finish_label(*f))).collect();
    options.push(match current {
        Some(custom @ Finish::Custom(_)) => (custom, finish_label(custom)),
        Some(preset) => (Finish::custom(preset.roughness()), "Custom…".to_string()),
        None => (CUSTOM_START, "Custom…".to_string()),
    });
    options
}

/// Where a `Custom…` finish starts for a selection whose parts disagree: 60 µm, the `.ork` regular paint.
const CUSTOM_START: Finish = Finish::Custom(60_000);

/// `Regular paint · 20 µm`; a roughness under 10 µm keeps its decimal (`Polished · 0.5 µm`); `Custom (60 µm)`.
fn finish_label(f: Finish) -> String {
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
