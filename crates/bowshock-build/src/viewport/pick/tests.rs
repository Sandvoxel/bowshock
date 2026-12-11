use super::*;
use bowshock_model::NoseShape;
use bowshock_model::{Bulkhead, Hole};
use std::f32::consts::FRAC_PI_2;

/// Side-on: the nose points left and +Z runs to the right.
fn side() -> Camera {
    Camera { target: Vec3::new(0.0, 0.0, 0.5), yaw: -FRAC_PI_2, pitch: 0.0, roll: 0.0, scale: 1000.0, ortho_blend: 1.0, upright: true, ..Camera::default() }
}

fn rocket() -> Rocket {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::Conical, length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    r
}

const SIZE: Size = Size::new(800.0, 600.0);
const LUG: RadialKind = RadialKind::LaunchLug { length: 0.1, diameter: 0.01 };

#[test]
fn picks_the_part_under_the_cursor() {
    let (r, cam) = (rocket(), side());
    let [nose, tube] = [r.parts()[0].id, r.parts()[1].id];
    // z = 0.1 is on the nose (half-radius 0.025 there), z = 0.4 on the tube; the target z = 0.5 is the screen centre.
    let at = |z: f32, y: f32| cam.project(Vec3::new(0.0, y, z), SIZE);
    assert_eq!(pick(&r, &cam, at(0.1, 0.0), SIZE), Some(Pick::Axial(nose)));
    assert_eq!(pick(&r, &cam, at(0.4, 0.04), SIZE), Some(Pick::Axial(tube)));
    // Above the surface, or beyond the aft end, misses.
    assert_eq!(pick(&r, &cam, at(0.4, 0.06), SIZE), None);
    assert_eq!(pick(&r, &cam, at(0.8, 0.0), SIZE), None);
    // Above the nose's slim tip but inside the tube's silhouette height.
    assert_eq!(pick(&r, &cam, at(0.02, 0.04), SIZE), None);
}

#[test]
fn an_eyebolt_picks_the_bulkhead_it_is_on() {
    use bowshock_model::{Bulkhead, Face, Hardware};
    let mut r = rocket();
    let tube = r.parts()[1].id;
    let disc = r.attach_internal(tube, 0.2, Bulkhead::new(0.006).with_hardware(Hardware::Eyebolt, Face::Aft).into()).unwrap();
    let bolt = r.bulkhead_pieces(disc).into_iter().find(|q| q.kind == PieceKind::Eyebolt).expect("an eyebolt");
    let station = r.part_station(disc).unwrap();
    // Aimed at the eye, clear of the disc behind it: the bolt is what the press lands on, and it picks the bulkhead.
    let z = (station + (bolt.fore.max(bolt.aft) - 0.002)) as f32;
    assert!(f64::from(z) > station + 0.006 + 0.001, "beyond the disc's aft face");
    let cam = side();
    let at = cam.project(Vec3::new(bolt.axis_offset as f32, 0.0, z), SIZE);
    assert_eq!(pick_inside(&r, &cam, at, SIZE, Inside::All), Some(Pick::Internal(disc)));
}

#[test]
fn the_sides_of_a_cup_pick_the_cup() {
    use bowshock_model::{Bulkhead, Cup};
    let (mut r, cam) = (rocket(), side());
    let tube = r.parts()[1].id;
    r.attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 }).unwrap();
    let cup = r.attach_internal(tube, 0.3 - 0.006, Bulkhead::new(0.006).into()).unwrap();
    let (station, bore) = (r.part_station(cup).unwrap(), r.inner_diameter_at(tube, 0.3).unwrap());
    // Between the mount's outer diameter and the bore, a little aft of the disc: only the cup's sides are there.
    let at = cam.project(Vec3::new(0.0, ((0.054 + bore) / 4.0) as f32, (station + 0.006 + 0.02) as f32), SIZE);
    assert_eq!(pick_inside(&r, &cam, at, SIZE, Inside::All), Some(Pick::Internal(cup)));
    assert_eq!(pick_inside(&r, &cam, at, SIZE, Inside::Only(cup)), Some(Pick::Internal(cup)));
    let off = r.bulkhead(cup).unwrap().with_cup(Cup::Off);
    assert!(r.set_internal_kind(cup, off.into()));
    assert_ne!(pick_inside(&r, &cam, at, SIZE, Inside::All), Some(Pick::Internal(cup)), "a plain disc has no sides");
}

