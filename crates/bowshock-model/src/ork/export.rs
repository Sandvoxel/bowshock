//! The writer: a [`Rocket`] as an OpenRocket design (see the module docs of [`super`]).

use std::fmt::Write as _;

use super::zip;
use crate::bulkhead::Hole;
use crate::config::{ConfigId, Configuration, EventKind, MotorRef, StageTrigger};
use crate::flights::{FlightDef, FlightMotor, Turbulence};
use crate::geometry::{FinSection, NoseShape, Part, PartKind, RadialKind, RadialPart};
use crate::internal::{DeployEvent, Deployment, InternalKind, InternalPart, MassRole};
use crate::material::{Finish, MaterialId, MaterialKind};
use crate::rocket::Rocket;
use crate::PartId;

/// What the app knows about a motor that the document does not hold: the size of the case (OpenRocket matches a motor by name and size) and, if known, the
/// digest OpenRocket identifies the curve by.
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
    /// Write every component's mass and CG as OpenRocket overrides (the default), so OpenRocket's totals are the document's whatever its own volume formulas give
    /// (nose shells, stepped bulkheads, fillets and tabs differ in detail). Without it only the document's own overrides are written and OpenRocket computes the rest.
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
    let bytes = zip::write(&[("rocket.ork", xml.as_bytes())]);
    OrkExport { bytes, xml, warnings }
}

// ---- XML ------------------------------------------------------------------------------------------------------------------------

#[derive(Default)]
struct Xml {
    out: String,
    depth: usize,
}

fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c if (c as u32) < 0x20 && c != '\n' && c != '\t' => {}
            c => o.push(c),
        }
    }
    o
}

fn n(v: f64) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "0".to_string()
    }
}

impl Xml {
    fn indent(&mut self) {
        for _ in 0..self.depth {
            self.out.push_str("  ");
        }
    }

    fn open(&mut self, tag: &str, attrs: &[(&str, &str)]) {
        self.indent();
        let _ = write!(self.out, "<{tag}");
        for (k, v) in attrs {
            let _ = write!(self.out, " {k}=\"{}\"", escape(v));
        }
        self.out.push_str(">\n");
        self.depth += 1;
    }

    fn close(&mut self, tag: &str) {
        self.depth = self.depth.saturating_sub(1);
        self.indent();
        let _ = writeln!(self.out, "</{tag}>");
    }

    fn leaf(&mut self, tag: &str, text: &str) {
        self.leaf_attrs(tag, &[], text);
    }

    fn leaf_attrs(&mut self, tag: &str, attrs: &[(&str, &str)], text: &str) {
        self.indent();
        let _ = write!(self.out, "<{tag}");
        for (k, v) in attrs {
            let _ = write!(self.out, " {k}=\"{}\"", escape(v));
        }
        let _ = writeln!(self.out, ">{}</{tag}>", escape(text));
    }

    fn num(&mut self, tag: &str, v: f64) {
        self.leaf(tag, &n(v));
    }

    fn empty(&mut self, tag: &str, attrs: &[(&str, &str)]) {
        self.indent();
        let _ = write!(self.out, "<{tag}");
        for (k, v) in attrs {
            let _ = write!(self.out, " {k}=\"{}\"", escape(v));
        }
        self.out.push_str("/>\n");
    }
}

// ---- mapping tables -------------------------------------------------------------------------------------------------------------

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

fn degrees(rad: f64) -> f64 {
    rad.to_degrees()
}

/// ISA temperature at `h` m (troposphere), K.
fn isa_temperature(h: f64) -> f64 {
    288.15 - 0.0065 * h.min(11_000.0)
}

