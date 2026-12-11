use super::*;

const ALL_QUANTITIES: [Quantity; 16] = [
    Quantity::Length,
    Quantity::Mass,
    Quantity::Angle,
    Quantity::Velocity,
    Quantity::Acceleration,
    Quantity::Force,
    Quantity::Impulse,
    Quantity::Pressure,
    Quantity::Density,
    Quantity::Area,
    Quantity::Time,
    Quantity::Temperature,
    Quantity::Roughness,
    Quantity::Altitude,
    Quantity::Percentage,
    Quantity::Calibers,
];

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

fn u(q: Quantity, symbol: &str) -> &'static Unit {
    q.units().iter().find(|u| u.symbol == symbol).expect("unit exists")
}

fn none(_: &str) -> Option<f64> {
    None
}

fn pq(text: &str, q: Quantity, symbol: &str) -> Result<f64, String> {
    parse_quantity(text, q, u(q, symbol), &none)
}

fn assert_pq(text: &str, q: Quantity, symbol: &str, expected: f64) {
    let got = pq(text, q, symbol).unwrap_or_else(|e| panic!("{text:?} failed: {e}"));
    assert!(close(got, expected), "{text:?}: got {got}, expected {expected}");
}

fn err_of(text: &str, q: Quantity, symbol: &str) -> ParseError {
    parse_expr(text, q, u(q, symbol)).expect_err("should fail to parse")
}

#[test]
fn round_trip_every_unit() {
    for q in ALL_QUANTITIES {
        for unit in q.units() {
            for shown in [0.0, 1.0, -3.5, 123.456, 1e4] {
                let back = unit.from_si(unit.to_si(shown));
                assert!(close(back, shown), "{:?} {}: {shown} -> {back}", q, unit.symbol);
            }
        }
    }
}

#[test]
fn unit_constants() {
    // 1 in = 25.4 mm exactly; 1 ft = 12 in.
    assert!(close(u(Quantity::Length, "in").to_si(1.0), 0.0254));
    assert!(close(u(Quantity::Length, "ft").to_si(1.0), 12.0 * 0.0254));
    // 1 lb = 0.45359237 kg; 1 oz = 1/16 lb.
    assert!(close(u(Quantity::Mass, "lb").to_si(1.0), 0.45359237));
    assert!(close(u(Quantity::Mass, "oz").to_si(16.0), 0.45359237));
    // g0 = 9.80665 m/s² (standard gravity).
    assert_eq!(u(Quantity::Acceleration, "g").to_si(1.0), 9.80665);
    // 1 lbf = 0.45359237 kg * 9.80665 m/s².
    assert!(close(u(Quantity::Force, "lbf").to_si(1.0), 0.45359237 * 9.80665));
    assert!(close(u(Quantity::Force, "lbf").to_si(1.0), 4.4482216152605));
    // 1 mil = 25.4 µm.
    assert!(close(u(Quantity::Roughness, "mil").to_si(1.0), 25.4e-6));
    // 1 mph = 0.44704 m/s; 1 km/h = 1/3.6 m/s.
    assert!(close(u(Quantity::Velocity, "mph").to_si(1.0), 0.44704));
    assert!(close(u(Quantity::Velocity, "km/h").to_si(36.0), 10.0));
    // 1 lb/ft³ = 16.018463... kg/m³.
    assert!(close(u(Quantity::Density, "lb/ft³").to_si(1.0), 16.018463373960138));
    // 1 g/cm³ = 1000 kg/m³.
    assert!(close(u(Quantity::Density, "g/cm³").to_si(1.0), 1000.0));
    assert!(close(u(Quantity::Area, "in²").to_si(1.0), 0.00064516));
    assert!(close(u(Quantity::Angle, "°").to_si(180.0), std::f64::consts::PI));
    assert!(close(u(Quantity::Percentage, "%").to_si(50.0), 0.5));
}

