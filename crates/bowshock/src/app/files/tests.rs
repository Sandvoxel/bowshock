//! Opening, saving and the shipped example files.

use super::*;
use bowshock_build::drag::Drags;
use bowshock_model::Bulkhead;

/// Opening an `.ork` imports it as a new untitled document and says so in the status strip.
#[test]
fn opening_an_ork_imports_it_as_an_untitled_document() {
    let ork = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bowshock-model/tests/data/mini_two_stage.ork");
    let mut ctx = Ctx::new();
    open(&mut BuildCtx::new(&mut ctx, &mut Drags::default()), &ork);
    assert_eq!(ctx.doc.rocket().name, "Mini two-stage (imported)");
    assert_eq!(ctx.doc.title(), "Mini two-stage (imported)");
    assert!(ctx.doc.path().is_none(), "an import has no .bowshock path until it is saved");
    assert!(!ctx.doc.is_dirty());
    assert_eq!(ctx.doc.rocket().configurations().len(), 2);
    let notice = ctx.notice.as_ref().map(|n| n.0.clone()).unwrap_or_default();
    assert!(notice.starts_with("Imported from OpenRocket"), "{notice}");
    // A file that is not an OpenRocket design is reported, and the document is kept.
    let bad = std::env::temp_dir().join(format!("bowshock-bad-{}.ork", std::process::id()));
    std::fs::write(&bad, "nope").unwrap();
    open(&mut BuildCtx::new(&mut ctx, &mut Drags::default()), &bad);
    std::fs::remove_file(&bad).ok();
    assert_eq!(ctx.doc.rocket().name, "Mini two-stage (imported)");
    assert!(ctx.file_error.as_deref().is_some_and(|e| e.starts_with("Could not import")));
}
use bowshock_model::{DeployEvent, Deployment, InternalKind, MassRole, MaterialId, NoseShape, PartKind, RadialKind};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::{self, Level, Phase};

/// The example rocket, built through the model API: the kit's `hpr_l1_cert`, a 76.2 mm high-power rocket on an H128W.
fn build_example() -> Rocket {
    let mut r = Rocket::default();
    r.name = "hpr_l1_cert".to_string();
    r.designer = "Bowshock".to_string();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.9134, diameter: 0.0762 }).unwrap();
    r.set_name(tube, Some("Body tube".to_string()));

    // Three trapezoidal fins of 1/8 in G10 fiberglass (plywood that thin would flutter on the H128W) flush with the aft end of
    // the airframe, a pair of rail buttons.
    let fins = RadialKind::FinSet { root_chord: 0.120, tip_chord: 0.050, span: 0.0762, sweep: 0.060, thickness: 0.00318 };
    let fin_set = r.attach_radial(tube, 0.9134 - 0.120, 0.0, 3, fins).unwrap();
    r.set_material(fin_set, MaterialId::FIBERGLASS);
    let button = RadialKind::RailButton { height: 0.008, diameter: 0.011 };
    r.attach_radial(tube, 0.380, 0.0, 1, button.clone()).unwrap();
    r.attach_radial(tube, 0.620, 0.0, 1, button).unwrap();

    // The 38 mm motor mount with a centering ring at each end.
    let mount = r
        .attach_internal(tube, 0.5734, InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.340, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let ring = InternalKind::Bulkhead(Bulkhead::new(0.006));
    r.attach_internal(tube, 0.5734, ring.clone()).unwrap();
    r.attach_internal(tube, 0.9134 - 0.006, ring).unwrap();

    // Recovery: a 36 in chute on the ejection charge, shock cord, an altimeter and ballast in the bay.
    let chute = InternalKind::Parachute {
        diameter: 0.9144,
        cd: 0.8,
        line_count: 6,
        line_length: 0.9144,
        line_material: MaterialId::BRAIDED_NYLON_2MM,
        packed_length: 0.200,
        packed_diameter: None,
        deploy: Deployment { event: DeployEvent::Ejection, delay: 0.0 },
    };
    r.attach_internal(tube, 0.250, chute).unwrap();
    r.attach_internal(tube, 0.150, InternalKind::ShockCord { length: 2.0, packed_length: 0.080 }).unwrap();
    r.attach_internal(tube, 0.470, InternalKind::MassComponent { mass: 0.045, length: 0.060, diameter: Some(0.030), role: MassRole::Altimeter }).unwrap();
    r.attach_internal(tube, 0.020, InternalKind::MassComponent { mass: 0.120, length: 0.040, diameter: None, role: MassRole::Ballast }).unwrap();

    // Configuration H128W (named after its motor).
    let db = MotorDb::bundled();
    let motor = db.find("H128W").expect("H128W is bundled");
    let id = r.active_config_id();
    r.set_motor(id, mount, Some(bowshock_model::MotorRef::new(motor.designation.clone(), motor.manufacturer.clone()))).unwrap();
    // Supplied with a 10 s delay (the longest listed) and drilled to 8 s, near the flight's optimum.
    r.set_motor_shipped(id, mount, motor.shipped_delay()).unwrap();
    r.set_motor_delay(id, mount, 8.0).unwrap();
    // Second configuration for the Bigger motor flight: AeroTech I284W in the same 38 mm mount.
    let bigger = r.add_configuration("I284W");
    let i284 = db.find("I284W").expect("I284W is bundled");
    r.set_motor(bigger, mount, Some(bowshock_model::MotorRef::new(i284.designation.clone(), i284.manufacturer.clone()))).unwrap();
    r.set_motor_shipped(bigger, mount, i284.shipped_delay()).unwrap();
    r.set_motor_delay(bigger, mount, 10.0).unwrap();
    // The kit's four flights (Nominal, Windy, Hot day, Bigger motor) ship with the example; a new document has only Nominal.
    r.set_flights(bowshock_model::example_flights(Some(bigger)));
    r
}

