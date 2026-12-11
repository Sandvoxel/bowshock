//! Station Lanes against a real app.

use crate::app::Selection;
use crate::app::{App, Message as App_};
use bowshock_build::build::lanes::geometry::{Axis, Framing, Zoom};
use bowshock_build::build::lanes::*;
use bowshock_build::build::lanes::{carry_of, edit, menu};
use bowshock_build::drag;
use bowshock_model::{Bulkhead, Hole};
use bowshock_model::{InternalKind, MassRole, PartKind};
use bowshock_model::{PartId, System};
use iced::{Point, Size};

fn lanes(app: &mut App, message: Message) {
    let _ = app.update(App_::Lanes(message));
}

/// The example with the first ballast / mass component's id.
fn example() -> (App, PartId) {
    let app = App::with_example();
    let id = app
        .ctx()
        .doc
        .rocket()
        .internals()
        .iter()
        .find(|p| matches!(p.kind, InternalKind::MassComponent { role: MassRole::Ballast, .. }))
        .expect("the example has ballast")
        .id;
    (app, id)
}

#[test]
fn a_click_selects_a_part_a_motor_selects_its_mount_and_empty_space_deselects() {
    let (mut app, ballast) = example();
    lanes(&mut app, Message::Select(Some(BarKey::Part(ballast))));
    assert_eq!(app.ctx().selection, Selection::Part(ballast));
    let mount = app.ctx().doc.rocket().motor_mounts()[0].id;
    let config = app.ctx().doc.rocket().active_config_id();
    lanes(&mut app, Message::Select(Some(BarKey::Motor { mount, config })));
    assert_eq!(app.ctx().selection, Selection::Part(mount));
    lanes(&mut app, Message::SelectSeparation(1));
    // No separation in a one-stage rocket: the selection is dropped by the app.
    assert_eq!(app.ctx().selection, Selection::None);
    lanes(&mut app, Message::Select(None));
    assert_eq!(app.ctx().selection, Selection::None);
}

#[test]
fn moving_a_bar_is_one_undo_step_and_stops_at_the_tube_walls() {
    let (mut app, ballast) = example();
    let before = app.ctx().doc.rocket().clone();
    for start in [0.30, 0.35, 0.40] {
        lanes(&mut app, Message::MoveTo { id: ballast, start });
    }
    assert!((app.ctx().doc.rocket().part_station(ballast).unwrap() - 0.40).abs() < 1e-9);
    // Far past the tube's aft wall: it stops there.
    lanes(&mut app, Message::MoveTo { id: ballast, start: 5.0 });
    let rocket = app.ctx().doc.rocket();
    let (parent, extent) = (rocket.internal(ballast).unwrap().parent, rocket.internal(ballast).unwrap().kind.extent());
    assert!((rocket.part_span(ballast).unwrap().1 - rocket.part_span(parent).unwrap().1).abs() < 1e-9 && extent > 0.0);
    lanes(&mut app, Message::EditEnd);
    let _ = app.update(App_::Undo);
    assert_eq!(app.ctx().doc.rocket(), &before);
}

#[test]
fn dragging_an_end_changes_the_length_in_one_step() {
    let (mut app, ballast) = example();
    let before = app.ctx().doc.rocket().clone();
    let (fore, aft) = app.ctx().doc.rocket().part_span(ballast).unwrap();
    for station in [aft + 0.01, aft + 0.02, aft + 0.03] {
        lanes(&mut app, Message::ResizeTo { id: ballast, end: edit::End::Aft, station });
    }
    lanes(&mut app, Message::EditEnd);
    let (f, a) = app.ctx().doc.rocket().part_span(ballast).unwrap();
    assert!((f - fore).abs() < 1e-9 && (a - (aft + 0.03)).abs() < 1e-9);
    let _ = app.update(App_::Undo);
    assert_eq!(app.ctx().doc.rocket(), &before);
}

#[test]
fn a_right_click_on_a_bar_selects_its_part_unless_it_is_already_selected() {
    let (mut app, ballast) = example();
    lanes(&mut app, Message::PartMenu(BarKey::Part(ballast)));
    assert_eq!(app.ctx().selection, Selection::Part(ballast));
    // Right-clicking another bar moves the selection to it.
    let mount = app.ctx().doc.rocket().motor_mounts()[0].id;
    lanes(&mut app, Message::PartMenu(BarKey::Part(mount)));
    assert_eq!(app.ctx().selection, Selection::Part(mount));
}