#[test]
fn a_coupler_sticking_out_of_the_back_is_picked_there_in_the_solid_view() {
    let mut r = rocket();
    let tube = r.parts()[1].id;
    let coupler = r.attach_internal(tube, 0.4, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
    let (z0, z1) = r.part_span(coupler).unwrap();
    assert!(z1 > r.length() + 0.05, "it hangs out of the back ({z0}..{z1})");
    let cam = side();
    let at = |z: f32| cam.project(Vec3::new(0.0, 0.03, z), SIZE);
    // Behind the rocket the coupler is what the press is on; inside the tube the shell hides it.
    assert_eq!(pick(&r, &cam, at((r.length() + 0.03) as f32), SIZE), Some(Pick::Internal(coupler)));
    assert_eq!(pick(&r, &cam, at((r.length() - 0.05) as f32), SIZE), Some(Pick::Axial(tube)));
}

#[test]
fn picks_the_nearer_part_from_an_oblique_view() {
    let (r, mut cam) = (rocket(), side());
    cam.yaw = -1.0;
    cam.pitch = 0.4;
    let tube = r.parts()[1].id;
    assert_eq!(pick(&r, &cam, cam.project(Vec3::new(0.0, 0.0, 0.45), SIZE), SIZE), Some(Pick::Axial(tube)));
}

#[test]
fn flush_puts_the_part_against_the_nearer_end_of_its_tube() {
    let r = rocket();
    let tube = r.parts()[1].id;
    let at = |offset: f64| SurfaceTarget { parent: tube, offset, angle: 1.0, copy: 0 };
    // A 0.1 m lug on a 0.5 m tube: centred aft of the middle → aft edge on the aft end (offset 0.4); fore of it → offset 0.
    assert!((flush(&r, &LUG, at(0.3)).offset - 0.4).abs() < 1e-12);
    assert_eq!(flush(&r, &LUG, at(0.1)).offset, 0.0);
    assert_eq!(flush(&r, &LUG, at(0.3)).angle, 1.0);
}

#[test]
fn surface_target_snaps_angle_and_clamps_offset() {
    let (r, cam) = (rocket(), side());
    let tube = r.parts()[1].id;
    // Side-on from -X (yaw -90°): the visible side of the tube faces -X, which is angle 270° (0 is +Y, +X is 90°).
    let at = cam.project(Vec3::new(0.0, 0.0, 0.45), SIZE);
    let t = surface_target(&r, &cam, at, SIZE, &LUG, Snapping::default()).unwrap();
    assert_eq!(t.parent, tube);
    assert!((t.angle.to_degrees() - 270.0).abs() < 1e-3, "{}", t.angle.to_degrees());
    // The part's centre is under the cursor: station 0.45 is 0.25 into the tube, so a 0.1 long part starts at 0.2.
    assert!((t.offset - 0.2).abs() < 1e-3, "{}", t.offset);
    // Near the aft end the whole part is kept on the tube.
    let end = cam.project(Vec3::new(0.0, 0.0, 0.69), SIZE);
    assert!((surface_target(&r, &cam, end, SIZE, &LUG, Snapping::default()).unwrap().offset - 0.4).abs() < 1e-9);
    // Off the body: nothing; above the tube's top edge the ray grazes the silhouette from the side.
    assert!(surface_target(&r, &cam, cam.project(Vec3::new(0.0, 0.2, 0.45), SIZE), SIZE, &LUG, Snapping::default()).is_none());
    // Angle snap rounds the first copy's angle.
    let mut oblique = cam;
    oblique.yaw = -FRAC_PI_2 + 0.3;
    let free = surface_target(&r, &oblique, at, SIZE, &LUG, Snapping::default()).unwrap().angle.to_degrees();
    let snapped = surface_target(&r, &oblique, at, SIZE, &LUG, Snapping { angle: 45, station: None }).unwrap().angle.to_degrees();
    assert!((snapped / 45.0 - (snapped / 45.0).round()).abs() < 1e-9 && (snapped - free).abs() <= 22.5 + 1e-6);
}

#[test]
fn radial_parts_are_picked_with_their_instance() {
    let (mut r, cam) = (rocket(), side());
    let tube = r.parts()[1].id;
    // Four fins at the aft end of the tube: angles 0°, 90°, 180°, 270° (up, +X, down, -X).
    let fins = RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.05, sweep: 0.03, thickness: 0.003 };
    let id = r.attach_radial(tube, 0.4, 0.0, 4, fins).unwrap();
    // The upward fin (instance 0) stands above the tube: 0.05 radius + half the span.
    let up = cam.project(Vec3::new(0.0, 0.075, 0.62), SIZE);
    assert_eq!(pick(&r, &cam, up, SIZE), Some(Pick::Radial { id, instance: 0 }));
    let down = cam.project(Vec3::new(0.0, -0.075, 0.62), SIZE);
    assert_eq!(pick(&r, &cam, down, SIZE), Some(Pick::Radial { id, instance: 2 }));
    // Clear of every part.
    assert_eq!(pick(&r, &cam, cam.project(Vec3::new(0.0, 0.2, 0.62), SIZE), SIZE), None);
    // On the body away from the fins the tube is picked as before.
    assert_eq!(pick(&r, &cam, cam.project(Vec3::new(0.0, 0.0, 0.35), SIZE), SIZE), Some(Pick::Axial(tube)));
    // A lug and a button are hit near their middle.
    let lug = r.attach_radial(tube, 0.0, 1.5 * std::f64::consts::PI, 1, RadialKind::LaunchLug { length: 0.06, diameter: 0.012 }).unwrap();
    assert_eq!(pick(&r, &cam, cam.project(Vec3::new(-0.056, 0.0, 0.23), SIZE), SIZE), Some(Pick::Radial { id: lug, instance: 0 }));
}

