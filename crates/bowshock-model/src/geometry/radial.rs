//! Radial parts: fins, lugs, rail buttons and pods placed around an axial part, and their geometry.

use serde::{Deserialize, Serialize};

use super::{FilletShape, FinPlanform, FinSection, FinTab, PodBody, TipToTipLayup};
use crate::material::{Finish, MaterialId};
use crate::skip::is_zero;
use crate::symmetry::FieldOverride;
use crate::PartId;

fn is_default_shape(s: &FilletShape) -> bool {
    *s == FilletShape::default()
}

fn epoxy() -> MaterialId {
    MaterialId::EPOXY
}

fn is_epoxy(m: &MaterialId) -> bool {
    *m == MaterialId::EPOXY
}

/// Segments in the polygon that stands for an elliptical fin's outline.
const ELLIPSE_SEGMENTS: usize = 24;

/// Geometry of a part attached to the side of an axial part (a "radial" part), repeated around the axis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RadialKind {
    /// A trapezoidal fin: root on the parent, tip `span` out, the tip's leading edge `sweep` aft of the root's.
    FinSet {
        /// Chord along the parent at the root.
        root_chord: f64,
        /// Chord at the tip.
        tip_chord: f64,
        /// Distance from the parent surface to the tip.
        span: f64,
        /// How far the tip's leading edge is behind the root's, along the axis.
        sweep: f64,
        /// Plate thickness.
        thickness: f64,
    },
    /// An elliptical fin: a half ellipse standing on the root, semi-axes `root_chord / 2` and `span`.
    EllipticalFin {
        /// Chord along the parent at the root (the ellipse's major axis).
        root_chord: f64,
        /// Distance from the parent surface to the tip.
        span: f64,
        /// Plate thickness.
        thickness: f64,
    },
    /// A fin of any outline: a closed polygon of `(z, height)` points, `z` along the axis from the fore end of the root and
    /// `height` above the parent surface. The root is the edge between the first and last point, so those two have height 0.
    FreeformFin {
        /// Polygon vertices in order (at least three).
        points: Vec<(f64, f64)>,
        /// Plate thickness.
        thickness: f64,
    },
    /// A tube parallel to the axis, standing off the surface.
    LaunchLug {
        /// Length along the axis.
        length: f64,
        /// Outer diameter.
        diameter: f64,
    },
    /// A rail button: a stem out from the surface with a wider head.
    RailButton {
        /// Height above the surface.
        height: f64,
        /// Head diameter.
        diameter: f64,
    },
    /// A pod: a small rocket of its own ([`PodBody`]) parallel to the core, `gap` off its surface (boosters, strap-ons). Its
    /// `offset` is where its fore face lies along the parent; its parts are edited through the [`Rocket`](crate::Rocket).
    Pod {
        /// Clear distance from the parent's surface to the pod's outermost surface, metres (negative never; 0 touches).
        gap: f64,
        /// The pod's own parts.
        body: PodBody,
    },
}

