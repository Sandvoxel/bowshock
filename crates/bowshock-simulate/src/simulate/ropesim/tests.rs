//! Tests of the rope and cloth simulation.

use std::sync::Arc;

use bowshock_model::Rocket;
use bowshock_sim::{EventKind, FlightResult, Sample};
use glam::DVec3;

use super::constraints::{capsule, closest_on_segment, closest_segments, end_pos, weighted_mean};
use super::topology::{Cloth, Stick, Topology};
use super::transition::{quat_from_wxyz, separation};
use super::{Baked, ClothFrame, Cursor, RigSim, RopeFrame, RopeKind, State, CORD_SEGMENTS, DOME_ANGLE, DT, MIN_MASS, STAGE_KICK, TAIL};
use crate::simulate::rig;
use crate::simulate::rig::tests::{deploy_time, dual, fly, two_stage_dual};

/// `rocket` flown in calm air and its rig baked.
fn baked(rocket: &Rocket) -> Baked {
    RigSim::bake(&rig::rig(rocket), &Arc::new(fly(rocket)))
}

/// The two-stage example rocket.
fn two_stage() -> Rocket {
    Rocket::from_bytes(include_bytes!("../../../../bowshock/assets/examples/two_stage.bowshock")).expect("the example loads")
}

/// When the last trajectory of `baked` ends.
fn last_landing(baked: &Baked) -> f64 {
    baked.sim.tracks.iter().map(|t| t.land).filter(|t| t.is_finite()).fold(0.0, f64::max)
}

/// Area of `cloth` projected across `dir` (signed, so folds cancel).
fn projected(baked: &Baked, cloth: &ClothFrame, dir: DVec3) -> f64 {
    let p = |i: u32| DVec3::from_array(cloth.positions[i as usize].map(f64::from));
    let sum: f64 = baked.canopy_triangles(cloth.canopy).as_chunks::<3>().0.iter().map(|t| (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).dot(dir) / 2.0).sum();
    sum.abs()
}

/// The inflated disc of canopy `c`: its mouth, a dome's skirt at [`DOME_ANGLE`] or half a streamer's width.
fn disc(baked: &Baked, c: usize) -> f64 {
    let canopy = &baked.sim.rig.canopies[c];
    let mouth = match canopy.streamer {
        Some(_) => canopy.diameter.max(0.01) / 2.0,
        None => canopy.diameter.max(0.05) / 2.0 / DOME_ANGLE * DOME_ANGLE.sin(),
    };
    std::f64::consts::PI * mouth.powi(2)
}

/// Length of `rope` over its rest length.
fn stretch(rope: &RopeFrame) -> f64 {
    let p: Vec<DVec3> = rope.points.iter().map(|p| DVec3::from_array(p.map(f64::from))).collect();
    p.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>() / rope.rest
}

/// Steps through every step of `baked` as a cursor does, calling `check` with the time and state after each.
fn walk(baked: &Baked, mut check: impl FnMut(&State)) {
    let mut s = baked.restored(0);
    while s.n < baked.sim.end {
        baked.step(&mut s);
        check(&s);
    }
}

#[test]
fn frames_are_the_same_however_the_time_is_reached() {
    let baked = baked(&dual(true));
    let result = baked.sim.result.clone();
    let main = deploy_time(&result, "Main") + 1.37;
    let drogue = deploy_time(&result, "Drogue") + 0.61;
    let first = baked.frame_at(main, 1.0);
    assert!(!first.canopies.is_empty() && !first.ropes.is_empty());
    let _ = baked.frame_at(drogue, 1.0);
    let _ = baked.frame_at(main + 3.0, 2.0);
    assert_eq!(baked.frame_at(main, 1.0), first, "frame_at gives the same frame after visiting other times");
    let mut cursor = Cursor::default();
    let mut t = main - 2.2;
    while t < main {
        let _ = cursor.advance_to(&baked, t, 1.0);
        t += 1.0 / 60.0;
    }
    assert_eq!(cursor.advance_to(&baked, main, 1.0), first, "playing up to a time gives the frame of jumping there");
    let _ = cursor.advance_to(&baked, drogue, 1.0);
    assert_eq!(cursor.advance_to(&baked, main, 1.0), first, "and jumping back and forth");
}

#[test]
fn ropes_stay_close_to_their_length_under_steady_descent() {
    let baked = baked(&dual(true));
    let result = baked.sim.result.clone();
    for (t, cords) in [(deploy_time(&result, "Drogue") + 5.0, 1), (deploy_time(&result, "Main") + 10.0, 2)] {
        let frame = baked.frame_at(t, 1.0);
        assert_eq!(frame.ropes.iter().filter(|r| r.kind == RopeKind::Cord).count(), cords, "at {t} s");
        assert_eq!(frame.ropes.iter().filter(|r| r.kind == RopeKind::Line).count(), 6 * cords, "six lines a canopy at {t} s");
        for rope in &frame.ropes {
            let stretch = stretch(rope);
            assert!(stretch < 1.03, "at {t} s a {:?} of {} m is {stretch} times its length", rope.kind, rope.rest);
        }
    }
}

