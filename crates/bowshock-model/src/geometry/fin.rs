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

/// Reinforcing cloth for tip-to-tip composite lamination across adjacent fins and the body tube.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TipToTipCloth {
    /// 6 oz/yd² E-glass weave.
    #[default]
    Fiberglass,
    /// 5.7 oz/yd² carbon fiber weave.
    Carbon,
}

impl TipToTipCloth {
    /// Every cloth option in UI order.
    pub const ALL: [TipToTipCloth; 2] = [TipToTipCloth::Fiberglass, TipToTipCloth::Carbon];

    /// Select label with areal weight.
    pub fn label(self) -> &'static str {
        match self {
            TipToTipCloth::Fiberglass => "Fiberglass (6 oz)",
            TipToTipCloth::Carbon => "Carbon (5.7 oz)",
        }
    }

    /// Short name for template labels.
    pub fn short_name(self) -> &'static str {
        match self {
            TipToTipCloth::Fiberglass => "Fiberglass",
            TipToTipCloth::Carbon => "Carbon",
        }
    }
}

/// Fiber weave orientation relative to the fin root/span axes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TipToTipWeave {
    /// 0/90° aligned with root chord and span.
    #[default]
    ZeroNinety,
    /// ±45° bias cut for torsional shear stiffness.
    PlusMinus45,
}

impl TipToTipWeave {
    /// Every weave option in UI order.
    pub const ALL: [TipToTipWeave; 2] = [TipToTipWeave::ZeroNinety, TipToTipWeave::PlusMinus45];

    /// Short angle label.
    pub fn label(self) -> &'static str {
        match self {
            TipToTipWeave::ZeroNinety => "0/90\u{00B0}",
            TipToTipWeave::PlusMinus45 => "\u{00B1}45\u{00B0}",
        }
    }
}

/// Classical Lamination Theory (CLT) tip-to-tip composite sandwich layup applied symmetrically to both fin faces and the body wrap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TipToTipLayup {
    /// Reinforcing cloth.
    pub cloth: TipToTipCloth,
    /// Plies per fin face (`1..=6`).
    pub plies: u8,
    /// Fiber weave orientation.
    pub weave: TipToTipWeave,
}

impl Default for TipToTipLayup {
    fn default() -> Self {
        Self { cloth: TipToTipCloth::Fiberglass, plies: 1, weave: TipToTipWeave::ZeroNinety }
    }
}

impl TipToTipLayup {
    /// Minimum plies per side.
    pub const MIN_PLIES: u8 = 1;
    /// Maximum plies per side.
    pub const MAX_PLIES: u8 = 6;

    /// Creates a layup with `plies` clamped to `1..=6`.
    pub fn new(cloth: TipToTipCloth, plies: u8, weave: TipToTipWeave) -> Self {
        Self { cloth, plies: plies.clamp(Self::MIN_PLIES, Self::MAX_PLIES), weave }
    }

    /// Plies clamped to `1..=6`.
    pub fn clamped_plies(self) -> u8 {
        self.plies.clamp(Self::MIN_PLIES, Self::MAX_PLIES)
    }

    /// Cured thickness of one ply, m.
    pub fn ply_thickness_m(self) -> f64 {
        match self.cloth {
            TipToTipCloth::Fiberglass => 0.00018,
            TipToTipCloth::Carbon => 0.00020,
        }
    }

    /// In-plane shear modulus `G_s` of the cured skin laminate, Pa.
    pub fn skin_shear_modulus_pa(self) -> f64 {
        match (self.cloth, self.weave) {
            (TipToTipCloth::Fiberglass, TipToTipWeave::ZeroNinety) => 4.0e9,
            (TipToTipCloth::Fiberglass, TipToTipWeave::PlusMinus45) => 9.0e9,
            (TipToTipCloth::Carbon, TipToTipWeave::ZeroNinety) => 5.0e9,
            (TipToTipCloth::Carbon, TipToTipWeave::PlusMinus45) => 25.0e9,
        }
    }

    /// CLT sandwich-plate effective `(t_tot, G_eff)` (`m`, `Pa`) from core thickness `core_t` and core shear modulus `core_g`.
    pub fn effective_thickness_and_shear(self, core_t: f64, core_g: f64) -> (f64, f64) {
        let core_t = core_t.max(0.0);
        let core_g = core_g.max(0.0);
        let t_tot = core_t + 2.0 * f64::from(self.clamped_plies()) * self.ply_thickness_m();
        if t_tot <= 0.0 {
            return (0.0, core_g);
        }
        let r3 = (core_t / t_tot).powi(3);
        let g_eff = core_g * r3 + self.skin_shear_modulus_pa() * (1.0 - r3);
        (t_tot, g_eff)
    }

    /// Cured areal mass (cloth + ~1:1 epoxy resin) per ply, kg/m².
    pub fn areal_mass_kg_m2(self) -> f64 {
        match self.cloth {
            TipToTipCloth::Fiberglass => 0.40,
            TipToTipCloth::Carbon => 0.38,
        }
    }

    /// Span fraction (`0.5..=1.0`) for 1-based `ply` (`1..=N`): ply 1 covers 100% span, stepping down linearly to 50% at ply `N`.
    pub fn ply_span_fraction(self, ply: u8) -> f64 {
        let n = self.clamped_plies();
        if n <= 1 || ply <= 1 {
            return 1.0;
        }
        let idx = ply.min(n) - 1;
        (1.0 - 0.5 * f64::from(idx) / f64::from(n - 1)).clamp(0.5, 1.0)
    }
}

/// Deserializes `Option<TipToTipLayup>` while accepting legacy boolean `tip_to_tip` (`true` -> 1-ply 0/90° fiberglass, `false` -> `None`).
pub(super) fn deserialize_tip_to_tip<'de, D>(deserializer: D) -> Result<Option<TipToTipLayup>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct Visitor;

    impl<'de> serde::de::Visitor<'de> for Visitor {
        type Value = Option<TipToTipLayup>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a tip-to-tip layup object, a legacy boolean, or null")
        }

        fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> {
            Ok(v.then(TipToTipLayup::default))
        }

        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_some<D2>(self, deserializer: D2) -> Result<Self::Value, D2::Error>
        where
            D2: serde::Deserializer<'de>,
        {
            deserializer.deserialize_any(self)
        }

        fn visit_map<A>(self, map: A) -> Result<Self::Value, A::Error>
        where
            A: serde::de::MapAccess<'de>,
        {
            let mut layup = TipToTipLayup::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
            layup.plies = layup.clamped_plies();
            Ok(Some(layup))
        }
    }

    deserializer.deserialize_any(Visitor)
}
