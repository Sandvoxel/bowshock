use roxmltree::Node;

use super::super::xml::*;
use super::super::{Builder, IgnitionSpec, MotorSpec, MountRec, Parent, RecoveryRec};
use crate::bulkhead::{Bulkhead, Cup, Hole, Stepped};
use crate::config::MotorRef;
use crate::internal::{DeployEvent, Deployment, InternalKind, InternalPart, MassRole};
use crate::material::{MaterialId, MaterialKind};
use crate::PartId;

/// The largest drag coefficient a canopy has on its nominal (cloth) diameter: a flat circular canopy is 0.75-0.80 and 1.0 is a good round one (Knacke, NWC TP 6575,
/// Table 5-1). A parachute that states more has it on its projected area (see `canopy_cd_warnings`).
const MAX_NOMINAL_CD: f64 = 1.3;

/// The hole of an imported ring: the file's inner diameter, automatic when it gives none, solid when it is zero.
fn hole_of(inner: Option<f64>) -> Hole {
    match inner {
        None => Hole::Auto,
        Some(d) if d <= 0.0 => Hole::Solid,
        Some(d) => Hole::Custom(d),
    }
}

impl<'w> Builder<'w> {
    /// Adds the components inside `n`'s `<subcomponents>` placed against `p`.
    pub(in crate::ork) fn children(&mut self, n: Node, p: Parent) {
        let Some(subs) = child(n, "subcomponents") else {
            return;
        };
        let mut after = p.top;
        for c in subs.children().filter(Node::is_element) {
            let end = match c.tag_name().name() {
                "innertube" => self.inner_tube(c, &p, after),
                "tubecoupler" => self.coupler(c, &p, after),
                "bulkhead" => self.disc(c, &p, after, false),
                "centeringring" => self.disc(c, &p, after, true),
                "engineblock" => self.engine_block(c, &p, after),
                "parachute" => self.parachute(c, &p, after),
                "streamer" => self.streamer(c, &p, after),
                "shockcord" => self.shock_cord(c, &p, after),
                "masscomponent" => self.mass_component(c, &p, after),
                "trapezoidfinset" | "ellipticalfinset" | "freeformfinset" => self.fin_set(c, &p, after),
                "launchlug" | "railbutton" => self.lug_or_button(c, &p, after),
                "tubefinset" => self.tube_fins(c, &p, after),
                "podset" | "parallelstage" => self.pod(c, &p, after),
                "nosecone" | "bodytube" | "transition" => {
                    let name = name_of(c).unwrap_or_else(|| c.tag_name().name().to_string());
                    self.warn(format!("{name}: a body component inside another component is not supported"));
                    after
                }
                other => {
                    let name = name_of(c).unwrap_or_else(|| other.to_string());
                    self.warn(format!("{name}: {other} is not supported and was left out"));
                    after
                }
            };
            after = end;
        }
    }

    pub(in crate::ork) fn push_internal(&mut self, n: Node, p: &Parent, top: f64, kind: InternalKind, material: MaterialId) -> PartId {
        let id = self.fresh();
        let mut part = InternalPart::new(id, kind, p.axial, top - p.axial_station);
        part.material = material;
        part.name = name_of(n);
        self.r.internals.push(part);
        id
    }

