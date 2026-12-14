use super::*;
use bowshock_app_core::aero::{compute, jobs, Analysis, Conditions, Method, Request};
use bowshock_model::Rocket;
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::Phase;

fn out(analysis: Analysis) -> (Output, ConfigId) {
    let mut rocket = Rocket::from_bytes(include_bytes!("../../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
    let active = rocket.active_config_id();
    let extras: Vec<_> = rocket.configurations().iter().map(|c| c.id).filter(|&id| id != active).collect();
    for id in extras {
        rocket.remove_configuration(id).unwrap();
    }
    let (jobs, _) = jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap();
    (
        compute(&Request {
            analysis,
            method: Method::Extended,
            conditions: Conditions { runs: 10, ..Conditions::default() },
            jobs,
            bands: rocket.stability_bands(),
            #[cfg(feature = "cfd")]
            cfd: None,
            #[cfg(feature = "cfd")]
            drag_tables: Vec::new(),
        }),
        rocket.active_config_id(),
    )
}

#[test]
fn aerodynamics_readout_has_the_kit_sections() {
    let (o, id) = out(Analysis::Aerodynamics);
    let r = readout(&o, Some(1.1), id, UnitSystem::MM_G_S, false, Some(1.25), &HashSet::new());
    assert_eq!(r.cursor, "M 1.10");
    let titles: Vec<&str> = r.sections.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, ["Stability", "Dynamics", "Worst case"]);
    let margin: f64 = r.sections[0].rows[0].value.parse().unwrap();
    let at = mach_at(
        match &active_run(&o, id).unwrap().data {
            Data::Mach(p) => p,
            _ => unreachable!(),
        },
        1.1,
    )
    .unwrap();
    assert_eq!(margin, (at.margin_cal * 100.0).round() / 100.0);
    let dyn_labels: Vec<&str> = r.sections[1].rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(dyn_labels, ["CNα", "Cmq"]);
    let cmq: f64 = r.sections[1].rows[1].value.parse().unwrap();
    assert!(cmq < 0.0, "pitch damping opposes pitch rate: {cmq}");
    // The worst case is judged within the flight envelope only: the range, then the extremes, all in one tag style.
    let worst = &r.sections[2];
    let flight_mach = active_run(&o, id).unwrap().max_mach.expect("the example flies");
    assert_eq!(worst.rows[0].label, "In flight");
    assert_eq!(worst.rows[0].value, format!("M 0.1 – {flight_mach:.2}"));
    let labels: Vec<&str> = worst.rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["In flight", "Min margin", "Max margin", "Peak CNα"]);
    assert!(worst.rows[1..].iter().all(|row| matches!(&row.tag, Some(Tag::Plain(t)) if t.starts_with("M "))));
    let (lo, hi): (f64, f64) = (worst.rows[1].value.parse().unwrap(), worst.rows[2].value.parse().unwrap());
    assert!(lo <= hi, "{lo} vs {hi}");
}

#[test]
fn the_altitude_panel_has_a_row_per_altitude_in_each_quantity() {
    let (o, id) = out(Analysis::Altitude);
    let r = readout(&o, Some(0.5), id, UnitSystem::M_KG_S, false, None, &HashSet::new());
    assert_eq!(r.cursor, "M 0.50");
    let titles: Vec<&str> = r.sections.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, ["Cd power-off", "Cd power-on", "CNα", "CP"]);
    for section in &r.sections {
        let labels: Vec<&str> = section.rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["0 m", "3000 m", "6000 m", "9000 m", "12000 m"], "{}", section.title);
        assert!(section.rows.iter().all(|r| r.swatch.is_some()));
    }
    assert!(r.sections[0].summary.contains('→'));
    // At the end of the sweep the power-on value is still there (the last segment, not a gap).
    let end = readout(&o, Some(3.0), id, UnitSystem::M_KG_S, false, None, &HashSet::new());
    assert_eq!(end.sections[1].rows.len(), 5);
}

