use super::*;

#[test]
fn detach_delete_and_remove_follow_their_rules() {
    let (rig, identity, [first, second, third]) = bay_thrice();
    let mut r = rig.r.clone();
    let before_parts = r.parts().to_vec();

    // Removing a definition is refused while instances exist.
    assert_eq!(r.remove_assembly(&identity), Err(AssemblyError::InUse { instances: 3 }));
    assert_eq!(r.remove_assembly(&AssemblyId::random()).map_err(|e| matches!(e, AssemblyError::NoSuchAssembly(_))), Err(true));

    // Detach: ordinary parts, nothing changes in the rocket, the definition stays.
    let members = r.members(first);
    let doc = flat(&r);
    let freed = r.detach(first).unwrap();
    assert_eq!(freed.len(), 6);
    assert!(members.iter().all(|&m| !r.is_member(m)));
    assert_eq!(flat(&r), doc);
    assert_eq!(r.parts(), before_parts);
    assert_eq!(r.assemblies().len(), 1);
    assert_eq!(r.detach(first), Err(AssemblyError::NoSuchInstance(first)));

    // Delete: the members go, by the rules of deleting the parts.
    let second_members = r.members(second);
    r.delete_instance(second).unwrap();
    assert!(second_members.iter().all(|&m| r.kind_of(m).is_none()));
    assert_eq!(r.parts().len(), before_parts.len() - 1);
    assert_eq!(r.instances().len(), 1);

    // ungroup: the last instance goes, the definition goes with it unless it is wanted on the shelf.
    let kept = {
        let mut k = r.clone();
        k.ungroup(third, true).unwrap();
        k
    };
    assert_eq!(kept.assemblies().len(), 1);
    assert!(kept.instances().is_empty());
    r.ungroup(third, false).unwrap();
    assert!(r.assemblies().is_empty() && r.instances().is_empty());
    // A definition with no instance is removable, and a duplicate is a new assembly.
    let mut r = kept;
    let copy = r.duplicate_assembly(&identity, "Bay B").unwrap();
    assert_ne!(copy, identity);
    let (a, b) = (r.assembly(&identity).unwrap().clone(), r.assembly(&copy).unwrap().clone());
    assert_eq!((b.version, b.name.as_str()), (1, "Bay B"));
    assert_eq!(a.fragment, b.fragment);
    r.remove_assembly(&identity).unwrap();
    assert_eq!(r.assemblies().len(), 1);
}

#[test]
fn deleting_one_member_the_ordinary_way_detaches_the_instance_first() {
    let (rig, _, [first, second, third]) = bay_thrice();
    let mut r = rig.r.clone();
    // A member internal part.
    let chute = r.members(second).into_iter().find(|&m| matches!(r.internal(m).map(|p| &p.kind), Some(InternalKind::Parachute { .. }))).unwrap();
    assert!(r.remove_internal(chute).is_some());
    assert!(r.instance(second).is_none() && r.instance(first).is_some());
    // The other members of it stay as ordinary parts.
    assert!(r.members(first).len() == 6);

    // A member airframe part: its whole instance goes ordinary, then the part and what is on it are deleted.
    let tube = r.members(third).into_iter().find(|&m| r.part(m).is_some()).unwrap();
    assert!(r.remove(tube).is_some());
    assert!(r.instance(third).is_none());

    // Removing a part that a member stands on (a host tube) detaches too.
    let mut rig2 = rig_internal_instance();
    let instance = rig2.r.instances()[0].id;
    assert!(rig2.r.remove(rig2.bay).is_some());
    assert!(rig2.r.instance(instance).is_none());
    assert!(rig2.r.instances().is_empty());

    // Splitting a tube that holds a member detaches; a fin group of an instance split into copies too.
    let mut rig3 = self::rig();
    rig3.r.group(&[rig3.fins], "Fins").unwrap();
    assert!(rig3.r.detach_radial(rig3.fins, 0).is_ok());
    assert!(rig3.r.instances().is_empty());
    let mut rig4 = rig_internal_instance();
    rig4.r.split_tube(rig4.bay, 0.1 + rig4.r.part_station(rig4.bay).unwrap()).unwrap();
    assert!(rig4.r.instances().is_empty());
}

#[test]
fn reconcile_drops_an_instance_that_lost_a_member_by_other_means() {
    let mut rig = rig_internal_instance();
    let instance = rig.r.instances()[0].id;
    // A part taken out and never put back (a carried part dropped on the bin).
    let taken = rig.r.take_internals(rig.bay);
    assert!(!taken.is_empty());
    assert_eq!(rig.r.members(instance).len(), 0, "members that are not there are not listed");
    assert_eq!(rig.r.reconcile_instances(), vec![instance]);
    assert!(rig.r.instances().is_empty());
    // Put back first: nothing to reconcile.
    let mut rig = rig_internal_instance();
    let taken = rig.r.take_internals(rig.bay);
    rig.r.restore_internals(taken);
    assert!(rig.r.reconcile_instances().is_empty());
    assert_eq!(rig.r.instances().len(), 1);
}

#[test]
fn renaming_a_definition_bumps_its_version_and_its_instances() {
    let (mut rig, id, _) = bay_thrice();
    let r = &mut rig.r;
    let before = r.assembly(&id).unwrap().version;
    r.rename_assembly(&id, "Payload bay").unwrap();
    assert_eq!(r.assembly(&id).unwrap().name, "Payload bay");
    assert_eq!(r.assembly(&id).unwrap().version, before + 1);
    assert!(r.instances_of(&id).all(|i| i.version == before + 1));
    // The same name again is no change.
    r.rename_assembly(&id, "Payload bay").unwrap();
    assert_eq!(r.assembly(&id).unwrap().version, before + 1);
    let unknown = AssemblyId::random();
    assert_eq!(r.rename_assembly(&unknown, "x"), Err(AssemblyError::NoSuchAssembly(unknown.clone())));
}
