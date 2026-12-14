use super::super::overlay::Sample;
use super::*;
use bowshock_app_core::aero::{compute, jobs, Conditions, Method, Request};
use bowshock_model::Rocket;
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::Phase;

const NAMES: [&str; 4] = ["Alpha", "Bravo", "Charlie", "Delta"];

/// The example with `configs` configurations named [`NAMES`] (copies of the first), the first active.
fn example(configs: usize) -> Rocket {
    let mut rocket = Rocket::from_bytes(include_bytes!("../../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
    let active = rocket.active_config_id();
    let extras: Vec<_> = rocket.configurations().iter().map(|c| c.id).filter(|&id| id != active).collect();
    for id in extras {
        rocket.remove_configuration(id).unwrap();
    }
    for _ in 1..configs {
        rocket.duplicate_configuration(active);
    }
    let ids: Vec<_> = rocket.configurations().iter().map(|c| c.id).collect();
    for (id, name) in ids.into_iter().zip(NAMES) {
        rocket.rename_configuration(id, name);
    }
    rocket
}

/// The plots of `analysis` for `rocket` (Extended method), the way the screen builds them.
fn plots_of(rocket: &Rocket, analysis: Analysis, overlay: Option<&Overlay>) -> Built {
    plots_in(rocket, analysis, overlay, false, &HashSet::new())
}

/// [`plots_of`] with the CP and CG overlay and optional hidden configurations.
fn plots_in(rocket: &Rocket, analysis: Analysis, overlay: Option<&Overlay>, cpcg: bool, hidden: &HashSet<ConfigId>) -> Built {
    let (jobs, _) = jobs(rocket, &MotorDb::bundled(), Phase::Full).unwrap();
    let bands = rocket.stability_bands();
    let out = compute(&Request {
        analysis,
        method: Method::Extended,
        conditions: Conditions { runs: 8, ..Conditions::default() },
        jobs,
        bands,
        #[cfg(feature = "cfd")]
        cfd: None,
        #[cfg(feature = "cfd")]
        drag_tables: Vec::new(),
    });
    build(&out, UnitSystem::MM_G_S, overlay, rocket.active_config_id(), cpcg, Some(1.25), hidden)
}

fn built(analysis: Analysis, configs: usize) -> Built {
    plots_of(&example(configs), analysis, None)
}

/// An overlay of a made-up Cd (what an imported OpenRocket / RASAero file gives).
fn imported_overlay() -> Overlay {
    let s = |x: f64, cd: f64| Sample { x, margin: Some(2.0), cp: Some(0.8), cd: Some(cd), cn_alpha: None, cn: None };
    Overlay { label: "OpenRocket".into(), mach: vec![s(0.1, 0.55), s(1.0, 0.7), s(3.0, 0.5)], alpha: Vec::new() }
}

/// The kit's stack: skin friction, pressure, base and fins as filled layers that add up to the total line on top, none empty.
fn assert_stack(panel: &Panel) {
    let layers: Vec<&Series> = panel.series.iter().filter(|s| s.fill.is_some()).collect();
    let names: Vec<&str> = layers.iter().map(|s| s.name.as_str()).collect();
    assert!(names.len() >= 4 && names[..4] == ["Skin friction", "Pressure", "Base", "Fins"], "stacked layers: {names:?}");
    assert!(panel.is_stacked());
    for layer in &layers {
        assert!(layer.points.iter().any(|p| p.1 > 0.0), "{} is empty", layer.name);
    }
    let total = panel.series.iter().find(|s| s.name == "Cd").expect("the total line");
    assert_eq!(panel.series.iter().position(|s| s.name == "Cd"), Some(layers.len()), "the total follows the layers");
    for (k, &(mach, cd)) in total.points.iter().enumerate() {
        let sum: f64 = layers.iter().map(|s| s.points[k].1).sum();
        assert!((sum - cd).abs() < 1e-9, "the layers add up to the total at M {mach}: {sum} vs {cd}");
    }
}

/// The Cd panel of `b` (first of the Drag breakdown).
fn cd_panel_of(b: &Built) -> &Panel {
    b.group.panels.iter().find(|p| p.title == "Drag coefficient Cd").expect("a Cd panel")
}

/// The lines drawn over the stack (everything that is neither a layer nor the total).
fn lines_over(panel: &Panel) -> Vec<&Series> {
    panel.series.iter().filter(|s| s.fill.is_none() && s.name != "Cd").collect()
}

#[test]
fn short_names_use_the_last_stage_unless_that_is_ambiguous() {
    assert_eq!(short_names(&["O5500X-PS → M1939W", "O5500X-PS → M1800FJ"]), ["M1939W", "M1800FJ"]);
    assert_eq!(short_names(&["A → M1", "B → M1"]), ["A → M1", "B → M1"]);
    assert_eq!(short_names(&["Windy day"]), ["Windy day"]);
}

#[test]
fn first_two_config_colors_are_distinct_hues() {
    assert_eq!(config_color(0), SeriesColor::Series(1));
    assert_eq!(config_color(1), SeriesColor::Series(4));
    let all: Vec<SeriesColor> = (0..4).map(config_color).collect();
    for i in 0..all.len() {
        for j in (i + 1)..all.len() {
            assert_ne!(all[i], all[j], "slots {i} and {j} must be distinct");
        }
    }
}

#[test]
fn aerodynamics_and_stability_have_three_panels_and_cp_cg_as_an_overlay() {
    let b = built(Analysis::Aerodynamics, 1);
    let titles: Vec<&str> = b.group.panels.iter().map(|p| p.title.as_str()).collect();
    assert_eq!(titles, ["Static margin", "Normal-force slope CNα", "Pitch damping Cmq"]);
    assert_eq!(b.group.panels[0].hlines.len(), 2);
    assert_eq!(b.group.panels[1].series.len(), 1);
    assert_eq!(b.group.panels[2].hlines.len(), 1);
    assert_eq!(b.group.panels[2].hlines[0].y, 0.0);
    assert!(b.group.panels[2].series[0].points.iter().all(|&(_, y)| y < 0.0));
    let with = plots_in(&example(1), Analysis::Aerodynamics, None, true, &HashSet::new());
    let titles: Vec<&str> = with.group.panels.iter().map(|p| p.title.as_str()).collect();
    assert_eq!(titles, ["Static margin", "CP and CG", "Normal-force slope CNα", "Pitch damping Cmq"]);

    let s = built(Analysis::Stability, 1);
    let titles: Vec<&str> = s.group.panels.iter().map(|p| p.title.as_str()).collect();
    assert_eq!(titles, ["Static margin", "Normal force CN", "Pitching moment Cm"]);
    assert_eq!(s.group.panels[2].hlines.len(), 1);
    assert_eq!(s.group.panels[2].hlines[0].y, 0.0);
    assert!(s.group.panels[2].series[0].points.iter().skip(1).all(|&(_, y)| y < 0.0));
    let s_with = plots_in(&example(1), Analysis::Stability, None, true, &HashSet::new());
    let titles: Vec<&str> = s_with.group.panels.iter().map(|p| p.title.as_str()).collect();
    assert_eq!(titles, ["Static margin", "CP and CG", "Normal force CN", "Pitching moment Cm"]);
}

#[test]
fn altitude_is_a_family_of_curves_per_quantity_in_ramp_colours_of_the_active_configuration() {
    let b = built(Analysis::Altitude, 3);
    let titles: Vec<&str> = b.group.panels.iter().map(|p| p.title.as_str()).collect();
    assert_eq!(titles, ["Drag coefficient Cd", "Cd with the motor burning", "Normal force slope CNα", "Centre of pressure"]);
    for panel in &b.group.panels {
        let names: Vec<&str> = panel.series.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["0 m", "3000 m", "6000 m", "9000 m", "12000 m"], "{}", panel.title);
        let colors: Vec<SeriesColor> = panel.series.iter().map(|s| s.color).collect();
        assert_eq!(colors, (0..5).map(|k| SeriesColor::Ramp(k, 5)).collect::<Vec<_>>());
        assert!(panel.unit.contains("Alpha"), "the active configuration is named: {}", panel.unit);
    }
}

#[test]
fn active_config_draws_last_on_top_of_overlapping_curves() {
    let mut rocket = example(3);
    let bravo = rocket.configurations()[1].id;
    rocket.select_configuration(bravo);
    for analysis in [Analysis::Aerodynamics, Analysis::Stability, Analysis::Dispersion] {
        let b = plots_of(&rocket, analysis, None);
        for panel in &b.group.panels {
            let names: Vec<&str> = panel.series.iter().map(|s| s.name.as_str()).collect();
            assert_eq!(names, ["Alpha", "Charlie", "Bravo"], "{analysis:?} / {}", panel.title);
            let colors: Vec<SeriesColor> = panel.series.iter().map(|s| s.color).collect();
            assert_eq!(colors, [config_color(0), config_color(2), config_color(1)], "{analysis:?} / {}", panel.title);
        }
    }
    let f = plots_of(&rocket, Analysis::Flutter, None);
    let speed_names: Vec<&str> = f.group.panels[0].series.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(speed_names, ["Alpha flutter", "Alpha speed", "Charlie flutter", "Charlie speed", "Bravo flutter", "Bravo speed"]);
    let margin_names: Vec<&str> = f.group.panels[1].series.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(margin_names, ["Alpha", "Charlie", "Bravo"]);
}

#[test]
fn reference_lines_carry_inline_labels_and_series_keep_no_end_labels() {
    for analysis in [Analysis::Aerodynamics, Analysis::Drag, Analysis::Altitude, Analysis::Stability, Analysis::Flutter, Analysis::Dispersion] {
        for configs in [1, 3] {
            let b = built(analysis, configs);
            assert_eq!(b.group.right_margin, 0.0, "{analysis:?}");
            for panel in &b.group.panels {
                assert_eq!(panel.tag, Tag::Off, "{analysis:?}: hover draws the guide line and dots only");
                assert!(panel.legend.is_empty(), "{analysis:?}: legend lives in the plot bar");
                assert!(panel.series.iter().all(|s| s.label.is_none()), "{analysis:?}: no end labels");
                assert!(panel.hlines.iter().all(|l| !l.label.is_empty()), "{analysis:?}: reference lines carry inline labels");
            }
            assert!(b.group.beyond.as_ref().is_none_or(|(_, label)| label.is_empty()), "the shading is named once, above the plots");
        }
    }
    let aero = built(Analysis::Aerodynamics, 1);
    let margin_labels: Vec<&str> = aero.group.panels[0].hlines.iter().map(|l| l.label.as_str()).collect();
    assert_eq!(margin_labels, ["3.0 cal", "1.0 cal"]);
    let flutter = built(Analysis::Flutter, 2);
    let flutter_labels: Vec<&str> = flutter.group.panels[1].hlines.iter().map(|l| l.label.as_str()).collect();
    assert_eq!(flutter_labels, ["min 1.25×"]);
}

#[test]
fn flutter_speed_y_axis_never_goes_negative() {
    for configs in [1, 2, 3] {
        let b = built(Analysis::Flutter, configs);
        let speed = &b.group.panels[0];
        let (x0, x1) = b.group.x_extent();
        let (ylo, yhi) = speed.y_range(x0, x1);
        assert!(speed.zero_base, "{configs} configs: speed panel must be zero_based");
        assert!(ylo >= 0.0, "{configs} configs: flutter speed y_min must be non-negative, got {ylo}");
        assert!(yhi > 0.0, "{configs} configs: flutter speed y_max must be positive, got {yhi}");
    }
}

#[test]
fn legend_marks_active_config_overlay_flutter_key_and_multi_config_visibility() {
    let mut rocket = example(3);
    let alpha = rocket.configurations()[0].id;
    let bravo = rocket.configurations()[1].id;
    let charlie = rocket.configurations()[2].id;
    rocket.select_configuration(bravo);
    let overlay = imported_overlay();

    // Multi-config Aerodynamics with overlay, all visible.
    let b = plots_in(&rocket, Analysis::Aerodynamics, Some(&overlay), false, &HashSet::new());
    assert_eq!(b.legend.runs.len(), 3);
    assert_eq!(b.legend.runs.iter().map(|r| r.active).collect::<Vec<_>>(), [false, true, false]);
    assert_eq!(b.legend.runs.iter().map(|r| r.visible).collect::<Vec<_>>(), [true, true, true]);
    assert_eq!(b.legend.runs.iter().map(|r| r.color).collect::<Vec<_>>(), [config_color(0), config_color(1), config_color(2)]);
    assert_eq!(b.legend.overlay.as_deref(), Some("OpenRocket"));
    assert_eq!(b.legend.style_hint, None);

    // Hiding Alpha shows 2 of 3 configs (Charlie and active Bravo), preserving colours and active-on-top order.
    let hide_alpha = HashSet::from([alpha]);
    let two = plots_in(&rocket, Analysis::Aerodynamics, Some(&overlay), false, &hide_alpha);
    assert_eq!(two.legend.runs.iter().map(|r| r.visible).collect::<Vec<_>>(), [false, true, true]);
    let margin = &two.group.panels[0];
    let non_overlay: Vec<&Series> = margin.series.iter().filter(|s| s.name != "OpenRocket").collect();
    assert_eq!(non_overlay.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Charlie", "Bravo"]);
    assert_eq!(non_overlay.iter().map(|s| s.color).collect::<Vec<_>>(), [config_color(2), config_color(1)]);

    // Drag with 2 of 3 shown stacks active Bravo and overlays only visible Charlie.
    let drag_two = plots_in(&rocket, Analysis::Drag, None, false, &hide_alpha);
    let drag_two_cd = cd_panel_of(&drag_two);
    assert_stack(drag_two_cd);
    assert!(drag_two_cd.unit.contains("Bravo"), "{}", drag_two_cd.unit);
    assert_eq!(lines_over(drag_two_cd).iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Charlie"]);
    assert_eq!(lines_over(drag_two_cd)[0].color, config_color(2));

    // Hiding Alpha and Bravo leaves Charlie alone while keeping its colour, and dims the other legend entries.
    let only_charlie = HashSet::from([alpha, bravo]);
    let soloed = plots_in(&rocket, Analysis::Aerodynamics, Some(&overlay), false, &only_charlie);
    assert_eq!(soloed.legend.runs.iter().map(|r| r.visible).collect::<Vec<_>>(), [false, false, true]);
    let margin = &soloed.group.panels[0];
    let non_overlay: Vec<&Series> = margin.series.iter().filter(|s| s.name != "OpenRocket").collect();
    assert_eq!(non_overlay.len(), 1);
    assert_eq!(non_overlay[0].name, "Charlie");
    assert_eq!(non_overlay[0].color, config_color(2));

    // Multi-config Flutter shows the solid/dashed key and filters both panels to visible configs.
    let fl = plots_in(&rocket, Analysis::Flutter, Some(&overlay), false, &only_charlie);
    assert_eq!(fl.legend.style_hint, Some("— flutter · -- speed"));
    assert_eq!(fl.legend.overlay, None);
    assert_eq!(fl.group.panels[0].series.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Charlie flutter", "Charlie speed"]);
    assert_eq!(fl.group.panels[1].series.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Charlie"]);
    assert_eq!(fl.group.panels[1].series[0].color, config_color(2));

    // Drag with only Charlie visible stacks Charlie without dashed lines; Dispersion keeps the shared bin grid.
    let drag = plots_in(&rocket, Analysis::Drag, None, false, &only_charlie);
    let drag_cd = cd_panel_of(&drag);
    assert_stack(drag_cd);
    assert!(drag_cd.unit.contains("Charlie"), "{}", drag_cd.unit);
    assert!(lines_over(drag_cd).is_empty());

    let disp_all = plots_in(&rocket, Analysis::Dispersion, None, false, &HashSet::new());
    let disp_one = plots_in(&rocket, Analysis::Dispersion, None, false, &only_charlie);
    assert_eq!(disp_one.group.panels[0].series.len(), 1);
    assert_eq!(disp_one.group.panels[0].series[0].name, "Charlie");
    assert_eq!(disp_one.group.panels[0].series[0].color, config_color(2));
    let xs = |s: &Series| s.points.iter().map(|p| p.0).collect::<Vec<_>>();
    assert_eq!(xs(&disp_one.group.panels[0].series[0]), xs(&disp_all.group.panels[0].series[0]));

    // Last-visible guard: hiding every config falls back to showing all configs.
    let all_hidden = HashSet::from([alpha, bravo, charlie]);
    let guarded = plots_in(&rocket, Analysis::Aerodynamics, None, false, &all_hidden);
    assert_eq!(guarded.legend.runs.iter().map(|r| r.visible).collect::<Vec<_>>(), [true, true, true]);
    assert_eq!(guarded.group.panels[0].series.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Alpha", "Charlie", "Bravo"]);
}

#[test]
fn the_stack_is_the_active_configurations_and_the_others_are_lines() {
    let mut rocket = example(3);
    let bravo = rocket.configurations()[1].id;
    rocket.select_configuration(bravo);
    let b = plots_of(&rocket, Analysis::Drag, None);
    let cd = cd_panel_of(&b);
    assert_stack(cd);
    assert!(cd.unit.contains("Bravo"), "{}", cd.unit);
    let others: Vec<&str> = lines_over(cd).iter().map(|s| s.name.as_str()).collect();
    assert_eq!(others, ["Alpha", "Charlie"]);
    let colors: Vec<SeriesColor> = lines_over(cd).iter().map(|s| s.color).collect();
    assert_eq!(colors, [config_color(0), config_color(2)]);
}

#[test]
fn the_drag_breakdown_stacks_the_active_configuration_whatever_the_count() {
    for configs in [1, 3] {
        let b = built(Analysis::Drag, configs);
        let titles: Vec<&str> = b.group.panels.iter().map(|p| p.title.as_str()).collect();
        assert_eq!(titles, ["Drag coefficient Cd", "Share of drag"], "{configs} configurations");
        assert_stack(&b.group.panels[0]);
        let shares: Vec<&str> = b.group.panels[1].series.iter().map(|s| s.name.as_str()).collect();
        assert!(shares.len() >= 4 && shares[..4] == ["Skin friction", "Pressure", "Base", "Fins"], "{shares:?}");
    }
}

#[test]
fn a_comparison_is_a_dashed_line_over_the_curves_never_instead_of_them() {
    let overlay = imported_overlay();
    for (configs, analysis) in [(1, Analysis::Aerodynamics), (1, Analysis::Drag), (3, Analysis::Aerodynamics), (3, Analysis::Drag)] {
        let b = plots_of(&example(configs), analysis, Some(&overlay));
        let panel = if analysis == Analysis::Drag { cd_panel_of(&b) } else { &b.group.panels[0] };
        if analysis == Analysis::Drag {
            assert_stack(panel);
        }
        let theirs =
            panel.series.iter().find(|s| s.name == "OpenRocket").unwrap_or_else(|| panic!("{configs} configurations, {analysis:?}: the comparison is drawn"));
        assert_eq!(theirs.style, LineStyle::Dashed);
        assert!(matches!(theirs.color, SeriesColor::Muted), "never a colour of the stack");
        assert_eq!(theirs.points.len(), 3);
        let ours = if analysis == Analysis::Drag { lines_over(panel).len() } else { panel.series.len() };
        assert_eq!(ours, if analysis == Analysis::Drag { configs } else { configs + 1 }, "{configs} configurations, {analysis:?}");
    }
}

#[test]
fn an_imported_openrocket_design_has_the_stack_with_one_configuration_and_with_several() {
    let mut rocket = bowshock_model::ork::import(include_bytes!("../../../../bowshock-model/tests/data/mini_two_stage.ork")).unwrap().rocket;
    let flyable = rocket.configurations()[1].id;
    rocket.select_configuration(flyable);
    rocket.remove_configuration(rocket.configurations()[0].id).unwrap();
    let check = |rocket: &Rocket, flying: usize| {
        let b = plots_of(rocket, Analysis::Drag, None);
        let cd = cd_panel_of(&b);
        assert_stack(cd);
        assert_eq!(lines_over(cd).len(), flying - 1);
        assert!(plots_of(rocket, Analysis::Aerodynamics, None).group.panels.iter().all(|p| p.series.len() == flying));
    };
    check(&rocket, 1);
    for _ in 0..2 {
        rocket.duplicate_configuration(flyable);
    }
    check(&rocket, 3);
}

#[test]
fn cg_line_names_are_short_and_distinct() {
    let b = plots_in(&example(3), Analysis::Aerodynamics, None, true, &HashSet::new());
    let cg: Vec<&str> = b.group.panels[1].series.iter().filter(|s| s.name.starts_with("CG")).map(|s| s.name.as_str()).collect();
    assert_eq!(cg, ["CG · Bravo", "CG · Charlie", "CG · Alpha"]);
}

#[test]
fn the_apogee_lines_of_every_configuration_share_one_set_of_bins() {
    let three = built(Analysis::Dispersion, 3);
    let grid = |s: &Series| s.points.iter().map(|p| p.0).collect::<Vec<_>>();
    let series = &three.group.panels[0].series;
    assert!(series.iter().all(|s| grid(s) == grid(&series[0])));
    assert!(series.iter().all(|s| s.fill.is_none()), "one chart style for one configuration or several");
    assert!(three.ground.as_ref().is_some_and(|g| g.wind.is_none()), "the wind is a Conditions field");
}

#[test]
fn other_analyses_build() {
    for a in [Analysis::Drag, Analysis::Stability, Analysis::Flutter, Analysis::Dispersion] {
        let b = built(a, 1);
        assert!(b.group.panels.iter().all(|p| !p.series.is_empty()), "{a:?}");
    }
    assert!(built(Analysis::Dispersion, 1).ground.is_some());
}

#[test]
fn every_analysis_plot_names_its_x_axis_with_its_unit() {
    let titles: Vec<(Analysis, String)> = [Analysis::Aerodynamics, Analysis::Drag, Analysis::Stability, Analysis::Flutter, Analysis::Dispersion]
        .into_iter()
        .map(|a| (a, built(a, 1).group.x.title()))
        .collect();
    let t = |a: Analysis| titles.iter().find(|(x, _)| *x == a).unwrap().1.clone();
    assert_eq!(t(Analysis::Aerodynamics), "Mach number");
    assert_eq!(t(Analysis::Drag), "Mach number");
    assert_eq!(t(Analysis::Stability), "Angle of attack · °");
    assert_eq!(t(Analysis::Flutter), "Time · s");
    assert!(t(Analysis::Dispersion).starts_with("Apogee altitude · "), "{}", t(Analysis::Dispersion));
}