/// A 4" rocket with one motor mount ringing three 29 mm tubes with the same motor: the fixture of `scripts/cluster.drive`.
/// Regenerate: `BOWSHOCK_WRITE_CLUSTER=crates/bowshock/scripts/fixtures/cluster.bowshock cargo test -p bowshock --bin bowshock -- --ignored write_the_cluster_fixture`.
#[test]
#[ignore = "writes a fixture for screenshots"]
fn write_the_cluster_fixture() {
    let Some(path) = std::env::var_os("BOWSHOCK_WRITE_CLUSTER") else { return };
    let mut r = Rocket::default();
    r.name = "Cluster of three".to_string();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.35, diameter: 0.1016, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 1.0, diameter: 0.1016 }).unwrap();
    r.set_name(tube, Some("Airframe".to_string()));
    let fins =
        r.attach_radial(tube, 1.0 - 0.2, 0.0, 3, RadialKind::FinSet { root_chord: 0.2, tip_chord: 0.08, span: 0.14, sweep: 0.12, thickness: 0.004 }).unwrap();
    r.set_material(fins, MaterialId::FIBERGLASS);
    let mount = r
        .attach_internal(tube, 0.6, InternalKind::InnerTube { outer_diameter: 0.0315, thickness: 0.0015, length: 0.4, motor_mount: true, overhang: 0.0 })
        .unwrap();
    r.set_name(mount, Some("Cluster mount".to_string()));
    assert!(r.set_cluster(mount, Some(bowshock_model::MotorCluster::new(bowshock_model::ClusterLayout::Ring, 3))));
    r.attach_internal(tube, 0.05, InternalKind::MassComponent { mass: 0.45, length: 0.08, diameter: None, role: MassRole::Ballast }).unwrap();
    let chute = InternalKind::Parachute {
        diameter: 0.9,
        cd: 0.8,
        line_count: 6,
        line_length: 0.9,
        line_material: MaterialId::BRAIDED_NYLON_2MM,
        packed_length: 0.15,
        packed_diameter: None,
        deploy: Deployment { event: DeployEvent::Apogee, delay: 1.0 },
    };
    r.attach_internal(tube, 0.2, chute).unwrap();
    let ring = InternalKind::Bulkhead(bowshock_model::Bulkhead::new(0.006));
    r.attach_internal(tube, 0.6, ring.clone()).unwrap();
    r.attach_internal(tube, 0.99 - 0.006, ring).unwrap();
    let db = MotorDb::bundled();
    let motor = db
        .motors
        .iter()
        .find(|m| (m.diameter - 0.029).abs() < 5e-4 && m.designation.starts_with('G') && m.length < 0.4 && !m.delays.is_empty())
        .expect("a 29 mm G motor is bundled");
    let config = r.active_config_id();
    r.set_motor(config, mount, Some(bowshock_model::MotorRef::new(motor.designation.clone(), motor.manufacturer.clone()))).unwrap();
    r.set_motor_delay(config, mount, motor.delays[motor.delays.len() / 2]).unwrap();
    std::fs::write(path, r.to_bytes()).unwrap();
}

