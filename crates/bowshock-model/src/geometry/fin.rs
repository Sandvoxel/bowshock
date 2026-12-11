//! Fin descriptions shared by every fin planform: through-the-wall tab, fillet profile, plate section and planform family.

use serde::{Deserialize, Serialize};

/// A fin's through-the-wall tab: a rectangle of the plate thickness continuing inward past the body wall to the motor mount.
/// It adds mass but no aerodynamics and does not change the flutter speed (Martin, NACA TN 4197: root clamped either way).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FinTab {
    /// How far the tab reaches inward from the root edge (the body's outer surface), m.
    pub height: f64,
    /// Length of the tab along the root, m.
    pub length: f64,
    /// Distance from the root's leading edge to the tab's fore edge, m.
    pub position: f64,
}

impl FinTab {
    /// Volume of one fin's tab of plate thickness `thickness` (m^3).
    pub fn volume(&self, thickness: f64) -> f64 {
        self.height.max(0.0) * self.length.max(0.0) * thickness.max(0.0)
    }

    /// Station range `(fore, aft)` of the tab along the body, given the station of the root's leading edge.
    pub fn span(&self, root_station: f64) -> (f64, f64) {
        (root_station + self.position, root_station + self.position + self.length)
    }
}

/// The profile of a fin's fillet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilletShape {
    /// Concave quarter-circle of the fillet radius: the smooth bead a finger or a spoon leaves.
    #[default]
    Curved,
    /// A straight 45 degree chamfer whose legs are the fillet radius.
    Straight,
}

impl FilletShape {
    /// Cross-section of one side's fillet (m^2) for legs of `radius`.
    pub fn area(self, radius: f64) -> f64 {
        match self {
            FilletShape::Curved => radius * radius * (1.0 - std::f64::consts::FRAC_PI_4),
            FilletShape::Straight => radius * radius / 2.0,
        }
    }
}

/// Section of a fin's plate. Not `Eq` or `Hash`: [`FinSection::Hexagonal`] carries its wedge fraction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FinSection {
    /// Flat plate with square edges.
    #[default]
    Square,
    /// Edges rounded over.
    Rounded,
    /// Symmetric airfoil.
    Airfoil,
    /// Sharp-edged double wedge: two flat faces meeting at mid-chord.
    DoubleWedge,
    /// Sharp-edged hexagonal (modified double wedge) section: a wedge of this fraction of the chord at the leading and at the
    /// trailing edge with a flat mid-section. `0 < f <= 0.5` ([`FinSection::clamp_wedge_fraction`]); 0.5 is the double wedge.
    Hexagonal(f64),
    /// Sharp-edged biconvex (circular-arc) section.
    Biconvex,
}

impl FinSection {
    /// The wedge fraction a new hexagonal section has.
    pub const DEFAULT_WEDGE_FRACTION: f64 = 0.25;
    /// The smallest wedge fraction [`FinSection::clamp_wedge_fraction`] allows (the wave drag grows as its inverse).
    pub const MIN_WEDGE_FRACTION: f64 = 0.01;
    /// The largest wedge fraction: the two wedges meet at mid-chord, a double wedge.
    pub const MAX_WEDGE_FRACTION: f64 = 0.5;

    /// Every section (a hexagonal one with the default wedge).
    pub const ALL: [FinSection; 6] = [
        FinSection::Square,
        FinSection::Rounded,
        FinSection::Airfoil,
        FinSection::DoubleWedge,
        FinSection::Hexagonal(FinSection::DEFAULT_WEDGE_FRACTION),
        FinSection::Biconvex,
    ];

    /// `f` limited to the valid wedge fractions; the default when it is not a number.
    pub fn clamp_wedge_fraction(f: f64) -> f64 {
        if f.is_nan() {
            Self::DEFAULT_WEDGE_FRACTION
        } else {
            f.clamp(Self::MIN_WEDGE_FRACTION, Self::MAX_WEDGE_FRACTION)
        }
    }

    /// Display name.
    pub fn name(self) -> &'static str {
        match self {
            FinSection::Square => "Square",
            FinSection::Rounded => "Rounded",
            FinSection::Airfoil => "Airfoil",
            FinSection::DoubleWedge => "Double wedge",
            FinSection::Hexagonal(_) => "Hexagonal",
            FinSection::Biconvex => "Biconvex",
        }
    }

    /// Plate volume as a fraction of planform area x thickness: square 1, rounded 0.9 (estimate), symmetric four-digit NACA
    /// airfoil 0.685, double wedge 1/2, hexagonal `1 - f` (wedge fraction `f`), biconvex 2/3.
    pub fn volume_factor(self) -> f64 {
        match self {
            FinSection::Square => 1.0,
            FinSection::Rounded => 0.9,
            FinSection::Airfoil => 0.685,
            FinSection::DoubleWedge => 0.5,
            FinSection::Hexagonal(f) => 1.0 - Self::clamp_wedge_fraction(f),
            FinSection::Biconvex => 2.0 / 3.0,
        }
    }
}

/// Planform family of a fin set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FinPlanform {
    /// Trapezoid: [`RadialKind::FinSet`](crate::RadialKind::FinSet).
    Trapezoidal,
    /// Half ellipse on the root: [`RadialKind::EllipticalFin`](crate::RadialKind::EllipticalFin).
    Elliptical,
    /// Arbitrary polygon: [`RadialKind::FreeformFin`](crate::RadialKind::FreeformFin).
    Freeform,
}

impl FinPlanform {
    /// Every planform.
    pub const ALL: [FinPlanform; 3] = [FinPlanform::Trapezoidal, FinPlanform::Elliptical, FinPlanform::Freeform];

    /// Display name.
    pub fn name(self) -> &'static str {
        match self {
            FinPlanform::Trapezoidal => "Trapezoidal",
            FinPlanform::Elliptical => "Elliptical",
            FinPlanform::Freeform => "Freeform",
        }
    }
}
