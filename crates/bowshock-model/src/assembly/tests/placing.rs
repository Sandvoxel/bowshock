use super::*;

#[test]
fn a_stack_assembly_is_placed_with_its_own_geometry_and_new_ids() {
    let (rig, identity, [first, second, third]) = bay_thrice();
    let r = &rig.r;
    // 4 original parts + 2 bays; the third went to index 2, ahead of the first (which moved back to 3).
    assert_eq!(r.parts().len(), 6);
    assert_eq!(r.placement(first), Some(Placement::Stack { pod: None, index: 3 }));
    assert_eq!(r.placement(third), Some(Placement::Stack { pod: None, index: 2 }));
    assert_eq!(r.placement(second), Some(Placement::Stack { pod: None, index: 5 }));
    // New ids for every member; each instance has all six members and the parts are ordinary.
    let all: BTreeSet<PartId> = [first, second, third].into_iter().flat_map(|i| r.members(i)).collect();
    assert_eq!(all.len(), 18);
    for &i in &[second, third] {
        let members = r.members(i);
        assert_eq!(members.len(), 6);
        let tube = members.iter().copied().find(|&m| r.part(m).is_some()).unwrap();
        assert_eq!(r.internals_of(tube).count(), 4);
        assert_eq!(r.radials().iter().filter(|g| g.parent == tube).count(), 1);
        // The copy equals the original member for member (names and values kept).
        let altimeter = members.iter().copied().find(|&m| r.internal(m).is_some_and(|p| p.name.as_deref() == Some("Altimeter"))).unwrap();
        assert_eq!(r.internal(altimeter).unwrap().parent, tube);
    }
    assert_eq!(r.instances_of(&identity).count(), 3);
    // Stack rules: a bay is not a nose, so index 0 under a nose is refused, as is an index past the end.
    let mut work = rig.r.clone();
    assert_eq!(work.place(&identity, Placement::Stack { pod: None, index: 0 }), Err(AssemblyError::Insert(InsertError::SecondNose)));
    assert_eq!(work.place(&identity, Placement::Stack { pod: None, index: 99 }), Err(AssemblyError::Insert(InsertError::IndexOutOfRange)));
    assert_eq!(work.place(&identity, Placement::Internal { host: rig.upper, offset: 0.0 }), Err(AssemblyError::WrongTarget { expected: FragmentKind::Stack }));
    assert_eq!(work, rig.r, "a refused placement changes nothing");
    assert_eq!(rig.r.assembly_nodes(&identity, None, None).iter().map(|n| n.0).collect::<Vec<_>>(), (1..=6).collect::<Vec<_>>());
    assert_eq!(rig.r.assembly_nodes(&identity, None, Some(third)).iter().map(|n| n.0).collect::<Vec<_>>(), (1..=5).collect::<Vec<_>>());
}