    pub(in crate::ork) fn inner_tube(&mut self, n: Node, p: &Parent, after: f64) -> f64 {
        let len = num(n, "length").unwrap_or(0.0);
        let top = self.place(n, p, len, after);
        let outer = dim(n, "outerradius").and_then(Dim::value).unwrap_or(0.02);
        let thickness = num(n, "thickness").unwrap_or(0.002).min(outer);
        let mount = child(n, "motormount");
        let overhang = mount.and_then(|m| num(m, "overhang")).unwrap_or(0.0);
        let label = name_of(n).unwrap_or_else(|| "Inner tube".to_string());
        let cluster_name = text(n, "clusterconfiguration").unwrap_or("single");
        let cluster = match super::super::cluster::from_ork(cluster_name, num(n, "clusterscale").unwrap_or(1.0), num(n, "clusterrotation").unwrap_or(0.0)) {
            Ok(cluster) => cluster,
            Err(()) => {
                self.warn(format!("{label}: cluster \"{cluster_name}\" is not a pattern the model has; imported as a single tube (only one motor flies)"));
                None
            }
        };
        let tubes = cluster.map_or(1.0, |c| f64::from(c.count));
        let (material, scale) = self.material(n, "material", MaterialKind::Bulk, MaterialId::CARDBOARD);
        let kind = InternalKind::InnerTube { outer_diameter: 2.0 * outer, thickness, length: len, motor_mount: mount.is_some(), overhang };
        let id = self.push_internal(n, p, top, kind, material);
        self.r.set_cluster(id, cluster);
        if let Some(m) = mount {
            self.record_mount(id, m);
        }
        let inner = Parent { top, len, bore: 2.0 * (outer - thickness), internal: true, ..*p };
        let first = self.r.next_id;
        self.children(n, inner);
        // What stands inside a clustered tube (an engine block) is multiplied with it: every tube has one.
        if tubes > 1.0 {
            for child in first..self.r.next_id {
                if let Some(m) = self.r.component_mass(child) {
                    self.r.set_mass_override(child, Some(m.mass * tubes));
                }
            }
        }
        self.zero_children(n, first);
        self.settle_mass(id, n, scale, None);
        // An override on the tube is the mass of one tube; the part's is for all of them.
        if let Some(m) = num(n, "overridemass").filter(|_| tubes > 1.0) {
            self.r.set_mass_override(id, Some(m * tubes));
        }
        top + len
    }

    /// A body tube that is its own motor mount. The model keeps motors in inner tubes, so the mount becomes an inner tube of
    /// the body tube's bore and length, wall thickness 0 and no mass (the body tube already carries the wall), with the
    /// mount's overhang and motors.
    pub(in crate::ork) fn body_tube_mount(&mut self, label: &str, p: &Parent, m: Node) {
        let overhang = num(m, "overhang").unwrap_or(0.0);
        let kind = InternalKind::InnerTube { outer_diameter: p.bore, thickness: 0.0, length: p.len, motor_mount: true, overhang };
        let id = self.fresh();
        let mut part = InternalPart::new(id, kind, p.axial, p.top - p.axial_station);
        part.name = Some(format!("{label} motor mount"));
        self.r.internals.push(part);
        self.r.set_mass_override(id, Some(0.0));
        self.record_mount(id, m);
        self.warn(format!("{label}: the body tube is its own motor mount; imported as a massless inner tube of its bore ({:.1} mm)", p.bore * 1e3));
    }

    pub(in crate::ork) fn record_mount(&mut self, part: PartId, m: Node) {
        let mut rec = MountRec { part, stage: self.stage, motors: Vec::new(), ignition: Vec::new() };
        if let Some(event) = text(m, "ignitionevent") {
            rec.ignition.push(IgnitionSpec { config: String::new(), event: event.to_string(), delay: num(m, "ignitiondelay").unwrap_or(0.0) });
        }
        for c in m.children().filter(Node::is_element) {
            let config = c.attribute("configid").unwrap_or("").to_string();
            match c.tag_name().name() {
                "motor" => {
                    let designation = text(c, "designation").unwrap_or("").to_string();
                    if designation.is_empty() {
                        continue;
                    }
                    let delay = match text(c, "delay") {
                        Some("none") | None => f64::INFINITY,
                        Some(d) => d.parse().unwrap_or(f64::INFINITY),
                    };
                    let manufacturer = text(c, "manufacturer").unwrap_or("").to_string();
                    let digest = text(c, "digest").unwrap_or("").to_string();
                    rec.motors.push(MotorSpec { config, motor: MotorRef::new(designation, manufacturer), digest, delay });
                }
                "ignitionconfiguration" => rec.ignition.push(IgnitionSpec {
                    config,
                    event: text(c, "ignitionevent").unwrap_or("automatic").to_string(),
                    delay: num(c, "ignitiondelay").unwrap_or(0.0),
                }),
                _ => {}
            }
        }
        self.mounts.push(rec);
    }

