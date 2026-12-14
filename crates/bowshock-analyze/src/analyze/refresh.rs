//! Starting computations for what is wanted and rebuilding the plots, table and readout from the results.

use std::sync::Arc;

use super::{accordion_key, overlay, plots, readout, supports_comparison, BuiltKey, Comparison, Key, Message, State};
use bowshock_app_core::aero::{self, Analysis, Method};
use bowshock_app_core::checks::Id;
use bowshock_app_core::{worker, Action, Ctx};
use bowshock_model::ConfigId;
use bowshock_ui::widgets::accordion;
use iced::Task;

impl State {
    /// Called by the app after every message while Analyze is showing: starts a computation when what is wanted changed and
    /// brings the plots and table up to date. The returned task carries the result back as [`Message::Done`].
    pub fn refresh(&mut self, ctx: &Ctx) -> Task<Action<Message>> {
        #[cfg(feature = "cfd")]
        if !ctx.cfd_enabled() {
            self.drop_cfd();
        }
        if self.analysis == Analysis::Optimize {
            // The optimiser owns its state and worker: nothing to compute for the plots.
            self.optimize.sync(ctx);
            return Task::none();
        }
        let phase = ctx.physics.phase();
        #[cfg(feature = "cfd")]
        let (mut task, cfd) = (self.refresh_cfd(ctx, phase), self.cfd_inputs(ctx, phase));
        #[cfg(not(feature = "cfd"))]
        let mut task = Task::none();
        #[cfg(feature = "cfd")]
        let method = if self.method == Method::CfdTable && cfd.none { self.base_method } else { self.method };
        #[cfg(not(feature = "cfd"))]
        let method = self.method;
        let method = if self.analysis == Analysis::Altitude { Method::Extended } else { method };
        let rocket = ctx.doc.rocket();
        let active = if self.analysis == Analysis::Dispersion {
            ctx.selected_flight.or_else(|| rocket.flights().first().map(|f| f.id)).unwrap_or(0)
        } else {
            rocket.active_config_id()
        };
        let flights = if self.analysis == Analysis::Dispersion { rocket.flights().to_vec() } else { Vec::new() };
        let key = Key {
            document: ctx.load_ticket,
            revision: ctx.doc.revision(),
            motors: ctx.physics.motor_revision(),
            active,
            phase,
            analysis: self.analysis,
            method,
            conditions: self.conditions(ctx),
            flights,
            serial: self.serial,
            #[cfg(feature = "cfd")]
            cfd: if method == Method::CfdTable { cfd.stamp() } else { None },
            #[cfg(feature = "cfd")]
            stage_tables: if method == Method::CfdTable { cfd.stage_stamp.clone() } else { Vec::new() },
        };
        if self.wanted.as_ref().is_some_and(|previous| previous.document != key.document) {
            self.done = None;
            self.hidden_configs.clear();
            self.hidden_flights.clear();
            self.plot = bowshock_ui::widgets::plot::PlotState::new((0.0, 1.0));
        } else if self.wanted.as_ref().is_some_and(|previous| previous.revision != key.revision) {
            let configs = rocket.configurations();
            self.hidden_configs.retain(|id| configs.iter().any(|c| c.id == *id));
            if configs.len() <= 1 || configs.iter().all(|c| self.hidden_configs.contains(&c.id)) {
                self.hidden_configs.clear();
            }
            let doc_flights = rocket.flights();
            self.hidden_flights.retain(|id| doc_flights.iter().any(|f| f.id == *id));
            if doc_flights.len() <= 1 || doc_flights.iter().all(|f| self.hidden_flights.contains(&f.id)) {
                self.hidden_flights.clear();
            }
        }
        let compare_key = match self.compare {
            Some(Comparison::Method(m)) if m != key.method && supports_comparison(key.analysis) => {
                #[cfg(feature = "cfd")]
                let ready = m != Method::CfdTable || !cfd.none;
                #[cfg(not(feature = "cfd"))]
                let ready = true;
                ready.then(|| Key {
                    method: m,
                    #[cfg(feature = "cfd")]
                    cfd: if m == Method::CfdTable { cfd.stamp() } else { None },
                    #[cfg(feature = "cfd")]
                    stage_tables: if m == Method::CfdTable { cfd.stage_stamp.clone() } else { Vec::new() },
                    ..key.clone()
                })
            }
            _ => None,
        };
        if self.wanted_cmp != compare_key {
            self.wanted_cmp = compare_key;
            self.compare_out = None;
            if let Some(ckey) = self.wanted_cmp.as_ref() {
                let built = if ckey.analysis == Analysis::Dispersion {
                    aero::flight_jobs(ctx.doc.rocket(), ctx.physics.motors(), ckey.phase)
                } else {
                    aero::jobs(ctx.doc.rocket(), ctx.physics.motors(), ckey.phase)
                };
                if let Ok((jobs, _)) = built {
                    let m = ckey.method;
                    let request = aero::Request {
                        analysis: ckey.analysis,
                        method: m,
                        conditions: ckey.conditions,
                        jobs,
                        bands: ctx.doc.rocket().stability_bands(),
                        #[cfg(feature = "cfd")]
                        cfd: if m == Method::CfdTable { cfd.table.clone() } else { None },
                        #[cfg(feature = "cfd")]
                        drag_tables: if m == Method::CfdTable && ckey.analysis == Analysis::Dispersion { cfd.stage_tables.clone() } else { Vec::new() },
                    };
                    task = Task::batch([task, spawn(request, ckey.clone(), true)]);
                }
            }
        }
        if self.wanted.as_ref() != Some(&key) {
            self.wanted = Some(key.clone());
            let built = if key.analysis == Analysis::Dispersion {
                aero::flight_jobs(ctx.doc.rocket(), ctx.physics.motors(), key.phase)
            } else {
                aero::jobs(ctx.doc.rocket(), ctx.physics.motors(), key.phase)
            };
            match built {
                Ok((jobs, left)) => {
                    self.error = None;
                    self.pending = Some(left);
                    let request = aero::Request {
                        analysis: key.analysis,
                        method: key.method,
                        conditions: key.conditions,
                        jobs,
                        bands: ctx.doc.rocket().stability_bands(),
                        #[cfg(feature = "cfd")]
                        cfd: if key.method == Method::CfdTable { cfd.table } else { None },
                        #[cfg(feature = "cfd")]
                        drag_tables: if key.method == Method::CfdTable && key.analysis == Analysis::Dispersion { cfd.stage_tables.clone() } else { Vec::new() },
                    };
                    task = Task::batch([task, spawn(request, key, false)]);
                }
                Err(e) => {
                    log::warn!(target: "bowshock::analyze", "analysis={} method={} err={e:?}", key.analysis.name(), key.method.name());
                    self.error = Some(e);
                    self.pending = None;
                    self.done = None;
                    self.built = None;
                    self.built_for = None;
                }
            }
        }
        #[cfg(feature = "cfd")]
        self.sync_flow();
        self.sync_view(ctx);
        task
    }

