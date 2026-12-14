use super::*;
use bowshock_build::build::{BuildCtx, BuildRef};

#[test]
fn an_edit_that_pushes_the_rocket_out_of_an_untouched_view_refits_it() {
    let (mut app, [nose, ..]) = fitted();
    assert!(!app.viewport.out_of_view());
    let was = app.viewport.camera().scale;
    lengthen_nose(&mut app, nose);
    // The refit is the usual animated one: it lands with the whole rocket in the view, zoomed out from before.
    app.viewport.tick(std::time::Instant::now() + std::time::Duration::from_secs(5));
    assert!(!app.viewport.out_of_view(), "the longer rocket is framed");
    assert!(app.viewport.camera().scale < was, "zoomed out to take it in");
    assert!(app.viewport.hints(BuildRef { core: &app.ctx, drag: &app.drag }).is_empty(), "nothing to hint: it was refitted for the user");
}

#[test]
fn after_the_user_zoomed_an_edit_leaves_the_view_alone_offers_fit_and_zooming_out_still_works() {
    let (mut app, [nose, ..]) = fitted();
    // Zoom out a little by hand (all of the rocket still shows), then grow the rocket beyond the edge.
    land(&mut app, Vp::Zoom { factor: 0.9, offset: iced::Vector::new(-100.0, 0.0) });
    assert!(!app.viewport.out_of_view());
    let hand = app.viewport.camera();
    lengthen_nose(&mut app, nose);
    app.viewport.tick(std::time::Instant::now() + std::time::Duration::from_secs(5));
    assert_eq!(app.viewport.camera(), hand, "the view is the user's, not refitted under them");
    assert!(app.viewport.out_of_view());
    assert!(app.viewport.hints(BuildRef { core: &app.ctx, drag: &app.drag }).contains(&("F", "fit")), "the hint bar offers fit");

    // Zoom out about the nose end, as the wheel does: it is not limited by the old size of the rocket.
    let mut notches = 0;
    while app.viewport.out_of_view() {
        let before = app.viewport.camera().scale;
        land(&mut app, Vp::Zoom { factor: 1.0 / 1.2, offset: iced::Vector::new(-300.0, 0.0) });
        assert!(app.viewport.camera().scale < before, "each notch zooms out");
        notches += 1;
        assert!(notches < 30, "never came into view");
    }
    assert!(app.viewport.hints(BuildRef { core: &app.ctx, drag: &app.drag }).is_empty(), "the hint goes once the whole rocket is in view");

    // Fit (the `F` key) frames it again whatever was done.
    land(&mut app, Vp::Fit(iced::Size::new(900.0, 560.0)));
    assert!(!app.viewport.out_of_view());
}

#[test]
fn a_pinch_over_the_viewport_zooms_about_the_cursor_and_two_finger_scroll_does_not() {
    use bowshock_ui::widgets::pinch::Phase as GesturePhase;
    let (mut app, _) = app();
    // Two-finger scroll orbits in 3D (the viewport starts in 2D, where orbiting is locked).
    land(&mut app, Vp::Projection(bowshock_build::viewport::Projection::ThreeD));
    let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1280.0, 800.0), app.view());
    // Over the viewport (the pane between the parts bin and Station Lanes).
    let over = Point::new(430.0, 400.0);
    sim.point_at(over);
    // The viewport's first event only reports its size.
    let _ = sim.simulate([iced::Event::Mouse(mouse::Event::CursorMoved { position: over })]);
    let _ = sim.drain().count();
    let pinch = |delta| iced::Event::Mouse(mouse::Event::PinchGesture { delta, phase: GesturePhase::Moved });
    let _ = sim.simulate([pinch(0.25), pinch(-0.25)]);
    let zooms: Vec<f32> = sim
        .drain()
        .filter_map(|m| match m {
            Message::Viewport(Vp::Zoom { factor, .. }) => Some(factor),
            _ => None,
        })
        .collect();
    assert_eq!(zooms.len(), 2, "one zoom per pinch event: {zooms:?}");
    assert!(zooms[0] > 1.0 && zooms[1] < 1.0, "spreading zooms in, closing zooms out: {zooms:?}");
    assert!((zooms[0] * zooms[1] - 1.0).abs() < 1e-6);

    // Two-finger scroll (pixel deltas, no modifier) still orbits.
    let _ = sim.scroll(mouse::ScrollDelta::Pixels { x: 6.0, y: 3.0 });
    let moves: Vec<Message> = sim.drain().collect();
    assert!(moves.iter().any(|m| matches!(m, Message::Viewport(Vp::Orbit(_)))), "{moves:?}");
    assert!(!moves.iter().any(|m| matches!(m, Message::Viewport(Vp::Zoom { .. }))));
}

