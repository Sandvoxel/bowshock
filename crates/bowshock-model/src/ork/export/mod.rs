//! The writer: a [`Rocket`] as an OpenRocket 1.9 design (the format of OpenRocket 23.09, which later versions read).

mod axial;
mod internal;
mod radial;
mod simulation;
mod xml_writer;

use crate::config::{ConfigId, EventKind, MotorRef, StageTrigger};
use crate::geometry::Part;
use crate::material::{Finish, MaterialId, MaterialKind};
use crate::rocket::Rocket;
use crate::PartId;
use xml_writer::{num_text, Xml};

/// What the document lacks about a motor: its case size (OpenRocket matches a motor by name and size) and, if known, the digest it identifies the
/// curve by.
#[derive(Clone, Debug, PartialEq)]
pub struct MotorInfo {
    /// Case diameter, m.
    pub diameter: f64,
    /// Case length, m.
    pub length: f64,
    /// OpenRocket's digest of the thrust curve (hex), when the caller has one.
    pub digest: Option<String>,
}

/// Choices of an export.
pub struct ExportOptions<'a> {
    /// Looks a motor reference up for its size. Without it, or for a motor it does not know, the file names the motor by designation and manufacturer only.
    pub motor_info: Option<&'a dyn Fn(&MotorRef) -> Option<MotorInfo>>,
    /// Write every component's mass and CG as OpenRocket overrides (the default), so its totals are the document's whatever its own volume formulas
    /// give. Without it only the document's own overrides are written.
    pub pin_masses: bool,
    /// Write the document's flights as stored simulations (the launch conditions).
    pub simulations: bool,
    /// The `creator` attribute of the file.
    pub creator: String,
}

impl Default for ExportOptions<'_> {
    fn default() -> Self {
        ExportOptions { motor_info: None, pin_masses: true, simulations: true, creator: "Bowshock".to_string() }
    }
}

/// The result of an export.
#[derive(Clone, Debug)]
pub struct OrkExport {
    /// The `.ork` file: a ZIP with `rocket.ork`.
    pub bytes: Vec<u8>,
    /// The design XML inside it.
    pub xml: String,
    /// What OpenRocket cannot hold, one line each; the file carries the nearest thing.
    pub warnings: Vec<String>,
}

/// Writes `rocket` as an OpenRocket `.ork` file.
pub fn export(rocket: &Rocket, opts: &ExportOptions) -> OrkExport {
    let mut w = Writer { x: Xml::default(), opts, core: rocket, warnings: Vec::new(), cfg_ids: Vec::new() };
    w.document();
    let Writer { x, warnings, .. } = w;
    let xml = x.out;
    let bytes = {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).compression_level(Some(9));
        // Writing to memory cannot fail.
        let _ = zip.start_file("rocket.ork", opts).and_then(|()| zip.write_all(xml.as_bytes()).map_err(Into::into));
        zip.finish().map(std::io::Cursor::into_inner).unwrap_or_default()
    };
    OrkExport { bytes, xml, warnings }
}

/// OpenRocket's finishes and their roughness (m): the only surfaces its drag model has (mirror is 0; 1 nm here keeps the log scale finite).
const FINISHES: [(&str, f64); 9] = [
    ("rough", 500e-6),
    ("roughunfinished", 250e-6),
    ("unfinished", 150e-6),
    ("normal", 60e-6),
    ("smooth", 20e-6),
    ("optimum", 5e-6),
    ("polished", 2e-6),
    ("finishpolished", 0.5e-6),
    ("mirror", 1e-9),
];

/// A deterministic UUID for configuration `id` (OpenRocket names a configuration by one).
fn config_uuid(id: ConfigId) -> String {
    format!("{:08x}-b0b5-4000-8000-{:012x}", (id >> 32) as u32, id & 0xffff_ffff_ffff)
}

struct Writer<'a, 'o> {
    x: Xml,
    opts: &'a ExportOptions<'o>,
    core: &'a Rocket,
    warnings: Vec<String>,
    /// The configurations' ids as OpenRocket names them, in the rocket's order.
    cfg_ids: Vec<(ConfigId, String)>,
}

impl Writer<'_, '_> {
    fn warn(&mut self, message: impl Into<String>) {
        let message = message.into();
        if !self.warnings.contains(&message) {
            self.warnings.push(message);
        }
    }

    fn cfg(&self, id: ConfigId) -> String {
        self.cfg_ids.iter().find(|c| c.0 == id).map(|c| c.1.clone()).unwrap_or_else(|| config_uuid(id))
    }

    fn document(&mut self) {
        let core = self.core;
        self.x.out.push_str("<?xml version='1.0' encoding='utf-8'?>\n");
        let creator = self.opts.creator.clone();
        self.x.open("openrocket", &[("version", "1.9"), ("creator", &creator)]);
        self.x.open("rocket", &[]);
        self.x.leaf("name", &core.name);
        if !core.designer.is_empty() {
            self.x.leaf("designer", &core.designer);
        }
        self.cfg_ids = core.configurations().iter().map(|c| (c.id, config_uuid(c.id))).collect();
        let stages = self.stage_split();
        for c in core.configurations() {
            let id = self.cfg(c.id);
            let default = if c.id == core.active_config_id() { "true" } else { "false" };
            self.x.open("motorconfiguration", &[("configid", &id), ("default", default)]);
            if !c.name.is_empty() {
                self.x.leaf("name", &c.name);
            }
            for k in 0..stages.len() {
                self.x.empty("stage", &[("number", &k.to_string()), ("active", "true")]);
            }
            self.x.close("motorconfiguration");
        }
        self.x.leaf("referencetype", "maximum");
        self.x.open("subcomponents", &[]);
        for (k, range) in stages.iter().enumerate() {
            self.stage(k, stages.len(), range);
        }
        self.x.close("subcomponents");
        self.x.close("rocket");
        if self.opts.simulations {
            self.simulations();
        }
        self.x.close("openrocket");
    }

