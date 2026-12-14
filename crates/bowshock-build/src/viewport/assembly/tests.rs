use super::*;
use bowshock_model::NoseShape;

const SIZE: Size = Size::new(400.0, 900.0);

/// A nose (0 to 0.2 m) and a tube (0.2 to 0.7 m), both Ø0.1 m: nodes 0, 1 and 2 at stations 0, 0.2 and 0.7.
fn rocket() -> (Rocket, PartId) {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    (r, tube)
}

/// A new part from the bin: held by its middle.
fn drag(kind: PartKind) -> Drag {
    let hold = Drag::held(&kind, None);
    Drag { row: Some(0), origin: None, name: "Part", kind, snap: None, surface: None, count: 3, pod_snap: None, hold }
}

/// Orthographic, 500 px per metre, looking at the middle of the rocket.
fn camera(yaw: f32, pitch: f32) -> Camera {
    Camera { target: Vec3::new(0.0, 0.0, 0.35), yaw, pitch, scale: 500.0, ortho_blend: 1.0, ..Camera::upright() }
}

fn choose(rocket: &Rocket, drag: &Drag, camera: Camera, at: Point) -> Option<Choice> {
    let overlay = Overlay {
        rocket,
        drag,
        camera,
        cursor: None,
        snap_angle: 0,
        snap_step: 0.001,
        units: UnitSystem::default(),
        instance: None,
        copy: false,
        click: false,
    };
    overlay.choice(at, SIZE)
}

#[test]
fn a_nodes_catch_disc_covers_the_tubes_projected_end_face() {
    let (rocket, tube) = rocket();
    let drag = drag(PartKind::BodyTube { length: 0.3, diameter: 0.1 });
    // Side view (500 px/m): the joint at 0.2 m is at y = 375, tube radius 25 px there, so the disc is 1.15 * 25 = 28.75 px (NODE_PX is 20).
    // Held by its middle the fore end is 75 px fore of the cursor, so the cursor goes 75 px aft of where the end should be.
    let side = camera(-std::f32::consts::FRAC_PI_2, 0.0);
    assert_eq!(
        choose(&rocket, &drag, side, Point::new(200.0, 475.0)),
        Some(Choice::Node(Snap::Core(1))),
        "the fore end 25 px along the body is inside the disc"
    );
    let outside = choose(&rocket, &drag, side, Point::new(200.0, 480.0));
    assert!(matches!(outside, Some(Choice::Surface(t)) if t.parent == tube), "the fore end 30 px along the body is outside it: the side: {outside:?}");
    // A small tube (radius 5 px at 100 px/m, 30 px long) keeps the 20 px base: the fore end 18 px aft of the joint is caught.
    let far = Camera { scale: 100.0, ..side };
    assert_eq!(choose(&rocket, &drag, far, Point::new(200.0, 450.0 + (0.2 - 0.35) * 100.0 + 18.0 + 15.0)), Some(Choice::Node(Snap::Core(1))));
}

#[test]
fn looking_along_the_rocket_a_piece_snaps_to_its_far_end() {
    let (rocket, tube) = rocket();
    let drag = drag(PartKind::BodyTube { length: 0.3, diameter: 0.1 });
    // Tipped so the tube's side is seen: from the nose looking aft (view direction 88% on the axis) the far end is its aft node
    // (2); from the tail looking forward it is its fore node (1).
    let on_the_tube = Vec3::new(0.0, 0.05, 0.45);
    for (yaw, node) in [(1.07, 2), (-1.07, 1)] {
        let camera = camera(0.0, yaw);
        assert!(camera.back().z.abs() > FORESHORTENED);
        let at = camera.project(on_the_tube, SIZE);
        assert_eq!(choose(&rocket, &drag, camera, at), Some(Choice::Node(Snap::Core(node))), "pitch {yaw}");
    }
    // Side on nothing changes: the tube's side (the near face, mid-tube) is a pod.
    let side = camera(-std::f32::consts::FRAC_PI_2, 0.0);
    let got = choose(&rocket, &drag, side, side.project(Vec3::new(-0.05, 0.0, 0.45), SIZE));
    assert!(matches!(got, Some(Choice::Surface(t)) if t.parent == tube), "{got:?}");
}

#[test]
fn a_part_that_cannot_stack_at_the_far_end_gets_what_it_got_before() {
    let (rocket, tube) = rocket();
    // A nose cone stacks only at the fore node: the tube's aft node is no choice, so the cursor on the tube makes a pod.
    let drag = drag(PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 });
    let camera = camera(0.0, 1.07);
    let choice = choose(&rocket, &drag, camera, camera.project(Vec3::new(0.0, 0.05, 0.45), SIZE));
    assert!(matches!(choice, Some(Choice::Surface(t)) if t.parent == tube), "{choice:?}");
}

