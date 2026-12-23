use ciborium::Value;

use super::body::to_cbor;
use super::container::{write_raw, HEADER_LEN};
use super::*;
use crate::bulkhead::{Bulkhead, Hole};
use crate::config::{Ballast, EventKind, MotorRef, StageEvent, StageTrigger};
use crate::geometry::{FinSection, NoseShape, PartKind, RadialKind};
use crate::internal::{DeployEvent, Deployment, InternalKind, MassRole};
use crate::material::{Finish, MaterialCopy, MaterialId};
use crate::meta::{Meta, SaveInfo};
use crate::rocket::Rocket;

/// The 1.0 golden file must load while this build reads major 1: a failure means a change broke existing files.
/// Never regenerate it; change the format with a new major, a migration and a new golden file.
#[test]
fn the_version_1_0_golden_file_loads_and_round_trips() {
    const GOLDEN: &[u8] = include_bytes!("../../tests/data/v1_0_example.bowshock");
    assert_eq!(&GOLDEN[..8], MAGIC);
    let opened = Rocket::from_file(GOLDEN).expect("the golden file loads");
    assert_eq!(opened.version, FormatVersion { major: 1, minor: 0 });
    let r = opened.rocket;
    assert_eq!(r.parts().len(), 2);
    assert_eq!(r.flights().len(), 4);
    assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap(), r);
}

/// Writes `tests/data/v1_0_example.bowshock` from the app's example (`cargo test -p bowshock-model -- --ignored write_v1_0_golden`).
#[test]
#[ignore = "writes the committed golden file"]
fn write_v1_0_golden() {
    let r = Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/v1_0_example.bowshock"), r.to_bytes()).unwrap();
}

fn header(version: FormatVersion, requires: FormatVersion, meta: &[u8], thumbnail: Option<&[u8]>, body: &[u8]) -> Vec<u8> {
    write_raw(MAGIC, version, requires, meta, thumbnail, body)
}

#[test]
fn a_file_that_requires_a_newer_reader_is_refused_with_who_wrote_it() {
    let meta = Meta { written_with: "2.7.1".to_string(), ..Meta::default() };
    let body = to_cbor(&Value::Map(Vec::new()));
    let bytes = header(FormatVersion { major: 1, minor: 5 }, FormatVersion { major: 1, minor: 5 }, &to_cbor(&meta), None, &body);
    let e = Rocket::from_bytes(&bytes).unwrap_err();
    assert!(matches!(&e, FormatError::NeedsNewer { requires, .. } if *requires == FormatVersion { major: 1, minor: 5 }));
    assert!(e.to_string().contains("2.7.1"), "{e}");
    assert!(e.to_string().contains("1.5"), "{e}");
    let anonymous = header(FormatVersion { major: 2, minor: 0 }, FormatVersion { major: 2, minor: 0 }, &to_cbor(&Meta::default()), None, &body);
    assert_eq!(Rocket::from_bytes(&anonymous).unwrap_err().to_string(), "Needs a newer Bowshock (file format 2.0)");
    // Peeking still works on it.
    assert_eq!(peek(&bytes).unwrap().meta.written_with, "2.7.1");
}

/// A file from a newer minor that this build can read: unknown metadata and document keys are dropped, the rest loads.
#[test]
fn a_newer_minor_file_loads_and_drops_what_it_does_not_know() {
    let r = full_rocket();
    let mut meta = Value::serialized(&Meta { name: r.name.clone(), id: "abc".to_string(), ..Meta::default() }).unwrap();
    meta.as_map_mut().unwrap().push((Value::Text("from_the_future".to_string()), Value::Bool(true)));
    let mut rocket = to_value(&r);
    rocket.as_map_mut().unwrap().push((Value::Text("hologram".to_string()), Value::Integer(7.into())));
    let body = Value::Map(vec![(Value::Text("rocket".to_string()), rocket), (Value::Text("materials".to_string()), Value::Array(Vec::new()))]);
    let bytes = header(FormatVersion { major: 1, minor: 9 }, FORMAT, &to_cbor(&meta), None, &to_cbor(&body));
    let opened = Rocket::from_file(&bytes).unwrap();
    assert_eq!(opened.version, FormatVersion { major: 1, minor: 9 });
    assert_eq!(opened.rocket.info.id, "abc");
    let mut expected = r;
    expected.info.id = "abc".to_string();
    assert_eq!(opened.rocket, expected);
}

