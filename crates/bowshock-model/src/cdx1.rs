//! Export to RASAero II (`.CDX1`, the free aerodynamic analysis and flight simulation program of Rogers Aeroscience).
//!
//! A `.CDX1` is an XML document in inches. The element names, the exact strings of the nose shapes, the fin airfoils and the surface
//! finishes, and the way the stages hang together were read from RASAero II 1.0.2.0 (its own example `AeroPac104KStageOne&Two-2.CDX1`, files
//! it saved, and its Users Manual, 2019); the test `structure_matches_the_programs_own_example` pins the element structure of that example.
//!
//! What maps:
//!
//! | Bowshock | RASAero II |
//! |---|---|
//! | nose cone: shape, length, base diameter, tip radius | `NoseCone` (`Conical`, `Tangent Ogive`, `Von Karman Ogive`, `Power Law` with its exponent, `LV-Haack`, `Parabolic`, `Elliptical`; `BluntRadius`) |
//! | body tube | `BodyTube` (consecutive tubes stay separate components, each with its own fins) |
//! | transition | `Transition` (length and rear diameter; the front is the diameter ahead) |
//! | contracting transition ending the rocket | `BoatTail`, repeated in the tube's `Boattail*` fields as RASAero II saves it |
//! | stages | the top stage is the sustainer, each stage below it a `Booster` (at most two): its leading transition is `ShoulderLength`, its tube(s) merged into one, a boattail at its end `BoattailLength` / `BoattailRearDiameter` |
//! | trapezoidal fin set | `Fin`: count, `Chord`, `TipChord`, `Span`, `SweepDistance`, `Thickness`, `Location` (from the tube's base to the fin's leading edge at the root) |
//! | fin section | square: `Square`; rounded: `Rounded`; airfoil: `Subsonic NACA`; double wedge: `Double Wedge`; hexagonal: `Hexagonal` (`FX1` and `FX3`, the wedge lengths: the fraction of the mean chord); biconvex: `Biconvex` |
//! | finish | the nearest of RASAero II's eight sand roughnesses; the whole rocket has one |
//! | rail buttons, launch lugs | `RailGuideDiameter` / `RailGuideHeight`, `LaunchLugDiameter` / `LaunchLugLength` of the tube they stand on; RASAero II always models two of each and charges the drag of one, so the written size is that of a pair with the rocket's total frontal area (lug diameter `sqrt(Σ n d² / 2)`; rail guide diameter and height both scaled by `sqrt(Σ n d h / (2 d₁ h₁))` of the first guide) |
//!
//! Everything RASAero II cannot hold is returned in [`Export::warnings`] (and the rocket still exports): pods and tube fins, elliptical and
//! freeform fins (a trapezoid of the same area, span and root chord, with the centroid kept), a cluster of motors (RASAero II flies one motor and
//! one nozzle exit per stage), more than three stages, boosters
//! without fins (RASAero II requires some: a vanishingly small set is written), a second fin set on a booster, transitions inside a
//! booster, a boattail between stages, drag overrides, a finish it has no exact roughness for, and launch guides other than RASAero's pair
//! (written as an equal-area pair, see the table). RASAero II reads every airframe length and diameter as written; no part of the file is
//! derived from motors or masses, only the nozzle exit diameters of [`Options`]. The simulation list is empty and the launch site is RASAero
//! II's default unless [`Options::simulation`] and [`Options::launch_site`] are given (a flight to run in RASAero II as it is).

use crate::geometry::{FinSection, NoseShape, PartKind, RadialKind, RadialPart};
use crate::material::Finish;
use crate::rocket::Rocket;
use crate::PartId;

/// Metres per inch.
const M: f64 = 0.0254;
/// Inches per metre.
const IN: f64 = 1.0 / M;
/// Metres per foot, kilograms per pound, metres per second per mile per hour.
const FT: f64 = 0.3048;
const LB: f64 = 0.453_592_37;
const MPH: f64 = 0.447_04;
/// Stations closer than this (m) are the same station.
const TOL: f64 = 1e-6;
/// Diameters closer than this (m) are equal.
const DIA_TOL: f64 = 1e-4;
/// RASAero II holds a sustainer and two boosters.
const MAX_STAGES: usize = 3;
/// The sand roughness of each surface finish RASAero II offers (inches), from Table 1 of its Users Manual.
const FINISHES: [(&str, f64); 8] = [
    ("Smooth (Zero Roughness)", 0.0),
    ("Polished", 0.00005),
    ("Sheet Metal", 0.00016),
    ("Smooth Paint", 0.00025),
    ("Camouflage Paint", 0.0004),
    ("Rough Camouflage Paint", 0.0012),
    ("Galvanized Metal", 0.006),
    ("Cast Iron (Very Rough)", 0.01),
];

/// What the export needs besides the airframe.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Nozzle exit diameter of each stage's motor (m), the top stage first; missing entries are 0 (RASAero II then flies power-on like
    /// power-off drag plus no exhaust credit). Only the power-on drag and its flights use them.
    pub nozzle_exit: Vec<f64>,
    /// The launch site of the file; `None` writes RASAero II's own default (sea level, 59 F, no wind, a vertical 12 ft rail).
    pub launch_site: Option<LaunchSite>,
    /// One flight for the file's simulation list; `None` leaves the list empty (the user chooses motors in RASAero II).
    pub simulation: Option<Simulation>,
}

/// Where RASAero II launches the rocket (`LaunchSite`, which the file holds in feet, degrees F, degrees and mph). The file's barometric pressure
/// (inches of mercury) is written 0, not given, as RASAero II's own files without one have it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaunchSite {
    /// Elevation above mean sea level, m.
    pub altitude: f64,
    /// Air temperature at the site, K.
    pub temperature: f64,
    /// Length of the launch rail, m.
    pub rod_length: f64,
    /// Launch angle from the vertical, rad.
    pub rod_angle: f64,
    /// Wind speed, m/s.
    pub wind_speed: f64,
}

/// One flight of a single-stage rocket in the file's `SimulationList` (pounds and inches in the file). The nozzle exit diameter it carries is
/// the first of [`Options::nozzle_exit`].
#[derive(Clone, Debug, PartialEq)]
pub struct Simulation {
    /// The motor as RASAero II's motor list names it: the name in its motor file, two spaces, the maker's code in brackets (`M2505  (CTI)`).
    /// RASAero II flies its own thrust curve of that name; a name it does not have leaves the flight without a motor.
    pub motor: String,
    /// Mass on the pad with the loaded motor, kg.
    pub launch_mass: f64,
    /// Centre of gravity on the pad, from the nose tip, m.
    pub cg: f64,
}

/// The file and what could not be carried over.
#[derive(Clone, Debug)]
pub struct Export {
    /// The `.CDX1` document (CRLF line ends, as RASAero II writes it).
    pub xml: String,
    /// One line per thing RASAero II cannot represent or that was approximated; empty when the export is exact.
    pub warnings: Vec<String>,
    /// The surface finish written (`Surface`) and its sand roughness (m), for running the same roughness in another program.
    pub surface: &'static str,
    /// Sand roughness of [`surface`](Self::surface), metres.
    pub roughness: f64,
}