#[test]
fn temperature_conversions() {
    let c = u(Quantity::Temperature, "°C");
    let k = u(Quantity::Temperature, "K");
    let f = u(Quantity::Temperature, "°F");
    assert!(close(c.to_si(0.0), 273.15));
    assert!(close(f.to_si(212.0), 373.15));
    assert!(close(f.to_si(32.0), 273.15));
    // K = (F + 459.67) * 5/9
    assert!(close(f.to_si(-459.67), 0.0));
    assert!(close(k.to_si(300.0), 300.0));
    assert!(close(c.from_si(373.15), 100.0));
    assert!(close(f.from_si(273.15), 32.0));
    assert_eq!(format_in(273.15, c), "0.0");
    assert_eq!(format_in(373.15, f), "212.0");
    // A Fahrenheit suffix typed in a Celsius field: 100 °F = 37.8 °C.
    let v = parse_quantity("100°F", Quantity::Temperature, c, &none).expect("parses");
    assert_eq!(format_in(v, c), "37.8");
    assert_pq("20°C", Quantity::Temperature, "K", 293.15);
    assert_pq("300 K", Quantity::Temperature, "°C", 300.0);
}

#[test]
fn format_examples() {
    let s = UnitSystem::MM_G_S;
    assert_eq!(format(0.1524, Quantity::Length, &s), ("152.40".to_string(), "mm"));
    assert_eq!(format_in(0.0762, u(Quantity::Length, "in")), "3.000");
    assert_eq!(format_in(1.284, u(Quantity::Mass, "kg")), "1.284");
    assert_eq!(format_in(std::f64::consts::FRAC_PI_6, u(Quantity::Angle, "°")), "30.0");
    assert_eq!(format(1.92, Quantity::Calibers, &s), ("1.92".to_string(), "cal"));
    assert_eq!(format_in(0.7, u(Quantity::Percentage, "%")), "70.0");
    assert_eq!(format_in(1000.0, u(Quantity::Altitude, "ft")), "3281");
    assert_eq!(format_in(1000.0, u(Quantity::Altitude, "km")), "1.000");
    assert_eq!(format_in(2700.0, u(Quantity::Density, "kg/m³")), "2700");
}

#[test]
fn format_edge_cases() {
    let mm = u(Quantity::Length, "mm");
    assert_eq!(format_in(-0.0, mm), "0.00");
    assert_eq!(format_in(-1e-9, mm), "0.00");
    assert_eq!(format_in(-0.0015, mm), "-1.50");
    assert_eq!(format_in(f64::NAN, mm), "—");
    assert_eq!(format_in(f64::INFINITY, mm), "—");
    assert_eq!(format(f64::NAN, Quantity::Mass, &UnitSystem::M_KG_S), ("—".to_string(), "kg"));
    assert_eq!(format_in(1234.5678, u(Quantity::Length, "m")), "1234.5678");
}

#[test]
fn step_is_power_of_ten() {
    assert!(close(u(Quantity::Length, "mm").step(), 0.01));
    assert!(close(u(Quantity::Length, "in").step(), 0.001));
    assert!(close(u(Quantity::Angle, "°").step(), 0.1));
    assert_eq!(u(Quantity::Density, "kg/m³").step(), 1.0);
    assert_eq!(u(Quantity::Altitude, "m").step(), 1.0);
}

#[test]
fn next_unit_cycles_and_wraps() {
    let units = Quantity::Length.units();
    let mut unit = &units[0];
    let mut seen = Vec::new();
    for _ in 0..units.len() {
        seen.push(unit.symbol);
        unit = Quantity::Length.next_unit(unit);
    }
    assert_eq!(seen, ["mm", "cm", "m", "in", "ft"]);
    assert_eq!(unit.symbol, "mm");
    for q in ALL_QUANTITIES {
        let last = q.units().last().expect("non-empty");
        assert_eq!(q.next_unit(last).symbol, q.units()[0].symbol);
        assert_eq!(q.unit_index(last), q.units().len() - 1);
    }
    // Not found: index 0.
    assert_eq!(Quantity::Mass.unit_index(u(Quantity::Length, "ft")), 0);
    assert_eq!(Quantity::Percentage.next_unit(&Quantity::Percentage.units()[0]).symbol, "%");
}

