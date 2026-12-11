//! Internal parts, motors and clusters as drawn inside the airframe.

use super::*;

#[test]
fn internals_are_inside_the_shell_and_have_system_colours_and_caps() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    let mount = rocket
        .attach_internal(tube_id, 0.3, InternalKind::InnerTube { outer_diameter: 0.038, thickness: 0.002, length: 0.2, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let chute = rocket
        .attach_internal(
            tube_id,
            0.02,
            InternalKind::Parachute {
                diameter: 0.6,
                cd: 0.8,
                line_count: 6,
                line_length: 0.5,
                line_material: bowshock_model::MaterialId::BRAIDED_NYLON_3MM,
                packed_length: 0.12,
                packed_diameter: None,
                deploy: Default::default(),
            },
        )
        .unwrap();
    let mesh = Mesh::from_rocket(&rocket, Marks::default());
    assert!(mesh.inner.end > 0);
    let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
    assert!(inner.iter().any(|v| v.system == 2.0) && inner.iter().any(|v| v.system == 3.0));
    assert!(inner.iter().all(|v| Vec3::new(v.position[0], v.position[1], 0.0).length() <= 0.05 + 1e-6));
    // Propulsion caps are flat fills; the shell's wall caps are hatched.
    let caps = &mesh.vertices[mesh.caps.start as usize..mesh.caps.end as usize];
    assert!(caps.iter().any(|v| v.layer == LAYER_FILL && v.system == 2.0) && caps.iter().any(|v| v.layer == LAYER_CAP && v.system == 0.0));
    // The recovery gear sits in the exploded view's first row, the shell sections spread along the axis.
    assert!(mesh.part_bounds(chute).unwrap().explode.y < 0.0 && mesh.part_bounds(mount).unwrap().explode.y < 0.0);
    assert!(shell(&mesh).iter().any(|v| v.explode[2] != 0.0));
    assert_eq!(mesh.leaders.len(), 2);
}

#[test]
fn an_ejection_charge_is_a_recovery_canister_inside_its_parents_bore() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    let charge = rocket.attach_internal(tube_id, 0.1, InternalKind::EjectionCharge { setup: Default::default() }).unwrap();
    let mesh = Mesh::from_rocket(&rocket, Marks::default());
    let b = mesh.part_bounds(charge).expect("meshed");
    assert!(b.max.y > 0.0 && b.max.y <= 0.0081 && b.max.y < 0.05, "{b:?}");
    let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
    assert!(inner.iter().any(|v| v.system == 3.0));
    assert!(inner.iter().all(|v| Vec3::new(v.position[0], v.position[1], 0.0).length() <= 0.05 + 1e-6));
}

#[test]
fn a_coupler_is_skin_drawn_with_the_airframe() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    let coupler = rocket.attach_internal(tube_id, 0.1, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
    let mesh = Mesh::from_rocket(&rocket, Marks::default());
    let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
    assert!(inner.iter().all(|v| v.layer != LAYER_SKIN), "not among the internal solids");
    let skin: Vec<&GpuVertex> = shell(&mesh).iter().filter(|v| v.layer == LAYER_SKIN).collect();
    assert!(!skin.is_empty(), "with the airframe's surfaces, see-through in X-ray");
    // Its wall, its bore (material 2) like a tube's, and edge lines at its ends; inside the tube's bore, at its stations.
    assert!(skin.iter().any(|v| v.material == 2.0) && skin.iter().any(|v| v.edge[0] < 1e-6));
    let r = skin.iter().map(|v| Vec3::new(v.position[0], v.position[1], 0.0).length()).fold(0.0f32, f32::max);
    assert!(r < 0.05 - MIN_WALL + 1e-6, "{r}");
    let (b, (fore, aft)) = (mesh.part_bounds(coupler).unwrap(), rocket.part_span(coupler).unwrap());
    assert!((f64::from(b.min.z) - fore).abs() < 1e-4 && (f64::from(b.max.z) - aft).abs() < 1e-4, "{b:?} vs {fore}..{aft}");
    // Its cut faces are hatched wall, like the shell's.
    let caps = &mesh.vertices[mesh.caps.start as usize..mesh.caps.end as usize];
    assert!(caps.iter().all(|v| v.layer == LAYER_CAP));
}

