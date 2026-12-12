use super::*;
use bowshock_ui::ui::size_label;
use bowshock_ui::units::UnitSystem;

#[test]
fn defaults_follow_the_reference_diameter() {
    let cat = axial_catalogue();
    let (nose, tube, transition) = (&cat[0].1, &cat[5].1, &cat[6].1);
    assert_eq!(size_label(tube, UnitSystem::MM_G_S), "Ø76.2 × 600.0");
    assert_eq!(size_label(transition, UnitSystem::MM_G_S), "Ø76.2 → Ø54.0 × 76.2");
    assert_eq!(sized(nose, Some(0.1)).fore_diameter().max(sized(nose, Some(0.1)).aft_diameter()), 0.1);
    // A transition keeps its ratio and its length.
    let big = sized(transition, Some(0.1524));
    assert_eq!(size_label(&big, UnitSystem::MM_G_S), "Ø152.4 → Ø108.0 × 76.2");
    assert_eq!(sized(tube, None), *tube);
}

#[test]
fn size_lines_follow_the_kit() {
    let coupler = &structure_catalogue()[2].1;
    assert_eq!(internal_size(&structure_catalogue()[1].1, None, UnitSystem::MM_G_S), "Ø auto × 6.3");
    let u = UnitSystem::MM_G_S;
    assert_eq!(internal_size(coupler, None, u), "Ø auto × 152.4");
    assert_eq!(internal_size(&mass_catalogue()[4].1, None, u), "100 g · 30.0");
    // In a mixed set the lengths are inches and the mass kilograms in the same row.
    let mixed = u.with(bowshock_ui::units::Family::Length, "in").with(bowshock_ui::units::Family::Mass, "kg");
    assert_eq!(internal_size(&mass_catalogue()[4].1, None, mixed), "0.100 kg · 1.18");
    // A charge says its grams (or auto) and its role.
    let charge = recovery_catalogue().pop().unwrap().1;
    assert_eq!(internal_size(&charge, None, u), "auto · primary");
    let set = InternalKind::EjectionCharge { setup: bowshock_model::ChargeSetup { charge: Some(0.0026), ..Default::default() } };
    assert_eq!(internal_size(&set, None, u), "2.6 g · primary");
}

#[test]
fn the_bin_offers_an_ejection_charge_that_goes_at_the_fore_end_of_the_forward_tube() {
    let (name, kind) = recovery_catalogue().into_iter().last().unwrap();
    assert_eq!(name, "Ejection charge");
    assert!(matches!(&kind, InternalKind::EjectionCharge { setup } if *setup == bowshock_model::ChargeSetup::default()));
    let mut r = bowshock_model::Rocket::default();
    r.insert(0, axial_catalogue()[0].1.clone()).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
    let host = items::host_for(&r, bowshock_app_core::Selection::None, items::zone_of(&kind)).unwrap();
    assert_eq!(host, tube);
    let first = items::default_offset(&r, host, &kind);
    assert_eq!(first, 0.0);
    let id = r.attach_internal(host, first, kind.clone()).unwrap();
    assert!(r.charge_setup(id).is_some());
    assert!((items::default_offset(&r, host, &kind) - (0.6 - bowshock_model::CHARGE_LENGTH)).abs() < 1e-9, "the second goes aft");
}

#[test]
fn empty_rocket_highlights_body_tube_first() {
    let mut ctx = Ctx::new();
    let drags = crate::drag::Drags::default();
    let bin = State::from_env(&ctx.env);
    let listed = bin.listed(&ctx);
    let b_ref = BuildRef { core: &ctx, drag: &drags };
    let started: Vec<String> = listed
        .iter()
        .filter_map(|(id, item)| {
            let view = bin.row_view(*id, item, b_ref);
            view.start.then_some(view.name)
        })
        .collect();
    assert_eq!(started, vec!["Body tube".to_string()]);

    // Once the rocket has a part, the starter highlight turns off.
    ctx.doc.edit("Add body tube", |r| r.insert(0, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap());
    let b_ref = BuildRef { core: &ctx, drag: &drags };
    let any_started = listed.iter().any(|(id, item)| bin.row_view(*id, item, b_ref).start);
    assert!(!any_started);
}