    /// The conditions a computation is asked for: the screen's, and for the Altitude analysis the launch site of the selected flight (else the first one), so that
    /// editing the site on the Simulate screen redraws the curves. Other analyses do not depend on it.
    fn conditions(&self, ctx: &Ctx) -> aero::Conditions {
        let mut cond = self.cond;
        if self.analysis == Analysis::Altitude {
            let rocket = ctx.doc.rocket();
            let flight = ctx.selected_flight.and_then(|id| rocket.flights().iter().find(|d| d.id == id)).or_else(|| rocket.flights().first());
            cond.site = flight.map(|d| (d.conditions.site_altitude, d.conditions.temperature));
        }
        cond
    }

    fn sync_view(&mut self, ctx: &Ctx) {
        let Some(done) = self.done.as_ref().filter(|d| d.key.analysis == self.analysis) else {
            self.readout = None;
            return;
        };
        let out = &done.out;
        let active = readout::active_run(out, done.key.active).map_or(done.key.active, |r| r.id);
        let active_hidden = if self.analysis == Analysis::Dispersion { &mut self.hidden_flights } else { &mut self.hidden_configs };
        if out.runs.len() <= 1 || out.runs.iter().all(|r| active_hidden.contains(&r.id)) {
            active_hidden.clear();
        }
        let mut hidden: Vec<ConfigId> = out.runs.iter().map(|r| r.id).filter(|id| self.active_hidden().contains(id)).collect();
        hidden.sort_unstable();
        let selected = readout::primary_run(out, active, self.active_hidden()).map_or(active, |r| r.id);
        let comparison = match &self.compare {
            Some(Comparison::File { .. }) if selected == active && supports_comparison(out.analysis) => self.compare.as_ref(),
            Some(Comparison::Method(m))
                if self.output_is_current()
                    && self
                        .compare_out
                        .as_ref()
                        .is_some_and(|d| Some(&d.key) == self.wanted_cmp.as_ref() && d.key.method == *m && d.out.runs.iter().any(|r| r.id == selected)) =>
            {
                self.compare.as_ref()
            }
            _ => None,
        };
        let flutter_min = ctx.effective_checks().on(Id::Flutter).then(|| ctx.effective_checks().flutter_min());
        let stamp = BuiltKey {
            generation: self.generation,
            units: ctx.units,
            compare_rev: comparison.map(|_| self.compare_rev),
            show_cpcg: self.show_cpcg,
            flutter_min: flutter_min.map(f64::to_bits),
            hidden,
        };
        if self.built_for.as_ref() != Some(&stamp) {
            self.overlay = match comparison {
                Some(Comparison::File { data, .. }) => Some(data.overlay(out.conditions.alpha, out.conditions.mach_fixed)),
                Some(Comparison::Method(_)) => self.compare_out.as_ref().and_then(|d| overlay::Overlay::from_output(&d.out, selected, d.out.method.name())),
                None => None,
            };
            let built = plots::build(out, ctx.units, self.overlay.as_ref(), active, self.show_cpcg, flutter_min, self.active_hidden());
            self.plot.set_full(built.group.x_extent());
            if self.built_for.as_ref().is_none_or(|old| old.generation != stamp.generation || old.units != stamp.units || old.hidden != stamp.hidden) {
                let hidden_set = self.active_hidden();
                let visible: Vec<&aero::Run> = out.runs.iter().filter(|r| !hidden_set.contains(&r.id)).collect();
                let table = if visible.len() == 1 {
                    out.table(ctx.units, Some(visible[0].id))
                } else if stamp.hidden.is_empty() {
                    out.table(ctx.units, None)
                } else {
                    let mut t = out.table(ctx.units, None);
                    t.rows.retain(|row| row.first().is_some_and(|name| visible.iter().any(|r| r.name == *name)));
                    t
                };
                self.table = Some(table);
            }
            self.built = Some(built);
            self.built_for = Some(stamp);
        }
        let Some(built) = self.built.as_ref() else {
            self.readout = None;
            return;
        };
        // The crosshair starts at the cursor's default (the flight's maximum Mach) and returns there when the pointer leaves.
        let previous = self.default_x;
        let has_data = built.legend.runs.iter().any(|r| r.id == selected && !r.no_data);
        let scale = built.scale;
        self.default_x = (has_data && out.analysis != Analysis::Dispersion).then(|| readout::default_cursor(out, selected) / scale.x_si);
        if self.plot.hover_x().is_none() || self.plot.hover_x() == previous {
            self.plot.set_hover(self.default_x);
        }
        // The right panel's rows at the crosshair, and the comparison's beside them.
        let hover = self.plot.hover_x().map(|x| scale.to_si(x));
        let mut readout = readout::readout(out, hover, selected, ctx.units, self.show_cpcg, flutter_min, self.active_hidden());
        readout.sections.extend(self.overlay.as_ref().and_then(|o| readout::compare_section(out, o, hover, selected, ctx.units)));
        // What was open is gone (the comparison ended, another configuration's sections): the first section opens.
        let key = accordion_key(self.analysis);
        let first = readout.sections.first().map(|s| s.id);
        if self.accordion.open(key, first).is_some_and(|id| !readout.sections.iter().any(|s| s.id == id)) {
            self.accordion.update(accordion::Message::Set { key, open: first });
        }
        self.readout = Some(readout);
    }
}

