//! Axial parts: nose, tube and transition kinds, nose profile families, shoulders and the placed [`Part`].
//! Profiles follow Crowell, "The Descriptive Geometry of Nose Cones" (1996); Niskanen 2009, appendix A.

use serde::{Deserialize, Serialize};

use crate::material::{Finish, MaterialId};
use crate::nose::NoseProfile;
use crate::skip::{is_false, is_zero};
use crate::PartId;

/// Nose cone profile family.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum NoseShape {
    /// Straight cone.
    Conical,
    /// Tangent ogive.
    TangentOgive,
    /// Von Karman (Haack LD) minimum-drag shape. Equal to `Haack(0.0)`.
    VonKarman,
    /// Half ellipse.
    Elliptical,
    /// Parabolic with K = 1.
    Parabolic,
    /// Power series `r = R (x/L)^n`, `0 < n <= 1` (`n = 1` is a cone, 0.5 a half-power "parabola").
    PowerSeries(f64),
    /// Haack series with shape constant `C`: `0` is the LD-Haack (Von Karman), 1/3 the LV-Haack, 2/3 the tangent-ogive-like
    /// "Haack tangent".
    Haack(f64),
}

impl NoseShape {
    /// One of each family, parametric ones with their conventional default.
    pub const LIST: [NoseShape; 7] = [
        NoseShape::Conical,
        NoseShape::TangentOgive,
        NoseShape::VonKarman,
        NoseShape::Elliptical,
        NoseShape::Parabolic,
        NoseShape::PowerSeries(0.5),
        NoseShape::Haack(1.0 / 3.0),
    ];

    /// Display name.
    pub fn name(&self) -> &'static str {
        match self {
            NoseShape::Conical => "Conical",
            NoseShape::TangentOgive => "Tangent ogive",
            NoseShape::VonKarman => "Von Kármán",
            NoseShape::Elliptical => "Elliptical",
            NoseShape::Parabolic => "Parabolic",
            NoseShape::PowerSeries(_) => "Power series",
            NoseShape::Haack(_) => "Haack series",
        }
    }

    /// The shape parameter (`n` or `C`) of a parametric family.
    pub fn parameter(&self) -> Option<f64> {
        match *self {
            NoseShape::PowerSeries(n) | NoseShape::Haack(n) => Some(n),
            _ => None,
        }
    }
}

/// Geometry of one airframe part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PartKind {
    /// Nose cone ending at `diameter`, optionally with a spherical tip.
    NoseCone {
        /// Profile family (of the sharp nose; with a tip radius the sphere replaces its tip, see [`crate::nose`]).
        shape: NoseShape,
        /// Length along the axis as built: from the apex of the tip sphere (the point when `tip_radius` is 0) to the base.
        length: f64,
        /// Aft (base) diameter.
        diameter: f64,
        /// Radius of the spherical tip, tangent to the profile (Crowell 1996); 0 is pointed. Limited by
        /// [`PartKind::tip_radius_limits`].
        #[serde(default, skip_serializing_if = "is_zero")]
        tip_radius: f64,
    },
    /// Cylindrical body tube.
    BodyTube {
        /// Length along the axis.
        length: f64,
        /// Outer diameter.
        diameter: f64,
    },
    /// Conical transition (a boattail when it contracts).
    Transition {
        /// Length along the axis.
        length: f64,
        /// Diameter at the fore face.
        fore_diameter: f64,
        /// Diameter at the aft face.
        aft_diameter: f64,
    },
}

