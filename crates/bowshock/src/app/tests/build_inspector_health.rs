//! The inspector's health chips against a real app.

mod tests {
    use crate::app::App;
    use bowshock_app_core::health::*;
    use bowshock_build::build::inspector::health::*;
    use bowshock_model::{InternalKind, PartId, Rocket};
    use bowshock_model::{MassRole, MaterialId};
    use bowshock_ui::widgets::chip::Severity;

    fn app() -> App {
        App::with_example()
    }

    fn id_of(rocket: &Rocket, f: impl Fn(&bowshock_model::InternalPart) -> bool) -> PartId {
        rocket.internals().iter().find(|p| f(p)).map(|p| p.id).unwrap()
    }

    #[test]
    fn a_flight_outside_the_tested_data_is_a_note_in_health_and_not_an_issue() {
        use bowshock_app_core::envelope::Kind;
        let app = app();
        let ctx = app.ctx();
        let example = fly(ctx.doc.rocket(), ctx.physics.motors()).expect("the example flies");
        assert!(example.envelope.is_empty(), "{:?}", example.envelope);

        let rocket = Rocket::from_bytes(include_bytes!("../../../scripts/fixtures/supersonic-m1650.bowshock")).unwrap();
        let flight = fly(&rocket, ctx.physics.motors()).expect("the fixture flies");
        let kinds: Vec<Kind> = flight.envelope.iter().map(|n| n.kind).collect();
        assert_eq!(kinds, [Kind::HighMach, Kind::PowerOnBase], "{:?}", flight.envelope);
        // The status strip counts issues only: nothing about the Mach number or the thrust coefficient is among them.
        let issues = issues(&rocket, ctx.physics.motors(), &flight, &ctx.effective_checks());
        assert!(issues.iter().all(|w| !w.message.contains("validated") && !w.message.contains("Mach 2")), "{issues:?}");
    }

