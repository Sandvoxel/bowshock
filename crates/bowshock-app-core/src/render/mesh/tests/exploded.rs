//! The exploded view's side rows.

use super::*;

fn item(id: PartId, motor: bool, z: (f32, f32), r_out: f32, r_in: f32) -> ExplodedItem {
    ExplodedItem { id, motor, parent: 100, z0: z.0, z1: z.1, r_out, r_in }
}

/// Whether the rectangles `(z0, z1, y0, y1)` overlap (touching is not overlapping).
fn rects_overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    const EPS: f32 = 1e-6;
    a.0 < b.1 - EPS && b.0 < a.1 - EPS && a.2 < b.3 - EPS && b.2 < a.3 - EPS
}

#[test]
fn a_mount_its_rings_and_its_motor_come_out_in_three_bands() {
    let items = [
        item(1, false, (0.5, 0.8), 0.02, 0.019),
        item(2, false, (0.52, 0.525), 0.027, 0.02),
        item(3, false, (0.76, 0.765), 0.027, 0.02),
        item(1, true, (0.55, 0.8), 0.019, 0.0),
    ];
    let y = exploded_rows(&items, 0.05);
    // Both rings share the nearest sub-row; the tube is a band further out, the motor another.
    assert_eq!(y[1], y[2]);
    assert!(y[1] > y[0] && y[0] > y[3], "{y:?}");
    // The first row's top edge is 30 mm clear of the airframe; rows are separated by max(12 mm, rmax / 4).
    assert!((y[1] - -(0.05 + 0.03 + 0.027)).abs() < 1e-6);
    assert!((y[0] - -(0.05 + 0.03 + 0.054 + 0.0125 + 0.02)).abs() < 1e-6);
    let rect = |i: usize| (items[i].z0, items[i].z1, y[i] - items[i].r_out, y[i] + items[i].r_out);
    for i in 0..items.len() {
        for j in i + 1..items.len() {
            assert!(!rects_overlap(rect(i), rect(j)), "{i} and {j}");
        }
    }
}

#[test]
fn chutes_end_to_end_share_a_sub_row_and_overlapping_ones_do_not() {
    let items = [item(1, false, (0.1, 0.2), 0.03, 0.0), item(2, false, (0.21, 0.3), 0.03, 0.0), item(3, false, (0.15, 0.25), 0.03, 0.0)];
    let y = exploded_rows(&items, 0.05);
    assert_eq!(y[0], y[1]);
    assert!(y[2] < y[0]);
}

/// Every exploded item's rectangle `(z0, z1, y0, y1)` in the fully exploded view, from the leaders.
fn exploded_rects(mesh: &Mesh) -> Vec<(f32, f32, f32, f32)> {
    mesh.leaders
        .iter()
        .map(|l| {
            let z = l.origin.z + l.offset.z;
            (z - l.half_length, z + l.half_length, l.offset.y - l.radius, l.offset.y + l.radius)
        })
        .collect()
}

fn assert_separate_and_clear_of_the_airframe(rocket: &Rocket) {
    let db = MotorDb::bundled();
    let mesh = Mesh::from_rocket(rocket, Marks { motors: Some(&db), ..Marks::default() });
    let rmax = rocket.parts().iter().map(|p| p.kind.fore_diameter().max(p.kind.aft_diameter()) as f32 / 2.0).fold(0.0f32, f32::max);
    let rects = exploded_rects(&mesh);
    assert!(!rects.is_empty());
    for (i, a) in rects.iter().enumerate() {
        assert!(a.3 < -rmax, "item {i} reaches the airframe band: {a:?}");
        for (j, b) in rects.iter().enumerate().skip(i + 1) {
            assert!(!rects_overlap(*a, *b), "items {i} and {j} overlap: {a:?} {b:?}");
        }
    }
}

#[test]
fn the_example_rocket_explodes_into_separate_parts() {
    let rocket = Rocket::from_bytes(include_bytes!("../../../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
    assert_separate_and_clear_of_the_airframe(&rocket);
}

#[test]
fn a_coupler_with_a_bulkhead_and_a_streamer_inside_explodes_into_separate_parts() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    rocket.attach_internal(tube_id, 0.1, InternalKind::Coupler { outer_diameter: Some(0.09), thickness: 0.002, length: 0.2, bay: None }).unwrap();
    rocket.attach_internal(tube_id, 0.15, InternalKind::Bulkhead(Bulkhead::new(0.005).with_outer(0.08).with_hole(Hole::Solid))).unwrap();
    let deploy = Default::default();
    rocket.attach_internal(tube_id, 0.12, InternalKind::Streamer { length: 0.3, width: 0.05, cd: 0.8, deploy }).unwrap();
    assert_separate_and_clear_of_the_airframe(&rocket);
}

#[test]
fn the_layout_ignores_the_selection() {
    let rocket = Rocket::from_bytes(include_bytes!("../../../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
    let db = MotorDb::bundled();
    let plain = Mesh::from_rocket(&rocket, Marks { motors: Some(&db), ..Marks::default() });
    let id = rocket.internals().first().expect("the example has internal parts").id;
    let picked = Mesh::from_rocket(&rocket, Marks { motors: Some(&db), selected: Some(id), hovered: Some(id), ..Marks::default() });
    let offsets = |m: &Mesh| m.leaders.iter().map(|l| l.offset).collect::<Vec<_>>();
    assert_eq!(offsets(&plain), offsets(&picked));
}
