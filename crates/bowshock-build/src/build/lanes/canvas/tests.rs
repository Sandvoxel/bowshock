use super::input::travel;
use super::*;
use crate::build::lanes::geometry::{Hit, Zone, FOOT};
use crate::build::lanes::scene::{describe, Inputs, Marks};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::Phase;
use bowshock_ui::widgets::target;
use bowshock_ui::widgets::tip::Tip as HoverTip;

#[test]
fn zoomed_wheel_travel_moves_along_the_rocket_and_stops_at_its_ends() {
    let (width, length) = (600.0, 1.2);
    let fit = Axis::fit(width, length);
    let zoomed = fit.zoomed(4.0, width / 2.0, fit.ppm.abs(), fit.ppm.abs() * MAX_ZOOM);
    // A step towards the tail moves the view, keeping the scale.
    let down = travel(zoomed, fit, length, width, -48.0);
    assert!((down.x0 - (zoomed.x0 - 48.0)).abs() < 1e-3 && down.ppm == zoomed.ppm);
    // However far it goes, the nose stops at the fit's nose edge and the tail at the fit's tail edge.
    let top = travel(zoomed, fit, length, width, 1e6);
    assert!((top.px(0.0) - fit.px(0.0)).abs() < 1e-3);
    let bottom = travel(zoomed, fit, length, width, -1e6);
    assert!((bottom.px(length) - fit.px(length)).abs() < 1e-3);
}

/// The lanes of `rocket` as they are drawn, with the balance marks of a stable rocket.
fn lanes(rocket: &Rocket) -> Lanes<'_> {
    let db = MotorDb::bundled();
    let stages = rocket.stages();
    let mut scene = Scene::build(&Inputs { rocket, stages: &stages, phase: Phase::Full, motors: &db, units: UnitSystem::MM_G_S, compare: false });
    scene.marks = Some(Marks { cg: 0.70, cp: 0.85, margin: 1.9 });
    Lanes {
        scene,
        rocket,
        framing: Framing::default(),
        units: UnitSystem::MM_G_S,
        selection: Selection::None,
        parts: Vec::new(),
        flash: None,
        carry: None,
        copy: false,
        pinned: false,
        collapsed: false,
        lane_h: geometry::TRACK_H,
        drive_modifiers: keyboard::Modifiers::empty(),
        gesture_epoch: 0,
    }
}

/// The panel the tests hover: 700 px along the stations, 160 px across (the default pane).
const SIZE: Size = Size::new(700.0, 160.0);

fn hover(l: &Lanes, p: Point) -> Option<Over> {
    let axis = l.axis(SIZE.width);
    let pods = l.pod_layout(&axis, SIZE.width);
    let rows = l.rows(&pods, SIZE.height);
    l.over(&axis, &rows, &pods, p)
}

#[test]
fn the_cg_and_cp_markers_in_the_foot_name_themselves_and_the_margin_between_them() {
    let rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let l = lanes(&rocket);
    let axis = l.axis(SIZE.width);
    let pods = l.pod_layout(&axis, SIZE.width);
    let foot = geometry::tracks_end(&l.rows(&pods, SIZE.height)) + MARK_AT;
    let (cg, cp) = (axis.px(0.70), axis.px(0.85));
    assert_eq!(hover(&l, Point::new(cg, foot)), Some(Over::Cg));
    assert_eq!(hover(&l, Point::new(cp, foot)), Some(Over::Cp));
    assert_eq!(hover(&l, Point::new((cg + cp) / 2.0, foot)), Some(Over::Margin));
    // Past the foot there is nothing to hover.
    assert_eq!(hover(&l, Point::new(cg, foot + FOOT)), None);
    // The tips carry the numbers: none is printed at rest.
    let tip = |over| l.hover_tip(&Interaction { over: Some(over), ..Interaction::default() }, &l.pod_layout(&axis, SIZE.width), SIZE.height - TIP_ROOM);
    assert_eq!(tip(Over::Cg), Some(HoverTip::new("Centre of gravity").row("Station", "700.0 mm")));
    assert_eq!(tip(Over::Cp), Some(HoverTip::new("Centre of pressure").row("Station", "850.0 mm")));
    assert_eq!(tip(Over::Margin), Some(HoverTip::new("Static margin").row("Margin", "1.90 cal")));
}

