//! Internal parts held inside the narrowest bore they reach.

use super::*;

/// The radius of the airframe's bore at station `z`: the narrowest of the body parts there (two meet at a joint).
fn bore_at(rocket: &Rocket, z: f32) -> f32 {
    let (mut a, mut narrowest) = (0.0f32, f32::INFINITY);
    for p in rocket.parts() {
        let b = a + p.kind.length() as f32;
        if z >= a - 1e-6 && z <= b + 1e-6 {
            narrowest = narrowest.min(p.kind.radius_at(f64::from(z - a)) as f32 - p.thickness as f32);
        }
        a = b;
    }
    narrowest
}

/// `(z, radius)` of each vertex of `mesh`'s internal solids that stands through the airframe's skin.
fn through_the_skin(rocket: &Rocket, mesh: &Mesh) -> Vec<(f32, f32)> {
    let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
    let length = rocket.length() as f32;
    inner
        .iter()
        .map(|v| (v.position[2], v.position[0].hypot(v.position[1])))
        .filter(|&(z, r)| (0.0..=length).contains(&z) && r > bore_at(rocket, z) + 1e-6)
        .collect()
}

/// The outer radius internal part `id` is drawn with.
fn drawn_outer(rocket: &Rocket, id: PartId) -> f32 {
    match internal_shape(rocket, rocket.internal(id).unwrap()) {
        Some(InternalShape::Tube { outer, .. }) => outer,
        other => panic!("a tube, not {other:?}"),
    }
}

#[test]
fn a_mount_hanging_into_a_narrower_body_part_is_held_inside_its_bore() {
    // A Ø0.1 tube, then a boattail down to Ø0.06; a mount as wide as the tube's bore.
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    rocket.insert(2, PartKind::Transition { length: 0.1, fore_diameter: 0.1, aft_diameter: 0.06 }).unwrap();
    let wide = rocket.inner_diameter_at(tube_id, 0.25).unwrap();
    let kind = InternalKind::InnerTube { outer_diameter: wide, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 };
    let mount = rocket.attach_internal(tube_id, 0.2, kind).unwrap();
    // Flush with the tube's aft end it fills the bore, a hair inside it.
    assert!(through_the_skin(&rocket, &Mesh::from_rocket(&rocket, Marks::default())).is_empty());
    assert!((drawn_outer(&rocket, mount) - (wide as f32 / 2.0 - INSET)).abs() < 1e-6);
    // 40 mm out of the back it is in the boattail, narrower there: held inside that neck, from end to end.
    rocket.move_internal(mount, tube_id, 0.24).unwrap();
    let neck = bore_at(&rocket, rocket.stations()[2] as f32 + 0.04);
    assert!(neck < wide as f32 / 2.0 - 0.003, "{neck}");
    assert_eq!(through_the_skin(&rocket, &Mesh::from_rocket(&rocket, Marks::default())), vec![]);
    assert!((drawn_outer(&rocket, mount) - (neck - INSET)).abs() < 1e-6, "{} {neck}", drawn_outer(&rocket, mount));
    // Back flush with the tube it only touches the boattail at a joint: it is the tube's.
    rocket.move_internal(mount, tube_id, 0.2).unwrap();
    assert!((drawn_outer(&rocket, mount) - (wide as f32 / 2.0 - INSET)).abs() < 1e-6);
}

#[test]
fn a_mount_running_up_into_the_nose_cone_is_held_inside_it() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    let wide = rocket.inner_diameter_at(tube_id, 0.25).unwrap();
    let kind = InternalKind::InnerTube { outer_diameter: wide, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 };
    let mount = rocket.attach_internal(tube_id, 0.0, kind).unwrap();
    // 80 mm up out of the front, into the nose cone, whose bore narrows towards its tip.
    rocket.move_internal(mount, tube_id, -0.08).unwrap();
    let neck = bore_at(&rocket, rocket.stations()[1] as f32 - 0.08);
    assert!(neck < wide as f32 / 2.0 - 0.003, "{neck}");
    assert_eq!(through_the_skin(&rocket, &Mesh::from_rocket(&rocket, Marks::default())), vec![]);
    assert!((drawn_outer(&rocket, mount) - (neck - INSET)).abs() < 1e-6, "{} {neck}", drawn_outer(&rocket, mount));
}

#[test]
fn a_mount_that_fits_every_body_part_it_reaches_is_drawn_as_wide_as_it_is() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    rocket.insert(2, PartKind::Transition { length: 0.1, fore_diameter: 0.1, aft_diameter: 0.06 }).unwrap();
    let kind = InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 };
    let mount = rocket.attach_internal(tube_id, 0.2, kind).unwrap();
    rocket.move_internal(mount, tube_id, 0.24).unwrap();
    assert!((drawn_outer(&rocket, mount) - 0.02).abs() < 1e-6);
}

#[test]
fn the_loaded_motor_stays_inside_a_mount_held_in_a_neck() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    // A steep boattail: the neck 40 mm in is narrower than the H128W (Ø38) the mount holds.
    rocket.insert(2, PartKind::Transition { length: 0.05, fore_diameter: 0.1, aft_diameter: 0.03 }).unwrap();
    let kind = InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 };
    let mount = rocket.attach_internal(tube_id, 0.2, kind).unwrap();
    rocket.move_internal(mount, tube_id, 0.24).unwrap();
    let db = MotorDb::bundled();
    let config = rocket.active_config_id();
    rocket.set_motor(config, mount, Some(bowshock_model::MotorRef::new("H128W", "AeroTech"))).unwrap();
    let mesh = Mesh::from_rocket(&rocket, Marks { motors: Some(&db), ..Marks::default() });
    assert_eq!(through_the_skin(&rocket, &mesh), vec![]);
    // The mount's end faces are its ring; the case is every other vertex of the propulsion solids.
    let (z0, z1) = rocket.part_span(mount).map(|(a, b)| (a as f32, b as f32)).unwrap();
    let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
    let radius = |v: &GpuVertex| v.position[0].hypot(v.position[1]);
    let at_end = |v: &&GpuVertex| (v.position[2] - z0).abs() < 1e-6 || (v.position[2] - z1).abs() < 1e-6;
    let wall_bore = inner.iter().filter(at_end).map(radius).fold(f32::MAX, f32::min);
    let case = inner.iter().filter(|v| !at_end(v)).map(radius).fold(0.0, f32::max);
    assert!(case > 0.0 && case < wall_bore, "case {case}, mount bore {wall_bore}");
}