#[test]
fn peek_reads_metadata_and_thumbnail_without_the_body() {
    let meta = Meta { name: "Peeked".to_string(), tags: vec!["l1".to_string()], ..Meta::default() };
    let png = [0x89, b'P', b'N', b'G', 1, 2, 3];
    let bytes = header(FORMAT, FORMAT, &to_cbor(&meta), Some(&png), &[0xff; 40]);
    let p = peek(&bytes).unwrap();
    assert!(!p.assembly);
    assert_eq!((p.version, p.requires), (FORMAT, FORMAT));
    assert_eq!(p.meta, meta);
    assert_eq!(p.thumbnail.as_deref(), Some(&png[..]));
    assert!(matches!(Rocket::from_file(&bytes), Err(FormatError::Corrupt(_))));
    // The saved metadata and thumbnail sit where the header says.
    let mut r = full_rocket();
    r.info.description = "A test".to_string();
    let saved = r.to_file(&SaveInfo { app_version: "9.9.9", now: "2026-01-02T03:04:05Z", summary: None, thumbnail: Some(&png) });
    let p = peek(&saved).unwrap();
    assert_eq!((p.meta.written_with.as_str(), p.meta.modified.as_str()), ("9.9.9", "2026-01-02T03:04:05Z"));
    assert_eq!((p.meta.name.as_str(), p.meta.description.as_str()), ("Test rocket", "A test"));
    assert_eq!(p.thumbnail.as_deref(), Some(&png[..]));
    let back = Rocket::from_file(&saved).unwrap();
    assert_eq!(back.rocket, r);
    assert_eq!(back.thumbnail.as_deref(), Some(&png[..]));
}

#[test]
fn a_material_the_reader_does_not_know_loads_with_its_carried_properties() {
    let r = full_rocket();
    let upper = r.parts()[1].id;
    let mut rocket = to_value(&r);
    let text = cbor_text(&r);
    assert!(text.contains("fiberglass"));
    // Rename the material in the document to a key this build does not know and carry its copy.
    fn rename(v: &mut Value) {
        match v {
            Value::Text(t) if t == "fiberglass" => *t = "unobtainium_test".to_string(),
            Value::Array(a) => a.iter_mut().for_each(rename),
            Value::Map(m) => m.iter_mut().for_each(|(_, v)| rename(v)),
            _ => {}
        }
    }
    rename(&mut rocket);
    let copy = MaterialCopy {
        key: "unobtainium_test".to_string(),
        name: "Unobtainium".to_string(),
        density: 1234.5,
        ..MaterialCopy::from(MaterialId::FIBERGLASS.material())
    };
    // A carried copy of a key this build knows, with another density, is ignored.
    let fake = MaterialCopy { density: 1.0, ..MaterialCopy::from(MaterialId::CARDBOARD.material()) };
    let materials = Value::serialized(&vec![copy, fake]).unwrap();
    let body = Value::Map(vec![(Value::Text("rocket".to_string()), rocket), (Value::Text("materials".to_string()), materials)]);
    let back = Rocket::from_bytes(&write_container(MAGIC, FORMAT, &Meta::default(), None, &to_cbor(&body))).unwrap();
    let m = back.part(upper).unwrap().material;
    assert_eq!(m.key(), "unobtainium_test");
    assert_eq!((m.density(), m.name()), (1234.5, "Unobtainium"));
    assert_eq!(MaterialId::CARDBOARD.density(), 680.0);
    // Written again, the carried material travels on.
    assert!(Rocket::from_bytes(&back.to_bytes()).unwrap().part(upper).unwrap().material == m);
    assert!(!crate::materials().iter().any(|x| x.id == m), "the pickers offer built-in materials only");
}

