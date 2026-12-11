use super::*;

#[test]
fn formulas_inside_a_fragment_survive_and_bind_to_the_new_instance() {
    let mut rig = rig();
    let r = &mut rig.r;
    // Inside the bay: the lug's diameter follows half the bay's length; and one that refers outside (the booster): frozen.
    let inside = Expr::Bin(Box::new(Expr::Num(0.1)), Op::Mul, Box::new(Expr::Ref(FieldRef::new(rig.bay, Dim::Length))));
    r.set_formula(rig.lug, Dim::Length, inside).unwrap();
    r.set_formula(rig.bay, Dim::Diameter, Expr::Ref(FieldRef::new(rig.upper, Dim::Diameter))).unwrap();
    r.set_formula(rig.avionics, Dim::Length, Expr::Num(0.08)).unwrap();
    assert_eq!(r.formulas().len(), 3);
    let diameter_before = r.part(rig.bay).unwrap().kind.aft_diameter();

    let id = r.group(&[rig.bay], "Bay").unwrap();
    // The formula that refers to the upper tube is gone from the document; the field kept its value.
    assert!(r.formula(rig.bay, Dim::Diameter).is_none());
    assert_eq!(r.part(rig.bay).unwrap().kind.aft_diameter(), diameter_before);
    // The inside formula (and the constant one) stays and is in the definition over local ids.
    assert!(r.formula(rig.lug, Dim::Length).is_some());
    let def = r.assemblies()[0].clone();
    assert_eq!(def.fragment.formulas().len(), 2);
    assert!(def.fragment.formulas().iter().all(|f| f.expr.refs().iter().all(|x| def.fragment.ids().contains(&x.part))));
    assert_eq!(r.instance(id).unwrap().members.len(), 6);

    // Place a second instance: its formulas bind to its own ids, and it follows its own bay.
    let end = r.parts().len();
    let placed = r.place(&def.identity, Placement::Stack { pod: None, index: end }).unwrap();
    let members = r.members(placed.instance);
    let tube2 = members.iter().copied().find(|&m| r.part(m).is_some()).unwrap();
    let lug2 = r.radials().iter().find(|g| g.parent == tube2).unwrap().id;
    let f = r.formula(lug2, Dim::Length).unwrap();
    assert_eq!(f.expr.refs(), vec![FieldRef::new(tube2, Dim::Length)]);
    assert!(members.contains(&lug2));
    // Lengthen the second bay by its own dimension: only its lug follows.
    r.set_dim(tube2, Dim::Length, 0.5).unwrap();
    r.apply_formulas();
    assert!((r.dim(lug2, Dim::Length).unwrap() - 0.05).abs() < 1e-12);
    assert!((r.dim(rig.lug, Dim::Length).unwrap() - 0.03).abs() < 1e-12);

    // Updating re-binds: the formula is re-made over the (kept) ids; no stale copies.
    let mut newer = def.clone();
    newer.version = 2;
    r.update_assembly(newer).unwrap();
    assert_eq!(r.formulas().len(), 4);
    assert!(r.formula(lug2, Dim::Length).is_some());
}
