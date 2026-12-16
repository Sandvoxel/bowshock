use super::*;
use bowshock_model::{NoseShape, PartKind, RadialKind};

fn finned() -> Rocket {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.9, diameter: 0.0762 }).unwrap();
    r.attach_radial(tube, 0.78, 0.0, 3, RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.0762, sweep: 0.06, thickness: 0.003 }).unwrap();
    r
}

#[test]
fn sync_recomputes_only_when_the_revision_or_phase_changes() {
    let mut physics = Physics::new();
    let rocket = finned();
    assert!(physics.sync(&Rocket::default(), 0, bowshock_ui::units::UnitSystem::MM_G_S, false));
    assert!(physics.balance().is_none() && physics.error() == Some(&BridgeError::EmptyRocket));
    assert!(physics.sync(&rocket, 1, bowshock_ui::units::UnitSystem::MM_G_S, false));
    assert!(!physics.sync(&rocket, 1, bowshock_ui::units::UnitSystem::MM_G_S, false));
    let balance = *physics.balance().unwrap();
    // A finned rocket: CP aft of CG, positive margin, length and diameter from the geometry.
    assert!(balance.cp > balance.cg && balance.margin_cal > 0.0);
    assert!((balance.length - 1.1286).abs() < 1e-9 && (balance.reference_diameter - 0.0762).abs() < 1e-9);
    // Burnout has no more mass than liftoff.
    assert!(physics.burnout().unwrap().mass <= balance.mass);
    assert!(physics.sync(&rocket, 2, bowshock_ui::units::UnitSystem::MM_G_S, false));
    // The only configuration's margin is the strip's.
    assert_eq!(physics.config_margin(rocket.active_config_id()), Some(balance.margin_cal));
    assert!(!physics.is_staged());
}

#[test]
fn a_live_interaction_defers_the_flight_to_its_release() {
    let mut physics = Physics::new();
    let rocket = finned();
    physics.sync(&rocket, 1, bowshock_ui::units::UnitSystem::MM_G_S, false);
    assert_eq!(physics.flight_for, Some(1));
    // A scrub changes the revision every frame: the balance follows, the flight waits.
    assert!(physics.sync(&rocket, 2, bowshock_ui::units::UnitSystem::MM_G_S, true));
    assert_eq!(physics.computed_for, Some((2, Phase::Full)));
    assert_eq!(physics.flight_for, Some(1));
    // The release (same revision, no longer live) flies once.
    assert!(physics.sync(&rocket, 2, bowshock_ui::units::UnitSystem::MM_G_S, false));
    assert_eq!(physics.flight_for, Some(2));
    assert!(!physics.sync(&rocket, 2, bowshock_ui::units::UnitSystem::MM_G_S, false));
}

#[test]
fn issues_are_the_warnings_that_are_not_ok_readings() {
    let mut physics = Physics::new();
    let mut rocket = finned();
    // The bare airframe is far over the default 3 cal scale; this test is about Ok readings, so widen the document's band.
    rocket.set_stability_bands(bowshock_model::StabilityBands { over: 20.0, ..Default::default() });
    physics.sync(&rocket, 1, bowshock_ui::units::UnitSystem::MM_G_S, false);
    // No motor and no recovery: warnings, but no errors; the stability reading is Ok and is not counted.
    assert!(physics.warnings().iter().any(|w| w.level == Level::Ok));
    assert!(physics.issues().count() >= 2 && physics.issues().all(|w| w.level != Level::Ok));
    assert_eq!(physics.worst(), Level::Warn);
}

/// An unstable rocket counts its stability error among the issues, on top of whatever the flight flags.
#[test]
fn an_unstable_margin_is_an_issue() {
    let mut physics = Physics::new();
    let mut rocket = crate::examples::load("hpr_l1_cert");
    physics.sync(&rocket, 1, bowshock_ui::units::UnitSystem::MM_G_S, false);
    let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).map(|r| r.id).unwrap();
    rocket.remove_radial(fins);
    physics.sync(&rocket, 2, bowshock_ui::units::UnitSystem::MM_G_S, false);
    let after: Vec<String> = physics.issues().filter(|w| w.level == Level::Err).map(|w| w.message.clone()).collect();
    assert!(after.iter().any(|m| m.starts_with("Unstable")), "{after:?}");
}