#[test]
fn the_cursor_starts_at_the_flights_maximum_mach() {
    let (o, id) = out(Analysis::Aerodynamics);
    let run = active_run(&o, id).unwrap();
    let flight_mach = run.max_mach.expect("the example flies");
    assert!(flight_mach > 0.2 && flight_mach < 1.0, "{flight_mach}");
    let x = default_cursor(&o, id);
    assert_eq!(x, flight_mach);
    assert_eq!(readout(&o, None, id, UnitSystem::MM_G_S, false, Some(1.25), &HashSet::new()).cursor, format!("M {x:.2}"));
}

#[test]
fn protuberances_fold_into_pressure_unless_they_are_a_twentieth_of_the_drag() {
    let p = |prot: f64| bowshock_sim::MachPoint {
        mach: 1.0,
        margin_cal: 1.0,
        cp: 0.5,
        cn_alpha: 10.0,
        cmq: -50.0,
        drag: bowshock_sim::DragBreakdown { friction: 0.2, pressure: 0.2, base: 0.1, fins: 0.1, protuberances: prot, total: 0.6 + prot },
    };
    assert!(!other_visible(&[p(0.02)]) && other_visible(&[p(0.06)]));
    let d = p(0.02).drag;
    assert_eq!(drag_parts(&d, false), [0.2, 0.22, 0.1, 0.1]);
    assert_eq!(drag_parts(&d, true), [0.2, 0.2, 0.1, 0.1]);
}

#[test]
fn every_readout_row_explains_itself() {
    for analysis in [Analysis::Aerodynamics, Analysis::Drag, Analysis::Stability, Analysis::Flutter, Analysis::Dispersion] {
        let (o, id) = out(analysis);
        for section in readout(&o, None, id, UnitSystem::MM_G_S, false, Some(1.25), &HashSet::new()).sections {
            for row in section.rows {
                // Plain measurements and per-configuration rows need no help sentence; every other row does.
                let plain = ["Apogee", "at altitude", "Mean distance", "Bearing", "σ east / north", "Mean", "σ", "Min", "Max"];
                let is_config = o.runs.iter().any(|r| r.name == row.label);
                assert!(row.help.is_some() || plain.contains(&row.label.as_str()) || is_config, "{analysis:?}: `{}` has no explanation", row.label);
            }
        }
    }
}

#[test]
fn drag_rows_carry_their_share_and_the_four_sources_have_the_kit_sentences() {
    let (o, id) = out(Analysis::Drag);
    let r = readout(&o, Some(1.1), id, UnitSystem::MM_G_S, false, Some(1.25), &HashSet::new());
    assert_eq!(r.sections.len(), 1, "the Drag breakdown shows drag only");
    let drag = &r.sections[0];
    let sources: Vec<_> = drag.rows.iter().filter(|row| row.share.is_some()).collect();
    assert!(sources.len() >= 4);
    let shares: f64 = sources.iter().map(|row| row.share.as_ref().unwrap().trim_end_matches('%').parse::<f64>().unwrap()).sum();
    assert!((shares - 100.0).abs() <= 2.0, "shares of the four sources sum to the total: {shares}");
    for (name, _) in DRAG_PARTS {
        assert!(help(name).unwrap().len() > 30, "{name}");
    }
    assert!(help("Pressure").unwrap().contains("Mach 1") && help("Base").unwrap().contains("exhaust"));
}

#[test]
fn comparing_a_result_with_itself_has_zero_differences() {
    let (o, id) = out(Analysis::Aerodynamics);
    let overlay = Overlay::from_output(&o, id, "Same").unwrap();
    let s = compare_section(&o, &overlay, Some(1.1), id, UnitSystem::MM_G_S).unwrap();
    assert_eq!(s.title, "Compare · Same");
    let labels: Vec<&str> = s.rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["Margin", "CP", "Cd"]);
    assert!(s.rows.iter().all(|r| matches!(&r.tag, Some(Tag::Plain(t)) if t.starts_with("Δ +0") || t.starts_with("Δ −0"))));
    // Outside the comparison's data there is nothing to compare.
    assert!(compare_section(&o, &overlay, Some(9.0), id, UnitSystem::MM_G_S).is_none());
}

