//! The `.CDX1` XML text of a list of components.

use super::airframe::{Component, Fin, Guides};
use super::{Options, Simulation, FT, IN, LB, MPH};

/// The document: components, surface finish, launch site, recovery defaults and (single-stage only) the simulation.
pub(super) fn document(components: &[Component], finish: &str, comments: &str, options: &Options, simulation: Option<&Simulation>, boosters: usize) -> String {
    let nozzle = |rank: usize| options.nozzle_exit.get(rank).copied().unwrap_or(0.0) * IN;
    let mut x = Xml::default();
    x.open("RASAeroDocument");
    x.text("FileVersion", "2");
    x.open("RocketDesign");
    for c in components {
        write_component(&mut x, c);
    }
    x.text("Surface", finish);
    x.text("CP", "0");
    x.text("ModifiedBarrowman", "False");
    x.text("Turbulence", "True");
    x.text("SustainerNozzle", &num(nozzle(0)));
    x.text("Booster1Nozzle", &num(nozzle(1)));
    x.text("Booster2Nozzle", &num(nozzle(2)));
    x.text("UseBooster1", if boosters >= 1 { "True" } else { "False" });
    x.text("UseBooster2", if boosters >= 2 { "True" } else { "False" });
    x.text("Comments", comments);
    x.close();
    x.open("LaunchSite");
    let site = options.launch_site.map_or([0.0, 0.0, 12.0, 59.0, 0.0], |s| {
        [s.altitude / FT, s.rod_angle.to_degrees(), s.rod_length / FT, (s.temperature - 273.15) * 1.8 + 32.0, s.wind_speed / MPH]
    });
    // `Pressure` (inches of mercury) 0: not given
    for (tag, v) in [("Altitude", site[0]), ("Pressure", 0.0), ("RodAngle", site[1]), ("RodLength", site[2]), ("Temperature", site[3]), ("WindSpeed", site[4])]
    {
        x.text(tag, &num(v));
    }
    x.close();
    x.open("Recovery");
    for (tag, v) in [
        ("Altitude1", "1000"),
        ("Altitude2", "1000"),
        ("DeviceType1", "Parachute"),
        ("DeviceType2", "None"),
        ("Event1", "False"),
        ("Event2", "False"),
        ("Size1", "36"),
        ("Size2", "1"),
        ("EventType1", "None"),
        ("EventType2", "None"),
        ("CD1", "1.33"),
        ("CD2", "1.33"),
    ] {
        x.text(tag, v);
    }
    x.close();
    x.empty("MachAlt");
    match simulation {
        Some(s) => {
            x.open("SimulationList");
            x.open("Simulation");
            x.text("SustainerEngine", &s.motor);
            x.text("SustainerLaunchWt", &num(s.launch_mass / LB));
            x.text("SustainerNozzleDiameter", &num(nozzle(0)));
            x.text("SustainerCG", &num(s.cg * IN));
            x.text("SustainerIgnitionDelay", "0");
            // a single-stage rocket's flight as RASAero II saves it: both boosters present, empty and switched off
            for (tag, v) in [
                ("Booster1LaunchWt", "0"),
                ("Booster1SeparationDelay", "0"),
                ("Booster1IgnitionDelay", "0"),
                ("Booster1CG", "0"),
                ("Booster1NozzleDiameter", "0"),
                ("IncludeBooster1", "False"),
                ("Booster2LaunchWt", "0"),
                ("Booster2Delay", "0"),
                ("Booster2CG", "0"),
                ("Booster2NozzleDiameter", "0"),
                ("IncludeBooster2", "False"),
            ] {
                x.text(tag, v);
            }
            // the results RASAero II fills in when it has flown the simulation
            for tag in ["FlightTime", "TimetoApogee", "MaxAltitude", "MaxVelocity", "OptimumWt", "OptimumMaxAlt"] {
                x.text(tag, "0");
            }
            x.close();
            x.close();
        }
        None => x.empty("SimulationList"),
    }
    x.close();
    x.finish()
}

