//! RockSim engine (`.rse`) parser (XML: lengths mm, masses g, `t` s, `f` N; `delays` a comma list where `P` or >= [`PLUGGED_DELAY`] s means no ejection charge).
//! The per-sample mass column is ignored ([`Motor`] burns propellant in proportion to impulse).

use crate::motor::{common_name, Motor};
use crate::rasp::normalize_manufacturer;
use roxmltree::Node;
use std::fmt;

/// Delays at or above this many seconds mean "plugged" (no ejection charge); some tools write 1000 for it.
pub const PLUGGED_DELAY: f64 = 999.0;

/// Why an `.rse` source could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RseError {
    /// Human-readable description; names the engine code when the fault is in one engine.
    pub message: String,
}

impl fmt::Display for RseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for RseError {}

fn err<T>(message: impl Into<String>) -> Result<T, RseError> {
    Err(RseError { message: message.into() })
}

/// An element is named `name` (XML tag names here are matched case-insensitively, as RockSim files vary).
fn is(n: Node, name: &str) -> bool {
    n.is_element() && n.tag_name().name().eq_ignore_ascii_case(name)
}

/// The value of the attribute `name` (case-insensitive; the first match wins).
fn attr<'a>(n: Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name().eq_ignore_ascii_case(name)).map(|a| a.value())
}

/// An engine being read.
struct Engine {
    motor: Motor,
    init_wt: Option<f64>,
    prop_wt: Option<f64>,
    /// First and last per-sample mass, g (the fallback when a header mass is missing).
    first_mass: Option<f64>,
    last_mass: Option<f64>,
}

/// Parses every `<engine>` of an `.rse` source into a [`Motor`] (SI; [`Motor::id`] is [`Motor::file_id`]); comments go to [`Motor::comments`].
/// Bad samples, sizes or masses, or a source with no `<engine>`, are errors naming the engine `code`.
pub fn parse_rse(src: &str) -> Result<Vec<Motor>, RseError> {
    let doc = roxmltree::Document::parse(src).map_err(|e| RseError { message: format!("malformed XML: {e}") })?;
    let mut motors = Vec::new();
    for engine in doc.descendants().filter(|n| is(*n, "engine")) {
        let mut e = open_engine(engine)?;
        if let Some(c) = engine.descendants().find(|n| is(*n, "comments")) {
            let text: String = c.descendants().filter_map(|n| n.text().filter(|_| n.is_text())).collect();
            e.motor.comments = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect();
        }
        for s in engine.descendants().filter(|n| is(*n, "eng-data")) {
            sample(&mut e, s)?;
        }
        motors.push(finish(e)?);
    }
    if motors.is_empty() {
        return err("no <engine> found");
    }
    Ok(motors)
}

fn open_engine(t: Node) -> Result<Engine, RseError> {
    let code = attr(t, "code").map(str::trim).unwrap_or("");
    if code.is_empty() {
        return err("an <engine> has no code");
    }
    let number = |name: &str| -> Result<Option<f64>, RseError> {
        match attr(t, name).map(str::trim) {
            None | Some("") => Ok(None),
            Some(s) => match s.parse::<f64>() {
                Ok(v) if v.is_finite() && v >= 0.0 => Ok(Some(v)),
                _ => err(format!("engine {code}: invalid {name} `{s}`")),
            },
        }
    };
    let size = |name: &str, what: &str| -> Result<f64, RseError> {
        match number(name)? {
            Some(v) if v > 0.0 => Ok(v / 1000.0),
            _ => err(format!("engine {code}: {what} is missing or not positive")),
        }
    };
    let diameter = size("dia", "diameter")?;
    let length = size("len", "length")?;
    let init_wt = number("initwt")?;
    let prop_wt = number("propwt")?;
    let delays = parse_delays(code, attr(t, "delays").unwrap_or(""))?;
    let motor = Motor {
        id: String::new(),
        thrustcurve: None,
        common_name: common_name(code),
        designation: code.to_string(),
        manufacturer: normalize_manufacturer(attr(t, "mfg").unwrap_or("")),
        diameter,
        length,
        delays,
        propellant_mass: 0.0,
        total_mass: 0.0,
        points: Vec::new(),
        approximated: false,
        comments: Vec::new(),
        offers: Vec::new(),
    };
    Ok(Engine { motor, init_wt, prop_wt, first_mass: None, last_mass: None })
}

