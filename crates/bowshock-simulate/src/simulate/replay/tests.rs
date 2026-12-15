use std::sync::Arc;

use bowshock_app_core::render::mesh::{Marks, Mesh};
use bowshock_model::Rocket;
use bowshock_sim::{Branch, BranchKind, Event, EventKind, FlightResult, Sample, Trajectory};
use bowshock_ui::camera::Camera;
use bowshock_ui::widgets::plot::SeriesColor;
use glam::{DVec3, Vec3};
use iced::{Color, Point, Size};

use super::camera::{follow_frame, pose_bounds, EYE_CLEARANCE, FOLLOW_ROCKET_SHARE, FOLLOW_SHARE, MIN_ROCKET_PX};
use super::draw::clear_of;
use super::labels::{body_labels, event_labels};
use super::rigged::{instances, rope_and_cloth, spread, spread_pose, Rigged, CORD_MIN_PX, CORD_SIDES};
use super::space::{model_matrix, sample_at, to_view, to_view_f32};
use super::view::TINT;
use super::{follow_target, path_of, Replay, ReplayMsg, ShownFlight};
use crate::simulate::rig::{self, BodyPose, Pose};
use crate::simulate::ropesim::{Baked, RigSim, RopeFrame, RopeKind, SimFrame};
use bowshock_ui::ui::hull;

#[test]
fn an_eye_under_rising_terrain_is_lifted_to_stand_over_it() {
    let mut replay = Replay::new();
    let size = Size::new(800.0, 600.0);
    let flat = replay.camera;
    assert_eq!(replay.above_ground(flat, size), flat, "no terrain: nothing to stand over");
    // Ground 40 m over the pad's level everywhere, a camera aimed at the pad's level.
    replay.set_ground(Some(Arc::new(bowshock_sim::terrain::Terrain::sampled(0.0, 5000.0, |_, _| 40.0))));
    let lifted = replay.above_ground(Camera { target: Vec3::ZERO, scale: 10.0, ..flat }, size);
    let eye = lifted.eye(size);
    assert!(-eye.z >= 40.0 + EYE_CLEARANCE - 0.01, "the eye is {} m up", -eye.z);
    // One already above it is left alone.
    let high = Camera { target: Vec3::new(0.0, 0.0, -100.0), scale: 10.0, ..flat };
    assert_eq!(replay.above_ground(high, size), high);
}

/// An empty flight's rig baked (nothing to simulate: one snapshot).
fn empty_bake(result: &Arc<FlightResult>) -> Baked {
    RigSim::bake(&rig::rig(&Rocket::default()), result)
}

#[test]
fn each_shown_flight_is_baked_once_per_rig_and_stale_bakes_are_dropped() {
    let result = Arc::new(FlightResult::default());
    let flights = [ShownFlight { name: "A", color: SeriesColor::Series(1), result: &result }];
    let mut replay = Replay::new();
    assert!(replay.bake_requests(&flights).is_empty(), "no rig yet");
    let rocket = Rocket::default();
    replay.sync_mesh(&rocket, 1);
    let requests = replay.bake_requests(&flights);
    assert_eq!(requests.len(), 1);
    assert!(replay.bake_requests(&flights).is_empty(), "already on its way");
    let key = requests[0].0;
    let baked = Arc::new(empty_bake(&result));
    replay.update(ReplayMsg::Baked(key, Some(baked.clone())), &flights, 0);
    assert!(replay.bake_of(&result).is_some() && replay.baking.is_empty());
    assert!(replay.bake_requests(&flights).is_empty(), "baked");
    replay.refresh(&flights, 0);
    assert!(replay.bakes[0].life.is_some() && replay.bakes[0].drawn.is_some(), "the frames follow the time shown");
    // The document changed: the old rig's bake goes, a new one is asked for, and the old one landing late is not kept.
    replay.sync_mesh(&rocket, 2);
    assert_eq!(replay.bake_requests(&flights).len(), 1);
    assert!(replay.bakes.is_empty());
    replay.update(ReplayMsg::Baked(key, Some(baked)), &flights, 0);
    assert!(replay.bake_of(&result).is_none());
    // A stopped worker frees its key to be asked for again.
    let pending = replay.baking[0];
    replay.update(ReplayMsg::Baked(pending, None), &flights, 0);
    assert_eq!(replay.bake_requests(&flights).len(), 1);
}