#[test]
fn the_materials_a_document_uses_travel_with_it() {
    let r = full_rocket();
    let c = read_container(&r.to_bytes(), MAGIC).unwrap();
    let Value::Map(entries) = ciborium::from_reader::<Value, _>(c.body.as_slice()).unwrap() else { panic!("a map") };
    let materials: Vec<MaterialCopy> = entries.iter().find(|(k, _)| k.as_text() == Some("materials")).unwrap().1.deserialized().unwrap();
    let keys: Vec<&str> = materials.iter().map(|m| m.key.as_str()).collect();
    for key in ["fiberglass", "kevlar_line", "brass"] {
        assert!(keys.contains(&key), "{key} in {keys:?}");
    }
    assert!(!keys.contains(&"lead"));
}

#[test]
fn the_same_rocket_writes_the_same_bytes() {
    let r = full_rocket();
    assert_eq!(r.to_bytes(), r.to_bytes());
    assert_eq!(r.to_bytes(), r.clone().to_bytes());
}

/// Each fin section, the hexagonal one with its wedge length, survives a save and a load.
#[test]
fn every_fin_section_round_trips() {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::Conical, length: 0.2, diameter: 0.05, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.4, diameter: 0.05 }).unwrap();
    let fins = r.attach_radial(tube, 0.2, 0.0, 3, RadialKind::EllipticalFin { root_chord: 0.1, span: 0.06, thickness: 0.003 }).unwrap();
    for section in [FinSection::DoubleWedge, FinSection::Hexagonal(0.3), FinSection::Hexagonal(FinSection::DEFAULT_WEDGE_FRACTION), FinSection::Biconvex] {
        assert!(r.set_fin_section(fins, section));
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back.radial(fins).unwrap().cross_section, section);
        assert_eq!(back, r);
    }
}

#[test]
fn section_volume_factors_are_the_area_fractions_of_the_bounding_rectangle() {
    assert_eq!(FinSection::DoubleWedge.volume_factor(), 0.5);
    assert_eq!(FinSection::Hexagonal(0.25).volume_factor(), 0.75);
    assert_eq!(FinSection::Hexagonal(0.5).volume_factor(), FinSection::DoubleWedge.volume_factor());
    assert_eq!(FinSection::Biconvex.volume_factor(), 2.0 / 3.0);
    assert_eq!(FinSection::Hexagonal(2.0).volume_factor(), 0.5, "limited to a double wedge");
}

