#[cfg(feature = "cfd")]
use super::compute::cfd_info;
use super::compute::flutter;
use super::sweep::mach_grid;
use super::*;
use bowshock_sim::Atmosphere;
#[cfg(feature = "cfd")]
use bowshock_sim::DragTable;
use bowshock_ui::units::UnitSystem;

const EXAMPLE: &[u8] = include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock");

fn example_jobs() -> Vec<ConfigJob> {
    let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
    jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap().0
}

fn run(analysis: Analysis, method: Method, conditions: Conditions) -> Output {
    compute(&Request {
        analysis,
        method,
        conditions,
        jobs: example_jobs(),
        bands: Default::default(),
        #[cfg(feature = "cfd")]
        cfd: None,
        #[cfg(feature = "cfd")]
        drag_tables: Vec::new(),
    })
}

#[test]
fn flutter_covers_each_fin_copy_with_its_overrides() {
    let mut rocket = Rocket::from_bytes(EXAMPLE).unwrap();
    let motors = MotorDb::bundled();
    let n = |r: &Rocket| jobs(r, &motors, Phase::Full).unwrap().0[0].clone();
    let before = n(&rocket);
    let fins = rocket.radials().iter().find(|r| r.kind.is_fin() && r.count > 1).unwrap().id;
    assert!(rocket.unlink_field(fins, 1, bowshock_model::RadialField::Span));
    let span = rocket.instance_dim(fins, 1, bowshock_model::Dim::Span).unwrap();
    rocket.set_instance_dim(fins, 1, bowshock_model::Dim::Span, span * 2.0).unwrap();
    let after = n(&rocket);
    assert_eq!(after.vehicle.fin_sets.len(), before.vehicle.fin_sets.len() + 1);
    assert_eq!(after.stocks.len(), after.vehicle.fin_sets.len());
    let worst = |j: &ConfigJob| flutter(j).unwrap().min_margin();
    assert!(worst(&after) < worst(&before), "{} vs {}", worst(&after), worst(&before));
}

#[cfg(feature = "cfd")]
#[test]
fn the_cfd_info_says_when_the_range_starts_below_the_first_node() {
    use bowshock_model::{CfdPoint, CfdQuality};
    let point = |mach: f64| CfdPoint {
        mach,
        cd: 0.5,
        friction: 0.1,
        pressure: 0.1,
        base: 0.1,
        fins: 0.1,
        other: 0.1,
        interference: 0.0,
        quality: CfdQuality::Converged,
        restart: None,
    };
    let table = CfdTable {
        key: 1,
        geometry: 1,
        stage: 1,
        solved_at: 0,
        solve_seconds: 1.0,
        bands: false,
        backend: "CPU".into(),
        fallback: None,
        altitude: 0.0,
        notes: Vec::new(),
        points: vec![point(0.3), point(1.0), point(2.0)],
        grid: CfdGrid::Coarse,
        lift: None,
        boattail: false,
        power_on: None,
    };
    let info = |mach: (f64, f64)| cfd_info(&table, Analysis::Drag, &Conditions { mach, ..Conditions::default() });
    let low = info((0.1, 2.0));
    assert_eq!(low.scaled_below, Some(0.3));
    assert!(low.notes.iter().any(|n| n.starts_with("Below Mach 0.30")) && !low.notes.iter().any(|n| n.contains("plots stop")));
    assert_eq!(info((0.3, 2.0)).scaled_below, None);
    let both = info((0.1, 3.0));
    assert_eq!(both.notes.len(), 2);
}