#[test]
fn a_forward_swept_fin_is_picked_where_its_tip_is() {
    let (mut r, cam) = (rocket(), side());
    let tube = r.parts()[1].id;
    // Root chord 0.1 from station 0.4 to 0.5 (0.2 into the tube); the tip leads by 0.06: tip edge at stations 0.34 to 0.39.
    let fins = RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.1, sweep: -0.06, thickness: 0.003 };
    let id = r.attach_radial(tube, 0.2, 0.0, 4, fins).unwrap();
    let at = |z: f32, y: f32| cam.project(Vec3::new(0.0, y, z), SIZE);
    // Near the tip, ahead of the root (which starts at 0.4): the fin, not the tube.
    assert_eq!(pick(&r, &cam, at(0.365, 0.14), SIZE), Some(Pick::Radial { id, instance: 0 }));
    // The same height ahead of the tip is clear air.
    assert_eq!(pick(&r, &cam, at(0.3, 0.14), SIZE), None);
}

#[test]
fn sliding_follows_the_cursor_along_the_whole_rocket_and_keeps_the_angle() {
    let (r, cam) = (rocket(), side());
    let [nose, tube] = [r.parts()[0].id, r.parts()[1].id];
    let fins = RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.05, sweep: 0.03, thickness: 0.003 };
    // Anywhere on screen, even well above the body: the part's centre goes level with the cursor (station 0.45 is 0.25 into
    // the tube, so a 0.1 root chord starts at 0.2), at the angle it had.
    let level = |z: f32, y: f32| slide_target(&r, &cam, cam.project(Vec3::new(0.0, y, z), SIZE), SIZE, &fins, 1.25, None).unwrap();
    for y in [0.0, 0.3] {
        let t = level(0.45, y);
        assert!((t.offset - 0.2).abs() < 1e-3 && t.angle == 1.25 && t.parent == tube, "{t:?}");
    }
    // It moves on to whichever part is under the cursor along the axis, keeping its angle: here the nose (0 to 0.2).
    let on_nose = level(0.1, 0.0);
    assert_eq!((on_nose.parent, on_nose.angle), (nose, 1.25));
    // Fins may trail the aft end by up to three quarters of the root chord; a lug may not.
    assert!((level(5.0, 0.0).offset - (0.5 - 0.025)).abs() < 1e-9);
    assert!((slide_target(&r, &cam, cam.project(Vec3::new(0.0, 0.0, 5.0), SIZE), SIZE, &LUG, 0.0, None).unwrap().offset - 0.4).abs() < 1e-9);
    assert_eq!(level(-5.0, 0.0).offset, 0.0);
    // Looking straight down the axis there is nothing to slide along.
    let mut down = cam;
    (down.yaw, down.pitch) = (0.0, FRAC_PI_2);
    assert!(slide_target(&r, &down, Point::new(10.0, 10.0), SIZE, &fins, 0.0, None).is_none());
    assert!(slide_target(&Rocket::default(), &cam, Point::new(10.0, 10.0), SIZE, &fins, 0.0, None).is_none());
}