impl PartKind {
    /// Display name: "Nose cone", "Body tube", "Transition", or "Boattail" when aft < fore.
    pub fn name(&self) -> &'static str {
        match self {
            PartKind::NoseCone { .. } => "Nose cone",
            PartKind::BodyTube { .. } => "Body tube",
            PartKind::Transition { fore_diameter, aft_diameter, .. } => {
                if aft_diameter < fore_diameter {
                    "Boattail"
                } else {
                    "Transition"
                }
            }
        }
    }

    /// Length along the axis.
    pub fn length(&self) -> f64 {
        match *self {
            PartKind::NoseCone { length, .. } | PartKind::BodyTube { length, .. } | PartKind::Transition { length, .. } => length,
        }
    }

    /// Diameter at the fore face (0 for a nose cone).
    pub fn fore_diameter(&self) -> f64 {
        match *self {
            PartKind::NoseCone { .. } => 0.0,
            PartKind::BodyTube { diameter, .. } => diameter,
            PartKind::Transition { fore_diameter, .. } => fore_diameter,
        }
    }

    /// Diameter at the aft face.
    pub fn aft_diameter(&self) -> f64 {
        match *self {
            PartKind::NoseCone { diameter, .. } | PartKind::BodyTube { diameter, .. } => diameter,
            PartKind::Transition { aft_diameter, .. } => aft_diameter,
        }
    }

    /// This kind with its length replaced.
    pub fn with_length(&self, length: f64) -> PartKind {
        let mut out = self.clone();
        match &mut out {
            PartKind::NoseCone { length: l, .. } | PartKind::BodyTube { length: l, .. } | PartKind::Transition { length: l, .. } => *l = length,
        }
        out.sanitized_tip()
    }

    /// This kind with its aft diameter replaced (a nose cone's base diameter, a tube's only diameter).
    pub fn with_aft_diameter(&self, diameter: f64) -> PartKind {
        let mut out = self.clone();
        match &mut out {
            PartKind::NoseCone { diameter: d, .. } | PartKind::BodyTube { diameter: d, .. } | PartKind::Transition { aft_diameter: d, .. } => *d = diameter,
        }
        out.sanitized_tip()
    }

    /// This kind with its fore diameter replaced: unchanged for a nose cone (always a point), the one diameter for a body tube.
    pub fn with_fore_diameter(&self, diameter: f64) -> PartKind {
        match self {
            PartKind::NoseCone { .. } => self.clone(),
            PartKind::BodyTube { .. } => self.with_aft_diameter(diameter),
            PartKind::Transition { length, aft_diameter, .. } => PartKind::Transition { length: *length, fore_diameter: diameter, aft_diameter: *aft_diameter },
        }
    }

    /// Outer radius at `z` from the part's fore face (clamped to the part).
    pub fn radius_at(&self, z: f64) -> f64 {
        match *self {
            PartKind::NoseCone { shape, length, diameter, tip_radius } => NoseProfile::new(shape, length, diameter, tip_radius).radius(z),
            PartKind::BodyTube { diameter, .. } => diameter / 2.0,
            PartKind::Transition { length, fore_diameter, aft_diameter } => {
                let t = if length > 0.0 { (z / length).clamp(0.0, 1.0) } else { 1.0 };
                (fore_diameter + (aft_diameter - fore_diameter) * t) / 2.0
            }
        }
    }

    /// Outer profile as `(z, radius)` from the part's fore face, fore to aft: a nose is sampled ([`NoseProfile::profile`]),
    /// tubes and transitions use two points.
    pub fn profile(&self) -> Vec<(f64, f64)> {
        match *self {
            PartKind::NoseCone { shape, length, diameter, tip_radius } => NoseProfile::new(shape, length, diameter, tip_radius).profile(),
            PartKind::BodyTube { length, diameter } => {
                vec![(0.0, diameter / 2.0), (length, diameter / 2.0)]
            }
            PartKind::Transition { length, fore_diameter, aft_diameter } => vec![(0.0, fore_diameter / 2.0), (length, aft_diameter / 2.0)],
        }
    }

    /// The stock a new part of this kind is made of.
    pub fn default_material(&self) -> MaterialId {
        match self {
            PartKind::NoseCone { .. } => MaterialId::POLYSTYRENE,
            PartKind::BodyTube { .. } | PartKind::Transition { .. } => MaterialId::CARDBOARD,
        }
    }
}

pub(crate) fn nose_radius(shape: NoseShape, l: f64, r: f64, x: f64) -> f64 {
    let t = x / l;
    let v = match shape {
        NoseShape::Conical => r * t,
        NoseShape::TangentOgive => {
            let rho = (r * r + l * l) / (2.0 * r);
            ((rho * rho - (l - x) * (l - x)).max(0.0)).sqrt() + r - rho
        }
        NoseShape::VonKarman => haack(r, t, 0.0),
        NoseShape::Elliptical => r * (1.0 - (1.0 - t) * (1.0 - t)).max(0.0).sqrt(),
        NoseShape::Parabolic => r * (2.0 * t - t * t),
        NoseShape::PowerSeries(n) => r * t.powf(n.clamp(0.01, 1.0)),
        NoseShape::Haack(c) => haack(r, t, c),
    };
    v.clamp(0.0, r)
}

/// Haack series radius at fraction `t` of the length: `R/sqrt(pi) * sqrt(theta - sin(2 theta)/2 + C sin^3 theta)`.
fn haack(r: f64, t: f64, c: f64) -> f64 {
    let theta = (1.0 - 2.0 * t).clamp(-1.0, 1.0).acos();
    r * ((theta - (2.0 * theta).sin() / 2.0 + c * theta.sin().powi(3)) / std::f64::consts::PI).max(0.0).sqrt()
}