#[test]
fn baked_cords_are_tubes_and_lines_ribbons_never_thinner_than_a_pixel() {
    let result = Arc::new(FlightResult::default());
    let baked = empty_bake(&result);
    let rope = |kind| RopeFrame { points: vec![[0.0, 0.0, 10.0], [0.0, 0.0, 11.0], [0.0, 0.0, 12.0]], kind, branch: None, rest: 2.0 };
    let frame = SimFrame { ropes: vec![rope(RopeKind::Cord), rope(RopeKind::Line)], ..SimFrame::default() };
    let rigs = [Rigged::Sim { frame: &frame, baked: &baked, scale: 1.0 }, Rigged::Pose(Pose::default())];
    let camera = Camera { target: Vec3::new(0.0, 0.0, -11.0), scale: 50.0, ..Camera::upright() };
    let size = Size::new(800.0, 600.0);
    let g = rope_and_cloth(&rigs, &[Color::WHITE; 2], &camera, Vec3::ZERO, size, &bowshock_ui::tokens::DARK).expect("the baked flight draws");
    // The cord: `CORD_SIDES` facets of two triangles over each of its two segments; the line: two triangles per segment.
    assert_eq!(g.indices.len() / 3, CORD_SIDES * 2 * 2 + 2 * 2);
    // At 50 px/m the cord's real 5 mm radius would be a quarter of a pixel: it is drawn `CORD_MIN_PX` wide instead.
    let first = to_view_f32([0.0, 0.0, 10.0]);
    let radius = g.vertices[..CORD_SIDES].iter().map(|p| (Vec3::from(p.position) - first).length()).fold(0.0, f32::max);
    assert!((2.0 * radius * 50.0 - CORD_MIN_PX).abs() < 1e-3, "{radius}");
    // A flight still on its kinematic rig draws nothing here.
    assert!(rope_and_cloth(&rigs[1..], &[Color::WHITE], &camera, Vec3::ZERO, size, &bowshock_ui::tokens::DARK).is_none());
}

/// An event at `t` (stage `stage`).
fn event(t: f64, kind: EventKind, stage: Option<usize>) -> Event {
    Event { t, kind, altitude: 0.0, stage }
}

/// A sample at `t` at `altitude` (m up).
fn at_height(t: f64, altitude: f64) -> Sample {
    Sample { t, altitude, position: [0.0, 0.0, altitude], ..Sample::default() }
}

/// A two-stage flight: the booster drops at 1.2 s, coasts up to its highest point at 2 s, opens a chute named like the
/// sustainer's and lands at 30 s; a nose cone is released at 50 s (no separation on the main path) and lands at 70 s.
fn two_stage() -> FlightResult {
    let main = vec![
        event(0.0, EventKind::Ignition, Some(0)),
        event(1.0, EventKind::Burnout, Some(0)),
        event(1.2, EventKind::Separation, Some(0)),
        event(1.5, EventKind::Ignition, Some(1)),
        event(3.0, EventKind::Burnout, Some(1)),
        event(10.0, EventKind::Apogee, None),
        event(10.0, EventKind::Deploy("Main".to_string()), None),
        event(60.0, EventKind::Landing, None),
    ];
    let booster = Branch {
        name: "Booster".to_string(),
        start: 1.2,
        trajectory: Trajectory {
            samples: vec![at_height(1.2, 50.0), at_height(2.0, 60.0), at_height(30.0, 0.0)],
            events: vec![
                event(1.2, EventKind::Separation, Some(0)),
                event(4.0, EventKind::Deploy("Main".to_string()), None),
                event(30.0, EventKind::Landing, None),
            ],
        },
        ..Branch::default()
    };
    let nose = Branch {
        kind: BranchKind::Body,
        name: "Nose cone".to_string(),
        start: 50.0,
        trajectory: Trajectory { samples: vec![at_height(50.0, 100.0), at_height(70.0, 0.0)], events: vec![event(70.0, EventKind::Landing, None)] },
        ..Branch::default()
    };
    FlightResult {
        trajectory: Trajectory { samples: vec![at_height(0.0, 0.0), at_height(60.0, 0.0)], events: main },
        branches: vec![booster, nose],
        ..FlightResult::default()
    }
}

