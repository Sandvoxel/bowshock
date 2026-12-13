use super::*;
use bowshock_app_core::aero::Data;
use bowshock_app_core::document::Document;
use bowshock_model::Rocket;

fn example() -> (State, Ctx, ConfigId, ConfigId) {
    let mut rocket = Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
    let active = rocket.active_config_id();
    rocket.rename_configuration(active, "Powered");
    let coast = rocket.add_configuration("Unpowered");
    let mut ctx = Ctx::new();
    ctx.doc = Document::new(rocket);
    (State::new(), ctx, active, coast)
}

fn press(state: &mut State, ctx: &mut Ctx, message: Message) {
    drop(state.update(message, ctx));
    drop(state.refresh(ctx));
}

fn complete(state: &mut State, ctx: &mut Ctx, key: Key, comparison: bool) -> Arc<aero::Output> {
    let (jobs, _) = aero::jobs(ctx.doc.rocket(), ctx.physics.motors(), key.phase).unwrap();
    let out = Arc::new(aero::compute(&aero::Request {
        analysis: key.analysis,
        method: key.method,
        conditions: key.conditions,
        jobs,
        bands: ctx.doc.rocket().stability_bands(),
        #[cfg(feature = "cfd")]
        cfd: None,
        #[cfg(feature = "cfd")]
        drag_tables: Vec::new(),
    }));
    press(state, ctx, if comparison { Message::CompareDone(key, Some(out.clone())) } else { Message::Done(key, Some(out.clone())) });
    out
}

#[test]
fn solo_uses_the_same_configuration_for_plot_cursor_readout_table_and_comparison() {
    let (mut state, mut ctx, active, coast) = example();
    press(&mut state, &mut ctx, Message::CompareWith(Method::Barrowman));
    let main_key = state.wanted.clone().unwrap();
    let cmp_key = state.wanted_cmp.clone().unwrap();
    let main = complete(&mut state, &mut ctx, main_key, false);
    let comparison = complete(&mut state, &mut ctx, cmp_key, true);
    let powered_mach = state.plot.hover_x();
    assert_eq!(state.shown_run().unwrap().id, active);
    press(&mut state, &mut ctx, Message::SoloConfig(coast));

    assert_eq!(state.shown_run().unwrap().id, coast);
    assert_eq!(state.plot.hover_x(), Some(readout::default_cursor(&main, coast)));
    assert_ne!(state.plot.hover_x(), powered_mach);
    assert!(state.readout.as_ref().unwrap().sections.iter().any(|s| s.title.contains("Unpowered")));
    assert!(state.readout.as_ref().unwrap().sections.iter().flat_map(|s| &s.rows).all(|r| r.label != "Powered"));
    let curves = &state.built.as_ref().unwrap().group.panels[0].series;
    assert!(curves.iter().any(|s| s.name == "Unpowered"));
    assert!(curves.iter().all(|s| s.name != "Powered"));
    let other = state.overlay.as_ref().unwrap();
    let Data::Mach(points) = &comparison.runs.iter().find(|r| r.id == coast).unwrap().data else { panic!("expected a Mach sweep") };
    assert_eq!(other.mach[0].margin, Some(points[0].margin_cal));
    assert!(state.readout.as_ref().unwrap().sections.iter().any(|s| s.title == "Compare · Barrowman"));

    press(&mut state, &mut ctx, Message::Table(true));
    let table = state.table.as_ref().unwrap();
    assert!(!table.rows.is_empty());
    assert!(table.csv().lines().skip(1).all(|line| line.starts_with("Unpowered,")));
    assert_eq!(state.csv_blocker(), None);
    press(&mut state, &mut ctx, Message::SoloConfig(coast));
    assert!(state.table.as_ref().unwrap().rows.iter().any(|r| r[0] == "Powered"));
}

#[test]
fn method_swap_never_pairs_results_from_different_requests_or_exports_the_stale_table() {
    let (mut state, mut ctx, _, _) = example();
    press(&mut state, &mut ctx, Message::CompareWith(Method::Barrowman));
    let main_key = state.wanted.clone().unwrap();
    let cmp_key = state.wanted_cmp.clone().unwrap();
    complete(&mut state, &mut ctx, main_key, false);
    let old_comparison = complete(&mut state, &mut ctx, cmp_key.clone(), true);
    assert_eq!(state.overlay.as_ref().unwrap().label, "Barrowman");
    let old_table = state.table.as_ref().unwrap().csv();

    press(&mut state, &mut ctx, Message::Method(Method::Barrowman));
    assert_eq!(state.compare, Some(Comparison::Method(Method::Extended)));
    assert!(!state.output_is_current());
    assert_eq!(state.output().unwrap().method, Method::Extended);
    assert_eq!(state.table.as_ref().unwrap().csv(), old_table);
    assert!(state.csv_blocker().is_some());
    assert!(state.overlay.is_none());
    press(&mut state, &mut ctx, Message::CompareDone(cmp_key, Some(old_comparison)));
    assert!(state.overlay.is_none());

    let comparison = state.wanted_cmp.clone().unwrap();
    complete(&mut state, &mut ctx, comparison, true);
    assert!(state.overlay.is_none(), "the new comparison alone cannot be plotted against the previous result");
    let main = state.wanted.clone().unwrap();
    complete(&mut state, &mut ctx, main, false);
    assert_eq!(state.output().unwrap().method, Method::Barrowman);
    assert_eq!(state.overlay.as_ref().unwrap().label, "Extended");
    assert!(state.readout.as_ref().unwrap().sections.iter().any(|s| s.title == "Compare · Extended"));
    assert_ne!(state.table.as_ref().unwrap().csv(), old_table);
    assert_eq!(state.csv_blocker(), None);
}