/// A part put on the front moves every station aft (they run from the tip): the camera follows, so the rest of the rocket stays
/// where it was on screen and the new part appears in front, as one added at the back does.
#[test]
fn a_part_added_at_the_front_leaves_the_rest_of_the_rocket_where_it_was() {
    let mut app = App::new();
    drag::place(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), 0, PartKind::BodyTube { length: 0.5, diameter: 0.1 });
    app.after_update();
    land(&mut app, Vp::Fit(iced::Size::new(900.0, 560.0)));
    let before = app.viewport.camera().target.z;
    drag::start_axial(
        &mut BuildCtx::new(&mut app.ctx, &mut app.drag),
        0,
        "Nose cone",
        PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 },
    );
    app.after_update();
    vp(&mut app, Vp::SnapNode(Some(0)));
    vp(&mut app, Vp::DropAxial);
    assert!(matches!(app.ctx.doc.rocket().parts()[0].kind, PartKind::NoseCone { .. }));
    assert!((app.viewport.camera().target.z - before - 0.2).abs() < 1e-5, "{} -> {}", before, app.viewport.camera().target.z);
    // Undo takes it off the front again and the camera comes back with the tube.
    let _ = app.update(Message::Undo);
    assert!((app.viewport.camera().target.z - before).abs() < 1e-5);
}

/// The icon-only controls of the Build screen are drive targets: `drive.rs` scripts press them by name, not by pixel.
#[test]
fn the_icon_controls_of_the_build_screen_are_drive_targets() {
    use bowshock_ui::widgets::target::{self, LANE, RAIL, TILE};
    let (mut app, [_, tube, _]) = app();
    app.ctx.select_parts(&[tube]);
    app.after_update();
    let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1280.0, 800.0), app.view());
    let found = [
        target::id(TILE, "Nose cone"),
        target::id(RAIL, "Fins & guides"),
        target::id(LANE, "Body tube"),
        target::id(LANE, "Nose cone"),
        iced::widget::Id::new("shell-view"),
        iced::widget::Id::new("snap-step"),
        iced::widget::Id::new("inspector-more"),
        iced::widget::Id::new("inspector-pencil"),
    ];
    for id in found {
        assert!(sim.find(id.clone()).is_ok(), "{id:?}");
    }
    assert!(sim.find(target::id(TILE, "No such part")).is_err());
}

#[test]
fn panes_can_be_hidden_and_reopened_from_the_minimum_size_viewport() {
    use bowshock_app_core::render::scene::InsideView;
    let (mut app, _) = app();
    vp(&mut app, Vp::InsideView(InsideView::Cutaway));
    let size = iced::Size::new(1120.0, 640.0);
    for (command, hidden) in [("Hide panes", true), ("Show panes", false)] {
        let sent = {
            let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), size, app.view());
            assert!(sim.find(iced::widget::Id::new("shell-view")).is_ok());
            sim.click(command).expect("the pane command is visible in Cutaway mode");
            let message = sim.drain().find(|m| matches!(m, Message::Viewport(Vp::ToggleSidePanes)));
            message.expect("the pane command responds to a click")
        };
        let _ = app.update(sent);
        assert_eq!(app.layout.sides_hidden(), hidden);
    }
}

#[cfg(feature = "parts")]
#[test]
fn the_parts_screen_opens_and_draws() {
    let mut app = App::with_example();
    drop(app.update(Message::Mode(crate::app::Mode::Parts)));
    assert_eq!(app.ctx().mode, crate::app::Mode::Parts);
    drop(app.view());
}

#[cfg(feature = "parts")]
#[test]
fn parts_stores_blocks_chrome_until_escape() {
    use bowshock_parts_ui::parts::Message as Parts;
    use keyboard::{key::Named, Key, Modifiers};

    let mut app = App::with_example();
    let _ = app.update(Message::Mode(crate::app::Mode::Parts));
    let _ = app.update(Message::Parts(Parts::OpenStores));
    assert!(app.parts.modal_open());
    let find_run = |ui: &mut iced_test::Simulator<'_, Message>| ui.find("Run flights").or_else(|_| ui.find("Run"));
    {
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1120.0, 640.0), app.view());
        assert!(ui.find("Stores and catalog").unwrap().visible_bounds().is_some());
        assert!(find_run(&mut ui).is_err());
    }
    let key = |named| Message::Key(KeyPress { key: Key::Named(named), modifiers: Modifiers::empty(), captured: false });
    let _ = app.update(key(Named::F5));
    assert!(!app.ctx.run_pending());
    let _ = app.update(key(Named::Escape));
    assert!(!app.parts.modal_open());
    let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1120.0, 640.0), app.view());
    assert!(find_run(&mut ui).unwrap().visible_bounds().is_some());
}