#[test]
fn a_canopy_opens_from_its_bag_under_steady_descent() {
    let baked = baked(&dual(true));
    let result = baked.sim.result.clone();
    for (name, after) in [("Drogue", 5.0), ("Main", 10.0)] {
        let deploy = deploy_time(&result, name);
        let area = |t: f64| {
            let frame = baked.frame_at(t, 1.0);
            let cloth = frame.canopies.iter().find(|c| c.name == name).expect("the canopy is out");
            let air = baked.sim.tracks[0].at(t);
            let dir = (air.vel - air.wind).normalize();
            projected(&baked, cloth, dir) / disc(&baked, cloth.canopy)
        };
        let fresh = area(deploy + 2.0 * DT);
        assert!(fresh < 0.05, "{name} right out of the bag covers {fresh} of its disc");
        let open = area(deploy + after);
        assert!(open > 0.6, "{name} {after} s after deploying covers only {open} of its disc");
    }
}

#[test]
fn islands_ride_their_trajectories() {
    for tethered in [true, false] {
        let baked = baked(&dual(tethered));
        let mut checked = 0;
        walk(&baked, |s| {
            let Some(top) = baked.sim.topology(s.k) else { return };
            let t = s.n as f64 * DT;
            for island in &top.islands {
                let track = &baked.sim.tracks[island.track];
                if t > track.land - 2.0 {
                    continue;
                }
                let sticks = island.stick_particles();
                let centre = weighted_mean(&top.anchor[sticks.clone()], &s.x[sticks]);
                let off = centre.distance(track.at(t).pos);
                assert!(off < 0.01, "at {t} s an island's centre of mass is {off} m off its trajectory");
                checked += 1;
            }
        });
        assert!(checked > 1000, "{checked} checks");
    }
}

#[test]
fn each_stage_comes_apart_in_islands_on_its_own_trajectories() {
    let baked = baked(&two_stage_dual());
    let result = baked.sim.result.clone();
    let branch = |name: &str| result.branches.iter().position(|b| b.name == name).unwrap_or_else(|| panic!("no branch {name}"));
    let (booster, nose) = (branch("Booster"), branch("Nose cone to Payload bay + Drogue"));
    // Every island stays on its trajectory, and each of the three pieces under a canopy is one at some point.
    let mut seen = std::collections::BTreeSet::new();
    walk(&baked, |s| {
        let Some(top) = baked.sim.topology(s.k) else { return };
        let t = s.n as f64 * DT;
        for island in &top.islands {
            let track = &baked.sim.tracks[island.track];
            if t > track.land - 2.0 {
                continue;
            }
            let sticks = island.stick_particles();
            let off = weighted_mean(&top.anchor[sticks.clone()], &s.x[sticks]).distance(track.at(t).pos);
            assert!(off < 0.01, "at {t} s the island of {:?} is {off} m off its trajectory", island.src);
            seen.insert(island.src.branch());
        }
    });
    assert!(seen.contains(&None) && seen.contains(&Some(booster)) && seen.contains(&Some(nose)), "{seen:?}");
    // Under the mains: the sustainer's cord on the main track ties its band to its tube; each canopy rides its piece.
    let frame = baked.frame_at(deploy_time(&result, "Main") + 5.0, 1.0);
    let cords: Vec<&RopeFrame> = frame.ropes.iter().filter(|r| r.kind == RopeKind::Cord).collect();
    assert_eq!(cords.len(), 1);
    assert_eq!(cords[0].branch, None);
    assert!((cords[0].rest - 3.0).abs() < 1e-9);
    let on: Vec<(&str, Option<usize>)> = frame.canopies.iter().map(|c| (c.name.as_str(), c.branch)).collect();
    for want in [("Drogue", Some(nose)), ("Main", None)] {
        assert!(on.contains(&want), "{want:?} not in {on:?}");
    }
    let booster_out = result.branches[booster].trajectory.events.iter().find(|e| e.kind == EventKind::Deploy("Booster main".to_string())).unwrap().t;
    let frame = baked.frame_at(booster_out + 5.0, 1.0);
    assert!(
        frame.canopies.iter().any(|c| c.name == "Booster main" && c.branch == Some(booster)),
        "{:?}",
        frame.canopies.iter().map(|c| (&c.name, c.branch)).collect::<Vec<_>>()
    );
    assert!(frame.ropes.iter().all(|r| r.kind != RopeKind::Cord), "the booster's joints have no cord");
}

/// The deepest any two sections of an island overlap and the deepest any rope or fabric particle is inside a section
/// (its own attachment's neighbourhood left out), in `top` at positions `x`.
fn overlaps(top: &Topology, x: &[DVec3]) -> (f64, f64) {
    let (mut sections, mut particles) = (0.0f64, 0.0f64);
    for island in &top.islands {
        for i in island.sticks.clone() {
            let (a1, b1, r1, _) = capsule(x, &top.sticks[i]);
            for j in i + 1..island.sticks.end {
                let (a2, b2, r2, _) = capsule(x, &top.sticks[j]);
                let (u, t) = closest_segments(a1, b1, a2, b2);
                sections = sections.max(r1 + r2 - a1.lerp(b1, u).distance(a2.lerp(b2, t)));
            }
            for p in island.loose_particles() {
                if top.exempt[p] != i as u32 + 1 {
                    particles = particles.max(r1 - x[p].distance(a1.lerp(b1, closest_on_segment(a1, b1, x[p]))));
                }
            }
        }
    }
    (sections, particles)
}

