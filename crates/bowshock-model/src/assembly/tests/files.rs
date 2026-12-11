use super::*;

#[test]
fn a_definition_round_trips_as_a_standalone_file() {
    let rig = rig();
    for ids in [vec![rig.bay], vec![rig.avionics, rig.chute], vec![rig.fins]] {
        let mut r = rig.r.clone();
        r.group(&ids, "Thing").unwrap();
        let def = r.assemblies()[0].clone();
        let bytes = def.to_bytes();
        assert_eq!(&bytes[..8], ASSEMBLY_MAGIC);
        assert_eq!(u16::from_le_bytes([bytes[8], bytes[9]]), crate::FORMAT.major);
        assert_eq!(AssemblyDef::from_bytes(&bytes).unwrap(), def);
        // A rocket file is not an assembly file and the other way round.
        assert!(matches!(Rocket::from_bytes(&bytes), Err(FormatError::NotBowshock)));
        assert!(matches!(AssemblyDef::from_bytes(&Rocket::default().to_bytes()), Err(FormatError::NotBowshock)));
        // Files that need a newer reader, damage and inconsistency are refused.
        let mut newer = bytes.clone();
        newer[12..14].copy_from_slice(&crate::FORMAT.major.to_le_bytes());
        newer[14..16].copy_from_slice(&(crate::FORMAT.minor + 1).to_le_bytes());
        assert!(matches!(AssemblyDef::from_bytes(&newer), Err(FormatError::NeedsNewer { .. })));
        assert!(matches!(AssemblyDef::from_bytes(&bytes[..bytes.len() / 2]), Err(FormatError::Corrupt(_))));
        let mut broken = def.clone();
        broken.fragment.next_id = 0;
        assert!(matches!(AssemblyDef::from_bytes(&broken.to_bytes()), Err(FormatError::Invalid(_))));
    }
    // The identity is text of 32 hex digits and is checked on the way in.
    let id = AssemblyId::random();
    assert_eq!(AssemblyId::parse(id.as_str()), Some(id.clone()));
    assert_eq!(AssemblyId::parse(&id.as_str().to_uppercase()), Some(id.clone()));
    assert_eq!(AssemblyId::parse("nope"), None);
    assert_ne!(id, AssemblyId::random());
    let json = serde_json::to_string(&id).unwrap();
    assert_eq!(serde_json::from_str::<AssemblyId>(&json).unwrap(), id);
    assert!(serde_json::from_str::<AssemblyId>("\"12\"").is_err());
}

#[test]
fn an_assembly_file_keeps_vendor_and_description() {
    let rig = rig();
    let mut r = rig.r.clone();
    r.group(&[rig.bay], "Bay").unwrap();
    let def = r.assemblies()[0].clone();
    let mut sold = def.clone();
    sold.description = "A 54 mm av-bay".to_string();
    sold.vendor = Some(crate::Vendor {
        manufacturer: "Acme".to_string(),
        part_number: "AV-54".to_string(),
        price_usd: Some(39.5),
        fits: vec!["54 mm".to_string()],
        ..crate::Vendor::default()
    });
    let (back, meta, _) = AssemblyDef::from_file(&sold.to_bytes()).unwrap();
    assert_eq!(back, sold);
    assert_eq!((meta.id.as_str(), meta.description.as_str()), (sold.identity.as_str(), "A 54 mm av-bay"));
    assert_eq!(meta.vendor, sold.vendor);
    // Opened as a document and back, the publisher and description stay.
    let editor = sold.to_rocket();
    assert_eq!(editor.info.vendor, sold.vendor);
    assert_eq!(AssemblyDef::from_rocket(sold.identity.clone(), sold.version, &sold.name, &editor).unwrap(), sold);
}

#[test]
fn a_document_with_assemblies_round_trips_and_older_files_have_none() {
    let (rig, _, _) = bay_thrice();
    let mut r = rig.r;
    r.group(&[rig.fins], "Fins").unwrap();
    // A shelf definition with no instance too.
    let mut other = Rocket::default();
    other.insert(0, tube(0.2, D)).unwrap();
    let t = other.parts()[0].id;
    other.attach_internal(t, 0.0, altimeter(None)).unwrap();
    other.group(&[t], "Spare bay").unwrap();
    let spare = other.assemblies()[0].clone();
    r.add_assembly(spare.clone()).unwrap();
    assert_eq!(r.add_assembly(spare.clone()), Err(AssemblyError::Duplicate(spare.identity.clone())));
    assert_eq!(r.assemblies().len(), 3);
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back, r);
    assert_eq!(back.instances(), r.instances());
    assert_eq!(back.assemblies(), r.assemblies());
    // The loaded document keeps working: new ids do not collide with instance ids.
    let mut back = back;
    let identity = back.assemblies()[0].identity.clone();
    let end = back.parts().len();
    let placed = back.place(&identity, Placement::Stack { pod: None, index: end }).unwrap();
    assert!(!back.ids().contains(&placed.instance) && back.instances().iter().filter(|i| i.id == placed.instance).count() == 1);
    // A document without any writes no assembly keys.
    let plain = crate::format::cbor_text(&rig_internal_instance().r.clone());
    assert!(plain.contains("instances"));
    assert!(!crate::format::cbor_text(&self::rig().r).contains("instances"));
    assert!(!crate::format::cbor_text(&self::rig().r).contains("assemblies"));
}

#[test]
fn loading_drops_a_damaged_instance_or_definition_and_keeps_the_parts() {
    let (rig, identity, [first, second, _]) = bay_thrice();
    let parts_before = rig.r.parts().len();
    // An instance whose member is gone.
    let mut r = rig.r.clone();
    r.instances.iter_mut().find(|i| i.id == second).unwrap().members.insert(0, 987_654);
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert!(back.instance(second).is_none() && back.instance(first).is_some());
    assert_eq!(back.parts().len(), parts_before);
    // A member shared by two instances: the later one is dropped.
    let mut r = rig.r.clone();
    let shared = r.instance(first).unwrap().members.clone();
    r.instances.iter_mut().find(|i| i.id == second).unwrap().members = shared;
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back.instances().len(), 2);
    // A definition that is not well-formed goes, with the instances that used it.
    let mut r = rig.r.clone();
    r.assemblies[0].fragment.next_id = 0;
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert!(back.assemblies().is_empty() && back.instances().is_empty());
    assert_eq!(back.parts().len(), parts_before);
    assert!(back.assembly(&identity).is_none());
    // A stand-in flag on a part that is not there is cleared.
    let mut r = rig.r.clone();
    r.stand_in = Some(31_337);
    assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().stand_in(), None);
}

#[test]
fn a_stand_in_document_carries_its_flag_through_a_save() {
    let mut rig = rig();
    rig.r.group(&[rig.fins], "Fins").unwrap();
    let editor = rig.r.assemblies()[0].to_rocket();
    let host = editor.stand_in().unwrap();
    let back = Rocket::from_bytes(&editor.to_bytes()).unwrap();
    assert_eq!(back.stand_in(), Some(host));
    assert_eq!(back, editor);
}
