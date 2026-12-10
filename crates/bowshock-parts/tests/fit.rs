use std::collections::BTreeSet;

use bowshock_model::{Bulkhead, DeployEvent, Deployment, Hole, InternalKind, MaterialId, NoseShape, PartKind, RadialKind, Rocket};
use bowshock_parts::descent::{self, Descent};
use bowshock_parts::fit::{candidates, Context, Filter};
use bowshock_parts::require::{needs, Group, NeedKind};
use bowshock_parts::{apply::apply, Catalog, CatalogPart, Choice, Choices, Method};

fn catalog() -> Catalog {
    Catalog::from_json(include_bytes!("fixtures/mini_catalog.json")).unwrap()
}

fn row<'c>(c: &'c Catalog, id_part: &str) -> &'c CatalogPart {
    c.parts.iter().find(|p| p.id.contains(id_part)).unwrap()
}

struct Built {
    rocket: Rocket,
    ids: Vec<u64>,
}

/// Nose, 3" tube with inner tube + 2 rings, coupler, bulkhead, chute, cord and fins.
fn rocket() -> Built {
    let mut r = Rocket::default();
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::VonKarman, length: 0.4, diameter: 0.0794, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.9144, diameter: 0.0794 }).unwrap();
    let inner = r
        .attach_internal(tube, 0.6, InternalKind::InnerTube { outer_diameter: 0.0414, thickness: 0.0016, length: 0.3, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let ring1 = r.attach_internal(tube, 0.6, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
    let ring2 = r.attach_internal(tube, 0.85, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
    let coupler = r.attach_internal(tube, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.0016, length: 0.15, bay: None }).unwrap();
    let bulk = r.attach_internal(tube, 0.2, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Solid))).unwrap();
    let chute = r
        .attach_internal(
            tube,
            0.3,
            InternalKind::Parachute {
                diameter: 0.9,
                cd: 1.5,
                line_count: 6,
                line_length: 0.9,
                line_material: MaterialId::from_key("nylon").unwrap_or_else(|| MaterialId::from_key("ripstop_nylon").unwrap()),
                packed_length: 0.15,
                packed_diameter: Some(0.05),
                deploy: Deployment { event: DeployEvent::Apogee, delay: 0.0 },
            },
        )
        .unwrap();
    let cord = r.attach_internal(tube, 0.45, InternalKind::ShockCord { length: 1.8, packed_length: 0.05 }).unwrap();
    let fins = r.attach_radial(tube, 0.7, 0.0, 3, RadialKind::FinSet { root_chord: 0.15, tip_chord: 0.07, span: 0.1, sweep: 0.06, thickness: 0.003 }).unwrap();
    Built { rocket: r, ids: vec![nose, tube, coupler, bulk, chute, cord, inner, ring1, ring2, fins] }
}

#[test]
fn needs_in_station_order() {
    let b = rocket();
    let n = needs(&b.rocket);
    let [nose, tube, coupler, bulk, chute, cord, inner, ring1, ring2, fins] = b.ids[..] else { panic!() };
    assert_eq!(n.iter().map(|n| n.part).collect::<Vec<_>>(), vec![nose, tube, coupler, bulk, chute, cord, inner, ring1, ring2, fins]);
    assert!(matches!(n[0].kind, NeedKind::Nose { .. }));
    assert!(matches!(n[1].kind, NeedKind::Tube { .. }));
    assert_eq!(n[2].parent, Some(tube));
    let NeedKind::Ring { od, id, .. } = n[7].kind else { panic!() };
    assert!((od - (0.0794 - 2.0 * b.rocket.part(tube).unwrap().thickness)).abs() < 1e-9);
    assert!((id - 0.0414).abs() < 1e-9);
    let NeedKind::InnerTube { motor_mm, .. } = n[6].kind else { panic!() };
    assert_eq!(motor_mm, Some(38));
    let NeedKind::Chute { drogue, bore, .. } = n[4].kind else { panic!() };
    assert!(!drogue);
    assert!(bore.is_some());
    assert_eq!(n[4].group, Group::Recovery);
    assert_eq!(n[7].group, Group::MotorMount);
    assert_eq!(n[9].group, Group::Fins);
    assert_eq!(n[2].group, Group::Airframe);
}