#[test]
fn unit_orders_and_decimals() {
    let syms = |q: Quantity| q.units().iter().map(|u| u.symbol).collect::<Vec<_>>();
    assert_eq!(syms(Quantity::Mass), ["g", "kg", "oz", "lb"]);
    assert_eq!(syms(Quantity::Velocity), ["m/s", "km/h", "ft/s", "mph"]);
    assert_eq!(syms(Quantity::Temperature), ["°C", "K", "°F"]);
    assert_eq!(syms(Quantity::Altitude), ["m", "ft", "km", "mi"]);
    assert_eq!(syms(Quantity::Acceleration), ["g", "m/s²", "ft/s²"]);
    assert_eq!(syms(Quantity::Pressure), ["kPa", "psi"]);
    let dec = |q: Quantity| q.units().iter().map(|u| u.decimals).collect::<Vec<_>>();
    assert_eq!(dec(Quantity::Length), [2, 3, 4, 3, 4]);
    assert_eq!(dec(Quantity::Mass), [1, 3, 2, 3]);
    assert_eq!(dec(Quantity::Angle), [1, 3]);
    assert_eq!(dec(Quantity::Density), [0, 3, 1]);
    assert_eq!(dec(Quantity::Area), [1, 2, 4, 3]);
    assert_eq!(dec(Quantity::Time), [2, 1, 2]);
    assert_eq!(dec(Quantity::Altitude), [0, 0, 3, 3]);
    assert_eq!(dec(Quantity::Roughness), [1, 2]);
}

#[test]
fn unit_for_each_preset() {
    let sym = |q: Quantity, s: UnitSystem| q.unit_for(s).symbol;
    use Quantity::*;
    let expect: [(UnitSystem, [&str; 12]); 5] = [
        (UnitSystem::MM_G_S, ["mm", "g", "m/s", "g", "N", "N·s", "g/cm³", "mm²", "µm", "m", "°C", "kPa"]),
        (UnitSystem::CM_G_S, ["cm", "g", "m/s", "g", "N", "N·s", "g/cm³", "cm²", "µm", "m", "°C", "kPa"]),
        (UnitSystem::M_KG_S, ["m", "kg", "m/s", "m/s²", "N", "N·s", "kg/m³", "m²", "µm", "m", "°C", "kPa"]),
        (UnitSystem::IN_OZ_S, ["in", "oz", "ft/s", "g", "lbf", "lbf·s", "lb/ft³", "in²", "mil", "ft", "°F", "psi"]),
        (UnitSystem::FT_LB_S, ["ft", "lb", "ft/s", "g", "lbf", "lbf·s", "lb/ft³", "in²", "mil", "ft", "°F", "psi"]),
    ];
    for (system, want) in expect {
        let got = [
            sym(Length, system),
            sym(Mass, system),
            sym(Velocity, system),
            sym(Acceleration, system),
            sym(Force, system),
            sym(Impulse, system),
            sym(Density, system),
            sym(Area, system),
            sym(Roughness, system),
            sym(Altitude, system),
            sym(Temperature, system),
            sym(Pressure, system),
        ];
        assert_eq!(got, want, "{}", system.label());
        assert_eq!(sym(Angle, system), "°");
        assert_eq!(sym(Time, system), "s");
        assert_eq!(sym(Percentage, system), "%");
        assert_eq!(sym(Calibers, system), "cal");
    }
    // Every system/quantity resolves to a member of units().
    for system in UnitSystem::PRESETS {
        for q in ALL_QUANTITIES {
            assert!(q.units().contains(q.unit_for(system)));
        }
    }
}

#[test]
fn preset_labels() {
    assert_eq!(UnitSystem::default(), UnitSystem::MM_G_S);
    let labels: Vec<_> = UnitSystem::PRESETS.iter().map(|s| s.label()).collect();
    assert_eq!(labels, ["mm · g · s", "cm · g · s", "m · kg · s", "in · oz · s", "ft · lb · s"]);
    assert!(labels[0].contains('\u{00B7}'));
    assert!(UnitSystem::PRESETS.iter().all(|s| s.preset().is_some()));
}