#[test]
fn mach_sweep_matches_the_balance_and_has_a_transonic_drag_rise() {
    let out = run(Analysis::Aerodynamics, Method::Extended, Conditions::default());
    let Data::Mach(points) = &out.runs[0].data else { panic!() };
    assert_eq!(points.len(), mach_grid((0.1, 3.0)).len());
    assert!(points.len() >= 120, "dense enough for smooth curves: {}", points.len());
    assert!((points[0].mach - 0.1).abs() < 1e-12 && (points.last().unwrap().mach - 3.0).abs() < 1e-9);
    // The margin at Mach 0.3 equals the status strip's (same CP, same CG).
    let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
    let balance = from_model::balance(&rocket, &MotorDb::bundled(), Phase::Full, BALANCE_MACH, 0.0, true).unwrap();
    let at = mach_at(points, BALANCE_MACH).unwrap();
    assert!((at.margin_cal - balance.margin_cal).abs() < 0.05, "{} vs {}", at.margin_cal, balance.margin_cal);
    // Drag rises through the transonic range (Niskanen 2009, section 3.4) and the parts sum to the total.
    let peak = points.iter().max_by(|a, b| a.drag.total.total_cmp(&b.drag.total)).unwrap();
    assert!(peak.mach > 0.8 && peak.mach < 1.6, "peak Cd at Mach {}", peak.mach);
    assert!(peak.drag.total > 1.3 * points[0].drag.total);
    let d = peak.drag;
    assert!((d.friction + d.pressure + d.base + d.fins + d.protuberances - d.total).abs() < 1e-9);
}

#[test]
fn true_barrowman_is_its_own_method_at_zero_angle() {
    let cond = Conditions { alpha: 8f64.to_radians(), mach: (0.3, 0.3), ..Conditions::default() };
    let at = |m: Method, c: Conditions| match &run(Analysis::Aerodynamics, m, c).runs[0].data {
        Data::Mach(p) => p[0].clone(),
        _ => panic!(),
    };
    let (b, ext) = (at(Method::Barrowman, cond), at(Method::Extended, Conditions { alpha: 0.0, ..cond }));
    assert_eq!(b, at(Method::Barrowman, Conditions { alpha: 0.0, ..cond }), "the angle is ignored");
    assert_ne!(b.cn_alpha, ext.cn_alpha);
    assert!(b.cn_alpha > 0.0 && b.drag.total > 0.0);
    eprintln!(
        "M0.3 example: Barrowman CNa {:.3} CP {:.4} CD {:.4}; Extended CNa {:.3} CP {:.4} CD {:.4}",
        b.cn_alpha, b.cp, b.drag.total, ext.cn_alpha, ext.cp, ext.drag.total
    );
}

#[test]
fn rougher_finish_has_more_skin_friction() {
    let at = |finish| {
        let out = run(Analysis::Aerodynamics, Method::Extended, Conditions { finish, mach: (0.5, 0.5), ..Conditions::default() });
        match &out.runs[0].data {
            Data::Mach(p) => p[0].drag.friction,
            _ => panic!(),
        }
    };
    assert!(at(FinishChoice::All(Finish::Rough)) > at(FinishChoice::All(Finish::Polished)));
    // A custom roughness is flown as the roughness it says: 500 µm custom is the Rough preset, and the custom ones are ordered.
    assert_eq!(at(FinishChoice::All(Finish::Custom(500_000))), at(FinishChoice::All(Finish::Rough)));
    assert!(at(FinishChoice::All(Finish::Custom(60_000))) > at(FinishChoice::All(Finish::Custom(2_000))));
    assert_eq!(FinishChoice::All(Finish::Custom(60_000)).to_string(), "Custom (60 µm)");
    assert_eq!(FinishChoice::All(Finish::RegularPaint).to_string(), "Regular paint · 20 µm");
}

#[test]
fn flutter_velocity_is_positive_and_the_margin_follows_it() {
    let out = run(Analysis::Flutter, Method::Extended, Conditions::default());
    let Data::Flutter(Some(f)) = &out.runs[0].data else { panic!("the example has fins") };
    assert!(f.trace.points.iter().all(|p| p.flutter_velocity > 50.0 && p.flutter_velocity.is_finite()));
    assert!(f.trace.points.iter().map(|p| p.speed).fold(0.0, f64::max) > 100.0, "the example flies fast");
    assert!((f.min_margin() - f.trace.worst().flutter_velocity / f.trace.worst().speed).abs() < 1e-12);
    // Hand check (G10 fins, G 4.14 GPa): plywood (G 0.85 GPa) of the same size flutters at ~169 m/s at Mach 0.53 against the rocket's 181 m/s;
    // V_f scales with sqrt(G), so G10 gives ~373 m/s there, a margin of about 2.1.
    assert!((1.9..2.4).contains(&f.min_margin()), "{}", f.min_margin());
}

