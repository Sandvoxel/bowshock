//! The state of the overlays and menus [`App`](crate::app::App) holds while they are open: the part context menu, the Scale overlay and the
//! File > Import assemblies… window. Their views and actions live in `part_menu`, `scale` and `import`.

use bowshock_app_core::Ctx;
use bowshock_model::{AssemblyDef, PartId, ScaleScope};
use bowshock_ui::units::{self, Quantity, Unit};
use iced::Point;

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
    /// The target, rather than its derived factor, is the last field the user edited.
    target_is_source: bool,
    /// Also scale mass overrides (by the cube) and CG overrides.
    pub masses: bool,
}

impl ScaleDialog {
    /// The overlay for the whole rocket, at factor 1.
    pub fn whole(ctx: &Ctx) -> ScaleDialog {
        let unit = Quantity::Length.unit_for(ctx.settings.units);
        ScaleDialog { parts: None, factor: "1".into(), target: units::format_in(ctx.doc.rocket().length(), unit), target_is_source: false, masses: true }
    }

    /// The overlay for the given parts, at factor 1.
    pub fn parts(parts: Vec<PartId>) -> ScaleDialog {
        ScaleDialog { parts: Some(parts), factor: "1".into(), target: String::new(), target_is_source: false, masses: true }
    }

    pub fn set_factor(&mut self, text: String, length: f64, unit: &Unit) {
        self.factor = text;
        self.target_is_source = false;
        if self.parts.is_none() {
            self.target = self.value(length, unit).map(|f| units::format_in(length * f, unit)).unwrap_or_default();
        }
    }

    pub fn set_target(&mut self, text: String, length: f64, unit: &Unit) {
        self.target = text;
        self.target_is_source = true;
        self.factor = self.value(length, unit).map(|f| f.to_string()).unwrap_or_default();
    }

    /// Validate the last edited field, not its rounded display counterpart.
    pub fn value(&self, length: f64, unit: &Unit) -> Result<f64, ScaleError> {
        let range = SCALE_RANGE.0..=SCALE_RANGE.1;
        if !self.target_is_source {
            return self.factor.trim().parse().ok().filter(|f| range.contains(f)).ok_or(ScaleError::Factor);
        }
        if length <= 0.0 {
            return Err(ScaleError::NoCurrentLength);
        }
        let target = self.target.trim().parse::<f64>().ok().filter(|t| t.is_finite() && *t > 0.0).ok_or(ScaleError::TargetLength)?;
        let factor = unit.to_si(target) / length;
        if !range.contains(&factor) {
            return Err(ScaleError::TargetRange);
        }
        Ok(factor)
    }

    pub fn scope(&self) -> ScaleScope {
        match &self.parts {
            None => ScaleScope::Whole,
            Some(ids) => ScaleScope::Parts(ids.clone()),
        }
    }
}

#[derive(Debug)]
pub enum ScaleError {
    Factor,
    NoCurrentLength,
    TargetLength,
    TargetRange,
}

impl std::fmt::Display for ScaleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Factor => write!(f, "Enter a factor from {} to {}.", SCALE_RANGE.0, SCALE_RANGE.1),
            Self::NoCurrentLength => f.write_str("The rocket has no current length to scale."),
            Self::TargetLength => f.write_str("Enter a target length greater than zero."),
            Self::TargetRange => write!(f, "Target length must be {}× to {}× the current length.", SCALE_RANGE.0, SCALE_RANGE.1),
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
    /// Already imported to each destination in this dialog session.
    pub to_rocket: bool,
    pub to_library: bool,
}

/// The open Import window: the file's name and its assemblies.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportDialog {
    /// The file's name.
    pub file: String,
    /// What it holds.
    pub rows: Vec<ImportRow>,
    /// The outcome of the last attempt that did not import every selected row.
    pub feedback: Option<ImportFeedback>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportFeedback {
    pub summary: String,
    pub refusals: Vec<String>,
}