/// A rocket using every kind of part and every optional field.
fn full_rocket() -> Rocket {
    let mut r = Rocket { name: "Test rocket".to_string(), designer: "Bowshock".to_string(), ..Rocket::default() };
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::Haack(1.0 / 3.0), length: 0.3, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    r.insert(2, PartKind::Transition { length: 0.1, fore_diameter: 0.0762, aft_diameter: 0.054 }).unwrap();
    let booster = r.insert(3, PartKind::BodyTube { length: 0.4, diameter: 0.054 }).unwrap();
    r.set_name(nose, Some("Nose".to_string()));
    r.set_finish(upper, Finish::SmoothPaint);
    r.set_material(upper, MaterialId::FIBERGLASS);
    r.set_thickness(upper, 0.002);
    r.set_mass_override(upper, Some(0.5));
    r.set_cg_override(upper, Some(0.2));
    assert!(r.set_cd_override(upper, Some(0.3)));

    let fins = r.attach_radial(booster, 0.2, 0.3, 3, RadialKind::EllipticalFin { root_chord: 0.1, span: 0.06, thickness: 0.003 }).unwrap();
    r.set_fin_section(fins, FinSection::Airfoil);
    r.set_cant(fins, 0.02);
    assert!(r.set_fin_shear_modulus(fins, Some(3.5e9)));
    assert!(r.set_fin_tip_to_tip(fins, Some(crate::TipToTipLayup::new(crate::TipToTipCloth::Carbon, 2, crate::TipToTipWeave::PlusMinus45))));
    assert!(r.set_fin_tab(fins, Some(crate::FinTab { height: 0.012, length: 0.05, position: 0.02 })));
    assert!(r.set_cd_override(fins, Some(0.12)));
    r.attach_radial(upper, 0.1, 0.0, 2, RadialKind::FreeformFin { points: vec![(0.0, 0.0), (0.04, 0.05), (0.1, 0.0)], thickness: 0.003 }).unwrap();
    r.attach_radial(upper, 0.1, 1.0, 1, RadialKind::LaunchLug { length: 0.05, diameter: 0.01 }).unwrap();
    r.attach_radial(upper, 0.3, 1.0, 2, RadialKind::RailButton { height: 0.008, diameter: 0.011 }).unwrap();

    let m_up = r
        .attach_internal(upper, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let m_low = r
        .attach_internal(booster, 0.2, InternalKind::InnerTube { outer_diameter: 0.038, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.01 })
        .unwrap();
    r.attach_internal(upper, 0.45, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
    r.attach_internal(upper, 0.0, InternalKind::Bulkhead(Bulkhead { outer_diameter: Some(0.07), ..Bulkhead::new(0.006) }.with_hole(Hole::Solid))).unwrap();
    r.attach_internal(upper, 0.05, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
    r.attach_internal(booster, 0.0, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Custom(0.02)))).unwrap();
    r.attach_internal(
        upper,
        0.1,
        InternalKind::Parachute {
            diameter: 0.5,
            cd: 0.8,
            line_count: 6,
            line_length: 0.5,
            line_material: MaterialId::KEVLAR_LINE,
            packed_length: 0.1,
            packed_diameter: Some(0.05),
            deploy: Deployment { event: DeployEvent::Altitude(150.0), delay: 1.0 },
        },
    )
    .unwrap();
    r.attach_internal(
        upper,
        0.2,
        InternalKind::Streamer { length: 1.0, width: 0.05, cd: 0.4, deploy: Deployment { event: DeployEvent::Ejection, delay: 0.0 } },
    )
    .unwrap();
    r.attach_internal(upper, 0.25, InternalKind::ShockCord { length: 2.0, packed_length: 0.04 }).unwrap();
    let altimeter =
        r.attach_internal(upper, 0.05, InternalKind::MassComponent { mass: 0.05, length: 0.08, diameter: None, role: MassRole::Altimeter }).unwrap();
    r.set_material(altimeter, MaterialId::BRASS);

    let first = r.active_config_id();
    r.set_motor(first, m_up, Some(MotorRef::new("H128W", "Aerotech"))).unwrap();
    r.set_motor(first, m_low, Some(MotorRef::new("I284W", "Aerotech"))).unwrap();
    r.set_motor_delay(first, m_up, f64::INFINITY).unwrap();
    let event = |stage, kind, trigger, delay| StageEvent { stage, kind, trigger, delay, tilt_lockout: None };
    r.set_stage_event(first, event(2, EventKind::Ignition, StageTrigger::Separation, 1.5)).unwrap();
    r.set_stage_event(first, event(1, EventKind::Separation, StageTrigger::Altitude(120.0), 0.5)).unwrap();
    let chute = r.internals().iter().find(|p| matches!(p.kind, InternalKind::Parachute { .. })).unwrap().id;
    r.set_deployment(first, chute, Deployment { event: DeployEvent::TimeFromLaunch, delay: 12.0 }).unwrap();
    r.set_ballast(first, Some(Ballast { mass: 0.04, station: 0.6 })).unwrap();
    let second = r.duplicate_configuration(first).unwrap();
    r.rename_configuration(second, "Light");
    r.select_configuration(second);
    r
}

#[test]
fn round_trips_a_full_document() {
    let r = full_rocket();
    let bytes = r.to_bytes();
    assert_eq!(&bytes[..8], MAGIC);
    assert_eq!((u16::from_le_bytes([bytes[8], bytes[9]]), u16::from_le_bytes([bytes[10], bytes[11]])), (FORMAT.major, FORMAT.minor));
    assert_eq!((u16::from_le_bytes([bytes[12], bytes[13]]), u16::from_le_bytes([bytes[14], bytes[15]])), (1, 0), "requires 1.0");
    let back = Rocket::from_bytes(&bytes).unwrap();
    assert_eq!(back, r);
    assert_eq!(back.active_configuration().name, "Light");
    assert!(back.configuration(back.configurations()[0].id).unwrap().slot(back.motor_mounts()[0].id).unwrap().is_plugged());
    // The loaded document keeps working: new ids do not collide.
    let mut back = back;
    let fresh = back.insert(4, PartKind::BodyTube { length: 0.1, diameter: 0.054 }).unwrap();
    assert!(!r.ids().contains(&fresh));
    // And its derived quantities are the same.
    assert_eq!(back.stages().len(), 2);
    assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().dry_mass(), r.dry_mass());
}

