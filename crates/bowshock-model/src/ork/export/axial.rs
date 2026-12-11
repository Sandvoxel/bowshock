//! Axial parts of the design and the parts standing on them.

use super::Writer;
use crate::geometry::{NoseShape, Part, PartKind, RadialKind, RadialPart};
use crate::internal::InternalPart;
use crate::material::MaterialKind;
use crate::rocket::Rocket;

impl Writer<'_, '_> {
    pub(super) fn axial(&mut self, r: &Rocket, p: &Part, core: bool) {
        match &p.kind {
            PartKind::NoseCone { shape, length, diameter, tip_radius } => {
                self.axial_head("nosecone", r, p, *length, diameter / 2.0);
                let (shape, param) = match *shape {
                    NoseShape::Conical => ("conical", 1.0),
                    NoseShape::TangentOgive => ("ogive", 1.0),
                    NoseShape::VonKarman => ("haack", 0.0),
                    NoseShape::Elliptical => ("ellipsoid", 1.0),
                    NoseShape::Parabolic => ("parabolic", 1.0),
                    NoseShape::PowerSeries(v) => ("power", v),
                    NoseShape::Haack(c) => ("haack", c),
                };
                self.x.leaf("shape", shape);
                self.x.num("shapeparameter", param);
                self.x.num("aftradius", diameter / 2.0);
                if *tip_radius > 0.0 {
                    self.warn(format!(
                        "{}: OpenRocket has no blunted nose tip; the {:.1} mm tip radius is not written (the cone is a sharp one of the same shape)",
                        p.display_name(),
                        tip_radius * 1e3
                    ));
                }
                self.shoulder(r, p, "aft", true);
                self.children(r, p, core);
                self.x.close("nosecone");
            }
            PartKind::BodyTube { length, diameter } => {
                self.axial_head("bodytube", r, p, *length, diameter / 2.0);
                self.x.num("radius", diameter / 2.0);
                self.children(r, p, core);
                self.x.close("bodytube");
            }
            PartKind::Transition { length, fore_diameter, aft_diameter } => {
                self.axial_head("transition", r, p, *length, fore_diameter.min(*aft_diameter) / 2.0);
                self.x.leaf("shape", "conical");
                self.x.num("shapeparameter", 1.0);
                self.x.num("foreradius", fore_diameter / 2.0);
                self.x.num("aftradius", aft_diameter / 2.0);
                self.shoulder(r, p, "fore", false);
                self.shoulder(r, p, "aft", true);
                self.children(r, p, core);
                self.x.close("transition");
            }
        }
    }

    /// Opens the element of axial part `p` and writes what its kinds share: name, overrides, finish, material, length and wall (`filled` when the
    /// wall reaches `radius`).
    fn axial_head(&mut self, tag: &str, r: &Rocket, p: &Part, length: f64, radius: f64) {
        let name = p.display_name();
        self.x.open(tag, &[]);
        self.head(r, p.id, &name, (p.mass_override, p.cg_override), 1.0, 0.0);
        self.cd_override(p.cd_override, 1.0);
        self.finish(&name, p.finish);
        self.material("material", MaterialKind::Bulk, p.material, p.kind.default_material());
        self.x.num("length", length);
        if p.thickness >= radius - 1e-9 {
            self.x.leaf("thickness", "filled");
        } else {
            self.x.num("thickness", p.thickness);
        }
    }

    /// The shoulder at the `which` face (`aft`: the aft one), written when the part has one.
    fn shoulder(&mut self, r: &Rocket, p: &Part, which: &str, aft: bool) {
        let Some(s) = r.shoulder(p.id, aft).filter(|s| s.is_some()) else {
            return;
        };
        let diameter = r.shoulder_diameter(p.id, aft).unwrap_or(s.diameter);
        self.x.num(&format!("{which}shoulderradius"), diameter / 2.0);
        self.x.num(&format!("{which}shoulderlength"), s.length);
        self.x.num(&format!("{which}shoulderthickness"), s.thickness);
        self.x.leaf(&format!("{which}shouldercapped"), "false");
    }

    /// The radial and internal parts on axial part `p`, as its subcomponents.
    pub(super) fn children(&mut self, r: &Rocket, p: &Part, core: bool) {
        // (radial part, offset of its fore edge from this part's fore face)
        let mut radials: Vec<(&RadialPart, f64)> = Vec::new();
        for x in r.radials() {
            if x.parent == p.id {
                // OpenRocket stands launch lugs and rail buttons on body tubes only.
                if matches!(x.kind, RadialKind::LaunchLug { .. } | RadialKind::RailButton { .. }) && !matches!(p.kind, PartKind::BodyTube { .. }) {
                    continue;
                }
                radials.push((x, x.offset));
            } else if matches!(x.kind, RadialKind::LaunchLug { .. } | RadialKind::RailButton { .. }) && matches!(p.kind, PartKind::BodyTube { .. }) {
                if let Some(offset) = self.adopted(r, x, p) {
                    radials.push((x, offset));
                }
            }
        }
        let internals: Vec<&InternalPart> = r.internals_of(p.id).collect();
        if radials.is_empty() && internals.is_empty() {
            return;
        }
        self.x.open("subcomponents", &[]);
        for (rad, offset) in radials {
            self.radial(r, rad, offset);
        }
        for i in internals {
            self.internal(r, i, core);
        }
        self.x.close("subcomponents");
    }

    /// The offset of launch lug or rail button `x` (standing on a part that is not a body tube) from the fore face of `tube`, if that is the nearest
    /// body tube; reports the move.
    fn adopted(&mut self, r: &Rocket, x: &RadialPart, tube: &Part) -> Option<f64> {
        let parent = r.part(x.parent)?;
        if matches!(parent.kind, PartKind::BodyTube { .. }) {
            return None;
        }
        let at = r.radial_station(x)?;
        let stations = r.stations();
        // The distance from the button to each body tube's span; the nearest wins.
        let distance = |i: usize| {
            let (fore, aft) = (stations[i], stations[i + 1]);
            if at < fore {
                fore - at
            } else if at > aft {
                at - aft
            } else {
                0.0
            }
        };
        let best =
            r.parts().iter().enumerate().filter(|(_, p)| matches!(p.kind, PartKind::BodyTube { .. })).min_by(|a, b| distance(a.0).total_cmp(&distance(b.0)))?;
        if best.1.id != tube.id {
            return None;
        }
        let extent = x.kind.extent();
        let offset = (at - stations[best.0]).clamp(0.0, (tube.kind.length() - extent).max(0.0));
        self.warn(format!(
            "{}: OpenRocket stands lug and rail buttons on body tubes only; it is on {} instead ({:.1} mm from where it was)",
            x.display_name(),
            tube.display_name(),
            ((stations[best.0] + offset) - at).abs() * 1e3
        ));
        Some(offset)
    }
}