#[test]
fn the_add_menu_adds_that_systems_part_at_the_station_clicked_and_selects_it() {
    let (mut app, _) = example();
    let before = app.ctx().doc.rocket().internals().len();
    let entries = menu::entries(System::Avionics);
    assert!(!entries.is_empty() && entries.iter().all(|e| matches!(e, menu::Entry::Internal(_, k) if k.system() == System::Avionics)));
    let battery = entries.iter().position(|e| e.name() == "Battery").unwrap();
    lanes(&mut app, Message::Menu { at: Point::new(300.0, 100.0), system: System::Avionics, station: 0.4, size: Size::new(380.0, 700.0) });
    lanes(&mut app, Message::Add(battery));
    let rocket = app.ctx().doc.rocket();
    assert_eq!(rocket.internals().len(), before + 1);
    let added = rocket.internals().last().unwrap();
    assert_eq!(app.ctx().selection, Selection::Part(added.id));
    // Centred on the station clicked.
    let (fore, aft) = rocket.part_span(added.id).unwrap();
    assert!(((fore + aft) / 2.0 - 0.4).abs() < 1e-9);
    // The structure lane offers airframe parts too, the aero lane fins.
    assert!(menu::entries(System::Structure).iter().any(|e| matches!(e, menu::Entry::Axial(..))));
    assert!(menu::entries(System::Aero).iter().any(|e| matches!(e, menu::Entry::Radial(..))));
}

#[test]
fn a_part_carried_from_the_bin_lands_where_the_lanes_say_and_goes_back_with_no_landing() {
    let (mut app, _) = example();
    let rings = app.ctx().doc.rocket().internals().len();
    let ring = InternalKind::Bulkhead(Bulkhead::new(0.006));
    drag::start_internal(&mut app.build_ctx(), Some(0), "Centering ring", ring);
    lanes(&mut app, Message::CarryAt(0.45));
    let carry = carry_of(app.build_ref()).expect("a carried part");
    assert_eq!((carry.system, carry.landing), (System::Structure, Some(0.45)));
    lanes(&mut app, Message::EditEnd);
    assert_eq!(app.ctx().doc.rocket().internals().len(), rings + 1);
    assert!(app.drag.internal.is_none());

    // A fin set carried over the lanes lands on the tube under its station.
    let radials = app.ctx().doc.rocket().radials().len();
    let fins = bowshock_model::RadialKind::LaunchLug { length: 0.05, diameter: 0.01 };
    drag::start_radial(&mut app.build_ctx(), 0, fins);
    lanes(&mut app, Message::CarryAt(0.5));
    lanes(&mut app, Message::EditEnd);
    assert_eq!(app.ctx().doc.rocket().radials().len(), radials + 1);

    // Released over the lanes before it ever had a landing: nothing is added.
    let before = app.ctx().doc.rocket().clone();
    let ring = InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Solid));
    drag::start_internal(&mut app.build_ctx(), Some(1), "Bulkhead", ring);
    lanes(&mut app, Message::EditEnd);
    assert_eq!(app.ctx().doc.rocket(), &before);
}

#[test]
fn an_airframe_part_picked_up_by_its_bar_reorders_through_the_viewport_drag_path() {
    let mut app = App::new();
    for (i, kind) in [
        PartKind::NoseCone { shape: bowshock_model::NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 },
        PartKind::BodyTube { length: 0.5, diameter: 0.1 },
        PartKind::Transition { length: 0.1, fore_diameter: 0.1, aft_diameter: 0.06 },
    ]
    .into_iter()
    .enumerate()
    {
        drag::place(&mut app.build_ctx(), i, kind);
    }
    app.sync();
    let [nose, tube, transition] = [0, 1, 2].map(|i| app.ctx().doc.rocket().parts()[i].id);
    let _ = nose;
    lanes(&mut app, Message::GrabAxial(transition, 0.05));
    assert!(app.drag.axial.is_some() && app.ctx().doc.rocket().part(transition).is_none());
    // Carried to the fore end of the tube (station 0.2): the node between nose and tube.
    lanes(&mut app, Message::CarryAt(0.2));
    lanes(&mut app, Message::EditEnd);
    let rocket = app.ctx().doc.rocket();
    assert_eq!((rocket.index_of(transition), rocket.index_of(tube)), (Some(1), Some(2)));
    // One undo step puts it back.
    let _ = app.update(App_::Undo);
    assert_eq!(app.ctx().doc.rocket().index_of(transition), Some(2));
}