#[test]
fn monte_carlo_lands_near_the_nominal_flight() {
    let out = run(Analysis::Dispersion, Method::Extended, Conditions { runs: 20, ..Conditions::default() });
    let Data::Dispersion(Some(d)) = &out.runs[0].data else { panic!("the example flies") };
    assert_eq!(d.landings.len(), 20);
    assert!(d.stats.apogee_mean > 500.0, "{}", d.stats.apogee_mean);
    // The aerodynamic model-form draw spreads the apogee by about 13 % (one sigma): every run within 4 sigma of the mean.
    assert!(d.apogees.iter().all(|a| (*a - d.stats.apogee_mean).abs() < 0.55 * d.stats.apogee_mean));
    assert!(!d.nominal.is_empty());
    assert!(d.bodies.is_empty(), "the single-stage example releases no body: {:?}", d.bodies.iter().map(|b| &b.name).collect::<Vec<_>>());
    // The spread of the main landings computed here is the simulator's.
    let (ours, sim) = (Spread::of(&d.landings), Spread::from(&d.stats));
    for (a, b) in [(ours.mean[0], sim.mean[0]), (ours.std[1], sim.std[1]), (ours.ellipse_major, sim.ellipse_major), (ours.cep50, sim.cep50)] {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }
}

#[test]
fn monte_carlo_of_a_two_stage_rocket_scatters_the_booster() {
    let rocket = Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/two_stage.bowshock")).unwrap();
    let jobs = jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap().0;
    let conditions = Conditions { runs: 12, ..Conditions::default() };
    let out = compute(&Request {
        analysis: Analysis::Dispersion,
        method: Method::Extended,
        conditions,
        jobs,
        bands: Default::default(),
        #[cfg(feature = "cfd")]
        cfd: None,
        #[cfg(feature = "cfd")]
        drag_tables: Vec::new(),
    });
    let Data::Dispersion(Some(d)) = &out.runs[0].data else { panic!("the two-stage example flies") };
    let booster = d.bodies.iter().find(|b| b.name == "Booster").unwrap_or_else(|| panic!("{:?}", d.bodies.iter().map(|b| &b.name).collect::<Vec<_>>()));
    assert_eq!(booster.landings.len(), 12);
    assert!(!booster.nominal.is_empty(), "the nominal flight drops the booster too");
    let s = booster.spread;
    assert!([s.mean[0], s.mean[1], s.std[0], s.std[1], s.ellipse_major, s.ellipse_minor, s.cep50].iter().all(|v| v.is_finite()), "{s:?}");
    assert!(s.ellipse_major >= s.ellipse_minor && s.cep50 > 0.0, "{s:?}");
}

#[cfg(feature = "cfd")]
#[test]
fn dispersion_uses_cfd_drag_table() {
    use bowshock_model::{CfdGrid, CfdPoint, CfdQuality};
    let point = |mach| CfdPoint {
        mach,
        cd: 1.8,
        friction: 0.4,
        pressure: 0.8,
        base: 0.4,
        fins: 0.2,
        other: 0.0,
        interference: 0.0,
        quality: CfdQuality::Converged,
        restart: None,
    };
    let cfd_table = CfdTable {
        key: 1,
        geometry: 1,
        stage: 1,
        solved_at: 0,
        solve_seconds: 0.0,
        bands: false,
        backend: "CPU".to_string(),
        fallback: None,
        altitude: 0.0,
        notes: Vec::new(),
        points: [0.1, 0.5, 1.0, 2.0, 3.0].into_iter().map(point).collect(),
        grid: CfdGrid::Coarse,
        lift: None,
        boattail: false,
        power_on: None,
    };
    let drag_table = DragTable::from_cfd(&cfd_table, None);
    let conditions = Conditions { runs: 16, ..Conditions::default() };
    let request = |method, cfd: Option<Arc<CfdTable>>, drag_tables| Request {
        analysis: Analysis::Dispersion,
        method,
        conditions,
        jobs: example_jobs(),
        bands: Default::default(),
        cfd,
        drag_tables,
    };
    let scatter_of = |out: Output| match out.runs[0].data.clone() {
        Data::Dispersion(Some(d)) => d,
        _ => panic!("the example flies"),
    };
    let ext = scatter_of(compute(&request(Method::Extended, None, Vec::new())));
    let cfd = scatter_of(compute(&request(Method::CfdTable, Some(Arc::new(cfd_table)), vec![Some(drag_table)])));
    let apogee = |s: &Scatter| s.nominal.iter().map(|p| p.3).fold(0.0, f64::max);
    assert!(apogee(&cfd) < apogee(&ext), "{} vs {}", apogee(&cfd), apogee(&ext));
    assert!(cfd.stats.apogee_mean < ext.stats.apogee_mean, "{} vs {}", cfd.stats.apogee_mean, ext.stats.apogee_mean);
}