/// The example with its motor's delay set to 14 s, far from the flight's burnout-to-apogee time (the shipped example fires at 8 s).
/// The example with its charge fired far too late and its fins in 3.18 mm birch plywood, which flutters on the H128W: two issues.
fn late_example() -> Rocket {
    let mut r = crate::examples::load("hpr_l1_cert");
    let (id, mount) = (r.active_config_id(), r.motor_mounts()[0].id);
    r.set_motor_delay(id, mount, 14.0).unwrap();
    let fins = r.radials().iter().find(|p| p.kind.is_fin()).unwrap().id;
    r.set_material(fins, bowshock_model::MaterialId::BIRCH_PLYWOOD);
    r
}

fn messages(physics: &Physics) -> Vec<String> {
    physics.issues().map(|w| w.message.clone()).collect()
}

/// A check that is off is not among the issues, whether the health list or the flight raised it.
#[test]
fn a_disabled_check_is_not_an_issue() {
    use crate::checks::{Checks, Id};
    let units = bowshock_ui::units::UnitSystem::MM_G_S;
    let (mut physics, rocket) = (Physics::new(), late_example());
    physics.sync(&rocket, 1, units, false);
    let has = |physics: &Physics, text: &str| messages(physics).iter().any(|m| m.contains(text));
    assert!(has(&physics, "flutter") && has(&physics, "ejection delay"), "{:?}", messages(&physics));
    let before = physics.issues().count();
    let mut checks = Checks::default();
    checks.set_on(Id::Flutter, false);
    physics.set_checks(&checks);
    assert!(physics.sync(&rocket, 1, units, false), "the lists are made again for the same revision");
    assert!(!has(&physics, "flutter") && has(&physics, "ejection delay"), "{:?}", messages(&physics));
    checks.set_on(Id::EjectionDelay, false);
    physics.set_checks(&checks);
    physics.sync(&rocket, 1, units, false);
    assert!(!has(&physics, "ejection delay"));
    assert!(physics.issues().count() < before);
    // Switching it back on brings the issue back.
    checks.reset_all();
    physics.set_checks(&checks);
    physics.sync(&rocket, 1, units, false);
    assert_eq!(physics.issues().count(), before);
    // A health-list check goes the same way.
    let mut bare = crate::examples::load("hpr_l1_cert");
    let fins = bare.radials().iter().find(|r| r.kind.is_fin()).map(|r| r.id).unwrap();
    bare.remove_radial(fins);
    physics.sync(&bare, 2, units, false);
    assert!(has(&physics, "Unstable"));
    checks.set_on(Id::Stability, false);
    physics.set_checks(&checks);
    physics.sync(&bare, 2, units, false);
    assert!(!has(&physics, "Unstable") && !has(&physics, "Marginal"), "{:?}", messages(&physics));
}

/// A threshold changes the verdict: an ejection delay far off is fine under a wide tolerance, and a thrust-to-weight of 5 is
/// not under a minimum of 50.
#[test]
fn a_changed_threshold_changes_the_verdict() {
    use crate::checks::{Checks, Id};
    let units = bowshock_ui::units::UnitSystem::MM_G_S;
    let (mut physics, rocket) = (Physics::new(), late_example());
    physics.sync(&rocket, 1, units, false);
    let has = |physics: &Physics, text: &str| messages(physics).iter().any(|m| m.contains(text));
    assert!(has(&physics, "ejection delay") && !has(&physics, "Thrust/weight"));
    let mut checks = Checks::default();
    checks.set_value(Id::EjectionDelay, 100.0);
    checks.set_value(Id::ThrustToWeight, 500.0);
    physics.set_checks(&checks);
    physics.sync(&rocket, 1, units, false);
    assert!(!has(&physics, "ejection delay"), "{:?}", messages(&physics));
    assert!(has(&physics, "Thrust/weight"), "{:?}", messages(&physics));
    assert!(has(&physics, "min 500.0"), "the message names the threshold in force");
}