#[test]
fn ctrl_gives_the_coarse_step_and_otherwise_the_grid() {
    use iced::keyboard::Modifiers as M;
    assert_eq!(step(M::empty(), 0.001), Some(0.001));
    assert_eq!(step(M::SHIFT, 0.0005), Some(0.0005));
    assert_eq!(step(M::CTRL, 0.001), Some(0.005));
    assert_eq!(step(M::LOGO, 0.001), Some(0.005));
}

#[test]
fn handles_bounds_follow_the_part() {
    let (r, cam) = (rocket(), side());
    let b = screen_bounds(&cam, SIZE, 0.2, &r.parts()[1].kind);
    assert!((b.height - 500.0).abs() < 1.0 && (b.width - 100.0).abs() < 1.0);
}

#[test]
fn the_grid_locks_the_station_of_a_radial_part() {
    let (r, cam) = (rocket(), side());
    let tube = r.parts()[1].id;
    // Cursor at station 0.4537: a 0.1 long part centred there starts at 0.4037 (offset 0.2037 into the tube, which starts at
    // 0.2). On a 10 mm grid the fore edge goes to station 0.40 (offset 0.20); on a 1 mm grid, to 0.404.
    let at = cam.project(Vec3::new(0.0, 0.0, 0.4537), SIZE);
    let grid = slide_target(&r, &cam, at, SIZE, &LUG, 0.0, Some(0.010)).unwrap();
    assert!((grid.offset - 0.2).abs() < 1e-6 && grid.parent == tube, "{grid:?}");
    let fine = slide_target(&r, &cam, at, SIZE, &LUG, 0.0, Some(0.001)).unwrap();
    assert!((fine.offset - 0.204).abs() < 1e-6, "{fine:?}");
    let surface = surface_target(&r, &cam, at, SIZE, &LUG, Snapping { angle: 0, station: Some(0.010) }).unwrap();
    assert!((surface.offset - 0.2).abs() < 1e-6, "{surface:?}");
}

#[test]
fn an_internal_part_is_picked_over_the_shell_around_it_where_the_view_shows_it() {
    let (mut r, cam) = (rocket(), side());
    let tube = r.parts()[1].id;
    let kind = bowshock_model::InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.002, length: 0.2, motor_mount: true, overhang: 0.0 };
    let mount = r.attach_internal(tube, 0.1, kind).unwrap();
    let other = r.attach_internal(tube, 0.35, bowshock_model::InternalKind::Bulkhead(Bulkhead::new(0.01).with_hole(Hole::Solid))).unwrap();
    // The mount stands at stations 0.3 to 0.5, 0.02 either side of the axis.
    let on = cam.project(Vec3::new(0.0, 0.01, 0.4), SIZE);
    // Solid: the shell hides it, so the press is on the tube (what the old picking did everywhere).
    assert_eq!(pick_inside(&r, &cam, on, SIZE, Inside::Hidden), Some(Pick::Axial(tube)));
    // Cutaway and X-ray show every internal part: the press is on the mount, not the tube.
    assert_eq!(pick_inside(&r, &cam, on, SIZE, Inside::All), Some(Pick::Internal(mount)));
    // Only the selected internal part shows in Solid.
    assert_eq!(pick_inside(&r, &cam, on, SIZE, Inside::Only(mount)), Some(Pick::Internal(mount)));
    assert_eq!(pick_inside(&r, &cam, on, SIZE, Inside::Only(other)), Some(Pick::Axial(tube)));
    // Beside the mount, inside the tube, or past its end: the tube is what the press is on.
    assert_eq!(pick_inside(&r, &cam, cam.project(Vec3::new(0.0, 0.04, 0.4), SIZE), SIZE, Inside::All), Some(Pick::Axial(tube)));
    assert_eq!(pick_inside(&r, &cam, cam.project(Vec3::new(0.0, 0.01, 0.6), SIZE), SIZE, Inside::All), Some(Pick::Axial(tube)));
    // A thin bulkhead (10 mm at station 0.55, 8 px on screen) is hit too, and a fin standing out in front still wins.
    assert_eq!(pick_inside(&r, &cam, cam.project(Vec3::new(0.0, 0.03, 0.555), SIZE), SIZE, Inside::All), Some(Pick::Internal(other)));
    let fins = r.attach_radial(tube, 0.1, 0.0, 3, RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.06, sweep: 0.04, thickness: 0.003 }).unwrap();
    let fin = cam.project(Vec3::new(0.0, 0.08, 0.35), SIZE);
    assert_eq!(pick_inside(&r, &cam, fin, SIZE, Inside::All), Some(Pick::Radial { id: fins, instance: 0 }));
}

