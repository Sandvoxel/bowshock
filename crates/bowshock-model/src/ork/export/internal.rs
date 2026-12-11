//! Internal parts of the design: inner tubes with their motors, rings, couplers, recovery gear and masses.

use super::Writer;
use crate::bulkhead::Hole;
use crate::config::{Configuration, EventKind, StageTrigger};
use crate::internal::{DeployEvent, Deployment, InternalKind, InternalPart, MassRole};
use crate::material::{MaterialId, MaterialKind};
use crate::rocket::Rocket;
use crate::PartId;

impl Writer<'_, '_> {
    fn deployment(&mut self, d: Deployment) {
        let (event, altitude) = match d.event {
            DeployEvent::Apogee => ("apogee", None),
            DeployEvent::Altitude(a) => ("altitude", Some(a)),
            DeployEvent::Ejection => ("ejection", None),
            DeployEvent::TimeFromLaunch => ("launch", None),
            DeployEvent::SpeedBelow(_) | DeployEvent::TiltAbove(_) => {
                self.warn("a deployment by speed or tilt is written as a deployment at apogee");
                ("apogee", None)
            }
        };
        self.x.leaf("deployevent", event);
        self.x.num("deployaltitude", altitude.unwrap_or(0.0));
        self.x.num("deploydelay", d.delay);
    }

    /// The deployments the configurations give device `id` instead of its own.
    fn deployment_configs(&mut self, id: PartId, core: bool) {
        if !core {
            return;
        }
        for c in self.core.configurations() {
            if let Some(d) = c.deployment(id) {
                let cid = self.cfg(c.id);
                self.x.open("deploymentconfiguration", &[("configid", &cid)]);
                self.deployment(d);
                self.x.close("deploymentconfiguration");
            }
        }
    }

    pub(super) fn internal(&mut self, r: &Rocket, i: &InternalPart, core: bool) {
        let name = i.display_name();
        let own = (i.mass_override, i.cg_override);
        let size = r.resolved(i.id);
        let outer = size.map_or(0.0, |s| s.outer_diameter);
        match &i.kind {
            InternalKind::InnerTube { outer_diameter, thickness, length, motor_mount, overhang } => {
                let cluster = i.cluster_of();
                self.x.open("innertube", &[]);
                self.head(r, i.id, &name, own, f64::from(i.tube_count()), 0.0);
                self.offset(i.offset);
                self.material("material", MaterialKind::Bulk, i.material, MaterialId::CARDBOARD);
                self.x.num("length", *length);
                self.x.num("outerradius", outer_diameter / 2.0);
                self.x.num("thickness", *thickness);
                match cluster.map(|c| (c, crate::ork::cluster::to_ork(&c))) {
                    Some((_, Some((pattern, scale, rotation)))) => {
                        self.x.leaf("clusterconfiguration", pattern);
                        self.x.num("clusterscale", scale);
                        self.x.num("clusterrotation", rotation);
                    }
                    Some((c, None)) => {
                        self.x.leaf("clusterconfiguration", "single");
                        self.warn(format!(
                            "{name}: a {} has no OpenRocket pattern of that name; it is written as a single tube and OpenRocket flies one motor",
                            c.label().to_lowercase()
                        ));
                    }
                    None => self.x.leaf("clusterconfiguration", "single"),
                }
                if *motor_mount {
                    self.motor_mount(i.id, *overhang, core);
                }
                self.x.close("innertube");
            }
            InternalKind::Bulkhead(b) => {
                let inner = size.map_or(0.0, |s| s.inner_diameter);
                let ring = !matches!(b.hole, Hole::Solid);
                let tag = if ring { "centeringring" } else { "bulkhead" };
                self.x.open(tag, &[]);
                self.head(r, i.id, &name, own, 1.0, 0.0);
                self.x.leaf("instancecount", "1");
                self.offset(i.offset);
                self.material("material", MaterialKind::Bulk, i.material, MaterialId::BIRCH_PLYWOOD);
                self.x.num("length", b.disc.thickness);
                self.x.num("outerradius", outer / 2.0);
                if ring {
                    self.x.num("innerradius", inner / 2.0);
                }
                self.x.close(tag);
                if r.bulkhead_cup(i.id).is_some() || r.bulkhead_step(i.id).is_some() {
                    self.warn(format!("{name}: OpenRocket has no cup or step on a bulkhead; the disc is written, its mass stays the document's"));
                }
            }
            InternalKind::Coupler { thickness, length, .. } => {
                self.x.open("tubecoupler", &[]);
                self.head(r, i.id, &name, own, 1.0, 0.0);
                self.offset(i.offset);
                self.material("material", MaterialKind::Bulk, i.material, MaterialId::CARDBOARD);
                self.x.num("length", *length);
                self.x.num("outerradius", outer / 2.0);
                self.x.num("thickness", *thickness);
                self.x.close("tubecoupler");
            }
            InternalKind::Parachute { diameter, cd, line_count, line_length, line_material, packed_length, deploy, .. } => {
                self.x.open("parachute", &[]);
                self.head(r, i.id, &name, own, 1.0, 0.0);
                self.offset(i.offset);
                self.x.num("packedlength", *packed_length);
                self.x.num("packedradius", outer / 2.0);
                self.x.num("cd", *cd);
                self.material("material", MaterialKind::Surface, i.material, MaterialId::RIPSTOP_NYLON);
                self.deployment(*deploy);
                self.deployment_configs(i.id, core);
                self.x.num("diameter", *diameter);
                self.x.leaf("linecount", &line_count.to_string());
                self.x.num("linelength", *line_length);
                self.material("linematerial", MaterialKind::Line, *line_material, MaterialId::BRAIDED_NYLON_2MM);
                self.x.close("parachute");
            }
            InternalKind::Streamer { length, width, cd, deploy } => {
                self.x.open("streamer", &[]);
                self.head(r, i.id, &name, own, 1.0, 0.0);
                self.offset(i.offset);
                self.x.num("packedlength", *width);
                self.x.num("packedradius", outer / 2.0);
                self.x.num("cd", *cd);
                self.material("material", MaterialKind::Surface, i.material, MaterialId::MYLAR);
                self.deployment(*deploy);
                self.deployment_configs(i.id, core);
                self.x.num("striplength", *length);
                self.x.num("stripwidth", *width);
                self.x.close("streamer");
            }
            InternalKind::ShockCord { length, packed_length } => {
                self.x.open("shockcord", &[]);
                self.head(r, i.id, &name, own, 1.0, 0.0);
                self.offset(i.offset);
                self.x.num("packedlength", *packed_length);
                self.x.num("packedradius", outer / 2.0);
                self.x.num("cordlength", *length);
                self.material("material", MaterialKind::Line, i.material, MaterialId::BRAIDED_NYLON_3MM);
                self.x.close("shockcord");
            }
            InternalKind::MassComponent { mass, length, role, .. } => {
                self.mass_component(r, i, &name, own, *mass, *length, outer, *role);
            }
            InternalKind::EjectionCharge { .. } => {
                let mass = r.component_mass(i.id).map_or(0.0, |m| m.mass);
                self.warn(format!("{name}: an ejection charge is written as a plain mass component"));
                self.mass_component(r, i, &name, own, mass, i.kind.extent(), outer, MassRole::Generic);
            }
        }
    }