#[test]
fn descent_formula_and_rank() {
    let r = descent::rate(2.0, 0.9144, 2.2);
    let expect = (2.0f64 * 2.0 * 9.80665 / (1.225 * 2.2 * std::f64::consts::PI * 0.4572f64.powi(2))).sqrt();
    assert!((r - expect).abs() < 0.05);
    assert_eq!(descent::rank(5.0, (3.0, 6.0)), 0.0);
    assert!((descent::rank(8.0, (3.0, 6.0)) - 2.0).abs() < 1e-12);
    assert!((descent::rank(1.0, (3.0, 6.0)) - 2.0).abs() < 1e-12);
    let (m, est) = descent::descended_mass(Some(r), 0.9144, 2.2, 9.0);
    assert!((m - 2.0).abs() < 1e-6 && !est);
    assert_eq!(descent::descended_mass(None, 0.9, 1.0, 9.0), (9.0, true));
    assert_eq!(descent::default_target(true, 6.0), (15.0, 30.0));
    assert_eq!(descent::default_target(false, 6.0), (0.0, 6.0));
}

#[test]
fn apply_wildman_to_body_tube() {
    let c = catalog();
    let b = rocket();
    let wildman = row(&c, "42374169231610");
    let out = apply(&b.rocket, b.ids[1], wildman);
    let part = out.part(b.ids[1]).unwrap();
    let PartKind::BodyTube { length, diameter } = part.kind else { panic!() };
    assert!((diameter - 0.07925).abs() < 1e-9);
    assert_eq!(length, 0.9144);
    assert!((part.thickness - 0.001525).abs() < 1e-6);
    assert_eq!(part.material, MaterialId::from_key("fiberglass").unwrap());
    // The original is untouched.
    assert!(matches!(b.rocket.part(b.ids[1]).unwrap().kind, PartKind::BodyTube { diameter, .. } if diameter == 0.0794));
}

#[test]
fn apply_chute_writes_diameter_and_cd() {
    let c = catalog();
    let b = rocket();
    let out = apply(&b.rocket, b.ids[4], row(&c, "31598590820442"));
    let InternalKind::Parachute { diameter, cd, packed_diameter, .. } = out.internal(b.ids[4]).unwrap().kind else { panic!() };
    assert_eq!((diameter, cd, packed_diameter), (0.9144, 1.55, Some(0.06604)));
}

fn ctx_for(b: &Built, mass: f64) -> Context {
    let mut ctx = Context::default();
    ctx.descent.insert(b.ids[4], Descent { mass, mass_estimated: false, target: (0.0, 6.0) });
    ctx
}

#[test]
fn chute_candidates_ranked_by_descent() {
    let c = catalog();
    let b = rocket();
    let n = needs(&b.rocket);
    let found = candidates(&n[4], &c, &[], &Filter::default(), &Choices::new(), &ctx_for(&b, 2.0));
    // Packed diameters over the bore are excluded; the 60" chute (0.1016 m) cannot go in a 3" tube.
    assert!(found.iter().all(|f| f.part.dims.packed_diameter_m.is_none_or(|p| p <= 0.0762)));
    assert!(!found.is_empty());
    assert!(found[0].rate.is_some());
    assert!(found.windows(2).all(|w| w[0].score <= w[1].score));
    let stock = candidates(&n[4], &c, &[], &Filter { in_stock_only: true, ..Filter::default() }, &Choices::new(), &ctx_for(&b, 2.0));
    assert!(stock.iter().all(|f| f.part.available != Some(false)));
    assert!(stock.len() < found.len());
    // A heavy rocket gets a warning.
    let heavy = candidates(&n[4], &c, &[], &Filter::default(), &Choices::new(), &ctx_for(&b, 20.0));
    assert!(heavy.iter().all(|f| !f.warnings.is_empty()));
}

#[test]
fn vendor_filter() {
    let c = catalog();
    let b = rocket();
    let n = needs(&b.rocket);
    let f = Filter { vendors: Some(BTreeSet::from(["buyrocketmotors".to_string()])), in_stock_only: false };
    let rings = candidates(&n[7], &c, &[], &f, &Choices::new(), &Context::default());
    assert!(!rings.is_empty() && rings.iter().all(|r| r.part.vendor == "buyrocketmotors"));
}

#[test]
fn a_cluster_needs_a_tube_per_motor_and_a_ring_with_a_hole_for_each_which_no_catalogue_ring_has() {
    let c = catalog();
    let mut b = rocket();
    let before = needs(&b.rocket);
    assert!(matches!(before[6].kind, NeedKind::InnerTube { count: 1, .. }) && matches!(before[7].kind, NeedKind::Ring { holes: 1, .. }));
    assert!(!candidates(&before[7], &c, &[], &Filter::default(), &Choices::new(), &Context::default()).is_empty());
    let mount = before[6].part;
    assert!(b.rocket.set_cluster(mount, Some(bowshock_model::MotorCluster::new(bowshock_model::ClusterLayout::Ring, 3))));
    let n = needs(&b.rocket);
    assert!(matches!(n[6].kind, NeedKind::InnerTube { count: 3, .. }), "{:?}", n[6].kind);
    let NeedKind::Ring { holes, .. } = n[7].kind else { panic!("{:?}", n[7].kind) };
    assert_eq!(holes, 3);
    assert!(candidates(&n[7], &c, &[], &Filter::default(), &Choices::new(), &Context::default()).is_empty(), "made, not bought");
}