#[test]
fn nothing_is_lost_buried_or_passed_through_over_a_whole_flight() {
    for (name, rocket) in [("dual", dual(true)), ("loose", dual(false)), ("two stage", two_stage()), ("two stage dual deploy", two_stage_dual())] {
        let baked = baked(&rocket);
        let mut checked = 0;
        walk(&baked, |s| {
            let t = s.n as f64 * DT;
            for (i, p) in s.x.iter().enumerate() {
                assert!(p.is_finite() && p.z >= -1e-3, "{name} at {t} s: particle {i} of {} is at {p}", s.x.len());
            }
            assert!(s.v.iter().all(|v| v.is_finite()) && s.q.iter().all(|q| q.is_finite()));
            let Some(top) = baked.sim.topology(s.k).filter(|_| t > baked.sim.steps[s.k].t + 0.5) else { return };
            let (sections, particles) = overlaps(top, &s.x);
            assert!(sections < 0.005, "{name} at {t} s: two sections overlap by {sections} m");
            assert!(particles < 0.005, "{name} at {t} s: a rope or fabric particle is {particles} m inside a section");
            checked += 1;
        });
        assert!(name == "two stage" || checked > 1000, "{name}: {checked} checks");
        let end = baked.end();
        let mut t = 0.0;
        while t <= end {
            let frame = baked.frame_at(t, 1.0);
            let points = frame.ropes.iter().flat_map(|r| r.points.iter()).chain(frame.canopies.iter().flat_map(|c| c.positions.iter()));
            for p in points {
                assert!(p.iter().all(|c| c.is_finite()) && p[2] >= -1e-3, "at {t} s: {p:?}");
            }
            assert!(frame.bodies.iter().all(|b| b.position.iter().all(|c| c.is_finite())));
            t += 0.5;
        }
    }
}

#[test]
fn the_air_moves_the_sections() {
    let rocket = dual(true);
    let result = Arc::new(fly(&rocket));
    let rig = rig::rig(&rocket);
    let with = RigSim::new(&rig, &result).run();
    let mut still = RigSim::new(&rig, &result);
    still.body_drag = false;
    let without = still.run();
    let t = deploy_time(&result, "Drogue") + 5.0;
    let (a, b) = (with.frame_at(t, 1.0), without.frame_at(t, 1.0));
    assert_eq!(a.bodies.len(), b.bodies.len());
    let moved = a.bodies.iter().zip(&b.bodies).map(|(p, q)| DVec3::from_array(p.position).distance(DVec3::from_array(q.position))).fold(0.0, f64::max);
    let turned = a
        .bodies
        .iter()
        .zip(&b.bodies)
        .map(|(p, q)| (quat_from_wxyz(p.attitude) * DVec3::X).angle_between(quat_from_wxyz(q.attitude) * DVec3::X))
        .fold(0.0, f64::max);
    assert!(moved > 0.05 || turned > 0.1, "drag on the sections moves them {moved} m and turns them {turned} rad");
}

#[test]
fn canopies_lie_on_the_ground_after_landing() {
    for tethered in [true, false] {
        let baked = baked(&dual(tethered));
        let frame = baked.frame_at(last_landing(&baked) + TAIL, 1.0);
        assert!(!frame.canopies.is_empty());
        for cloth in &frame.canopies {
            let top = cloth.positions.iter().map(|p| p[2]).fold(0.0, f32::max);
            assert!(top < 0.5, "{} still reaches {top} m", cloth.name);
        }
    }
}

/// Over terrain the pieces rest on it, not on the pad's level: on rising ground (the flight was flown flat) and on falling
/// ground, with nothing under the ground and the canopies lying on it.
#[test]
fn the_rig_comes_to_rest_on_the_terrain() {
    let rocket = dual(true);
    let result = Arc::new(fly(&rocket));
    let [e, n] = result.summary.landing_position;
    let len = e.hypot(n).max(1.0);
    for slope in [0.04, -0.04] {
        let mut rig = rig::rig(&rocket);
        let (ux, uy) = (e / len, n / len);
        rig.ground = rig::Ground(Some(Arc::new(bowshock_sim::terrain::Terrain::sampled(0.0, 5_000.0, move |x, y| slope * (x * ux + y * uy)))));
        let ground = rig.ground.clone();
        let baked = RigSim::bake(&rig, &result);
        let frame = baked.frame_at(last_landing(&baked) + TAIL, 1.0);
        let under = |p: [f32; 3]| f64::from(p[2]) - ground.at(f64::from(p[0]), f64::from(p[1]));
        let points: Vec<[f32; 3]> = frame
            .ropes
            .iter()
            .flat_map(|r| r.points.iter().copied())
            .chain(frame.canopies.iter().flat_map(|c| c.positions.iter().copied()))
            .chain(frame.bodies.iter().map(|b| b.position.map(|v| v as f32)))
            .collect();
        assert!(!points.is_empty());
        for p in &points {
            assert!(under(*p) > -0.05, "slope {slope}: {p:?} is {:.2} m under the ground", -under(*p));
        }
        for cloth in &frame.canopies {
            let top = cloth.positions.iter().map(|p| under(*p)).fold(f64::MIN, f64::max);
            assert!(top < 0.6, "slope {slope}: {} still reaches {top:.2} m above the ground", cloth.name);
        }
        let lowest = frame.bodies.iter().map(|b| under(b.position.map(|v| v as f32))).fold(f64::MAX, f64::min);
        assert!(lowest < 0.5, "slope {slope}: the bodies rest on the ground, lowest {lowest:.2} m above it");
    }
}