#[test]
fn soloing_flutter_without_a_trace_does_not_display_another_configurations_trace() {
    let (mut state, mut ctx, active, coast) = example();
    press(&mut state, &mut ctx, Message::Select(Analysis::Flutter));
    let key = state.wanted.clone().unwrap();
    complete(&mut state, &mut ctx, key, false);
    let built = state.built.as_ref().unwrap();
    assert!(built.group.panels.iter().all(|p| !p.series.is_empty()));
    assert!(built.legend.runs.iter().any(|r| r.id == active && !r.no_data));
    assert!(built.legend.runs.iter().any(|r| r.id == coast && r.no_data));

    press(&mut state, &mut ctx, Message::SoloConfig(coast));
    assert!(state.built.as_ref().unwrap().group.panels.iter().all(|p| p.series.is_empty()));
    assert_eq!(state.shown_run().unwrap().id, coast);
    let section = &state.readout.as_ref().unwrap().sections[0];
    assert_eq!(section.summary, "No data");
    assert!(section.title.contains("Unpowered"));
    assert!(state.table.as_ref().unwrap().rows.is_empty());
    assert_eq!(state.csv_blocker(), Some("No data to export"));
}

#[test]
fn motor_replacement_and_reloading_the_document_invalidate_the_export() {
    let (mut state, mut ctx, _, _) = example();
    press(&mut state, &mut ctx, Message::Ignore);
    let before = state.wanted.clone().unwrap();
    let old = complete(&mut state, &mut ctx, before, false);
    let mut motor = ctx.physics.motors().find("H128W").unwrap().clone();
    motor.total_mass += 0.05;
    let _ = ctx.physics.add_downloaded(motor);
    drop(state.refresh(&ctx));
    assert_eq!(state.shown_run().unwrap().cg_liftoff, old.runs[0].cg_liftoff);
    assert!(state.csv_blocker().is_some());

    let refreshed = state.wanted.clone().unwrap();
    let current = complete(&mut state, &mut ctx, refreshed.clone(), false);
    assert_ne!(current.runs[0].cg_liftoff, old.runs[0].cg_liftoff);
    assert_eq!(state.csv_blocker(), None);

    ctx.doc = Document::new(ctx.doc.rocket().clone());
    ctx.loaded();
    drop(state.refresh(&ctx));
    press(&mut state, &mut ctx, Message::Done(refreshed, Some(current)));
    assert!(state.output().is_none());
    assert!(state.csv_blocker().is_some());
}

#[test]
fn invalid_mach_drafts_are_preserved_and_only_the_visible_fields_commit() {
    let (mut state, mut ctx, _, _) = example();
    let applied_range = state.cond.mach;
    let initial_fixed = state.cond.mach_fixed;
    let send = |state: &mut State, ctx: &mut Ctx, message| drop(state.update(message, ctx));
    send(&mut state, &mut ctx, Message::MachText(MachField::Low, "abc".into()));
    send(&mut state, &mut ctx, Message::MachCommit);
    assert_eq!(state.cond.mach, applied_range);
    assert_eq!(state.mach_text[0], "abc");
    assert_eq!(state.mach_error(), Some("Enter two Mach numbers from 0.01 to 8."));

    send(&mut state, &mut ctx, Message::Select(Analysis::Stability));
    send(&mut state, &mut ctx, Message::MachText(MachField::Fixed, "NaN".into()));
    send(&mut state, &mut ctx, Message::MachCommit);
    assert_eq!(state.cond.mach_fixed, initial_fixed);
    assert_eq!(state.mach_text[2], "NaN");
    assert!(state.mach_error().is_some());
    send(&mut state, &mut ctx, Message::MachText(MachField::Fixed, "0.45".into()));
    send(&mut state, &mut ctx, Message::MachCommit);
    assert_eq!(state.cond.mach_fixed, 0.45);
    assert!(!state.mach_dirty());

    send(&mut state, &mut ctx, Message::Select(Analysis::Aerodynamics));
    assert_eq!(state.mach_text[0], "abc");
    assert!(state.mach_error().is_some());
    send(&mut state, &mut ctx, Message::MachText(MachField::Low, "0.2".into()));
    send(&mut state, &mut ctx, Message::MachText(MachField::High, "0.15".into()));
    send(&mut state, &mut ctx, Message::MachCommit);
    assert_eq!(state.cond.mach, applied_range);
    assert!(state.mach_error().is_some());
    send(&mut state, &mut ctx, Message::MachText(MachField::Low, "0.15".into()));
    send(&mut state, &mut ctx, Message::MachText(MachField::High, "0.2".into()));
    send(&mut state, &mut ctx, Message::MachCommit);
    assert_eq!(state.cond.mach, (0.15, 0.2));
    assert_eq!(state.mach_error(), None);
    assert!(!state.mach_dirty());
}