impl RadialKind {
    /// Display name.
    pub fn name(&self) -> &'static str {
        match self {
            RadialKind::FinSet { .. } | RadialKind::EllipticalFin { .. } | RadialKind::FreeformFin { .. } => "Fin set",
            RadialKind::LaunchLug { .. } => "Launch lug",
            RadialKind::RailButton { .. } => "Rail button",
            RadialKind::Pod { .. } => "Pod",
        }
    }

    /// Whether this is a fin of any planform.
    pub fn is_fin(&self) -> bool {
        self.fin_planform().is_some()
    }

    /// The planform family of a fin; `None` for lugs and buttons.
    pub fn fin_planform(&self) -> Option<FinPlanform> {
        match self {
            RadialKind::FinSet { .. } => Some(FinPlanform::Trapezoidal),
            RadialKind::EllipticalFin { .. } => Some(FinPlanform::Elliptical),
            RadialKind::FreeformFin { .. } => Some(FinPlanform::Freeform),
            _ => None,
        }
    }

    /// Plate thickness of a fin.
    pub fn thickness(&self) -> Option<f64> {
        match *self {
            RadialKind::FinSet { thickness, .. } | RadialKind::EllipticalFin { thickness, .. } | RadialKind::FreeformFin { thickness, .. } => Some(thickness),
            _ => None,
        }
    }

    /// How much of the parent's length it occupies along the axis.
    pub fn extent(&self) -> f64 {
        match self {
            RadialKind::FinSet { root_chord, .. } | RadialKind::EllipticalFin { root_chord, .. } => *root_chord,
            RadialKind::FreeformFin { points, .. } => points.iter().map(|p| p.0).fold(0.0, f64::max),
            RadialKind::LaunchLug { length, .. } => *length,
            RadialKind::RailButton { diameter, .. } => *diameter,
            RadialKind::Pod { body, .. } => body.length(),
        }
    }

    /// This kind placed with its fore edge at `offset` on its parent: a fin may sweep forward (negative sweep), but its tip's
    /// leading edge may not go ahead of the parent's fore face, so the sweep is limited to `-offset`.
    pub fn limited_at(&self, offset: f64) -> RadialKind {
        match self {
            RadialKind::FinSet { root_chord, tip_chord, span, sweep, thickness } => {
                RadialKind::FinSet { root_chord: *root_chord, tip_chord: *tip_chord, span: *span, sweep: sweep.max(-offset), thickness: *thickness }
            }
            RadialKind::FreeformFin { points, thickness } => {
                RadialKind::FreeformFin { points: points.iter().map(|&(z, h)| (z.max(-offset), h)).collect(), thickness: *thickness }
            }
            _ => self.clone(),
        }
    }

    /// The least length of the part that must lie on its parent: a quarter of a fin's root chord, half a pod, all of a lug or
    /// button.
    pub fn min_attached(&self) -> f64 {
        if self.is_fin() {
            self.extent() / 4.0
        } else if self.is_pod() {
            self.extent() / 2.0
        } else {
            self.extent()
        }
    }

    /// Whether this rides the launch rail: a rail button or a launch lug.
    pub fn is_rail_guide(&self) -> bool {
        matches!(self, RadialKind::RailButton { .. } | RadialKind::LaunchLug { .. })
    }

    /// Whether this is a pod set.
    pub fn is_pod(&self) -> bool {
        matches!(self, RadialKind::Pod { .. })
    }

    /// The pod's body.
    pub fn pod_body(&self) -> Option<&PodBody> {
        match self {
            RadialKind::Pod { body, .. } => Some(body),
            _ => None,
        }
    }

    /// The trapezoidal fin outline as `(z, height)` points (`z` from the root's fore end, `height` above the parent surface): root
    /// leading, tip leading, tip trailing, root trailing. `None` for other kinds (see [`planform`](Self::planform)).
    pub fn fin_outline(&self) -> Option<[(f64, f64); 4]> {
        match *self {
            RadialKind::FinSet { root_chord, tip_chord, span, sweep, .. } => Some([(0.0, 0.0), (sweep, span), (sweep + tip_chord, span), (root_chord, 0.0)]),
            _ => None,
        }
    }

    /// The outline of any fin as a closed polygon of `(z, height)` points: the trapezoid's corners, an ellipse sampled in 24
    /// segments, or the freeform points. `None` for lugs and buttons.
    pub fn planform(&self) -> Option<Vec<(f64, f64)>> {
        match self {
            RadialKind::FinSet { .. } => self.fin_outline().map(|o| o.to_vec()),
            RadialKind::EllipticalFin { root_chord, span, .. } => Some(
                (0..=ELLIPSE_SEGMENTS)
                    .map(|i| {
                        let phi = std::f64::consts::PI * i as f64 / ELLIPSE_SEGMENTS as f64;
                        (root_chord / 2.0 * (1.0 - phi.cos()), if i == 0 || i == ELLIPSE_SEGMENTS { 0.0 } else { span * phi.sin() })
                    })
                    .collect(),
            ),
            RadialKind::FreeformFin { points, .. } => Some(points.clone()),
            _ => None,
        }
    }

    /// Planform area of one fin, m^2.
    pub fn fin_area(&self) -> Option<f64> {
        match self {
            RadialKind::FinSet { root_chord, tip_chord, span, .. } => Some((root_chord + tip_chord) / 2.0 * span),
            RadialKind::EllipticalFin { root_chord, span, .. } => Some(std::f64::consts::FRAC_PI_4 * root_chord * span),
            RadialKind::FreeformFin { points, .. } => Some(polygon_area_centroid(points).0),
            _ => None,
        }
    }

    /// Centroid of one fin's planform as `(z, height)`, `z` from the fore end of the root.
    pub fn fin_centroid(&self) -> Option<(f64, f64)> {
        match self {
            RadialKind::EllipticalFin { root_chord, span, .. } => Some((root_chord / 2.0, 4.0 * span / (3.0 * std::f64::consts::PI))),
            RadialKind::FinSet { .. } | RadialKind::FreeformFin { .. } => {
                let (_, z, h) = polygon_area_centroid(&self.planform()?);
                Some((z, h))
            }
            _ => None,
        }
    }

    /// Distance from the parent surface to the fin tip.
    pub fn fin_span(&self) -> Option<f64> {
        match self {
            RadialKind::FinSet { span, .. } | RadialKind::EllipticalFin { span, .. } => Some(*span),
            RadialKind::FreeformFin { points, .. } => Some(points.iter().map(|p| p.1).fold(0.0, f64::max)),
            _ => None,
        }
    }

    /// This fin with another planform, keeping root chord, span and thickness (a new trapezoid gets tip chord 0.4 and sweep 0.3
    /// of the root chord; a freeform fin starts as the current outline). Anything else is returned unchanged.
    pub fn with_planform(&self, planform: FinPlanform) -> RadialKind {
        let (Some(current), Some(thickness)) = (self.fin_planform(), self.thickness()) else {
            return self.clone();
        };
        if current == planform {
            return self.clone();
        }
        let (root_chord, span) = (self.extent(), self.fin_span().unwrap_or(0.0));
        match planform {
            FinPlanform::Trapezoidal => RadialKind::FinSet { root_chord, tip_chord: 0.4 * root_chord, span, sweep: 0.3 * root_chord, thickness },
            FinPlanform::Elliptical => RadialKind::EllipticalFin { root_chord, span, thickness },
            FinPlanform::Freeform => RadialKind::FreeformFin { points: self.planform().unwrap_or_default(), thickness },
        }
    }
}