/// ISA pressure at `h` m (troposphere), Pa.
fn isa_pressure(h: f64) -> f64 {
    101_325.0 * (1.0 - 0.0065 * h.min(11_000.0) / 288.15).powf(5.255_88)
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
            self.warn("the stages' separation joints are not all found: the airframe is written as one OpenRocket stage".to_string());
        }
        std::iter::once(0..parts.len()).collect()
    }

    /// The model stage (1 = aft-most) of OpenRocket stage `k` of `count`.
    fn model_stage(k: usize, count: usize) -> usize {
        count - k
    }

    fn stage(&mut self, k: usize, count: usize, range: &std::ops::Range<usize>) {
        let core = self.core;
        self.x.open("stage", &[]);
        self.x.leaf("name", &if count == 1 { "Stage".to_string() } else { format!("Stage {}", k + 1) });
        if k > 0 {
            let model = Self::model_stage(k, count);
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
                self.warn("a separation at an altitude is written as a separation at burnout".to_string());
                ("burnout", delay)
            }
        }
    }

    // ---- shared pieces ----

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
        let density = n(id.density());
        self.x.leaf_attrs(tag, &[("type", t), ("density", &density)], id.name());
    }

    /// The name element and the mass and CG overrides of part `id` of `r` (`mass_override`/`cg_override` are the document's own; `copies` splits a group's mass over
    /// the elements written for it, `shift` moves the CG origin from the part's fore edge).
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
        self.x.leaf_attrs("axialoffset", &[("method", "top")], &n(top));
    }

    // ---- axial parts ----

    fn axial(&mut self, r: &Rocket, p: &Part, core: bool) {
        let name = p.display_name();
        let solid = |radius: f64| p.thickness >= radius - 1e-9;
        let thickness = |w: &mut Self, radius: f64| {
            if solid(radius) {
                w.x.leaf("thickness", "filled");
            } else {
                w.x.num("thickness", p.thickness);
            }
        };
        let own = (p.mass_override, p.cg_override);
        match &p.kind {
            PartKind::NoseCone { shape, length, diameter, tip_radius } => {
                self.x.open("nosecone", &[]);
                self.head(r, p.id, &name, own, 1.0, 0.0);
                self.cd_override(p.cd_override, 1.0);
                self.finish(&name, p.finish);
                self.material("material", MaterialKind::Bulk, p.material, p.kind.default_material());
                self.x.num("length", *length);
                thickness(self, diameter / 2.0);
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
                        "{name}: OpenRocket has no blunted nose tip; the {:.1} mm tip radius is not written (the cone is a sharp one of the same shape)",
                        tip_radius * 1e3
                    ));
                }
                self.shoulder(r, p, "aft", true);
                self.children(r, p, core);
                self.x.close("nosecone");
            }
            PartKind::BodyTube { length, diameter } => {
                self.x.open("bodytube", &[]);
                self.head(r, p.id, &name, own, 1.0, 0.0);
                self.cd_override(p.cd_override, 1.0);
                self.finish(&name, p.finish);
                self.material("material", MaterialKind::Bulk, p.material, p.kind.default_material());
                self.x.num("length", *length);
                thickness(self, diameter / 2.0);
                self.x.num("radius", diameter / 2.0);
                self.children(r, p, core);
                self.x.close("bodytube");
            }
            PartKind::Transition { length, fore_diameter, aft_diameter } => {
                self.x.open("transition", &[]);
                self.head(r, p.id, &name, own, 1.0, 0.0);
                self.cd_override(p.cd_override, 1.0);
                self.finish(&name, p.finish);
                self.material("material", MaterialKind::Bulk, p.material, p.kind.default_material());
                self.x.num("length", *length);
                thickness(self, fore_diameter.min(*aft_diameter) / 2.0);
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
    fn children(&mut self, r: &Rocket, p: &Part, core: bool) {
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

    /// Where launch lug or rail button `x`, which stands on a part that is not a body tube, goes on body tube `tube` if that is the tube nearest to it: the offset
    /// of its fore edge, kept within the tube. The move is reported.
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

    // ---- radial parts ----

    fn radial(&mut self, r: &Rocket, rad: &RadialPart, offset: f64) {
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
                self.x.leaf_attrs("angleoffset", &[("method", "relative")], &n(degrees(rad.angle)));
                self.x.num("rotation", degrees(rad.angle));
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
                self.x.num("cant", degrees(rad.cant));
                if let Some(t) = rad.tab {
                    self.x.num("tabheight", t.height);
                    self.x.num("tablength", t.length);
                    self.x.leaf_attrs("tabposition", &[("relativeto", "front")], &n(t.position));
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
                            self.x.empty("point", &[("x", &n(*z)), ("y", &n(*h))]);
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
                    self.x.leaf_attrs("angleoffset", &[("method", "relative")], &n(degrees(*a)));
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
                    self.x.leaf_attrs("angleoffset", &[("method", "relative")], &n(degrees(*a)));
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
                self.x.leaf_attrs("radiusoffset", &[("method", "surface")], &n(*gap));
                self.x.leaf_attrs("angleoffset", &[("method", "relative")], &n(degrees(rad.angle)));
                self.x.num("rotation", degrees(rad.angle));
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

    // ---- internal parts ----

    fn deployment(&mut self, d: Deployment) {
        let (event, altitude) = match d.event {
            DeployEvent::Apogee => ("apogee", None),
            DeployEvent::Altitude(a) => ("altitude", Some(a)),
            DeployEvent::Ejection => ("ejection", None),
            DeployEvent::TimeFromLaunch => ("launch", None),
            DeployEvent::SpeedBelow(_) | DeployEvent::TiltAbove(_) => {
                self.warn("a deployment by speed or tilt is written as a deployment at apogee".to_string());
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

    fn internal(&mut self, r: &Rocket, i: &InternalPart, core: bool) {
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
                match cluster.map(|c| (c, super::cluster::to_ork(&c))) {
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

    #[allow(clippy::too_many_arguments)]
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
                        self.warn("an ignition at an altitude is written as an automatic ignition: OpenRocket lights a motor at launch, at burnout or ejection of the stage below, or never".to_string());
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

    // ---- stored simulations ----

    fn simulations(&mut self) {
        let core = self.core;
        if core.flights().is_empty() {
            return;
        }
        self.x.open("simulations", &[]);
        for f in core.flights() {
            self.simulation(f);
        }
        self.x.close("simulations");
    }

    fn simulation(&mut self, f: &FlightDef) {
        let c = &f.conditions;
        let config = match &f.motor {
            FlightMotor::Config(id) if self.cfg_ids.iter().any(|x| x.0 == *id) => *id,
            FlightMotor::Motor(m) => {
                self.warn(format!("flight \"{}\" flies {} in the first mount: OpenRocket flies the active configuration", f.name, m.designation));
                self.core.active_config_id()
            }
            _ => self.core.active_config_id(),
        };
        if f.delay.is_some() {
            self.warn(format!("flight \"{}\": a delay set on the flight is not written (the motor's own is)", f.name));
        }
        if !c.wind_levels.is_empty() {
            self.warn(format!("flight \"{}\": the wind profile is written as its mean wind only", f.name));
        }
        if c.air_start.is_some() {
            self.warn(format!(
                "flight \"{}\": a start in the air (altitude and speed) is not written: an OpenRocket simulation always leaves the launch rod. An upper stage's air start is its ignition event and delay in the motor mount, which are written",
                f.name
            ));
        }
        self.x.open("simulation", &[("status", "outdated")]);
        self.x.leaf("name", &f.name);
        self.x.leaf("simulator", "RK4Simulator");
        self.x.leaf("calculator", "BarrowmanCalculator");
        self.x.open("conditions", &[]);
        let id = self.cfg(config);
        self.x.leaf("configid", &id);
        self.x.num("launchrodlength", c.rail_length);
        self.x.num("launchrodangle", degrees(c.launch_angle));
        self.x.num("launchroddirection", 90.0);
        self.x.num("windaverage", c.wind_speed);
        self.x.num(
            "windturbulence",
            match c.turbulence {
                Turbulence::Off => 0.0,
                Turbulence::Low => 0.05,
                Turbulence::Medium => 0.1,
                Turbulence::High => 0.2,
            },
        );
        self.x.num("launchaltitude", c.site_altitude);
        let (lat, lon) = c.location.map_or((45.0, 0.0), |l| (l.latitude, l.longitude));
        self.x.num("launchlatitude", lat);
        self.x.num("launchlongitude", lon);
        self.x.leaf("geodeticmethod", "spherical");
        if (c.temperature - isa_temperature(c.site_altitude)).abs() < 0.05 {
            self.x.empty("atmosphere", &[("model", "isa")]);
        } else {
            self.x.open("atmosphere", &[("model", "extendedisa")]);
            self.x.num("basetemperature", c.temperature);
            self.x.num("basepressure", isa_pressure(c.site_altitude));
            self.x.close("atmosphere");
        }
        self.x.num("timestep", 0.05);
        self.x.close("conditions");
        self.x.close("simulation");
    }
}
