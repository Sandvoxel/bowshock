//! The mesh of a bare rocket: marks, radial parts, fins, the cutaway and custom meshes.

use super::*;

#[test]
fn empty_rocket_is_an_empty_mesh() {
    assert!(Mesh::from_rocket(&Rocket::default(), Marks::default()).is_empty());
}

#[test]
fn mesh_spans_the_rocket_and_the_ghost_shifts_later_parts() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let mesh = Mesh::from_rocket(&rocket, Marks::default());
    assert!((mesh.min.z - 0.0).abs() < 1e-6 && (mesh.max.z - 0.2).abs() < 1e-6);
    assert!((mesh.max.x - 0.05).abs() < 1e-6);
    assert!(mesh.vertices.iter().all(|v| v.state == NORMAL));

    // A tube ghosted at the aft node extends the rocket; ghosted at the fore node it shifts the nose aft instead.
    let aft = Mesh::from_rocket(&rocket, Marks { ghost: Some(Ghost { index: 1, kind: &tube(), carried: None }), ..Marks::default() });
    assert!((aft.max.z - 0.7).abs() < 1e-6);
    assert!(aft.vertices.iter().any(|v| v.state == GHOST));
    let all_ghost_start = Mesh::from_rocket(&rocket, Marks { ghost: Some(Ghost { index: 0, kind: &tube(), carried: None }), ..Marks::default() });
    let ghost_min = all_ghost_start.vertices.iter().filter(|v| v.state == GHOST).map(|v| v.position[2]).fold(f32::MAX, f32::min);
    let part_min = all_ghost_start.vertices.iter().filter(|v| v.state == NORMAL).map(|v| v.position[2]).fold(f32::MAX, f32::min);
    assert!(ghost_min.abs() < 1e-6 && (part_min - 0.5).abs() < 1e-6);
}

#[test]
fn hovered_and_selected_parts_are_marked() {
    let mut rocket = Rocket::default();
    let nose_id = rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    let mesh = Mesh::from_rocket(&rocket, Marks { hovered: Some(tube_id), selected: Some(nose_id), ..Marks::default() });
    let states = |lo: f32, hi: f32| mesh.vertices.iter().filter(|v| (lo..hi).contains(&v.position[2])).map(|v| v.state).collect::<Vec<_>>();
    assert!(states(0.0, 0.19).iter().all(|&s| s == SELECTED));
    assert!(states(0.21, 0.7).iter().all(|&s| s == HOVERED));
    // Selected wins over hovered.
    let both = Mesh::from_rocket(&rocket, Marks { hovered: Some(nose_id), selected: Some(nose_id), ..Marks::default() });
    assert!(both.vertices.iter().any(|v| v.state == SELECTED) && both.vertices.iter().all(|v| v.state != HOVERED));
}

#[test]
fn radial_parts_are_part_of_the_mesh_and_follow_a_ghost() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    let bare = Mesh::from_rocket(&rocket, Marks::default());
    let fins = RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.08, sweep: 0.03, thickness: 0.003 };
    let id = rocket.attach_radial(tube_id, 0.4, 0.0, 4, fins.clone()).unwrap();
    let mesh = Mesh::from_rocket(&rocket, Marks::default());
    // The fin vertices use the fin colour; the airframe's own vertices (shell material 0, bore material 2) are unchanged.
    assert_eq!(mesh.vertices.iter().filter(|v| v.material != 1.0).count(), bare.vertices.len());
    assert!(mesh.vertices.iter().any(|v| v.material == 1.0));
    // Fins reach `span` beyond the tube's 0.05 radius, at the up/down and sideways angles.
    assert!((mesh.max.y - 0.13).abs() < 1e-5 && (mesh.min.y + 0.13).abs() < 1e-5 && (mesh.max.x - 0.13).abs() < 1e-5);
    // Selecting the group marks only its vertices.
    let marked = Mesh::from_rocket(&rocket, Marks { selected: Some(id), ..Marks::default() });
    assert!(marked.vertices.iter().all(|v| (v.material == 1.0) == (v.state == SELECTED)));
    // A ghost axial part ahead of the tube pushes the fins aft with their parent.
    let shifted = Mesh::from_rocket(&rocket, Marks { ghost: Some(Ghost { index: 1, kind: &tube(), carried: None }), ..Marks::default() });
    assert!((shifted.max.z - (mesh.max.z + 0.5)).abs() < 1e-5);
    // A ghost radial part draws all its copies in the ghost state, without being in the rocket.
    let lug = RadialKind::LaunchLug { length: 0.05, diameter: 0.01 };
    let ghost = GhostRadial { kind: &lug, parent: tube_id, offset: 0.1, angle: 0.0, count: 3 };
    let with = Mesh::from_rocket(&rocket, Marks { ghost_radial: Some(ghost), ..Marks::default() });
    assert!(with.vertices.iter().filter(|v| v.state == GHOST).count() > 0 && rocket.radials().len() == 1);
}