/// Signed-area-free `(area, centroid z, centroid h)` of a polygon by the shoelace formula (the area is absolute). A degenerate
/// polygon gets the average of its vertices.
pub(crate) fn polygon_area_centroid(points: &[(f64, f64)]) -> (f64, f64, f64) {
    let n = points.len();
    if n == 0 {
        return (0.0, 0.0, 0.0);
    }
    let (mut a2, mut cz, mut ch) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (p, q) = (points[i], points[(i + 1) % n]);
        let cross = p.0 * q.1 - q.0 * p.1;
        a2 += cross;
        cz += (p.0 + q.0) * cross;
        ch += (p.1 + q.1) * cross;
    }
    if a2.abs() < 1e-18 {
        let k = n as f64;
        return (0.0, points.iter().map(|p| p.0).sum::<f64>() / k, points.iter().map(|p| p.1).sum::<f64>() / k);
    }
    (a2.abs() / 2.0, cz / (3.0 * a2), ch / (3.0 * a2))
}

/// The edge of its parent a radial or internal part is placed from (the position section's *Relative to*): the part keeps its
/// distance from it when the parent is resized.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    /// The part's fore edge from the parent's fore face.
    Top,
    /// The part's middle from the parent's middle.
    Middle,
    /// The part's aft edge from the parent's aft face (a fin flush with the tube's end has offset 0).
    Bottom,
}

impl Anchor {
    /// Every anchor, in menu order.
    pub const ALL: [Anchor; 3] = [Anchor::Top, Anchor::Middle, Anchor::Bottom];

    /// The menu label for a parent named `parent`.
    pub fn label(self, parent: &str) -> String {
        match self {
            Anchor::Top => format!("Top of {parent}"),
            Anchor::Middle => format!("Middle of {parent}"),
            Anchor::Bottom => format!("Bottom of {parent}"),
        }
    }

    /// The displayed offset (positive aft, as in `.ork` files) of a part `extent` long whose fore edge is `offset` from the
    /// parent's fore face, in a parent `parent_length` long.
    pub fn shown(self, offset: f64, extent: f64, parent_length: f64) -> f64 {
        match self {
            Anchor::Top => offset,
            Anchor::Middle => offset + extent / 2.0 - parent_length / 2.0,
            Anchor::Bottom => offset + extent - parent_length,
        }
    }

    /// The inverse of [`shown`](Self::shown): the offset from the parent's fore face for a displayed offset.
    pub fn offset(self, shown: f64, extent: f64, parent_length: f64) -> f64 {
        match self {
            Anchor::Top => shown,
            Anchor::Middle => shown + parent_length / 2.0 - extent / 2.0,
            Anchor::Bottom => shown + parent_length - extent,
        }
    }
}