/// `7,9,11` seconds; `P` and delays of [`PLUGGED_DELAY`] or more add none (an empty list is a plugged motor).
fn parse_delays(code: &str, field: &str) -> Result<Vec<f64>, RseError> {
    let mut out = Vec::new();
    for s in field.split([',', ';', ' ']).map(str::trim).filter(|s| !s.is_empty()) {
        if s.eq_ignore_ascii_case("p") {
            continue;
        }
        match s.parse::<f64>() {
            Ok(v) if v.is_finite() && v >= 0.0 => {
                if v < PLUGGED_DELAY {
                    out.push(v);
                }
            }
            _ => return err(format!("engine {code}: invalid delay `{s}` in `{field}`")),
        }
    }
    Ok(out)
}

fn sample(e: &mut Engine, t: Node) -> Result<(), RseError> {
    let code = e.motor.designation.clone();
    let read = |name: &str| -> Result<f64, RseError> {
        match attr(t, name).map(str::trim).map(str::parse::<f64>) {
            Some(Ok(v)) if v.is_finite() && v >= 0.0 => Ok(v),
            Some(_) => err(format!("engine {code}: invalid thrust sample (`{name}` must be finite and >= 0)")),
            None => err(format!("engine {code}: thrust sample without `{name}`")),
        }
    };
    let (time, force) = (read("t")?, read("f")?);
    if let Some(&(prev, _)) = e.motor.points.last() {
        if time <= prev {
            return err(format!("engine {code}: time {time} is not later than the previous sample at {prev}"));
        }
    }
    if attr(t, "m").is_some() {
        let mass = read("m")?;
        e.first_mass.get_or_insert(mass);
        e.last_mass = Some(mass);
    }
    e.motor.points.push((time, force));
    Ok(())
}

