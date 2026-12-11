use super::{Expr, FieldRef, FormulaError, FormulaStatus, Kind, Op, Value};
use crate::{Dim, PartId, PartKind, RadialKind, Rocket};

/// A tube (id 0) of 76.2 mm with a 4-fin group (id 1) on it.
fn rocket() -> (Rocket, PartId, PartId) {
    let mut r = Rocket::default();
    let tube = r.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let fins = r.attach_radial(tube, 0.3, 0.0, 4, RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.08, sweep: 0.06, thickness: 0.003 }).unwrap();
    (r, tube, fins)
}

fn od(part: PartId) -> Expr {
    Expr::Ref(FieldRef::new(part, Dim::Diameter))
}

fn mul(a: Expr, b: Expr) -> Expr {
    Expr::Bin(Box::new(a), Op::Mul, Box::new(b))
}

#[test]
fn text_form_round_trips() {
    let e = Expr::Bin(
        Box::new(mul(Expr::Num(0.5), od(3))),
        Op::Add,
        Box::new(Expr::Bin(Box::new(Expr::Num(0.002)), Op::Sub, Box::new(Expr::Neg(Box::new(Expr::Num(1e-7)))))),
    );
    let named = |p: PartId| Some(if p == 3 { "Body tube".to_string() } else { String::new() });
    let text = e.to_text(&named);
    assert_eq!(text, "0.5 * {body_tube#3.od} + (0.002 - -0.0000001)");
    assert_eq!(Expr::parse(&text).unwrap(), e);
}

#[test]
fn parentheses_follow_precedence() {
    // (a + b) * c keeps its parentheses; a - (b - c) keeps its tree.
    let a = Expr::parse("({#1.length} + {#2.length}) * 2").unwrap();
    assert_eq!(a.to_text(&|_| None), "({#1.length} + {#2.length}) * 2");
    let b = Expr::parse("1 - (2 - 3)").unwrap();
    assert_eq!(b.to_text(&|_| None), "1 - (2 - 3)");
    assert_eq!(b.eval(&|_| None), Ok(2.0));
    assert_eq!(Expr::parse("1 - 2 - 3").unwrap().eval(&|_| None), Ok(-4.0));
}

#[test]
fn parse_rejects_garbage() {
    assert!(Expr::parse("2 +").is_err());
    assert!(Expr::parse("{#x.od}").is_err());
    assert!(Expr::parse("{#1.nope}").is_err());
    assert!(Expr::parse("2 3").is_err());
    assert!(Expr::parse("(2").is_err());
}

#[test]
fn a_formula_follows_its_source_in_topological_order() {
    let (mut r, tube, fins) = rocket();
    // Root chord = 2 x tube diameter; tip chord = 0.4 x root chord (declared first, evaluated second).
    r.set_formula(fins, Dim::RootChord, mul(Expr::Num(2.0), od(tube))).unwrap();
    r.set_formula(fins, Dim::TipChord, mul(Expr::Num(0.4), Expr::Ref(FieldRef::new(fins, Dim::RootChord)))).unwrap();
    assert!((r.dim(fins, Dim::RootChord).unwrap() - 0.1524).abs() < 1e-12);
    assert!((r.dim(fins, Dim::TipChord).unwrap() - 0.06096).abs() < 1e-12);
    // Change the source: both dependants follow, in one apply.
    r.set_dim(tube, Dim::Diameter, 0.1).unwrap();
    r.apply_formulas();
    assert!((r.dim(fins, Dim::RootChord).unwrap() - 0.2).abs() < 1e-12);
    assert!((r.dim(fins, Dim::TipChord).unwrap() - 0.08).abs() < 1e-12);
    assert_eq!(r.dependants(tube, Dim::Diameter), vec![FieldRef::new(fins, Dim::RootChord)]);
    assert_eq!(r.dependants(fins, Dim::RootChord), vec![FieldRef::new(fins, Dim::TipChord)]);
}

