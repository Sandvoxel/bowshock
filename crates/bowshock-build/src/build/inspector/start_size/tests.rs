use super::*;

fn tube_rocket() -> (Rocket, PartId) {
    let mut r = Rocket::default();
    let tube = r.insert(0, PartKind::BodyTube { length: 0.3, diameter: 0.041 }).unwrap();
    (r, tube)
}

#[test]
fn a_size_keeps_the_part_s_proportions() {
    let (mut r, tube) = tube_rocket();
    assert!(resize(&mut r, tube, 0.0820));
    let PartKind::BodyTube { length, diameter } = r.part(tube).unwrap().kind else { panic!() };
    assert!((diameter - 0.082).abs() < 1e-12 && (length - 0.6).abs() < 1e-9, "{length} {diameter}");
}

#[test]
fn a_motor_tube_goes_in_aft_and_follows_a_new_size_while_it_fits() {
    let (mut r, tube) = tube_rocket();
    assert!(resize(&mut r, tube, 0.0762));
    assert!(set_motor(&mut r, tube, Some(0.038)));
    let [ref mount] = r.motor_mounts()[..] else { panic!("one motor tube") };
    assert!((mount.inner_diameter - 0.038).abs() < 1e-9);
    let (_, aft) = r.part_span(tube).unwrap();
    assert!((mount.aft_station - aft).abs() < 1e-9, "flush with the aft end");
    // A bigger tube keeps the 38 mm motor; one too small for it drops the tube.
    assert!(resize(&mut r, tube, 0.1016));
    assert!((r.motor_mounts()[0].inner_diameter - 0.038).abs() < 1e-9);
    assert!(resize(&mut r, tube, 0.0247));
    assert!(r.motor_mounts().is_empty());
    assert!(set_motor(&mut r, tube, None) && r.motor_mounts().is_empty());
}

#[test]
fn motor_options_fit_the_airframe() {
    let labels = |d: f64| motor_options(d).into_iter().map(|(_, l)| l).collect::<Vec<_>>();
    assert_eq!(labels(0.038), ["24 mm", "29 mm", "Minimum diameter"]);
    assert_eq!(labels(0.0762), ["24 mm", "29 mm", "38 mm", "54 mm", "75 mm"]);
}