#[test]
fn a_bay_coupler_adds_its_closure_discs_rods_and_hardware_and_is_bounded_with_them() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    let coupler = rocket.attach_internal(tube_id, 0.1, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
    let plain = Mesh::from_rocket(&rocket, Marks::default());
    let bore = rocket.resolved(coupler).unwrap().inner_diameter;
    assert!(rocket.set_bay(coupler, bowshock_model::Bay::default_for(bore)));
    let bay = Mesh::from_rocket(&rocket, Marks::default());
    // The coupler's own skin is untouched; the pieces are internal solids owned by the coupler.
    assert_eq!(shell(&bay).len(), shell(&plain).len());
    let inner = &bay.vertices[bay.inner.start as usize..bay.inner.end as usize];
    assert!(inner.len() > plain.inner.len(), "closures, rods and hardware are drawn");
    assert!(inner.iter().all(|v| v.layer == LAYER_INTERNAL));
    // Discs: the plug at the bore and the cap at the outer diameter, at both ends.
    let radius = |v: &GpuVertex| Vec3::new(v.position[0], v.position[1], 0.0).length();
    let (fore, aft) = rocket.part_span(coupler).unwrap();
    let (fore, aft) = (fore as f32, aft as f32);
    let at = |z: f32, r: f32| inner.iter().any(|v| (v.position[2] - z).abs() < 1e-4 && (radius(v) - r).abs() < 1e-4);
    let (plug, cap) = (bore as f32 / 2.0, rocket.resolved(coupler).unwrap().outer_diameter as f32 / 2.0 - 2.0 * INSET);
    assert!(at(fore + 0.00635, plug) && at(aft - 0.00635, plug), "plugs flush inside the ends");
    assert!(at(fore - 0.0032, cap) && at(aft + 0.0032, cap), "caps outside the ends");
    // Rods: two, on the circle at 0.6 of the bore radius, at angle 0 and pi, running past both caps.
    let rod_x = 0.6 * bore as f32 / 2.0;
    let rod: Vec<&GpuVertex> = inner.iter().filter(|v| (v.position[0].abs() - rod_x).abs() < 0.004 && v.position[1].abs() < 0.004).collect();
    assert!(rod.iter().any(|v| v.position[0] > 0.0) && rod.iter().any(|v| v.position[0] < 0.0), "a rod each side");
    assert!(rod.iter().any(|v| v.position[2] < fore - 0.0032) && rod.iter().any(|v| v.position[2] > aft + 0.0032), "past both caps");
    // The U-bolts stand outside the caps and are part of the coupler's bounds, which a plain coupler's are not.
    let b = bay.part_bounds(coupler).unwrap();
    assert!(b.min.z < fore - 0.0032 - 0.01 && b.max.z > aft + 0.0032 + 0.01, "{b:?}");
    let p = plain.part_bounds(coupler).unwrap();
    assert!((p.min.z - fore).abs() < 1e-4 && (p.max.z - aft).abs() < 1e-4);
    // The cutaway caps the discs.
    assert!(bay.caps.len() > plain.caps.len());
}