#[test]
fn a_mount_reaching_out_of_its_tube_is_saved_and_loaded_where_it_is() {
    let mut r = full_rocket();
    let m = r.motor_mounts()[1];
    let (tube_aft, length) = (r.part_span(m.parent).unwrap().1, r.part(m.parent).unwrap().kind.length());
    r.move_internal(m.id, m.parent, length - 0.2 + 0.04).unwrap();
    assert!((r.part_span(m.id).unwrap().1 - (tube_aft + 0.04)).abs() < 1e-9);
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back, r);
    assert_eq!(back.internal(m.id).unwrap().offset, r.internal(m.id).unwrap().offset);
}

#[test]
fn default_rocket_round_trips() {
    let r = Rocket::default();
    assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap(), r);
}

#[test]
fn the_file_is_compressed_binary_not_text() {
    let bytes = full_rocket().to_bytes();
    assert!(std::str::from_utf8(&bytes).is_err() || !bytes.contains(&b'{'));
    let cbor = read_container(&bytes, MAGIC).unwrap().body;
    assert!(bytes.len() < cbor.len(), "deflate shrinks the document ({} < {})", bytes.len(), cbor.len());
}

#[test]
fn rejects_foreign_and_damaged_files() {
    let good = full_rocket().to_bytes();
    // Not ours: empty, plain JSON (the old format), a wrong magic.
    assert!(matches!(Rocket::from_bytes(&[]), Err(FormatError::NotBowshock)));
    assert!(matches!(Rocket::from_bytes(b"{\"format_version\":2,\"rocket\":{}}"), Err(FormatError::NotBowshock)));
    let mut wrong_magic = good.clone();
    wrong_magic[0] = b'X';
    assert!(matches!(Rocket::from_bytes(&wrong_magic), Err(FormatError::NotBowshock)));
    assert_eq!(FormatError::NotBowshock.to_string(), "Not a Bowshock document");
    // Version 0, and a file that requires a newer reader.
    let mut zero = good.clone();
    zero[8..10].copy_from_slice(&0u16.to_le_bytes());
    assert!(matches!(Rocket::from_bytes(&zero), Err(FormatError::Corrupt(_))));
    let mut newer = good.clone();
    newer[14..16].copy_from_slice(&(FORMAT.minor + 1).to_le_bytes());
    assert!(matches!(Rocket::from_bytes(&newer), Err(FormatError::NeedsNewer { .. })));
    // Right header, damaged body: truncated, garbage, valid deflate of non-CBOR, valid CBOR of the wrong shape.
    assert!(matches!(Rocket::from_bytes(&good[..good.len() / 2]), Err(FormatError::Corrupt(_))));
    let meta_end = HEADER_LEN + u32::from_le_bytes([good[16], good[17], good[18], good[19]]) as usize;
    let mut garbage = good[..meta_end].to_vec();
    garbage.extend_from_slice(&[0xff; 64]);
    assert!(matches!(Rocket::from_bytes(&garbage), Err(FormatError::Corrupt(_))));
    let mut lengths = good.clone();
    lengths[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(Rocket::from_bytes(&lengths), Err(FormatError::Corrupt(_))));
    assert!(matches!(Rocket::from_bytes(&good[..20]), Err(FormatError::Corrupt(_))));
    let string = write_container(MAGIC, FORMAT, &Meta::default(), None, &to_cbor("just a string"));
    assert!(matches!(Rocket::from_bytes(&string), Err(FormatError::Corrupt(_))));
    assert!(matches!(Rocket::from_bytes(&good[..meta_end]), Err(FormatError::Corrupt(_))));
}

