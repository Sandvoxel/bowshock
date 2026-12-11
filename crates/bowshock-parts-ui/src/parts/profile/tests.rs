use super::*;
use bowshock_model::{Bulkhead, NoseShape, PartKind};

struct Built {
    rocket: Rocket,
    tube: PartId,
    mount: PartId,
    ring: PartId,
    mass: PartId,
}

/// Nose, a 1 m tube with a 0.4 m motor mount and a ring on it near the aft end, and a mass component up front.
fn built() -> Built {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 1.0, diameter: 0.1 }).unwrap();
    let mount = r
        .attach_internal(tube, 0.6, InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.0015, length: 0.4, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let ring = r.attach_internal(tube, 0.7, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
    let mass = r
        .attach_internal(tube, 0.1, InternalKind::MassComponent { mass: 0.1, length: 0.05, diameter: Some(0.03), role: bowshock_model::MassRole::Generic })
        .unwrap_or(tube);
    Built { rocket: r, tube, mount, ring, mass }
}

fn info(name: &str) -> PartInfo {
    PartInfo { name: name.into(), kind: String::new(), needs: String::new(), status: (String::new(), String::new()), dot: Dot::Open }
}

fn profile(b: &Built) -> Profile<'_> {
    let mut map = BTreeMap::new();
    for (id, name) in [(b.tube, "Body tube"), (b.mount, "Motor mount"), (b.ring, "Centering ring")] {
        map.insert(id, info(name));
    }
    Profile {
        rocket: &b.rocket,
        design: None,
        info: map,
        selected: None,
        hover: None,
        flash: None,
        marks: None,
        design_marks: None,
        units: UnitSystem::default(),
    }
}

const SIZE: Size = Size { width: 900.0, height: 206.0 };

fn centre_of(items: &[Item], id: PartId) -> Point {
    let r = items.iter().find(|i| i.id == id).unwrap().bounds;
    Point::new(r.center_x(), r.center_y())
}

#[test]
fn the_smallest_part_under_the_cursor_wins() {
    let b = built();
    let p = profile(&b);
    let layout = p.layout(SIZE).unwrap();
    let items = items(&b.rocket, &layout, p.units);
    // The ring sits on the motor mount inside the tube: its centre hits the ring.
    assert_eq!(p.part_at(&items, centre_of(&items, b.ring)), Some(Over::Part(b.ring)));
    // A point on the mount clear of the ring hits the mount.
    let mount = items.iter().find(|i| i.id == b.mount).unwrap().bounds;
    assert_eq!(p.part_at(&items, Point::new(mount.x + mount.width - 3.0, mount.center_y())), Some(Over::Part(b.mount)));
    // Bare tube, between the axis and the wall, ahead of everything inside it.
    let tube_x = layout.x(0.3 + 0.35);
    assert_eq!(p.part_at(&items, Point::new(tube_x, layout.axis - 0.03 * layout.scale)), Some(Over::Part(b.tube)));
}

#[test]
fn a_part_no_catalog_sells_is_inert_and_empty_space_is_nothing() {
    let b = built();
    let p = profile(&b);
    let layout = p.layout(SIZE).unwrap();
    let items = items(&b.rocket, &layout, p.units);
    if b.mass != b.tube {
        assert_eq!(p.part_at(&items, centre_of(&items, b.mass)), Some(Over::Inert(b.mass)));
    }
    assert_eq!(p.part_at(&items, Point::new(2.0, 2.0)), None);
    // Above the airframe, past the nose.
    assert_eq!(p.part_at(&items, Point::new(layout.x(0.05), RULER_H + 2.0)), None);
}

#[test]
fn a_thin_ring_is_still_a_target() {
    let b = built();
    let p = profile(&b);
    let layout = p.layout(SIZE).unwrap();
    let items = items(&b.rocket, &layout, p.units);
    let ring = items.iter().find(|i| i.id == b.ring).unwrap();
    assert!(ring.bounds.width >= MIN_BAR - 1e-3);
    assert!(ring.hit.unwrap().width >= MIN_HIT - 1e-3);
    let targets = p.drive_targets(SIZE);
    assert!(targets.iter().any(|(id, _)| *id == target::id(target::PROFILE, "Centering ring")));
    assert!(targets.iter().any(|(id, _)| *id == target::id(target::PROFILE, "Body tube")));
}