#[test]
fn a_custom_set_mixes_families_and_labels_itself() {
    let inch_kg = UnitSystem::MM_G_S.with(Family::Length, "in").with(Family::Mass, "kg");
    assert_eq!(inch_kg.label(), "in · kg · s");
    assert_eq!(inch_kg.preset(), None);
    // Lengths in inches and masses in kilograms in the same view.
    assert_eq!(format(0.0762, Quantity::Length, &inch_kg), ("3.000".to_string(), "in"));
    assert_eq!(format(1.284, Quantity::Mass, &inch_kg), ("1.284".to_string(), "kg"));
    // The other families keep the base set's choice; areas and roughness follow the length unit.
    assert_eq!(Quantity::Velocity.unit_for(inch_kg).symbol, "m/s");
    assert_eq!(Quantity::Area.unit_for(inch_kg).symbol, "in²");
    assert_eq!(Quantity::Roughness.unit_for(inch_kg).symbol, "mil");
    // Picking a preset's own units again gives the preset back, with its short name.
    let back = inch_kg.with(Family::Length, "mm").with(Family::Mass, "g");
    assert_eq!(back, UnitSystem::MM_G_S);
    assert_eq!(back.label(), "mm · g · s");
    // An unknown symbol changes nothing.
    assert_eq!(inch_kg.with(Family::Length, "parsec"), inch_kg);
}

#[test]
fn every_family_unit_round_trips_si() {
    for family in Family::ALL {
        for unit in family.quantity().units() {
            for si in [0.0, 1.0, 12.345, 273.15, 1e5] {
                let back = unit.to_si(unit.from_si(si));
                assert!(close(back, si), "{} {}: {back} vs {si}", family.label(), unit.symbol);
            }
            // Typed in the unit, the value parses back to the SI it was formatted from.
            let text = format!("{}", unit.from_si(2.5));
            let parsed = parse_quantity(&text, family.quantity(), unit, &none).expect("parses");
            assert!(close(parsed, 2.5), "{}", unit.symbol);
        }
    }
}

#[test]
fn inputs_parse_in_the_chosen_unit() {
    let set = UnitSystem::MM_G_S.with(Family::Length, "in").with(Family::Mass, "kg");
    let length = Quantity::Length.unit_for(set);
    // A bare number is already in the field's unit (inches); a suffix converts.
    assert!(close(parse_quantity("3", Quantity::Length, length, &none).unwrap(), 0.0762));
    assert!(close(parse_quantity("76.2mm", Quantity::Length, length, &none).unwrap(), 0.0762));
    let mass = Quantity::Mass.unit_for(set);
    assert!(close(parse_quantity("1.5", Quantity::Mass, mass, &none).unwrap(), 1.5));
    assert!(close(parse_quantity("500g", Quantity::Mass, mass, &none).unwrap(), 0.5));
}

#[test]
fn symbols_round_trip_a_set() {
    let set = UnitSystem::IN_OZ_S.with(Family::Mass, "kg").with(Family::Distance, "km");
    let pairs: Vec<(String, String)> = set.symbols().into_iter().map(|(k, s)| (k.to_string(), s.to_string())).collect();
    assert_eq!(UnitSystem::from_symbols(pairs.iter().map(|(k, s)| (k.as_str(), s.as_str()))), set);
    // Unknown keys and symbols fall back to the default set's choice.
    assert_eq!(UnitSystem::from_symbols([("length", "furlong"), ("nonsense", "x")]), UnitSystem::default());
}