/// A shoulder: the short tube a nose cone or transition inserts into the neighbouring airframe tube (Niskanen 2009, appendix A.7).
/// It is made of the part's material and adds mass but no length.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shoulder {
    /// Length of the shoulder along the axis, metres. 0 means no shoulder.
    pub length: f64,
    /// Outer diameter, metres; 0 follows the inner diameter of the tube it enters (`AUTO`).
    pub diameter: f64,
    /// Wall thickness, metres. A thickness of at least the radius makes the shoulder solid.
    pub thickness: f64,
}

impl Shoulder {
    /// No shoulder, with a default 2 mm wall ready for when one is added.
    pub const NONE: Shoulder = Shoulder { length: 0.0, diameter: 0.0, thickness: 0.002 };

    /// Whether there is a shoulder.
    pub fn is_some(&self) -> bool {
        self.length > 0.0
    }

    /// Whether this is [`Shoulder::NONE`] untouched (so it need not be saved).
    pub fn is_default(&self) -> bool {
        *self == Shoulder::NONE
    }
}

impl Default for Shoulder {
    fn default() -> Self {
        Shoulder::NONE
    }
}

/// One placed airframe part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    /// Unique, stable id.
    pub id: PartId,
    /// Geometry.
    pub kind: PartKind,
    /// User-given name, `None` for the kind's name.
    #[serde(default)]
    pub name: Option<String>,
    /// What the shell is made of.
    pub material: MaterialId,
    /// Outside finish (sets skin-friction roughness).
    pub finish: Finish,
    /// Shell wall thickness, metres. A thickness of at least the radius makes the part solid.
    pub thickness: f64,
    /// Mass that replaces the computed one, kg.
    #[serde(default)]
    pub mass_override: Option<f64>,
    /// CG that replaces the computed one, metres behind the part's fore face.
    #[serde(default)]
    pub cg_override: Option<f64>,
    /// Drag coefficient (on the rocket's reference area) that replaces the part's computed drag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cd_override: Option<f64>,
    /// The shoulder at the fore face (transitions only: a nose cone has no fore shoulder).
    #[serde(default, skip_serializing_if = "Shoulder::is_default")]
    pub shoulder_fore: Shoulder,
    /// The shoulder at the aft face (nose cones and transitions).
    #[serde(default, skip_serializing_if = "Shoulder::is_default")]
    pub shoulder_aft: Shoulder,
    /// The aft face is open: a hollow skirt or tube whose base is the rim ([`Part::thickness`]) around the hollow
    /// ([`Part::aft_bore_radius`]); mass is unchanged. Body tubes and transitions only.
    #[serde(default, skip_serializing_if = "is_false")]
    pub open_aft: bool,
}

/// Station of each part's fore face from the fore end of the stack, with the total length last (`len = parts + 1`).
pub(crate) fn stack_stations(parts: &[Part]) -> Vec<f64> {
    let mut out = Vec::with_capacity(parts.len() + 1);
    let mut z = 0.0;
    for p in parts {
        out.push(z);
        z += p.kind.length();
    }
    out.push(z);
    out
}

impl Part {
    /// A part of `kind` with the default material (and its usual wall), regular paint and no overrides.
    pub fn new(id: PartId, kind: PartKind) -> Part {
        let material = kind.default_material();
        Part {
            id,
            kind,
            name: None,
            material,
            finish: Finish::default(),
            thickness: material.material().default_wall,
            mass_override: None,
            cg_override: None,
            cd_override: None,
            shoulder_fore: Shoulder::NONE,
            shoulder_aft: Shoulder::NONE,
            open_aft: false,
        }
    }

    /// The user's name, or the kind's ("Body tube").
    pub fn display_name(&self) -> String {
        self.name.clone().unwrap_or_else(|| self.kind.name().to_string())
    }

    /// Inner diameter of the shell at `z` from the fore face: the outer diameter less twice the wall, never negative.
    pub fn inner_diameter_at(&self, z: f64) -> f64 {
        (2.0 * (self.kind.radius_at(z) - self.thickness)).max(0.0)
    }

    /// Inner radius of the open aft end (the outer radius there less the wall): the radius of the hollow behind which the base is
    /// the rim. `None` for a closed end, a nose cone, and a wall that fills the part (a solid end has no hollow).
    pub fn aft_bore_radius(&self) -> Option<f64> {
        if !self.open_aft || matches!(self.kind, PartKind::NoseCone { .. }) {
            return None;
        }
        let bore = self.kind.aft_diameter() / 2.0 - self.thickness;
        (bore > 0.0).then_some(bore)
    }
}
