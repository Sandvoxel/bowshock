use super::*;

/// A tube with a 54 mm motor mount under its aft 300 mm.
fn rocket() -> (Rocket, PartId) {
    let mut r = Rocket::default();
    let tube = r.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let mount = InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 };
    r.attach_internal(tube, 0.2, mount).unwrap();
    (r, tube)
}

fn drag(kind: RadialKind) -> RadialDrag {
    RadialDrag { row: None, kind, count: 3, origin: None, target: None, detached: false }
}

/// New fins dropped over a motor mount are glued to it through the wall (the common build); fins elsewhere, and lugs, get no tab.
#[test]
fn new_fins_over_a_motor_mount_get_a_through_the_wall_tab_to_it() {
    let (mut r, tube) = rocket();
    let fin = RadialKind::FinSet { root_chord: 0.2, tip_chord: 0.08, span: 0.08, sweep: 0.08, thickness: 0.004 };
    let over = SurfaceTarget { parent: tube, offset: 0.25, angle: 0.0, copy: 0 };
    assert!(land_radial(&mut r, &drag(fin.clone()), over));
    let placed = r.radials().last().unwrap();
    let tab = placed.tab.expect("a tab to the mount");
    assert!((tab.height - 0.023).abs() < 1e-12 && (tab.length - 0.2).abs() < 1e-12 && tab.position.abs() < 1e-12, "{tab:?}");
    // Ahead of the mount: no tab. A lug never has one.
    let ahead = SurfaceTarget { parent: tube, offset: 0.0, angle: 0.0, copy: 0 };
    assert!(land_radial(&mut r, &drag(fin), ahead));
    assert!(r.radials().last().unwrap().tab.is_none());
    assert!(land_radial(&mut r, &drag(RadialKind::LaunchLug { length: 0.05, diameter: 0.01 }), over));
    assert!(r.radials().last().unwrap().tab.is_none());
}