/// Writes a dual-deploy rocket for screenshots of the recovery plan: `BOWSHOCK_WRITE_DUAL=/tmp/dual.bowshock cargo test -p
/// bowshock --bin bowshock -- --ignored write_the_dual_deploy_fixture`.
#[test]
#[ignore = "writes a fixture for screenshots"]
fn write_the_dual_deploy_fixture() {
    let Some(path) = std::env::var_os("BOWSHOCK_WRITE_DUAL") else { return };
    let mut r = Rocket::default();
    r.name = "dual_deploy".to_string();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let main_bay = r.insert(1, PartKind::BodyTube { length: 0.40, diameter: 0.0762 }).unwrap();
    let av_bay = r.insert(2, PartKind::BodyTube { length: 0.25, diameter: 0.0762 }).unwrap();
    let booster = r.insert(3, PartKind::BodyTube { length: 0.65, diameter: 0.0762 }).unwrap();
    r.set_name(main_bay, Some("Main bay".to_string()));
    r.set_name(av_bay, Some("Av bay".to_string()));
    r.set_name(booster, Some("Booster".to_string()));
    let fins = RadialKind::FinSet { root_chord: 0.120, tip_chord: 0.050, span: 0.0762, sweep: 0.060, thickness: 0.00318 };
    r.attach_radial(booster, 0.65 - 0.120, 0.0, 3, fins).unwrap();
    let mount = r
        .attach_internal(booster, 0.30, InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.340, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let chute = |d: f64, event: DeployEvent| InternalKind::Parachute {
        diameter: d,
        cd: 0.8,
        line_count: 6,
        line_length: d,
        line_material: MaterialId::BRAIDED_NYLON_2MM,
        packed_length: 0.15,
        packed_diameter: None,
        deploy: Deployment { event, delay: 0.0 },
    };
    let main = r.attach_internal(main_bay, 0.04, chute(0.9144, DeployEvent::Altitude(152.4))).unwrap();
    let drogue = r.attach_internal(booster, 0.04, chute(0.3, DeployEvent::Apogee)).unwrap();
    r.set_name(main, Some("Main".to_string()));
    r.set_name(drogue, Some("Drogue".to_string()));
    r.attach_internal(main_bay, 0.22, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
    r.attach_internal(booster, 0.22, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
    r.attach_internal(av_bay, 0.10, InternalKind::MassComponent { mass: 0.06, length: 0.07, diameter: Some(0.03), role: MassRole::Altimeter }).unwrap();
    // The av bay: a coupler through the main bay | av bay joint and the altimeter make it an avionics bay, pinned to both
    // bays, so the main comes out between the main bay and the av bay and the drogue between the av bay and the booster.
    let coupler = r.attach_internal(av_bay, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
    r.move_internal(coupler, av_bay, -0.1).unwrap();
    let id = r.active_config_id();
    r.set_motor(id, mount, Some(bowshock_model::MotorRef::new("H128W", "AeroTech"))).unwrap();
    r.set_motor_shipped(id, mount, Some(10.0)).unwrap();
    r.set_motor_delay(id, mount, 8.0).unwrap();
    std::fs::write(&path, r.to_bytes()).unwrap();
    // The loose variant: the main chosen to come out of the nose joint and no cord in the main bay, so the nose comes down
    // untethered.
    assert!(r.set_device_joint(main, bowshock_model::JointChoice::Joint(main_bay)));
    let cord = r.internals().iter().find(|p| p.parent == main_bay && matches!(p.kind, InternalKind::ShockCord { .. })).map(|p| p.id).unwrap();
    r.remove_internal(cord);
    let mut loose = std::path::PathBuf::from(path);
    loose.set_file_name("dual_loose.bowshock");
    std::fs::write(&loose, r.to_bytes()).unwrap();
    // The split variant: the nose comes down on its own under the main (it hangs from the nose), the rest on the drogue.
    let nose = r.parts()[0].id;
    assert!(r.set_device_hangs_from(main, Some(nose)));
    loose.set_file_name("dual_split.bowshock");
    std::fs::write(loose, r.to_bytes()).unwrap();
}

/// The example with its motor mount 40 mm out of the back of its tube (`aft.bowshock`) and 80 mm out of the front (`fore.bowshock`), for screenshots.
/// Regenerate: `BOWSHOCK_WRITE_OVERHANG=/tmp/overhang cargo test -p bowshock --bin bowshock -- --ignored write_the_overhanging_mount_fixtures`.
#[test]
#[ignore = "writes fixtures for screenshots"]
fn write_the_overhanging_mount_fixtures() {
    let Some(dir) = std::env::var_os("BOWSHOCK_WRITE_OVERHANG").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&dir).unwrap();
    for (name, offset) in [("aft", 0.5734 + 0.04), ("fore", -0.08)] {
        let mut r = build_example();
        let mount = r.motor_mounts()[0];
        r.move_internal(mount.id, mount.parent, offset).unwrap();
        let (_, tube_aft) = r.part_span(mount.parent).unwrap();
        let (fore, aft) = r.part_span(mount.id).unwrap();
        assert!(if name == "aft" { (aft - tube_aft - 0.04).abs() < 1e-9 } else { fore < r.stations()[1] - 0.079 }, "{name}: {fore}..{aft}");
        std::fs::write(dir.join(format!("{name}.bowshock")), r.to_bytes()).unwrap();
    }
}

/// A saved 0 s delay in a motor that lists no delays came from the old picker and means plugged; a motor that lists delays
/// keeps its 0 s. Opening a file applies this and leaves the document unsaved-clean.
#[test]
fn opening_a_file_plugs_a_zero_delay_on_a_motor_with_no_delays() {
    let mut ctx = Ctx::new();
    let db = MotorDb::bundled();
    let plugged_only = db.motors.iter().find(|m| m.delays.is_empty()).expect("a plugged-only motor").clone();
    let with_delays = db.find("H128W").unwrap().clone();
    let mut r = Rocket::default();
    let tube = r.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let mount = |r: &mut Rocket, at: f64| {
        r.attach_internal(tube, at, InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.1, motor_mount: true, overhang: 0.0 }).unwrap()
    };
    let (a, b) = (mount(&mut r, 0.1), mount(&mut r, 0.3));
    let id = r.active_config_id();
    for (m, motor) in [(a, &plugged_only), (b, &with_delays)] {
        r.set_motor(id, m, Some(bowshock_model::MotorRef::new(motor.designation.clone(), motor.manufacturer.clone()))).unwrap();
        r.set_motor_delay(id, m, 0.0).unwrap();
    }
    let path = std::env::temp_dir().join(format!("bowshock-plug-{}.bowshock", std::process::id()));
    std::fs::write(&path, r.to_bytes()).unwrap();
    open(&mut BuildCtx::new(&mut ctx, &mut Drags::default()), &path);
    std::fs::remove_file(&path).ok();
    let slot = |m| ctx.doc.rocket().active_configuration().slot(m).unwrap().delay;
    assert!(slot(a).is_infinite(), "no delays listed: the 0 s was the old picker's, so plugged");
    assert_eq!(slot(b), 0.0, "a motor that lists delays keeps its 0 s");
    assert!(!ctx.doc.is_dirty());
}

/// A file carries the motors it flies: opened where the motor database lacks one, the carried copy flies.
#[test]
fn a_file_flies_the_motor_it_carries_when_the_database_lacks_it() {
    let mut rocket = build_example();
    let mut motor = MotorDb::bundled().find("H128W").unwrap().clone();
    motor.designation = "Z128Q".to_string();
    motor.manufacturer = "Nowhere Motors".to_string();
    motor.id = "eng:carried-only-test".to_string();
    let reference = from_model::motor_ref(&motor);
    let config = rocket.active_config_id();
    let mount = rocket.motor_mounts()[0].id;
    rocket.set_motor(config, mount, Some(reference.clone())).unwrap();
    rocket.set_carried(bowshock_model::Carried { motors: vec![from_model::motor_copy(&motor)], products: Vec::new() });
    let path = std::env::temp_dir().join(format!("bowshock-carried-{}.bowshock", std::process::id()));
    std::fs::write(&path, rocket.to_bytes()).unwrap();
    let mut ctx = Ctx::new();
    assert!(find_motor(ctx.physics.motors(), &reference).is_none(), "the database does not have it");
    open(&mut BuildCtx::new(&mut ctx, &mut Drags::default()), &path);
    std::fs::remove_file(&path).ok();
    assert_eq!(ctx.doc.rocket().active_configuration().slot(mount).unwrap().motor.as_ref(), Some(&reference));
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.settings.units, false);
    assert!(!ctx.physics.warnings().iter().any(|w| w.message.contains("not in the motor database")), "{:?}", ctx.physics.warnings());
    assert!(super::super::motor_fetch::missing(ctx.doc.rocket(), ctx.physics.motors()).is_empty());
}

/// Keeps `assets/examples/hpr_l1_cert.bowshock` in step with [`build_example`] and the model's save format. Regenerate it
/// with `BOWSHOCK_WRITE_EXAMPLE=1 cargo test -p bowshock example_is_current`.
#[test]
fn example_is_current() {
    let built = build_example();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/examples/hpr_l1_cert.bowshock");
    if std::env::var_os("BOWSHOCK_WRITE_EXAMPLE").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, built.to_bytes()).unwrap();
    }
    let shipped = Rocket::from_bytes(EXAMPLE).expect("the shipped example loads");
    assert_eq!(shipped, built, "assets/examples/hpr_l1_cert.bowshock is stale: regenerate it (see this test's docs)");
}

