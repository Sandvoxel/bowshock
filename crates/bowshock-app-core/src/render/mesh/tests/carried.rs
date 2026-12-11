//! Carried and free ghosts.

use super::*;

/// Picks up the airframe part of `rocket` carrying the most, as a drag does.
fn pick_up(rocket: &Rocket) -> (Rocket, Origin, usize) {
    let id = rocket.parts().iter().max_by_key(|p| rocket.radials().iter().filter(|r| r.parent == p.id).count() + rocket.internals_of(p.id).count()).unwrap().id;
    let index = rocket.index_of(id).unwrap();
    let mut rest = rocket.clone();
    let (radials, internals) = (rest.take_radials(id), rest.take_internals(id));
    let part = rest.remove(id).unwrap();
    (rest, Origin { part, radials, internals }, index)
}

#[test]
fn a_carried_ghost_is_the_part_landed_with_all_it_carries_in_every_layer() {
    let rocket = Rocket::from_bytes(include_bytes!("../../../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
    let db = MotorDb::bundled();
    let whole = Mesh::from_rocket(&rocket, Marks { motors: Some(&db), ..Marks::default() });
    let (rest, origin, index) = pick_up(&rocket);
    assert!(!origin.radials.is_empty() && !origin.internals.is_empty(), "the example's busiest part carries fins and internals");
    let (kind, base) = (origin.part.kind.clone(), Some(&rocket));
    let ghost = Mesh::from_rocket(
        &rest,
        Marks { ghost: Some(Ghost { index, kind: &kind, carried: Some(Carried { origin: &origin, base }) }), motors: Some(&db), ..Marks::default() },
    );
    // Landed where it was: the same geometry as the whole rocket, the part and all it carries in the ghost state.
    assert_eq!(ghost.vertices.len(), whole.vertices.len());
    for layer in [LAYER_SHELL, LAYER_RADIAL, LAYER_INTERNAL] {
        let count = |m: &Mesh| m.vertices.iter().filter(|v| v.layer == layer).count();
        assert_eq!(count(&ghost), count(&whole), "layer {layer}");
    }
    assert!(ghost.vertices.iter().any(|v| v.layer == LAYER_RADIAL && v.state == GHOST));
    assert!(ghost.vertices.iter().any(|v| v.layer == LAYER_INTERNAL && v.state == GHOST));
    // Every internal item (and loaded motor) is laid out in the exploded view as in the whole rocket.
    assert_eq!(ghost.leaders.len(), whole.leaders.len());
}

#[test]
fn a_carried_ghost_moves_with_its_node_and_a_free_one_with_its_position() {
    let rocket = Rocket::from_bytes(include_bytes!("../../../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
    let (rest, origin, index) = pick_up(&rocket);
    let kind = origin.part.kind.clone();
    let carried = Carried { origin: &origin, base: None };
    let fin_z = |m: &Mesh, state: Option<f32>| {
        m.vertices.iter().filter(|v| v.layer == LAYER_RADIAL && state.is_none_or(|s| v.state == s)).map(|v| v.position[2]).fold(f32::MAX, f32::min)
    };
    let at = |node: usize| Mesh::from_rocket(&rest, Marks { ghost: Some(Ghost { index: node, kind: &kind, carried: Some(carried) }), ..Marks::default() });
    // At the node it came from the fins stand where they did; at a node that cannot take the part the ghost is the bare part.
    let whole = Mesh::from_rocket(&rocket, Marks::default());
    let here = at(index);
    assert!(fin_z(&here, Some(GHOST)) < f32::MAX && (fin_z(&here, None) - fin_z(&whole, None)).abs() < 1e-5, "the fins stand at the ghost's station");
    let refused = at(0);
    assert_eq!(fin_z(&refused, Some(GHOST)), f32::MAX, "a node the part cannot take shows no fins");
    // Free: the same part and fins, moved wholesale, and not listed as parts of the rocket.
    let bare = Mesh::from_rocket(&rest, Marks::default());
    let shift = Vec3::new(0.3, 0.2, 1.0);
    let free = Mesh::from_rocket(&rest, Marks { free: Some(Free { what: FreeKind::Axial(carried), at: shift }), ..Marks::default() });
    assert_eq!(free.parts.len(), bare.parts.len());
    let ghosted = |m: &Mesh| m.vertices.iter().filter(|v| v.state == GHOST).count();
    assert_eq!(ghosted(&bare), 0);
    assert!(free.vertices.iter().any(|v| v.state == GHOST && v.layer == LAYER_RADIAL));
    assert_eq!(free.vertices.len() - bare.vertices.len(), ghosted(&free));
    let free_min_z = free.vertices.iter().filter(|v| v.state == GHOST).map(|v| v.position[2]).fold(f32::MAX, f32::min);
    assert!(free_min_z >= shift.z - 1e-4);
}

#[test]
fn a_held_radial_group_and_internal_part_are_ghosts_in_the_air_without_their_stand_in() {
    let rocket = Rocket::from_bytes(include_bytes!("../../../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
    let bare = Mesh::from_rocket(&rocket, Marks::default());
    let ghosted = |m: &Mesh, layer: f32| m.vertices.iter().filter(|v| v.state == GHOST && v.layer == layer).count();
    let at = Vec3::new(0.2, 0.1, 0.5);
    let fins = RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.06, sweep: 0.04, thickness: 0.003 };
    let group = |count| {
        let what = FreeKind::Radial { kind: &fins, count, angle: 0.0, radius: 0.04 };
        Mesh::from_rocket(&rocket, Marks { free: Some(Free { what, at }), ..Marks::default() })
    };
    let three = group(3);
    // Only the copies are added (the tube they stand on is not drawn); more copies are more triangles; nothing is listed or bounded.
    assert!(ghosted(&three, LAYER_RADIAL) > 0 && three.vertices.len() - bare.vertices.len() == ghosted(&three, LAYER_RADIAL));
    assert_eq!(ghosted(&three, LAYER_SHELL), 0);
    assert_eq!(ghosted(&group(6), LAYER_RADIAL), 2 * ghosted(&three, LAYER_RADIAL));
    assert_eq!((three.parts.len(), three.min, three.max), (bare.parts.len(), bare.min, bare.max));
    // The group stands where it is held: its fore end at `at.z`.
    let fore = three.vertices.iter().filter(|v| v.state == GHOST).map(|v| v.position[2]).fold(f32::MAX, f32::min);
    assert!((fore - at.z).abs() < 0.02, "{fore}");

    let ring = InternalKind::Bulkhead(Bulkhead::new(0.006));
    let what = FreeKind::Internal { kind: &ring, bore: 0.06 };
    let held = Mesh::from_rocket(&rocket, Marks { free: Some(Free { what, at }), ..Marks::default() });
    let all_ghosts = held.vertices.iter().filter(|v| v.state == GHOST).count();
    assert!(ghosted(&held, LAYER_INTERNAL) > 0 && held.vertices.len() - bare.vertices.len() == all_ghosts);
    assert_eq!(ghosted(&held, LAYER_SHELL), 0);
    // Auto-sized for the bore it was asked for: a ring that fills the Ø60 bore, up to its wall.
    let widest =
        held.vertices.iter().filter(|v| v.state == GHOST).map(|v| (v.position[0] - at.x).abs().max((v.position[1] - at.y).abs())).fold(0.0f32, f32::max);
    assert!((widest - 0.03).abs() < 0.002, "{widest}");
}

#[test]
fn a_free_stack_instance_draws_every_member_end_to_end() {
    let mut parts = Rocket::default();
    for length in [0.2, 0.3, 0.1] {
        parts.insert(parts.parts().len(), PartKind::BodyTube { length, diameter: 0.06 }).unwrap();
    }
    let def = bowshock_model::AssemblyDef::from_rocket(bowshock_model::AssemblyId::random(), 1, "three tubes", &parts).unwrap();
    let at = Vec3::new(0.0, 0.0, 1.0);
    let free = Mesh::from_rocket(&Rocket::default(), Marks { free: Some(Free { what: FreeKind::Instance(&def), at }), ..Marks::default() });
    let (lo, hi) = free.vertices.iter().filter(|v| v.state == GHOST).map(|v| v.position[2]).fold((f32::MAX, f32::MIN), |(lo, hi), z| (lo.min(z), hi.max(z)));
    assert!((lo - 1.0).abs() < 1e-3 && (hi - 1.6).abs() < 1e-3, "all three tubes (0.6 m) are drawn from the hold point: {lo}..{hi}");
    assert!(free.vertices.iter().all(|v| v.state == GHOST));
}

/// The cost of building the mesh once per cursor move while a part is held in the air, on the example rocket. Run with
/// `cargo test --release -p bowshock free_ghost_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn free_ghost_cost_per_cursor_move() {
    let rocket = Rocket::from_bytes(include_bytes!("../../../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
    let db = MotorDb::bundled();
    let timed = |what: &dyn Fn(f32) -> Mesh| {
        let start = std::time::Instant::now();
        let mut vertices = 0;
        for i in 0..50 {
            vertices = what(i as f32 * 0.01).vertices.len();
        }
        (start.elapsed().as_secs_f64() * 1000.0 / 50.0, vertices)
    };
    let tube = PartKind::BodyTube { length: 0.3, diameter: 0.1 };
    let (rest, origin, _) = pick_up(&rocket);
    let origin_bin = held::bin_origin(&tube);
    let fins = RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.06, sweep: 0.04, thickness: 0.003 };
    let (without, v0) = timed(&|_| Mesh::from_rocket(&rocket, Marks { motors: Some(&db), ..Marks::default() }));
    let (axial, v1) = timed(&|x| {
        let what = FreeKind::Axial(Carried { origin: &origin_bin, base: None });
        Mesh::from_rocket(&rocket, Marks { motors: Some(&db), free: Some(Free { what, at: Vec3::new(x, 0.0, 0.0) }), ..Marks::default() })
    });
    let (picked, v2) = timed(&|x| {
        let what = FreeKind::Axial(Carried { origin: &origin, base: Some(&rocket) });
        Mesh::from_rocket(&rest, Marks { motors: Some(&db), free: Some(Free { what, at: Vec3::new(x, 0.0, 0.0) }), ..Marks::default() })
    });
    let (radial, v3) = timed(&|x| {
        let what = FreeKind::Radial { kind: &fins, count: 3, angle: 0.0, radius: 0.04 };
        Mesh::from_rocket(&rocket, Marks { motors: Some(&db), free: Some(Free { what, at: Vec3::new(x, 0.0, 0.0) }), ..Marks::default() })
    });
    println!("rocket alone: {without:.2} ms ({v0} vertices); bin tube held: {axial:.2} ms ({v1}); picked-up part held: {picked:.2} ms ({v2}); fins held: {radial:.2} ms ({v3})");
}
