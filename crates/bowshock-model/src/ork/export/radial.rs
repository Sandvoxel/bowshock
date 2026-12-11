//! Radial parts: fin sets, launch lugs, rail buttons and pods.

use super::xml_writer::num_text;
use super::Writer;
use crate::geometry::{FinSection, RadialKind, RadialPart};
use crate::material::{MaterialId, MaterialKind};
use crate::rocket::Rocket;

impl Writer<'_, '_> {
    pub(super) fn radial(&mut self, r: &Rocket, rad: &RadialPart, offset: f64) {
        let name = rad.display_name();
        let count = f64::from(rad.count.max(1));
        let own = (rad.mass_override, rad.cg_override);
        let angles: Vec<f64> = rad.angles();
        if rad.has_overrides() {
            self.warn(format!("{name}: copies that differ from the others (per-copy size or angle overrides) are written as identical copies"));
        }
        match &rad.kind {
            RadialKind::FinSet { .. } | RadialKind::EllipticalFin { .. } | RadialKind::FreeformFin { .. } => {
                let (tag, thickness) = match &rad.kind {
                    RadialKind::FinSet { thickness, .. } => ("trapezoidfinset", *thickness),
                    RadialKind::EllipticalFin { thickness, .. } => ("ellipticalfinset", *thickness),
                    RadialKind::FreeformFin { thickness, .. } => ("freeformfinset", *thickness),
                    _ => unreachable!("matched fins above"),
                };
                self.x.open(tag, &[]);
                self.head(r, rad.id, &name, own, 1.0, 0.0);
                self.cd_override(rad.cd_override, 1.0);
                self.x.leaf("instancecount", &rad.count.max(1).to_string());
                self.x.leaf("fincount", &rad.count.max(1).to_string());
                self.x.leaf_attrs("angleoffset", &[("method", "relative")], &num_text(rad.angle.to_degrees()));
                self.x.num("rotation", rad.angle.to_degrees());
                self.offset(offset);
                if angles.len() > 1 && rad.instance_angles.is_some() {
                    self.warn(format!("{name}: unevenly spaced fins are written evenly spaced"));
                }
                self.finish(&name, rad.finish);
                self.material("material", MaterialKind::Bulk, rad.material, RadialPart::default_material(&rad.kind));
                self.x.num("thickness", thickness);
                let section = match rad.cross_section {
                    FinSection::Square => "square",
                    FinSection::Rounded => "rounded",
                    FinSection::Airfoil => "airfoil",
                    FinSection::DoubleWedge | FinSection::Hexagonal(_) | FinSection::Biconvex => {
                        self.warn(format!(
                            "{name}: OpenRocket has square, rounded and airfoil fin sections; the {} section is written as an airfoil",
                            rad.cross_section.name().to_lowercase()
                        ));
                        "airfoil"
                    }
                };
                self.x.leaf("crosssection", section);
                self.x.num("cant", rad.cant.to_degrees());
                if let Some(t) = rad.tab {
                    self.x.num("tabheight", t.height);
                    self.x.num("tablength", t.length);
                    self.x.leaf_attrs("tabposition", &[("relativeto", "front")], &num_text(t.position));
                }
                self.x.num("filletradius", rad.fillet_radius);
                self.material("filletmaterial", MaterialKind::Bulk, rad.fillet_material, MaterialId::EPOXY);
                match &rad.kind {
                    RadialKind::FinSet { root_chord, tip_chord, span, sweep, .. } => {
                        self.x.num("rootchord", *root_chord);
                        self.x.num("tipchord", *tip_chord);
                        self.x.num("sweeplength", *sweep);
                        self.x.num("height", *span);
                    }
                    RadialKind::EllipticalFin { root_chord, span, .. } => {
                        self.x.num("rootchord", *root_chord);
                        self.x.num("height", *span);
                    }
                    RadialKind::FreeformFin { points, .. } => {
                        self.x.open("finpoints", &[]);
                        for (z, h) in points {
                            self.x.empty("point", &[("x", &num_text(*z)), ("y", &num_text(*h))]);
                        }
                        self.x.close("finpoints");
                    }
                    _ => {}
                }
                self.x.close(tag);
            }
            RadialKind::LaunchLug { length, diameter } => {
                // OpenRocket repeats a lug along the axis only: one element for each copy around the body.
                for a in &angles {
                    self.x.open("launchlug", &[]);
                    self.head(r, rad.id, &name, own, count, 0.0);
                    self.cd_override(rad.cd_override, count);
                    self.x.leaf("instancecount", "1");
                    self.x.leaf_attrs("angleoffset", &[("method", "relative")], &num_text(a.to_degrees()));
                    self.offset(offset);
                    self.finish(&name, rad.finish);
                    self.material("material", MaterialKind::Bulk, rad.material, MaterialId::CARDBOARD);
                    self.x.num("radius", diameter / 2.0);
                    self.x.num("length", *length);
                    self.x.num("thickness", (diameter / 10.0).min(0.001));
                    self.x.close("launchlug");
                }
            }
            RadialKind::RailButton { height, diameter } => {
                for a in &angles {
                    self.x.open("railbutton", &[]);
                    self.head(r, rad.id, &name, own, count, 0.0);
                    self.cd_override(rad.cd_override, count);
                    self.x.leaf("instancecount", "1");
                    self.x.leaf_attrs("angleoffset", &[("method", "relative")], &num_text(a.to_degrees()));
                    // OpenRocket places a button by its centre; the model by its fore edge.
                    self.offset(offset + diameter / 2.0);
                    self.finish(&name, rad.finish);
                    self.material("material", MaterialKind::Bulk, rad.material, MaterialId::ALUMINUM);
                    // The model's button is a stem 0.6 of the head's diameter over 0.7 of the height under the head.
                    self.x.num("outerdiameter", *diameter);
                    self.x.num("innerdiameter", 0.6 * diameter);
                    self.x.num("height", *height);
                    self.x.num("baseheight", 0.0);
                    self.x.num("flangeheight", 0.3 * height);
                    self.x.close("railbutton");
                }
            }
            RadialKind::Pod { gap, body } => {
                let Some(sub) = self.core.pod_rocket(rad.id) else {
                    return;
                };
                self.x.open("podset", &[]);
                self.x.leaf("name", &name);
                self.x.leaf("instancecount", &rad.count.max(1).to_string());
                self.x.leaf_attrs("radiusoffset", &[("method", "surface")], &num_text(*gap));
                self.x.leaf_attrs("angleoffset", &[("method", "relative")], &num_text(rad.angle.to_degrees()));
                self.x.num("rotation", rad.angle.to_degrees());
                self.offset(offset);
                self.x.open("subcomponents", &[]);
                for p in body.parts() {
                    self.axial(&sub, p, false);
                }
                self.x.close("subcomponents");
                self.x.close("podset");
                if body.internals().iter().any(|i| i.kind.is_motor_mount()) {
                    self.warn(format!("{name}: the motors of a pod's mounts are not written"));
                }
            }
        }
    }
}
