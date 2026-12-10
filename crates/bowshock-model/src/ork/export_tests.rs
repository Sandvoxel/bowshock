//! Tests of the `.ork` writer: import, export and import again keeps the design.

use std::path::{Path, PathBuf};

use super::{export, import, ExportOptions, OrkImport};
use crate::internal::PartRef;
use crate::rocket::Rocket;

const MINI: &[u8] = include_bytes!("../../tests/data/mini_two_stage.ork");

fn flight_files() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bowshock/assets/validation/flights/ork");
    let mut v: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("the ork fixtures")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ork"))
        .collect();
    v.sort();
    v
}

/// What identifies a part for the comparison: its class, name, place, size, mass and surface.
#[derive(Debug)]
struct Item {
    key: String,
    numbers: Vec<f64>,
}

fn items(r: &Rocket) -> Vec<Item> {
    let mut out: Vec<Item> = r
        .ids()
        .into_iter()
        .filter(|&id| !r.is_pod(id))
        .filter_map(|id| {
            let kind = r.kind_of(id)?;
            let m = r.component_mass(id)?;
            let (fore, aft) = r.part_span(id)?;
            let mut numbers = vec![fore, aft, m.mass, m.cg];
            let (class, name, tag) = match kind {
                PartRef::Axial(p) => {
                    numbers.extend([p.kind.fore_diameter(), p.kind.aft_diameter(), p.thickness, p.finish.roughness()]);
                    ("axial", p.display_name(), format!("{:?}", std::mem::discriminant(&p.kind)))
                }
                PartRef::Radial(p) => {
                    numbers.extend([
                        f64::from(p.count),
                        p.angle.rem_euclid(std::f64::consts::TAU),
                        p.kind.fin_area().unwrap_or(0.0),
                        p.cant,
                        p.fillet_radius,
                        p.finish.roughness(),
                    ]);
                    ("radial", p.display_name(), format!("{} {:?}", p.kind.name(), p.cross_section))
                }
                PartRef::Internal(p) => {
                    // A ring whose hole closes (nothing passes through it) is the disc a bulkhead is.
                    let tag = match p.kind.name() {
                        "Centering ring" | "Bulkhead" => "disc",
                        other => other,
                    };
                    ("internal", p.display_name(), tag.to_string())
                }
            };
            let material = match kind {
                PartRef::Axial(p) => p.material.key(),
                PartRef::Radial(p) => p.material.key(),
                PartRef::Internal(p) => p.material.key(),
            };
            Some(Item { key: format!("{class} {name} {tag} {material}"), numbers })
        })
        .collect();
    out.sort_by(|a, b| a.key.cmp(&b.key).then(a.numbers[0].total_cmp(&b.numbers[0])).then(a.numbers[2].total_cmp(&b.numbers[2])));
    out
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1e-3)
}