#[test]
fn a_bays_closures_are_targets_of_their_own() {
    let mut b = built();
    let coupler = b.rocket.attach_internal(b.tube, 0.2, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
    let plain_items = items(&b.rocket, &Layout::new(SIZE, 1.3, 0.05).unwrap(), UnitSystem::default()).len();
    let bore = b.rocket.resolved(coupler).unwrap().inner_diameter;
    assert!(b.rocket.set_bay(coupler, bowshock_model::Bay::default_for(bore)));
    let layout = Layout::new(SIZE, 1.3, 0.05).unwrap();
    let all = items(&b.rocket, &layout, UnitSystem::default());
    assert_eq!(all.len(), plain_items + 4 + 3, "a plug and a cap at each end, the rods and a bolt at each end");
    let ids: Vec<PartId> = bowshock_parts::require::closure_discs(&b.rocket, coupler).iter().map(|d| d.0).collect();
    let (plug, cap) = (all.iter().find(|i| i.id == ids[0]).unwrap(), all.iter().find(|i| i.id == ids[1]).unwrap());
    assert!(cap.bounds.height > plug.bounds.height, "the cap is the outer diameter, the plug the bore");
    assert!(plug.name.ends_with("Fore plug") && plug.kind.ends_with("bulkhead"), "{} / {}", plug.name, plug.kind);
    // Told of the closure, the profile lets it be picked.
    let mut p = profile(&b);
    p.info.insert(ids[0], info("Fore plug"));
    let all = items(&b.rocket, &p.layout(SIZE).unwrap(), p.units);
    assert_eq!(p.part_at(&all, centre_of(&all, ids[0])), Some(Over::Part(ids[0])));
}

#[test]
fn a_bays_rods_and_bolts_are_targets_and_a_click_selects_the_bay_then_its_component() {
    let mut b = built();
    let coupler = b.rocket.attach_internal(b.tube, 0.2, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
    let bore = b.rocket.resolved(coupler).unwrap().inner_diameter;
    assert!(b.rocket.set_bay(coupler, bowshock_model::Bay::default_for(bore)));
    let rods = bay_fitting_id(coupler, BayFitting::Rods);
    let (fore, aft) = (bay_fitting_id(coupler, BayFitting::Hardware(Face::Fore)), bay_fitting_id(coupler, BayFitting::Hardware(Face::Aft)));
    let discs: Vec<PartId> = bowshock_parts::require::closure_discs(&b.rocket, coupler).iter().map(|d| d.0).collect();
    let mut p = profile(&b);
    for id in [coupler, rods, fore, aft].into_iter().chain(discs.iter().copied()) {
        p.info.insert(id, info(&bowshock_parts::require::fitting_label(&b.rocket, id)));
    }
    let group = bay_group_id(coupler);
    let all = items(&b.rocket, &p.layout(SIZE).unwrap(), p.units);

    // The rods are one item of thin bars (one per rod) along the coupler; a bolt is a block outside each end.
    let rod = all.iter().find(|i| i.id == rods).expect("the rods are drawn");
    assert_eq!((rod.polys.len(), matches!(rod.look, Look::Rod(_))), (2, true), "two 1/4-20 rods");
    assert!(rod.name.ends_with("Threaded rod") && rod.kind.ends_with("threaded rod"), "{} / {}", rod.name, rod.kind);
    let coupler_box = all.iter().find(|i| i.id == coupler).unwrap().bounds;
    assert!(rod.bounds.x < coupler_box.x && rod.bounds.x + rod.bounds.width > coupler_box.x + coupler_box.width, "the rods run past both ends of the coupler");
    let (hf, ha) = (all.iter().find(|i| i.id == fore).expect("a bolt"), all.iter().find(|i| i.id == aft).expect("a bolt"));
    assert!(hf.bounds.x + hf.bounds.width <= coupler_box.x + 1e-3 && ha.bounds.x >= coupler_box.x + coupler_box.width - 1e-3, "outside the ends");
    assert!(hf.kind.ends_with("u-bolt"), "{}", hf.kind);
    // Each can be picked: a rod by its own bar, a bolt by its block.
    let bar = bounds_of(rod.polys[0].iter().copied());
    assert_eq!(p.part_at(&all, Point::new(bar.center_x(), bar.center_y())), Some(Over::Part(rods)));
    assert_eq!(p.part_at(&all, centre_of(&all, fore)), Some(Over::Part(fore)));
    assert!(p.drive_targets(SIZE).iter().any(|(id, _)| *id == target::id(target::PROFILE, &bowshock_parts::require::fitting_label(&b.rocket, rods))));

    // The bay as a whole is all of it; a component alone is itself.
    assert_eq!(p.members(&all, group).len(), 1 + discs.len() + 3, "the coupler, its closures, the rods and the two bolts");
    assert_eq!(p.members(&all, rods).len(), 1);
    assert!(p.members(&all, b.tube).len() == 1 && p.members(&all, 12345).is_empty());

    // A click on any part of the bay selects the bay; once the bay (or a component of it) is selected, it selects the component.
    for id in [coupler, rods, fore, discs[0]] {
        assert_eq!(p.click_target(id), group);
    }
    assert_eq!(p.click_target(b.ring), b.ring, "other parts are themselves");
    for selected in [group, rods, coupler, discs[1]] {
        p.selected = Some(selected);
        assert_eq!((p.click_target(coupler), p.click_target(rods), p.click_target(discs[0])), (coupler, rods, discs[0]));
    }
    p.selected = Some(b.ring);
    assert_eq!(p.click_target(fore), group);
}

#[test]
fn the_layout_fits_the_strip_and_keeps_the_aspect() {
    let l = Layout::new(SIZE, 1.5, 0.05).unwrap();
    let (a, b) = (l.at((0.0, 0.05)), l.at((1.5, -0.05)));
    assert!(a.x >= MARGIN - 1e-3 && b.x <= SIZE.width - MARGIN + 1e-3);
    assert!(a.y >= RULER_H - 1e-3 && b.y <= SIZE.height - FOOT_H + 1e-3);
    assert!(((b.x - a.x) / 1.5 - (b.y - a.y) / 0.1).abs() < 1e-2);
    assert!(Layout::new(SIZE, 0.0, 0.05).is_none());
}