    pub(in crate::ork) fn coupler(&mut self, n: Node, p: &Parent, after: f64) -> f64 {
        let len = num(n, "length").unwrap_or(0.0);
        let top = self.place(n, p, len, after);
        let outer = dim(n, "outerradius").and_then(Dim::explicit).or_else(|| dim(n, "outerradius").and_then(Dim::value));
        let outer_d = outer.map(|r| 2.0 * r);
        let thickness = num(n, "thickness").unwrap_or(0.002);
        let (material, scale) = self.material(n, "material", MaterialKind::Bulk, MaterialId::CARDBOARD);
        let kind = InternalKind::Coupler { outer_diameter: outer_d, thickness, length: len, bay: None };
        let id = self.push_internal(n, p, top, kind, material);
        let inner = Parent { top, len, bore: outer_d.unwrap_or(p.bore) - 2.0 * thickness, internal: true, ..*p };
        let first = self.r.next_id;
        self.children(n, inner);
        self.zero_children(n, first);
        self.settle_mass(id, n, scale, None);
        top + len
    }

    pub(in crate::ork) fn disc(&mut self, n: Node, p: &Parent, after: f64, ring: bool) -> f64 {
        let len = num(n, "length").unwrap_or(0.0);
        let top = self.place(n, p, len, after);
        // `auto` follows the OpenRocket parent: an airframe tube's bore, or (inside an inner tube or coupler) that tube's bore.
        let outer = match dim(n, "outerradius") {
            Some(Dim::Auto(_)) | None if p.internal => Some(p.bore),
            d => d.and_then(Dim::value).map(|r| 2.0 * r),
        };
        let (material, scale) = self.material(n, "material", MaterialKind::Bulk, MaterialId::BIRCH_PLYWOOD);
        // Imported discs are never stepped or cupped: the file's mass is the disc alone.
        let disc = Bulkhead { outer_diameter: outer, ..Bulkhead::new(len).with_stepped(Stepped::Off).with_cup(Cup::Off) };
        let kind = if ring {
            // An automatic inner radius is the outer radius of a sibling inner tube; inside an inner tube there is none, so the
            // ring is a solid disc.
            let inner = match dim(n, "innerradius") {
                Some(Dim::Auto(_)) | None if p.internal => Some(0.0),
                d => d.and_then(Dim::value).map(|r| 2.0 * r),
            };
            disc.with_hole(hole_of(inner))
        } else {
            disc.with_hole(Hole::Solid)
        };
        let kind = InternalKind::Bulkhead(kind);
        let id = self.push_internal(n, p, top, kind, material);
        self.settle_mass(id, n, scale, None);
        top + len
    }

    pub(in crate::ork) fn engine_block(&mut self, n: Node, p: &Parent, after: f64) -> f64 {
        let len = num(n, "length").unwrap_or(0.0);
        let top = self.place(n, p, len, after);
        let thickness = num(n, "thickness").unwrap_or(0.002);
        // `auto` follows the OpenRocket parent, as for a ring: inside an inner tube that is the tube's bore (not the airframe's, which the model's
        // `auto` would take for a disc standing on the body tube: a block as wide as the airframe and 15 times the mass).
        let outer = match dim(n, "outerradius") {
            Some(Dim::Auto(_)) | None if p.internal => Some(p.bore),
            d => d.and_then(Dim::value).map(|r| 2.0 * r),
        };
        let inner = (outer.unwrap_or(p.bore) - 2.0 * thickness).max(0.0);
        let (material, scale) = self.material(n, "material", MaterialKind::Bulk, MaterialId::BIRCH_PLYWOOD);
        // An engine block is only a ring of mass in the simulation: import it as a centering ring.
        let kind = InternalKind::Bulkhead(
            Bulkhead { outer_diameter: outer, ..Bulkhead::new(len).with_stepped(Stepped::Off).with_cup(Cup::Off) }.with_hole(hole_of(Some(inner))),
        );
        let id = self.push_internal(n, p, top, kind, material);
        self.settle_mass(id, n, scale, None);
        top + len
    }