#[test]
fn every_configuration_is_a_run_and_the_table_matches() {
    let mut rocket = Rocket::from_bytes(EXAMPLE).unwrap();
    let before = rocket.configurations().len();
    let copy = rocket.duplicate_configuration(rocket.active_config_id()).unwrap();
    assert!(rocket.configuration(copy).is_some());
    let (jobs, left) = jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap();
    assert_eq!((jobs.len(), left), (before + 1, Left::default()));
    let out = compute(&Request {
        analysis: Analysis::Aerodynamics,
        method: Method::Extended,
        conditions: Conditions::default(),
        jobs,
        bands: Default::default(),
        #[cfg(feature = "cfd")]
        cfd: None,
        #[cfg(feature = "cfd")]
        drag_tables: Vec::new(),
    });
    let table = out.table(UnitSystem::MM_G_S, None);
    assert_eq!(table.rows.len(), out.runs.len() * mach_grid((0.1, 3.0)).len());
    assert!(table.rows.iter().all(|r| r.len() == table.headers.len()));
    assert!(table.csv().lines().count() == table.rows.len() + 1);
    // The CSV follows the unit set: stations in inches, the headings say so.
    let inch = out.table(UnitSystem::MM_G_S.with(bowshock_ui::units::Family::Length, "in"), None);
    assert_eq!(&inch.headers[3..5], ["CP (in)", "CG (in)"]);
    assert_eq!(&table.headers[3..5], ["CP (mm)", "CG (mm)"]);
    assert_eq!(&table.headers[5..7], ["CNa (/rad)", "Cmq (/rad)"]);
    let cmq: f64 = table.rows[0][6].parse().unwrap();
    assert!(cmq < 0.0, "pitch damping opposes pitch rate: {cmq}");
    let stab = run(Analysis::Stability, Method::Extended, Conditions::default()).table(UnitSystem::MM_G_S, None);
    assert_eq!(&stab.headers[6..8], ["CN", "Cm"]);
    let (mm, ins): (f64, f64) = (table.rows[0][3].parse().unwrap(), inch.rows[0][3].parse().unwrap());
    assert!((mm / 25.4 - ins).abs() < 0.01, "{mm} mm vs {ins} in");
}

#[test]
fn a_configuration_whose_motor_is_unknown_is_skipped_with_a_note() {
    let mut rocket = Rocket::from_bytes(EXAMPLE).unwrap();
    let copy = rocket.duplicate_configuration(rocket.active_config_id()).unwrap();
    let slots: Vec<_> = rocket.configuration(copy).unwrap().motors.clone();
    for slot in slots {
        if let Some(mut m) = slot.motor {
            m.designation = "ZZZ999".to_string();
            rocket.set_motor(copy, slot.mount, Some(m)).unwrap();
        }
    }
    let (_, left) = jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap();
    assert_eq!(left.skipped.len(), 1);
    let note = left.skipped_note().unwrap();
    assert!(note.starts_with("1 configuration skipped: ") && note.ends_with("(motor not found)"), "{note}");
}

#[test]
fn jobs_are_named_like_the_status_strip() {
    let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
    let (jobs, _) = jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap();
    for job in &jobs {
        assert_eq!(Some(&job.name), rocket.configuration_name(job.id).as_ref());
    }
}

#[test]
fn otherwise_identical_configurations_get_distinct_analysis_labels() {
    let mut rocket = Rocket::from_bytes(EXAMPLE).unwrap();
    let original = rocket.active_config_id();
    let copy = rocket.duplicate_configuration(original).unwrap();
    assert!(rocket.rename_configuration(original, "Same motor"));
    assert!(rocket.rename_configuration(copy, "Same motor"));
    let (runs, _) = jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap();
    let labels: Vec<_> = runs.iter().filter(|run| [original, copy].contains(&run.id)).map(|run| run.name.as_str()).collect();
    assert_eq!(labels, ["Same motor · Config 1", "Same motor · Config 3"]);
}