#[test]
fn the_dotted_cg_line_through_the_tracks_is_hovered_where_no_bar_is_in_the_way() {
    let rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let l = lanes(&rocket);
    let axis = l.axis(SIZE.width);
    // Just under the ruler, in the lanes' first row, at the CG: the structure lane's bar is there, a bar wins …
    let at_cg = Point::new(axis.px(0.70), RULER_H + 1.0);
    assert!(matches!(hover(&l, at_cg), Some(Over::Bar(_)) | Some(Over::Cg)));
    // … and the line itself answers where nothing else does.
    assert_eq!(l.line_at(&axis, at_cg), Some(Over::Cg));
    assert_eq!(l.line_at(&axis, Point::new(axis.px(0.85), RULER_H + 1.0)), Some(Over::Cp));
    assert_eq!(l.line_at(&axis, Point::new(axis.px(0.775), RULER_H + 1.0)), None);
    // Not in the ruler, nor in the lane-name header.
    assert_eq!(l.line_at(&axis, Point::new(axis.px(0.70), RULER_H - 1.0)), None);
}

#[test]
fn a_bar_is_named_with_its_lane_and_its_numbers_on_hover() {
    let rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let l = lanes(&rocket);
    let axis = l.axis(SIZE.width);
    let pods = l.pod_layout(&axis, SIZE.width);
    let bar = l.scene.bars.iter().find(|b| b.name == "Body tube" && !b.alt).expect("the example has a body tube");
    let d = describe(bar, &rocket);
    assert_eq!(d.what, "Structure");
    let state = Interaction { over: Some(Over::Bar(Hit { key: bar.key, zone: Zone::Body })), ..Interaction::default() };
    assert_eq!(l.hover_tip(&state, &pods, SIZE.height - TIP_ROOM), Some(HoverTip::new("Body tube").line("Structure")));
}

#[test]
fn a_recovery_joint_is_hovered_in_the_ruler_and_says_when_it_opens() {
    let rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let l = lanes(&rocket);
    let axis = l.axis(SIZE.width);
    let pods = l.pod_layout(&axis, SIZE.width);
    let joint = &l.scene.joints[0];
    // The canopy in the ruler column.
    let p = Point::new(axis.px(joint.station), RULER_H - 10.0);
    assert_eq!(hover(&l, p), Some(Over::Joint(0)));
    let tip = l.hover_tip(&Interaction { over: Some(Over::Joint(0)), ..Interaction::default() }, &pods, SIZE.height - TIP_ROOM).expect("a tip");
    let by = joint.by.clone().expect("the parachute opens it");
    assert_eq!(tip, HoverTip::new("Separates").row("When", joint.when.clone()).row("By", by).line("Tied by a cord"));
}

#[test]
fn a_tip_is_kept_inside_the_panel_at_every_edge() {
    let rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let l = lanes(&rocket);
    let pods = l.pod_layout(&l.axis(SIZE.width), SIZE.width);
    let tip = l.hover_tip(&Interaction { over: Some(Over::Joint(0)), ..Interaction::default() }, &pods, SIZE.height - TIP_ROOM).expect("a tip");
    let panel = Rectangle::with_size(Size::new(SIZE.height, SIZE.width));
    for anchor in [Point::ORIGIN, Point::new(panel.width, 0.0), Point::new(0.0, panel.height), Point::new(panel.width, panel.height)] {
        let rect = bowshock_ui::widgets::tip::place(anchor, tip.size(), panel);
        assert!(
            rect.x >= 0.0 && rect.y >= 0.0 && rect.x + rect.width <= panel.width + 0.5 && rect.y + rect.height <= panel.height + 0.5,
            "{anchor:?} {rect:?}"
        );
    }
}

#[test]
fn the_selection_is_named_above_the_nose_and_several_parts_are_counted() {
    let rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let mut l = lanes(&rocket);
    assert_eq!(l.selection_name(), None);
    let bar = l.scene.bars.iter().find(|b| b.name == "Body tube" && !b.alt).expect("the example has a body tube");
    let (id, name) = (bar.part(), bar.name.clone());
    l.selection = Selection::Part(id);
    l.parts = vec![id];
    assert_eq!(l.selection_name(), Some(name));
    let other = l.scene.bars.iter().find(|b| b.part() != id && !b.alt).unwrap().part();
    l.parts = vec![id, other];
    assert_eq!(l.selection_name(), Some("2 parts".to_string()));
    l.selection = Selection::Separation(1);
    l.parts = Vec::new();
    assert_eq!(l.selection_name(), Some("Separation".to_string()));
}