#[test]
fn parse_with_units() {
    use Quantity::*;
    assert_pq("3in", Length, "mm", 0.0762);
    assert_pq("3 in", Length, "mm", 0.0762);
    assert_pq("76.2mm", Length, "mm", 0.0762);
    assert_pq("76.2", Length, "mm", 0.0762);
    assert_pq("1' 2\"", Length, "mm", 0.3556);
    assert_pq("1'2\"", Length, "mm", 0.3556);
    assert_pq("5ft 3in", Length, "mm", 5.25 * 0.3048);
    assert_pq("5ft3in", Length, "in", 63.0 * 0.0254);
    assert_pq("5.5 cm", Length, "in", 0.055);
    assert_pq("250 g", Mass, "kg", 0.25);
    assert_pq("250g", Mass, "g", 0.25);
    assert_pq("2 lbs", Mass, "g", 2.0 * 0.45359237);
    assert_pq("1lb 4oz", Mass, "kg", 1.25 * 0.45359237);
    assert_pq("30°", Angle, "°", 30.0 * std::f64::consts::PI / 180.0);
    assert_pq("30 deg", Angle, "rad", 30.0 * std::f64::consts::PI / 180.0);
    assert_pq("1.5rad", Angle, "°", 1.5);
    assert_pq("100 km/h", Velocity, "m/s", 100.0 / 3.6);
    assert_pq("10 m/s", Velocity, "ft/s", 10.0);
    assert_pq("60mph", Velocity, "m/s", 26.8224);
    assert_pq("2 g", Acceleration, "m/s²", 2.0 * 9.80665);
    assert_pq("10 lbf", Force, "N", 10.0 * 4.4482216152605);
    assert_pq("2.7 g/cm³", Density, "kg/m³", 2700.0);
    assert_pq("2700 kg/m3", Density, "g/cm³", 2700.0);
    assert_pq("1 m²", Area, "mm²", 1.0);
    assert_pq("500 ms", Time, "s", 0.5);
    assert_pq("2min", Time, "s", 120.0);
    assert_pq("5 mil", Roughness, "µm", 127e-6);
    assert_pq("40 µm", Roughness, "mil", 40e-6);
    assert_pq("3 um", Roughness, "µm", 3e-6);
    assert_pq("1000 ft", Altitude, "m", 304.8);
    assert_pq("1 km", Altitude, "ft", 1000.0);
    assert_pq("25%", Percentage, "%", 0.25);
    assert_pq("2.5 cal", Calibers, "cal", 2.5);
}

#[test]
fn parse_case_insensitive_fallback() {
    assert_pq("3 IN", Quantity::Length, "mm", 0.0762);
    assert_pq("3 MM", Quantity::Length, "m", 0.003);
    assert_pq("10 n", Quantity::Force, "N", 10.0);
}

#[test]
fn parse_arithmetic() {
    use Quantity::*;
    assert_pq("(120-50)/2", Length, "mm", 0.035);
    assert_pq("2*38", Length, "mm", 0.076);
    assert_pq("-5", Length, "mm", -0.005);
    assert_pq("2+3*4", Length, "m", 14.0);
    assert_pq("(2+3)*4", Length, "m", 20.0);
    assert_pq("((1+2)*(3+4))", Length, "m", 21.0);
    assert_pq("--3", Length, "m", 3.0);
    assert_pq("-(-3)", Length, "m", 3.0);
    assert_pq("2*-3", Length, "m", -6.0);
    assert_pq("+4", Length, "m", 4.0);
    assert_pq("10-4-3", Length, "m", 3.0);
    assert_pq("100/5/2", Length, "m", 10.0);
    assert_pq(".5+1e3", Length, "m", 1000.5);
    assert_pq("1E-2", Length, "m", 0.01);
    assert!(pq("2e", Length, "m").is_err());
}

#[test]
fn parse_unicode_operators() {
    assert_pq("6×7", Quantity::Length, "m", 42.0);
    assert_pq("84÷2", Quantity::Length, "m", 42.0);
    assert_pq("50−8", Quantity::Length, "m", 42.0);
}

#[test]
fn parse_group_suffix() {
    assert_pq("(2+3)in", Quantity::Length, "mm", 0.127);
    assert_pq("(120-50)/2 mm", Quantity::Length, "mm", 0.035);
    assert_pq("(120-50)/(2 mm)", Quantity::Length, "mm", 0.035);
    assert_pq("2*(1+1)ft", Quantity::Length, "in", 4.0 * 0.3048);
    // Offset units applied to a group: (50+50)°F in °C display.
    assert_pq("(50+50)°F", Quantity::Temperature, "°C", 310.9277777777778);
}