#[test]
fn a_stepped_bulkhead_draws_its_cap_and_a_ring_its_hole_and_a_bolt_off_the_axis() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    let coupler = rocket.attach_internal(tube_id, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
    rocket.move_internal(coupler, tube_id, 0.1).unwrap();
    let (_, c_aft) = rocket.part_span(coupler).unwrap();
    let disc = |hole, hardware| Bulkhead::new(0.006).with_hole(hole).with_hardware(hardware, Face::Aft);
    let t_station = rocket.part_station(tube_id).unwrap();
    let at = c_aft - 0.006 - t_station;
    // A solid disc in the coupler's aft end with an eyebolt: body, cap and bolt on the axis.
    let solid = rocket.attach_internal(tube_id, at, InternalKind::Bulkhead(disc(Hole::Solid, Hardware::Eyebolt))).unwrap();
    let mesh = Mesh::from_rocket(&rocket, Marks::default());
    let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
    let radius = |v: &GpuVertex| Vec3::new(v.position[0], v.position[1], 0.0).length();
    let c_aft = c_aft as f32;
    let cap_z = c_aft + 0.0032;
    assert!(inner.iter().any(|v| (v.position[2] - cap_z).abs() < 1e-4 && radius(v) > 0.04), "a cap against the outside of the coupler's end");
    let b = mesh.part_bounds(solid).unwrap();
    assert!(b.max.z > cap_z + 0.01, "the bolt stands past the cap and is bounded with the disc: {b:?}");
    assert!(inner.iter().filter(|v| v.position[2] > cap_z + 0.002).all(|v| v.position[0].abs() < 0.005), "on the axis");
    // The same as a ring: a hole through the disc and the cap, the bolt off to the side in the middle of the ring's width.
    let ring = Bulkhead::new(0.006).with_hole(Hole::Custom(0.03)).with_hardware(Hardware::Eyebolt, Face::Aft);
    assert!(rocket.set_internal_kind(solid, InternalKind::Bulkhead(ring)));
    let mesh = Mesh::from_rocket(&rocket, Marks::default());
    let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
    let size = rocket.resolved(solid).unwrap();
    let lift = ((size.outer_diameter + 0.03) / 4.0) as f32;
    assert!(inner.iter().any(|v| (v.position[2] - cap_z).abs() < 1e-4 && (radius(v) - 0.015).abs() < 1e-4), "the hole runs through the cap");
    let bolt: Vec<&GpuVertex> = inner.iter().filter(|v| v.position[2] > cap_z + 0.002).collect();
    assert!(!bolt.is_empty() && bolt.iter().all(|v| (v.position[0] - lift).abs() < 0.02), "off the axis");
    // No cap and no bolt for a plain disc away from the coupler.
    let plain = rocket.attach_internal(tube_id, 0.4, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Solid))).unwrap();
    let mesh = Mesh::from_rocket(&rocket, Marks::default());
    let b = mesh.part_bounds(plain).unwrap();
    let z = rocket.part_station(plain).unwrap() as f32;
    assert!((b.min.z - z).abs() < 1e-4 && (b.max.z - (z + 0.006)).abs() < 1e-4, "{b:?}");
}

#[test]
fn a_cup_draws_its_sides_around_the_mount_and_its_bolt_through_the_disc_into_it() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    let mount = InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 };
    rocket.attach_internal(tube_id, 0.3, mount).unwrap();
    let t = 0.006_f32;
    let cup = rocket
        .attach_internal(tube_id, 0.3 - f64::from(t), InternalKind::Bulkhead(Bulkhead::new(f64::from(t)).with_hardware(Hardware::Eyebolt, Face::Aft)))
        .unwrap();
    let z = rocket.part_station(cup).unwrap() as f32;
    let wall = rocket.bulkhead_pieces(cup)[1];
    let radius = |v: &GpuVertex| Vec3::new(v.position[0], v.position[1], 0.0).length();
    let mesh = Mesh::from_rocket(&rocket, Marks::default());
    let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
    // The sides run from the bore in to the mount's outer diameter, for a mount diameter's depth aft of the disc, and are bounded
    // with the disc: the eyebolt's eye is out the fore face, its shaft inside the mount.
    let inside = |v: &&GpuVertex| v.position[2] >= z + t && v.position[2] <= z + t + wall.length() as f32 + 1e-4;
    let sides: Vec<&GpuVertex> = inner.iter().filter(inside).filter(|v| radius(v) > 0.04).collect();
    assert!(!sides.is_empty() && sides.iter().all(|v| radius(v) < 0.05), "the sides' outer wall lies in the bore, aft of the disc");
    assert!(inner.iter().filter(inside).any(|v| radius(v) > 0.0268 && radius(v) < 0.0272), "against the mount's outer diameter");
    let b = mesh.part_bounds(cup).unwrap();
    assert!((b.max.z - (z + t + wall.length() as f32)).abs() < 1e-3, "the sides are part of the cup: {b:?}");
    let eye = rocket.bulkhead_pieces(cup)[2];
    assert!(b.min.z < z - 0.005 && eye.fore < 0.0, "the eye stands out of the fore face");
    let reach = (rocket.cup_intrusion(cup) as f32).max(0.001);
    let shaft = inner.iter().filter(|v| v.position[2] > z + t + 0.5 * reach && radius(v) < 0.01 && v.position[2] < z + t + reach + 1e-3);
    assert!(shaft.count() > 0, "the shaft reaches aft of the disc into the mount's bore");
    // Off, it is a plain disc again: nothing aft of it.
    let off = rocket.bulkhead(cup).unwrap().with_cup(bowshock_model::Cup::Off);
    assert!(rocket.set_internal_kind(cup, InternalKind::Bulkhead(off)));
    let plain = Mesh::from_rocket(&rocket, Marks::default());
    let loose = &plain.vertices[plain.inner.start as usize..plain.inner.end as usize];
    assert!(
        !loose.iter().filter(|v| v.position[2] > z + t + 0.001).any(|v| radius(v) > 0.04 && radius(v) < 0.05 && v.position[2] < z + t + 0.05),
        "no sides drawn"
    );
    assert!(mesh.caps.len() > plain.caps.len(), "the cutaway caps the sides");
}

