use super::cells::{cells_from, cells_text, open_brace};
use super::logic::scrub;
use super::*;
use iced::Point;

#[test]
fn a_mixed_value_shows_no_number_and_focusing_starts_empty() {
    let m = Memory::default();
    let plain: UnitInput<'_, ()> = unit_input("Length", 0.1, Quantity::Length, &UnitSystem::MM_G_S);
    assert_eq!(plain.display(&m), "100.00");
    let mixed: UnitInput<'_, ()> = unit_input("Length", 0.1, Quantity::Length, &UnitSystem::MM_G_S).mixed(true);
    // The text input shows its `—` placeholder over an empty value; an edit starts from nothing.
    assert_eq!(mixed.display(&m), "");
}

#[test]
fn slow_scrub_moves_one_display_step_per_pixel() {
    // Section 4 of design/README.md: mm shows two decimals, so a 1 px nudge is 0.01 mm.
    let step = units::Quantity::Length.unit_for(units::UnitSystem::MM_G_S).step();
    let (_, value) = scrub(100.0, 1.0, step, keyboard::Modifiers::default());
    assert!((value - 100.01).abs() < 1e-9);
    let (_, value) = scrub(100.0, -1.0, step, keyboard::Modifiers::default());
    assert!((value - 99.99).abs() < 1e-9);
}

#[test]
fn a_fast_scrub_covers_tens_of_millimetres() {
    let step = units::Quantity::Length.unit_for(units::UnitSystem::MM_G_S).step();
    // 200 px in ten 20 px events.
    let mut shown = 0.0;
    for _ in 0..10 {
        shown = scrub(shown, 20.0, step, keyboard::Modifiers::default()).0;
    }
    assert!((20.0..100.0).contains(&shown), "{shown}");
    // The same distance one pixel at a time stays at 2 mm.
    let mut slow = 0.0;
    for _ in 0..200 {
        slow = scrub(slow, 1.0, step, keyboard::Modifiers::default()).0;
    }
    assert!((slow - 2.0).abs() < 1e-9, "{slow}");
}

#[test]
fn scrub_speed_gain_is_capped_and_symmetric() {
    let (_, up) = scrub(0.0, 500.0, 0.01, keyboard::Modifiers::default());
    assert!((up - 500.0 * 32.0 * 0.01).abs() < 1e-9, "{up}");
    let (_, down) = scrub(0.0, -500.0, 0.01, keyboard::Modifiers::default());
    assert!((down + up).abs() < 1e-9);
}

#[test]
fn shift_is_a_tenth_and_ctrl_is_ten_times() {
    // Shift never accelerates: ten pixels in one event are still ten pixels.
    let (_, fine) = scrub(0.0, 10.0, 0.01, keyboard::Modifiers::SHIFT);
    assert!((fine - 0.01).abs() < 1e-9, "{fine}");
    let (_, coarse) = scrub(0.0, 1.0, 0.01, keyboard::Modifiers::CTRL);
    assert!((coarse - 0.1).abs() < 1e-9, "{coarse}");
}

#[test]
fn fine_scrub_accumulates_below_the_display_step() {
    // Ten Shift-pixels are one step; the unquantised value must carry the fraction between events.
    let mut shown = 0.0;
    for _ in 0..10 {
        shown = scrub(shown, 1.0, 0.01, keyboard::Modifiers::SHIFT).0;
    }
    assert!((shown - 0.01).abs() < 1e-9);
}

#[test]
fn text_with_references_becomes_cells_and_back() {
    let text = "0.5 * {body_tube#3.od} + 2";
    let cells = cells_from(text);
    assert_eq!(cells.iter().filter(|c| matches!(c, Cell::Chip(t) if t == "body_tube#3.od")).count(), 1);
    assert_eq!(cells.len(), "0.5 * ".len() + 1 + " + 2".len());
    assert_eq!(cells_text(&cells), text);
    // An unclosed brace stays a character.
    assert!(cells_from("2 * {bo").iter().all(|c| matches!(c, Cell::Char(_))));
    assert_eq!(cells_text(&cells_from("{a} + {b")), "{a} + {b");
}

#[test]
fn an_open_brace_is_pick_mode() {
    let open = |s: &str| open_brace(&cells_from(s));
    assert_eq!(open("0.5 * {"), Some(6));
    assert_eq!(open("{a#1.od} + {"), Some(4));
    assert_eq!(open("{a#1.od} + 2"), None);
    assert_eq!(open("2*38"), None);
    // A slot is where a chip waits to be re-picked, wherever it sits.
    let cells = vec![Cell::Char('2'), Cell::Slot(Some("a#1.od".into())), Cell::Char('+')];
    assert_eq!(open_brace(&cells), Some(1));
    assert_eq!(cells_text(&cells), "2{+");
}

#[test]
fn badges_read_as_the_kit_labels_them() {
    assert_eq!(Badge::Refs(2).label(), "→ 2");
    assert_eq!(Badge::PerConfig.label(), "PER CONFIG");
    assert_eq!(Badge::Override.label(), "OVR");
}