/// Runs `request` on its own thread and delivers the result as [`Message::Done`] (or [`Message::CompareDone`] when `compare`).
fn spawn(request: aero::Request, key: Key, compare: bool) -> Task<Action<Message>> {
    worker::perform(
        move || Arc::new(aero::compute(&request)),
        move |out| {
            let key = key.clone();
            Action::Own(if compare { Message::CompareDone(key, out) } else { Message::Done(key, out) })
        },
    )
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    sorted[(((sorted.len() - 1) as f64 * p).round() as usize).min(sorted.len() - 1)]
}

pub(super) fn log_analysis_done(active: ConfigId, out: &aero::Output) {
    let (dt_ms, configs, method) = (out.elapsed.as_secs_f64() * 1000.0, out.runs.len(), out.method.name());
    match out.analysis {
        Analysis::Aerodynamics | Analysis::Stability => {
            let (mut lo, mut hi, mut peak_cd) = (f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
            let mut push = |m: f64, cd: f64| {
                lo = lo.min(m);
                hi = hi.max(m);
                peak_cd = peak_cd.max(cd);
            };
            for r in &out.runs {
                match &r.data {
                    aero::Data::Mach(pts) => pts.iter().for_each(|p| push(p.margin_cal, p.drag.total)),
                    aero::Data::Alpha(pts) => pts.iter().for_each(|p| push(p.margin_cal, p.drag.total)),
                    _ => {}
                }
            }
            if out.analysis == Analysis::Aerodynamics {
                log::info!(target: "bowshock::analyze", "analysis=Aerodynamics method={method} configs={configs} mach={:.2}..{:.2} margin={lo:.2}..{hi:.2}cal peak_cd={peak_cd:.3} dt_ms={dt_ms:.1}", out.conditions.mach.0, out.conditions.mach.1);
            } else {
                log::info!(target: "bowshock::analyze", "analysis=Stability method={method} configs={configs} mach={:.2} alpha=0..{:.0}deg margin={lo:.2}..{hi:.2}cal peak_cd={peak_cd:.3} dt_ms={dt_ms:.1}", out.conditions.mach_fixed, out.conditions.alpha_max.to_degrees());
            }
        }
        Analysis::Flutter => {
            let worst = out
                .runs
                .iter()
                .filter_map(|r| match &r.data {
                    aero::Data::Flutter(Some(fa)) => Some(fa),
                    _ => None,
                })
                .min_by(|a, b| a.min_margin().total_cmp(&b.min_margin()));
            if let Some(fa) = worst {
                let (margin, pt, fin) = (fa.min_margin(), fa.trace.worst(), &fa.governing().name);
                let level = if margin < 1.0 { log::Level::Warn } else { log::Level::Info };
                log::log!(target: "bowshock::analyze", level, "analysis=Flutter configs={configs} min_margin={margin:.2}x fin={fin:?} speed={:.1}m/s mach={:.2} dt_ms={dt_ms:.1}", pt.speed, pt.mach);
            } else {
                log::info!(target: "bowshock::analyze", "analysis=Flutter configs={configs} fins=none dt_ms={dt_ms:.1}");
            }
        }
        Analysis::Dispersion => {
            let scatter = out.runs.iter().find(|r| r.id == active).or_else(|| out.runs.first()).and_then(|r| match &r.data {
                aero::Data::Dispersion(Some(s)) => Some(s),
                _ => None,
            });
            if let Some(sc) = scatter {
                let mut apogees: Vec<f64> = sc.apogees.iter().copied().filter(|x| x.is_finite()).collect();
                apogees.sort_by(f64::total_cmp);
                let [mx, my] = sc.stats.landing_mean;
                let mut radii: Vec<f64> = sc.landings.iter().map(|l| (l[0] - mx).hypot(l[1] - my)).filter(|x| x.is_finite()).collect();
                radii.sort_by(f64::total_cmp);
                log::info!(target: "bowshock::analyze", "analysis=Dispersion method={method} flights={configs} runs={} apogee_p10={:.0}m apogee_p50={:.0}m apogee_p90={:.0}m r90={:.0}m dt_ms={dt_ms:.1}", sc.apogees.len(), percentile(&apogees, 0.10), percentile(&apogees, 0.50), percentile(&apogees, 0.90), percentile(&radii, 0.90));
            } else {
                log::info!(target: "bowshock::analyze", "analysis=Dispersion method={method} configs={configs} runs=0 dt_ms={dt_ms:.1}");
            }
        }
        Analysis::Drag | Analysis::Altitude => {
            let (mut peak_cd, mut curves) = (f64::NEG_INFINITY, 0usize);
            for r in &out.runs {
                match &r.data {
                    aero::Data::Mach(pts) => {
                        curves += 1;
                        pts.iter().for_each(|p| peak_cd = peak_cd.max(p.drag.total));
                    }
                    aero::Data::Altitude(cs) => {
                        curves += cs.len();
                        for c in cs {
                            c.points.iter().for_each(|p| peak_cd = peak_cd.max(p.drag.total));
                            if let Some(on) = &c.cd_power_on {
                                on.iter().for_each(|&cd| peak_cd = peak_cd.max(cd));
                            }
                        }
                    }
                    _ => {}
                }
            }
            log::info!(target: "bowshock::analyze", "analysis={} method={method} configs={configs} curves={curves} mach={:.2}..{:.2} peak_cd={peak_cd:.3} dt_ms={dt_ms:.1}", out.analysis.name(), out.conditions.mach.0, out.conditions.mach.1);
        }
        Analysis::Optimize => log::info!(target: "bowshock::analyze", "analysis=Optimize configs={configs} dt_ms={dt_ms:.1}"),
    }
}