#[test]
fn updating_an_assembly_changes_every_instance_and_nothing_else() {
    let (rig, identity, [first, second, third]) = bay_thrice();
    let mut r = rig.r.clone();
    // A motor on the booster's mount must survive (the mount is not part of the bay).
    let config = r.active_config_id();
    r.set_motor(config, rig.mount, Some(MotorRef::new("H128W", "Aerotech"))).unwrap();
    let before = r.clone();
    let placements: Vec<Option<Placement>> = [first, second, third].iter().map(|&i| r.placement(i)).collect();
    let old_members: Vec<Vec<PartId>> = [first, second, third].iter().map(|&i| r.members(i)).collect();

    // Edit the definition the way the editor does: open it as a document, change it, read it back.
    let def = r.assembly(&identity).unwrap().clone();
    let mut editor = def.to_rocket();
    let tube_id = editor.parts()[0].id;
    assert!(editor.set_dim(tube_id, Dim::Length, 0.4).is_some());
    let removed_local = editor.internals().iter().find(|p| matches!(p.kind, InternalKind::Bulkhead(b) if b.hole == Hole::Solid)).unwrap().id;
    editor.remove_internal(removed_local).unwrap();
    let added_local = editor.attach_internal(tube_id, 0.3, altimeter(None)).unwrap();
    assert!(added_local >= def.fragment.next_id(), "the editor never reuses a local id");
    let newer = AssemblyDef::from_rocket(identity.clone(), def.version + 1, "Avionics bay", &editor).unwrap();

    // Not newer: refused.
    assert_eq!(r.update_assembly(def.clone()), Err(AssemblyError::NotNewer { stored: 1, offered: 1 }));
    let report = r.update_assembly(newer.clone()).unwrap();
    assert_eq!(report.len(), 3);

    for (k, &i) in [first, second, third].iter().enumerate() {
        // The placement is kept, every instance has the new tube length and the new content.
        assert_eq!(r.placement(i), placements[k], "instance {k}");
        assert_eq!(r.instance(i).unwrap().version, 2);
        let members = r.members(i);
        let tube = members.iter().copied().find(|&m| r.part(m).is_some()).unwrap();
        assert_eq!(r.part(tube).unwrap().kind.length(), 0.4);
        assert_eq!(r.internals_of(tube).count(), 4, "one bulkhead gone, one altimeter new");
        assert!(!r.internals_of(tube).any(|p| matches!(p.kind, InternalKind::Bulkhead(b) if b.hole == Hole::Solid)));
        // Surviving members keep their ids; the removed one is gone; the new one has a new id.
        let update = report.iter().find(|u| u.instance == i).unwrap();
        assert_eq!(update.removed.len(), 1);
        assert_eq!(update.added.len(), 1);
        assert_eq!(update.kept.len(), 5);
        assert!(update.kept.iter().all(|id| old_members[k].contains(id)));
        assert!(old_members[k].contains(&update.removed[0]) && !members.contains(&update.removed[0]));
        assert!(!old_members[k].contains(&update.added[0]) && members.contains(&update.added[0]));
        assert!(r.kind_of(update.removed[0]).is_none());
    }
    // The original bay's tube kept its id (it is the instance made in place).
    assert_eq!(r.part(rig.bay).unwrap().kind.length(), 0.4);
    assert!(r.internal(rig.avionics).is_some() && r.internal(rig.bulkhead).is_none());
    assert_eq!(r.assembly(&identity), Some(&newer));

    // Nothing else changed: the other parts, the motor, the rest of the document.
    for id in [rig.nose, rig.upper, rig.booster] {
        assert_eq!(r.part(id), before.part(id));
    }
    assert_eq!(r.radial(rig.fins), before.radial(rig.fins));
    assert_eq!(r.internal(rig.mount), before.internal(rig.mount));
    assert_eq!(r.configurations(), before.configurations());
    assert!(r.configuration(config).unwrap().slot(rig.mount).unwrap().motor.is_some());
    assert_eq!(r.parts().len(), before.parts().len());
    assert_eq!(r.flights(), before.flights());
    // Lengthening three bays by 10 cm each lengthened the rocket by 30 cm.
    assert!((r.length() - before.length() - 0.3).abs() < 1e-12);
    // One definition, the same three instances, ids still unique.
    assert_eq!(r.instances().len(), 3);
    let ids = r.ids();
    assert_eq!(ids.len(), ids.iter().copied().collect::<BTreeSet<_>>().len());
    let saved = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(saved, r);

    // Update does not change a definition's kind: a surface assembly cannot become a stack.
    let mut surface = rig.r.clone();
    surface.group(&[rig.fins], "Fin can").unwrap();
    let mut stack_def = r.assembly(&identity).unwrap().clone();
    stack_def.identity = surface.assemblies().last().unwrap().identity.clone();
    stack_def.version = 2;
    let err = surface.update_assembly(stack_def).unwrap_err();
    assert_eq!(err, AssemblyError::KindChanged { from: FragmentKind::Surface, to: FragmentKind::Stack });
}