#[test]
fn rejects_inconsistent_documents() {
    let mut r = full_rocket();
    let id = r.parts()[1].id;
    r.parts[2].id = id;
    assert!(matches!(Rocket::from_bytes(&r.to_bytes()), Err(FormatError::Invalid(why)) if why.contains("twice")));
    let mut r = full_rocket();
    r.radials[0].parent = 9999;
    assert!(matches!(Rocket::from_bytes(&r.to_bytes()), Err(FormatError::Invalid(_))));
    let mut r = full_rocket();
    r.radials[0].count = 0;
    assert!(matches!(Rocket::from_bytes(&r.to_bytes()), Err(FormatError::Invalid(_))));
    let mut r = full_rocket();
    r.parts.swap(0, 1);
    assert!(matches!(Rocket::from_bytes(&r.to_bytes()), Err(FormatError::Invalid(_))));
}

#[test]
fn repairs_counters_and_configurations() {
    let mut r = full_rocket();
    r.next_id = 0;
    r.next_config_id = 0;
    r.configs[0].motors.push(crate::config::MotorSlot::empty(12345));
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert!(back.next_id > *back.ids().iter().max().unwrap());
    assert!(back.next_config_id > back.configurations().iter().map(|c| c.id).max().unwrap());
    assert!(back.configurations()[0].slot(12345).is_none());
    let mut r = full_rocket();
    r.configs.clear();
    assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().configurations().len(), 1);
    let mut r = full_rocket();
    r.active_config = 4242;
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back.active_config_id(), back.configurations()[0].id);
}

/// A blunted nose keeps its tip radius through a save and a load; a pointed nose writes no field, and the golden file reads as pointed.
#[test]
fn a_blunted_nose_round_trips_and_the_golden_file_loads_pointed() {
    let mut r = Rocket::default();
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.25, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    r.insert(1, PartKind::BodyTube { length: 0.4, diameter: 0.0762 }).unwrap();
    assert!(!cbor_text(&r).contains("tip_radius"), "a pointed nose writes no tip radius");
    assert_eq!(r.set_dim(nose, crate::Dim::TipRadius, 0.012).map(|e| e.applied), Some(0.012));
    assert_eq!(r.part(nose).unwrap().kind.tip_radius(), 0.012);
    assert!(cbor_text(&r).contains("tip_radius"));
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back, r);
    assert_eq!(back.part(nose).unwrap().kind.tip_radius(), 0.012);
    assert_eq!(back.part(nose).unwrap().kind.length(), 0.25, "the stored length is the length as built");

    const GOLDEN: &[u8] = include_bytes!("../../tests/data/v1_0_example.bowshock");
    let golden = Rocket::from_bytes(GOLDEN).unwrap();
    assert!(matches!(golden.parts()[0].kind, PartKind::NoseCone { tip_radius, .. } if tip_radius == 0.0));
}

#[test]
fn rejects_a_tip_radius_no_sphere_fits() {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.25, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    for bad in [-0.001, f64::NAN, f64::INFINITY, 0.0762 / 2.0] {
        let mut broken = r.clone();
        broken.parts[0].kind = PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.25, diameter: 0.0762, tip_radius: bad };
        assert!(matches!(Rocket::from_bytes(&broken.to_bytes()), Err(FormatError::Invalid(_)) | Err(FormatError::Corrupt(_))), "{bad}");
    }
    // a power series with n < 1/2 has no tangent sphere at all
    let mut broken = r;
    broken.parts[0].kind = PartKind::NoseCone { shape: NoseShape::PowerSeries(0.3), length: 0.25, diameter: 0.0762, tip_radius: 0.01 };
    assert!(matches!(Rocket::from_bytes(&broken.to_bytes()), Err(FormatError::Invalid(_))));
}