/// A radial part placed on an axial part: `count` linked copies spaced evenly around it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadialPart {
    /// Unique id, from the same sequence as axial part ids.
    pub id: PartId,
    /// Geometry shared by every copy.
    pub kind: RadialKind,
    /// The axial part it sits on.
    pub parent: PartId,
    /// Distance from the parent's fore face to the fore edge of the part.
    pub offset: f64,
    /// Angle of the first copy, radians: 0 is +Y, increasing towards +X.
    pub angle: f64,
    /// Number of copies, evenly spaced.
    pub count: u8,
    /// User-given name, `None` for the kind's name.
    #[serde(default)]
    pub name: Option<String>,
    /// What each copy is made of.
    pub material: MaterialId,
    /// Outside finish.
    pub finish: Finish,
    /// Section of a fin's plate (ignored by lugs and buttons).
    #[serde(default)]
    pub cross_section: FinSection,
    /// Fin cant: rotation about the fin's own span axis, radians (positive spins the rocket the same way as increasing angle).
    #[serde(default)]
    pub cant: f64,
    /// Leading-edge radius of each fin, metres; 0 is sharp. Flown at most half the thickness (see [`RadialPart::le_radius`]).
    #[serde(default, skip_serializing_if = "is_zero", serialize_with = "serialize_edge_radius")]
    pub edge_radius: f64,
    /// What the offset is measured from; `None` is the kind's default (the bottom for a fin, else the top).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<Anchor>,
    /// Mass of the whole group (all `count` copies) that replaces the computed one, kg.
    #[serde(default)]
    pub mass_override: Option<f64>,
    /// CG that replaces the computed one, metres behind the group's fore edge.
    #[serde(default)]
    pub cg_override: Option<f64>,
    /// Drag coefficient of the whole group (all `count` copies, on the rocket's reference area) that replaces the computed
    /// drag. On a pod it replaces the drag of the pod's every part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cd_override: Option<f64>,
    /// Per-copy overrides of single fields loosened from the group (see [`crate::symmetry`]); each names a copy (`index < count`)
    /// and a field that applies to `kind`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<FieldOverride>,
    /// Per-copy angles when the copies are not evenly spaced: `None` means evenly from [`RadialPart::angle`]; when set it has
    /// `count` entries and `angle` is the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_angles: Option<Vec<f64>>,
    /// Original lettering after copies left the group: `letters[i]` is the index copy `i` had when whole (`0` is `A`), so a
    /// group that lost `A` reads `B, C`. Empty means `A, B, ...`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub letters: Vec<u8>,
    /// Radius of the concave epoxy fillet along both sides of each fin's root, metres; 0 means none. Mass only (Barrowman
    /// ignores its aerodynamics).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fillet_radius: f64,
    /// The fillet's profile: curved (the default) or a straight chamfer.
    #[serde(default, skip_serializing_if = "is_default_shape")]
    pub fillet_shape: FilletShape,
    /// What the fillet is made of.
    #[serde(default = "epoxy", skip_serializing_if = "is_epoxy")]
    pub fillet_material: MaterialId,
    /// Shear modulus in Pa of this fin stock replacing the material's own in the flutter estimate; `None` takes
    /// [`crate::Material::shear_modulus`]. Fins only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shear_modulus: Option<f64>,
    /// Tip-to-tip composite sandwich layup across the fins and body tube; `None` for plain fins.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "super::fin::deserialize_tip_to_tip")]
    pub tip_to_tip: Option<TipToTipLayup>,
    /// The through-the-wall tab of each fin, `None` for fins glued only to the outside of the tube. Fins only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<FinTab>,
}