fn same_design(a: &OrkImport, b: &OrkImport) -> Result<(), String> {
    let (x, y) = (items(&a.rocket), items(&b.rocket));
    if x.len() != y.len() {
        return Err(format!("{} parts, then {}", x.len(), y.len()));
    }
    for (p, q) in x.iter().zip(&y) {
        if p.key != q.key || p.numbers.len() != q.numbers.len() || !p.numbers.iter().zip(&q.numbers).all(|(u, v)| close(*u, *v)) {
            return Err(format!("{:?} became {:?}", p, q));
        }
    }
    let (da, db) = (a.rocket.dry_mass(), b.rocket.dry_mass());
    if !close(da.mass, db.mass) || !close(da.cg, db.cg) {
        return Err(format!("dry mass {} kg at {} m became {} kg at {} m", da.mass, da.cg, db.mass, db.cg));
    }
    if !close(a.rocket.length(), b.rocket.length()) {
        return Err("length".to_string());
    }
    let configs = |r: &Rocket| -> Vec<String> {
        r.configurations()
            .iter()
            .map(|c| {
                let mut slots: Vec<String> =
                    c.motors.iter().filter_map(|s| s.motor.as_ref().map(|m| format!("{} {} {}", m.manufacturer, m.designation, s.delay))).collect();
                slots.sort();
                format!("{} {:?} {:?}", c.name, slots, c.events)
            })
            .collect()
    };
    if configs(&a.rocket) != configs(&b.rocket) {
        return Err(format!("configurations {:?} became {:?}", configs(&a.rocket), configs(&b.rocket)));
    }
    if a.rocket.stages().len() != b.rocket.stages().len() {
        return Err("stages".to_string());
    }
    if a.simulations.len() != b.simulations.len() {
        return Err("simulations".to_string());
    }
    for (s, t) in a.simulations.iter().zip(&b.simulations) {
        let same = s.name == t.name
            && close(s.rod_length, t.rod_length)
            && close(s.rod_angle, t.rod_angle)
            && close(s.wind_average, t.wind_average)
            && close(s.altitude, t.altitude)
            && close(s.temperature, t.temperature)
            // The model keeps a temperature and no pressure: the launch pressure is the standard atmosphere's at the site.
            && s.config == t.config
            && (s.wind_turbulence - t.wind_turbulence).abs() < 0.05;
        if !same {
            return Err(format!("simulation {s:?} became {t:?}").replace("stored", "(stored)"));
        }
    }
    Ok(())
}

fn round_trip(bytes: &[u8]) -> Result<(), String> {
    let first = import(bytes).map_err(|e| e.to_string())?;
    let out = export(&first.rocket, &ExportOptions::default());
    let second = import(&out.bytes).map_err(|e| format!("the export does not import: {e}"))?;
    same_design(&first, &second)
}

#[test]
fn the_mini_two_stage_survives_a_round_trip() {
    round_trip(MINI).unwrap();
}