#[test]
fn an_empty_rocket_has_no_jobs() {
    assert!(jobs(&Rocket::default(), &MotorDb::bundled(), Phase::Full).is_err());
}

#[test]
fn csv_quotes_cells_with_commas() {
    let t = Table { headers: vec!["a".into(), "b".into()], rows: vec![vec!["x, y".into(), "z".into()]] };
    assert_eq!(t.csv(), "a,b\n\"x, y\",z\n");
}

fn altitude_run(conditions: Conditions) -> Output {
    run(Analysis::Altitude, Method::Extended, conditions)
}

fn curves(out: &Output) -> &[AltitudeCurve] {
    match &out.runs[0].data {
        Data::Altitude(c) => c,
        _ => panic!("not an altitude run"),
    }
}

#[test]
fn skin_friction_follows_the_reynolds_number_down_with_altitude() {
    let finish = FinishChoice::All(Finish::Polished);
    let out = altitude_run(Conditions { mach: (0.5, 0.5), finish, ..Conditions::default() });
    let curves = curves(&out);
    assert_eq!(curves.iter().map(|c| c.altitude).collect::<Vec<_>>(), ALTITUDES.to_vec(), "the standard altitudes, lowest first");
    let std = Atmosphere::standard();
    let re = |h: f64| {
        let air = std.at_agl(h);
        0.5 * air.speed_of_sound / air.kinematic_viscosity()
    };
    let (low, high) = (&curves[0].points[0], &curves[4].points[0]);
    // Thinner air is a lower Reynolds number, and a turbulent flat plate's friction coefficient grows as Re falls: Cf ~ Re^-0.2 (Prandtl's power law) with the
    // log laws (Schoenherr, Prandtl-Schlichting) a little flatter over these Re. So the same body at the same Mach number has more friction (and more Cd) aloft.
    let exponent = (high.drag.friction / low.drag.friction).ln() / (re(12_000.0) / re(0.0)).ln();
    assert!(re(12_000.0) < 0.4 * re(0.0), "the air is much thinner at 12 km");
    assert!(
        (-0.25..=-0.12).contains(&exponent),
        "friction scales as Re^{exponent:.3}: turbulent plates run from -0.2 (power law) to about -0.15 (log laws) at these Reynolds numbers"
    );
    assert!(high.drag.total > low.drag.total, "Cd {} at 12 km against {} at the ground", high.drag.total, low.drag.total);
    // The part of Cd that moves is the friction: the pressure and base terms are Mach-only subsonically.
    let moved = high.drag.total - low.drag.total;
    let friction = high.drag.friction - low.drag.friction;
    assert!((moved - friction).abs() < 0.35 * friction.abs(), "Cd moved {moved:.5}, friction {friction:.5}");
    // Cd rises monotonically with altitude at this Mach number.
    assert!(curves.windows(2).all(|w| w[1].points[0].drag.total > w[0].points[0].drag.total));
    // The normal force slope is a Mach-number matter, not an altitude one.
    assert!((high.cn_alpha - low.cn_alpha).abs() < 0.05 * low.cn_alpha, "{} vs {}", high.cn_alpha, low.cn_alpha);
}

#[test]
fn the_export_is_a_mach_by_altitude_table_with_a_power_on_group_when_the_motor_is_known() {
    let cond = Conditions { mach: (0.3, 1.5), site: Some((1400.0, 295.0)), ..Conditions::default() };
    let out = altitude_run(cond);
    let curves = curves(&out);
    assert_eq!(curves.len(), ALTITUDES.len() + 1, "the launch site is one more curve");
    assert_eq!(curves.iter().filter(|c| c.site).count(), 1);
    assert!(curves.windows(2).all(|w| w[0].altitude <= w[1].altitude));
    assert!(curves.iter().all(|c| c.cd_power_on.as_ref().is_some_and(|v| v.len() == c.points.len())), "the example flies on a motor");
    let table = out.table(UnitSystem::M_KG_S, None);
    let n = curves.len();
    assert_eq!(table.headers.len(), 2 + 4 * n);
    assert_eq!(&table.headers[..3], ["Configuration", "Mach", "Cd power-off @ 0 m"]);
    for header in ["Cd power-off @ 12000 m", "Cd power-on @ site 1400 m", "CNa (/rad) @ 6000 m", "Xcp (m) @ 3000 m"] {
        assert!(table.headers.iter().any(|h| h == header), "{header} in {:?}", table.headers);
    }
    assert_eq!(table.rows.len(), out.runs.len() * mach_grid((0.3, 1.5)).len());
    assert!(table.rows.iter().all(|r| r.len() == table.headers.len() && r.iter().all(|c| !c.is_empty())));
    let csv = table.csv();
    assert_eq!(csv.lines().count(), table.rows.len() + 1);
    assert!(csv.lines().next().unwrap().starts_with("Configuration,Mach,Cd power-off @ 0 m,"));
}

