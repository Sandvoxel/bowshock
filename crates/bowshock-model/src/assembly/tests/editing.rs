use super::*;

#[test]
fn a_definition_opened_as_a_document_reads_back_unchanged_for_each_kind() {
    let rig = rig();
    let cases: [(&[PartId], FragmentKind); 4] = [
        (&[rig.bay], FragmentKind::Stack),
        (&[rig.bay, rig.booster], FragmentKind::Stack),
        (&[rig.avionics, rig.wall_ring, rig.chute], FragmentKind::Internal),
        (&[rig.fins], FragmentKind::Surface),
    ];
    for (ids, kind) in cases {
        let mut r = rig.r.clone();
        r.group(ids, "Thing").unwrap();
        let def = r.assemblies()[0].clone();
        assert_eq!(def.kind(), kind);
        let editor = def.to_rocket();
        assert_eq!(editor.stand_in().is_some(), kind != FragmentKind::Stack);
        assert_eq!(editor.parts().len(), def.fragment.parts().len() + usize::from(kind != FragmentKind::Stack));
        let back = AssemblyDef::from_rocket(def.identity.clone(), def.version, &def.name, &editor).unwrap();
        assert_eq!(back, def, "{kind:?}");
        // And through the editor's own file format.
        let saved = Rocket::from_bytes(&editor.to_bytes()).unwrap();
        assert_eq!(AssemblyDef::from_rocket(def.identity.clone(), def.version, &def.name, &saved).unwrap(), def);
    }

    // The stand-in is stripped, edits to the host become the recorded host, a formula that refers to the host is dropped.
    let mut r = rig.r.clone();
    r.group(&[rig.fins], "Fins").unwrap();
    let def = r.assemblies()[0].clone();
    let mut editor = def.to_rocket();
    let host = editor.stand_in().unwrap();
    let fins = editor.radials()[0].id;
    editor.set_formula(fins, Dim::Span, Expr::Ref(FieldRef::new(host, Dim::Diameter))).unwrap();
    editor.set_dim(host, Dim::Diameter, 0.1).unwrap();
    editor.apply_formulas();
    let edited = AssemblyDef::from_rocket(def.identity.clone(), 2, "Fins", &editor).unwrap();
    assert!((edited.fragment.host().unwrap().outer_diameter - 0.1).abs() < 1e-12);
    assert!(edited.fragment.parts().is_empty() && edited.fragment.formulas().is_empty());
    assert_eq!(edited.fragment.radials()[0].kind.fin_span(), Some(0.1), "the field kept the value the formula gave it");

    // An editor document with nothing in it, or radial and internal parts with no airframe part, is not an assembly.
    assert_eq!(AssemblyDef::from_rocket(AssemblyId::random(), 1, "x", &Rocket::default()), Err(AssemblyError::Empty));
    let mut mixed = def.to_rocket();
    mixed.attach_internal(mixed.stand_in().unwrap(), 0.05, altimeter(None)).unwrap();
    assert_eq!(AssemblyDef::from_rocket(AssemblyId::random(), 1, "x", &mixed), Err(AssemblyError::MixedClasses));
    // Motor assignments in the editor are not read.
    let mut stack = rig.r.clone();
    stack.group(&[rig.booster], "Booster").unwrap();
    let def = stack.assemblies()[0].clone();
    let mut editor = def.to_rocket();
    let mount = editor.internals().iter().find(|p| p.kind.is_motor_mount()).unwrap().id;
    let config = editor.active_config_id();
    editor.set_motor(config, mount, Some(MotorRef::new("H128W", "Aerotech"))).unwrap();
    assert_eq!(AssemblyDef::from_rocket(def.identity.clone(), def.version, &def.name, &editor).unwrap(), def);
}

/// A definition whose members use a custom finish (format 1.1) says so in its header; one that does not is readable by a 1.0 build.
#[test]
fn a_definition_with_a_custom_finish_requires_format_1_1() {
    let rig = rig();
    let requires = |bytes: &[u8]| (u16::from_le_bytes([bytes[12], bytes[13]]), u16::from_le_bytes([bytes[14], bytes[15]]));
    let mut r = rig.r.clone();
    r.group(&[rig.fins], "Fins").unwrap();
    let plain = r.assemblies()[0].clone();
    assert_eq!(plain.requires(), crate::FORMAT_BASE);
    assert_eq!(requires(&plain.to_bytes()), (1, 0));

    let mut r = rig.r.clone();
    assert!(r.set_finish(rig.fins, crate::Finish::Custom(60_000)));
    r.group(&[rig.fins], "Fins").unwrap();
    let custom = r.assemblies()[0].clone();
    assert_eq!(custom.requires(), FormatVersion { major: 1, minor: 1 });
    let bytes = custom.to_bytes();
    assert_eq!(requires(&bytes), (1, 1));
    assert_eq!(AssemblyDef::from_bytes(&bytes).unwrap(), custom);
}