/// A scrub on the grip of a 100 mm field with `mods` held: five pointer events 1 px apart, one frame, then the release; returns what
/// was published (in mm). `live`: the field has `on_scrub` (`s` messages) as well as `on_commit` (`c`).
fn scrub_burst(live: bool, mods: keyboard::Modifiers) -> Vec<(char, f64)> {
    let mut input: UnitInput<'_, (char, f64)> = unit_input("", 0.1, Quantity::Length, &UnitSystem::MM_G_S).label_width(0.0).on_commit(|v| ('c', v));
    if live {
        input = input.on_scrub(|v| ('s', v));
    }
    let mut sim = crate::widgets::simulator(Size::new(300.0, 40.0), Element::from(input));
    let grip = Point::new(6.0, 14.0);
    sim.point_at(grip);
    let _ = sim.simulate([iced::Event::Keyboard(keyboard::Event::ModifiersChanged(mods))]);
    let _ = sim.simulate([iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
    let moves = (1..=5).map(|i| iced::Event::Mouse(mouse::Event::CursorMoved { position: Point::new(grip.x + i as f32, grip.y) }));
    let _ = sim.simulate(moves);
    let _ = sim.simulate([iced::Event::Window(window::Event::RedrawRequested(iced::time::Instant::now()))]);
    let _ = sim.simulate([iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))]);
    sim.into_messages().map(|(k, v)| (k, (v * 1e6).round() / 1e3)).collect()
}

#[test]
fn a_burst_of_pointer_motion_is_one_live_value_per_frame() {
    // Five motion events between two frames (a high-rate mouse on Linux): one live edit at the frame, then the commit of that value.
    assert_eq!(scrub_burst(true, keyboard::Modifiers::default()), [('s', 100.05), ('c', 100.05)]);
}

#[test]
fn a_fine_scrub_commits_the_fine_value_it_showed() {
    // Shift: 0.001 mm a pixel; the release commits that, not the value rounded back to the 0.01 mm display step.
    assert_eq!(scrub_burst(true, keyboard::Modifiers::SHIFT), [('s', 100.005), ('c', 100.005)]);
}

#[test]
fn a_field_that_only_commits_scrubs_too() {
    assert_eq!(scrub_burst(false, keyboard::Modifiers::default()), [('c', 100.05)]);
    // Mid-scrub it shows the scrubbed value: the app's stays put until the release.
    let input: UnitInput<'_, ()> = unit_input("", 0.1, Quantity::Length, &UnitSystem::MM_G_S).on_commit(|_| ());
    let m = Memory { drag: Some(Drag { last_x: 0.0, shown: 100.051, value: 100.05, pending: false }), ..Memory::default() };
    assert_eq!(input.display(&m), "100.05");
    let live: UnitInput<'_, ()> = unit_input("", 0.1, Quantity::Length, &UnitSystem::MM_G_S).on_commit(|_| ()).on_scrub(|_| ());
    assert_eq!(live.display(&m), "100.00", "a live field shows the app's value");
}

/// Presses and releases the left button at `(x, y)` over a lone field of `AutoOff` state and returns what it published.
fn click_at(x: f32, y: f32) -> Vec<&'static str> {
    let input: UnitInput<'_, &'static str> = unit_input("Ø", 0.1, Quantity::Length, &UnitSystem::MM_G_S).state(State::AutoOff).on_badge("reset");
    let mut sim = crate::widgets::simulator(Size::new(400.0, 100.0), Element::from(input));
    sim.point_at(Point::new(x, y));
    let click = [iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))];
    let _ = sim.simulate(click);
    sim.into_messages().collect()
}

#[test]
fn clicking_the_inactive_auto_badge_publishes_the_reset_and_the_field_does_not() {
    // The badge sits left of the unit chip at the right edge; the value text is in the middle of the field.
    assert_eq!(click_at(350.0, 14.0), ["reset"]);
    assert_eq!(click_at(395.0, 14.0), Vec::<&str>::new(), "the unit chip is not the badge");
    assert!(click_at(150.0, 14.0).is_empty());
}

#[test]
fn an_overridden_auto_looks_like_a_typed_value_with_a_faint_badge() {
    let input: UnitInput<'_, ()> = unit_input("Ø", 0.1, Quantity::Length, &UnitSystem::MM_G_S).state(State::AutoOff);
    assert_eq!(input.effective_badge(), Some(Badge::Auto));
    assert_eq!(input.tone(&Memory::default()), ValueTone::Ink);
}

#[test]
fn a_count_shows_and_steps_as_a_whole_number() {
    let m = Memory::default();
    let count: UnitInput<'_, ()> = unit_input("Lines", 3.0, Quantity::Count, &UnitSystem::MM_G_S);
    assert_eq!(count.display(&m), "3");
    assert_eq!(Quantity::Count.unit_for(UnitSystem::MM_G_S).step(), 1.0);
    let (_, value) = scrub(3.0, 1.0, 1.0, keyboard::Modifiers::default());
    assert_eq!(value, 4.0);
    let (_, value) = scrub(3.0, 2.0, 1.0, keyboard::Modifiers::SHIFT);
    // Whole-number units never take a fraction.
    assert_eq!(value, 3.0);
    let (_, value) = scrub(3.0, 2.0, 1.0, keyboard::Modifiers::default());
    assert_eq!(value, 7.0);
}