#[test]
fn updates_that_do_not_fit_leave_the_document_alone() {
    let (rig, identity, _) = bay_thrice();
    let mut r = rig.r.clone();
    let mut editor = r.assembly(&identity).unwrap().to_rocket();
    // A nose cone in the middle of the stack is refused by the stack rules.
    let tube_id = editor.parts()[0].id;
    editor.remove(tube_id);
    let nose = editor.insert(0, PartKind::NoseCone { shape: NoseShape::Conical, length: 0.1, diameter: D, tip_radius: 0.0 }).unwrap();
    let def = AssemblyDef::from_rocket(identity.clone(), 2, "Bay", &editor).unwrap();
    assert!(editor.part(nose).is_some());
    let before = r.clone();
    assert!(matches!(r.update_assembly(def), Err(AssemblyError::Insert(_))));
    assert_eq!(r, before);
}

#[test]
fn an_internal_assembly_follows_the_walls_of_a_wider_tube_and_reports_what_does_not_fit() {
    let mut rig = rig();
    rig.r.group(&[rig.avionics, rig.chute, rig.wall_ring, rig.bulkhead], "Payload").unwrap();
    let identity = rig.r.assemblies()[0].identity.clone();

    // A wider host: 98 mm.
    let wide = add_tube(&mut rig.r, 4, 0.4, 0.098);
    let bore = rig.r.inner_diameter_at(wide, 0.1).unwrap();
    let placed = rig.r.place(&identity, Placement::Internal { host: wide, offset: 0.1 }).unwrap();
    let members = rig.r.members(placed.instance);
    assert_eq!(members.len(), 4);
    let by_kind = |f: &dyn Fn(&InternalKind) -> bool| members.iter().copied().find(|&m| rig.r.internal(m).is_some_and(|p| f(&p.kind))).unwrap();
    let ring_id = by_kind(&|k| matches!(k, InternalKind::Bulkhead(b) if b.hole == Hole::Auto));
    let chute_id = by_kind(&|k| matches!(k, InternalKind::Parachute { .. }));
    let bulkhead_id = by_kind(&|k| matches!(k, InternalKind::Bulkhead(b) if b.hole == Hole::Solid));
    let avionics_id = by_kind(&|k| matches!(k, InternalKind::MassComponent { .. }));
    // The ring touched the old wall: it was resized to the new bore. The auto bulkhead resolves to it by itself.
    assert_eq!(placed.fit, Fit { resized: vec![ring_id], unfit: vec![] });
    let InternalKind::Bulkhead(Bulkhead { outer_diameter: Some(d), .. }) = rig.r.internal(ring_id).unwrap().kind else {
        panic!("ring lost its diameter");
    };
    assert!((d - bore).abs() < 1e-12, "{d} vs {bore}");
    assert_eq!(rig.r.resolved(bulkhead_id).unwrap().outer_diameter, bore);
    assert!(rig.r.resolved(bulkhead_id).unwrap().outer_auto);
    // The chute kept its own size (50 mm) and fits.
    assert_eq!(rig.r.internal(chute_id).unwrap().kind.given_outer_diameter(), Some(0.05));
    // Relative positions are kept: the avionics sat 5 cm before the ring group's ... the whole fragment moved by +0.1 - 0.0.
    let origin = rig.r.internal(bulkhead_id).unwrap().offset;
    assert!((origin - 0.1).abs() < 1e-12, "the bulkhead (fore-most member) is at the station asked for: {origin}");
    assert!((rig.r.internal(avionics_id).unwrap().offset - (0.1 + 0.05)).abs() < 1e-12);
    assert!((rig.r.internal(ring_id).unwrap().offset - (0.1 + 0.2)).abs() < 1e-12);

    // A narrower host: 54 mm. The ring that touched the wall follows it down, the 50 mm chute still fits, a 60 mm part does not.
    let mut rig2 = rig_with_wide_member();
    let narrow = add_tube(&mut rig2.r, 4, 0.4, 0.054);
    let identity = rig2.r.assemblies()[0].identity.clone();
    let placed = rig2.r.place(&identity, Placement::Internal { host: narrow, offset: 0.0 }).unwrap();
    let wide_member =
        rig2.r.members(placed.instance).into_iter().find(|&m| rig2.r.internal(m).is_some_and(|p| p.kind.given_outer_diameter() == Some(0.06))).unwrap();
    assert!(placed.fit.unfit.contains(&wide_member));
    assert!(placed.fit.resized.len() == 1);
    assert!(rig2.r.internal(wide_member).is_some(), "placed anyway, with its own size");

    // A host that is too short for the fragment is refused outright.
    let short = rig2.r.insert(5, tube(0.1, D)).unwrap();
    assert!(matches!(rig2.r.place(&identity, Placement::Internal { host: short, offset: 0.0 }), Err(AssemblyError::TooLong { .. })));
    assert_eq!(rig2.r.place(&identity, Placement::Internal { host: 999, offset: 0.0 }), Err(AssemblyError::NoSuchHost(999)));
}