    #[test]
    fn the_example_flies_and_its_fins_and_chute_are_judged() {
        let app = app();
        let ctx = app.ctx();
        // The example's fins are G10; in 3.18 mm birch plywood they would flutter, which is what this checks.
        let mut plywood = ctx.doc.rocket().clone();
        let fin_set = plywood.radials().iter().find(|r| r.kind.is_fin()).unwrap().id;
        plywood.set_material(fin_set, bowshock_model::MaterialId::BIRCH_PLYWOOD);
        let rocket = &plywood;
        let flight = fly(rocket, ctx.physics.motors()).expect("the example flies");
        let analysis = flight.flutter.as_ref().expect("the example has fins");
        let top = analysis.trace.points.iter().map(|p| p.speed).fold(0.0, f64::max);
        assert!(top > 50.0 && top < 400.0, "{top}");
        let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).unwrap().id;
        let check = flutter(rocket, fins, &flight, ctx).expect("flutter check");
        // 120 mm root, 3.18 mm birch plywood (G 0.85 GPa): V_f is about 169 m/s at Mach 0.53, 181 m/s is the rocket's speed there.
        assert_eq!(check.severity, Severity::Err, "{}", check.text);
        assert!(check.text.starts_with("Flutters at") && check.text.contains("thick for 1.25×"), "{}", check.text);
        // The Analyze screen's number is the same: one fin group, one margin.
        let (jobs, _) = bowshock_app_core::aero::jobs(rocket, ctx.physics.motors(), bowshock_sim::from_model::Phase::Full).unwrap();
        let out = bowshock_app_core::aero::compute(&bowshock_app_core::aero::Request {
            analysis: bowshock_app_core::aero::Analysis::Flutter,
            method: bowshock_app_core::aero::Method::Extended,
            conditions: Default::default(),
            jobs,
            bands: Default::default(),
            #[cfg(feature = "cfd")]
            cfd: None,
            #[cfg(feature = "cfd")]
            drag_tables: Vec::new(),
        });
        let bowshock_app_core::aero::Data::Flutter(Some(on_screen)) = &out.runs[0].data else { panic!("the example has fins") };
        assert_eq!(on_screen.min_margin(), flight.flutter.as_ref().unwrap().min_margin());
        // The fix the message names works: fins 5 mm thick.
        let mut thicker = rocket.clone();
        thicker.set_dim(fins, bowshock_model::Dim::Thickness, 0.005);
        let fixed = flutter(&thicker, fins, &fly(&thicker, ctx.physics.motors()).unwrap(), ctx).unwrap();
        assert_eq!(fixed.severity, Severity::Ok, "{}", fixed.text);
        assert!(descent(rocket, id_of(rocket, |p| matches!(p.kind, InternalKind::Parachute { .. })), &flight, ctx).is_some());
        // Nothing to say about a body tube.
        assert!(flutter(rocket, rocket.parts()[0].id, &flight, ctx).is_none());
    }

    #[test]
    fn one_long_override_fin_decides_the_groups_flutter_margin() {
        use bowshock_model::{Dim, RadialField};
        let app = app();
        let ctx = app.ctx();
        let mut rocket = ctx.doc.rocket().clone();
        let fins = rocket.radials().iter().find(|r| r.kind.is_fin() && r.count > 1).unwrap().id;
        let motors = ctx.physics.motors();
        let base = flutter(&rocket, fins, &fly(&rocket, motors).unwrap(), ctx).unwrap();
        assert!(rocket.unlink_field(fins, 1, RadialField::Span));
        let longer = rocket.instance_dim(fins, 1, Dim::Span).unwrap() * 3.0;
        rocket.set_instance_dim(fins, 1, Dim::Span, longer).unwrap();
        let flight = fly(&rocket, motors).unwrap();
        assert_eq!(flight.flutter.as_ref().unwrap().stocks.len(), 2, "the loose fin flies as its own set");
        let margin = |c: &Check| c.text.split('×').next().unwrap().parse::<f64>().unwrap_or(0.0);
        let worst = flutter(&rocket, fins, &flight, ctx).unwrap();
        assert!(margin(&worst) < margin(&base) || worst.severity != Severity::Ok, "{} vs {}", worst.text, base.text);
    }

    #[test]
    fn thin_soft_fins_flutter() {
        let app = app();
        let ctx = app.ctx();
        let mut rocket = ctx.doc.rocket().clone();
        let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).unwrap().id;
        rocket.set_material(fins, MaterialId::BALSA);
        rocket.set_dim(fins, bowshock_model::Dim::Thickness, 0.0004);
        rocket.set_dim(fins, bowshock_model::Dim::Span, 0.2);
        let flight = fly(&rocket, ctx.physics.motors()).unwrap();
        let check = flutter(&rocket, fins, &flight, ctx).unwrap();
        assert_eq!(check.severity, Severity::Err, "{}", check.text);
        // The message names the cause and the fix.
        assert!(check.text.starts_with("Flutters at") && check.text.contains("thick for"), "{}", check.text);
        // Stock 100 times stiffer (G 20 GPa against balsa's 0.2) is 10 times the margin.
        let before = flight.flutter.as_ref().unwrap().min_margin();
        assert!(rocket.set_fin_shear_modulus(fins, Some(20.0e9)));
        let after = fly(&rocket, ctx.physics.motors()).unwrap().flutter.unwrap().min_margin();
        assert!((after / before - 10.0).abs() < 0.2, "{before} -> {after}");
    }

    #[test]
    fn tip_to_tip_in_inspector_updates_flutter_margin_by_clt() {
        use bowshock_model::{TipToTipCloth, TipToTipLayup, TipToTipWeave};
        let mut app = app();
        let fins = app.ctx().doc.rocket().radials().iter().find(|r| r.kind.is_fin()).unwrap().id;
        app.ctx_mut().selection = bowshock_app_core::Selection::Part(fins);
        let margin = |a: &crate::app::App| a.ctx().physics.flight().unwrap().flutter.as_ref().unwrap().for_group(fins).unwrap().min_margin();
        let bare = margin(&app);
        let glass = TipToTipLayup::new(TipToTipCloth::Fiberglass, 1, TipToTipWeave::ZeroNinety);
        let _ = app.update(crate::app::Message::Inspector(bowshock_build::build::inspector::Message::TipToTip(Some(glass))));
        let m_glass = margin(&app);
        let carbon45 = TipToTipLayup::new(TipToTipCloth::Carbon, 2, TipToTipWeave::PlusMinus45);
        let _ = app.update(crate::app::Message::Inspector(bowshock_build::build::inspector::Message::TipToTip(Some(carbon45))));
        let m_carbon = margin(&app);
        assert!(m_glass > bare && m_carbon > m_glass, "bare {bare} -> glass {m_glass} -> carbon ±45° 2-ply {m_carbon}");
        let _ = app.update(crate::app::Message::Inspector(bowshock_build::build::inspector::Message::TipToTip(None)));
        assert!((margin(&app) - bare).abs() < 1e-6);
    }

    #[test]
    fn packing_checks_the_bore_and_the_tube_length() {
        let app = app();
        let ctx = app.ctx();
        let mut rocket = ctx.doc.rocket().clone();
        let chute = id_of(&rocket, |p| matches!(p.kind, InternalKind::Parachute { .. }));
        assert_eq!(packing(&rocket, chute, ctx).unwrap().severity, Severity::Ok);
        // A packed bundle wider than the bore.
        assert!(bowshock_build::build::inspector::edit::set_auto_diameter(&mut rocket, chute, Some(0.2)));
        let wide = packing(&rocket, chute, ctx).unwrap();
        assert_eq!(wide.severity, Severity::Warn);
        assert!(wide.text.starts_with("Too wide ·"), "{}", wide.text);
        assert!(packing(&rocket, rocket.parts()[0].id, ctx).is_none());
        let ballast = id_of(&rocket, |p| matches!(p.kind, InternalKind::MassComponent { role: MassRole::Ballast, .. }));
        assert!(packing(&rocket, ballast, ctx).is_none());
    }

    #[test]
    fn the_motor_mount_reports_only_what_does_not_fit() {
        let app = app();
        let ctx = app.ctx();
        let rocket = ctx.doc.rocket();
        let mount = id_of(rocket, |p| p.kind.is_motor_mount());
        // A motor that fits is not reported.
        assert!(motor(rocket, mount, ctx.physics.warnings()).is_empty());
        // A ring is not a mount.
        let ring = id_of(rocket, |p| matches!(p.kind, InternalKind::Bulkhead(_)));
        assert!(motor(rocket, ring, ctx.physics.warnings()).is_empty());
    }
}