#[test]
fn replay_can_seek_to_a_separated_body_after_the_main_body_lands() {
    let result = Arc::new(two_stage());
    let flights = [ShownFlight { name: "Two-stage", color: SeriesColor::Series(1), result: &result }];
    let mut replay = Replay::new();
    assert_eq!(replay.update(ReplayMsg::Seek(68.0), &flights, 0), Some(68.0));
    assert_eq!(replay.update(ReplayMsg::Seek(f64::MAX), &flights, 0), Some(70.0));
}

#[test]
fn event_labels_name_the_stages_and_each_separated_body() {
    let labels = event_labels(&two_stage());
    let named: Vec<(Option<usize>, f64, &str)> = labels.iter().map(|l| (l.branch, l.t, l.name.as_str())).collect();
    assert_eq!(
        named,
        [
            (None, 1.0, "Burnout 1"),
            (None, 1.2, "Separation 1"),
            (None, 1.5, "Ignition 2"),
            (None, 3.0, "Burnout 2"),
            (None, 10.0, "Apogee"),
            (None, 10.0, "Main"),
            (None, 60.0, "Landing"),
            // The main path marks the booster's separation; its highest point has no event; its chute shares a name.
            (Some(0), 2.0, "Booster apogee"),
            (Some(0), 4.0, "Booster Main"),
            (Some(0), 30.0, "Booster landing"),
            // A released body: nothing on the main path marks it, and it only falls.
            (Some(1), 50.0, "Nose cone separation"),
            (Some(1), 70.0, "Nose cone landing"),
        ]
    );
}

#[test]
fn a_chosen_body_is_followed_once_it_has_separated() {
    let result = two_stage();
    assert_eq!(follow_target(&result, None, 5.0), None);
    assert_eq!(follow_target(&result, Some(0), 1.0), None, "before the separation the camera stays on the flight");
    assert_eq!(follow_target(&result, Some(0), 1.2), Some(0));
    assert_eq!(follow_target(&result, Some(1), 20.0), None);
    assert_eq!(follow_target(&result, Some(1), 55.0), Some(1));
    assert_eq!(follow_target(&result, Some(5), 55.0), None, "a body the flight does not have");
    assert_eq!(path_of(&result, Some(0)).len(), 3);
    assert_eq!(path_of(&result, None).len(), 2);
    // Choosing a body follows it, from the overview too.
    let mut replay = Replay { follow: false, ..Replay::new() };
    replay.update(ReplayMsg::Body(Some(0)), &[], 0);
    assert!(replay.follow && replay.body == Some(0));
}

#[test]
fn the_body_choice_names_the_sustainer_and_shortens_long_branch_names() {
    let mut result = two_stage();
    result.summary.body = "Rocket + Drogue Parachute".to_string();
    result.branches[1].name = "Rocket + Drogue Parachute + Light HP Parachute".to_string();
    let full = Some(result.branches[1].name.clone());
    assert_eq!(
        body_labels(&result),
        [
            (None, "Sustainer".to_string(), Some("Rocket + Drogue Parachute".to_string())),
            (Some(0), "Booster".to_string(), None),
            (Some(1), "Rocket + Drogue P…".to_string(), full),
        ]
    );
    // Without a dropped stage the flight is the rocket.
    result.branches.remove(0);
    assert_eq!(body_labels(&result)[0].1, "Rocket");
}

