use super::formulas::{charge_mass, charge_pressure, separation_energy};
use super::*;
use crate::bulkhead::{Bulkhead, Hole};
use crate::geometry::{NoseShape, PartKind};
use crate::internal::{DeployEvent, Deployment, InternalKind};
use crate::recovery::JointChoice;
use crate::rocket::Rocket;
use crate::PartId;

/// A nose cone (0.3 m) with a 40 mm shoulder, an upper tube (0.5 m, 76.2 mm outer, 2 mm wall), the main-chute tube (0.5 m) and
/// a booster tube (0.5 m). A coupler (0.2 m) sits in the upper tube's aft end, running 0.1 m into the main tube.
fn rocket() -> (Rocket, [PartId; 4]) {
    let mut r = Rocket::default();
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let main = r.insert(2, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let booster = r.insert(3, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    (r, [nose, upper, main, booster])
}

fn chute(r: &mut Rocket, parent: PartId, offset: f64) -> PartId {
    let kind = InternalKind::Parachute {
        diameter: 0.6,
        cd: 0.8,
        line_count: 6,
        line_length: 0.6,
        line_material: crate::MaterialId::BRAIDED_NYLON_3MM,
        packed_length: 0.1,
        packed_diameter: None,
        deploy: Deployment { event: DeployEvent::Apogee, delay: 0.0 },
    };
    r.attach_internal(parent, offset, kind).unwrap()
}

fn charge(r: &mut Rocket, parent: PartId, offset: f64, setup: ChargeSetup) -> PartId {
    r.attach_internal(parent, offset, InternalKind::EjectionCharge { setup }).unwrap()
}

#[test]
fn the_standard_constants_agree_with_the_published_calculators() {
    // R T in in lbf per gram: 22.16 ft lbf/(lbm degR) x 12 x 3307 degR / 453.59 g/lbm = 1938.
    let per_gram_in_lbf = 22.16 * 12.0 * 3307.0 / 453.592_37;
    assert!((BP_ENERGY / 1000.0 / (LBF * 0.0254) - per_gram_in_lbf).abs() < 2.0, "{per_gram_in_lbf}");
    // The usual worked example: a 4 in by 12 in compartment at 15 psi takes about 1.2 g.
    let v = std::f64::consts::FRAC_PI_4 * 0.1016_f64.powi(2) * 0.3048;
    let g = charge_mass(15.0 * PSI, v);
    assert!((g * 1000.0 - 1.17).abs() < 0.03, "{g}");
    assert!((charge_pressure(g, v) / PSI - 15.0).abs() < 1e-9);
}

#[test]
fn a_pin_preset_has_a_lower_and_an_upper_bound() {
    // Lower: 9 600 psi on the minor area (Fetter Table 6-1); upper: Feretich's 10 500 psi on the pitch area.
    for (kind, lower, upper) in [(PinKind::Nylon256, 31.0, 46.0), (PinKind::Nylon440, 49.8, 76.0), (PinKind::Nylon632, 74.9, 114.0)] {
        assert!((kind.lower() / LBF - lower).abs() < 0.3, "{kind:?} lower {}", kind.lower() / LBF);
        assert!((kind.upper() / LBF - upper).abs() < 0.5, "{kind:?} upper {}", kind.upper() / LBF);
        assert!(kind.lower() < kind.upper());
    }
    assert_eq!((PinKind::Custom(300.0).lower(), PinKind::Custom(300.0).upper()), (300.0, 300.0));
}

#[test]
fn a_charge_fires_the_end_of_its_tube_where_its_chute_opens() {
    let (mut r, [_, upper, main, _]) = rocket();
    let c = chute(&mut r, upper, 0.1);
    r.set_device_joint(c, JointChoice::Joint(main));
    let ch = charge(&mut r, upper, 0.45, ChargeSetup::default());
    assert_eq!(r.charge_joint(ch).map(|j| j.between), Some((upper, main)), "the chute's joint");
    assert_eq!(r.charge_joint_options(ch).len(), 2);
    // The user can pick the other end.
    assert!(r.set_charge_setup(ch, ChargeSetup { joint: Some(upper), ..Default::default() }));
    assert_eq!(r.charge_joint(ch).unwrap().between.1, upper);
    // A joint that is not an end of its tube is ignored.
    assert!(r.set_charge_setup(ch, ChargeSetup { joint: Some(9999), ..Default::default() }));
    assert_eq!(r.charge_joint(ch).unwrap().between.1, main);
}

#[test]
fn the_compartment_is_the_charges_tube() {
    let (mut r, [_, upper, main, _]) = rocket();
    let ch = charge(&mut r, upper, 0.45, ChargeSetup { joint: Some(main), ..Default::default() });
    let e = r.charge(ch).expect("a compartment");
    assert_eq!(e.compartment.part, upper);
    assert!(e.compartment.fore);
    assert!((e.compartment.free_length - 0.5).abs() < 1e-9, "{}", e.compartment.free_length);
    // A bulkhead ends it.
    r.attach_internal(upper, 0.1, InternalKind::Bulkhead(Bulkhead::new(0.01).with_hole(Hole::Solid))).unwrap();
    assert!((r.charge(ch).unwrap().compartment.free_length - 0.39).abs() < 1e-9);
}

#[test]
fn a_coupler_through_the_joint_starts_the_gas_behind_its_end_and_is_the_stroke() {
    let (mut r, [_, upper, main, _]) = rocket();
    r.attach_internal(upper, 0.4, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
    let ch = charge(&mut r, upper, 0.05, ChargeSetup { joint: Some(main), ..Default::default() });
    let comp = r.charge(ch).unwrap().compartment;
    assert!(comp.fore);
    assert!((comp.start - 0.7).abs() < 1e-9);
    assert!((comp.stroke - 0.1).abs() < 1e-9);
    assert!((comp.free_length - 0.4).abs() < 1e-9, "from the coupler's end to the tube's fore end: {}", comp.free_length);
}

#[test]
fn a_closed_bay_end_bounds_the_chamber_at_its_cap() {
    let (mut r, [_, upper, main, _]) = rocket();
    let cp = r.attach_internal(upper, 0.4, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
    let ch = charge(&mut r, upper, 0.05, ChargeSetup { joint: Some(main), ..Default::default() });
    let plain = r.charge(ch).unwrap().compartment;
    // A bay with a stepped fore end: the gas starts at the cap's outer face, and the cap slides out with the coupler.
    let mut bay = crate::Bay::default_for(0.07);
    assert!(bay.fore.is_stepped() && bay.fore.cap() == 0.0032);
    assert!(r.set_bay(cp, bay.clone()));
    let comp = r.charge(ch).unwrap().compartment;
    assert!((comp.start - (plain.start - 0.0032)).abs() < 1e-9, "{} vs {}", comp.start, plain.start);
    assert!((comp.stroke - (plain.stroke + 0.0032)).abs() < 1e-9);
    assert!((comp.free_length - (plain.free_length - 0.0032)).abs() < 1e-9);
    // An open or unstepped end behaves as a plain coupler's.
    let unstepped = crate::BayEnd { disc: crate::Disc { stepped: crate::Stepped::Off, ..crate::BayEnd::new().disc }, ..crate::BayEnd::new() };
    for end in [crate::BayEnd { closed: false, ..crate::BayEnd::new() }, unstepped] {
        bay.fore = end;
        assert!(r.set_bay(cp, bay.clone()));
        let comp = r.charge(ch).unwrap().compartment;
        assert!((comp.start - plain.start).abs() < 1e-9 && (comp.free_length - plain.free_length).abs() < 1e-9);
    }
}

#[test]
fn a_bay_wholly_in_the_tube_ends_the_chamber_at_its_outer_face() {
    let (mut r, [_, upper, main, _]) = rocket();
    let cp = r.attach_internal(upper, 0.1, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
    let ch = charge(&mut r, upper, 0.4, ChargeSetup { joint: Some(main), ..Default::default() });
    let plain = r.charge(ch).unwrap().compartment;
    assert!(r.set_bay(cp, crate::Bay::default_for(0.07)));
    let comp = r.charge(ch).unwrap().compartment;
    // The aft cap's outer face is 3.2 mm behind the coupler's aft end: the chamber is that much shorter.
    assert!((comp.free_length - (plain.free_length - 0.0032)).abs() < 1e-9, "{} vs {}", comp.free_length, plain.free_length);
}

#[test]
fn the_numbers_follow_from_the_volume_and_the_pins() {
    let (mut r, [_, upper, main, _]) = rocket();
    let ch = charge(&mut r, upper, 0.45, ChargeSetup { joint: Some(main), ..Default::default() });
    let e = r.charge(ch).unwrap();
    let d = e.compartment.inner_diameter;
    let volume = std::f64::consts::FRAC_PI_4 * d * d * 0.5;
    assert!((e.volume - volume).abs() < 1e-12);
    assert!((e.recommended - 15.0 * PSI * volume / BP_ENERGY).abs() < 1e-9);
    assert!((e.charge - e.recommended).abs() < 1e-12, "no stored charge takes the calculator's");
    assert!((e.pressure / PSI - 15.0).abs() < 1e-9);
    assert!((e.force - 15.0 * PSI * e.area).abs() < 1e-6);
    // Two 2-56 pins: the margin is against their upper bound.
    let mut s = r.charge_setup(ch).unwrap().clone();
    s.pins = 2;
    assert!(r.set_charge_setup(ch, s.clone()));
    let e = r.charge(ch).unwrap();
    assert!((e.required - (2.0 * PinKind::Nylon256.upper() + FRICTION_NORMAL)).abs() < 1e-9);
    assert!((e.holds - (2.0 * PinKind::Nylon256.lower() + FRICTION_NORMAL)).abs() < 1e-9);
    assert!((e.margin - e.force / e.required).abs() < 1e-12);
    // Entered grams give the reverse: half the charge, half the pressure.
    s.charge = Some(e.recommended / 2.0);
    assert!(r.set_charge_setup(ch, s));
    let half = r.charge(ch).unwrap();
    assert!((half.pressure / PSI - 7.5).abs() < 1e-9);
    assert!(half.stored && half.margin < e.margin);
}

#[test]
fn sizing_by_force_gives_the_margin_over_the_strongest_pins() {
    let (mut r, [_, upper, main, _]) = rocket();
    let setup = ChargeSetup { joint: Some(main), pins: 3, pin: PinKind::Nylon440, size_by: SizeBy::Force, margin: 1.5, ..Default::default() };
    let ch = charge(&mut r, upper, 0.45, setup);
    let e = r.charge(ch).unwrap();
    let wanted = (3.0 * PinKind::Nylon440.upper() + FRICTION_NORMAL) * 1.5;
    assert!((e.force - wanted).abs() < 1e-6 * wanted, "{} vs {wanted}", e.force);
    assert!((e.margin - 1.5).abs() < 1e-9);
    assert!(e.breaks());
    // No pins: the floor pressure still pushes the gear out.
    let none = ChargeSetup { joint: Some(main), size_by: SizeBy::Force, ..Default::default() };
    assert!(r.set_charge_setup(ch, none));
    assert!((r.charge(ch).unwrap().sized_pressure - MIN_SIZED_PRESSURE).abs() < 1e-9);
}

#[test]
fn a_backup_is_a_fifth_or_half_a_gram_more_than_its_primary() {
    assert!((backup_mass(0.0100) - 0.0120).abs() < 1e-12, "a fifth more of a large charge");
    assert!((backup_mass(0.0010) - 0.0015).abs() < 1e-12, "half a gram more of a small one");
    let (mut r, [_, upper, main, _]) = rocket();
    let primary = charge(&mut r, upper, 0.45, ChargeSetup { joint: Some(main), pins: 2, ..Default::default() });
    let backup = charge(&mut r, upper, 0.40, ChargeSetup { joint: Some(main), role: ChargeRole::Backup, ..Default::default() });
    let (p, b) = (r.charge(primary).unwrap(), r.charge(backup).unwrap());
    assert!((b.recommended - backup_mass(p.charge)).abs() < 1e-12);
    assert_eq!((b.pins, b.pin), (2, PinKind::Nylon256), "the pins are the primary's");
    assert_eq!(r.charges_at(main), vec![primary, backup]);
    assert_eq!(r.joint_ejection(main).unwrap().part, Some(primary), "the joint is the primary's");
    // The primary's entered charge carries to the backup.
    let mut s = r.charge_setup(primary).unwrap().clone();
    s.charge = Some(0.01);
    r.set_charge_setup(primary, s);
    assert!((r.charge(backup).unwrap().charge - 0.012).abs() < 1e-12);
}

#[test]
fn a_charge_weighs_its_powder_and_a_holder() {
    let (mut r, [_, upper, main, _]) = rocket();
    let ch = charge(&mut r, upper, 0.45, ChargeSetup { joint: Some(main), charge: Some(0.002), ..Default::default() });
    let m = r.component_mass(ch).unwrap().mass;
    assert!((m - (HOLDER_MASS + 0.002)).abs() < 1e-9, "{m}");
}

#[test]
fn a_joint_with_no_charge_part_still_has_the_suggestion() {
    let (mut r, [_, upper, main, _]) = rocket();
    let c = chute(&mut r, upper, 0.1);
    r.set_device_joint(c, JointChoice::Joint(main));
    let e = r.joint_ejection(main).expect("the suggestion");
    assert_eq!(e.part, None);
    assert!((e.pressure / PSI - 15.0).abs() < 1e-9);
    assert!(r.charge_parts().is_empty());
}

#[test]
fn pins_are_sized_for_the_load_with_a_safety_and_at_least_two() {
    // No friction credited.
    assert_eq!(pins_for(10.0, 138.0, 0.0), 2);
    assert_eq!(pins_for(400.0, 138.0, 0.0), 6);
    assert_eq!(pins_for(f64::NAN, 138.0, 0.0), MIN_PINS);
    assert_eq!(pins_for(1e9, 138.0, 0.0), MAX_PINS);
    // The friction hold counts toward the pins' share, but two pins are the fewest that are fitted.
    assert_eq!(pins_for(400.0, 138.0, 414.0), 3);
    assert_eq!(pins_for(400.0, 138.0, 138.0), 5);
    assert_eq!(pins_for(300.0, 138.0, 500.0), MIN_PINS);
}

#[test]
fn friction_that_holds_the_load_with_the_safety_needs_no_pins() {
    let f = FRICTION_NORMAL;
    // Exactly at the threshold: load x safety = friction.
    assert!(friction_enough(f / PIN_SAFETY, f));
    assert_eq!(pins_for(f / PIN_SAFETY, 138.0, f), 0);
    // Just over it: pins are needed, and at least the symmetric two.
    assert!(!friction_enough(f / PIN_SAFETY * 1.01, f));
    assert_eq!(pins_for(f / PIN_SAFETY * 1.01, 138.0, f), MIN_PINS);
    // No load at all, or no friction to count on.
    assert_eq!(pins_for(0.0, 138.0, f), 0);
    assert_eq!(pins_for(0.0, 138.0, 0.0), MIN_PINS);
    assert!(!friction_enough(f64::NAN, f));
}

#[test]
fn a_tighter_fit_holds_more_and_leaks_less() {
    let (mut r, [_, upper, main, _]) = rocket();
    let ch = charge(&mut r, upper, 0.45, ChargeSetup { joint: Some(main), ..Default::default() });
    let at = |r: &mut Rocket, fit: JointFit, friction: Option<f64>| {
        let mut s = r.charge_setup(ch).unwrap().clone();
        s.fit = fit;
        s.friction = friction;
        r.set_charge_setup(ch, s);
        r.charge(ch).unwrap()
    };
    let [tight, normal, loose] = JointFit::ALL.map(|f| at(&mut r, f, None));
    assert!(tight.friction > normal.friction && normal.friction > loose.friction);
    assert!((normal.friction - 10.0 * LBF).abs() < 1e-9 && !normal.friction_stored);
    assert!(tight.leak_area < normal.leak_area && normal.leak_area < loose.leak_area);
    // The share of the bore's circumference times the effective gap.
    let d = normal.compartment.inner_diameter;
    assert!((normal.leak_area - std::f64::consts::PI * d * LEAK_SHARE * LEAK_GAP_NORMAL).abs() < 1e-12, "{}", normal.leak_area);
    // A typed friction hold overrides the fit's and sets the recommendation's threshold.
    let typed = at(&mut r, JointFit::Normal, Some(100.0));
    assert!((typed.friction - 100.0).abs() < 1e-9 && typed.friction_stored);
    assert!(typed.pin_check(49.0).friction_enough && !typed.pin_check(51.0).friction_enough);
    assert_eq!(typed.pin_check(49.0).recommended, 0);
    // The pins add to it.
    let mut s = r.charge_setup(ch).unwrap().clone();
    s.pins = 2;
    r.set_charge_setup(ch, s);
    let both = r.charge(ch).unwrap();
    assert!((both.holds - (2.0 * both.pin.lower() + 100.0)).abs() < 1e-9);
}

#[test]
fn the_energy_splits_by_mass_and_stops_when_the_joint_does_not_break() {
    // 15 psi on 18 cm^2 over 0.1 m stroke is about 19 J.
    let (p, a, v, s) = (15.0 * PSI, 0.0018, 0.0009, 0.1);
    let e = separation_energy(p, v, a, s, 0.0, 0.0);
    assert!(e > 0.9 * p * a * s * 0.9 && e < p * a * s, "{e}");
    assert!(separation_energy(p, v, a, s, 400.0, 0.0) == 0.0, "pins that the pressure cannot shear");
    assert!(separation_energy(p, v, a, s, 100.0, 0.0) < e);
    // Momentum: m1 v1 = m2 v2 and the relative speed is v1 + v2.
    let rel = relative_speed(e, 1.0, 3.0);
    let (v1, v2) = (rel * 3.0 / 4.0, rel / 4.0);
    assert!((0.5 * v1 * v1 * 1.0 + 0.5 * v2 * v2 * 3.0 - e).abs() < 1e-9);
    assert_eq!(relative_speed(0.0, 1.0, 1.0), 0.0);
}

#[test]
fn a_setup_round_trips_and_bad_numbers_are_dropped() {
    let (mut r, [_, upper, main, _]) = rocket();
    let setup = ChargeSetup {
        charge: Some(0.0015),
        role: ChargeRole::Backup,
        joint: Some(main),
        pins: 3,
        pin: PinKind::Custom(150.0),
        size_by: SizeBy::Force,
        pressure: Some(10.0 * PSI),
        margin: 1.8,
        packing: Packing::Piston,
        fit: JointFit::Tight,
        friction: Some(60.0),
        tests: vec![TestShot { date: "2026-12-03".into(), charge: 0.002, passed: true, note: "clean".into() }],
    };
    let ch = charge(&mut r, upper, 0.45, setup.clone());
    assert!(!r.set_charge_setup(ch, setup.clone()), "the same setup changes nothing");
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back.charge_setup(ch), Some(&setup));
    assert!(!r.set_charge_setup(9999, setup), "no such charge");
    let bad =
        ChargeSetup { charge: Some(f64::NAN), pins: 200, pressure: Some(-1.0), margin: f64::NAN, pin: PinKind::Custom(-3.0), ..Default::default() }.sanitized();
    assert_eq!((bad.charge, bad.pins, bad.pressure, bad.margin, bad.pin), (None, MAX_PINS, None, DEFAULT_MARGIN, PinKind::Nylon256));
}

#[test]
fn a_document_that_stored_setups_per_joint_still_loads() {
    // A leftover `ejection` map in the recovery choices is ignored on load.
    use ciborium::Value;
    let (r, _) = rocket();
    let mut value: Value = ciborium::from_reader(&*{
        let mut out = Vec::new();
        ciborium::into_writer(&r, &mut out).unwrap();
        out
    })
    .unwrap();
    if let Value::Map(entries) = &mut value {
        let old = Value::Map(vec![(
            Value::Text("ejection".into()),
            Value::Map(vec![(Value::Integer(7.into()), Value::Map(vec![(Value::Text("pins".into()), Value::Integer(2.into()))]))]),
        )]);
        entries.push((Value::Text("recovery".into()), old));
    }
    let mut bytes = Vec::new();
    ciborium::into_writer(&value, &mut bytes).unwrap();
    let back: Rocket = ciborium::from_reader(&*bytes).unwrap();
    assert!(back.recovery.is_empty());
}

#[test]
fn removing_the_charge_part_removes_its_mass_and_setup() {
    let (mut r, [_, upper, main, _]) = rocket();
    let before = r.dry_mass().mass;
    let ch = charge(&mut r, upper, 0.45, ChargeSetup { joint: Some(main), ..Default::default() });
    assert!(r.dry_mass().mass > before);
    r.remove_internal(ch);
    assert!((r.dry_mass().mass - before).abs() < 1e-12);
}