#[test]
fn the_loaded_motor_fills_its_mount_and_sticks_out_by_the_overhang() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let mount = rocket
        .attach_internal(tube_id, 0.22, InternalKind::InnerTube { outer_diameter: 0.0545, thickness: 0.002, length: 0.28, motor_mount: true, overhang: 0.02 })
        .unwrap();
    let db = MotorDb::bundled();
    let motor = db.find("H128W").expect("bundled");
    let config = rocket.active_config_id();
    rocket.set_motor(config, mount, Some(bowshock_model::MotorRef::new("H128W", "AeroTech"))).unwrap();
    let with = Mesh::from_rocket(&rocket, Marks { motors: Some(&db), ..Marks::default() });
    let without = Mesh::from_rocket(&rocket, Marks::default());
    // Aft end: tube aft (0.2 + 0.22 + 0.28 = 0.70, flush with the airframe) plus the 20 mm overhang.
    assert!((with.max.z - 0.72).abs() < 1e-5 && (without.max.z - 0.70).abs() < 1e-5);
    let case = with.vertices.iter().filter(|v| v.system == 2.0 && v.layer == LAYER_INTERNAL).map(|v| v.position[2]).fold(f32::MAX, f32::min);
    assert!(case <= 0.72 - motor.length as f32 + 1e-5);
}