/// One trapezoidal fin set in RASAero II's terms (inches).
#[derive(Clone, Debug, PartialEq)]
struct Fin {
    count: u8,
    chord: f64,
    tip: f64,
    span: f64,
    sweep: f64,
    thickness: f64,
    /// From the base of the tube to the fin's leading edge at the root.
    location: f64,
    section: &'static str,
    fx1: f64,
    fx3: f64,
}

/// Rail guide and launch lug of one component (inches); `(diameter, height or length)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Guides {
    rail: Option<(f64, f64)>,
    lug: Option<(f64, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Comp {
    Nose { length: f64, diameter: f64, shape: &'static str, blunt: f64, power: Option<f64> },
    Tube { length: f64, diameter: f64, location: f64, guides: Guides, boattail: Option<(f64, f64)>, fin: Option<Fin> },
    Transition { length: f64, rear: f64, location: f64 },
    BoatTail { length: f64, front: f64, rear: f64, location: f64, fin: Option<Fin> },
    Booster { length: f64, diameter: f64, inside: f64, location: f64, shoulder: f64, guides: Guides, boattail: Option<(f64, f64)>, fin: Fin },
}

/// The RASAero II document of `rocket`, or why there is none (no parts, or no nose cone first: RASAero II starts every rocket with one).
pub fn export(rocket: &Rocket, options: &Options) -> Result<Export, String> {
    let parts = rocket.parts();
    if parts.is_empty() {
        return Err("The rocket has no parts to export".to_string());
    }
    if !matches!(parts[0].kind, PartKind::NoseCone { .. }) {
        return Err("RASAero II starts every rocket with a nose cone; this one has none".to_string());
    }
    let mut warnings: Vec<String> = Vec::new();
    let stations = rocket.stations();
    let stages = rocket.stages();
    let stage_count = stages.len();
    let ranks = stage_count.min(MAX_STAGES);
    if stage_count > MAX_STAGES {
        warnings.push(format!(
            "RASAero II holds a sustainer and two boosters; the {} stage(s) aft of the third are left out, so the airframe is shorter by {:.1} in",
            stage_count - MAX_STAGES,
            (rocket.length() - stages[stage_count - MAX_STAGES - 1..].iter().map(|s| s.fore_station).fold(f64::INFINITY, f64::min)) * IN
        ));
    }
    // The parts of each stage, the top stage (rank 0, RASAero's sustainer) first.
    let mut by_rank: Vec<Vec<usize>> = vec![Vec::new(); stage_count];
    for (i, p) in parts.iter().enumerate() {
        let stage = rocket.stage_of(p.id).unwrap_or(1).clamp(1, stage_count);
        by_rank[stage_count - stage].push(i);
    }

    for p in parts {
        if p.cd_override.is_some() {
            warnings.push(format!("{}: a drag coefficient override has no RASAero II equivalent and is ignored", p.display_name()));
        }
        if p.open_aft {
            warnings.push(format!("{}: an open aft end has no RASAero II equivalent and is exported closed", p.display_name()));
        }
    }
    for r in rocket.radials() {
        if r.kind.is_pod() {
            warnings.push(format!(
                "{}: pods, strap-on boosters and tube fins have no RASAero II equivalent ({} copies left out)",
                r.name.clone().unwrap_or_else(|| "Pod set".to_string()),
                r.count
            ));
        } else if r.cd_override.is_some() {
            warnings.push(format!(
                "{}: a drag coefficient override has no RASAero II equivalent and is ignored",
                r.name.clone().unwrap_or_else(|| r.kind.name().to_string())
            ));
        }
    }
    for mount in rocket.motor_mounts() {
        if let Some(c) = mount.cluster {
            warnings.push(format!(
                "{}: a cluster of {} motors ({}) has no RASAero II equivalent (it flies one motor and one nozzle per stage), so the file's flight is not this rocket's",
                rocket.internal(mount.id).map_or_else(|| "motor mount".to_string(), |p| p.display_name()),
                c.count,
                c.label().to_lowercase()
            ));
        }
    }

    let mut comps: Vec<Comp> = Vec::new();
    let mut cur = 0.0_f64;
    for (rank, idxs) in by_rank.iter().enumerate().take(ranks) {
        let last = rank + 1 == ranks;
        if rank == 0 {
            sustainer(rocket, &stations, idxs, last, &mut cur, &mut comps, &mut warnings);
        } else {
            booster(rocket, &stations, idxs, last, &mut cur, &mut comps, &mut warnings);
        }
    }

    let (finish, roughness) = surface(rocket, &mut warnings);
    let boosters = comps.iter().filter(|c| matches!(c, Comp::Booster { .. })).count();
    let simulation = options.simulation.as_ref().filter(|_| boosters == 0);
    if options.simulation.is_some() && simulation.is_none() {
        warnings.push("the flight is written for single-stage rockets only; this one has boosters, so the simulation list is empty".to_string());
    }
    let name = if rocket.name.is_empty() { "Bowshock rocket" } else { rocket.name.as_str() };
    let mut comments = format!("Exported from Bowshock: {name}.");
    if !warnings.is_empty() {
        comments.push_str("\nNot carried over:");
        for w in &warnings {
            comments.push_str("\n- ");
            comments.push_str(w);
        }
    }
    let nozzle = |rank: usize| options.nozzle_exit.get(rank).copied().unwrap_or(0.0) * IN;
    let mut x = Xml::default();
    x.open("RASAeroDocument");
    x.text("FileVersion", "2");
    x.open("RocketDesign");
    for c in &comps {
        write_comp(&mut x, c);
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
    x.text("Comments", &comments);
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
    Ok(Export { xml: x.finish(), warnings, surface: finish, roughness })
}

/// The sustainer: nose, tubes (each with its own fins), transitions, and a boattail when it is the last stage.
fn sustainer(rocket: &Rocket, stations: &[f64], idxs: &[usize], last: bool, cur: &mut f64, comps: &mut Vec<Comp>, warnings: &mut Vec<String>) {
    let parts = rocket.parts();
    // RASAero II models two rail guides (or lugs) per tube it is told of: the stage's go on the first tube that has any.
    let tube_ids: Vec<PartId> = idxs.iter().filter(|&&i| matches!(parts[i].kind, PartKind::BodyTube { .. })).map(|&i| parts[i].id).collect();
    let mut guides = guides_of(rocket, &tube_ids, warnings);
    let host = tube_ids
        .iter()
        .copied()
        .find(|id| rocket.radials().iter().any(|r| r.parent == *id && matches!(r.kind, RadialKind::RailButton { .. } | RadialKind::LaunchLug { .. })));
    for (n, &i) in idxs.iter().enumerate() {
        let part = &parts[i];
        let at = stations[i];
        match part.kind {
            PartKind::NoseCone { shape, length, diameter, tip_radius } => {
                let (name, power) = nose_shape(shape, warnings);
                comps.push(Comp::Nose { length: length * IN, diameter: diameter * IN, shape: name, blunt: tip_radius * IN, power });
                *cur = diameter;
            }
            PartKind::BodyTube { length, diameter } => {
                step(*cur, diameter, &part.display_name(), warnings);
                tube(
                    rocket,
                    part.id,
                    at,
                    length,
                    diameter,
                    if host == Some(part.id) { std::mem::take(&mut guides) } else { Guides::default() },
                    comps,
                    warnings,
                );
                *cur = diameter;
            }
            PartKind::Transition { length, fore_diameter, aft_diameter } => {
                step(*cur, fore_diameter, &part.display_name(), warnings);
                let ends = n + 1 == idxs.len();
                if ends && aft_diameter < fore_diameter - DIA_TOL {
                    if last {
                        let fin = fins_of(rocket, part.id, at + length, warnings, "boattail").into_iter().next();
                        if let Some(Comp::Tube { boattail, .. }) = comps.last_mut() {
                            *boattail = Some((length * IN, aft_diameter * IN));
                        }
                        comps.push(Comp::BoatTail { length: length * IN, front: fore_diameter * IN, rear: aft_diameter * IN, location: at * IN, fin });
                    } else {
                        warnings.push(format!(
                            "{}: a boattail at the end of an upper stage is nested in the next stage in RASAero II and is left out ({:.2} in long)",
                            part.display_name(),
                            length * IN
                        ));
                        continue;
                    }
                } else {
                    if !fins_of(rocket, part.id, at + length, warnings, "transition").is_empty() {
                        warnings
                            .push(format!("{}: RASAero II puts fins on body tubes and boattails, not on transitions; they are left out", part.display_name()));
                    }
                    comps.push(Comp::Transition { length: length * IN, rear: aft_diameter * IN, location: at * IN });
                }
                *cur = aft_diameter;
            }
        }
    }
}

/// A booster: the stage below the one ahead of it, as a single tube.
fn booster(rocket: &Rocket, stations: &[f64], idxs: &[usize], last: bool, cur: &mut f64, comps: &mut Vec<Comp>, warnings: &mut Vec<String>) {
    let parts = rocket.parts();
    let Some(&first) = idxs.first() else {
        return;
    };
    let inside = *cur;
    let location = stations[first];
    let mut shoulder = 0.0;
    let mut diameter = inside;
    let mut tube_start = location;
    let mut tube_len = 0.0;
    let mut tube_ids: Vec<PartId> = Vec::new();
    let mut boattail: Option<(f64, f64)> = None;
    let mut first_name = String::new();
    for (n, &i) in idxs.iter().enumerate() {
        let part = &parts[i];
        let at = stations[i];
        match part.kind {
            PartKind::NoseCone { .. } => {}
            PartKind::Transition { length, fore_diameter, aft_diameter } => {
                if n == 0 {
                    step(inside, fore_diameter, &part.display_name(), warnings);
                    shoulder = length;
                    diameter = aft_diameter;
                    tube_start = at + length;
                    if !fins_of(rocket, part.id, at + length, warnings, "transition").is_empty() {
                        warnings.push(format!("{}: RASAero II puts fins on tubes, not on a booster's transition; they are left out", part.display_name()));
                    }
                } else if n + 1 == idxs.len() && aft_diameter < fore_diameter - DIA_TOL && last {
                    boattail = Some((length * IN, aft_diameter * IN));
                } else if n + 1 == idxs.len() && aft_diameter < fore_diameter - DIA_TOL {
                    warnings.push(format!(
                        "{}: a boattail at the end of an upper stage is nested in the next stage in RASAero II and is left out",
                        part.display_name()
                    ));
                } else {
                    warnings.push(format!(
                        "{}: a booster is one tube in RASAero II; this transition and everything aft of it in the stage is left out",
                        part.display_name()
                    ));
                    break;
                }
            }
            PartKind::BodyTube { length, diameter: d } => {
                if tube_ids.is_empty() {
                    if n == 0 {
                        diameter = d;
                        step(inside, d, &part.display_name(), warnings);
                    } else {
                        step(diameter, d, &part.display_name(), warnings);
                        diameter = d;
                    }
                    first_name = part.display_name();
                } else if (d - diameter).abs() > DIA_TOL {
                    warnings.push(format!(
                        "{}: a booster is one tube in RASAero II; a tube of another diameter ({:.2} in) aft of {first_name} is left out",
                        part.display_name(),
                        d * IN
                    ));
                    break;
                }
                tube_ids.push(part.id);
                tube_len += length;
            }
        }
    }
    if tube_ids.is_empty() {
        warnings.push("a stage has no body tube, so RASAero II has no booster for it".to_string());
        return;
    }
    let tube_end = tube_start + tube_len;
    let mut all: Vec<Fin> = Vec::new();
    for &id in &tube_ids {
        all.extend(fins_of(rocket, id, tube_end, warnings, "tube"));
    }
    let guides = guides_of(rocket, &tube_ids, warnings);
    let fin = match all.len() {
        0 => {
            warnings.push(format!(
                "{first_name}: RASAero II needs fins on every booster; a vanishingly small set (0.01 in) was written, which changes the aerodynamics by well under 0.1 %"
            ));
            Fin { count: 3, chord: 0.02, tip: 0.01, span: 0.01, sweep: 0.0, thickness: 0.001, location: 0.02, section: "Square", fx1: 0.0, fx3: 0.0 }
        }
        1 => all.remove(0),
        n => {
            warnings.push(format!("{first_name}: RASAero II holds one fin set per booster; {} further fin set(s) are left out", n - 1));
            all.remove(0)
        }
    };
    comps.push(Comp::Booster {
        length: tube_len * IN,
        diameter: diameter * IN,
        inside: inside * IN,
        location: location * IN,
        shoulder: shoulder * IN,
        guides,
        boattail,
        fin,
    });
    *cur = diameter;
}

/// A body tube, split in several RASAero components when it carries several fin sets (each RASAero tube holds one).
#[allow(clippy::too_many_arguments)]
fn tube(rocket: &Rocket, id: PartId, at: f64, length: f64, diameter: f64, guides: Guides, comps: &mut Vec<Comp>, warnings: &mut Vec<String>) {
    let end = at + length;
    let mut sets: Vec<&RadialPart> = rocket.radials().iter().filter(|r| r.parent == id && r.kind.is_fin()).collect();
    sets.sort_by(|a, b| rocket.radial_station(a).unwrap_or(0.0).total_cmp(&rocket.radial_station(b).unwrap_or(0.0)));
    if sets.len() <= 1 {
        let fin = fins_of(rocket, id, end, warnings, "tube").into_iter().next();
        comps.push(Comp::Tube { length: length * IN, diameter: diameter * IN, location: at * IN, guides, boattail: None, fin });
        return;
    }
    // Several sets: cut the tube behind each set's root (or at the next set's leading edge when they overlap).
    let mut start = at;
    for (k, set) in sets.iter().enumerate() {
        let le = rocket.radial_station(set).unwrap_or(at);
        let te = le + set.kind.extent();
        let seg_end = match sets.get(k + 1) {
            Some(next) => {
                let next_le = rocket.radial_station(next).unwrap_or(end);
                if te > next_le + TOL {
                    warnings.push(format!(
                        "{}: two fin sets overlap along the tube; RASAero II holds them as separate tubes, so the first one overhangs the cut",
                        set.name.clone().unwrap_or_else(|| "Fin set".to_string())
                    ));
                }
                te.min(next_le)
            }
            None => end,
        };
        let seg_end = seg_end.max(start).min(end);
        let fin = fin_out(set, le, seg_end, warnings);
        comps.push(Comp::Tube {
            length: (seg_end - start) * IN,
            diameter: diameter * IN,
            location: start * IN,
            guides: if k == 0 { guides } else { Guides::default() },
            boattail: None,
            fin: Some(fin),
        });
        start = seg_end;
    }
}

/// The fin sets standing on `parent`, as RASAero fin sets measured back from `base` (a station, m).
fn fins_of(rocket: &Rocket, parent: PartId, base: f64, warnings: &mut Vec<String>, _what: &str) -> Vec<Fin> {
    rocket
        .radials()
        .iter()
        .filter(|r| r.parent == parent && r.kind.is_fin())
        .map(|r| fin_out(r, rocket.radial_station(r).unwrap_or(base), base, warnings))
        .collect()
}

fn fin_out(r: &RadialPart, le: f64, base: f64, warnings: &mut Vec<String>) -> Fin {
    let name = r.name.clone().unwrap_or_else(|| "Fin set".to_string());
    let (root, tip, span, sweep, thickness) = trapezoid(&r.kind, &name, warnings);
    let mean = (root + tip) / 2.0 * IN;
    let (section, fx1, fx3) = match r.cross_section {
        FinSection::Square => ("Square", 0.0, 0.0),
        FinSection::Rounded => ("Rounded", 0.0, 0.0),
        FinSection::Airfoil => ("Subsonic NACA", 0.0, 0.0),
        FinSection::DoubleWedge => ("Double Wedge", 0.5 * mean, 0.0),
        FinSection::Hexagonal(f) => {
            let f = FinSection::clamp_wedge_fraction(f);
            ("Hexagonal", f * mean, f * mean)
        }
        FinSection::Biconvex => ("Biconvex", 0.0, 0.0),
    };
    let mut location = (base - le) * IN;
    if location < 0.0 {
        warnings.push(format!(
            "{name}: the fins start behind the tube's base; RASAero II measures their position back from the base, so they were moved flush with it"
        ));
        location = 0.0;
    }
    Fin { count: r.count, chord: root * IN, tip: tip * IN, span: span * IN, sweep: sweep * IN, thickness: thickness * IN, location, section, fx1, fx3 }
}

/// The trapezoid `(root chord, tip chord, span, sweep, thickness)` (m) a fin is flown as; elliptical and freeform fins become the trapezoid of the
/// same area, span, root chord and centroid, with a warning.
fn trapezoid(kind: &RadialKind, name: &str, warnings: &mut Vec<String>) -> (f64, f64, f64, f64, f64) {
    match *kind {
        RadialKind::FinSet { root_chord, tip_chord, span, sweep, thickness } => (root_chord, tip_chord, span, sweep, thickness),
        _ => {
            let thickness = kind.thickness().unwrap_or(0.0);
            let root = kind.extent();
            let span = kind.fin_span().unwrap_or(0.0);
            let area = kind.fin_area().unwrap_or(0.0);
            let cz = kind.fin_centroid().map_or(root / 2.0, |c| c.0);
            let tip = if span > 0.0 { (2.0 * area / span - root).clamp(0.0, root) } else { 0.0 };
            let sweep = if span > 0.0 && root + 2.0 * tip > 0.0 {
                ((6.0 * area * cz - span * (root * root + root * tip + tip * tip)) / (span * (root + 2.0 * tip))).max(0.0)
            } else {
                0.0
            };
            warnings.push(format!(
                "{name}: RASAero II has only trapezoidal fins; this {} fin is written as the trapezoid of the same area, span and root chord",
                kind.fin_planform().map_or("shaped", |p| p.name()).to_lowercase()
            ));
            (root, tip, span, sweep, thickness)
        }
    }
}

/// Rail guide and launch lug of the tubes `ids`, as the equal-area pair RASAero II models.
///
/// RASAero II always models two launch lugs and two rail guides and charges drag for the dimensions of one (its lug drag depends on the
/// diameter only, its rail guide drag on the product diameter x height), so what is written is a pair with the rocket's total frontal
/// area: the lug diameter `sqrt(sum count_i d_i^2 / 2)`, and both dimensions of the first rail guide scaled by
/// `sqrt(sum count_i d_i h_i / (2 d_1 h_1))`. For a pair of equal guides the scale is 1.
fn guides_of(rocket: &Rocket, ids: &[PartId], warnings: &mut Vec<String>) -> Guides {
    let mut g = Guides::default();
    let (mut rails, mut lugs) = (0u32, 0u32);
    let (mut rail_area, mut lug_area) = (0.0, 0.0);
    for r in rocket.radials().iter().filter(|r| ids.contains(&r.parent)) {
        let count = f64::from(r.count);
        match r.kind {
            RadialKind::RailButton { height, diameter } => {
                rails += u32::from(r.count);
                rail_area += count * diameter * height * IN * IN;
                g.rail.get_or_insert((diameter * IN, height * IN));
            }
            RadialKind::LaunchLug { length, diameter } => {
                lugs += u32::from(r.count);
                lug_area += count * diameter * diameter * IN * IN;
                g.lug.get_or_insert((diameter * IN, length * IN));
            }
            _ => {}
        }
    }
    if let Some((d, h)) = g.rail.as_mut() {
        let s = if *d * *h > 0.0 { (rail_area / (2.0 * *d * *h)).sqrt() } else { 1.0 };
        *d *= s;
        *h *= s;
    }
    if let Some((d, _)) = g.lug.as_mut() {
        *d = (lug_area / 2.0).sqrt();
    }
    if rails != 0 && rails != 2 {
        warnings.push(format!(
            "this tube has {rails} rail guide(s); RASAero II always models two, so the dimensions written are those of a pair with the same total frontal area"
        ));
    }
    if lugs != 0 && lugs != 2 {
        warnings.push(format!(
            "this tube has {lugs} launch lug(s); RASAero II always models two, so the diameter written is that of a pair with the same total frontal area"
        ));
    }
    if g.rail.is_some() && g.lug.is_some() {
        warnings.push("RASAero II takes one kind of launch guide per tube; the launch lug is left out in favour of the rail guide".to_string());
        g.lug = None;
    }
    g
}

fn step(cur: f64, diameter: f64, name: &str, warnings: &mut Vec<String>) {
    if cur > 0.0 && (cur - diameter).abs() > DIA_TOL {
        warnings.push(format!(
            "{name}: its diameter ({:.3} in) differs from the one ahead ({:.3} in) by a step; RASAero II has no steps, so the file holds the diameters as they are",
            diameter * IN,
            cur * IN
        ));
    }
}

/// RASAero II's name for a nose shape (and its power law exponent).
fn nose_shape(shape: NoseShape, warnings: &mut Vec<String>) -> (&'static str, Option<f64>) {
    match shape {
        NoseShape::Conical => ("Conical", None),
        NoseShape::TangentOgive => ("Tangent Ogive", None),
        NoseShape::VonKarman => ("Von Karman Ogive", None),
        NoseShape::Elliptical => ("Elliptical", None),
        NoseShape::Parabolic => ("Parabolic", None),
        NoseShape::PowerSeries(n) => ("Power Law", Some(n.clamp(0.01, 1.0))),
        NoseShape::Haack(c) => {
            if (c - 1.0 / 3.0).abs() < 1e-6 {
                ("LV-Haack", None)
            } else if c.abs() < 1e-6 {
                ("Von Karman Ogive", None)
            } else {
                let name = if c < 1.0 / 6.0 {
                    "Von Karman Ogive"
                } else if c < 0.5 {
                    "LV-Haack"
                } else {
                    "Tangent Ogive"
                };
                warnings.push(format!(
                    "a Haack nose with C = {c:.3} is written as RASAero II's nearest shape, {name} (it has Von Karman, C = 0, and LV-Haack, C = 1/3)"
                ));
                (name, None)
            }
        }
    }
}

/// RASAero II's surface finish for the rocket: the finish covering most of the airframe, at the nearest roughness it offers.
fn surface(rocket: &Rocket, warnings: &mut Vec<String>) -> (&'static str, f64) {
    // Airframe area under each finish in use (a custom finish is one finish per roughness), roughest first.
    let mut area: Vec<(Finish, f64)> = Vec::new();
    for p in rocket.parts() {
        let (d0, d1) = (p.kind.fore_diameter(), p.kind.aft_diameter());
        let a = (std::f64::consts::PI * (d0 + d1) / 2.0 * p.kind.length()).max(1e-12);
        match area.iter_mut().find(|(f, _)| *f == p.finish) {
            Some((_, total)) => *total += a,
            None => area.push((p.finish, a)),
        }
    }
    area.sort_by(|a, b| b.0.roughness().total_cmp(&a.0.roughness()));
    // The largest area; of equal areas the roughest.
    let finish = area
        .iter()
        .fold(None::<(Finish, f64)>, |best, &(f, a)| if best.is_none_or(|(_, b)| a > b) { Some((f, a)) } else { best })
        .map_or(Finish::ALL[0], |(f, _)| f);
    if area.len() > 1 {
        warnings.push(format!(
            "RASAero II has one surface finish for the whole rocket; {} (most of the airframe) is used, the others ({}) are not",
            finish.label(),
            area.iter().filter(|(f, _)| *f != finish).map(|(f, _)| f.label()).collect::<Vec<_>>().join(", ")
        ));
    }
    let want = finish.roughness() * IN;
    if want <= 0.0 {
        return (FINISHES[0].0, FINISHES[0].1 * M);
    }
    let (name, rough) = FINISHES.iter().skip(1).min_by(|a, b| (a.1 / want).ln().abs().total_cmp(&(b.1 / want).ln().abs())).copied().unwrap_or(FINISHES[0]);
    let ratio = rough / want;
    if !(0.8..=1.25).contains(&ratio) {
        warnings.push(format!(
            "the {} finish ({:.0} um) is written as RASAero II's {name} ({:.1} um), the nearest roughness it offers",
            finish.label(),
            finish.roughness() * 1e6,
            rough * 25_400.0
        ));
    }
    (name, rough * M)
}

fn write_comp(x: &mut Xml, c: &Comp) {
    match c {
        Comp::Nose { length, diameter, shape, blunt, power } => {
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
        Comp::Tube { length, diameter, location, guides, boattail, fin } => {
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
        Comp::Transition { length, rear, location } => {
            x.open("Transition");
            x.text("PartType", "Transition");
            x.text("Length", &num(*length));
            x.text("Diameter", &num(*rear));
            x.text("Location", &num(*location));
            x.text("RearDiameter", &num(*rear));
            x.text("Color", "Black");
            x.close();
        }
        Comp::BoatTail { length, front, rear, location, fin } => {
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
        Comp::Booster { length, diameter, inside, location, shoulder, guides, boattail, fin } => {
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
    x.text("LERadius", "0");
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{PodBody, RadialKind};
    use crate::internal::InternalKind;
    use roxmltree::{Document, Node};

    const M: f64 = 0.0254;

    fn mount() -> InternalKind {
        InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 }
    }

    fn hex_fin(r: &mut Rocket, tube: PartId, tube_len_in: f64) -> PartId {
        let kind = RadialKind::FinSet { root_chord: 7.0 * M, tip_chord: 1.75 * M, span: 2.5 * M, sweep: 3.75 * M, thickness: 0.125 * M };
        let id = r.attach_radial(tube, (tube_len_in - 7.0) * M, 0.0, 3, kind).unwrap();
        assert!(r.set_fin_section(id, FinSection::Hexagonal(0.25)));
        id
    }

    /// One stage after the example in RASAero II's folder: Von Karman nose, a 48 in tube with hexagonal fins flush with its base and a
    /// slight boattail, two rail buttons.
    fn one_stage() -> Rocket {
        let mut r = Rocket { name: "One stage".to_string(), ..Rocket::default() };
        r.insert(0, PartKind::NoseCone { shape: NoseShape::VonKarman, length: 15.0 * M, diameter: 3.08 * M, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 48.0 * M, diameter: 3.08 * M }).unwrap();
        r.insert(2, PartKind::Transition { length: 5.5 * M, fore_diameter: 3.08 * M, aft_diameter: 3.07 * M }).unwrap();
        hex_fin(&mut r, tube, 48.0);
        r.attach_radial(tube, 20.0 * M, 0.0, 2, RadialKind::RailButton { height: 0.3 * M, diameter: 0.5 * M }).unwrap();
        r
    }

    /// The sustainer of the example above on a booster of 4.05 in behind a 1.75 in transition, 62 in long with its own fins.
    fn two_stage() -> Rocket {
        let mut r = Rocket { name: "Two stage".to_string(), ..Rocket::default() };
        r.insert(0, PartKind::NoseCone { shape: NoseShape::VonKarman, length: 15.0 * M, diameter: 3.08 * M, tip_radius: 0.0 }).unwrap();
        let upper = r.insert(1, PartKind::BodyTube { length: 48.0 * M, diameter: 3.08 * M }).unwrap();
        r.insert(2, PartKind::Transition { length: 1.75 * M, fore_diameter: 3.08 * M, aft_diameter: 4.05 * M }).unwrap();
        let lower = r.insert(3, PartKind::BodyTube { length: 62.0 * M, diameter: 4.05 * M }).unwrap();
        hex_fin(&mut r, upper, 48.0);
        let kind = RadialKind::FinSet { root_chord: 11.375 * M, tip_chord: 3.0 * M, span: 3.5 * M, sweep: 9.875 * M, thickness: 0.1875 * M };
        let fin = r.attach_radial(lower, (62.0 - 15.375) * M, 0.0, 3, kind).unwrap();
        r.set_fin_section(fin, FinSection::Hexagonal(0.25));
        r.attach_internal(upper, 30.0 * M, mount()).unwrap();
        r.attach_internal(lower, 20.0 * M, mount()).unwrap();
        assert_eq!(r.stages().len(), 2);
        r
    }

    fn parse(xml: &str) -> Document<'_> {
        Document::parse(xml).expect("the export is well-formed XML")
    }

    fn child<'a, 'b>(n: Node<'a, 'b>, name: &str) -> Node<'a, 'b> {
        n.children().find(|c| c.has_tag_name(name)).unwrap_or_else(|| panic!("no <{name}> in <{}>", n.tag_name().name()))
    }

    fn val(n: Node, name: &str) -> f64 {
        child(n, name).text().unwrap_or("").parse().unwrap_or_else(|_| panic!("<{name}> is not a number"))
    }

    fn text<'a>(n: Node<'a, '_>, name: &str) -> &'a str {
        child(n, name).text().unwrap_or("")
    }

    fn tags(n: Node) -> Vec<String> {
        n.children().filter(Node::is_element).map(|c| c.tag_name().name().to_string()).collect()
    }

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-4, "{a} != {b}");
    }

    #[test]
    fn key_numbers_round_trip_through_a_parser() {
        let e = export(&one_stage(), &Options::default()).unwrap();
        let d = parse(&e.xml);
        let design = child(d.root_element(), "RocketDesign");
        let nose = child(design, "NoseCone");
        near(val(nose, "Length"), 15.0);
        near(val(nose, "Diameter"), 3.08);
        assert_eq!(text(nose, "Shape"), "Von Karman Ogive");
        let tube = child(design, "BodyTube");
        near(val(tube, "Length"), 48.0);
        near(val(tube, "Location"), 15.0);
        near(val(tube, "RailGuideDiameter"), 0.5);
        near(val(tube, "RailGuideHeight"), 0.3);
        near(val(tube, "BoattailLength"), 5.5);
        near(val(tube, "BoattailRearDiameter"), 3.07);
        let fin = child(tube, "Fin");
        near(val(fin, "Count"), 3.0);
        near(val(fin, "Chord"), 7.0);
        near(val(fin, "TipChord"), 1.75);
        near(val(fin, "Span"), 2.5);
        near(val(fin, "SweepDistance"), 3.75);
        near(val(fin, "Thickness"), 0.125);
        near(val(fin, "Location"), 7.0);
        assert_eq!(text(fin, "AirfoilSection"), "Hexagonal");
        near(val(fin, "FX1"), 0.25 * (7.0 + 1.75) / 2.0);
        let bt = child(design, "BoatTail");
        near(val(bt, "Length"), 5.5);
        near(val(bt, "Diameter"), 3.08);
        near(val(bt, "RearDiameter"), 3.07);
        near(val(bt, "Location"), 63.0);
        assert_eq!(text(design, "Surface"), "Rough Camouflage Paint");
        assert_eq!(text(design, "Turbulence"), "True");
        // the only thing not carried over is the default finish's 20 um against RASAero II's 30.5 um
        assert_eq!(e.warnings.len(), 1, "{:?}", e.warnings);
        assert!(e.warnings[0].contains("nearest roughness"));
        assert!(e.xml.contains("\r\n") && text(design, "Comments").contains("One stage"));
    }

    #[test]
    fn nose_shapes_and_finishes_use_the_exact_names() {
        let names = |shape| {
            let mut r = Rocket::default();
            r.insert(0, PartKind::NoseCone { shape, length: 0.2, diameter: 0.05, tip_radius: 0.0 }).unwrap();
            let e = export(&r, &Options::default()).unwrap();
            let d = parse(&e.xml);
            let nose = child(child(d.root_element(), "RocketDesign"), "NoseCone");
            (text(nose, "Shape").to_string(), nose.children().any(|c| c.has_tag_name("PowerLaw")), e.warnings.len())
        };
        assert_eq!(names(NoseShape::Conical).0, "Conical");
        assert_eq!(names(NoseShape::TangentOgive).0, "Tangent Ogive");
        assert_eq!(names(NoseShape::VonKarman).0, "Von Karman Ogive");
        assert_eq!(names(NoseShape::Elliptical).0, "Elliptical");
        assert_eq!(names(NoseShape::Parabolic).0, "Parabolic");
        assert_eq!(names(NoseShape::Haack(1.0 / 3.0)), ("LV-Haack".to_string(), false, 1));
        assert_eq!(names(NoseShape::PowerSeries(0.5)), ("Power Law".to_string(), true, 1));
        // a Haack series RASAero II does not have is the nearest one it does, said so
        let (shape, _, warnings) = names(NoseShape::Haack(1.0));
        assert_eq!((shape.as_str(), warnings), ("Tangent Ogive", 2));
        let finish = |f: Finish| {
            let mut r = Rocket::default();
            let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::Conical, length: 0.2, diameter: 0.05, tip_radius: 0.0 }).unwrap();
            r.set_finish(nose, f);
            let e = export(&r, &Options::default()).unwrap();
            text(child(parse(&e.xml).root_element(), "RocketDesign"), "Surface").to_string()
        };
        assert_eq!(finish(Finish::Polished), "Polished");
        assert_eq!(finish(Finish::Unfinished), "Galvanized Metal");
        assert_eq!(finish(Finish::Rough), "Cast Iron (Very Rough)");
        assert_eq!(finish(Finish::SmoothPaint), "Sheet Metal");
        assert_eq!(finish(Finish::RegularPaint), "Rough Camouflage Paint");
        // A custom roughness goes to the nearest one RASAero II offers (30.5 um is its camouflage paint; zero is its smooth surface).
        assert_eq!(finish(Finish::Custom(30_480)), "Rough Camouflage Paint");
        assert_eq!(finish(Finish::Custom(0)), "Smooth (Zero Roughness)");
    }

    #[test]
    fn two_stages_follow_the_examples_booster() {
        let e = export(&two_stage(), &Options { nozzle_exit: vec![1.23 * M, 1.75 * M], ..Options::default() }).unwrap();
        let d = parse(&e.xml);
        let design = child(d.root_element(), "RocketDesign");
        let booster = child(design, "Booster");
        near(val(booster, "Location"), 63.0);
        near(val(booster, "ShoulderLength"), 1.75);
        near(val(booster, "Length"), 62.0);
        near(val(booster, "Diameter"), 4.05);
        near(val(booster, "InsideDiameter"), 3.08);
        let fin = child(booster, "Fin");
        near(val(fin, "Chord"), 11.375);
        near(val(fin, "Location"), 15.375);
        near(val(fin, "Thickness"), 0.1875);
        assert_eq!(text(design, "UseBooster1"), "True");
        assert_eq!(text(design, "UseBooster2"), "False");
        near(val(design, "SustainerNozzle"), 1.23);
        near(val(design, "Booster1Nozzle"), 1.75);
        // the sustainer's tube is the example's, fins flush at 7 in
        let tube = child(design, "BodyTube");
        near(val(child(tube, "Fin"), "Location"), 7.0);
        assert_eq!(e.warnings.len(), 1, "{:?}", e.warnings);
    }

    /// A launch site and a flight, in the file's units (feet, degrees F, mph; pounds and inches); without them the site is RASAero II's default and the list empty.
    #[test]
    fn a_launch_site_and_a_flight_are_written_when_given() {
        let plain = export(&one_stage(), &Options::default()).unwrap();
        let d = parse(&plain.xml);
        let site = child(d.root_element(), "LaunchSite");
        for (tag, want) in [("Altitude", 0.0), ("Pressure", 0.0), ("RodAngle", 0.0), ("RodLength", 12.0), ("Temperature", 59.0), ("WindSpeed", 0.0)] {
            near(val(site, tag), want);
        }
        assert!(tags(child(d.root_element(), "SimulationList")).is_empty());

        let options = Options {
            nozzle_exit: vec![2.5 * M],
            launch_site: Some(LaunchSite {
                altitude: 1207.0 * 0.3048,
                temperature: (94.2 - 32.0) / 1.8 + 273.15,
                rod_length: 17.0 * 0.3048,
                rod_angle: 4.6f64.to_radians(),
                wind_speed: 6.0 * 0.447_04,
            }),
            simulation: Some(Simulation { motor: "M2505  (CTI)".to_string(), launch_mass: 48.5 * 0.453_592_37, cg: 66.7 * M }),
        };
        let e = export(&one_stage(), &options).unwrap();
        let d = parse(&e.xml);
        let site = child(d.root_element(), "LaunchSite");
        for (tag, want) in [("Altitude", 1207.0), ("Pressure", 0.0), ("RodAngle", 4.6), ("RodLength", 17.0), ("Temperature", 94.2), ("WindSpeed", 6.0)] {
            near(val(site, tag), want);
        }
        let list = child(d.root_element(), "SimulationList");
        assert_eq!(tags(list), ["Simulation"]);
        let sim = child(list, "Simulation");
        assert_eq!(
            tags(sim).join(" "),
            "SustainerEngine SustainerLaunchWt SustainerNozzleDiameter SustainerCG SustainerIgnitionDelay Booster1LaunchWt Booster1SeparationDelay \
             Booster1IgnitionDelay Booster1CG Booster1NozzleDiameter IncludeBooster1 Booster2LaunchWt Booster2Delay Booster2CG Booster2NozzleDiameter \
             IncludeBooster2 FlightTime TimetoApogee MaxAltitude MaxVelocity OptimumWt OptimumMaxAlt"
        );
        assert_eq!(text(sim, "SustainerEngine"), "M2505  (CTI)");
        near(val(sim, "SustainerLaunchWt"), 48.5);
        near(val(sim, "SustainerCG"), 66.7);
        near(val(sim, "SustainerNozzleDiameter"), 2.5);
        assert_eq!((text(sim, "IncludeBooster1"), text(sim, "IncludeBooster2")), ("False", "False"));
        // the airframe is the same with or without the flight
        assert_eq!(plain.warnings, e.warnings);

        // boosters: the flight is left out and said so
        let e = export(&two_stage(), &options).unwrap();
        assert!(e.warnings.iter().any(|w| w.contains("single-stage rockets only")), "{:?}", e.warnings);
        assert!(tags(child(parse(&e.xml).root_element(), "SimulationList")).is_empty());
    }

    /// The element structure of RASAero II's own `AeroPac104KStageOne&Two-2.CDX1` (and of a transition it saved): the children of each element,
    /// in order. Every element of the export has to match it.
    #[test]
    fn structure_matches_the_programs_own_example() {
        let list = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        let expected: Vec<(&str, Vec<String>)> = vec![
            ("RASAeroDocument", list("FileVersion RocketDesign LaunchSite Recovery MachAlt SimulationList")),
            ("NoseCone", list("PartType Length Diameter Shape BluntRadius Location Color")),
            (
                "BodyTube",
                list("PartType Length Diameter LaunchLugDiameter LaunchLugLength RailGuideDiameter RailGuideHeight LaunchShoeArea Location Color BoattailLength BoattailRearDiameter BoattailOffset Overhang Fin"),
            ),
            ("BoatTail", list("PartType Length Diameter RearDiameter Location Color")),
            ("Transition", list("PartType Length Diameter Location RearDiameter Color")),
            (
                "Booster",
                list("PartType Length Diameter InsideDiameter LaunchLugDiameter LaunchLugLength RailGuideDiameter RailGuideHeight LaunchShoeArea Location ShoulderLength Color NozzleExitDiameter BoattailLength BoattailRearDiameter Fin"),
            ),
            ("Fin", list("Count Chord Span SweepDistance TipChord Thickness LERadius Location AirfoilSection FX1 FX3")),
            ("LaunchSite", list("Altitude Pressure RodAngle RodLength Temperature WindSpeed")),
            ("Recovery", list("Altitude1 Altitude2 DeviceType1 DeviceType2 Event1 Event2 Size1 Size2 EventType1 EventType2 CD1 CD2")),
        ];
        let design_tail = list("Surface CP ModifiedBarrowman Turbulence SustainerNozzle Booster1Nozzle Booster2Nozzle UseBooster1 UseBooster2 Comments");
        // a rocket that has a transition of its own too
        let mut three = two_stage();
        three.insert(1, PartKind::Transition { length: 2.0 * M, fore_diameter: 3.08 * M, aft_diameter: 3.08 * M }).unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for rocket in [one_stage(), two_stage(), three] {
            let e = export(&rocket, &Options::default()).unwrap();
            let d = parse(&e.xml);
            for n in d.descendants().filter(Node::is_element) {
                let name = n.tag_name().name();
                if let Some((_, want)) = expected.iter().find(|(e, _)| *e == name) {
                    assert_eq!(&tags(n), want, "children of <{name}>");
                    seen.insert(name.to_string());
                }
            }
            let design = child(d.root_element(), "RocketDesign");
            let t = tags(design);
            assert_eq!(&t[t.len() - design_tail.len()..], &design_tail[..], "the tail of <RocketDesign>");
            assert!(t[..t.len() - design_tail.len()].iter().all(|c| ["NoseCone", "BodyTube", "Transition", "BoatTail", "Booster"].contains(&c.as_str())));
            assert_eq!(d.root_element().tag_name().name(), "RASAeroDocument");
        }
        for (name, _) in &expected {
            assert!(seen.contains(*name), "the test never produced <{name}>");
        }
    }

    #[test]
    fn unsupported_geometry_is_reported() {
        // nothing to export
        assert!(export(&Rocket::default(), &Options::default()).unwrap_err().contains("no parts"));

        let mut r = two_stage();
        let upper = r.parts()[1].id;
        let lower = r.parts()[3].id;
        // a pod set, an elliptical fin on the sustainer, one launch lug, a drag override
        r.attach_radial(upper, 0.1, 0.0, 2, RadialKind::Pod { gap: 0.0, body: PodBody::standard(0.0782, 0.4) }).unwrap();
        r.attach_radial(upper, 0.2, 0.0, 3, RadialKind::EllipticalFin { root_chord: 0.1, span: 0.05, thickness: 0.002 }).unwrap();
        r.attach_radial(upper, 0.5, 0.0, 1, RadialKind::LaunchLug { length: 0.03, diameter: 0.006 }).unwrap();
        r.set_cd_override(upper, Some(0.3));
        // a second fin set on the booster
        r.attach_radial(lower, 0.1, 0.0, 4, RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.05, sweep: 0.03, thickness: 0.002 }).unwrap();
        let e = export(&r, &Options::default()).unwrap();
        let all = e.warnings.join("\n");
        for needle in [
            "pods, strap-on boosters",
            "elliptical fin is written as the trapezoid",
            "1 launch lug(s); RASAero II always models two",
            "drag coefficient override",
            "one fin set per booster",
        ] {
            assert!(all.contains(needle), "no warning about {needle:?} in\n{all}");
        }
        // the warnings travel in the file's comments too
        let d = parse(&e.xml);
        assert!(text(child(d.root_element(), "RocketDesign"), "Comments").contains("Not carried over"));

        // a booster without fins gets the vanishing set RASAero II requires; a stage count beyond a sustainer and two boosters is cut
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::Conical, length: 0.1, diameter: 0.05, tip_radius: 0.0 }).unwrap();
        let mut tubes = Vec::new();
        for i in 0..4 {
            tubes.push(r.insert(1 + i, PartKind::BodyTube { length: 0.4, diameter: 0.05 }).unwrap());
        }
        for t in &tubes {
            r.attach_internal(*t, 0.1, mount()).unwrap();
        }
        assert_eq!(r.stages().len(), 4);
        let e = export(&r, &Options::default()).unwrap();
        let all = e.warnings.join("\n");
        assert!(all.contains("the 1 stage(s) aft of the third are left out"), "{all}");
        assert!(all.contains("needs fins on every booster"), "{all}");
        let d = parse(&e.xml);
        assert_eq!(child(d.root_element(), "RocketDesign").children().filter(|c| c.has_tag_name("Booster")).count(), 2);
    }

    /// The written (lug diameter, rail diameter, rail height) in inches and the warnings, for a tube carrying `radials`.
    fn guides_written(radials: &[(u8, RadialKind)]) -> ((f64, f64, f64), String) {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::Conical, length: 0.1, diameter: 0.05, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.4, diameter: 0.05 }).unwrap();
        r.attach_internal(tube, 0.1, mount()).unwrap();
        for (count, kind) in radials {
            r.attach_radial(tube, 0.2, 0.0, *count, kind.clone()).unwrap();
        }
        let e = export(&r, &Options::default()).unwrap();
        let d = parse(&e.xml);
        let body = d.descendants().find(|n| n.has_tag_name("BodyTube")).expect("a body tube");
        ((val(body, "LaunchLugDiameter"), val(body, "RailGuideDiameter"), val(body, "RailGuideHeight")), e.warnings.join("\n"))
    }

    fn lug(diameter: f64) -> RadialKind {
        RadialKind::LaunchLug { length: 0.03, diameter }
    }

    fn rail(diameter: f64, height: f64) -> RadialKind {
        RadialKind::RailButton { height, diameter }
    }

    #[test]
    fn launch_lugs_are_written_as_an_equal_area_pair() {
        // one 7 mm lug -> a pair of 4.95 mm lugs (same total frontal area); the warning says so
        let ((ld, ..), w) = guides_written(&[(1, lug(0.007))]);
        near(ld, 0.007 / 2f64.sqrt() / M);
        assert!((ld - 0.19487).abs() < 1e-4, "{ld}");
        assert!(w.contains("1 launch lug(s); RASAero II always models two, so the diameter written is that of a pair with the same total frontal area"), "{w}");
        // two lugs: unchanged, no warning
        let ((ld, ..), w) = guides_written(&[(2, lug(0.007))]);
        near(ld, 0.007 / M);
        assert!(!w.contains("launch lug"), "{w}");
        // mixed: 2 x 6 mm + 1 x 8 mm -> sqrt((2*36 + 64) / 2) mm
        let ((ld, ..), w) = guides_written(&[(2, lug(0.006)), (1, lug(0.008))]);
        near(ld, (136.0f64 / 2.0).sqrt() * 1e-3 / M);
        assert!(w.contains("3 launch lug(s)"), "{w}");
    }

    #[test]
    fn rail_guides_are_written_as_an_equal_area_pair() {
        let (d, h) = (0.01, 0.008);
        // a pair: unchanged
        let ((_, rd, rh), w) = guides_written(&[(2, rail(d, h))]);
        near(rd, d / M);
        near(rh, h / M);
        assert!(!w.contains("rail guide"), "{w}");
        // one: both dimensions by sqrt(1/2)
        let ((_, rd, rh), w) = guides_written(&[(1, rail(d, h))]);
        near(rd, d / M * 0.5f64.sqrt());
        near(rh, h / M * 0.5f64.sqrt());
        assert!(
            w.contains("1 rail guide(s); RASAero II always models two, so the dimensions written are those of a pair with the same total frontal area"),
            "{w}"
        );
        // three: sqrt(3/2)
        let ((_, rd, rh), w) = guides_written(&[(3, rail(d, h))]);
        near(rd, d / M * 1.5f64.sqrt());
        near(rh, h / M * 1.5f64.sqrt());
        assert!(w.contains("3 rail guide(s)"), "{w}");
        // mixed: one 10 x 8 mm and one 14 x 6 mm (a pair, but not equal): scale sqrt((80 + 84) / (2 * 80)) on the first
        let ((_, rd, rh), w) = guides_written(&[(1, rail(d, h)), (1, rail(0.014, 0.006))]);
        let s = (164.0f64 / 160.0).sqrt();
        near(rd, d / M * s);
        near(rh, h / M * s);
        assert!(!w.contains("rail guide(s)"), "{w}");
        // the product d*h written equals half the total d*h
        // (the file holds the numbers rounded, hence the relative tolerance)
        let half = 0.5 * (d * h + 0.014 * 0.006);
        assert!((rd * rh * M * M / half - 1.0).abs() < 1e-3, "{}", rd * rh * M * M / half);
    }

    /// RASAero II flies one motor and one nozzle per stage: a clustered mount exports (the airframe is the same) with a warning that names the cluster.
    #[test]
    fn a_motor_cluster_is_warned_about() {
        let mut r = one_stage();
        let tube = r.parts()[1].id;
        let id = r.attach_internal(tube, 0.1, mount()).unwrap();
        let plain = export(&r, &Options::default()).unwrap();
        assert!(!plain.warnings.iter().any(|w| w.contains("cluster")), "{:?}", plain.warnings);
        assert!(r.set_cluster(id, Some(crate::MotorCluster::new(crate::ClusterLayout::Ring, 3))));
        let e = export(&r, &Options::default()).unwrap();
        let said: Vec<&String> = e.warnings.iter().filter(|w| w.contains("cluster")).collect();
        assert_eq!(said.len(), 1, "{:?}", e.warnings);
        assert!(
            said[0].contains("Motor mount") && said[0].contains("3 motors") && said[0].contains("ring of 3") && said[0].contains("RASAero II"),
            "{}",
            said[0]
        );
        // the airframe itself is unchanged by it, and the warning travels in the file's comments
        assert_eq!(e.warnings.len(), plain.warnings.len() + 1);
        assert!(e.xml.contains("ring of 3"));
    }
}