    /// The airframe parts of each OpenRocket stage, top first: the model's stages are derived from the motor mounts, so the stack is cut at their joints.
    fn stage_split(&mut self) -> Vec<std::ops::Range<usize>> {
        let parts = self.core.parts();
        let stages = self.core.stages();
        if stages.len() > 1 {
            // Stage 1 is the aft-most; its separation joint is the fore end of its parts.
            let mut cuts: Vec<usize> =
                stages.iter().rev().skip(1).filter_map(|s| s.separation.and_then(|sep| self.core.index_of(sep.joint_between.1))).collect();
            cuts.sort_unstable();
            cuts.dedup();
            if cuts.len() + 1 == stages.len() && cuts.iter().all(|&c| c > 0 && c < parts.len()) {
                let mut out = Vec::new();
                let mut from = 0;
                for c in cuts {
                    out.push(from..c);
                    from = c;
                }
                out.push(from..parts.len());
                return out;
            }
            self.warn("the stages' separation joints are not all found: the airframe is written as one OpenRocket stage");
        }
        std::iter::once(0..parts.len()).collect()
    }

    fn stage(&mut self, k: usize, count: usize, range: &std::ops::Range<usize>) {
        let core = self.core;
        self.x.open("stage", &[]);
        self.x.leaf("name", &if count == 1 { "Stage".to_string() } else { format!("Stage {}", k + 1) });
        if k > 0 {
            let model = count - k; // the model counts stages from the aft-most, 1
            let mut first = true;
            for c in core.configurations() {
                let ev = c.event(model, EventKind::Separation);
                let (name, delay) = self.separation(&ev.trigger, ev.delay);
                if first {
                    self.x.leaf("separationevent", name);
                    self.x.num("separationdelay", delay);
                    first = false;
                }
                let id = self.cfg(c.id);
                self.x.open("separationconfiguration", &[("configid", &id)]);
                self.x.leaf("separationevent", name);
                self.x.num("separationdelay", delay);
                self.x.close("separationconfiguration");
            }
        }
        self.x.open("subcomponents", &[]);
        let parts: Vec<Part> = core.parts()[range.clone()].to_vec();
        for p in &parts {
            self.axial(core, p, true);
        }
        self.x.close("subcomponents");
        self.x.close("stage");
    }

    fn separation(&mut self, trigger: &StageTrigger, delay: f64) -> (&'static str, f64) {
        match trigger {
            StageTrigger::Burnout | StageTrigger::Separation => ("burnout", delay),
            StageTrigger::TimeFromLaunch => ("launch", delay),
            StageTrigger::Altitude(_) => {
                self.warn("a separation at an altitude is written as a separation at burnout");
                ("burnout", delay)
            }
        }
    }

    fn finish(&mut self, name: &str, f: Finish) {
        let r = f.roughness();
        let best = FINISHES.iter().min_by(|a, b| (r.max(1e-9) / a.1).ln().abs().total_cmp(&(r.max(1e-9) / b.1).ln().abs())).copied().unwrap_or(FINISHES[3]);
        if (r / best.1 - 1.0).abs() > 0.05 && (best.0 != "mirror" || r > 1e-8) {
            self.warn(format!(
                "{name}: a surface roughness of {:.0} µm is written as OpenRocket's \"{}\" ({:.0} µm), the nearest of its nine finishes",
                r * 1e6,
                best.0,
                best.1 * 1e6
            ));
        }
        self.x.leaf("finish", best.0);
    }

    fn material(&mut self, tag: &str, kind: MaterialKind, id: MaterialId, fallback: MaterialId) {
        let id = if id.kind() == kind { id } else { fallback };
        let t = match kind {
            MaterialKind::Bulk => "bulk",
            MaterialKind::Surface => "surface",
            MaterialKind::Line => "line",
        };
        let density = num_text(id.density());
        self.x.leaf_attrs(tag, &[("type", t), ("density", &density)], id.name());
    }

    /// The name element and the mass and CG overrides of part `id` of `r` (`own` are the document's); `copies` splits a group's mass over its
    /// elements, `shift` moves the CG origin from the part's fore edge.
    fn head(&mut self, r: &Rocket, id: PartId, name: &str, own: (Option<f64>, Option<f64>), copies: f64, shift: f64) {
        self.x.leaf("name", name);
        let (mass, cg) = if self.opts.pin_masses {
            match (r.component_mass(id), r.part_station(id)) {
                (Some(m), Some(station)) => (Some(m.mass / copies), Some(m.cg - station - shift)),
                _ => (own.0.map(|m| m / copies), own.1),
            }
        } else {
            (own.0.map(|m| m / copies), own.1.map(|c| c - shift))
        };
        if let Some(m) = mass {
            self.x.num("overridemass", m.max(0.0));
            self.x.leaf("overridesubcomponentsmass", "false");
        }
        if let Some(c) = cg {
            self.x.num("overridecg", c);
        }
    }

    fn cd_override(&mut self, cd: Option<f64>, copies: f64) {
        if let Some(cd) = cd {
            self.x.num("overridecd", cd / copies);
            self.x.leaf("overridesubcomponentscd", "false");
        }
    }

    fn offset(&mut self, top: f64) {
        self.x.leaf_attrs("axialoffset", &[("method", "top")], &num_text(top));
    }
}