#[test]
fn other_analyses_have_readouts() {
    let (stab, id) = out(Analysis::Stability);
    let sr = readout(&stab, Some(5f64.to_radians()), id, UnitSystem::MM_G_S, false, Some(1.25), &HashSet::new());
    let titles: Vec<&str> = sr.sections.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, ["Stability", "Dynamics", "Worst case"]);
    let dyn_labels: Vec<&str> = sr.sections[1].rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(dyn_labels, ["Normal force CN", "Pitching moment Cm"]);
    let cm: f64 = sr.sections[1].rows[1].value.parse().unwrap();
    assert!(cm < 0.0, "stable rocket has negative Cm at positive alpha: {cm}");
    for a in [Analysis::Flutter, Analysis::Dispersion] {
        let (o, id) = out(a);
        let r = readout(&o, None, id, UnitSystem::MM_G_S, false, Some(1.25), &HashSet::new());
        assert!(!r.sections.is_empty() && r.sections.iter().all(|s| !s.rows.is_empty()), "{a:?}");
    }
}

#[test]
fn the_flutter_verdict_follows_the_check_threshold_and_off_hides_it() {
    let (o, id) = out(Analysis::Flutter);
    let chip = |min: Option<f64>| {
        let r = readout(&o, None, id, UnitSystem::MM_G_S, false, min, &HashSet::new());
        let hint = r.sections.iter().find(|s| s.id == "moves").map(|s| s.rows.iter().any(|row| row.label.starts_with("Thickness for"))).unwrap_or(false);
        (r.sections[0].rows[0].tag.clone(), hint)
    };
    let (Some(Tag::Chip(_, label)), true) = chip(Some(1.5)) else { panic!("a verdict chip with its threshold") };
    assert_eq!(label, "min 1.50");
    let (Some(Tag::Chip(_, label)), _) = chip(Some(3.0)) else { panic!("chip") };
    assert_eq!(label, "min 3.00");
    let (tag, hint) = chip(None);
    assert!(tag.is_none() && !hint, "off: no verdict chip and no thickness hint");
}

#[test]
fn the_flutter_panel_leads_with_the_margin_and_has_no_method_section_or_repeated_name() {
    let (o, id) = out(Analysis::Flutter);
    let r = readout(&o, None, id, UnitSystem::MM_G_S, false, Some(1.25), &HashSet::new());
    let ids: Vec<&str> = r.sections.iter().map(|s| s.id).collect();
    assert_eq!(ids[..4], ["margin", "cursor", "inputs", "moves"]);
    assert!(!r.sections.iter().any(|s| s.title == "Method"), "the method is said once, behind the `i`");
    // The lowest margin is printed once, and the speeds are the cursor's (the cursor starts at the lowest margin).
    let rows: Vec<&str> = r.sections[0].rows.iter().map(|row| row.label.as_str()).collect();
    assert_eq!(rows, ["Lowest margin", "at time", "at altitude", "Mach"]);
    let cursor: Vec<&str> = r.sections[1].rows.iter().map(|row| row.label.as_str()).collect();
    assert_eq!(cursor, ["Rocket speed V", "Flutter speed V_f", "Margin here"]);
    // One fin set: its name is "Fin set" and is not printed as a row whose label is its value.
    assert!(r.sections[2].rows.iter().all(|row| row.label != "Fin set" && row.label != "Governing fin set"));
}

#[test]
fn the_monte_carlo_panel_is_a_summary_that_names_the_nominal_landing() {
    let (o, id) = out(Analysis::Dispersion);
    let r = readout(&o, None, id, UnitSystem::MM_G_S, false, Some(1.25), &HashSet::new());
    assert_eq!((r.heading, r.cursor.as_str()), ("Summary", ""), "there is no cursor in a Monte Carlo");
    let landing = &r.sections[0];
    assert_eq!(landing.title, "Landing");
    assert!(landing.rows.iter().any(|row| row.label == "Nominal flight" && matches!(row.tag, Some(Tag::Plain(_)))));
    assert!(landing.rows.iter().any(|row| row.label == "Mean distance"));
}

#[test]
fn the_cp_and_cg_rows_carry_their_colour_only_while_their_curves_are_drawn() {
    let (o, id) = out(Analysis::Aerodynamics);
    let swatched = |overlays| {
        let r = readout(&o, Some(1.1), id, UnitSystem::MM_G_S, overlays, Some(1.25), &HashSet::new());
        r.sections[0].rows.iter().filter(|row| row.swatch.is_some()).count()
    };
    assert_eq!((swatched(false), swatched(true)), (0, 2));
}