#[test]
fn exaggerated_bodies_start_apart_as_stacked_and_close_in_on_their_paths() {
    // The booster drops 2 m below the sustainer's reference at 1 s; by 3 s it is 200 m below.
    let mut result = two_stage();
    result.trajectory.samples = vec![at_height(1.0, 100.0), at_height(3.0, 300.0)];
    result.branches.truncate(1);
    result.branches[0].start = 1.0;
    result.branches[0].trajectory.samples = vec![at_height(1.0, 98.0), at_height(3.0, 100.0)];
    // At the separation the pieces sit ten times as far apart drawn ten times life size: 20 m, the booster below.
    let at_start = spread(&result, 1.0, 10.0)[0];
    assert!((at_start - DVec3::new(0.0, 0.0, -18.0)).length() < 1e-9, "{at_start}");
    // Far apart, nearly on their paths.
    let later = spread(&result, 3.0, 10.0)[0];
    assert!(later.z < 0.0 && later.z > -1.0 && later.x == 0.0, "{later}");
    // Before the separation and at life size nothing moves.
    assert_eq!(spread(&result, 0.5, 10.0)[0], DVec3::ZERO);
    assert_eq!(spread(&result, 2.0, 1.0)[0], DVec3::ZERO);
    // The move applies to the branch's pieces only.
    let body = |branch| BodyPose { parts: (0, 1), pivot: 0.0, position: [0.0, 0.0, 100.0], attitude: [1.0, 0.0, 0.0, 0.0], branch };
    let mut pose = Pose { bodies: vec![body(None), body(Some(0))], canopies: Vec::new(), cords: Vec::new(), flame: None, puffs: Vec::new() };
    spread_pose(&mut pose, &[at_start]);
    assert_eq!(pose.bodies[0].position, [0.0, 0.0, 100.0]);
    assert_eq!(pose.bodies[1].position, [0.0, 0.0, 82.0]);
}

/// A sample at `t` at `position` with CG station `cg` and `attitude`.
fn sample(t: f64, position: [f64; 3], cg: f64, attitude: [f64; 4]) -> Sample {
    Sample { t, position, cg, attitude, ..Sample::default() }
}

#[test]
fn a_vertical_launch_stands_the_nose_above_the_cg() {
    let h = 0.5f64.sqrt();
    // Body x (the nose) straight up: a rotation of -90 degrees about north.
    let (position, cg, scale) = ([3.0, 4.0, 50.0], 0.8, 2.0);
    let m = model_matrix(position, [h, 0.0, -h, 0.0], cg, scale);
    let at_cg = m.transform_point3(Vec3::new(0.0, 0.0, 0.8));
    let nose = m.transform_point3(Vec3::ZERO);
    assert!((at_cg - to_view(position)).length() < 1e-4, "the CG sits at the sample's position: {at_cg:?}");
    let expected = to_view(position) + Vec3::new(0.0, 0.0, -0.8 * scale);
    assert!((nose - expected).length() < 1e-4, "the nose is cg * scale above the CG (viewport -Z is up): {nose:?} vs {expected:?}");
    // The upright camera's screen-up is viewport -Z, so the nose projects above the CG.
    let size = Size::new(800.0, 600.0);
    let camera = Camera { target: at_cg, scale: 100.0, ..Camera::upright() };
    assert!(camera.project(nose, size).y < camera.project(at_cg, size).y);
}

#[test]
fn the_pivot_station_lands_on_the_position_and_the_rest_scales_about_it() {
    // Identity attitude: the nose points east.
    let (position, pivot, scale) = ([10.0, -2.0, 30.0], 1.5, 3.0);
    let m = model_matrix(position, [1.0, 0.0, 0.0, 0.0], pivot, scale);
    assert!((m.transform_point3(Vec3::new(0.0, 0.0, 1.5)) - to_view(position)).length() < 1e-4);
    // The nose tip is `pivot * scale` east of it; a station 1 m aft of the pivot `scale` metres west.
    let nose = m.transform_point3(Vec3::ZERO);
    assert!((nose - (to_view(position) + Vec3::new(4.5, 0.0, 0.0))).length() < 1e-4, "{nose:?}");
    let aft = m.transform_point3(Vec3::new(0.0, 0.0, 2.5));
    assert!((aft - (to_view(position) - Vec3::new(3.0, 0.0, 0.0))).length() < 1e-4, "{aft:?}");
}