#[test]
fn the_stretch_of_a_motor_mount_outside_the_rocket_is_picked_in_every_view() {
    let (mut r, cam) = (rocket(), side());
    let tube = r.parts()[1].id;
    let kind = bowshock_model::InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.002, length: 0.2, motor_mount: true, overhang: 0.0 };
    let mount = r.attach_internal(tube, 0.1, kind).unwrap();
    // The tube ends at station 0.7: the mount (0.54 to 0.74) hangs 40 mm out of the back.
    r.move_internal(mount, tube, 0.34).unwrap();
    let at = |z: f32, y: f32| cam.project(Vec3::new(0.0, y, z), SIZE);
    // Solid hides the part inside the tube, but not the part behind it.
    assert_eq!(pick_inside(&r, &cam, at(0.72, 0.01), SIZE, Inside::Hidden), Some(Pick::Internal(mount)));
    assert_eq!(pick_inside(&r, &cam, at(0.6, 0.01), SIZE, Inside::Hidden), Some(Pick::Axial(tube)));
    assert_eq!(pick_inside(&r, &cam, at(0.72, 0.01), SIZE, Inside::All), Some(Pick::Internal(mount)));
    // Beside it there is nothing.
    assert_eq!(pick_inside(&r, &cam, at(0.72, 0.04), SIZE, Inside::Hidden), None);
}