/// A carried motor copy with a certified impulse requires 1.1 (a 1.0 build would fly the curve file as it is: J570W 1033.8 vs 973.1 N·s).
#[test]
fn a_carried_motors_certified_impulse_raises_requires_to_1_1() {
    let requires_of = |bytes: &[u8]| (u16::from_le_bytes([bytes[12], bytes[13]]), u16::from_le_bytes([bytes[14], bytes[15]]));
    let copy = |listed_impulse: f64| crate::MotorCopy {
        id: "tc:5f4294d20002310000000126".to_string(),
        designation: "J570W".to_string(),
        manufacturer: "AeroTech".to_string(),
        common_name: "J570".to_string(),
        diameter: 0.038,
        length: 0.479,
        delays: vec![4.0, 6.0, 8.0, 10.0],
        propellant_mass: 0.5479,
        total_mass: 0.8861,
        points: vec![(0.039, 1149.795), (1.0, 550.0), (2.052, 0.0)],
        approximated: false,
        listed_impulse,
    };
    let mut r = full_rocket();
    // a copy of a user's own file: no certified impulse, nothing a 1.0 reader would misread
    r.set_carried(crate::Carried { motors: vec![copy(0.0)], products: Vec::new() });
    assert_eq!(r.requires(), FORMAT_BASE);
    let bytes = r.to_bytes();
    assert_eq!(requires_of(&bytes), (1, 0));
    assert_eq!(Rocket::from_bytes(&bytes).unwrap().carried().motors[0].listed_impulse, 0.0);
    // a copy of a catalogue motor
    r.set_carried(crate::Carried { motors: vec![copy(0.0), copy(973.1)], products: Vec::new() });
    assert_eq!(r.requires(), FormatVersion { major: 1, minor: 1 });
    let bytes = r.to_bytes();
    assert_eq!(requires_of(&bytes), (1, 1));
    assert_eq!(peek(&bytes).unwrap().requires, FormatVersion { major: 1, minor: 1 });
    let back = Rocket::from_bytes(&bytes).unwrap();
    assert_eq!(back.carried().motors.iter().map(|m| m.listed_impulse).collect::<Vec<_>>(), [0.0, 973.1]);
    assert!(r.requires() <= FORMAT);
}

/// A document requires 1.1 only when it uses `Finish::Custom`, so a 1.0 build opens every other file and refuses (not misreads) that one.
#[test]
fn a_custom_finish_raises_requires_to_1_1_only_when_the_document_uses_it() {
    let requires_of = |bytes: &[u8]| (u16::from_le_bytes([bytes[12], bytes[13]]), u16::from_le_bytes([bytes[14], bytes[15]]));
    let mut r = full_rocket();
    assert_eq!(r.requires(), FORMAT_BASE);
    assert_eq!(requires_of(&r.to_bytes()), (1, 0), "no custom finish: a 1.0 build opens it");
    assert_eq!(FORMAT, FormatVersion { major: 1, minor: 4 });
    assert_eq!(read_container(&r.to_bytes(), MAGIC).unwrap().version, FORMAT, "every file records the version that wrote it");

    // On an airframe part.
    let tube = r.parts()[1].id;
    assert!(r.set_finish(tube, Finish::Custom(60_000)));
    assert_eq!(r.requires(), FormatVersion { major: 1, minor: 1 });
    let bytes = r.to_bytes();
    assert_eq!(requires_of(&bytes), (1, 1));
    let back = Rocket::from_bytes(&bytes).unwrap();
    assert_eq!(back, r);
    assert_eq!(back.part(tube).unwrap().finish, Finish::Custom(60_000));
    assert_eq!(back.part(tube).unwrap().finish.roughness(), 60e-6);
    // A 1.0 reader (simulated: a file whose `requires` is past this build) is refused, and peeking still shows what it needs.
    assert_eq!(peek(&bytes).unwrap().requires, FormatVersion { major: 1, minor: 1 });
    assert!(r.requires() <= FORMAT);

    // Back to a preset: 1.0 again.
    r.set_finish(tube, Finish::Polished);
    assert_eq!(r.requires(), FORMAT_BASE);
    assert_eq!(requires_of(&r.to_bytes()), (1, 0));

    // On a fin.
    let fin = r.radials()[0].id;
    r.set_finish(fin, Finish::Custom(2_000));
    assert_eq!(r.requires(), FormatVersion { major: 1, minor: 1 });
    assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().radial(fin).unwrap().finish, Finish::Custom(2_000));
}

