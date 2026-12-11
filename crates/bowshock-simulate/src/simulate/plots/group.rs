//! The linked plots of a layout for the flights on show, and the events strip beneath them.

use bowshock_sim::{Branch, EventKind};

use crate::simulate::channels::{self, Channel};
use bowshock_model::PlotLayout;
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::plot::{
    EventMark, EventRole, HLine, LabelAt, LegendItem, LineStyle, Panel, PanelEditor, PlotGroup, RightAxis, Series, SeriesColor, StripRow,
};

use super::curves::{apogee_time, burnout_time, crossings, dashed_if_solid, monotone_runs, phase_key, plot_curve, span, x_at};
use super::{events, phase_bars, phases, x_axis, x_source, Entry};

/// The line style of the first, second, third and fourth source of a plot: the flight is the colour, the source is the style.
const STYLES: [LineStyle; 4] = [LineStyle::Solid, LineStyle::Dashed, LineStyle::Dotted, LineStyle::DashDot];

/// The linked plots of `layout` for `entries` (one flight, or several overlaid) in `system`'s units, `None` without entries. Events,
/// phases and timeline are the entry at `reference`'s; `dropped` adds each dropped stage as a dashed line and a strip row.
pub fn group_with(entries: &[Entry], reference: usize, system: UnitSystem, layout: &PlotLayout, min_margin: f64, dropped: bool) -> Option<PlotGroup> {
    let reference = entries.get(reference).or(entries.first())?;
    let compare = entries.len() > 1;
    // Ticked flights carry their slot colour even alone; a lone `Ink` entry is drawn in the sources' own colours.
    let by_flight = compare || entries.iter().any(|e| e.color != SeriesColor::Ink);
    let count = layout.panels.len();
    let x_source = x_source(layout);
    let x_unit = x_source.map(|c| c.unit(system));
    let x_of = x_source.zip(x_unit.as_ref());
    // Against anything but time a curve may double back: it is drawn as the pieces of [`monotone_runs`], and events sit at the
    // reference flight's x.
    let mut group = PlotGroup::new(x_axis(layout, system));
    for (index, def) in layout.panels.iter().enumerate() {
        let mut sources: Vec<&Channel> = def.sources.iter().filter_map(|key| channels::find(key)).collect();
        let mut right: Vec<&Channel> = def.right.iter().filter_map(|key| channels::find(key)).collect();
        // A source equal to the x quantity is a straight line against itself: it is dropped, and a panel left empty by that is
        // not drawn rather than standing in some other quantity.
        if let Some(xc) = x_source {
            sources.retain(|c| c.key != xc.key);
            right.retain(|c| c.key != xc.key);
        }
        let Some(primary) = sources.first() else { continue };
        let multi = sources.len() > 1;
        let unit = primary.unit(system);
        let title = if multi { primary.dim.title() } else { primary.label };
        // The right axis's sources take the line styles after the left ones'.
        let right_styles = STYLES.iter().cycle().skip(sources.len()).copied();
        let legend_item =
            |c: &&Channel, style: LineStyle, text: String| LegendItem { style, color: if by_flight { SeriesColor::Muted } else { c.color }, text };
        let mut legend: Vec<LegendItem> = sources.iter().zip(STYLES).map(|(c, style)| legend_item(c, style, c.label.to_string())).collect();
        legend.extend(right.iter().zip(right_styles.clone()).map(|(c, style)| legend_item(c, style, format!("{} (right)", c.label))));
        let mut panel = Panel::new(title, unit.symbol).editable(PanelEditor {
            can_add: sources.len() < bowshock_model::MAX_PANEL_SOURCES,
            can_add_right: right.len() < bowshock_model::MAX_PANEL_SOURCES,
            can_up: index > 0,
            can_down: index + 1 < count,
            can_remove: count > 1,
            legend,
        });
        if primary.key == "altitude" {
            panel = panel.weight(1.2);
        }
        if sources.iter().all(|c| c.zero_based) {
            panel = panel.zero_based();
        }
        // The document's minimum static margin, dashed `ok` like Analyze's `MIN 1.0`.
        if sources.iter().any(|c| c.key == "stability_margin") {
            panel = panel.hline(HLine::dashed(min_margin, format!("Min {min_margin:.1}"), SeriesColor::Ok));
        }
        for e in entries {
            let samples = &e.run.result.trajectory.samples;
            let events = &e.run.result.trajectory.events;
            let (apogee, burnout) = (apogee_time(events), burnout_time(events));
            for (c, style) in sources.iter().zip(STYLES) {
                let name = match (compare, multi) {
                    (false, false) => c.label.to_string(),
                    (true, false) => e.name.to_string(),
                    (false, true) => c.label.to_string(),
                    (true, true) => format!("{} · {}", e.name, c.label),
                };
                let color = if by_flight { e.color } else { c.color };
                let Some((xc, xu)) = x_of else {
                    panel = panel.with(Series::new(name, c.series(samples, &unit)).color(color).style(style));
                    continue;
                };
                let curve = plot_curve(samples, (xc, xu), c, &unit);
                let runs = monotone_runs(&curve, burnout, apogee);
                let first_source = std::ptr::eq(*c, sources[0]);
                // Each phase is named once, on its widest piece (a parachute's wobble in Mach makes many short ones).
                let base = |p: &str| p.split(' ').next().unwrap_or("").to_string();
                let widest: Vec<Option<usize>> = runs
                    .iter()
                    .map(|r| {
                        let b = base(&r.phase);
                        runs.iter()
                            .enumerate()
                            .filter(|(_, o)| base(&o.phase) == b)
                            .max_by(|x, y| span(&x.1.points).total_cmp(&span(&y.1.points)))
                            .map(|(k, _)| k)
                    })
                    .collect();
                for (i, run) in runs.into_iter().enumerate() {
                    let style = if run.descent { dashed_if_solid(style) } else { style };
                    let name = format!("{name} · {}", run.phase);
                    let label = (widest[i] == Some(i)).then(|| base(&run.phase));
                    let series = Series::new(name, run.points).color(color).style(style);
                    panel =
                        panel.with(if let (false, true, Some(text)) = (compare, first_source, label) { series.label_as(text, LabelAt::End) } else { series });
                }
            }
        }
        // The key shares the title row with the legend, which a right axis brings: then the legend alone.
        if x_of.is_some() && !compare && sources.len() == 1 && right.is_empty() {
            if let Some(key) = phase_key(&panel) {
                panel = panel.key(key);
            }
        }
        // The second axis at the right: the flights' own lines of its sources (not the dropped stages), unlabelled.
        if let Some(first) = right.first() {
            let r_unit = first.unit(system);
            let r_title = if right.len() > 1 { first.dim.title() } else { first.label };
            let mut axis = RightAxis::new(r_title, r_unit.symbol);
            if right.iter().all(|c| c.zero_based) {
                axis = axis.zero_based();
            }
            for e in entries {
                let samples = &e.run.result.trajectory.samples;
                let events = &e.run.result.trajectory.events;
                let (apogee, burnout) = (apogee_time(events), burnout_time(events));
                for (c, style) in right.iter().zip(right_styles.clone()) {
                    let name = if compare { format!("{} · {}", e.name, c.label) } else { c.label.to_string() };
                    let color = if by_flight { e.color } else { c.color };
                    let Some((xc, xu)) = x_of else {
                        axis = axis.with(Series::new(name, c.series(samples, &r_unit)).color(color).style(style));
                        continue;
                    };
                    let curve = plot_curve(samples, (xc, xu), c, &r_unit);
                    for run in monotone_runs(&curve, burnout, apogee) {
                        let style = if run.descent { dashed_if_solid(style) } else { style };
                        axis = axis.with(Series::new(format!("{name} · {}", run.phase), run.points).color(color).style(style));
                    }
                }
            }
            panel = panel.right(axis);
        }
        // The dropped stages, after the flights' own lines (the key above names those only): the same sources, from the
        // separation to the landing, dashed where the source is solid.
        if dropped {
            for e in entries {
                for b in &e.run.result.branches {
                    let samples = &b.trajectory.samples;
                    let burnout = burnout_time(&b.trajectory.events);
                    let apogee = samples.iter().max_by(|x, y| x.altitude.total_cmp(&y.altitude)).map_or(f64::INFINITY, |s| s.t);
                    for (c, style) in sources.iter().zip(STYLES) {
                        let style = dashed_if_solid(style);
                        let name = match (compare, multi) {
                            (false, false) => b.name.clone(),
                            (true, false) => format!("{} · {}", e.name, b.name),
                            (false, true) => format!("{} · {}", b.name, c.label),
                            (true, true) => format!("{} · {} · {}", e.name, b.name, c.label),
                        };
                        let color = if by_flight { e.color } else { c.color };
                        // Named at its end, on the first source of a lone flight (a comparison names lines in its tooltip).
                        let named = !compare && std::ptr::eq(*c, sources[0]);
                        let Some((xc, xu)) = x_of else {
                            let series = Series::new(name, c.series(samples, &unit)).color(color).style(style);
                            panel = panel.with(if named { series.label_as(b.name.clone(), LabelAt::End) } else { series });
                            continue;
                        };
                        let curve = plot_curve(samples, (xc, xu), c, &unit);
                        let runs = monotone_runs(&curve, burnout, apogee);
                        let widest = runs.iter().enumerate().max_by(|x, y| span(&x.1.points).total_cmp(&span(&y.1.points))).map(|(k, _)| k);
                        for (i, run) in runs.into_iter().enumerate() {
                            let series = Series::new(format!("{name} · {}", run.phase), run.points).color(color).style(style);
                            panel = panel.with(if named && widest == Some(i) { series.label_as(b.name.clone(), LabelAt::End) } else { series });
                        }
                    }
                }
            }
        }
        group = group.panel(panel);
    }

    let samples = &reference.run.result.trajectory.samples;
    group.events = events(&reference.run.result);
    if compare || x_of.is_some() {
        group.events.retain(|m| m.label != "Landing");
    }
    if compare {
        group.events_note = Some(format!("Reference flight · {}", reference.name));
    }
    // What else is true at each event, for its hover tooltip: the altitude on a time-like axis, the time on every other, and both
    // against Mach or distance.
    if let Some(altitude) = channels::find("altitude") {
        let alt_unit = altitude.unit(system);
        for m in &mut group.events {
            let height = format!("{:.*} {}", alt_unit.decimals, x_at(samples, Some((altitude, &alt_unit)), m.x).max(0.0), alt_unit.symbol);
            let time = format!("{:.1} s", m.x);
            m.detail = Some(match x_source.map(|c| c.key) {
                None => height,
                Some("altitude") => time,
                Some(_) => format!("{time} · {height}"),
            });
        }
    }
    if x_of.is_some() {
        // An event is only marked where its x is reached once: a value the curve passes on the way up and again on the way down
        // (or twice in one coast) has no single place on the axis.
        let xs: Vec<f64> = samples.iter().map(|s| x_at(samples, x_of, s.t)).collect();
        group.events = std::mem::take(&mut group.events)
            .into_iter()
            .filter_map(|mut m| {
                m.x = x_at(samples, x_of, m.x);
                (crossings(&xs, m.x) <= 1).then_some(m)
            })
            .collect();
        return Some(group);
    }
    group.phases = phases(&reference.run.result);
    group.timeline = true;
    let mut end = 0.0_f64;
    for e in entries {
        end = end.max(e.run.result.trajectory.samples.last().map_or(0.0, |s| s.t));
        for b in e.run.result.branches.iter().filter(|_| dropped) {
            end = end.max(b.trajectory.samples.last().map_or(0.0, |s| s.t));
        }
    }
    group.x_range = (end > 0.0).then_some((0.0, end));
    // A row per dropped stage of every flight, by flight then stage, in its flight's colour (named by flight in a comparison).
    if dropped {
        for e in entries {
            let color = if by_flight { e.color } else { SeriesColor::Muted };
            let marks = events(&e.run.result);
            for b in &e.run.result.branches {
                let to = b.trajectory.samples.last().map_or(b.start, |s| s.t);
                let landing = b.trajectory.events.iter().find(|ev| ev.kind == EventKind::Landing).map_or(to, |ev| ev.t);
                group.rows.push(StripRow {
                    name: if compare { format!("{} · {}", e.name, b.name) } else { b.name.clone() },
                    from: b.start,
                    to,
                    color,
                    phases: phase_bars(&b.trajectory.events, b.start, landing),
                    events: branch_events(b, &marks),
                });
            }
        }
    }
    Some(group)
}