/// The checks that make a flight impossible stay on whatever the settings say.
#[test]
fn locked_checks_stay_among_the_issues() {
    use crate::checks::{Checks, Id};
    let (mut physics, rocket) = (Physics::new(), finned());
    let mut checks = Checks::default();
    for id in Id::ALL {
        checks.set_on(id, false);
    }
    physics.set_checks(&checks);
    physics.sync(&rocket, 1, bowshock_ui::units::UnitSystem::MM_G_S, false);
    assert_eq!(messages(&physics), ["No motor in the current configuration"]);
    let empty = Rocket::default();
    physics.sync(&empty, 2, bowshock_ui::units::UnitSystem::MM_G_S, false);
    assert_eq!(messages(&physics), ["Rocket has no parts"]);
}

const CUSTOM: &str = "; my own motor\nZ99 54 300 0 0.2 0.35 XX\n   0.1 100\n   1.0 80\n   2.0 0\n";

fn temp_dir(_tag: &str) -> PathBuf {
    tempfile::tempdir().unwrap().keep()
}

#[test]
fn imported_files_are_kept_and_reloaded_from_the_user_dir() {
    let dir = temp_dir("keep");
    let source = dir.join("Custom.eng");
    std::fs::write(&source, CUSTOM).unwrap();
    let store = dir.join("store");
    let mut db = MotorDb::bundled();
    let bundled = db.len();
    let (notice, changed) = import_files(&mut db, Some(&store), &[source]);
    assert_eq!(notice, "Loaded 1 motor from Custom.eng");
    assert!(changed);
    assert_eq!(db.len(), bundled + 1);
    assert!(store.join("Custom.eng").is_file());
    let mut next = MotorDb::bundled();
    load_dir(&mut next, &store);
    assert_eq!(next.len(), bundled + 1);
    assert_eq!(next.motors.last().unwrap().designation, "Z99");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cached_downloads_replace_the_catalogue_copy_and_load_first() {
    let store = temp_dir("cache");
    let mut db = MotorDb::bundled();
    let n = db.len();
    // A newer download of the catalogue's H128W, and a motor the catalogue does not have.
    let mut h = db.get("tc:5f4294d20002310000000083").unwrap().clone();
    h.thrustcurve.as_mut().unwrap().availability = "OOP".into();
    let mut new = h.clone();
    new.id = "tc:000000000000000000000001".into();
    new.designation = "H999X".into();
    bowshock_motors::save_cached(&store, &h, "2026-11-15").unwrap();
    bowshock_motors::save_cached(&store, &new, "2026-11-15").unwrap();
    let downloaded = load_dir(&mut db, &store);
    assert_eq!(downloaded.len(), 2);
    assert_eq!(db.len(), n + 1, "the cached H128W is not listed twice");
    assert!(db.get(&h.id).unwrap().thrustcurve.as_ref().unwrap().out_of_production());
    assert_eq!(db.find("H999X").unwrap().id, new.id);
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn downloaded_motors_are_tagged_and_flown() {
    let mut physics = Physics::new();
    let mut new = physics.motors().find("H128W").unwrap().clone();
    new.id = "tc:000000000000000000000002".into();
    new.designation = "H128W-NEW".into();
    let (index, note) = physics.add_downloaded(new);
    assert_eq!(note, None);
    assert_eq!(physics.motor_origin(index), MotorOrigin::Downloaded);
    assert_eq!(physics.motor_origin(physics.motors().position("tc:5f4294d20002310000000083").unwrap()), MotorOrigin::Catalogue);
    let mut db = MotorDb::default();
    import_eng(&mut db, "c.eng", CUSTOM).unwrap();
    physics.motors.upsert(db.motors.remove(0));
    assert_eq!(physics.motor_origin(physics.motors().len() - 1), MotorOrigin::File);
}

const RSE: &str = "<engine-database><engine-list><engine mfg=\"AeroTech\" code=\"I32N\" dia=\"38\" len=\"356\" initWt=\"647\" propWt=\"380.5\" delays=\"1000\">\
    <comments>from a post</comments><data><eng-data t=\"0\" f=\"0\" m=\"647\"/><eng-data t=\"0.055\" f=\"93.099\" m=\"645\"/><eng-data t=\"20.192\" f=\"0\" m=\"266.5\"/></data></engine></engine-list></engine-database>";

#[test]
fn rse_files_load_like_eng_files_and_are_kept_for_the_next_start() {
    let dir = temp_dir("rse");
    let source = dir.join("Curve.rse");
    std::fs::write(&source, RSE).unwrap();
    let store = dir.join("store");
    let mut db = MotorDb::bundled();
    let bundled = db.len();
    assert_eq!(import_files(&mut db, Some(&store), std::slice::from_ref(&source)), ("Loaded 1 motor from Curve.rse".to_string(), true));
    assert_eq!(db.len(), bundled + 1);
    assert_eq!(import_files(&mut db, None, &[source]), ("Loaded 0 motors from Curve.rse (1 already known)".to_string(), false));
    assert!(store.join("Curve.rse").is_file());
    let mut next = MotorDb::bundled();
    load_dir(&mut next, &store);
    assert_eq!(next.motors.last().unwrap().designation, "I32N");
    let bad = dir.join("Bad.rse");
    std::fs::write(&bad, "<engine code=\"Q1\" dia=\"1\" len=\"1\" initWt=\"1\" propWt=\"1\"><data/></engine>").unwrap();
    let (notice, changed) = import_files(&mut db, None, &[bad]);
    assert!(!changed);
    assert!(notice.starts_with("Bad.rse · ") && notice.contains("Q1"), "{notice}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn embedded_curves_are_user_motors_kept_as_eng_files_that_keep_their_id() {
    let store = temp_dir("embedded");
    let env = crate::env::Env { motors_dir: Some(store.clone()), ..crate::env::Env::for_tests() };
    let mut physics = Physics::from_env(&env);
    let curve = bowshock_motors::parse_rse(RSE).unwrap().remove(0);
    let j33n = curve.renamed("J33N", "AeroTech");
    let j34n = curve.renamed("J34N", "Kuhns");
    assert_ne!(j33n.id, j34n.id, "one curve under two names is two motors");
    assert!(j33n.id.starts_with(FILE_ID_PREFIX));
    for m in [&j33n, &j34n] {
        assert_eq!(physics.add_embedded(m.clone()), None);
        let index = physics.motors().position(&m.id).unwrap();
        assert_eq!(physics.motor_origin(index), MotorOrigin::File);
    }
    // The next session finds both by id, with the same data.
    let next = Physics::from_env(&env);
    for m in [&j33n, &j34n] {
        let found = next.motors().get(&m.id).unwrap_or_else(|| panic!("{} was not kept", m.designation));
        assert_eq!((found.designation.as_str(), found.manufacturer.as_str()), (m.designation.as_str(), m.manufacturer.as_str()));
        assert_eq!(found.points, m.points);
        assert_eq!(found.delays, m.delays);
        assert!((found.total_mass - m.total_mass).abs() < 1e-9 && (found.propellant_mass - m.propellant_mass).abs() < 1e-9);
    }
    // A name that cannot be a file name is reported, and the motor still flies this session.
    let odd = curve.renamed("J 33/N", "AeroTech");
    assert!(physics.add_embedded(odd.clone()).is_some());
    assert!(physics.motors().get(&odd.id).is_some());
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn adopting_carried_motors_adds_keeps_or_renames() {
    let mut physics = Physics::from_env(&crate::env::Env::for_tests());
    let eng = |name: &str, thrust: &str| {
        bowshock_motors::parse_eng(&format!("{name} 29 194 14 0.09408 0.2016 AT\n0.024 102.4\n0.5 {thrust}\n1.29 0\n")).unwrap().remove(0)
    };
    let mut own = eng("ZZ99", "180");
    own.id = "eng:own".into();
    let mut rocket = crate::examples::load("hpr_l1_cert");
    let copy = |m: &Motor| bowshock_model::Carried { motors: vec![from_model::motor_copy(m)], products: Vec::new() };

    // Missing: added, no notice.
    rocket.set_carried(copy(&own));
    assert!(physics.motors().get("eng:own").is_none());
    assert!(physics.adopt_motor_copies(&mut rocket).is_empty());
    assert_eq!(physics.motors().get("eng:own").map(|m| m.content_hash()), Some(own.content_hash()));

    // Identical: nothing changes.
    let len = physics.motors().len();
    assert!(physics.adopt_motor_copies(&mut rocket).is_empty());
    assert_eq!(physics.motors().len(), len);

    // Different under the same id: renamed, refs rewritten, one notice.
    let other = eng("ZZ99", "200");
    let mut changed = other.clone();
    changed.id = "eng:own".into();
    let mount = rocket.motor_mounts()[0].id;
    rocket.set_motor(rocket.active_config_id(), mount, Some(from_model::motor_ref(&changed))).unwrap();
    rocket.set_carried(copy(&changed));
    let notices = physics.adopt_motor_copies(&mut rocket);
    assert_eq!(notices.len(), 1);
    assert!(notices[0].starts_with("ZZ99: this rocket keeps its own thrust curve"));
    assert!(physics.motors().get(&other.file_id()).is_some());
    assert!(physics.motors().get("eng:own").is_some_and(|m| m.content_hash() == own.content_hash()));
    assert!(rocket.motor_refs().iter().all(|r| r.id != "eng:own"));
    assert_eq!(rocket.carried().motors[0].id, other.file_id());
}

#[test]
fn duplicates_are_skipped_and_reported() {
    let mut db = MotorDb::bundled();
    let before = db.len();
    assert_eq!(import_eng(&mut db, "a.eng", CUSTOM), Ok((1, 0)));
    assert_eq!(import_eng(&mut db, "a.eng", CUSTOM), Ok((0, 1)));
    // ThrustCurve's H128W certification file is the catalogue's H128W.
    let h128w = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../bowshock-motors/tests/fixtures/aerotech_h128w.eng")).unwrap();
    assert_eq!(import_eng(&mut db, "h.eng", &h128w), Ok((0, 1)));
    // A different curve under the same designation and maker is another motor, not a duplicate.
    let other = h128w.replace("102.423", "99.0");
    assert_eq!(import_eng(&mut db, "h2.eng", &other), Ok((1, 0)));
    assert_eq!(db.motors.iter().filter(|m| m.designation == "H128W" && m.manufacturer == "AeroTech").count(), 2);
    assert_eq!(db.len(), before + 2);
}

#[test]
fn a_parse_error_names_the_file_and_line() {
    let mut db = MotorDb::bundled();
    let before = db.len();
    let e = import_eng(&mut db, "Broken.eng", "; c\nZ1 54 300\n 0.1 5\n").unwrap_err();
    assert!(e.starts_with("Broken.eng · line 2: "), "{e}");
    assert_eq!(db.len(), before);
}

#[test]
fn sim_warnings_appear_in_issues_and_deduplicate_against_static_warnings() {
    let mut physics = Physics::new();
    let rocket = finned();
    physics.sync(&rocket, 1, bowshock_ui::units::UnitSystem::MM_G_S, false);
    let existing = physics.issues().next().unwrap().clone();
    let extra = Warning { level: Level::Warn, message: "Rail exit speed 12.0 m/s, below 15 m/s minimum".into(), part: None, target: None, check: None };
    physics.set_sim_warnings(vec![existing.clone(), extra.clone()]);
    assert_eq!(physics.issues().filter(|w| w.message == existing.message).count(), 1);
    assert!(physics.issues().any(|w| w.message == extra.message));
    physics.set_sim_warnings(Vec::new());
    assert!(!physics.issues().any(|w| w.message == extra.message));
}