    fn mass_component(
        &mut self,
        r: &Rocket,
        i: &InternalPart,
        name: &str,
        own: (Option<f64>, Option<f64>),
        mass: f64,
        length: f64,
        outer: f64,
        role: MassRole,
    ) {
        self.x.open("masscomponent", &[]);
        self.head(r, i.id, name, own, 1.0, 0.0);
        self.offset(i.offset);
        self.x.num("packedlength", length);
        self.x.num("packedradius", outer / 2.0);
        self.x.num("mass", mass);
        self.x.leaf(
            "masscomponenttype",
            match role {
                MassRole::Altimeter => "altimeter",
                MassRole::Battery => "battery",
                MassRole::Payload => "payload",
                MassRole::Tracker | MassRole::Ballast | MassRole::Generic => "masscomponent",
            },
        );
        self.x.close("masscomponent");
    }

    /// The `<motormount>` of an inner tube: the motors of every configuration and their ignition.
    fn motor_mount(&mut self, mount: PartId, overhang: f64, core: bool) {
        self.x.open("motormount", &[]);
        self.x.leaf("ignitionevent", "automatic");
        self.x.num("ignitiondelay", 0.0);
        self.x.num("overhang", overhang);
        if core {
            let stage = self.core.stages().into_iter().find(|s| s.mounts.contains(&mount)).map_or(1, |s| s.index);
            let configs: Vec<Configuration> = self.core.configurations().to_vec();
            for c in &configs {
                let Some(slot) = c.slot(mount) else {
                    continue;
                };
                let Some(motor) = slot.motor.as_ref() else {
                    continue;
                };
                let id = self.cfg(c.id);
                let info = self.opts.motor_info.and_then(|f| f(motor));
                if info.as_ref().is_none_or(|i| i.digest.is_none()) {
                    self.warn(format!(
                        "motor {}: OpenRocket finds a motor by a digest of its own thrust curve, which only OpenRocket computes; the file names it by designation and manufacturer, so OpenRocket may report it missing: pick it again in its motor configuration",
                        motor.designation
                    ));
                }
                self.x.open("motor", &[("configid", &id)]);
                self.x.leaf("type", "single");
                self.x.leaf("manufacturer", &motor.manufacturer);
                if let Some(d) = info.as_ref().and_then(|i| i.digest.clone()) {
                    self.x.leaf("digest", &d);
                }
                self.x.leaf("designation", &motor.designation);
                if let Some(i) = &info {
                    self.x.num("diameter", i.diameter);
                    self.x.num("length", i.length);
                }
                if slot.delay.is_finite() {
                    self.x.num("delay", slot.delay);
                } else {
                    self.x.leaf("delay", "none");
                }
                self.x.close("motor");
                let ev = c.event(stage, EventKind::Ignition);
                let (name, delay) = match ev.trigger {
                    StageTrigger::TimeFromLaunch if stage <= 1 && ev.delay == 0.0 => ("automatic", 0.0),
                    StageTrigger::TimeFromLaunch => ("launch", ev.delay),
                    StageTrigger::Burnout => ("burnout", ev.delay),
                    StageTrigger::Separation => ("automatic", ev.delay),
                    StageTrigger::Altitude(_) => {
                        self.warn("an ignition at an altitude is written as an automatic ignition: OpenRocket lights a motor at launch, at burnout or ejection of the stage below, or never");
                        ("automatic", ev.delay)
                    }
                };
                if ev.tilt_lockout.is_some() {
                    self.warn(format!("stage {stage}: the ignition's tilt lockout is not written (OpenRocket has no such condition)"));
                }
                self.x.open("ignitionconfiguration", &[("configid", &id)]);
                self.x.leaf("ignitionevent", name);
                self.x.num("ignitiondelay", delay);
                self.x.close("ignitionconfiguration");
            }
        }
        self.x.close("motormount");
    }
}