#[test]
fn in_x_ray_whatever_is_drawn_inside_is_picked_over_the_shell_and_the_coupler_round_it() {
    use bowshock_model::{DeployEvent, Deployment, MassRole, MaterialId};
    let (mut r, cam) = (rocket(), side());
    let tube = r.parts()[1].id;
    // The tube runs from station 0.2 to 0.7. A coupler in its fore end (0.2 to 0.4) holds an altimeter box (0.25 to 0.3,
    // 9 mm either side of the axis side-on); a shock cord (0.45 to 0.53) runs on under a parachute packed over it (0.5 to 0.6).
    let coupler = r.attach_internal(tube, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
    r.move_internal(coupler, tube, 0.0).unwrap();
    let box_ = InternalKind::MassComponent { mass: 0.05, length: 0.05, diameter: Some(0.03), role: MassRole::Altimeter };
    let altimeter = r.attach_internal(tube, 0.05, box_).unwrap();
    let cord = r.attach_internal(tube, 0.25, InternalKind::ShockCord { length: 2.0, packed_length: 0.08 }).unwrap();
    let chute = InternalKind::Parachute {
        diameter: 0.6,
        cd: 0.8,
        line_count: 6,
        line_length: 0.6,
        line_material: MaterialId::BRAIDED_NYLON_2MM,
        packed_length: 0.1,
        packed_diameter: None,
        deploy: Deployment { event: DeployEvent::Apogee, delay: 0.0 },
    };
    let chute = r.attach_internal(tube, 0.3, chute).unwrap();
    let at = |z: f32, y: f32| cam.project(Vec3::new(0.0, y, z), SIZE);
    let x_ray = |z: f32, y: f32| pick_inside(&r, &cam, at(z, y), SIZE, Inside::All);
    // The cord where it is clear of the chute, across the width its zigzag swings; the chute where it is packed over it.
    assert_eq!(x_ray(0.47, 0.0), Some(Pick::Internal(cord)));
    assert_eq!(x_ray(0.47, 0.02), Some(Pick::Internal(cord)));
    assert_eq!(x_ray(0.52, 0.0), Some(Pick::Internal(chute)));
    // The altimeter, not the see-through coupler round it; the coupler beside the box and where nothing is inside it.
    assert_eq!(x_ray(0.27, 0.0), Some(Pick::Internal(altimeter)));
    assert_eq!(x_ray(0.27, 0.03), Some(Pick::Internal(coupler)));
    assert_eq!(x_ray(0.35, 0.0), Some(Pick::Internal(coupler)));
    // Solid hides them all in the tube.
    for z in [0.27, 0.35, 0.47, 0.52] {
        assert_eq!(pick_inside(&r, &cam, at(z, 0.0), SIZE, Inside::Hidden), Some(Pick::Axial(tube)));
    }
}

#[test]
fn rings_and_bulkheads_seen_end_on_are_picked_by_their_faces() {
    let (mut r, mut cam) = (rocket(), side());
    let tube = r.parts()[1].id;
    // Looking up the tube from aft, as a focused ring or bulkhead is shown: a ring with a Ø 40 mm hole at station 0.6, and a
    // bulkhead fore of it at 0.3.
    (cam.yaw, cam.pitch) = (0.0, -FRAC_PI_2);
    let ring = r.attach_internal(tube, 0.4, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Custom(0.04)))).unwrap();
    let bulkhead = r.attach_internal(tube, 0.1, InternalKind::Bulkhead(Bulkhead::new(0.01).with_hole(Hole::Solid))).unwrap();
    let at = |x: f32| cam.project(Vec3::new(x, 0.0, 0.5), SIZE);
    assert_eq!(pick_inside(&r, &cam, at(0.03), SIZE, Inside::All), Some(Pick::Internal(ring)));
    // Through the ring's hole: the bulkhead beyond it.
    assert_eq!(pick_inside(&r, &cam, at(0.0), SIZE, Inside::All), Some(Pick::Internal(bulkhead)));
}

#[test]
fn an_ejection_charge_against_a_bulkhead_is_picked_where_the_view_shows_it() {
    use bowshock_model::ChargeSetup;
    let (mut r, cam) = (rocket(), side());
    let tube = r.parts()[1].id;
    // The tube starts at station 0.2: a bulkhead at 0.3 to 0.31 with a 30 mm charge on its aft face (0.31 to 0.34).
    let bulkhead = r.attach_internal(tube, 0.1, InternalKind::Bulkhead(Bulkhead::new(0.01).with_hole(Hole::Solid))).unwrap();
    let charge = r.attach_internal(tube, 0.11, InternalKind::EjectionCharge { setup: ChargeSetup::default() }).unwrap();
    let at = |z: f32, y: f32| cam.project(Vec3::new(0.0, y, z), SIZE);
    assert_eq!(pick_inside(&r, &cam, at(0.325, 0.0), SIZE, Inside::All), Some(Pick::Internal(charge)));
    // On the bulkhead itself the pick is the bulkhead's.
    assert_eq!(pick_inside(&r, &cam, at(0.305, 0.0), SIZE, Inside::All), Some(Pick::Internal(bulkhead)));
}

#[test]
fn the_distance_from_the_rocket_is_zero_over_it_and_grows_off_its_surface() {
    let (r, cam) = (rocket(), side());
    let tube = r.parts()[1].id;
    let d = |z: f32, y: f32| stack_distance(&r, &cam, cam.project(Vec3::new(0.0, y, z), SIZE), SIZE, tube);
    assert_eq!((d(0.45, 0.0), d(0.45, 0.04), d(0.1, 0.0)), (0.0, 0.0, 0.0));
    // 0.09 m is 0.04 m (40 px at 1000 px/m) off the tube's surface; 0.1 m past the aft end is 100 px.
    assert!((d(0.45, 0.09) - 40.0).abs() < 1.0, "{}", d(0.45, 0.09));
    assert!((d(0.8, 0.0) - 100.0).abs() < 1.0, "{}", d(0.8, 0.0));
}