#[test]
fn elliptical_and_freeform_fins_are_meshed() {
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    let tube_id = rocket.insert(1, tube()).unwrap();
    let elliptical = rocket.attach_radial(tube_id, 0.3, 0.0, 3, RadialKind::EllipticalFin { root_chord: 0.12, span: 0.07, thickness: 0.003 }).unwrap();
    let freeform = rocket
        .attach_radial(
            tube_id,
            0.1,
            0.0,
            2,
            RadialKind::FreeformFin { points: vec![(0.0, 0.0), (0.02, 0.06), (0.05, 0.03), (0.08, 0.06), (0.1, 0.0)], thickness: 0.003 },
        )
        .unwrap();
    let mesh = Mesh::from_rocket(&rocket, Marks::default());
    for id in [elliptical, freeform] {
        let b = mesh.part_bounds(id).expect("meshed");
        assert!(b.max.y > 0.05 + 0.06 - 1e-3 || b.max.x > 0.1, "fin reaches out: {b:?}");
    }
    // The elliptical fin's tip is `span` out from the surface.
    let e = mesh.part_bounds(elliptical).unwrap();
    assert!((e.max.y - (0.05 + 0.07)).abs() < 1e-3);
}

#[test]
fn the_cut_removes_a_wedge_and_caps_its_edges() {
    let cut = Cut::default();
    assert!(cut.removes(Vec2::new(-1.0, 0.0)) && !cut.removes(Vec2::new(1.0, 0.0)));
    let quarter = Cut { span: FRAC_PI_2, ..cut };
    assert!(quarter.removes(Vec2::new(-1.0, 0.2)) && !quarter.removes(Vec2::new(0.0, 1.0)));
    // Cap faces lie in the planes of the wedge's edges and face into the wedge.
    let mut rocket = Rocket::default();
    rocket.insert(0, nose()).unwrap();
    rocket.insert(1, tube()).unwrap();
    let mesh = Mesh::from_rocket(&rocket, Marks { cut: quarter, ..Marks::default() });
    let caps = &mesh.vertices[mesh.caps.start as usize..mesh.caps.end as usize];
    assert!(!caps.is_empty());
    let [lo, hi] = quarter.edges();
    for v in caps {
        let a = v.position[1].atan2(v.position[0]);
        let on_edge =
            |edge: f32| (Vec2::new(a.cos(), a.sin()) - Vec2::new(edge.cos(), edge.sin())).length() < 1e-4 || (v.position[0].hypot(v.position[1])) < 1e-9;
        assert!(on_edge(lo) || on_edge(hi), "{:?}", v.position);
    }
}

#[test]
fn a_custom_mesh_keeps_its_three_ranges_and_bounds() {
    let v = |x: f32, y: f32| GpuVertex {
        position: [x, y, 0.0],
        normal: [0.0, 0.0, 1.0],
        explode: [0.0; 3],
        edge: crate::render::solids::NO_EDGE,
        state: NORMAL,
        material: 0.0,
        system: 0.0,
        layer: 0.0,
        owner: 0.0,
    };
    let mesh = Mesh::custom(vec![v(0.0, 0.0); 3], vec![v(1.0, -2.0); 3], vec![v(5.0, 3.0); 6]);
    assert_eq!((mesh.inner.clone(), mesh.caps.clone(), mesh.outer.clone()), (0..3, 3..6, 6..12));
    assert_eq!((mesh.min, mesh.max), (Vec3::new(0.0, -2.0, 0.0), Vec3::new(5.0, 3.0, 0.0)));
    assert!(mesh.parts.is_empty() && mesh.leaders.is_empty());
    assert_ne!(mesh.id, Mesh::custom(Vec::new(), Vec::new(), Vec::new()).id);
    assert_eq!(Mesh::custom(Vec::new(), Vec::new(), Vec::new()).min, Vec3::ZERO);
}
