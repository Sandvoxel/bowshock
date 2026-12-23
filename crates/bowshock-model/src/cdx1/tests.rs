use super::*;
use crate::geometry::{FinSection, NoseShape, PartKind, PodBody, RadialKind};
use crate::internal::InternalKind;
use crate::material::Finish;
use crate::rocket::Rocket;
use crate::PartId;
use roxmltree::{Document, Node};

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

/// A launch site and a flight, in the file's units (feet, degrees F, mph; pounds and inches); without them the site is the default and the list empty.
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
    assert!(w.contains("1 rail guide(s); RASAero II always models two, so the dimensions written are those of a pair with the same total frontal area"), "{w}");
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
    assert!(said[0].contains("Motor mount") && said[0].contains("3 motors") && said[0].contains("ring of 3") && said[0].contains("RASAero II"), "{}", said[0]);
    // the airframe itself is unchanged by it, and the warning travels in the file's comments
    assert_eq!(e.warnings.len(), plain.warnings.len() + 1);
    assert!(e.xml.contains("ring of 3"));
}

#[test]
fn a_fin_edge_radius_is_written_in_inches_and_zero_stays_zero() {
    let mut r = one_stage();
    let fin = r.radials().iter().find(|p| p.kind.is_fin()).unwrap().id;
    let le = |r: &Rocket| {
        let e = export(r, &Options::default()).unwrap();
        let d = parse(&e.xml);
        let booster = child(child(d.root_element(), "RocketDesign"), "BodyTube");
        text(child(booster, "Fin"), "LERadius").to_string()
    };
    assert_eq!(le(&r), "0");
    assert!(r.set_fin_edge_radius(fin, 0.0625 * M));
    assert_eq!(le(&r), "0.0625");
    // Square sections ignore it, so none is written.
    assert!(r.set_fin_section(fin, FinSection::Square));
    assert_eq!(le(&r), "0");
}