#[test]
#[ignore = "prints the dual-deploy rig over time, for tuning"]
fn prints_the_dual_deploy_rig_over_time() {
    let started = std::time::Instant::now();
    let baked = baked(&dual(true));
    let bake = started.elapsed();
    let result = baked.sim.result.clone();
    println!(
        "bake {bake:?} to {:.1} s, {} snapshots; drogue {:.2} s, main {:.2} s",
        baked.end(),
        baked.snapshots.len(),
        deploy_time(&result, "Drogue"),
        deploy_time(&result, "Main")
    );
    let mut t = deploy_time(&result, "Drogue") - 0.5;
    while t <= baked.end() {
        let frame = baked.frame_at(t, 1.0);
        let air = baked.sim.tracks[0].at(t);
        let dir = (air.vel - air.wind).try_normalize().unwrap_or(DVec3::NEG_Z);
        let areas: Vec<String> = frame
            .canopies
            .iter()
            .map(|c| {
                format!(
                    "{} {:.2} top {:.2}",
                    c.name,
                    projected(&baked, c, dir) / disc(&baked, c.canopy),
                    c.positions.iter().map(|p| p[2]).fold(f32::MIN, f32::max)
                )
            })
            .collect();
        let cords: Vec<String> = frame.ropes.iter().filter(|r| r.kind == RopeKind::Cord).map(|r| format!("{:.3}", stretch(r))).collect();
        let lines = frame.ropes.iter().filter(|r| r.kind == RopeKind::Line).map(stretch).fold(0.0, f64::max);
        // Each body: its nose's vertical component and its pivot's height over the trajectory.
        let bodies: Vec<String> =
            frame.bodies.iter().map(|b| format!("{:+.2}@{:+.2}", (quat_from_wxyz(b.attitude) * DVec3::X).z, b.position[2] - air.pos.z)).collect();
        println!(
            "{t:7.2} s  v {:6.1}  z {:7.1}  {}  cords {}  lines max {lines:.3}  bodies {}",
            air.vel.z,
            air.pos.z,
            areas.join(", "),
            cords.join(" "),
            bodies.join(" ")
        );
        t += if t < deploy_time(&result, "Drogue") + 3.0 || (t - deploy_time(&result, "Main")).abs() < 4.0 { 0.25 } else { 2.0 };
    }
}

/// How canopy `cloth` of `s` sits: its apex's height over its confluence (m), the tilt (deg) of its vector area (the triangles'
/// area vectors summed) from `+z`, and the share of its fabric (by area) whose outward normal points up.
fn stance(baked: &Baked, s: &State, cloth: &Cloth) -> (f64, f64, f64) {
    let mesh = &baked.sim.meshes[cloth.canopy];
    let base = cloth.fabric as usize;
    let confluence = end_pos(&s.x, cloth.confluence);
    let (mut vector, mut up, mut total) = (DVec3::ZERO, 0.0, 0.0);
    for t in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| s.x[base + i as usize]);
        let area = (b - a).cross(c - a) / 2.0;
        vector += area;
        total += area.length();
        if area.z > 0.0 {
            up += area.length();
        }
    }
    (s.x[base].z - confluence.z, vector.angle_between(DVec3::Z).to_degrees(), up / total.max(1e-12))
}

/// A straight still-air descent at sea-level density from 1000 m, sampled every 0.05 s to `end` (landing): falling at `speed(t)`
/// m/s nose level, `recovery_cd_area` `cda(t)`, CG at station `cg`, and a deployment of each of `deploys` (time, device name).
fn descent(end: f64, cg: f64, speed: impl Fn(f64) -> f64, cda: impl Fn(f64) -> f64, deploys: &[(f64, &str)]) -> FlightResult {
    let dt = 0.05;
    let mut z = 1000.0;
    let mut samples = Vec::new();
    for i in 0..=(end / dt).round() as usize {
        let t = i as f64 * dt;
        if i > 0 {
            z -= (speed(t - dt) + speed(t)) / 2.0 * dt;
        }
        let v = speed(t);
        samples.push(Sample {
            t,
            position: [0.0, 0.0, z],
            velocity: [0.0, 0.0, -v],
            altitude: z,
            speed: v,
            air_speed: v,
            vertical_velocity: -v,
            air_density: 1.225,
            recovery_cd_area: cda(t),
            cg,
            attitude: [1.0, 0.0, 0.0, 0.0],
            ..Sample::default()
        });
    }
    let event = |t: f64, kind: EventKind| bowshock_sim::Event { t, kind, altitude: 0.0, stage: None };
    let mut events: Vec<bowshock_sim::Event> = deploys.iter().map(|&(t, name)| event(t, EventKind::Deploy(name.to_string()))).collect();
    events.push(event(end, EventKind::Landing));
    FlightResult { trajectory: bowshock_sim::Trajectory { samples, events }, ..FlightResult::default() }
}

/// A share of the way from 0 to 1 over `from..from + span`, clamped.
fn ramp(t: f64, from: f64, span: f64) -> f64 {
    ((t - from) / span).clamp(0.0, 1.0)
}