/// The side view the end tests share: +z down the screen, 500 px per metre, node 0 at y = 275, node 1 at 375, node 2 at 625.
fn side() -> Camera {
    camera(-std::f32::consts::FRAC_PI_2, 0.0)
}

/// What the overlay decides for the cursor at `at`.
fn decide(rocket: &Rocket, drag: &Drag, at: Point) -> Option<(Choice, Option<End>)> {
    let overlay = Overlay {
        rocket,
        drag,
        camera: side(),
        cursor: None,
        snap_angle: 0,
        snap_step: 0.001,
        units: UnitSystem::default(),
        instance: None,
        copy: false,
        click: false,
    };
    overlay.decide(at, SIZE)
}

#[test]
fn a_long_part_held_past_the_aft_end_snaps_aft_not_to_a_joint_its_far_end_reaches() {
    let (mut rocket, _) = rocket();
    // A short switch band at the end: the joint ahead of it is 25.4 mm from the rocket's end.
    rocket.insert(2, PartKind::BodyTube { length: 0.0254, diameter: 0.1 }).unwrap();
    let drag = drag(PartKind::BodyTube { length: 0.6, diameter: 0.1 });
    // Held by its middle with the cursor 75 mm past the end: its fore end reaches 225 mm up into the stack, nearer the joint
    // than the end, but the part goes on the end the cursor is past.
    let at = side().project(Vec3::new(0.0, 0.0, 0.8), SIZE);
    assert_eq!(decide(&rocket, &drag, at), Some((Choice::Node(Snap::Core(3)), Some(End::Fore))));
}

#[test]
fn the_free_pose_holds_the_part_by_the_hold_point_under_the_cursor() {
    let camera = side();
    let at = Point::new(150.0, 500.0);
    let pose = free_pose(&camera, SIZE, at, 0.3, 0.1).unwrap();
    // Parallel to the rocket's axis, nose end towards the nose, the right length, the hold point (0.1 behind the fore face) under
    // the cursor.
    assert!((pose.aft - pose.fore - Vec3::Z * 0.3).length() < 1e-6);
    let held = camera.project(pose.fore + Vec3::Z * 0.1, SIZE);
    assert!(held.distance(at) < 1e-3, "{held:?}");
    // A hold point beyond the part is limited to it.
    let past = free_pose(&camera, SIZE, at, 0.3, 5.0).unwrap();
    assert!(camera.project(past.aft, SIZE).distance(at) < 1e-3);
}

#[test]
fn a_tube_held_by_its_middle_snaps_by_its_fore_end_at_the_last_node_with_the_cursor_half_a_tube_away() {
    let (rocket, _) = rocket();
    let drag = drag(PartKind::BodyTube { length: 0.3, diameter: 0.1 });
    // The fore end at the last node (x = 625): the cursor is 75 px, half the tube, aft of it. A tube is a metre-ish thing: the
    // cursor is nowhere near the node.
    let got = decide(&rocket, &drag, Point::new(200.0, 700.0));
    assert_eq!(got, Some((Choice::Node(Snap::Core(2)), Some(End::Fore))));
    // The cursor's own distance to the node is 75 px, well outside the 28.75 px disc.
    assert!(Point::new(200.0, 700.0).distance(Point::new(200.0, 625.0)) > 70.0);
}

#[test]
fn the_aft_end_snaps_at_a_joint_and_at_the_node_ahead_of_the_first_part() {
    let (rocket, _) = rocket();
    let drag = drag(PartKind::BodyTube { length: 0.3, diameter: 0.1 });
    // The aft end at the joint (x = 375): the cursor is 75 px fore of it, over the nose.
    assert_eq!(decide(&rocket, &drag, Point::new(200.0, 300.0)), Some((Choice::Node(Snap::Core(1)), Some(End::Aft))));
    // The fore end at the joint, too, either end serving a joint between parts.
    assert_eq!(decide(&rocket, &drag, Point::new(200.0, 450.0)), Some((Choice::Node(Snap::Core(1)), Some(End::Fore))));
    // The node ahead of the first part (x = 275) takes the aft end: on a rocket with no nose yet, a nose cone (0.2 m, 100 px)
    // held by its middle with its aft end there has the cursor 50 px fore of it.
    let mut bare = Rocket::default();
    bare.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let nose = self::drag(PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 });
    assert_eq!(decide(&bare, &nose, Point::new(200.0, 225.0)), Some((Choice::Node(Snap::Core(0)), Some(End::Aft))));
}