/// The golden file has no chosen separation joints, and an automatic rocket writes none.
#[test]
fn the_golden_file_has_no_separation_choices() {
    const GOLDEN: &[u8] = include_bytes!("../../tests/data/v1_0_example.bowshock");
    let r = Rocket::from_bytes(GOLDEN).unwrap();
    assert!(r.separation_joints.is_empty());
    assert!(r.stages().iter().all(|s| s.separation.is_none_or(|sep| !sep.chosen)));
}

/// Legacy files storing `tip_to_tip: bool` deserialize cleanly in both JSON and CBOR `.bowshock` containers.
#[test]
fn legacy_boolean_tip_to_tip_deserializes_in_json_and_cbor() {
    use crate::{RadialPart, TipToTipCloth, TipToTipLayup, TipToTipWeave};

    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::Conical, length: 0.2, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let fin = r.attach_radial(tube, 0.3, 0.0, 3, RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.06, sweep: 0.03, thickness: 0.003 }).unwrap();

    // JSON legacy bool: true -> 1-ply 0/90° fiberglass, false -> None.
    let mut v = serde_json::to_value(r.radial(fin).unwrap()).unwrap();
    v.as_object_mut().unwrap().insert("tip_to_tip".to_string(), serde_json::Value::Bool(true));
    let decoded_true: RadialPart = serde_json::from_value(v.clone()).unwrap();
    assert_eq!(decoded_true.tip_to_tip, Some(TipToTipLayup { cloth: TipToTipCloth::Fiberglass, plies: 1, weave: TipToTipWeave::ZeroNinety }));
    v.as_object_mut().unwrap().insert("tip_to_tip".to_string(), serde_json::Value::Bool(false));
    let decoded_false: RadialPart = serde_json::from_value(v).unwrap();
    assert_eq!(decoded_false.tip_to_tip, None);

    // CBOR legacy bool inside a `.bowshock` container.
    for (flag, expected) in [(true, Some(TipToTipLayup::default())), (false, None)] {
        let mut rocket_val = to_value(&r);
        let radials = rocket_val.as_map_mut().unwrap().iter_mut().find(|(k, _)| k.as_text() == Some("radials")).unwrap().1.as_array_mut().unwrap();
        radials[0].as_map_mut().unwrap().push((Value::Text("tip_to_tip".to_string()), Value::Bool(flag)));
        let body = Value::Map(vec![(Value::Text("rocket".to_string()), rocket_val), (Value::Text("materials".to_string()), Value::Array(Vec::new()))]);
        let bytes = header(FORMAT, FORMAT_BASE, &to_cbor(&Meta::default()), None, &to_cbor(&body));
        let loaded = Rocket::from_bytes(&bytes).unwrap();
        assert_eq!(loaded.radial(fin).unwrap().tip_to_tip, expected);
    }
}

/// A fin edge radius raises requires to 1.4 only while a fin uses it (an older build would fly the fin sharp), and survives a round trip.
#[test]
fn a_fin_edge_radius_raises_requires_to_1_4_only_when_used() {
    let requires_of = |bytes: &[u8]| (u16::from_le_bytes([bytes[12], bytes[13]]), u16::from_le_bytes([bytes[14], bytes[15]]));
    let mut r = full_rocket();
    let before = r.requires();
    let fin = r.radials()[0].id;
    assert!(r.set_fin_edge_radius(fin, 0.0));
    assert_eq!(r.requires(), before);
    assert!(!r.set_fin_edge_radius(fin, 0.002), "more than half the 3 mm thickness");
    assert!(!r.set_fin_edge_radius(fin, -0.001) && !r.set_fin_edge_radius(fin, f64::NAN));
    assert!(r.set_fin_edge_radius(fin, 0.001));
    assert_eq!(r.requires(), FormatVersion { major: 1, minor: 4 });
    let bytes = r.to_bytes();
    assert_eq!(requires_of(&bytes), (1, 4));
    let back = Rocket::from_bytes(&bytes).unwrap();
    assert_eq!(back.radial(fin).unwrap().edge_radius, 0.001);
    assert_eq!(back, r);
    // The radius never exceeds half the thickness once the fin gets thinner.
    assert_eq!(back.radial(fin).unwrap().le_radius(0.001), 0.0005);
    assert!(r.set_fin_edge_radius(fin, 0.0));
    assert_eq!(r.requires(), before);
}