#[test]
fn following_frames_the_rig_and_keeps_the_rocket_large() {
    let size = Size::new(800.0, 600.0);
    // A rocket alone, 1.5 m: the frame fits its box to 45% of the smaller side, which is more than the floor.
    let pose = Pose {
        bodies: vec![BodyPose { parts: (0, 1), pivot: 0.8, position: [0.0, 0.0, 100.0], attitude: [1.0, 0.0, 0.0, 0.0], branch: None }],
        ..Pose::default()
    };
    let (min, max) = pose_bounds(&pose, 1.5, None).unwrap();
    let (target, scale) = follow_frame(min, max, 1.5, size);
    assert!((target - to_view([0.0, 0.0, 100.0])).length() < 1e-4);
    assert!((scale - FOLLOW_SHARE * 600.0 / (1.5 * 3f32.sqrt())).abs() < 1e-3, "{scale}");
    assert!(1.5 * scale > MIN_ROCKET_PX, "the rocket is drawn life size");
    // A long cord up to a canopy: the frame pulls back to fit it, centred between them, but not past the floor.
    let cord = vec![[0.0, 0.0, 100.0], [0.0, 0.0, 106.0]];
    let rigged = Pose { cords: vec![rig::CordPose { points: cord, branch: None }], ..pose.clone() };
    let (min, max) = pose_bounds(&rigged, 1.5, None).unwrap();
    let (target, wide) = follow_frame(min, max, 1.5, size);
    assert!(wide < scale && (target.z - to_view([0.0, 0.0, 102.625]).z).abs() < 1e-3, "{wide} {target:?}");
    let (_, far) = follow_frame(Vec3::splat(-500.0), Vec3::splat(500.0), 1.5, size);
    assert!((far - FOLLOW_ROCKET_SHARE * 600.0 / 1.5).abs() < 1e-3);
    assert!(pose_bounds(&Pose::default(), 1.5, None).is_none());
    // A dropped stage flying its own path far away is not framed: the camera stays on the flight, unless it follows the stage.
    let far_stage = BodyPose { position: [800.0, 0.0, 20.0], branch: Some(0), ..pose.bodies[0] };
    let dropped = Pose { bodies: vec![pose.bodies[0], far_stage], ..Pose::default() };
    assert_eq!(pose_bounds(&dropped, 1.5, None), pose_bounds(&pose, 1.5, None));
    let (min, max) = pose_bounds(&dropped, 1.5, Some(0)).unwrap();
    assert!(((min + max) / 2.0 - to_view([800.0, 0.0, 20.0])).length() < 1e-4);
    assert!(pose_bounds(&dropped, 1.5, Some(1)).is_none());
}

#[test]
fn every_body_of_every_flight_is_one_tinted_instance() {
    let body = |pivot: f64| BodyPose { parts: (0, 1), pivot, position: [0.0, 0.0, 10.0], attitude: [1.0, 0.0, 0.0, 0.0], branch: None };
    let one = Pose { bodies: vec![body(0.5)], ..Pose::default() };
    let two = Pose { bodies: vec![body(0.2), body(0.8)], ..Pose::default() };
    let tints = [[1.0, 0.0, 0.0, TINT], [0.0, 0.0, 1.0, TINT]];
    let drawn = instances([(&one.bodies[..], tints[0], 1.0), (&two.bodies[..], tints[1], 2.0)].into_iter(), DVec3::ZERO);
    assert_eq!(drawn.len(), 3);
    assert_eq!(drawn.iter().map(|i| i.tint).collect::<Vec<_>>(), [tints[0], tints[1], tints[1]]);
    assert!(drawn.iter().all(|i| i.parts == (0, 1)), "each draws its body's parts");
    // Measured from a point 10 m up (the scene's origin), a body there has its pivot station at the origin.
    let local = instances([(&one.bodies[..], tints[0], 1.0)].into_iter(), DVec3::new(0.0, 0.0, 10.0));
    assert!(local[0].model.transform_point3(Vec3::new(0.0, 0.0, 0.5)).length() < 1e-6);
}