/// An internal assembly with a wall-touching ring and a 60 mm tube that fits only a wide host.
fn rig_with_wide_member() -> Rig {
    let mut rig = rig();
    let wide = rig
        .r
        .attach_internal(rig.bay, 0.1, InternalKind::InnerTube { outer_diameter: 0.06, thickness: 0.001, length: 0.05, motor_mount: false, overhang: 0.0 })
        .unwrap();
    rig.r.group(&[rig.wall_ring, wide, rig.avionics], "Core").unwrap();
    rig
}

#[test]
fn internal_assemblies_move_between_tubes_with_the_same_fit_rules() {
    let mut rig = rig();
    let id = rig.r.group(&[rig.avionics, rig.chute, rig.wall_ring], "Payload").unwrap();
    let before_offsets: Vec<f64> = rig.r.members(id).iter().map(|&m| rig.r.internal(m).unwrap().offset).collect();
    // Slide along the bay: all members move by the same amount.
    let fit = rig.r.move_instance(id, Placement::Internal { host: rig.bay, offset: 0.0 }).unwrap();
    assert_eq!(fit, Fit::default());
    let after: Vec<f64> = rig.r.members(id).iter().map(|&m| rig.r.internal(m).unwrap().offset).collect();
    for (a, b) in after.iter().zip(&before_offsets) {
        assert!((a - (b - 0.05)).abs() < 1e-12);
    }
    // To another tube (narrower): the wall ring follows; ids kept.
    let ids_before = rig.r.members(id);
    let narrow = add_tube(&mut rig.r, 4, 0.5, 0.054);
    let fit = rig.r.move_instance(id, Placement::Internal { host: narrow, offset: 0.1 }).unwrap();
    assert_eq!(fit.resized, vec![rig.wall_ring]);
    assert_eq!(rig.r.members(id), ids_before);
    assert_eq!(rig.r.internal(rig.avionics).unwrap().parent, narrow);
    // Not onto a host that is not an airframe part, nor with the wrong kind of target.
    assert_eq!(rig.r.move_instance(id, Placement::Internal { host: 999, offset: 0.0 }), Err(AssemblyError::NoSuchHost(999)));
    assert!(matches!(rig.r.move_instance(id, Placement::Surface { host: narrow, offset: 0.0, angle: 0.0 }), Err(AssemblyError::WrongTarget { .. })));
    assert_eq!(rig.r.placement(id), Some(Placement::Internal { host: narrow, offset: 0.1 }));
}

#[test]
fn a_stack_assembly_moves_as_one_keeping_what_it_carries() {
    let (rig, _, [first, second, third]) = bay_thrice();
    let mut r = rig.r.clone();
    let before_members: Vec<Vec<PartId>> = [first, second, third].iter().map(|&i| r.members(i)).collect();
    let motor_config = r.active_config_id();
    r.set_motor(motor_config, rig.mount, Some(MotorRef::new("H128W", "Aerotech"))).unwrap();
    // Move the third (index 2) to the end: counting the stack without it.
    let without = r.parts().len() - 1;
    r.move_instance(third, Placement::Stack { pod: None, index: without }).unwrap();
    assert_eq!(r.placement(third), Some(Placement::Stack { pod: None, index: without }));
    assert_eq!(r.members(third), before_members[2], "same ids");
    assert_eq!(r.parts().last().unwrap().id, before_members[2].iter().copied().find(|&m| r.part(m).is_some()).unwrap());
    // What it carries went with it.
    let tube = r.parts().last().unwrap().id;
    assert_eq!(r.internals_of(tube).count(), 4);
    assert!(r.configuration(motor_config).unwrap().slot(rig.mount).is_some(), "motors stay");
    // The rules of the stack still apply: not above the nose.
    let before = r.clone();
    assert_eq!(r.move_instance(first, Placement::Stack { pod: None, index: 0 }), Err(AssemblyError::Insert(InsertError::SecondNose)));
    assert_eq!(r, before);
    // Every id is still unique, and the document survives a save.
    assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap(), r);
}