#[test]
fn every_bundled_openrocket_design_survives_a_round_trip() {
    let files = flight_files();
    assert!(files.len() >= 7, "{files:?}");
    let mut failures = Vec::new();
    for f in files {
        let bytes = std::fs::read(&f).unwrap();
        if let Err(e) = round_trip(&bytes) {
            failures.push(format!("{}: {e}", f.display()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_export_is_a_zip_with_rocket_ork_and_is_stable() {
    let imp = import(MINI).unwrap();
    let a = export(&imp.rocket, &ExportOptions::default());
    assert!(a.bytes.starts_with(b"PK"));
    assert!(a.xml.contains("<openrocket version=\"1.9\""));
    let again = export(&import(&a.bytes).unwrap().rocket, &ExportOptions::default());
    assert!(a.xml.len() > 1000);
    // A second export of the re-imported design writes the same XML.
    if a.xml != again.xml {
        let at = a.xml.lines().zip(again.xml.lines()).position(|(x, y)| x != y).unwrap_or(0);
        panic!("line {at}: {:?} then {:?}", a.xml.lines().nth(at), again.xml.lines().nth(at));
    }
}

// ---- what the writer does on its own ------------------------------------------------------------------------------------------

use crate::config::MotorRef;
use crate::geometry::{NoseShape, PartKind, RadialKind};
use crate::internal::InternalKind;
use crate::material::Finish;

/// A nose, a body tube, a boattail and a tail tube with a motor mount.
fn small_rocket() -> Rocket {
    let mut r = Rocket { name: "Small".to_string(), ..Rocket::default() };
    r.insert(0, PartKind::NoseCone { shape: NoseShape::Haack(0.0), length: 0.2, diameter: 0.0762, tip_radius: 0.004 }).unwrap();
    r.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
    r.insert(2, PartKind::Transition { length: 0.05, fore_diameter: 0.0762, aft_diameter: 0.0508 }).unwrap();
    let tail = r.insert(3, PartKind::BodyTube { length: 0.3, diameter: 0.0508 }).unwrap();
    let mount = r
        .attach_internal(tail, 0.0, InternalKind::InnerTube { outer_diameter: 0.0381, thickness: 0.001, length: 0.29, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let config = r.active_config_id();
    r.set_motor(config, mount, Some(MotorRef::new("H128W", "AeroTech"))).unwrap();
    r.set_motor_delay(config, mount, f64::INFINITY).unwrap();
    r
}

fn xml_of(r: &Rocket, opts: &ExportOptions) -> (String, Vec<String>) {
    let out = export(r, opts);
    (out.xml, out.warnings)
}

#[test]
fn a_lug_or_button_on_a_transition_moves_to_the_nearest_body_tube() {
    let mut r = small_rocket();
    let transition = r.parts()[2].id;
    r.attach_radial(transition, 0.01, 0.0, 1, RadialKind::RailButton { height: 0.01, diameter: 0.01 }).unwrap();
    let out = export(&r, &ExportOptions::default());
    assert!(out.warnings.iter().any(|w| w.contains("body tubes only")), "{:?}", out.warnings);
    // OpenRocket refuses a button on a transition, so the file has it on a tube: the import finds it on one.
    let back = import(&out.bytes).unwrap().rocket;
    let button = back.radials().iter().find(|x| matches!(x.kind, RadialKind::RailButton { .. })).expect("the button is still there");
    assert!(matches!(back.part(button.parent).unwrap().kind, PartKind::BodyTube { .. }));
    let moved = back.part_station(button.id).unwrap() - r.part_station(r.radials()[0].id).unwrap();
    assert!(moved.abs() < 0.05, "{moved}");
}

#[test]
fn a_launch_lug_per_copy_around_the_body_each_with_its_angle() {
    let mut r = small_rocket();
    let tube = r.parts()[1].id;
    r.attach_radial(tube, 0.1, 0.0, 2, RadialKind::LaunchLug { length: 0.03, diameter: 0.008 }).unwrap();
    let (xml, _) = xml_of(&r, &ExportOptions::default());
    assert_eq!(xml.matches("<launchlug>").count(), 2);
    assert!(xml.contains("<angleoffset method=\"relative\">180</angleoffset>"));
}

#[test]
fn what_openrocket_cannot_hold_is_listed() {
    let mut r = small_rocket();
    let tube = r.parts()[1].id;
    r.set_finish(tube, Finish::custom(100e-6));
    let fin = r.attach_radial(tube, 0.3, 0.0, 3, RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.06, sweep: 0.04, thickness: 0.003 }).unwrap();
    r.set_fin_section(fin, crate::geometry::FinSection::Hexagonal(0.25));
    let (xml, warnings) = xml_of(&r, &ExportOptions::default());
    let said = |what: &str| warnings.iter().any(|w| w.contains(what));
    assert!(said("blunted nose tip"), "{warnings:?}");
    assert!(said("hexagonal"), "{warnings:?}");
    assert!(said("100 µm"), "{warnings:?}");
    assert!(xml.contains("<crosssection>airfoil</crosssection>"));
    // the nearest of OpenRocket's nine finishes on a log scale: 100 µm is nearer to unfinished (150) than to normal (60)
    assert!(xml.contains("<finish>unfinished</finish>"));
}

#[test]
fn the_motor_is_written_with_its_size_and_delay() {
    let mut r = small_rocket();
    let info = |m: &MotorRef| {
        (m.designation == "H128W").then_some(super::MotorInfo { diameter: 0.029, length: 0.194, digest: Some("0123456789abcdef0123456789abcdef".to_string()) })
    };
    let (xml, warnings) = xml_of(&r, &ExportOptions { motor_info: Some(&info), ..ExportOptions::default() });
    assert!(xml.contains("<designation>H128W</designation>"));
    assert!(xml.contains("<manufacturer>AeroTech</manufacturer>"));
    assert!(xml.contains("<digest>0123456789abcdef0123456789abcdef</digest>"));
    assert!(xml.contains("<diameter>0.029</diameter>") && xml.contains("<length>0.194</length>"));
    assert!(xml.contains("<delay>none</delay>"), "a plugged motor has no delay");
    assert!(!warnings.iter().any(|w| w.contains("digest")), "{warnings:?}");
    // with no digest the user is told OpenRocket may not find the motor
    let (_, warnings) = xml_of(&r, &ExportOptions::default());
    assert!(warnings.iter().any(|w| w.contains("H128W") && w.contains("digest")), "{warnings:?}");
    r.set_motor_delay(r.active_config_id(), r.motor_mounts()[0].id, 6.0).unwrap();
    assert!(xml_of(&r, &ExportOptions::default()).0.contains("<delay>6</delay>"));
}

#[test]
fn flights_become_stored_simulations() {
    let mut r = small_rocket();
    let mut f = crate::FlightDef::nominal(1);
    f.name = "Cold day".to_string();
    f.conditions.rail_length = 3.0;
    f.conditions.launch_angle = 5.0_f64.to_radians();
    f.conditions.wind_speed = 4.0;
    f.conditions.site_altitude = 1000.0;
    f.conditions.temperature = 268.15;
    f.conditions.turbulence = crate::Turbulence::Off;
    r.set_flights(vec![f]);
    let (xml, _) = xml_of(&r, &ExportOptions::default());
    for want in [
        "<name>Cold day</name>",
        "<launchrodlength>3</launchrodlength>",
        "<windaverage>4</windaverage>",
        "<launchaltitude>1000</launchaltitude>",
        "model=\"extendedisa\"",
        "<basetemperature>268.15</basetemperature>",
    ] {
        assert!(xml.contains(want), "{want} missing");
    }
    let imported = import(export(&r, &ExportOptions::default()).bytes.as_slice()).unwrap();
    // The extended atmosphere's temperature is the file's own, so it is an imported value too.
    let provenance = &imported.rocket.flights()[0].conditions.provenance;
    assert_eq!(provenance.temperature, Some(crate::ValueSource::imported("OpenRocket")));
    assert_eq!(provenance.wind, provenance.temperature);
    let sims = imported.simulations;
    assert_eq!(sims.len(), 1);
    assert!((sims[0].rod_angle - 5.0_f64.to_radians()).abs() < 1e-9 && (sims[0].temperature - 268.15).abs() < 1e-9);
    assert!(!xml_of(&r, &ExportOptions { simulations: false, ..ExportOptions::default() }).0.contains("<simulation "));
}

#[test]
fn pinned_masses_make_openrocket_weigh_what_the_document_weighs() {
    let r = small_rocket();
    let pinned = import(&export(&r, &ExportOptions::default()).bytes).unwrap().rocket;
    close_mass(&pinned, &r);
    // without pinning only the document's own overrides are written
    let free = export(&r, &ExportOptions { pin_masses: false, ..ExportOptions::default() });
    assert!(!free.xml.contains("<overridemass>"));
}

fn close_mass(a: &Rocket, b: &Rocket) {
    let (x, y) = (a.dry_mass(), b.dry_mass());
    assert!((x.mass - y.mass).abs() < 1e-9 * y.mass && (x.cg - y.cg).abs() < 1e-9, "{x:?} vs {y:?}");
}

#[test]
fn a_pod_set_survives() {
    let mut r = small_rocket();
    let tube = r.parts()[3].id;
    let pod = r.default_pod();
    r.attach_radial(tube, 0.0, 0.0, 2, pod).unwrap();
    let out = export(&r, &ExportOptions::default());
    assert!(out.xml.contains("<podset>"));
    let back = import(&out.bytes).unwrap().rocket;
    assert_eq!(back.pods().count(), 1);
    assert_eq!(back.pods().next().unwrap().count, 2);
    close_mass(&back, &r);
}

#[test]
fn a_cluster_is_written_with_its_pattern_scale_and_rotation_and_read_back() {
    use crate::{ClusterLayout, MotorCluster};
    let mut r = small_rocket();
    let mount = r.motor_mounts()[0].id;
    let cluster = MotorCluster { layout: ClusterLayout::Star, count: 5, spacing: 1.3, rotation: 0.6 };
    assert!(r.set_cluster(mount, Some(cluster)));
    let out = export(&r, &ExportOptions::default());
    let xml = &out.xml;
    assert!(xml.contains("<clusterconfiguration>4-star</clusterconfiguration>"), "{xml}");
    assert!(xml.contains("<clusterscale>1.3</clusterscale>"));
    assert!(!out.warnings.iter().any(|w| w.contains("pattern")), "{:?}", out.warnings);
    let back = import(&out.bytes).unwrap();
    assert!(!back.warnings.iter().any(|w| w.contains("cluster")), "{:?}", back.warnings);
    let (a, b) = (r.motor_mounts()[0], back.rocket.motor_mounts()[0]);
    assert_eq!((b.cluster.map(|c| (c.layout, c.count)), b.motors()), (Some((ClusterLayout::Star, 5)), 5));
    // the same tubes in the same places, and the same weight (the mass is pinned per tube)
    let mut want = a.cluster.unwrap().offsets(a.outer_diameter);
    let mut got = b.cluster.unwrap().offsets(b.outer_diameter);
    want.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)));
    got.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)));
    for (w, g) in want.iter().zip(&got) {
        assert!((w.0 - g.0).abs() < 1e-9 && (w.1 - g.1).abs() < 1e-9, "{want:?} vs {got:?}");
    }
    let (ma, mb) = (r.component_mass(mount).unwrap(), back.rocket.component_mass(back.rocket.motor_mounts()[0].id).unwrap());
    assert!((ma.mass - mb.mass).abs() < 1e-9 * ma.mass, "{} vs {}", ma.mass, mb.mass);
    // a pattern OpenRocket has no name for is written as a single tube, with a warning
    r.set_cluster(mount, Some(MotorCluster::new(ClusterLayout::Ring, 7)));
    let out = export(&r, &ExportOptions::default());
    assert!(out.xml.contains("<clusterconfiguration>single</clusterconfiguration>"));
    assert!(out.warnings.iter().any(|w| w.contains("ring of 7") && w.contains("single tube")), "{:?}", out.warnings);
}