    pub(in crate::ork) fn deployment(&mut self, label: &str, n: Node) -> Deployment {
        let delay = num(n, "deploydelay").unwrap_or(0.0).max(0.0);
        let event = match text(n, "deployevent").unwrap_or("apogee") {
            "ejection" => DeployEvent::Ejection,
            "altitude" => DeployEvent::Altitude(num(n, "deployaltitude").unwrap_or(0.0)),
            "launch" => return Deployment { event: DeployEvent::TimeFromLaunch, delay },
            "apogee" => DeployEvent::Apogee,
            "never" => {
                self.warn(format!("{label}: deployment \"never\" is not modelled; it deploys 1e6 s after launch"));
                return Deployment { event: DeployEvent::TimeFromLaunch, delay: 1.0e6 };
            }
            other => {
                self.warn(format!("{label}: deployment event \"{other}\" is not modelled; deploying at apogee instead"));
                DeployEvent::Apogee
            }
        };
        Deployment { event, delay }
    }

    pub(in crate::ork) fn recovery_rec(&mut self, id: PartId, label: &str, n: Node) {
        let per_config =
            children(n, "deploymentconfiguration").map(|c| (c.attribute("configid").unwrap_or("").to_string(), self.deployment(label, c))).collect::<Vec<_>>();
        self.recovery.push(RecoveryRec { part: id, per_config });
    }

    pub(in crate::ork) fn parachute(&mut self, n: Node, p: &Parent, after: f64) -> f64 {
        let label = name_of(n).unwrap_or_else(|| "Parachute".to_string());
        let len = num(n, "packedlength").unwrap_or(0.0);
        let top = self.place(n, p, len, after);
        let diameter = num(n, "diameter").unwrap_or(0.3);
        let stated = dim(n, "cd");
        let cd = stated.and_then(Dim::explicit).unwrap_or(0.8);
        self.canopy_cd_warnings(&label, stated, cd, diameter);
        let lines = num(n, "linecount").map_or(6, |v| v.max(0.0) as u32);
        let line_length = num(n, "linelength").unwrap_or(0.3);
        let (material, _) = self.material(n, "material", MaterialKind::Surface, MaterialId::RIPSTOP_NYLON);
        let (line_material, _) = self.material(n, "linematerial", MaterialKind::Line, MaterialId::BRAIDED_NYLON_2MM);
        let surface = child(n, "material").and_then(|m| m.attribute("density")).and_then(|d| d.parse::<f64>().ok()).unwrap_or(material.density());
        let line_density = child(n, "linematerial").and_then(|m| m.attribute("density")).and_then(|d| d.parse::<f64>().ok()).unwrap_or(line_material.density());
        let deploy = self.deployment(&label, n);
        let kind = InternalKind::Parachute {
            diameter,
            cd,
            line_count: lines,
            line_length,
            line_material,
            packed_length: len,
            packed_diameter: num(n, "packedradius").map(|r| 2.0 * r),
            deploy,
        };
        let id = self.push_internal(n, p, top, kind, material);
        let expected = std::f64::consts::FRAC_PI_4 * diameter * diameter * surface + f64::from(lines) * line_length * line_density;
        self.settle_mass(id, n, 1.0, Some(expected));
        self.recovery_rec(id, &label, n);
        top + len
    }

    /// Two things a canopy's drag coefficient can be that the model cannot take at face value: OpenRocket's `auto` (its default 0.8, a figure of no canopy), and a
    /// coefficient above [`MAX_NOMINAL_CD`], which a flat or round canopy of the nominal (cloth) diameter does not reach: makers quote such a figure on the
    /// projected area of the inflated canopy (Knacke, NWC TP 6575, p. 5-2: a flat circular canopy inflates to 0.67-0.70 of its nominal diameter, so the same drag is
    /// about twice the coefficient on the projected area), while the model takes `Cd π D² / 4` of the diameter the file gives.
    fn canopy_cd_warnings(&mut self, label: &str, stated: Option<Dim>, cd: f64, diameter: f64) {
        match stated {
            Some(Dim::Auto(_)) => self.warn(format!(
                "{label}: the drag coefficient is OpenRocket's \"auto\"; imported as {cd:.2}, a default and not a figure for this canopy. Flown canopies differ from their \
                 stated Cd by about 20 % in drag area (Firth 2025, Knacke 1991), which the Simulate descent range shows"
            )),
            None => self.warn(format!("{label}: the file gives no drag coefficient; imported as {cd:.2}, a default and not a figure for this canopy")),
            Some(Dim::Val(_)) => {}
        }
        if matches!(stated, Some(Dim::Val(_))) && cd > MAX_NOMINAL_CD {
            self.warn(format!(
                "{label}: Cd {cd:.2} on a {:.0} mm diameter is above {MAX_NOMINAL_CD}; makers quote a coefficient this high on the projected area of the inflated canopy, not on its nominal \
                 diameter, so the drag area Cd \u{00D7} \u{03C0} D\u{00B2}/4 imported here may be about twice the canopy's. Check which area the figure belongs to",
                diameter * 1e3
            ));
        }
    }