fn write_component(x: &mut Xml, c: &Component) {
    match c {
        Component::Nose { length, diameter, shape, blunt, power } => {
            x.open("NoseCone");
            x.text("PartType", "NoseCone");
            x.text("Length", &num(*length));
            x.text("Diameter", &num(*diameter));
            x.text("Shape", shape);
            x.text("BluntRadius", &num(*blunt));
            if let Some(n) = power {
                x.text("PowerLaw", &num(*n));
            }
            x.text("Location", "0");
            x.text("Color", "Black");
            x.close();
        }
        Component::Tube { length, diameter, location, guides, boattail, fin } => {
            x.open("BodyTube");
            x.text("PartType", "BodyTube");
            x.text("Length", &num(*length));
            x.text("Diameter", &num(*diameter));
            write_guides(x, guides);
            x.text("Location", &num(*location));
            x.text("Color", "Black");
            let (bl, br) = boattail.unwrap_or((0.0, 0.0));
            x.text("BoattailLength", &num(bl));
            x.text("BoattailRearDiameter", &num(br));
            x.text("BoattailOffset", "0");
            x.text("Overhang", "0");
            if let Some(f) = fin {
                write_fin(x, f);
            }
            x.close();
        }
        Component::Transition { length, rear, location } => {
            x.open("Transition");
            x.text("PartType", "Transition");
            x.text("Length", &num(*length));
            x.text("Diameter", &num(*rear));
            x.text("Location", &num(*location));
            x.text("RearDiameter", &num(*rear));
            x.text("Color", "Black");
            x.close();
        }
        Component::BoatTail { length, front, rear, location, fin } => {
            x.open("BoatTail");
            x.text("PartType", "BoatTail");
            x.text("Length", &num(*length));
            x.text("Diameter", &num(*front));
            x.text("RearDiameter", &num(*rear));
            x.text("Location", &num(*location));
            x.text("Color", "Black");
            if let Some(f) = fin {
                write_fin(x, f);
            }
            x.close();
        }
        Component::Booster { length, diameter, inside, location, shoulder, guides, boattail, fin } => {
            x.open("Booster");
            x.text("PartType", "Booster");
            x.text("Length", &num(*length));
            x.text("Diameter", &num(*diameter));
            x.text("InsideDiameter", &num(*inside));
            write_guides(x, guides);
            x.text("Location", &num(*location));
            x.text("ShoulderLength", &num(*shoulder));
            x.text("Color", "Black");
            x.text("NozzleExitDiameter", "0");
            let (bl, br) = boattail.unwrap_or((0.0, 0.0));
            x.text("BoattailLength", &num(bl));
            x.text("BoattailRearDiameter", &num(br));
            write_fin(x, fin);
            x.close();
        }
    }
}

fn write_guides(x: &mut Xml, g: &Guides) {
    let (ld, ll) = g.lug.unwrap_or((0.0, 0.0));
    let (rd, rh) = g.rail.unwrap_or((0.0, 0.0));
    x.text("LaunchLugDiameter", &num(ld));
    x.text("LaunchLugLength", &num(ll));
    x.text("RailGuideDiameter", &num(rd));
    x.text("RailGuideHeight", &num(rh));
    x.text("LaunchShoeArea", "0");
}

fn write_fin(x: &mut Xml, f: &Fin) {
    x.open("Fin");
    x.text("Count", &f.count.to_string());
    x.text("Chord", &num(f.chord));
    x.text("Span", &num(f.span));
    x.text("SweepDistance", &num(f.sweep));
    x.text("TipChord", &num(f.tip));
    x.text("Thickness", &num(f.thickness));
    x.text("LERadius", &num(f.le_radius));
    x.text("Location", &num(f.location));
    x.text("AirfoilSection", f.section);
    x.text("FX1", &num(f.fx1));
    x.text("FX3", &num(f.fx3));
    x.close();
}

/// A number the way RASAero II writes one: no trailing zeros, at most five decimals.
fn num(v: f64) -> String {
    let s = format!("{v:.5}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// The few lines of XML the format needs: two-space indents, CRLF line ends.
#[derive(Default)]
struct Xml {
    out: String,
    stack: Vec<&'static str>,
}

impl Xml {
    fn indent(&mut self) {
        for _ in 0..self.stack.len() {
            self.out.push_str("  ");
        }
    }

    fn open(&mut self, tag: &'static str) {
        self.indent();
        self.out.push_str(&format!("<{tag}>\r\n"));
        self.stack.push(tag);
    }

    fn close(&mut self) {
        if let Some(tag) = self.stack.pop() {
            self.indent();
            self.out.push_str(&format!("</{tag}>\r\n"));
        }
    }

    fn text(&mut self, tag: &str, value: &str) {
        self.indent();
        let escaped = value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        self.out.push_str(&format!("<{tag}>{escaped}</{tag}>\r\n"));
    }

    fn empty(&mut self, tag: &str) {
        self.indent();
        self.out.push_str(&format!("<{tag} />\r\n"));
    }

    fn finish(mut self) -> String {
        while !self.stack.is_empty() {
            self.close();
        }
        while self.out.ends_with("\r\n") {
            self.out.truncate(self.out.len() - 2);
        }
        self.out
    }
}