#[test]
fn parse_refs() {
    let resolve = |id: &str| match id {
        "body.od" => Some(0.0762),
        "x y" => Some(0.01),
        _ => None,
    };
    let mm = u(Quantity::Length, "mm");
    let got = parse_quantity("0.5*{body.od}+2", Quantity::Length, mm, &resolve).expect("parses");
    assert!(close(got, 0.5 * 0.0762 + 0.002), "{got}");
    let got = parse_quantity("{ x y }*2", Quantity::Length, mm, &resolve).expect("parses");
    assert!(close(got, 0.02));
    let err = parse_quantity("{body_tube#3.od}", Quantity::Length, mm, &resolve).expect_err("unknown ref");
    assert_eq!(err, "Unknown reference 'body_tube#3.od'");
    // A ref in inches display: the resolver's SI value is converted into the field's unit first.
    let inch = u(Quantity::Length, "in");
    let got = parse_quantity("{body.od}-1in", Quantity::Length, inch, &resolve).expect("parses");
    assert!(close(got, 0.0762 - 0.0254));
}

#[test]
fn parse_errors() {
    use Quantity::*;
    let e = err_of("2*", Length, "mm");
    assert_eq!(e.message, "Unexpected end of expression");
    assert_eq!(e.position, 2);
    let e = err_of("1 + * 3", Length, "mm");
    assert_eq!(e.message, "Unexpected '*' at position 4");
    assert_eq!(e.position, 4);
    let e = err_of("(1+2", Length, "mm");
    assert_eq!(e.message, "Missing ')'");
    let e = err_of("1+2)", Length, "mm");
    assert_eq!(e.message, "Unexpected ')' at position 3");
    let e = err_of("3 foo", Length, "mm");
    assert_eq!(e.message, "Unknown unit 'foo' for Length");
    assert_eq!(e.position, 2);
    let e = err_of("3 meters", Length, "mm");
    assert_eq!(e.message, "Unknown unit 'meters' for Length");
    let e = err_of("3 kg", Length, "mm");
    assert_eq!(e.message, "Unknown unit 'kg' for Length");
    let e = err_of("5\"", Mass, "g");
    assert_eq!(e.message, "Unknown unit '\"' for Mass");
    let e = err_of("{", Length, "mm");
    assert_eq!(e.message, "Unclosed '{'");
    assert_eq!(e.position, 0);
    let e = err_of("1+{abc", Length, "mm");
    assert_eq!(e.message, "Unclosed '{'");
    assert_eq!(e.position, 2);
    let e = err_of("{  }", Length, "mm");
    assert_eq!(e.message, "Empty reference at position 0");
    assert_eq!(err_of("", Length, "mm").message, "Empty expression");
    assert_eq!(err_of("   ", Length, "mm").message, "Empty expression");
    assert_eq!(err_of("3 4", Length, "mm").message, "Unexpected '4' at position 2");
    assert_eq!(err_of("1ft 2", Length, "mm").message, "Missing unit for '2' at position 4");
    assert_eq!(err_of(".", Length, "mm").message, "Unexpected '.' at position 0");
    assert_eq!(err_of("2^3", Length, "mm").message, "Unexpected '^' at position 1");
    assert!(err_of("1e999", Length, "mm").message.starts_with("Number '1e999' out of range"));
    // Positions are byte offsets: '×' is two bytes.
    assert_eq!(err_of("×", Length, "mm").position, 0);
    assert_eq!(err_of("2××", Length, "mm").position, 3);
}

#[test]
fn eval_errors() {
    let mm = u(Quantity::Length, "mm");
    assert_eq!(pq("1/0", Quantity::Length, "mm"), Err("Division by zero".to_string()));
    assert_eq!(pq("1/(2-2)", Quantity::Length, "mm"), Err("Division by zero".to_string()));
    assert_eq!(pq("1e300*1e300", Quantity::Length, "mm"), Err("Result is not a finite number".to_string()));
    let expr = parse_expr("{a}+1", Quantity::Length, mm).expect("parses");
    assert_eq!(eval(&expr, &|_| None), Err(EvalError::UnknownRef("a".to_string())));
    assert_eq!(eval(&expr, &|id| (id == "a").then_some(2.0)), Ok(3.0));
    assert_eq!(EvalError::DivideByZero.to_string(), "Division by zero");
    assert_eq!(pq("(", Quantity::Length, "mm"), Err("Unexpected end of expression".to_string()));
}

