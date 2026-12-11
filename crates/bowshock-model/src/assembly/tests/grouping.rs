use super::*;

#[test]
fn grouping_each_kind_leaves_geometry_mass_and_stations_bit_identical() {
    let rig = rig();
    // A stack: the bay and what it carries (selecting the tube alone closes over its lug and internals).
    let mut r = rig.r.clone();
    let before = r.clone();
    let id = r.group(&[rig.bay], "Avionics bay").unwrap();
    assert_eq!(flat(&r), flat(&before));
    assert_eq!(bits(&r), bits(&before));
    let mut members = r.members(id);
    members.sort_unstable();
    let mut expect = vec![rig.bay, rig.lug, rig.bulkhead, rig.avionics, rig.wall_ring, rig.chute];
    expect.sort_unstable();
    assert_eq!(members, expect);
    assert!(r.is_member(rig.chute) && !r.is_member(rig.booster) && !r.is_member(rig.fins));
    assert_eq!(r.assemblies().len(), 1);
    let def = &r.assemblies()[0];
    assert_eq!((def.version, def.name.as_str(), def.kind()), (1, "Avionics bay", FragmentKind::Stack));
    assert_eq!(def.identity.as_str().len(), 32);
    // Local ids are the canonical order from 0: the tube, its lug, its internals.
    assert_eq!(def.fragment.ids(), (0..6).collect::<Vec<_>>());
    assert_eq!(def.fragment.next_id(), 6);
    assert_eq!(r.instance(id).unwrap().members.len(), 6);
    assert!(def.fragment.check().is_ok());

    // Internal parts of one tube.
    let mut r = rig.r.clone();
    let before = r.clone();
    let id = r.group(&[rig.avionics, rig.chute, rig.wall_ring], "Payload").unwrap();
    assert_eq!(flat(&r), flat(&before));
    assert_eq!(bits(&r), bits(&before));
    let def = &r.assemblies()[0];
    assert_eq!(def.kind(), FragmentKind::Internal);
    assert!(def.fragment.internals().iter().all(|i| i.parent == Fragment::HOST));
    assert_eq!(def.fragment.origin(), 0.05);
    let host = def.fragment.host().unwrap();
    assert!((host.length - 0.3).abs() < 1e-12 && (host.outer_diameter - D).abs() < 1e-12);
    assert_eq!(r.members(id).len(), 3);
    assert!(!r.is_member(rig.bulkhead));

    // Radial parts on one body.
    let mut r = rig.r.clone();
    let before = r.clone();
    r.group(&[rig.fins], "Fin can").unwrap();
    assert_eq!(flat(&r), flat(&before));
    assert_eq!(bits(&r), bits(&before));
    assert_eq!(r.assemblies()[0].kind(), FragmentKind::Surface);
    assert_eq!(r.assemblies()[0].fragment.radials()[0].parent, Fragment::HOST);
}

#[test]
fn a_run_of_airframe_parts_is_grouped_with_everything_they_carry() {
    let rig = rig();
    let mut r = rig.r.clone();
    let id = r.group(&[rig.bay, rig.booster], "Lower stage").unwrap();
    let members: BTreeSet<PartId> = r.members(id).into_iter().collect();
    for p in [rig.bay, rig.booster, rig.lug, rig.fins, rig.mount, rig.bulkhead, rig.chute] {
        assert!(members.contains(&p), "{p}");
    }
    assert!(!members.contains(&rig.upper) && !members.contains(&rig.nose));
    assert_eq!(r.placement(id), Some(Placement::Stack { pod: None, index: 2 }));
}

#[test]
fn what_cannot_be_an_assembly_is_refused_with_the_reason() {
    let rig = rig();
    let mut r = rig.r.clone();
    let before = r.clone();
    // Airframe parts that are not one run.
    assert_eq!(r.group(&[rig.upper, rig.booster], "x"), Err(AssemblyError::NotContiguous { gap: rig.bay }));
    // Internal parts in different hosts, no airframe part chosen.
    assert_eq!(r.group(&[rig.avionics, rig.mount], "x"), Err(AssemblyError::DifferentHosts));
    // Radial and internal parts together with no airframe part.
    assert_eq!(r.group(&[rig.lug, rig.avionics], "x"), Err(AssemblyError::MixedClasses));
    // An internal part chosen with airframe parts that do not hold it.
    assert_eq!(r.group(&[rig.upper, rig.avionics], "x"), Err(AssemblyError::NotCarried(rig.avionics)));
    assert_eq!(r.group(&[], "x"), Err(AssemblyError::Empty));
    assert_eq!(r.group(&[999], "x"), Err(AssemblyError::NoSuchPart(999)));
    assert_eq!(r, before, "a refusal changes nothing");
    for err in [AssemblyError::NotContiguous { gap: 3 }, AssemblyError::DifferentHosts, AssemblyError::MixedClasses] {
        assert!(!err.to_string().is_empty());
    }

    // A part belongs to one instance only; assemblies do not nest.
    let first = r.group(&[rig.avionics], "Altimeter").unwrap();
    assert_eq!(r.group(&[rig.avionics, rig.chute], "x"), Err(AssemblyError::AlreadyMember { part: rig.avionics, instance: first }));
    assert!(matches!(r.group(&[rig.bay], "x"), Err(AssemblyError::AlreadyMember { instance, .. }) if instance == first));
}

#[test]
fn a_fragment_check_names_what_is_wrong() {
    let mut rig = rig();
    rig.r.group(&[rig.bay], "Bay").unwrap();
    let good = rig.r.assemblies()[0].fragment.clone();
    assert!(good.check().is_ok());
    let invalid = |f: &Fragment| matches!(f.check(), Err(AssemblyError::Invalid(_)));

    let mut f = good.clone();
    f.internals[0].parent = 99;
    assert!(invalid(&f));
    let mut f = good.clone();
    f.host = Some(Host { outer_diameter: D, thickness: 0.001, length: 0.3 });
    assert!(invalid(&f), "a stack has no host");
    let mut f = good.clone();
    f.parts.clear();
    f.radials.clear();
    assert!(matches!(f.check(), Err(AssemblyError::MixedClasses) | Err(AssemblyError::Invalid(_))), "{:?}", f.check());
    let mut f = good.clone();
    f.internals.clear();
    f.parts.clear();
    f.radials[0].parent = 7;
    assert!(invalid(&f), "an internal or surface assembly needs its host");
    let mut f = good;
    f.formulas.push(crate::Formula { target: FieldRef::new(0, Dim::Length), expr: Expr::Ref(FieldRef::new(500, Dim::Length)), names: Default::default() });
    assert!(invalid(&f));
}