/// One section (nose cone and tube, 3 in across) with a 0.9 m parachute "Chute" packed in its aft half that opens no joint.
fn single() -> Rocket {
    let mut r = Rocket::default();
    r.insert(0, bowshock_model::PartKind::NoseCone { shape: bowshock_model::NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 })
        .unwrap();
    let tube = r.insert(1, bowshock_model::PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
    let chute = bowshock_model::InternalKind::Parachute {
        diameter: 0.9,
        cd: 0.8,
        line_count: 6,
        line_length: 0.9,
        line_material: bowshock_model::MaterialId::BRAIDED_NYLON_2MM,
        packed_length: 0.1,
        packed_diameter: None,
        deploy: bowshock_model::Deployment { event: bowshock_model::DeployEvent::Apogee, delay: 0.0 },
    };
    let id = r.attach_internal(tube, 0.4, chute).unwrap();
    r.set_name(id, Some("Chute".to_string()));
    r.set_device_joint(id, bowshock_model::JointChoice::Closed);
    r
}

/// The state of `baked` at `t`, as a cursor reaches it.
fn state_at(baked: &Baked, t: f64) -> State {
    let mut cursor = Cursor::default();
    let _ = cursor.advance_to(baked, t, 1.0);
    cursor.state.expect("a state")
}

/// Every stick end of `s` in `top`: the highest (m).
fn highest_stick(top: &Topology, s: &State) -> f64 {
    top.sticks.iter().flat_map(|st| [s.x[st.p as usize].z, s.x[st.p as usize + 1].z]).fold(f64::MIN, f64::max)
}

/// The times (s) from `from` to 20 s, every `step`, that the lone canopy of `baked` is below its body, leaning past 20 degrees or
/// turned over, counting only from `settled` on.
fn upright_failures(baked: &Baked, from: f64, step: f64, settled: f64) -> Vec<f64> {
    let mut wrong = Vec::new();
    let mut t = from;
    while t < 20.0 {
        let s = state_at(baked, t);
        let top = baked.sim.topology(s.k).expect("simulated");
        let cloth = &top.cloths[0];
        let (rise, tilt, up) = stance(baked, &s, cloth);
        let above = s.x[cloth.fabric as usize].z - highest_stick(top, &s);
        println!("{t:5.1} s: apex {rise:+.2} m over the confluence, {above:+.2} m over the body, tilt {tilt:.0} deg, {up:.2} upright");
        if t >= settled && (rise <= 0.0 || above <= 0.0 || tilt >= 20.0 || up <= 0.8) {
            wrong.push(t);
        }
        t += step;
    }
    wrong
}

#[test]
fn a_canopy_streams_upright_above_the_body_it_carries() {
    let rocket = single();
    let rig = rig::rig(&rocket);
    assert_eq!((rig.sections.len(), rig.canopies.len()), (1, 1), "{:?}", rig.canopies);
    let cda = rig.canopies[0].cd_area;
    let result = Arc::new(descent(20.0, rig.dry_cg(0, 0), |_| 8.0, |t| cda * ramp(t, 0.5, 1.0), &[(0.5, "Chute")]));
    let baked = RigSim::bake(&rig, &result);
    let wrong = upright_failures(&baked, 5.0, 1.0, 5.0);
    assert!(wrong.is_empty(), "below the body, leaning past 20 deg or turned over at {wrong:?} s");
}

/// A canopy out while the body still rises streams below it, and turns over to stream above once the body falls.
#[test]
fn a_canopy_out_on_the_way_up_turns_over_once_the_body_falls() {
    let rocket = single();
    let rig = rig::rig(&rocket);
    let cda = rig.canopies[0].cd_area;
    // Out at 0.3 s while still rising at 7 m/s, so it streams out below; falling at 8 m/s from 1.8 s.
    let result = Arc::new(descent(20.0, rig.dry_cg(0, 0), |t| (9.81 * t - 10.0).min(8.0), |t| cda * ramp(t, 0.3, 1.0), &[(0.3, "Chute")]));
    let baked = RigSim::bake(&rig, &result);
    let wrong = upright_failures(&baked, 0.5, 0.5, 6.0);
    assert!(wrong.is_empty(), "below the body, leaning past 20 deg or turned over at {wrong:?} s");
}

/// The main opening above a drogue slows the rig from 25 to 6.5 m/s: the drogue still streams above its tie on the cord,
/// right way up.
#[test]
fn a_drogue_keeps_streaming_above_its_tie_under_the_main() {
    let rocket = dual(true);
    let rig = rig::rig(&rocket);
    let cda = |name: &str| rig.canopies.iter().find(|c| c.name == name).unwrap().cd_area;
    let (drogue, main) = (cda("Drogue"), cda("Main"));
    // Under the drogue at 25 m/s, then the main opens at 6 s and the rig slows to 6.5 m/s.
    let speed = |t: f64| if t < 6.0 { 25.0 } else { 6.5 + 18.5 * (-(t - 6.0) / 0.4).exp() };
    let area = |t: f64| drogue * ramp(t, 0.5, 0.5) + main * ramp(t, 6.0, 1.0);
    let result = Arc::new(descent(26.0, rig.dry_cg(0, 2), speed, area, &[(0.5, "Drogue"), (6.0, "Main")]));
    let baked = RigSim::bake(&rig, &result);
    let mut wrong = Vec::new();
    let mut t = 6.5;
    while t < 26.0 {
        let s = state_at(&baked, t);
        let top = baked.sim.topology(s.k).expect("simulated");
        for cloth in &top.cloths {
            let name = &rig.canopies[cloth.canopy].name;
            let (rise, tilt, up) = stance(&baked, &s, cloth);
            println!("{t:5.1} s: {name:6} apex {rise:+.2} m over its tie, tilt {tilt:3.0} deg, {up:.2} upright");
            let lean = if name == "Main" { 20.0 } else { 45.0 };
            if t >= 10.0 && (rise <= 0.0 || tilt >= lean || up <= 0.6) {
                wrong.push((t, name.clone()));
            }
        }
        t += 0.5;
    }
    assert!(wrong.is_empty(), "under its tie, leaning too far or turned over: {wrong:?}");
}

/// The dual-deploy rig under its main in a 5 m/s wind with `turbulence`, sampled every 0.25 s: the main's RMS tilt (deg), the
/// least section tilt spread (standard deviation, deg) and the largest cord bend (deg, first to last segment).
fn liveliness(turbulence: bowshock_sim::Turbulence) -> (f64, f64, f64) {
    let rocket = dual(true);
    let launch = bowshock_sim::Launch { wind_speed: 5.0, turbulence, ..bowshock_sim::Launch::default() };
    let input =
        bowshock_sim::from_model::sim_input(&rocket, &bowshock_motors::MotorDb::bundled(), bowshock_sim::from_model::Phase::Full, launch).expect("it flies");
    let result = Arc::new(bowshock_sim::simulate(&input));
    let rig = rig::rig(&rocket);
    let baked = RigSim::bake(&rig, &result);
    let main = deploy_time(&result, "Main");
    let (mut tilt, mut count, mut bend) = (0.0, 0.0, 0.0f64);
    let mut sections: Vec<Vec<f64>> = Vec::new();
    let mut cursor = Cursor::default();
    let mut t = main + 5.0;
    while t < baked.sim.tracks[0].land - 3.0 {
        let _ = cursor.advance_to(&baked, t, 1.0);
        let s = cursor.state.as_ref().unwrap();
        let top = baked.sim.topology(s.k).unwrap();
        let cloth = top.cloths.iter().find(|c| rig.canopies[c.canopy].name == "Main").unwrap();
        tilt += stance(&baked, s, cloth).1.powi(2);
        count += 1.0;
        sections.resize(top.sticks.len(), Vec::new());
        for (i, st) in top.sticks.iter().enumerate() {
            sections[i].push((s.x[st.p as usize] - s.x[st.p as usize + 1]).angle_between(DVec3::Z).to_degrees().min(180.0));
        }
        for cord in &top.cords {
            let points: Vec<DVec3> = std::iter::once(end_pos(&s.x, cord.a))
                .chain(s.x[cord.start as usize..cord.start as usize + CORD_SEGMENTS - 1].iter().copied())
                .chain(std::iter::once(end_pos(&s.x, cord.b)))
                .collect();
            let (first, last) = (points[1] - points[0], points[points.len() - 1] - points[points.len() - 2]);
            bend = bend.max(first.angle_between(last).to_degrees());
        }
        t += 0.25;
    }
    let spread = |a: &Vec<f64>| {
        let mean = a.iter().sum::<f64>() / a.len() as f64;
        (a.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / a.len() as f64).sqrt()
    };
    ((tilt / count).sqrt(), sections.iter().map(spread).fold(f64::INFINITY, f64::min), bend)
}

/// Under the main in a gusty wind the canopy swings, the sections tilt and keep moving, and the cords bend; in still air the
/// canopy still swings (it is unstable near zero angle of attack), within the same band of a real canopy's swing.
#[test]
fn a_descent_in_gusts_keeps_the_rig_moving() {
    let (tilt, section, bend) = liveliness(bowshock_sim::Turbulence::Med);
    println!("turbulence Med: main tilt RMS {tilt:.1} deg, least section tilt spread {section:.1} deg, cords bend up to {bend:.0} deg");
    assert!((4.0..=15.0).contains(&tilt), "the main swings {tilt} deg RMS");
    assert!(section > 1.0, "a section's tilt varies by only {section} deg");
    assert!(bend > 5.0, "the cords stay straight: {bend} deg");
    let (calm, _, _) = liveliness(bowshock_sim::Turbulence::Off);
    println!("turbulence Off: main tilt RMS {calm:.1} deg");
    assert!((1.0..=15.0).contains(&calm), "in still air the main swings {calm} deg RMS");
}

/// Under a drogue tied on the cord near the booster, the two sides hang apart along the cord, never touching.
#[test]
fn under_a_drogue_on_a_cord_the_two_sides_hang_apart() {
    let rocket = dual(true);
    let rig = rig::rig(&rocket);
    let drogue = rig.canopies.iter().find(|c| c.name == "Drogue").unwrap().cd_area;
    let result = Arc::new(descent(20.0, rig.dry_cg(0, 2), |_| 25.0, |t| drogue * ramp(t, 0.5, 0.5), &[(0.5, "Drogue")]));
    let baked = RigSim::bake(&rig, &result);
    let cord = rig.joints[1].cord;
    let (mut least_apart, mut least_gap) = (f64::INFINITY, f64::INFINITY);
    walk(&baked, |s| {
        let t = s.n as f64 * DT;
        let Some(top) = baked.sim.topology(s.k).filter(|_| (3.5..20.0).contains(&t)) else { return };
        let [one, two] = [&top.sticks[0], &top.sticks[1]];
        let middle = |st: &Stick| (s.x[st.p as usize] + s.x[st.p as usize + 1]) / 2.0;
        let (a1, b1, r1, _) = capsule(&s.x, one);
        let (a2, b2, r2, _) = capsule(&s.x, two);
        let (u, v) = closest_segments(a1, b1, a2, b2);
        least_gap = least_gap.min(a1.lerp(b1, u).distance(a2.lerp(b2, v)) - r1 - r2);
        if t >= 6.0 {
            least_apart = least_apart.min((middle(one).z - middle(two).z).abs());
        }
        if s.n % 240 == 0 {
            println!("{t:5.1} s: middles {:+.2} and {:+.2} m, gap {:.2} m", middle(one).z - 1000.0 + 25.0 * t, middle(two).z - 1000.0 + 25.0 * t, least_gap);
        }
    });
    println!("least vertical separation {least_apart:.2} m ({:.0} % of the {cord} m cord), least gap {least_gap:.3} m", least_apart / cord * 100.0);
    assert!(least_apart > 0.4 * cord, "the two sides hang only {least_apart} m apart on a {cord} m cord");
    assert!(least_gap > 0.0, "the two sides touch: {least_gap} m");
}

/// Prints a document's rig and, every half second, each island's canopies (height of the confluence over the trajectory,
/// the apex over the confluence, tilt, share of fabric facing downstream) and sticks.
#[test]
#[ignore = "prints a document's rig under its canopies: BOWSHOCK_RIG_DOC=<file.ork|file.bowshock>, else the dual-deploy fixture"]
fn prints_a_documents_rig() {
    let rocket = match std::env::var("BOWSHOCK_RIG_DOC") {
        Ok(path) if path.ends_with(".ork") => bowshock_model::ork::import_file(&path).expect("the design imports").rocket,
        Ok(path) => Rocket::from_bytes(&std::fs::read(&path).expect("the document reads")).expect("the document loads"),
        Err(_) => dual(true),
    };
    let rig = rig::rig(&rocket);
    println!("sections {:#?}\njoints {:#?}\ncanopies {:#?}", rig.sections, rig.joints, rig.canopies);
    // The document's first flight's conditions (wind, rail), as the app flies it; calm air without one.
    let launch = rocket
        .flights()
        .first()
        .map_or_else(bowshock_sim::Launch::default, |def| bowshock_app_core::flight::launch_of(&bowshock_app_core::flight::Spec::of(def)));
    let input =
        bowshock_sim::from_model::sim_input(&rocket, &bowshock_motors::MotorDb::bundled(), bowshock_sim::from_model::Phase::Full, launch).expect("it flies");
    let result = Arc::new(bowshock_sim::simulate(&input));
    println!("descent {:?}", result.summary.descent_rates);
    for (i, b) in result.branches.iter().enumerate() {
        println!("branch {i} {} {:?} from {:.2} s", b.name, b.kind, b.start);
    }
    let started = std::time::Instant::now();
    let baked = RigSim::bake(&rig, &result);
    println!("bake {:?}", started.elapsed());
    let mut events: Vec<(f64, String)> = result.trajectory.events.iter().map(|e| (e.t, format!("{:?}", e.kind))).collect();
    for b in &result.branches {
        events.extend(b.trajectory.events.iter().map(|e| (e.t, format!("{} {:?}", b.name, e.kind))));
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("events {events:?}");
    let mut cursor = Cursor::default();
    let mut t = 0.0;
    while t <= baked.end() {
        let _ = cursor.advance_to(&baked, t, 1.0);
        let s = cursor.state.as_ref().unwrap();
        if let Some(top) = baked.sim.topology(s.k) {
            for (ii, island) in top.islands.iter().enumerate() {
                let air = baked.sim.tracks[island.track].at(t);
                let canopies: Vec<String> = top
                    .cloths
                    .iter()
                    .filter(|c| c.island == ii)
                    .map(|c| {
                        let (rise, tilt, up) = stance(&baked, s, c);
                        let at = end_pos(&s.x, c.confluence).z - air.pos.z;
                        format!("{} @{at:+.2} rise {rise:+.2} tilt {tilt:3.0} up {up:.2}", rig.canopies[c.canopy].name)
                    })
                    .collect();
                let sticks: Vec<String> = top.sticks[island.sticks.clone()]
                    .iter()
                    .map(|st| {
                        let (f, a) = (s.x[st.p as usize], s.x[st.p as usize + 1]);
                        format!("{}-{} fore {:+.2} aft {:+.2}", st.first, st.last, f.z - air.pos.z, a.z - air.pos.z)
                    })
                    .collect();
                println!("{t:7.2} {:?} v {:+6.1}  {}  | {}", island.src, air.vel.z, canopies.join("; "), sticks.join("; "));
            }
        }
        t += 0.5;
    }
}

#[test]
#[ignore = "measures the bake and frame_at, run with --release"]
fn measures_the_bake_and_frames() {
    for (name, rocket) in [("dual", dual(true)), ("loose", dual(false)), ("two stage", two_stage())] {
        let result = Arc::new(fly(&rocket));
        let rig = rig::rig(&rocket);
        let started = std::time::Instant::now();
        let baked = RigSim::bake(&rig, &result);
        let bake = started.elapsed();
        let (mut worst, mut total, mut count) = (std::time::Duration::ZERO, std::time::Duration::ZERO, 0);
        let mut t = 0.37;
        while t < baked.end() {
            let started = std::time::Instant::now();
            let _ = baked.frame_at(t, 1.0);
            let took = started.elapsed();
            worst = worst.max(took);
            total += took;
            count += 1;
            t += 0.73;
        }
        let mut cursor = Cursor::default();
        let started = std::time::Instant::now();
        let mut t = 0.0;
        let mut frames = 0;
        while t < baked.end() {
            let _ = cursor.advance_to(&baked, t, 1.0);
            t += 1.0 / 60.0;
            frames += 1;
        }
        let play = started.elapsed() / frames;
        let particles = baked.sim.topologies.iter().flatten().map(|t| t.w.len()).max().unwrap_or(0);
        println!(
            "{name}: flight {:.1} s, {particles} particles, bake {bake:?}; frame_at mean {:?} worst {worst:?}; playback {play:?} per frame",
            baked.end(),
            total / count
        );
    }
}

/// The sides' velocities (fore, aft), the sticks' masses and the trajectory's velocity when the first joint of `rocket`'s
/// rig to open has `energy` joules of charge, right after it opens (before the first step moves anything).
fn parted(rocket: &Rocket, energy: Option<f64>) -> (DVec3, DVec3, f64, f64, DVec3) {
    let mut rig = rig::rig(rocket);
    let result = Arc::new(fly(rocket));
    let first = rig::timeline(&rig, &result).steps[1].open.iter().position(Option::is_some).expect("a joint opens first");
    rig.joints[first].ejection = energy;
    let baked = RigSim::bake(&rig, &result);
    let k = baked.sim.steps.iter().position(|s| s.open[first].is_some()).expect("the joint opens");
    let t = baked.sim.steps[k].t;
    let mut s = baked.restored(0);
    baked.sim.transition(&mut s, k, t);
    let top = baked.sim.topology(k).expect("the opened rig is simulated");
    let fore = top.sticks.iter().find(|st| (st.first..=st.last).contains(&first)).expect("a stick fore of the joint");
    let aft = top.sticks.iter().find(|st| (st.first..=st.last).contains(&(first + 1))).expect("a stick aft of the joint");
    let vel = baked.sim.tracks[0].at(t).vel;
    (s.v[fore.p as usize], s.v[aft.p as usize], fore.mass, aft.mass, vel)
}

#[test]
fn a_joint_parts_at_the_speed_its_charge_gives_and_keeps_the_momentum() {
    let rocket = dual(true);
    let mut speeds = Vec::new();
    for energy in [2.0, 8.0, 40.0] {
        let (vf, va, mf, ma, vel) = parted(&rocket, Some(energy));
        let momentum = (mf * (vf - vel) + ma * (va - vel)).length();
        assert!(momentum < 1e-9 * (mf + ma), "{energy} J: the momentum changes by {momentum}");
        let speed = (vf - va).length();
        let expected = bowshock_model::relative_speed(energy, mf, ma);
        assert!((speed - expected).abs() < 1e-9, "{energy} J parts the sides at {speed} m/s, not {expected}");
        assert!((vf - vel).dot(va - vel) < 0.0, "the sides move opposite ways about the trajectory");
        speeds.push(speed);
    }
    assert!(speeds[0] < speeds[1] && speeds[1] < speeds[2], "a bigger charge parts them faster: {speeds:?}");
    // Energy is what the sides gain: half the reduced mass times the relative speed squared.
    let (vf, va, mf, ma, _) = parted(&rocket, Some(8.0));
    assert!((0.5 * mf * ma / (mf + ma) * (vf - va).length_squared() - 8.0).abs() < 1e-9);
    // A joint with no charge worked out (a stage's separation) parts at the constant kick.
    let (vf, va, ..) = parted(&rocket, None);
    assert!(((vf - va).length() - STAGE_KICK).abs() < 1e-9);
}

#[test]
fn the_kick_conserves_momentum_and_guards_masses() {
    for (energy, fore, aft) in [(5.0, 1.0, 3.0), (5.0, 3.0, 1.0), (0.0, 1.0, 1.0), (5.0, 0.0, 2.0)] {
        let (f, a) = separation(Some(energy), fore, aft);
        let (fore, aft) = (fore.max(MIN_MASS), aft.max(MIN_MASS));
        assert!(f.is_finite() && a.is_finite() && f >= 0.0 && a >= 0.0);
        assert!((fore * f - aft * a).abs() < 1e-9 * (fore + aft), "momentum of {energy} J on {fore} and {aft} kg");
        assert!((f + a - bowshock_model::relative_speed(energy, fore, aft)).abs() < 1e-9);
    }
    let (f, a) = separation(None, 2.0, 6.0);
    assert!((f + a - STAGE_KICK).abs() < 1e-12 && f > a, "the light side goes faster");
}

#[test]
fn a_hard_ejection_keeps_the_cord_in_one_piece() {
    let rocket = dual(true);
    let mut rig = rig::rig(&rocket);
    let result = Arc::new(fly(&rocket));
    for joint in &mut rig.joints {
        joint.ejection = Some(150.0);
    }
    let baked = RigSim::bake(&rig, &result);
    let t = deploy_time(&result, "Drogue");
    let mut worst = 0.0_f64;
    for dt in [0.05, 0.1, 0.2, 0.4, 0.8, 1.6, 3.0] {
        let frame = baked.frame_at(t + dt, 1.0);
        assert!(frame.ropes.iter().all(|r| r.points.iter().all(|p| p.iter().all(|c| c.is_finite()))), "finite at {dt} s");
        assert!(frame.bodies.iter().all(|b| b.position.iter().all(|c| c.is_finite())), "bodies finite at {dt} s");
        for rope in &frame.ropes {
            worst = worst.max(stretch(rope));
        }
    }
    assert!(worst < 1.5, "a cord stretches to {worst} times its length");
}