#[test]
fn surface_assemblies_place_and_move_with_their_relative_angles_and_offsets() {
    let mut rig = rig();
    // A fin can: the fin group and a lug on the booster (lug first, so the first radial part sets the angle).
    let lug = rig.r.attach_radial(rig.booster, 0.2, 1.0, 1, RadialKind::LaunchLug { length: 0.05, diameter: 0.01 }).unwrap();
    let id = rig.r.group(&[lug, rig.fins], "Aft kit").unwrap();
    let identity = rig.r.assemblies()[0].identity.clone();
    let def = rig.r.assemblies()[0].clone();
    assert_eq!(def.fragment.radials().len(), 2);
    assert_eq!(def.fragment.origin(), 0.2);
    // Place on the bay at 0.05 with the first part at 2.0 rad.
    let placed = rig.r.place(&identity, Placement::Surface { host: rig.bay, offset: 0.05, angle: 2.0 }).unwrap();
    let members = rig.r.members(placed.instance);
    let on_bay: Vec<&RadialPart> = rig.r.radials().iter().filter(|g| members.contains(&g.id)).collect();
    assert_eq!(on_bay.len(), 2);
    let lug2 = on_bay.iter().find(|g| matches!(g.kind, RadialKind::LaunchLug { .. })).unwrap();
    let fins2 = on_bay.iter().find(|g| g.kind.is_fin()).unwrap();
    // The fin group's 0.12 chord must stay on the 0.3 m bay: the origin is limited to 0.02 so every member stays on the host, keeping its distance.
    // The first radial part of the fragment in document order (the fin group; the lug was made later) sets the angle.
    assert!((lug2.offset - 0.02).abs() < 1e-9 && (fins2.angle - 2.0).abs() < 1e-12, "{}", lug2.offset);
    assert!((fins2.offset - (0.02 + 0.25)).abs() < 1e-9, "{}", fins2.offset);
    assert!(fins2.offset + fins2.kind.min_attached() <= 0.3 + 1e-12);
    // The fins' angle relative to the lug (0.3 vs 1.0 rad) is kept.
    let rel = (fins2.angle - lug2.angle).rem_euclid(std::f64::consts::TAU);
    let original = (rig.r.radial(rig.fins).unwrap().angle - rig.r.radial(lug).unwrap().angle).rem_euclid(std::f64::consts::TAU);
    assert!((rel - original).abs() < 1e-9);

    // Move the original instance one tube forward: same rules as move_radial.
    rig.r.move_instance(id, Placement::Surface { host: rig.upper, offset: 0.0, angle: 0.5 }).unwrap();
    assert_eq!(rig.r.radial(lug).unwrap().parent, rig.upper);
    assert_eq!(rig.r.radial(rig.fins).unwrap().parent, rig.upper);
    assert!((rig.r.radial(rig.fins).unwrap().offset - 0.25).abs() < 1e-12);
    assert!((rig.r.radial(rig.fins).unwrap().angle - 0.5).abs() < 1e-12);
    assert!((rig.r.radial(lug).unwrap().angle - (0.5 + 0.7)).abs() < 1e-12, "the lug keeps its angle relative to the fins");
    assert!(matches!(rig.r.move_instance(id, Placement::Surface { host: 999, offset: 0.0, angle: 0.0 }), Err(AssemblyError::NoSuchHost(999))));
    // A host too short for the fragment (0.25 m from the first part's origin to the fin's aft quarter) is refused.
    let tiny = rig.r.insert(4, tube(0.1, D)).unwrap();
    assert!(matches!(rig.r.place(&identity, Placement::Surface { host: tiny, offset: 0.0, angle: 0.0 }), Err(AssemblyError::TooLong { .. })));
}