#[test]
fn refs_dedupe_and_order() {
    let mm = u(Quantity::Length, "mm");
    let expr = parse_expr("{b}*{a} + {b} - -{c} / ({a}+1)", Quantity::Length, mm).expect("parses");
    assert_eq!(refs(&expr), ["b", "a", "c"]);
    assert!(refs(&parse_expr("1+2", Quantity::Length, mm).expect("parses")).is_empty());
}

#[test]
fn ast_shape() {
    let mm = u(Quantity::Length, "mm");
    match parse_expr("3in", Quantity::Length, mm).expect("parses") {
        Expr::Num(v) => assert!(close(v, 76.2), "{v}"),
        other => panic!("expected Num, got {other:?}"),
    }
    assert_eq!(
        parse_expr("2+3*4", Quantity::Length, mm).expect("parses"),
        Expr::BinOp(Box::new(Expr::Num(2.0)), Op::Add, Box::new(Expr::BinOp(Box::new(Expr::Num(3.0)), Op::Mul, Box::new(Expr::Num(4.0)))))
    );
    assert_eq!(parse_expr("-{x}", Quantity::Length, mm).expect("parses"), Expr::Neg(Box::new(Expr::Ref("x".to_string()))));
    // Same-unit suffix is a no-op.
    assert_eq!(parse_expr("5mm", Quantity::Length, mm).expect("parses"), Expr::Num(5.0));
}

#[test]
fn a_typed_formula_is_stored_in_si_and_reads_back_in_the_field_unit() {
    use bowshock_model::{Expr as Model, FieldRef, Op as ModelOp};
    let mm = u(Quantity::Length, "mm");
    let od = FieldRef::new(3, bowshock_model::Dim::Diameter);
    let model = parse_formula("0.5 * {body_tube#3.od} + 2", Quantity::Length, mm).expect("parses");
    // The factor stays a factor; the 2 mm added to a length is metres.
    let expected =
        Model::Bin(Box::new(Model::Bin(Box::new(Model::Num(0.5)), ModelOp::Mul, Box::new(Model::Ref(od)))), ModelOp::Add, Box::new(Model::Num(0.002)));
    assert_eq!(model, expected);
    let name = |_| Some("Body tube".to_string());
    let text = formula_text(&model, Quantity::Length, mm, &name).expect("fits a length");
    assert_eq!(text, "0.5 * {body_tube#3.od} + 2");
    // The same formula in inches: the 2 mm shows as 0.0787… in, and typing it back gives the same metres.
    let inch = u(Quantity::Length, "in");
    let in_text = formula_text(&model, Quantity::Length, inch, &name).expect("fits a length");
    let back = parse_formula(&in_text, Quantity::Length, inch).expect("parses");
    match back {
        Model::Bin(_, ModelOp::Add, r) => assert!(matches!(*r, Model::Num(v) if (v - 0.002).abs() < 1e-12), "{in_text}"),
        other => panic!("{other:?}"),
    }
    // A unit on a number beside a reference counts: `{od} + 1in` is 25.4 mm more.
    let model = parse_formula("{body_tube#3.od} + 1in", Quantity::Length, mm).expect("parses");
    assert!(matches!(&model, Model::Bin(_, ModelOp::Add, r) if matches!(**r, Model::Num(v) if (v - 0.0254).abs() < 1e-12)), "{model:?}");
}

#[test]
fn formulas_reject_what_does_not_add_up() {
    let mm = u(Quantity::Length, "mm");
    assert!(parse_formula("{x}", Quantity::Length, mm).is_err(), "not a reference token");
    assert!(parse_formula("{body_tube#3.cant} + 2", Quantity::Length, mm).is_err(), "an angle is not a length");
    assert!(parse_formula("{body_tube#3.od} * {body_tube#3.length}", Quantity::Length, mm).is_err());
    assert!(parse_formula("{body_tube#3.od} / {body_tube#3.length}", Quantity::Length, mm).is_err(), "a ratio is not a length");
    let scalar = Quantity::Scalar.unit_for(UnitSystem::MM_G_S);
    assert!(parse_formula("{body_tube#3.od} / {body_tube#3.length}", Quantity::Scalar, scalar).is_ok());
    assert!(formula_text(&bowshock_model::Expr::Num(1.0), Quantity::Mass, mm, &|_| None).is_none());
}