fn finish(e: Engine) -> Result<Motor, RseError> {
    let Engine { mut motor, init_wt, prop_wt, first_mass, last_mass } = e;
    let code = motor.designation.clone();
    if motor.points.is_empty() {
        return err(format!("engine {code} has no thrust samples"));
    }
    let total_g = init_wt.or(first_mass);
    let prop_g = prop_wt.or_else(|| Some(first_mass? - last_mass?));
    let (Some(total_g), Some(prop_g)) = (total_g, prop_g) else {
        return err(format!("engine {code}: no initWt/propWt (and no sample masses to take them from)"));
    };
    if prop_g > total_g {
        return err(format!("engine {code}: propellant mass {prop_g} g is more than the total mass {total_g} g"));
    }
    motor.total_mass = total_g / 1000.0;
    motor.propellant_mass = prop_g / 1000.0;
    motor.approximated = motor.comments.iter().any(|c| c.to_ascii_uppercase().contains("APPROXIMATED"));
    motor.id = motor.file_id();
    Ok(motor)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<engine-database>
 <engine-list>
  <engine mfg="AeroTech" code="I32N" Type="unknown" dia="38" len="356" initWt="647" propWt="380.5" delays="1000" auto-calc-mass="0">
   <comments>From a post &amp; a photo
second line</comments>
   <data>
    <eng-data t="0" f="0" m="647" cg="178"/>
    <eng-data t="0.5" f="100" m="600" cg="178"/>
    <eng-data t="2" f="40" m="400" cg="178"/>
    <eng-data t="3" f="0" m="266.5" cg="178"/>
   </data>
  </engine>
  <!-- a second engine -->
  <engine mfg="AT" code="H100W" dia="29" len="124.5" initWt="200" propWt="100" delays="P,7,10,1000">
   <data><eng-data t="0.1" f="10" m="200"/><eng-data t="1" f="5" m="100"/></data>
  </engine>
 </engine-list>
</engine-database>"#;

    #[test]
    fn converts_units_delays_and_comments() {
        let motors = parse_rse(SAMPLE).unwrap();
        assert_eq!(motors.len(), 2);
        let i = &motors[0];
        assert_eq!((i.designation.as_str(), i.manufacturer.as_str()), ("I32N", "AeroTech"));
        assert!((i.diameter - 0.038).abs() < 1e-12 && (i.length - 0.356).abs() < 1e-12);
        assert!((i.total_mass - 0.647).abs() < 1e-12 && (i.propellant_mass - 0.3805).abs() < 1e-12);
        assert!(i.delays.is_empty(), "a delay of 1000 s is a plugged motor");
        assert_eq!(i.points, vec![(0.0, 0.0), (0.5, 100.0), (2.0, 40.0), (3.0, 0.0)]);
        assert_eq!(i.comments, vec!["From a post & a photo", "second line"]);
        assert!(i.id.starts_with("eng:"));
        // 0.5*0.5*100 + 0.5*(100+40)*1.5 + 0.5*40*1
        assert!((i.total_impulse() - (25.0 + 105.0 + 20.0)).abs() < 1e-9);
        let h = &motors[1];
        assert_eq!(h.manufacturer, "AeroTech");
        assert_eq!(h.delays, vec![7.0, 10.0]);
        assert!((h.length - 0.1245).abs() < 1e-12);
        assert_eq!(h.common_name, "H100W");
    }

    #[test]
    fn plugged_spellings() {
        for delays in ["P", "p", "1000", "", "P,1000"] {
            let src = format!("<engine mfg=\"X\" code=\"A1\" dia=\"18\" len=\"70\" initWt=\"10\" propWt=\"5\" delays=\"{delays}\"><data><eng-data t=\"1\" f=\"1\"/></data></engine>");
            assert!(parse_rse(&src).unwrap()[0].delays.is_empty(), "{delays:?}");
        }
    }

    fn one(attrs: &str, data: &str) -> Result<Vec<Motor>, RseError> {
        // `attrs` are `name="value"` pairs that replace the defaults of the same name.
        let mut all = vec![("code", "Z9"), ("mfg", "X"), ("dia", "29"), ("len", "100"), ("initWt", "50"), ("propWt", "20")];
        let over: Vec<(&str, &str)> = attrs.split_whitespace().map(|a| a.split_once('=').unwrap()).map(|(k, v)| (k, v.trim_matches('"'))).collect();
        all.retain(|(k, _)| !over.iter().any(|(o, _)| o.eq_ignore_ascii_case(k)));
        all.extend(over);
        let attrs: String = all.iter().map(|(k, v)| format!(" {k}=\"{v}\"")).collect();
        parse_rse(&format!("<engine{attrs}><data>{data}</data></engine>"))
    }

    #[test]
    fn rejections_name_the_engine() {
        let ok = "<eng-data t=\"0.1\" f=\"5\"/><eng-data t=\"0.2\" f=\"0\"/>";
        assert!(one("", ok).is_ok());
        for (attrs, data, why) in [
            ("", "", "no thrust samples"),
            ("", "<eng-data t=\"0.1\" f=\"5\"/><eng-data t=\"0.1\" f=\"4\"/>", "not later"),
            ("", "<eng-data t=\"0.2\" f=\"5\"/><eng-data t=\"0.1\" f=\"4\"/>", "not later"),
            ("", "<eng-data t=\"0.1\" f=\"-5\"/>", "invalid thrust sample"),
            ("", "<eng-data t=\"NaN\" f=\"5\"/>", "invalid thrust sample"),
            ("", "<eng-data t=\"0.1\" f=\"inf\"/>", "invalid thrust sample"),
            ("", "<eng-data t=\"0.1\"/>", "without `f`"),
            ("dia=\"-3\"", ok, "invalid dia"),
            ("len=\"0\"", ok, "length"),
            ("propWt=\"90\"", ok, "more than the total"),
            ("delays=\"x\"", ok, "invalid delay"),
            ("initWt=\"abc\"", ok, "invalid initwt"),
        ] {
            let e = one(attrs, data).unwrap_err().to_string();
            assert!(e.contains("Z9") && e.contains(why), "{attrs} {data}: {e}");
        }
        assert!(parse_rse("<engine-database/>").unwrap_err().to_string().contains("no <engine>"));
        assert!(parse_rse("<engine dia=\"1\"/>").unwrap_err().to_string().contains("no code"));
        assert!(parse_rse("<engine code=").is_err());
    }

    #[test]
    fn missing_header_masses_come_from_the_samples() {
        let m = parse_rse(
            "<engine code=\"A\" dia=\"18\" len=\"70\"><data><eng-data t=\"0\" f=\"0\" m=\"30\"/><eng-data t=\"1\" f=\"4\" m=\"12\"/></data></engine>",
        )
        .unwrap();
        assert!((m[0].total_mass - 0.030).abs() < 1e-12 && (m[0].propellant_mass - 0.018).abs() < 1e-12);
        assert!(parse_rse("<engine code=\"A\" dia=\"18\" len=\"70\"><data><eng-data t=\"1\" f=\"4\"/></data></engine>").is_err());
    }
}