#[test]
fn a_pod_set_is_a_surface_assembly_with_its_body_and_pods_do_not_nest() {
    let mut rig = rig();
    let pod = rig.r.attach_radial(rig.booster, 0.1, 0.0, 2, rig.r.default_pod()).unwrap();
    let body: Vec<PartId> = rig.r.radial(pod).unwrap().kind.pod_body().unwrap().ids().collect();
    let tube_in_pod = rig.r.pod_of(body[0]).map(|p| p.id);
    assert_eq!(tube_in_pod, Some(pod));
    let before = rig.r.clone();
    // Choosing a part inside the pod with its pod set chosen too: the set comes with its body.
    let id = rig.r.group(&[pod, body[0]], "Strap-ons").unwrap();
    assert_eq!(flat(&rig.r), flat(&before));
    assert_eq!(bits(&rig.r), bits(&before));
    let members: BTreeSet<PartId> = rig.r.members(id).into_iter().collect();
    assert!(body.iter().all(|b| members.contains(b)) && members.contains(&pod));
    assert!(rig.r.is_member(body[0]), "the parts inside a member pod are members");
    // Place a second set on the upper tube: new ids for the pod and everything in it.
    let identity = rig.r.assemblies()[0].identity.clone();
    let placed = rig.r.place(&identity, Placement::Surface { host: rig.upper, offset: 0.0, angle: 0.0 }).unwrap();
    assert_eq!(rig.r.pods().count(), 2);
    let second: BTreeSet<PartId> = rig.r.members(placed.instance).into_iter().collect();
    assert_eq!(second.len(), members.len());
    assert!(second.is_disjoint(&members));
    assert_eq!(rig.r.ids().len(), rig.r.ids().iter().copied().collect::<BTreeSet<_>>().len());
    // Pods do not nest: not onto a pod's own part.
    let inside = rig.r.pod_of(*second.iter().find(|&&m| rig.r.part(m).is_some()).unwrap()).unwrap().kind.pod_body().unwrap().parts()[1].id;
    assert_eq!(rig.r.place(&identity, Placement::Surface { host: inside, offset: 0.0, angle: 0.0 }), Err(AssemblyError::PodInPod));
    // Updating re-makes the bodies in place with their ids.
    let mut editor = rig.r.assembly(&identity).unwrap().to_rocket();
    let body_tube = editor.pods().next().unwrap().kind.pod_body().unwrap().parts()[1].id;
    editor.attach_internal(body_tube, 0.05, altimeter(None)).unwrap();
    let def = AssemblyDef::from_rocket(identity.clone(), 2, "Strap-ons", &editor).unwrap();
    let report = rig.r.update_assembly(def).unwrap();
    assert_eq!(report.len(), 2);
    assert!(report.iter().all(|u| u.added.len() == 1 && u.removed.is_empty()));
    assert!(rig.r.is_member(pod) && rig.r.pods().count() == 2);
}