#[test]
fn cycles_are_refused_with_the_field_that_already_uses_it() {
    let (mut r, _, fins) = rocket();
    let root = FieldRef::new(fins, Dim::RootChord);
    let tip = FieldRef::new(fins, Dim::TipChord);
    r.set_formula(fins, Dim::RootChord, mul(Expr::Num(2.0), Expr::Ref(tip))).unwrap();
    let before = r.clone();
    let err = r.set_formula(fins, Dim::TipChord, mul(Expr::Num(0.4), Expr::Ref(root))).unwrap_err();
    assert_eq!(err, FormulaError::Circular { target: tip, referenced: root });
    assert_eq!(r, before);
    // A field referring to itself is a cycle too.
    let err = r.set_formula(fins, Dim::TipChord, Expr::Ref(tip)).unwrap_err();
    assert_eq!(err, FormulaError::Circular { target: tip, referenced: tip });
    // A longer loop: a -> b -> c -> a.
    let sweep = FieldRef::new(fins, Dim::Sweep);
    r.set_formula(fins, Dim::TipChord, Expr::Ref(sweep)).unwrap();
    let err = r.set_formula(fins, Dim::Sweep, Expr::Ref(root)).unwrap_err();
    assert!(matches!(err, FormulaError::Circular { .. }));
}

#[test]
fn deleting_the_source_breaks_the_reference_and_keeps_the_last_value() {
    let (mut r, tube, fins) = rocket();
    r.set_formula(fins, Dim::RootChord, mul(Expr::Num(2.0), od(tube))).unwrap();
    let name = |p: PartId| r.kind_of(p).map(|k| k.name());
    assert_eq!(name(tube).as_deref(), Some("Body tube"));
    // Remove the tube's fins first (they hang off it), then the tube itself: use a second tube as the source instead.
    let mut r = Rocket::default();
    let a = r.insert(0, PartKind::BodyTube { length: 0.3, diameter: 0.1 }).unwrap();
    let b = r.insert(1, PartKind::BodyTube { length: 0.3, diameter: 0.1 }).unwrap();
    r.set_formula(b, Dim::Length, mul(Expr::Num(2.0), Expr::Ref(FieldRef::new(a, Dim::Length)))).unwrap();
    assert!((r.dim(b, Dim::Length).unwrap() - 0.6).abs() < 1e-12);
    r.remove(a).unwrap();
    r.apply_formulas();
    assert_eq!(r.formula_status(b, Dim::Length), FormulaStatus::Broken(vec![FieldRef::new(a, Dim::Length)]));
    assert!((r.dim(b, Dim::Length).unwrap() - 0.6).abs() < 1e-12, "the last valid value is kept");
    assert_eq!(r.formula(b, Dim::Length).unwrap().names.get(&a).map(String::as_str), Some("Body tube"));
    // Converting to a plain value drops the formula and keeps the number.
    assert!(r.clear_formula(b, Dim::Length));
    assert_eq!(r.value(b, Dim::Length), Some(Value::Plain(r.dim(b, Dim::Length).unwrap())));
}

#[test]
fn renaming_a_part_does_not_break_a_reference() {
    let (mut r, tube, fins) = rocket();
    r.set_formula(fins, Dim::RootChord, mul(Expr::Num(2.0), od(tube))).unwrap();
    r.set_name(tube, Some("Airframe".to_string()));
    r.apply_formulas();
    assert_eq!(r.formula_status(fins, Dim::RootChord), FormulaStatus::Ok);
    let f = r.formula(fins, Dim::RootChord).unwrap();
    assert_eq!(r.formula_name(f, tube).as_deref(), Some("Airframe"));
    assert!(f.expr.to_text(&|p| r.formula_name(f, p)).contains("{airframe#"));
}

#[test]
fn a_reference_to_a_missing_field_is_refused() {
    let (mut r, tube, fins) = rocket();
    assert!(matches!(r.set_formula(fins, Dim::RootChord, od(99)), Err(FormulaError::NoSuchField(_))));
    // A tube has no root chord.
    assert!(matches!(r.set_formula(tube, Dim::RootChord, Expr::Num(1.0)), Err(FormulaError::NoSuchField(_))));
}