#[test]
fn the_lanes_show_the_whole_rocket_until_zoomed_and_a_reset_returns_to_it() {
    let mut state = State::new();
    let mut app = App::with_example();
    let scene = state.scene(app.ctx(), None);
    let fit = Axis::fit(700.0, scene.length);
    assert!(scene.length >= app.ctx().doc.rocket().length());
    let axis_of = |state: &State| state.framing.axis(700.0, scene.length);
    assert_eq!(axis_of(&state), fit);
    let zoomed = Zoom::between(fit, fit.zoomed(2.0, 300.0, fit.ppm, fit.ppm * 40.0));
    let _ = state.update(Message::SetZoom(zoomed), &mut app.build_ctx());
    assert_eq!(state.framing, Framing::Zoom(zoomed));
    assert!(axis_of(&state).ppm > fit.ppm);
    let _ = state.update(Message::ResetView, &mut app.build_ctx());
    assert_eq!(state.framing, Framing::default());
    assert_eq!(axis_of(&state), fit);
    let _ = state.update(Message::ToggleCollapsed, &mut app.build_ctx());
    assert!(state.collapsed);
    let _ = state.update(Message::TogglePinned, &mut app.build_ctx());
    assert!(state.pinned);
}

#[test]
fn the_lanes_follow_the_viewports_zoom_and_pan_until_they_are_zoomed_themselves() {
    use bowshock_build::viewport::Message as Vp;
    use iced::{Rectangle, Vector};
    let mut app = App::with_example();
    let size = Size::new(450.0, 724.0);
    let _ = app.update(App_::Viewport(Vp::Resized(Rectangle::new(Point::ORIGIN, size))));
    let length = app.lanes().scene(app.ctx(), None).length;
    let fit = Axis::fit(size.height, length);
    let axis_of = |app: &App| app.lanes().framing.axis(size.height, length);
    // The fitted viewport shows the whole rocket, and so do the lanes.
    assert_eq!(app.lanes().framing, Framing::default());
    // Zoomed 2× on the middle: the lanes zoom in about as far, on the middle of the rocket.
    let _ = app.update(App_::Viewport(Vp::Zoom { factor: 2.0, offset: Vector::ZERO }));
    let Framing::Stations { fore, aft } = app.lanes().framing else { panic!("the lanes follow: {:?}", app.lanes().framing) };
    assert!(fore > 0.0 && aft < length && fore < aft, "{fore}..{aft} of {length}");
    let k = axis_of(&app).ppm / fit.ppm;
    assert!((1.6..2.5).contains(&k), "zoomed {k}×");
    // The lanes' own zoom stays while the camera does not move, then the viewport's next move takes over again.
    let own = Zoom { factor: 5.0, offset: -1000.0 };
    let _ = app.update(App_::Lanes(Message::SetZoom(own)));
    let _ = app.update(App_::Lanes(Message::TogglePinned));
    assert_eq!(app.lanes().framing, Framing::Zoom(own));
    let _ = app.update(App_::Viewport(Vp::Pan(Vector::new(0.0, 60.0))));
    let Framing::Stations { fore: panned, .. } = app.lanes().framing else { panic!("the pan is followed") };
    assert!(panned < fore, "panning the model down shows stations further forward");
    // Fit (the animation landed): the whole rocket again.
    let _ = app.update(App_::Viewport(Vp::Fit(size)));
    let _ = app.update(App_::Frame(std::time::Instant::now() + std::time::Duration::from_secs(5)));
    assert_eq!(app.lanes().framing, Framing::default());
}

#[test]
fn the_lanes_own_travel_moves_the_viewport_without_undoing_the_lanes_zoom() {
    use bowshock_build::viewport::Message as Vp;
    use iced::{Rectangle, Vector};
    let mut app = App::with_example();
    let size = Size::new(450.0, 724.0);
    let _ = app.update(App_::Viewport(Vp::Resized(Rectangle::new(Point::ORIGIN, size))));
    let own = Zoom { factor: 4.0, offset: -900.0 };
    // The travel keeps the lanes' zoom and asks the viewport to follow (the task carries `Vp::Travel`, delivered here by hand).
    let _ = app.update(App_::Lanes(Message::Travel(own, 0.05)));
    assert_eq!(app.lanes().framing, Framing::Zoom(own));
    let _ = app.update(App_::Viewport(Vp::Travel(0.05)));
    assert_eq!(app.lanes().framing, Framing::Zoom(own), "the camera move the lanes led is not reframed to");
    // A move of the viewport's own is followed again.
    let _ = app.update(App_::Viewport(Vp::Pan(Vector::new(0.0, 60.0))));
    assert!(matches!(app.lanes().framing, Framing::Stations { .. }));
}