#[test]
fn a_stage_ignition_event_and_delay_survive_and_an_air_start_of_the_flight_is_reported_not_written() {
    use crate::{EventKind, FlightDef, StageEvent, StageTrigger};
    let first = import(MINI).unwrap();
    let mut r = first.rocket;
    let config = r.active_config_id();
    assert!(r.stages().len() >= 2, "a two-stage rocket");
    // The upper stage's air start in each way OpenRocket names one.
    for (trigger, delay, written) in [
        (StageTrigger::Burnout, 1.5, "<ignitionevent>burnout</ignitionevent>"),
        (StageTrigger::TimeFromLaunch, 4.0, "<ignitionevent>launch</ignitionevent>"),
        (StageTrigger::Separation, 0.5, "<ignitionevent>automatic</ignitionevent>"),
    ] {
        r.set_stage_event(config, StageEvent { stage: 2, kind: EventKind::Ignition, trigger, delay, tilt_lockout: None }).unwrap();
        let out = export(&r, &ExportOptions::default());
        assert!(out.xml.contains(written) && out.xml.contains(&format!("<ignitiondelay>{delay}</ignitiondelay>")), "{trigger:?}");
        let back = import(&out.bytes).unwrap();
        let got = back.rocket.active_configuration().event(2, EventKind::Ignition);
        assert_eq!((got.trigger, got.delay), (trigger, delay), "{trigger:?}");
    }
    // An ignition at an altitude, a tilt lockout and a start in the air have no place in OpenRocket's file: each is said so.
    r.set_stage_event(config, StageEvent { stage: 2, kind: EventKind::Ignition, trigger: StageTrigger::Altitude(900.0), delay: 0.0, tilt_lockout: Some(0.3) })
        .unwrap();
    let mut flight = FlightDef::nominal(1);
    flight.conditions.air_start = Some(crate::AirStart { altitude: 1500.0, speed: 120.0 });
    r.set_flights(vec![flight]);
    let out = export(&r, &ExportOptions::default());
    for want in ["at an altitude", "tilt lockout", "start in the air"] {
        assert!(out.warnings.iter().any(|w| w.contains(want)), "{want}: {:?}", out.warnings);
    }
}