thread_local! {
    /// Whether a non-zero [`RadialPart::edge_radius`] was serialised since [`sees_edge_radius`] started.
    static EDGE_RADIUS_SEEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` (which serialises a document) and tells whether it wrote a fin edge radius.
pub(crate) fn sees_edge_radius<T>(f: impl FnOnce() -> T) -> (T, bool) {
    let outer = EDGE_RADIUS_SEEN.with(|seen| seen.replace(false));
    let out = f();
    (out, EDGE_RADIUS_SEEN.with(|seen| seen.replace(outer)))
}

// Only reached for a non-zero value (zero is skipped); the file format needs to know a document uses it.
fn serialize_edge_radius<S: serde::Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    EDGE_RADIUS_SEEN.with(|seen| seen.set(true));
    s.serialize_f64(*v)
}

impl RadialPart {
    /// The leading-edge radius flown for a fin `thickness` thick: [`RadialPart::edge_radius`], never past half the thickness.
    pub fn le_radius(&self, thickness: f64) -> f64 {
        self.edge_radius.min(thickness / 2.0).max(0.0)
    }

    /// A group with the default material for its kind, regular paint, a square section, no cant and no overrides.
    pub fn new(id: PartId, kind: RadialKind, parent: PartId, offset: f64, angle: f64, count: u8) -> RadialPart {
        let material = Self::default_material(&kind);
        RadialPart {
            id,
            kind,
            anchor: None,
            parent,
            offset,
            angle,
            count,
            name: None,
            material,
            finish: Finish::default(),
            cross_section: FinSection::default(),
            cant: 0.0,
            edge_radius: 0.0,
            mass_override: None,
            cg_override: None,
            cd_override: None,
            overrides: Vec::new(),
            instance_angles: None,
            letters: Vec::new(),
            fillet_radius: 0.0,
            fillet_shape: FilletShape::default(),
            fillet_material: MaterialId::EPOXY,
            shear_modulus: None,
            tip_to_tip: None,
            tab: None,
        }
    }

    /// The shear modulus (Pa) and its source of the fin stock itself: the material's, or birch plywood's (and a source that says
    /// so) for a material that has none.
    pub fn material_shear(&self) -> (f64, &'static str) {
        let m = self.material.material();
        if m.shear_modulus.is_finite() && m.shear_modulus > 0.0 {
            (m.shear_modulus, m.shear_source)
        } else {
            (MaterialId::BIRCH_PLYWOOD.shear_modulus(), "Estimate · plywood (this material has no shear modulus)")
        }
    }

    /// Core shear modulus (Pa) before tip-to-tip lamination: the fin override (positive and finite), else [`material_shear`](Self::material_shear).
    pub fn core_shear_modulus(&self) -> f64 {
        let own = self.shear_modulus.filter(|g| g.is_finite() && *g > 0.0);
        own.unwrap_or_else(|| self.material_shear().0)
    }

    /// Effective `(thickness, shear_modulus)` `(m, Pa)` for the flutter estimate, applying CLT sandwich lamination when [`tip_to_tip`](Self::tip_to_tip) is set.
    pub fn flutter_thickness_and_shear(&self, core_thickness: f64) -> (f64, f64) {
        let core_g = self.core_shear_modulus();
        match self.tip_to_tip {
            Some(layup) => layup.effective_thickness_and_shear(core_thickness, core_g),
            None => (core_thickness, core_g),
        }
    }

    /// Effective shear modulus (Pa) the flutter estimate uses for this fin group's nominal thickness.
    pub fn flutter_shear_modulus(&self) -> f64 {
        self.flutter_thickness_and_shear(self.kind.thickness().unwrap_or(0.0)).1
    }

    /// The stock a new part of this kind is made of: plywood fins, cardboard lugs, aluminum rail buttons.
    pub fn default_material(kind: &RadialKind) -> MaterialId {
        match kind {
            RadialKind::LaunchLug { .. } => MaterialId::CARDBOARD,
            RadialKind::RailButton { .. } => MaterialId::ALUMINUM,
            _ => MaterialId::BIRCH_PLYWOOD,
        }
    }

    /// The user's name, or the kind's ("Fin set").
    pub fn display_name(&self) -> String {
        self.name.clone().unwrap_or_else(|| self.kind.name().to_string())
    }

    /// The angle of each copy: the stored per-copy angles if the group is not evenly spaced, else evenly from `angle`.
    pub fn angles(&self) -> Vec<f64> {
        let tau = std::f64::consts::TAU;
        if let Some(list) = self.instance_angles.as_ref().filter(|l| l.len() == usize::from(self.count.max(1))) {
            return list.iter().map(|a| a.rem_euclid(tau)).collect();
        }
        let n = f64::from(self.count.max(1));
        (0..self.count.max(1)).map(|i| (self.angle + tau * f64::from(i) / n).rem_euclid(tau)).collect()
    }

    /// The index copy `i` had when the group was whole (its place in the lettering, `A` is 0).
    pub fn copy_index(&self, i: usize) -> usize {
        if self.letters.len() == usize::from(self.count) {
            self.letters.get(i).map_or(i, |&l| usize::from(l))
        } else {
            i
        }
    }
}

/// Most copies a radial part may have.
pub const MAX_COUNT: u8 = 16;