#[test]
fn a_stack_goes_into_a_pods_stack() {
    let mut rig = rig();
    let pod = rig.r.attach_radial(rig.booster, 0.1, 0.0, 2, rig.r.default_pod()).unwrap();
    let tube_in_pod = rig.r.radial(pod).unwrap().kind.pod_body().unwrap().parts()[1].id;
    let seed = rig.r.insert(4, tube(0.1, 0.05)).unwrap();
    rig.r.attach_internal(seed, 0.02, altimeter(None)).unwrap();
    let id = rig.r.group(&[seed], "Short bay").unwrap();
    let identity = rig.r.assemblies()[0].identity.clone();
    // Into the pod's stack behind its body tube (index 2); counted in the pod's own stack.
    let nodes = rig.r.assembly_nodes(&identity, Some(pod), None);
    assert_eq!(nodes.last().map(|n| n.0), Some(2));
    let placed = rig.r.place(&identity, Placement::Stack { pod: Some(pod), index: 2 }).unwrap();
    assert_eq!(rig.r.pod_of(rig.r.members(placed.instance)[0]).map(|p| p.id), Some(pod));
    assert_eq!(rig.r.placement(placed.instance), Some(Placement::Stack { pod: Some(pod), index: 2 }));
    assert_eq!(rig.r.radial(pod).unwrap().kind.pod_body().unwrap().parts().len(), 3);
    assert!(rig.r.part(tube_in_pod).is_some());
    // A stack does not move between the rocket and a pod.
    assert_eq!(rig.r.move_instance(placed.instance, Placement::Stack { pod: None, index: 2 }), Err(AssemblyError::AcrossPods));
    assert_eq!(rig.r.move_instance(id, Placement::Stack { pod: Some(pod), index: 0 }), Err(AssemblyError::AcrossPods));
    // Within the pod it moves.
    rig.r.move_instance(placed.instance, Placement::Stack { pod: Some(pod), index: 1 }).unwrap();
    assert_eq!(rig.r.placement(placed.instance), Some(Placement::Stack { pod: Some(pod), index: 1 }));
    // Updating re-makes the bay in the pod's stack and in the rocket's, each where it is.
    let mut editor = rig.r.assembly(&identity).unwrap().to_rocket();
    let editor_tube = editor.parts()[0].id;
    editor.set_dim(editor_tube, Dim::Length, 0.2).unwrap();
    let def = AssemblyDef::from_rocket(identity.clone(), 2, "Short bay", &editor).unwrap();
    rig.r.update_assembly(def).unwrap();
    assert_eq!(rig.r.placement(placed.instance), Some(Placement::Stack { pod: Some(pod), index: 1 }));
    assert_eq!(rig.r.placement(id), Some(Placement::Stack { pod: None, index: 4 }));
    assert_eq!(rig.r.radial(pod).unwrap().kind.pod_body().unwrap().parts().len(), 3);
    let member_tube = rig.r.members(placed.instance).into_iter().find(|&m| rig.r.part(m).is_some()).unwrap();
    assert_eq!(rig.r.part(member_tube).unwrap().kind.length(), 0.2);
}

#[test]
fn an_assembly_with_a_nose_travels_to_another_document() {
    let rig = rig();
    let mut r = rig.r.clone();
    r.group(&[rig.nose, rig.upper], "Upper stage").unwrap();
    let def = AssemblyDef::from_bytes(&r.assemblies()[0].to_bytes()).unwrap();
    let identity = def.identity.clone();

    // Into an empty document: the nose goes first.
    let mut other = Rocket::default();
    other.add_assembly(def).unwrap();
    assert_eq!(other.assembly_nodes(&identity, None, None), vec![(0, 0.0)]);
    let first = other.place(&identity, Placement::Stack { pod: None, index: 0 }).unwrap();
    assert_eq!(other.parts().len(), 2);
    assert!(matches!(other.parts()[0].kind, PartKind::NoseCone { .. }));
    // A second nose is refused, in the middle or at the front; the document is untouched by the refusal.
    let before = other.clone();
    assert_eq!(other.place(&identity, Placement::Stack { pod: None, index: 0 }), Err(AssemblyError::Insert(InsertError::SecondNose)));
    assert_eq!(other.place(&identity, Placement::Stack { pod: None, index: 2 }), Err(AssemblyError::Insert(InsertError::NoseNotFirst)));
    assert_eq!(other, before);
    assert!(other.assembly_nodes(&identity, None, None).is_empty());
    // Moving it is moving the whole stack; the nose stays first, so the only index is 0 (without it, the stack is empty).
    assert_eq!(other.assembly_nodes(&identity, None, Some(first.instance)), vec![(0, 0.0)]);
    other.move_instance(first.instance, Placement::Stack { pod: None, index: 0 }).unwrap();
    assert_eq!(other, before);
}