    pub(in crate::ork) fn streamer(&mut self, n: Node, p: &Parent, after: f64) -> f64 {
        let label = name_of(n).unwrap_or_else(|| "Streamer".to_string());
        let len = num(n, "packedlength").unwrap_or(0.0);
        let top = self.place(n, p, len, after);
        let (length, width) = (num(n, "striplength").unwrap_or(0.5), num(n, "stripwidth").unwrap_or(0.05));
        let cd = dim(n, "cd").and_then(Dim::explicit).unwrap_or(0.8);
        let (material, _) = self.material(n, "material", MaterialKind::Surface, MaterialId::MYLAR);
        let surface = child(n, "material").and_then(|m| m.attribute("density")).and_then(|d| d.parse::<f64>().ok()).unwrap_or(material.density());
        let deploy = self.deployment(&label, n);
        let id = self.push_internal(n, p, top, InternalKind::Streamer { length, width, cd, deploy }, material);
        self.settle_mass(id, n, 1.0, Some(length * width * surface));
        self.recovery_rec(id, &label, n);
        top + len
    }

    pub(in crate::ork) fn shock_cord(&mut self, n: Node, p: &Parent, after: f64) -> f64 {
        let len = num(n, "packedlength").unwrap_or(0.0);
        let top = self.place(n, p, len, after);
        let length = num(n, "cordlength").unwrap_or(0.0);
        let (material, _) = self.material(n, "material", MaterialKind::Line, MaterialId::BRAIDED_NYLON_3MM);
        let density = child(n, "material").and_then(|m| m.attribute("density")).and_then(|d| d.parse::<f64>().ok()).unwrap_or(material.density());
        let id = self.push_internal(n, p, top, InternalKind::ShockCord { length, packed_length: len }, material);
        self.settle_mass(id, n, 1.0, Some(length * density));
        top + len
    }

    pub(in crate::ork) fn mass_component(&mut self, n: Node, p: &Parent, after: f64) -> f64 {
        let len = num(n, "packedlength").unwrap_or(0.0);
        let top = self.place(n, p, len, after);
        // A generic mass the designer named as the flight electronics is one: OpenRocket users often leave the type at "mass
        // component", and the role is what makes its coupler an avionics bay for the recovery plan.
        let avionics = || text(n, "name").is_some_and(|s| ["avionic", "altimeter", "flight computer"].iter().any(|w| s.to_lowercase().contains(w)));
        let role = match text(n, "masscomponenttype") {
            Some("altimeter") | Some("flightcomputer") => MassRole::Altimeter,
            Some("battery") => MassRole::Battery,
            Some("payload") => MassRole::Payload,
            Some("masscomponent") | None if avionics() => MassRole::Altimeter,
            Some("deploymentcharge") | Some("recoveryhardware") | Some("masscomponent") | None => MassRole::Generic,
            Some(_) => MassRole::Generic,
        };
        let kind =
            InternalKind::MassComponent { mass: num(n, "mass").unwrap_or(0.0).max(0.0), length: len, diameter: num(n, "packedradius").map(|r| 2.0 * r), role };
        let id = self.push_internal(n, p, top, kind.clone(), kind.default_material());
        // A mass component's own `mass` is its weight; an override on it replaces that.
        self.settle_mass(id, n, 1.0, None);
        top + len
    }
}