#[test]
fn units_are_checked_and_scaled() {
    let (tube, fins) = (7, 8);
    let len = Expr::Ref(FieldRef::new(tube, Dim::Length));
    let ang = Expr::Ref(FieldRef::new(fins, Dim::Cant));
    // `0.5 * {len} + 2` typed in millimetres: the 0.5 stays, the 2 becomes metres.
    let typed = Expr::Bin(Box::new(mul(Expr::Num(0.5), len.clone())), Op::Add, Box::new(Expr::Num(2.0)));
    let si = typed.scaled(Kind::Length, 0.001).unwrap();
    assert_eq!(si, Expr::Bin(Box::new(mul(Expr::Num(0.5), len.clone())), Op::Add, Box::new(Expr::Num(0.002))));
    // And back to the display unit.
    assert_eq!(si.scaled(Kind::Length, 1000.0).unwrap(), typed);
    // A length divided by a length is a ratio: no good for a length field, fine for a scalar one.
    let ratio = Expr::Bin(Box::new(len.clone()), Op::Div, Box::new(len.clone()));
    assert!(ratio.scaled(Kind::Length, 0.001).is_err());
    assert!(ratio.scaled(Kind::Scalar, 1.0).is_ok());
    // `{len} / 2 * 3` : the divisor and factor are plain.
    let q = mul(Expr::Bin(Box::new(len.clone()), Op::Div, Box::new(Expr::Num(2.0))), Expr::Num(3.0));
    assert_eq!(q.scaled(Kind::Length, 0.001).unwrap(), q);
    // Lengths and angles do not mix.
    assert!(Expr::Bin(Box::new(len.clone()), Op::Add, Box::new(ang.clone())).scaled(Kind::Length, 0.001).is_err());
    assert!(ang.scaled(Kind::Length, 0.001).is_err());
    assert!(mul(len.clone(), len).scaled(Kind::Length, 0.001).is_err());
    // A pure number is fine anywhere.
    assert_eq!(Expr::Num(3.0).scaled(Kind::Length, 0.001).unwrap(), Expr::Num(0.003));
}

#[test]
fn formulas_survive_json_and_old_files_load() {
    let (mut r, tube, fins) = rocket();
    r.set_formula(fins, Dim::RootChord, Expr::Bin(Box::new(mul(Expr::Num(2.0), od(tube))), Op::Add, Box::new(Expr::Num(0.002)))).unwrap();
    let text = crate::format::cbor_text(&r);
    assert!(text.contains("2 * {body_tube#0.od} + 0.002"), "{text}");
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back.formulas(), r.formulas());
    assert_eq!(back, r);
    // A file without the field (an older document) loads with none.
    let mut value = crate::format::to_value(&r);
    let map = value.as_map_mut().unwrap();
    map.retain(|(k, _)| k.as_text() != Some("formulas"));
    assert!(crate::format::from_value(&value).unwrap().formulas().is_empty());
}

#[test]
fn a_hand_edited_cycle_is_dropped_on_load() {
    let (mut r, tube, fins) = rocket();
    r.set_formula(fins, Dim::RootChord, mul(Expr::Num(2.0), od(tube))).unwrap();
    let mut value = crate::format::to_value(&r);
    // Make the tube's diameter depend on the fin's root chord, which depends on it.
    use ciborium::cbor;
    let cycle = cbor!({ "part" => tube, "dim" => "od", "expr" => format!("{{#{fins}.root_chord}} / 2") }).unwrap();
    crate::format::entry(&mut value, "formulas").unwrap().as_array_mut().unwrap().push(cycle);
    let loaded = crate::format::from_value(&value).unwrap();
    assert!(loaded.formulas().len() <= 1, "{:?}", loaded.formulas());
}