#[test]
fn lengths_drop_one_decimal_and_other_quantities_keep_theirs() {
    assert_eq!(with_unit(1.142, Quantity::Length, UnitSystem::MM_G_S), "1142.0 mm");
    assert_eq!(bare(0.7124, Quantity::Length, UnitSystem::MM_G_S), "712.4");
    assert_eq!(with_unit(1.142, Quantity::Length, UnitSystem::M_KG_S), "1.142 m");
    assert_eq!(with_unit(1.284, Quantity::Mass, UnitSystem::M_KG_S), "1.284 kg");
    assert_eq!(with_unit(1.284, Quantity::Mass, UnitSystem::MM_G_S), "1284.0 g");
    assert_eq!(with_unit(0.0762, Quantity::Length, UnitSystem::IN_OZ_S), "3.00 in");
    assert_eq!(with_unit(f64::NAN, Quantity::Length, UnitSystem::MM_G_S), "— mm");
    // A mixed set: lengths in inches and masses in kilograms side by side.
    let mixed = UnitSystem::MM_G_S.with(Family::Length, "in").with(Family::Mass, "kg");
    assert_eq!(with_unit(0.0762, Quantity::Length, mixed), "3.00 in");
    assert_eq!(with_unit(1.284, Quantity::Mass, mixed), "1.284 kg");
    assert_eq!(len(0.0762, UnitSystem::MM_G_S), "76.2");
    assert_eq!(len(0.0762, mixed), "3.00");
    assert_eq!(len_unit(mixed), "in");
}

#[test]
fn differences_have_a_sign_and_a_true_minus() {
    assert_eq!(signed(274.0, 0), "+274");
    assert_eq!(signed(-34.0, 0), "−34");
    assert_eq!(signed(0.2, 0), "0");
    assert_eq!(signed(-0.04, 1), "0");
    assert_eq!(signed(1.25, 1), "+1.3");
}

#[test]
fn quantities_follow_the_unit_set_per_family() {
    assert_eq!(with_unit_scaled(616.0, Quantity::Altitude, UnitSystem::MM_G_S, 0), "616 m");
    assert_eq!(with_unit_scaled(304.8, Quantity::Altitude, UnitSystem::FT_LB_S, 0), "1000 ft");
    // Kilometres and miles keep their fraction: the decimals asked for are those of the family's first unit (metres).
    let set = UnitSystem::MM_G_S.with(Family::Distance, "km").with(Family::Velocity, "mph");
    assert_eq!(with_unit_scaled(616.0, Quantity::Altitude, set, 0), "0.616 km");
    assert_eq!(with_unit_scaled(1609.344, Quantity::Altitude, UnitSystem::MM_G_S.with(Family::Distance, "mi"), 0), "1.000 mi");
    assert_eq!(with_unit_scaled(10.0, Quantity::Velocity, set, 1), "22.4 mph");
}

#[test]
fn an_override_wins_over_the_system_until_cleared() {
    let inch = &Quantity::Length.units()[3];
    assert_eq!(Quantity::Length.unit_for(UnitSystem::MM_G_S).symbol, "mm");
    set_unit_override(Quantity::Length, inch);
    assert_eq!(Quantity::Length.unit_for(UnitSystem::MM_G_S).symbol, "in");
    assert_eq!(format(0.0254, Quantity::Length, &UnitSystem::MM_G_S), ("1.000".to_string(), "in"));
    assert_eq!(Quantity::Mass.unit_for(UnitSystem::MM_G_S).symbol, "g");
    clear_unit_overrides();
    assert_eq!(Quantity::Length.unit_for(UnitSystem::MM_G_S).symbol, "mm");
}