#[test]
fn a_body_draws_its_own_parts_with_what_is_mounted_in_them() {
    // Nose (0.3) | fore tube (0.5) | switch band (25 mm) | aft tube (0.6), the band's coupler 0.3 long: the mesh tags the
    // coupler with the band, shoulders and all, and its tubes with nothing of it.
    let mut r = Rocket::default();
    let nose = bowshock_model::PartKind::NoseCone { shape: bowshock_model::NoseShape::TangentOgive, length: 0.3, diameter: 0.0762, tip_radius: 0.0 };
    r.insert(0, nose).unwrap();
    r.insert(1, bowshock_model::PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let band = r.insert(2, bowshock_model::PartKind::BodyTube { length: 0.025, diameter: 0.0762 }).unwrap();
    r.insert(3, bowshock_model::PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
    let coupler =
        r.attach_internal(band, 0.0, bowshock_model::InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.3, bay: None }).unwrap();
    r.move_internal(coupler, band, -0.1375).unwrap();
    let mesh = Mesh::from_rocket(&r, Marks::default());
    let owned = |owner: f32| mesh.vertices.iter().filter(move |v| v.owner == owner);
    let (lo, hi) = owned(2.0).fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| (lo.min(v.position[2]), hi.max(v.position[2])));
    assert!(lo < 0.665 && hi > 0.96, "the band's parts reach {lo} to {hi}: both shoulders");
    assert!(owned(1.0).all(|v| v.position[2] <= 0.8 + 1e-4) && owned(3.0).all(|v| v.position[2] >= 0.825 - 1e-4), "the tubes hold none of it");
    assert_eq!(owned(0.0).count() + owned(1.0).count() + owned(2.0).count() + owned(3.0).count(), mesh.vertices.len(), "every vertex has an owner");
}

#[test]
fn the_hull_of_a_square_and_its_centre_is_the_square() {
    let pts = [(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0), (1.0, 1.0), (1.0, 0.0)].map(|(x, y)| Point::new(x, y)).to_vec();
    let h = hull(pts);
    assert_eq!(h.len(), 4, "{h:?}");
    assert!(!h.contains(&Point::new(1.0, 1.0)));
}

#[test]
fn a_path_stops_on_the_circle_round_the_rocket() {
    let line = [0.0, 10.0, 20.0, 28.0].map(|x| Point::new(x, 0.0)).to_vec();
    let rocket = Point::new(30.0, 0.0);
    assert_eq!(clear_of(line.clone(), rocket, 5.0, true), [0.0, 10.0, 20.0, 25.0].map(|x| Point::new(x, 0.0)));
    // The path ahead starts on the circle and goes on from the first point outside it.
    let ahead = [32.0, 40.0, 50.0].map(|x| Point::new(x, 0.0)).to_vec();
    assert_eq!(clear_of(ahead, rocket, 5.0, false), [35.0, 40.0, 50.0].map(|x| Point::new(x, 0.0)));
    assert!(clear_of(vec![Point::new(29.0, 0.0)], rocket, 5.0, true).is_empty());
}

#[test]
fn sampling_between_two_attitudes_stays_unit_and_halves_the_position() {
    let h = 0.5f64.sqrt();
    let a = sample(0.0, [0.0, 0.0, 0.0], 1.0, [1.0, 0.0, 0.0, 0.0]);
    // The same turn written with the opposite sign: interpolation must take the short way.
    let b = sample(2.0, [10.0, -4.0, 20.0], 0.9, [-h, 0.0, -h, 0.0]);
    let m = sample_at(&[a, b], 1.0).unwrap();
    let n = m.attitude.iter().map(|c| c * c).sum::<f64>().sqrt();
    assert!((n - 1.0).abs() < 1e-12, "unit quaternion: {:?}", m.attitude);
    assert_eq!(m.position, [5.0, -2.0, 10.0]);
    assert!((m.cg - 0.95).abs() < 1e-12);
    // Half way along the short arc from identity to a quarter turn about y: an eighth turn.
    let angle = 2.0 * m.attitude[0].abs().acos();
    assert!((angle - std::f64::consts::FRAC_PI_4).abs() < 1e-9, "{angle}");
    assert!(sample_at(&[], 1.0).is_none());
    assert_eq!(sample_at(&[a, b], 5.0).unwrap().position, b.position);
}