#[test]
fn a_cluster_draws_a_tube_and_a_motor_at_each_of_its_centres() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1016 }).unwrap();
    let mount = rocket
        .attach_internal(tube_id, 0.2, InternalKind::InnerTube { outer_diameter: 0.041, thickness: 0.0015, length: 0.28, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let db = MotorDb::bundled();
    let config = rocket.active_config_id();
    rocket.set_motor(config, mount, Some(bowshock_model::MotorRef::new("H128W", "AeroTech"))).unwrap();
    let drawn = |r: &Rocket| Mesh::from_rocket(r, Marks { motors: Some(&db), ..Marks::default() });
    let one = drawn(&rocket);
    rocket.set_cluster(mount, Some(bowshock_model::MotorCluster::new(bowshock_model::ClusterLayout::Ring, 3)));
    let three = drawn(&rocket);
    // three tubes and three motors: three times the triangles of each (the airframe's are the same)
    let count = |m: &Mesh, system: f32| m.vertices.iter().filter(|v| v.system == system && v.layer == LAYER_INTERNAL).count();
    // (a mount is a propulsion part, the same colour slot as the motor in it)
    assert_eq!(count(&three, 2.0), 3 * count(&one, 2.0), "tubes and motors");

    // the part spans the cluster: a ring of three touching 41 mm tubes is 41 / sqrt(3) from the axis, plus a radius
    let b = three.part_bounds(mount).unwrap();
    let reach = 0.041 / 3.0_f32.sqrt() + 0.0205;
    assert!((b.max.y - reach).abs() < 1e-4, "{b:?}");
    // the other two sit half that distance below the axis
    assert!((b.min.y + (0.041 / 3.0_f32.sqrt() / 2.0 + 0.0205)).abs() < 1e-4, "{b:?}");
    assert!(b.max.x > 0.02 && b.min.x < -0.02, "the tubes lie across the axis: {b:?}");
    // a cluster is picked as the cylinder that holds it
    let part = rocket.internal(mount).unwrap();
    match internal_shape(&rocket, part).unwrap() {
        InternalShape::Tube { outer, bore, .. } => assert!((outer - reach).abs() < 1e-4 && bore == 0.0),
        other => panic!("{other:?}"),
    }
    // the cutaway caps each tube where its wall crosses the cut plane (the default cut's planes run along Y: unturned, two of the three tubes
    // only touch it); turned, every tube and motor is cut, more caps than the one tube and motor have
    let capped = |m: &Mesh| m.vertices[m.caps.start as usize..m.caps.end as usize].iter().filter(|v| v.system == 2.0).count();
    assert_eq!(capped(&one), 24, "one tube and one motor, a quad (two triangles) at each side of the cut");
    rocket
        .set_cluster(mount, Some(bowshock_model::MotorCluster { rotation: 0.4, ..bowshock_model::MotorCluster::new(bowshock_model::ClusterLayout::Ring, 3) }));
    let turned = drawn(&rocket);
    assert!(capped(&turned) > capped(&three) && capped(&three) > 0, "{} {} {}", capped(&one), capped(&three), capped(&turned));
}

#[test]
fn a_ring_on_a_clustered_tube_is_drawn_with_a_hole_at_each_tube() {
    use bowshock_model::{Bulkhead, ClusterLayout, MotorCluster};
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1016 }).unwrap();
    let mount = rocket
        .attach_internal(tube_id, 0.2, InternalKind::InnerTube { outer_diameter: 0.0185, thickness: 0.001, length: 0.28, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let ring = rocket.attach_internal(tube_id, 0.3, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
    assert!(rocket.set_cluster(mount, Some(MotorCluster::new(ClusterLayout::Ring, 3))));
    let holes = rocket.ring_holes(ring);
    assert_eq!(holes.len(), 3);
    let mesh = Mesh::from_rocket(&rocket, Marks::default());
    let z = rocket.part_station(ring).unwrap() as f32;
    // The disc's faces: flat triangles in the ring's end planes; none lies over a hole, and the disc is not just the rim.
    let mut face_area = 0.0;
    for t in mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize].chunks(3) {
        let flat = t.iter().all(|v| v.normal[2].abs() > 0.99 && (v.position[2] - z).abs() < 1e-4);
        if !flat {
            continue;
        }
        let p = |i: usize| (t[i].position[0], t[i].position[1]);
        let c = ((p(0).0 + p(1).0 + p(2).0) / 3.0, (p(0).1 + p(1).1 + p(2).1) / 3.0);
        for &(x, y) in &holes {
            assert!((c.0 - x as f32).hypot(c.1 - y as f32) > 0.0088, "a face over the hole at ({x}, {y}): {c:?}");
        }
        face_area += ((p(1).0 - p(0).0) * (p(2).1 - p(0).1) - (p(2).0 - p(0).0) * (p(1).1 - p(0).1)).abs() / 2.0;
    }
    let od = rocket.resolved(ring).unwrap().outer_diameter as f32;
    let expected = std::f32::consts::PI * (od * od / 4.0 - 3.0 * 0.0185 * 0.0185 / 4.0);
    assert!((face_area - expected).abs() < expected * 0.05, "{face_area} vs {expected}");
}

#[test]
fn a_motor_mount_sticking_out_of_its_tube_is_drawn_beyond_it() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let mount = rocket
        .attach_internal(tube_id, 0.2, InternalKind::InnerTube { outer_diameter: 0.0545, thickness: 0.002, length: 0.28, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let (fore, aft) = (rocket.stations()[1], rocket.stations()[2]);
    let inside = Mesh::from_rocket(&rocket, Marks::default());
    assert!((f64::from(inside.part_bounds(mount).unwrap().max.z) - (fore + 0.48)).abs() < 1e-5);
    // Out of the back by 40 mm: the part's bounds, and the mesh's, reach 40 mm behind the airframe.
    rocket.move_internal(mount, tube_id, 0.5 - 0.28 + 0.04).unwrap();
    let out = Mesh::from_rocket(&rocket, Marks::default());
    let b = out.part_bounds(mount).unwrap();
    assert!((f64::from(b.max.z) - (aft + 0.04)).abs() < 1e-5 && f64::from(out.max.z) > aft + 0.039, "{b:?} {:?}", out.max);
    // Up out of the front by 60 mm, into the section ahead (the nose cone's base).
    rocket.move_internal(mount, tube_id, -0.06).unwrap();
    let up = Mesh::from_rocket(&rocket, Marks::default());
    assert!((f64::from(up.part_bounds(mount).unwrap().min.z) - (fore - 0.06)).abs() < 1e-5);
}