#[test]
fn the_example_is_the_kits_rocket_and_flies_stable() {
    let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
    assert!((rocket.length() - 1.142).abs() < 1e-9 && rocket.reference_diameter() == Some(0.0762));
    let db = MotorDb::bundled();
    let balance = from_model::balance(&rocket, &db, Phase::Full, 0.3, 0.0, true).unwrap();
    // A well-built 3-fin rocket on this motor: stable between 1 and 6 calibers, no errors.
    assert!(balance.margin_cal > 1.0 && balance.margin_cal < 6.0, "margin {}", balance.margin_cal);
    let warnings = from_model::warnings(&rocket, &db, &balance);
    assert!(warnings.iter().all(|w| w.level != Level::Err), "{warnings:?}");
}

/// The two-stage example (the kit's `two_stage`): an I284W booster under an H128W sustainer, separating at the joint behind
/// the sustainer's motor.
fn build_two_stage() -> Rocket {
    let mut r = Rocket::default();
    r.name = "two_stage".to_string();
    r.designer = "Bowshock".to_string();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let sustainer = r.insert(1, PartKind::BodyTube { length: 0.642, diameter: 0.0762 }).unwrap();
    let booster = r.insert(2, PartKind::BodyTube { length: 0.530, diameter: 0.0762 }).unwrap();
    r.set_name(sustainer, Some("Sustainer tube".to_string()));
    r.set_name(booster, Some("Booster tube".to_string()));
    // Fiberglass fins, 4.8 mm: the sustainer passes Mach 1 and plywood of 3.2 mm would flutter. The booster's larger set keeps the
    // full stack's margin above 1 caliber.
    let upper_fins = r
        .attach_radial(
            sustainer,
            0.642 - 0.120,
            0.0,
            3,
            RadialKind::FinSet { root_chord: 0.120, tip_chord: 0.050, span: 0.0762, sweep: 0.060, thickness: 0.0048 },
        )
        .unwrap();
    let lower_fins = r
        .attach_radial(booster, 0.530 - 0.150, 0.0, 4, RadialKind::FinSet { root_chord: 0.150, tip_chord: 0.060, span: 0.100, sweep: 0.080, thickness: 0.0048 })
        .unwrap();
    r.set_material(upper_fins, MaterialId::FIBERGLASS);
    r.set_material(lower_fins, MaterialId::FIBERGLASS);
    let mount_kind = InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.340, motor_mount: true, overhang: 0.0 };
    let upper = r.attach_internal(sustainer, 0.302, mount_kind.clone()).unwrap();
    let lower = r.attach_internal(booster, 0.190, mount_kind).unwrap();
    let ring = InternalKind::Bulkhead(Bulkhead::new(0.006));
    for (tube, offsets) in [(sustainer, [0.302, 0.636]), (booster, [0.190, 0.524])] {
        for offset in offsets {
            r.attach_internal(tube, offset, ring.clone()).unwrap();
        }
    }
    r.attach_internal(
        sustainer,
        0.080,
        InternalKind::Parachute {
            diameter: 0.762,
            cd: 0.8,
            line_count: 6,
            line_length: 0.762,
            line_material: MaterialId::BRAIDED_NYLON_2MM,
            packed_length: 0.180,
            packed_diameter: None,
            deploy: Deployment { event: DeployEvent::Ejection, delay: 0.0 },
        },
    )
    .unwrap();
    r.attach_internal(sustainer, 0.020, InternalKind::MassComponent { mass: 0.045, length: 0.040, diameter: Some(0.030), role: MassRole::Altimeter }).unwrap();
    // Nose ballast: brings the full stack's margin above 1 caliber with the booster's fins.
    r.attach_internal(sustainer, 0.005, InternalKind::MassComponent { mass: 0.180, length: 0.030, diameter: None, role: MassRole::Ballast }).unwrap();
    let db = MotorDb::bundled();
    let id = r.active_config_id();
    for (mount, name) in [(upper, "H128W"), (lower, "I284W")] {
        let motor = db.find(name).expect("bundled");
        r.set_motor(id, mount, Some(bowshock_model::MotorRef::new(motor.designation.clone(), motor.manufacturer.clone()))).unwrap();
        // Supplied with the longest listed delay; the sustainer's is drilled to 8 s, the booster's charge is left at its 10 s.
        r.set_motor_shipped(id, mount, motor.shipped_delay()).unwrap();
        r.set_motor_delay(id, mount, if name == "H128W" { 8.0 } else { 10.0 }).unwrap();
    }
    r.set_flights(bowshock_model::example_flights(None));
    r
}

/// Keeps `assets/examples/two_stage.bowshock` in step with [`build_two_stage`] (regenerate like the first example) and checks
/// the model finds the separation behind the sustainer's motor.
#[test]
fn two_stage_example_is_current() {
    let built = build_two_stage();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/examples/two_stage.bowshock");
    if std::env::var_os("BOWSHOCK_WRITE_EXAMPLE").is_some() {
        std::fs::write(&path, built.to_bytes()).unwrap();
    }
    let shipped = Rocket::from_bytes(TWO_STAGE).expect("the shipped example loads");
    assert_eq!(shipped, built, "assets/examples/two_stage.bowshock is stale: regenerate it (see example_is_current)");
    let stages = shipped.stages();
    assert_eq!(stages.len(), 2);
    let separation = stages[0].separation.expect("a joint behind the sustainer's motor");
    assert!((separation.station - 0.8706).abs() < 1e-9);
}
