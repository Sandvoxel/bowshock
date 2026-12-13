//! Starting computations for what is wanted and rebuilding the plots, table and readout from the results.

use std::sync::Arc;

use super::{accordion_key, overlay, plots, readout, supports_comparison, BuiltKey, Comparison, Key, Message, State};
use bowshock_app_core::aero::{self, Analysis, Method};
use bowshock_app_core::checks::Id;
use bowshock_app_core::{worker, Action, Ctx};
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
        let key = Key {
            document: ctx.load_ticket,
            revision: ctx.doc.revision(),
            motors: ctx.physics.motor_revision(),
            active: ctx.doc.rocket().active_config_id(),
            phase,
            analysis: self.analysis,
            method,
            conditions: self.conditions(ctx),
            serial: self.serial,
            #[cfg(feature = "cfd")]
            cfd: if method == Method::CfdTable { cfd.stamp() } else { None },
            #[cfg(feature = "cfd")]
            stage_tables: if method == Method::CfdTable { cfd.stage_stamp.clone() } else { Vec::new() },
        };
        if self.wanted.as_ref().is_some_and(|previous| previous.document != key.document) {
            self.done = None;
            self.solo_config = None;
            self.plot = bowshock_ui::widgets::plot::PlotState::new((0.0, 1.0));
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
                if let Ok((jobs, _)) = aero::jobs(ctx.doc.rocket(), ctx.physics.motors(), ckey.phase) {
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
            match aero::jobs(ctx.doc.rocket(), ctx.physics.motors(), key.phase) {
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
        if self.solo_config.is_some_and(|id| out.runs.len() <= 1 || !out.runs.iter().any(|r| r.id == id)) {
            self.solo_config = None;
        }
        let selected = self.solo_config.unwrap_or(active);
        let comparison = match &self.compare {
            Some(Comparison::File { .. }) if self.solo_config.is_none() && supports_comparison(out.analysis) => self.compare.as_ref(),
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
            solo: self.solo_config,
        };
        if self.built_for != Some(stamp) {
            self.overlay = match comparison {
                Some(Comparison::File { data, .. }) => Some(data.overlay(out.conditions.alpha, out.conditions.mach_fixed)),
                Some(Comparison::Method(_)) => self.compare_out.as_ref().and_then(|d| overlay::Overlay::from_output(&d.out, selected, d.out.method.name())),
                None => None,
            };
            let built = plots::build(out, ctx.units, self.overlay.as_ref(), active, self.show_cpcg, flutter_min, self.solo_config);
            self.plot.set_full(built.group.x_extent());
            if self.built_for.is_none_or(|old| old.generation != stamp.generation || old.units != stamp.units || old.solo != stamp.solo) {
                self.table = Some(out.table(ctx.units, self.solo_config));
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
        let mut readout = readout::readout(out, hover, selected, ctx.units, self.show_cpcg, flutter_min, self.solo_config.is_some());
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
