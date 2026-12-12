//! Starting computations for what is wanted and rebuilding the plots, table and readout from the results.

use std::sync::Arc;

use super::{accordion_key, has_method, overlay, plots, readout, BuiltKey, Comparison, Key, Message, State};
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
            revision: ctx.doc.revision(),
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
        if let Some(Comparison::Method(m)) = self.compare {
            let wants = has_method(key.analysis, ctx.cfd_enabled());
            // Comparing with the CFD table needs one to compare with.
            #[cfg(feature = "cfd")]
            let ready = m != Method::CfdTable || !cfd.none;
            #[cfg(not(feature = "cfd"))]
            let ready = true;
            let ckey = Key {
                method: m,
                #[cfg(feature = "cfd")]
                cfd: if m == Method::CfdTable { cfd.stamp() } else { None },
                #[cfg(feature = "cfd")]
                stage_tables: if m == Method::CfdTable { cfd.stage_stamp.clone() } else { Vec::new() },
                ..key.clone()
            };
            if wants && ready && self.wanted_cmp.as_ref() != Some(&ckey) {
                self.wanted_cmp = Some(ckey.clone());
                if let Ok((jobs, _)) = aero::jobs(ctx.doc.rocket(), ctx.physics.motors(), ckey.phase) {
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
                    task = Task::batch([task, spawn(request, ckey, true)]);
                }
            } else if wants && !ready && self.wanted_cmp.take().is_some() {
                self.compare_out = None;
                self.compare_rev += 1;
            }
        }
        if self.wanted.as_ref() != Some(&key) {
            self.wanted = Some(key.clone());
            match aero::jobs(ctx.doc.rocket(), ctx.physics.motors(), key.phase) {
                Ok((jobs, left)) => {
                    self.error = None;
                    self.omitted = left.over_limit;
                    self.skipped_note = left.skipped_note();
                    self.pending = true;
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
                    self.error = Some(e);
                    self.pending = false;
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
        let Some(out) = self.done.clone() else {
            self.readout = None;
            return;
        };
        let active = ctx.doc.rocket().active_config_id();
        if self.solo_config.is_some_and(|id| out.runs.len() <= 1 || !out.runs.iter().any(|r| r.id == id)) {
            self.solo_config = None;
        }
        let flutter_min = ctx.effective_checks().on(Id::Flutter).then(|| ctx.effective_checks().flutter_min());
        let stamp = BuiltKey {
            generation: self.generation,
            units: ctx.units,
            compare_rev: self.compare_rev,
            show_cpcg: self.show_cpcg,
            flutter_min: flutter_min.map(f64::to_bits),
            active,
            solo: self.solo_config,
        };
        if self.built_for != Some(stamp) {
            self.overlay = match &self.compare {
                Some(Comparison::File { data, .. }) => Some(data.overlay(out.conditions.alpha, out.conditions.mach_fixed)),
                Some(Comparison::Method(m)) => {
                    self.compare_out.as_ref().filter(|c| c.analysis == out.analysis).and_then(|c| overlay::Overlay::from_output(c, active, m.name()))
                }
                None => None,
            };
            let built = plots::build(&out, ctx.units, self.overlay.as_ref(), active, self.show_cpcg, flutter_min, self.solo_config);
            self.plot.set_full(built.group.x_extent());
            self.table = Some(out.table(ctx.units));
            self.built = Some(built);
            self.built_for = Some(stamp);
        }
        let (Some(scale), true) = (self.built.as_ref().map(|b| b.scale), out.analysis == self.analysis) else {
            self.readout = None;
            return;
        };
        // The crosshair starts at the cursor's default (the flight's maximum Mach) and returns there when the pointer leaves.
        let active = ctx.doc.rocket().active_config_id();
        let previous = self.default_x;
        self.default_x = (out.analysis != Analysis::Dispersion).then(|| readout::default_cursor(&out, active) / scale.x_si);
        if self.plot.hover_x().is_none() || self.plot.hover_x() == previous {
            self.plot.set_hover(self.default_x);
        }
        // The right panel's rows at the crosshair, and the comparison's beside them.
        let hover = self.plot.hover_x().map(|x| scale.to_si(x));
        let mut readout = readout::readout(&out, hover, active, ctx.units, self.show_cpcg, flutter_min);
        readout.sections.extend(self.overlay.as_ref().and_then(|o| readout::compare_section(&out, o, hover, active, ctx.units)));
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