#[test]
fn owned_ranks_first() {
    let c = catalog();
    let b = rocket();
    let n = needs(&b.rocket);
    let mut owned = row(&c, "39778653995199").clone();
    owned.vendor = "owned".into();
    owned.id = "owned:1".into();
    owned.price_usd = Some(0.0);
    owned.dims.id_m = Some(0.0414);
    owned.dims.od_m = Some(0.0762);
    let rings = candidates(
        &n[7],
        &c,
        std::slice::from_ref(&owned),
        &Filter { vendors: Some(BTreeSet::new()), in_stock_only: true },
        &Choices::new(),
        &Context::default(),
    );
    assert_eq!(rings.len(), 1);
    assert_eq!(rings[0].part.id, "owned:1");
}

#[test]
fn coupler_follows_chosen_tube() {
    let c = catalog();
    let b = rocket();
    let n = needs(&b.rocket);
    let coupler_need = &n[2];
    // Design: tube od 0.0794 with the default wall; any coupler must slide inside its bore.
    let NeedKind::Coupler { od, .. } = coupler_need.kind else { panic!() };
    let free = candidates(coupler_need, &c, &[], &Filter::default(), &Choices::new(), &Context::default());
    assert!(free.iter().all(|f| (f.part.dims.od_m.unwrap() - od).abs() < 0.0006));
    // Choosing the Wildman tube (id 0.0762) admits couplers up to 0.0762 and down to 0.0757.
    let mut chosen = Choices::new();
    chosen.insert(b.ids[1], Choice { method: Method::Buy, product: Some(row(&c, "42374169231610").id.clone()), ..Choice::default() });
    let with = candidates(coupler_need, &c, &[], &Filter::default(), &chosen, &Context::default());
    assert!(!with.is_empty());
    assert!(with.iter().all(|f| (0.0757..=0.0763).contains(&f.part.dims.od_m.unwrap())));
}

#[test]
fn tube_candidates_one_per_family() {
    let c = catalog();
    let b = rocket();
    let n = needs(&b.rocket);
    // Needs a 0.9144 m piece: the 34" LOC cardboard is excluded, LOC phenolic 36" fits.
    let found = candidates(&n[1], &c, &[], &Filter::default(), &Choices::new(), &Context::default());
    let keys: BTreeSet<_> = found.iter().map(|f| f.part.product_key().to_string()).collect();
    assert_eq!(keys.len(), found.len());
    assert!(found.iter().all(|f| f.cost.cut.is_some()));
    assert!(found.iter().any(|f| f.part.id.contains("40843611209919")));
    assert!(found.iter().all(|f| !f.part.id.contains("39778656125119")));
}

#[test]
fn a_tube_with_no_exact_match_lists_the_closest_as_near_misses() {
    let c = catalog();
    let mut r = Rocket::default();
    // 76.2 mm outside: the size real 3 in tubes have inside, so no exact match; the 3 in airframes (78.7 to 79.4 mm) are near.
    r.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let need = &needs(&r)[0];
    let found = candidates(need, &c, &[], &Filter::default(), &Choices::new(), &Context::default());
    assert!(!found.is_empty());
    assert!(found.iter().all(|f| f.near), "nothing is within the exact tolerance");
    let offs: Vec<f64> = found.iter().map(|f| (f.part.dims.od_m.unwrap() - 0.0762).abs()).collect();
    assert!(offs.iter().all(|o| *o <= 0.0762 * bowshock_parts::fit::NEAR + 1e-12));
    assert!(offs.windows(2).all(|w| w[0] <= w[1] + 1e-12), "closest first: {offs:?}");

    // An exact match sorts before every near miss.
    let mut r = Rocket::default();
    r.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.0794 }).unwrap();
    let found = candidates(&needs(&r)[0], &c, &[], &Filter::default(), &Choices::new(), &Context::default());
    let first_near = found.iter().position(|f| f.near).unwrap_or(found.len());
    assert!(first_near > 0 && found[first_near..].iter().all(|f| f.near));
}