mod delay_tests {
    use crate::app::App;
    use bowshock_app_core::checks::{Checks, Id};
    use bowshock_app_core::health::*;
    use bowshock_build::build::inspector::health::*;
    use bowshock_sim::from_model::Warning;
    use bowshock_ui::widgets::chip::Severity;

    #[test]
    fn the_chip_grades_how_far_the_delay_is_off() {
        let chip = |set: f64| delay_tip(8.6, set, Some(&[6.0, 10.0, 14.0]), &Checks::default()).chip;
        assert_eq!(chip(9.0), (Severity::Ok, "on time".into()));
        assert_eq!(chip(10.0), (Severity::Warn, "1.4 s late".into()));
        assert_eq!(chip(6.0), (Severity::Warn, "2.6 s early".into()));
        assert_eq!(chip(14.0), (Severity::Err, "5.4 s late".into()));
        assert_eq!(chip(3.0), (Severity::Err, "5.6 s early".into()));
    }

    #[test]
    fn the_delay_tolerance_and_the_switch_decide_the_chip() {
        let mut checks = Checks::default();
        let chip = |checks: &Checks| delay_tip(8.6, 10.0, Some(&[6.0, 10.0, 14.0]), checks).chip.0;
        assert_eq!(chip(&checks), Severity::Warn);
        checks.set_value(Id::EjectionDelay, 2.0);
        assert_eq!(chip(&checks), Severity::Ok, "1.4 s late is within a 2 s tolerance");
        checks.set_value(Id::EjectionDelay, 0.2);
        assert_eq!(chip(&checks), Severity::Err, "beyond six times a 0.2 s tolerance is an error");
        checks.set_on(Id::EjectionDelay, false);
        assert_eq!(chip(&checks), Severity::Ok);
    }

    #[test]
    fn the_flight_issues_follow_the_checks() {
        let app = App::with_example();
        let ctx = app.ctx();
        // The example fires its charge near the optimum; a 14 s delay is far off it.
        let mut late = ctx.doc.rocket().clone();
        let (id, mount) = (late.active_config_id(), late.motor_mounts()[0].id);
        late.set_motor_delay(id, mount, 14.0).unwrap();
        // Plywood fins, which flutter on the H128W (the example's are G10).
        let fin_set = late.radials().iter().find(|r| r.kind.is_fin()).unwrap().id;
        late.set_material(fin_set, bowshock_model::MaterialId::BIRCH_PLYWOOD);
        let rocket = &late;
        let flight = fly(rocket, ctx.physics.motors()).expect("the example flies");
        let (mut checks, text) = (Checks::default(), |i: &[Warning]| i.iter().map(|w| w.message.clone()).collect::<Vec<_>>().join(" | "));
        let all = issues(rocket, ctx.physics.motors(), &flight, &checks);
        assert!(text(&all).contains("flutters") && text(&all).contains("ejection delay"), "{}", text(&all));
        checks.set_on(Id::Flutter, false);
        assert!(!text(&issues(rocket, ctx.physics.motors(), &flight, &checks)).contains("flutter"));
        checks.set_on(Id::EjectionDelay, false);
        assert!(issues(rocket, ctx.physics.motors(), &flight, &checks).is_empty());
        // The Inspector's chips go with them.
        let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).unwrap().id;
        assert!(flutter(rocket, fins, &flight, ctx).is_some());
        let mut app = App::with_example();
        app.ctx_mut().set_checks(checks);
        let ctx = app.ctx();
        assert!(flutter(ctx.doc.rocket(), fins, &flight, ctx).is_none());
    }

    #[test]
    fn the_nearest_listed_delay_and_plugged_only_motors() {
        assert_eq!(delay_tip(8.6, 6.0, Some(&[6.0, 10.0, 14.0]), &Checks::default()).nearest, Some(10.0));
        assert_eq!(delay_tip(7.0, 6.0, Some(&[6.0, 10.0]), &Checks::default()).nearest, Some(6.0));
        let plugged = delay_tip(8.6, 6.0, Some(&[]), &Checks::default());
        assert!(plugged.plugged_only && plugged.nearest.is_none());
        assert!(!delay_tip(8.6, 6.0, None, &Checks::default()).plugged_only);
    }
}