/// The marks of a dropped stage's strip row, in time order: its separation (named as the flight's strip names it), a later burnout,
/// its own apogee, the deployments and the landing. `main` is the flight's own marks ([`super::events`]).
fn branch_events(b: &Branch, main: &[EventMark]) -> Vec<EventMark> {
    let separation =
        main.iter().find(|m| m.role == EventRole::Separation && (m.x - b.start).abs() < 1e-3).map_or_else(|| "Separation".to_string(), |m| m.label.clone());
    let mut marks = vec![EventMark::new(b.start, separation).role(EventRole::Separation)];
    // The stage's apogee: its event, else its highest sample when that is past the separation and before the landing (a body
    // released on the way down has none).
    let samples = &b.trajectory.samples;
    let apogee = b.trajectory.events.iter().find(|e| e.kind == EventKind::Apogee).map(|e| e.t).or_else(|| {
        let top = samples.iter().max_by(|x, y| x.altitude.total_cmp(&y.altitude))?;
        (top.t > b.start + 1e-6 && samples.last().is_some_and(|l| top.t < l.t)).then_some(top.t)
    });
    marks.extend(apogee.map(|t| EventMark::new(t, "Apogee").role(EventRole::Apogee)));
    marks.extend(b.trajectory.events.iter().filter_map(|e| match &e.kind {
        EventKind::Burnout => Some(EventMark::new(e.t, "Burnout").role(EventRole::Burnout)),
        EventKind::Deploy(name) => Some(EventMark::new(e.t, name.clone()).role(EventRole::Deploy)),
        EventKind::Landing => Some(EventMark::new(e.t, "Landing").role(EventRole::Landing)),
        _ => None,
    }));
    marks.sort_by(|a, b| a.x.total_cmp(&b.x));
    marks
}