#[test]
fn an_empty_rocket_has_nothing_to_hover() {
    let rocket = Rocket::default();
    let mut l = lanes(&rocket);
    l.scene.marks = None;
    assert!(l.scene.bars.is_empty());
    for p in [Point::new(100.0, 50.0), Point::new(100.0, 100.0), Point::new(10.0, 10.0)] {
        assert_eq!(hover(&l, p), None);
    }
}
#[test]
fn every_bar_is_a_drive_target_that_a_press_on_it_hits() {
    let rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let l = lanes(&rocket);
    let screen = Size::new(160.0, 723.0);
    let targets = l.drive_targets(screen);
    let id = |name: &str| target::id(target::LANE, name);
    let rect = |name: &str| targets.iter().find(|(i, _)| *i == id(name)).unwrap_or_else(|| panic!("no target {name}")).1;
    for (_, r) in &targets {
        assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.width <= screen.width + 0.01 && r.y + r.height <= screen.height + 0.01, "{r:?}");
    }
    // The bars are named as the part is, a repeated name counts up, a resizable bar has its edges.
    for name in ["Nose cone", "Body tube", "Fins", "Rail", "Rail#2", "Fins:aft", "Motor mount:fore", "Centering ring#2"] {
        rect(name);
    }
    // The aft edge of the body tube is under the last centering ring: no press there lands on it.
    assert!(!targets.iter().any(|(i, _)| *i == id("Body tube:aft")));
    assert!(!targets.iter().any(|(i, _)| *i == id("Fins:fore") || *i == id("Fins ×3")));
    // Pressing at a target lands on that bar (lane space is the screen transposed), at an edge target on that edge.
    let axis = l.axis(screen.height);
    let pods = l.pod_layout(&axis, screen.height);
    let rows = l.rows(&pods, screen.width);
    let at = |name: &str| geometry::hit(&l.scene, &rows, &axis, swap(rect(name).center())).map(|h| (h.key, h.zone));
    let key = |name: &str| l.scene.bars.iter().find(|b| b.name.starts_with(name)).unwrap().key;
    assert_eq!(at("Nose cone"), Some((key("Nose cone"), Zone::Body)));
    assert_eq!(at("Body tube"), Some((key("Body tube"), Zone::Body)));
    assert_eq!(at("Fins"), Some((key("Fins"), Zone::Body)));
    assert_eq!(at("Fins:aft"), Some((key("Fins"), Zone::Aft)));
    assert_eq!(at("Motor mount:fore"), Some((key("Motor mount"), Zone::Fore)));
    assert_eq!(targets.len(), targets.iter().map(|(i, _)| i).collect::<std::collections::HashSet<_>>().len(), "ids are unique");
}

#[test]
fn escape_ends_the_lane_gesture_before_the_button_is_released() {
    use canvas::Program;
    use keyboard::{key, Event as KeyEvent, Key, Location, Modifiers};
    let escape = Event::Keyboard(KeyEvent::KeyPressed {
        key: Key::Named(key::Named::Escape),
        modified_key: Key::Named(key::Named::Escape),
        physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        repeat: false,
        text: None,
    });
    let rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let lanes = lanes(&rocket);
    let screen = Rectangle::with_size(Size::new(160.0, 723.0));
    for target in ["Fins", "Fins:aft"] {
        let mut state = Interaction::default();
        let at = lanes.drive_targets(screen.size()).into_iter().find(|(id, _)| *id == target::id(target::LANE, target)).unwrap().1.center();
        let mut send = |event, position| lanes.update(&mut state, &event, screen, mouse::Cursor::Available(position)).map(Action::into_inner);
        let _ = send(Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), at);
        let moved = Point::new(at.x, at.y + 10.0);
        let drag = send(Event::Mouse(mouse::Event::CursorMoved { position: moved }), moved).unwrap().0;
        assert!(matches!(drag, Some(Message::MoveTo { .. } | Message::ResizeTo { .. })));
        let (message, _, status) = send(escape.clone(), moved).unwrap();
        assert!(matches!(message, Some(Message::EditCancel)) && status == iced::event::Status::Captured);
        let next = Point::new(at.x, at.y + 20.0);
        assert!(send(Event::Mouse(mouse::Event::CursorMoved { position: next }), next).and_then(|(message, ..)| message).is_none());
        assert!(send(Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)), next).and_then(|(message, ..)| message).is_none());
    }
}
