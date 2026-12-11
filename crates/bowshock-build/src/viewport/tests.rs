use super::view::dropped_from;
use super::*;
use glam::IVec3;
use iced::Vector;

/// Runs `message` and lands any animation at its goal.
fn run(view: &mut View, message: Message) {
    view.camera_update(message, true);
    view.settle();
}

/// A view in 3D showing a one-tube rocket.
fn with_rocket() -> View {
    let mut view = three_d();
    let mut rocket = bowshock_model::Rocket::default();
    rocket.insert(0, bowshock_model::PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    view.mesh = Arc::new(Mesh::from_rocket(&rocket, Marks::default()));
    view
}

/// An empty view switched to 3D (a new view starts side-on in 2D, where orbiting is locked).
fn three_d() -> View {
    let mut view = View::new();
    view.projection = Projection::ThreeD;
    view.set_profile(false, false);
    view.settle();
    view
}

#[test]
fn a_new_view_starts_side_on_in_2d() {
    let view = View::new();
    assert_eq!(view.projection, Projection::Profile);
    assert!(view.profile);
}

#[test]
fn an_empty_rocket_cannot_be_orbited_or_rolled() {
    let mut view = three_d();
    let before = view.camera;
    run(&mut view, Message::Orbit(Vector::new(40.0, 10.0)));
    run(&mut view, Message::RollBy(Vector::new(30.0, 0.0)));
    assert_eq!((view.camera.yaw, view.camera.pitch, view.camera.roll), (before.yaw, before.pitch, before.roll));
    let mut view = with_rocket();
    run(&mut view, Message::Orbit(Vector::new(40.0, 10.0)));
    assert_ne!(view.camera.yaw, before.yaw);
}

#[test]
fn a_cube_face_is_orthographic_and_orbiting_off_it_eases_back_into_perspective() {
    let mut view = with_rocket();
    run(&mut view, Message::Snap(IVec3::NEG_X));
    assert!(view.camera.is_ortho(), "a face is seen square-on in an orthographic view");

    run(&mut view, Message::Orbit(Vector::new(4.0, 0.0)));
    assert!(!view.camera.is_ortho() && view.camera.ortho_blend > 0.0, "one small orbit step only starts the blend");
    for _ in 0..10 {
        run(&mut view, Message::Orbit(Vector::new(4.0, 0.0)));
    }
    assert_eq!(view.camera.ortho_blend, 0.0, "a drag off the face ends in perspective");

    run(&mut view, Message::Snap(IVec3::new(-1, 1, 0)));
    assert_eq!(view.camera.ortho_blend, 0.0, "an edge keeps perspective");
    run(&mut view, Message::Snap(IVec3::Y));
    run(&mut view, Message::Snap(IVec3::new(1, 1, -1)));
    assert_eq!(view.camera.ortho_blend, 0.0, "a corner leaves the orthographic face view");
}

mod phase {
    use super::*;
    use bowshock_sim::from_model::Phase;

    fn two_stage() -> bowshock_model::Rocket {
        bowshock_model::Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/two_stage.bowshock")).unwrap()
    }

    /// Dropping the booster (Phase "Stage 2") fades only what is aft of the separation; the sustainer's stations stay solid.
    #[test]
    fn dropping_the_booster_fades_only_the_booster() {
        let rocket = two_stage();
        let stages = rocket.stages();
        let joint = stages[0].fore_station as f32;
        assert!(joint > 0.1, "the example separates well behind the nose");
        assert_eq!(dropped_from(&stages, Phase::Full), None);
        let from = dropped_from(&stages, Phase::UpperFrom(2)).expect("a staged rocket drops the booster");
        assert!((from - joint).abs() < 1e-6, "fades aft of the separation ({from} vs {joint})");
        let sustainer = stages[1].fore_station as f32..stages[1].aft_station as f32;
        assert!(sustainer.end <= from + 1e-6 && sustainer.start < from, "the sustainer is not faded");
    }

    /// The balance, status-strip numbers and lanes follow the remaining stack: only the sustainer's parts are left.
    #[test]
    fn the_phase_recomputes_for_the_remaining_stack_only() {
        let rocket = two_stage();
        let mut physics = bowshock_app_core::physics::Physics::new();
        physics.sync(&rocket, 1, bowshock_ui::units::UnitSystem::MM_G_S, false);
        let full = *physics.balance().expect("balance");
        physics.set_phase(Phase::UpperFrom(2));
        physics.sync(&rocket, 1, bowshock_ui::units::UnitSystem::MM_G_S, false);
        let upper = *physics.balance().expect("balance");
        let joint = physics.stages()[0].fore_station;
        assert!(upper.mass < full.mass && upper.length < full.length, "only the sustainer remains");
        assert!((upper.length - joint).abs() < 1e-6, "the remaining stack ends at the separation");
        assert!(upper.cg < joint && upper.cp < joint, "CG and CP are on the sustainer");
        assert_eq!(physics.phase(), Phase::UpperFrom(2), "the phase is kept, not reset to the full stack");
    }
}