#[test]
fn the_aft_end_at_the_node_behind_the_last_part_and_the_fore_end_ahead_of_the_first_do_not_snap() {
    let (rocket, tube) = rocket();
    let drag = drag(PartKind::BodyTube { length: 0.3, diameter: 0.1 });
    // The aft end at the last node (x = 625): the cursor is 75 px fore of it, on the tube. Only a fore end can meet that node.
    let got = decide(&rocket, &drag, Point::new(200.0, 550.0));
    assert!(matches!(got, Some((Choice::Surface(t), None)) if t.parent == tube), "{got:?}");
    // The fore end at the node ahead of the first part (x = 275): the cursor is 75 px aft of it, over the nose. Only an aft end
    // can meet that node (the other nodes are further than their discs).
    let got = decide(&rocket, &drag, Point::new(200.0, 350.0));
    assert!(!matches!(got, Some((Choice::Node(Snap::Core(0)), _))), "{got:?}");
}

#[test]
fn the_centre_on_a_node_with_both_ends_far_away_snaps_there() {
    let (rocket, tube) = rocket();
    let drag = drag(PartKind::BodyTube { length: 0.3, diameter: 0.1 });
    // At 1500 px/m the joint's catch disc is 86 px and the cursor 60 px above it is inside. The ends are 225 px away, so none is caught,
    // but the part's centre (held by its middle) is in the disc: it stacks there rather than becoming a pod.
    let camera = Camera { scale: 1500.0, ..side() };
    let overlay = Overlay {
        rocket: &rocket,
        drag: &drag,
        camera,
        cursor: None,
        snap_angle: 0,
        snap_step: 0.001,
        units: UnitSystem::default(),
        instance: None,
        copy: false,
        click: false,
    };
    let joint = camera.project(Vec3::new(0.0, 0.0, 0.2), SIZE);
    let cursor = Point::new(joint.x + 60.0, joint.y);
    assert!(cursor.distance(joint) < 86.0);
    let got = overlay.decide(cursor, SIZE);
    assert_eq!(got, Some((Choice::Node(Snap::Core(1)), None)));
    let _ = tube;
}

#[test]
fn a_picked_up_part_is_held_where_it_was_grabbed() {
    let (rocket, _) = rocket();
    let mut drag = drag(PartKind::BodyTube { length: 0.3, diameter: 0.1 });
    // Held by the middle (a part from the bin), the fore end is 75 px fore of the cursor: with the cursor at x = 700 it is on the
    // last node (625).
    assert_eq!(decide(&rocket, &drag, Point::new(200.0, 700.0)), Some((Choice::Node(Snap::Core(2)), Some(End::Fore))));
    // Grabbed 0.02 m behind its fore face the fore end is 10 px fore of the cursor: 65 px past the node (beyond the 48 px of open
    // space), so nothing is caught; with the cursor 10 px aft of the node that end catches it.
    drag.hold = Drag::held(&drag.kind, Some(0.02));
    let got = decide(&rocket, &drag, Point::new(200.0, 700.0));
    assert!(!matches!(got, Some((Choice::Node(_), _))), "{got:?}");
    assert_eq!(decide(&rocket, &drag, Point::new(200.0, 635.0)), Some((Choice::Node(Snap::Core(2)), Some(End::Fore))));
    // Grabbed 0.28 m behind it (near its aft end) the fore end is 140 px fore of the cursor.
    drag.hold = Drag::held(&drag.kind, Some(0.28));
    assert_eq!(decide(&rocket, &drag, Point::new(200.0, 765.0)), Some((Choice::Node(Snap::Core(2)), Some(End::Fore))));
    // A grab beyond the part is limited to it.
    assert_eq!(Drag::held(&drag.kind, Some(9.0)), 0.3);
    assert_eq!(Drag::held(&drag.kind, Some(-1.0)), 0.0);
}

#[test]
fn the_decision_does_not_depend_on_where_the_snapped_ghost_is_drawn() {
    let (rocket, _) = rocket();
    let free = drag(PartKind::BodyTube { length: 0.3, diameter: 0.1 });
    // Snapped to the last node (the ghost is drawn there) or free (it is drawn at the cursor), the same cursor decides the same
    // thing: no flicker at the boundary of a catch disc.
    let snapped = Drag { snap: Some(2), ..free.clone() };
    for x in (640..720).step_by(5) {
        let at = Point::new(200.0, x as f32);
        assert_eq!(decide(&rocket, &free, at), decide(&rocket, &snapped, at), "x = {x}");
    }
}
