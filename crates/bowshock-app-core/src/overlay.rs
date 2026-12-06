//! The state of the overlays and menus [`Ctx`] holds while they are open: the part context menu, the Scale overlay and the
//! File > Import assemblies… window. Their views and actions live in `part_menu`, `scale` and `import`.

use bowshock_model::{AssemblyDef, PartId, ScaleScope};
use iced::Point;

use crate::ctx::Ctx;
use bowshock_ui::units::Quantity;

/// The factor range [`bowshock_model::Rocket::scale`] accepts.
pub const SCALE_RANGE: (f64, f64) = (0.01, 100.0);

/// An open part context menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartMenuOpen {
    /// The part it is for.
    pub part: PartId,
    /// Where it opened, in window coordinates.
    pub at: Point,
}

/// What the Scale overlay is editing.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleDialog {
    /// The parts to scale; `None` scales the whole rocket.
    pub parts: Option<Vec<PartId>>,
    /// The factor field's text.
    pub factor: String,
    /// The target-length field's text (whole rocket only), in the length unit.
    pub target: String,
    /// Also scale mass overrides (by the cube) and CG overrides.
    pub masses: bool,
}

impl ScaleDialog {
    /// The overlay for the whole rocket, at factor 1.
    pub fn whole(ctx: &Ctx) -> ScaleDialog {
        let unit = Quantity::Length.unit_for(ctx.units);
        ScaleDialog { parts: None, factor: "1".into(), target: bowshock_ui::units::format_in(ctx.doc.rocket().length(), unit), masses: true }
    }

    /// The overlay for the given parts, at factor 1.
    pub fn parts(parts: Vec<PartId>) -> ScaleDialog {
        ScaleDialog { parts: Some(parts), factor: "1".into(), target: String::new(), masses: true }
    }

    /// The factor typed, if it is a number in range.
    pub fn value(&self) -> Option<f64> {
        let v: f64 = self.factor.trim().parse().ok()?;
        (v.is_finite() && (SCALE_RANGE.0..=SCALE_RANGE.1).contains(&v)).then_some(v)
    }

    pub fn scope(&self) -> ScaleScope {
        match &self.parts {
            None => ScaleScope::Whole,
            Some(ids) => ScaleScope::Parts(ids.clone()),
        }
    }
}

/// One assembly of the file and whether it is ticked.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportRow {
    /// The file's definition.
    pub def: AssemblyDef,
    /// Ticked: the buttons carry it out.
    pub checked: bool,
}

/// The open Import window: the file's name and its assemblies.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportDialog {
    /// The file's name.
    pub file: String,
    /// What it holds.
    pub rows: Vec<ImportRow>,
}
