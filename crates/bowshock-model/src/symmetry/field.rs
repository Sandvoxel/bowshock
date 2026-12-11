//! The fields of a radial part a single copy may hold on its own.

use serde::{Deserialize, Serialize};

use crate::geometry::RadialKind;
use crate::handles::Dim;

/// A value of a radial part that one copy may hold on its own (*Unlink for this fin*). Position and angle are never
/// per-copy: the group stores a start angle and the copies are spaced evenly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RadialField {
    /// Fin root chord (trapezoidal and elliptical).
    RootChord,
    /// Fin tip chord (trapezoidal).
    TipChord,
    /// Fin height above the surface (trapezoidal and elliptical).
    Span,
    /// Fin sweep length (trapezoidal).
    Sweep,
    /// Fin plate thickness.
    Thickness,
    /// Fin cant, radians.
    Cant,
    /// Launch lug length.
    Length,
    /// Launch lug outer diameter or rail button head diameter.
    Diameter,
    /// Rail button height.
    Height,
}

impl RadialField {
    /// The field edited by `dim`, if copies may differ in it.
    pub fn of_dim(dim: Dim) -> Option<RadialField> {
        Some(match dim {
            Dim::RootChord => RadialField::RootChord,
            Dim::TipChord => RadialField::TipChord,
            Dim::Span => RadialField::Span,
            Dim::Sweep => RadialField::Sweep,
            Dim::Thickness => RadialField::Thickness,
            Dim::Cant => RadialField::Cant,
            Dim::Length => RadialField::Length,
            Dim::Diameter => RadialField::Diameter,
            Dim::Height => RadialField::Height,
            _ => return None,
        })
    }

    /// The dimension this field is edited as.
    pub fn dim(self) -> Dim {
        match self {
            RadialField::RootChord => Dim::RootChord,
            RadialField::TipChord => Dim::TipChord,
            RadialField::Span => Dim::Span,
            RadialField::Sweep => Dim::Sweep,
            RadialField::Thickness => Dim::Thickness,
            RadialField::Cant => Dim::Cant,
            RadialField::Length => Dim::Length,
            RadialField::Diameter => Dim::Diameter,
            RadialField::Height => Dim::Height,
        }
    }

    /// Lower-case name for the lanes' override list and the menus (`cant`, `root chord`).
    pub fn name(self) -> &'static str {
        match self {
            RadialField::RootChord => "root chord",
            RadialField::TipChord => "tip chord",
            RadialField::Span => "height",
            RadialField::Sweep => "sweep",
            RadialField::Thickness => "thickness",
            RadialField::Cant => "cant",
            RadialField::Length => "length",
            RadialField::Diameter => "diameter",
            RadialField::Height => "height",
        }
    }

    /// Whether a part of `kind` has this field (a trapezoid has a tip chord, an ellipse does not; a freeform fin's outline
    /// is its vertices, so only its thickness and cant can differ).
    pub fn applies_to(self, kind: &RadialKind) -> bool {
        self.read(kind, 0.0).is_some()
    }

    /// The field's value in `kind` (`cant` is the part's cant, passed separately because it is not in the kind).
    pub(super) fn read(self, kind: &RadialKind, cant: f64) -> Option<f64> {
        match (self, kind) {
            (RadialField::RootChord, RadialKind::FinSet { root_chord, .. } | RadialKind::EllipticalFin { root_chord, .. }) => Some(*root_chord),
            (RadialField::TipChord, RadialKind::FinSet { tip_chord, .. }) => Some(*tip_chord),
            (RadialField::Span, RadialKind::FinSet { span, .. } | RadialKind::EllipticalFin { span, .. }) => Some(*span),
            (RadialField::Sweep, RadialKind::FinSet { sweep, .. }) => Some(*sweep),
            (RadialField::Thickness, k) => k.thickness(),
            (RadialField::Cant, k) if k.is_fin() => Some(cant),
            (RadialField::Length, RadialKind::LaunchLug { length, .. }) => Some(*length),
            (RadialField::Diameter, RadialKind::LaunchLug { diameter, .. } | RadialKind::RailButton { diameter, .. }) => Some(*diameter),
            (RadialField::Height, RadialKind::RailButton { height, .. }) => Some(*height),
            _ => None,
        }
    }

    /// Writes `value` into `kind` (or `cant`); false if the field does not apply.
    pub(super) fn write(self, kind: &mut RadialKind, cant: &mut f64, value: f64) -> bool {
        match (self, kind) {
            (RadialField::RootChord, RadialKind::FinSet { root_chord, .. } | RadialKind::EllipticalFin { root_chord, .. }) => *root_chord = value,
            (RadialField::TipChord, RadialKind::FinSet { tip_chord, .. }) => *tip_chord = value,
            (RadialField::Span, RadialKind::FinSet { span, .. } | RadialKind::EllipticalFin { span, .. }) => *span = value,
            (RadialField::Sweep, RadialKind::FinSet { sweep, .. }) => *sweep = value,
            (
                RadialField::Thickness,
                RadialKind::FinSet { thickness, .. } | RadialKind::EllipticalFin { thickness, .. } | RadialKind::FreeformFin { thickness, .. },
            ) => *thickness = value,
            (RadialField::Cant, k) if k.is_fin() => *cant = value,
            (RadialField::Length, RadialKind::LaunchLug { length, .. }) => *length = value,
            (RadialField::Diameter, RadialKind::LaunchLug { diameter, .. } | RadialKind::RailButton { diameter, .. }) => *diameter = value,
            (RadialField::Height, RadialKind::RailButton { height, .. }) => *height = value,
            _ => return false,
        }
        true
    }
}

/// One loosened field: copy `index` of a group holds `value` for `field` instead of the group's own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldOverride {
    /// The copy (0 is A).
    pub index: u8,
    /// The field.
    pub field: RadialField,
    /// Its value for that copy, SI (metres, radians).
    pub value: f64,
}