#[test]
fn a_site_on_a_standard_altitude_adds_no_curve_and_a_motorless_rocket_has_no_power_on() {
    let out = altitude_run(Conditions { mach: (0.3, 0.6), site: Some((20.0, 288.15)), ..Conditions::default() });
    assert_eq!(curves(&out).len(), ALTITUDES.len(), "a standard-day site at sea level is the 0 m curve");
    let mut job = example_jobs().remove(0);
    job.vehicle.stages.iter_mut().for_each(|s| s.motor = None);
    let out = compute(&Request {
        analysis: Analysis::Altitude,
        method: Method::Extended,
        conditions: Conditions { mach: (0.3, 0.6), ..Conditions::default() },
        jobs: vec![job],
        bands: Default::default(),
        #[cfg(feature = "cfd")]
        cfd: None,
        #[cfg(feature = "cfd")]
        drag_tables: Vec::new(),
    });
    assert!(curves(&out).iter().all(|c| c.cd_power_on.is_none()));
    let table = out.table(UnitSystem::M_KG_S, None);
    assert_eq!(table.headers.len(), 2 + 3 * ALTITUDES.len());
    assert!(!table.headers.iter().any(|h| h.contains("power-on")));
}

#[test]
fn flight_jobs_carry_each_flights_own_wind_and_weather() {
    let mut rocket = Rocket::from_bytes(EXAMPLE).unwrap();
    let mut calm = bowshock_model::FlightDef::nominal(1);
    calm.name = "Calm".into();
    calm.conditions.wind_speed = 0.0;
    calm.conditions.wind_from = 90f64.to_radians();
    let mut windy = bowshock_model::FlightDef::nominal(2);
    windy.name = "Windy".into();
    windy.conditions.wind_speed = 10.0;
    windy.conditions.wind_from = 270f64.to_radians();
    windy.conditions.site_altitude = 1200.0;
    rocket.set_flights(vec![calm, windy]);

    let (fjobs, left) = flight_jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap();
    assert_eq!(left, Left::default());
    assert_eq!(fjobs.len(), 2);
    assert_eq!((fjobs[0].id, fjobs[0].name.as_str()), (1, "Calm"));
    assert_eq!((fjobs[1].id, fjobs[1].name.as_str()), (2, "Windy"));
    let calm_launch = &fjobs[0].input.as_ref().unwrap().launch;
    let windy_launch = &fjobs[1].input.as_ref().unwrap().launch;
    assert_eq!(calm_launch.wind_speed, 0.0);
    assert_eq!(windy_launch.wind_speed, 10.0);
    assert_eq!(windy_launch.direction, 270f64.to_radians());
    assert_eq!(windy_launch.site_altitude, 1200.0);

    let out = compute(&Request {
        analysis: Analysis::Dispersion,
        method: Method::Extended,
        conditions: Conditions { runs: 10, ..Conditions::default() },
        jobs: fjobs,
        bands: Default::default(),
        #[cfg(feature = "cfd")]
        cfd: None,
        #[cfg(feature = "cfd")]
        drag_tables: Vec::new(),
    });
    let Data::Dispersion(Some(calm_d)) = &out.runs[0].data else { panic!("calm flies") };
    let Data::Dispersion(Some(windy_d)) = &out.runs[1].data else { panic!("windy flies") };
    let dist = |p: [f64; 2]| p[0].hypot(p[1]);
    assert!(dist(windy_d.nominal_landing) > dist(calm_d.nominal_landing) + 10.0);
}