/// The example with a pod set of two on its first body tube, 0.1 m along it: the app, the pod, its tube and its fins.
fn example_with_pod() -> (App, PartId, PartId, PartId) {
    let mut app = App::with_example();
    let (pod, tube, fins) = {
        let doc = &mut app.ctx_mut().doc;
        let host = doc.rocket().parts().iter().find(|p| matches!(p.kind, PartKind::BodyTube { .. })).expect("the example has a tube").id;
        let kind = doc.rocket().default_pod();
        let pod = doc.edit("Add pod", |r| r.attach_radial(host, 0.1, 0.0, 2, kind).ok()).expect("a pod");
        let tube = doc.rocket().pods().find(|p| p.id == pod).and_then(|p| p.kind.pod_body()).and_then(|b| b.parts().last()).map(|p| p.id).unwrap();
        let fin = bowshock_model::RadialKind::FinSet { root_chord: 0.06, tip_chord: 0.03, span: 0.03, sweep: 0.02, thickness: 0.002 };
        let fins = doc.edit("Add fins", |r| r.attach_radial(tube, 0.05, 0.0, 3, fin).ok()).expect("fins on the pod");
        (pod, tube, fins)
    };
    (app, pod, tube, fins)
}

#[test]
fn pod_parts_are_selected_and_edited_from_their_bars_and_a_drag_out_of_the_pod_is_refused() {
    let (mut app, pod, tube, fins) = example_with_pod();
    app.sync();
    // A click on the pod set's bar, or on a member's, selects that id.
    for id in [pod, tube, fins] {
        lanes(&mut app, Message::Select(Some(BarKey::Part(id))));
        assert_eq!(app.ctx().selection, Selection::Part(id));
    }
    // The pod set's bar moves it along its parent in one undo step.
    let before = app.ctx().doc.rocket().clone();
    let station = app.ctx().doc.rocket().part_station(pod).unwrap();
    for start in [station + 0.02, station + 0.04] {
        lanes(&mut app, Message::MoveTo { id: pod, start });
    }
    lanes(&mut app, Message::EditEnd);
    assert!((app.ctx().doc.rocket().part_station(pod).unwrap() - (station + 0.04)).abs() < 1e-9);
    let _ = app.update(App_::Undo);
    assert_eq!(app.ctx().doc.rocket(), &before);
    // A fin of the pod moves along the pod, and the pod's tube cannot be moved along the axis: refused with a notice.
    lanes(&mut app, Message::MoveTo { id: fins, start: station + 0.3 });
    assert!((app.ctx().doc.rocket().part_station(fins).unwrap() - (station + 0.3)).abs() < 1e-9);
    lanes(&mut app, Message::EditEnd);
    let before = app.ctx().doc.rocket().clone();
    app.ctx_mut().notice = None;
    lanes(&mut app, Message::MoveTo { id: tube, start: 0.0 });
    assert_eq!(app.ctx().doc.rocket(), &before);
    assert!(app.ctx().notice.is_some(), "the refusal is said in the status strip");
    // So is carrying a fin out of the pod.
    app.ctx_mut().notice = None;
    let aft = app.ctx().doc.rocket().part_span(pod).unwrap().1;
    lanes(&mut app, Message::MoveTo { id: fins, start: aft + 0.2 });
    assert_eq!(app.ctx().doc.rocket(), &before);
    assert!(app.ctx().notice.is_some());
    // The pod's tube resizes by its aft end.
    let (fore, tube_aft) = app.ctx().doc.rocket().part_span(tube).unwrap();
    lanes(&mut app, Message::ResizeTo { id: tube, end: End::Aft, station: tube_aft + 0.05 });
    lanes(&mut app, Message::EditEnd);
    let (f, a) = app.ctx().doc.rocket().part_span(tube).unwrap();
    assert!((f - fore).abs() < 1e-9 && (a - (tube_aft + 0.05)).abs() < 1e-9);
}
