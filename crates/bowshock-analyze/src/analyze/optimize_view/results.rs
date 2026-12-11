//! The score plot and the table of designs.

use iced::widget::{column, container, row, scrollable, text};
use iced::{alignment, Element, Fill, Length, Theme, Widget};

use super::Run;
use crate::analyze::Message;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_2, SPACE_3, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::field::rule;
use bowshock_ui::widgets::plot::{Axis, LabelAt, Panel, PlotGroup, Series, SeriesColor, YTicks};

/// The score of every evaluation and the best so far. Scores above the 90th percentile (a heavily penalised design) are drawn at
/// that height so one bad design does not flatten the rest.
pub(super) fn score_plot(run: &Run) -> PlotGroup {
    let finite: Vec<f64> = run.rows.iter().map(|r| r.score).filter(|s| s.is_finite()).collect();
    let mut sorted = finite.clone();
    sorted.sort_by(f64::total_cmp);
    let cap = sorted.get((sorted.len() * 9 / 10).min(sorted.len().saturating_sub(1))).copied().unwrap_or(0.0);
    let each: Vec<(f64, f64)> = run.rows.iter().filter(|r| r.score.is_finite()).map(|r| (r.index as f64, r.score.min(cap))).collect();
    let mut best = f64::INFINITY;
    let mut so_far: Vec<(f64, f64)> = Vec::new();
    for r in run.rows.iter().filter(|r| r.score.is_finite()) {
        best = best.min(r.score);
        so_far.push((r.index as f64, best.min(cap)));
    }
    let last = run.rows.last().map_or(1, |r| r.index).max(1) as f64;
    let mut group = PlotGroup::new(Axis { label: "Evaluation".into(), unit: String::new(), prefix: "#".into(), decimals: 0 });
    group = group.panel(
        Panel::new("Score", "lower is better")
            .with(Series::new("Each design", each).color(SeriesColor::Muted))
            .with(Series::new("Best so far", so_far).color(SeriesColor::Accent).label_as("Best so far", LabelAt::End)),
    );
    group.x_range = Some((0.0, last));
    group.y_ticks = YTicks::Even(5);
    group
}

/// The table of designs: number, each variable, the goal, and whether it keeps the constraints; the best row is highlighted.
pub(super) fn table<'a>(run: &'a Run, units: UnitSystem) -> Element<'a, Message> {
    let best = run.best().map(|b| b.index);
    let (goal_q, goal_label) = run.goal_kind.quantity();
    let cell = |s: String, header: bool, first: bool| -> Element<'a, Message> {
        let t = text(s).font(MONO).size(if header { TEXT_LABEL } else { 12.0 }).width(if first { Length::Fixed(40.0) } else { Length::FillPortion(1) });
        let t = if first { t } else { t.align_x(alignment::Horizontal::Right) };
        (if header { t.style(theme::faint) } else { t.style(theme::ink) }).boxed()
    };
    let mut heads = vec![cell("#".into(), true, true)];
    for (name, q) in &run.names {
        heads.push(cell(format!("{name} · {}", q.unit_for(units).symbol), true, false));
    }
    heads.push(cell(format!("{goal_label} · {}", goal_q.unit_for(units).symbol), true, false));
    heads.push(cell("OK".into(), true, false));
    let head = container(row(heads).spacing(SPACE_2)).padding([SPACE_2, SPACE_3]);
    let rows = column(
        run.rows
            .iter()
            .map(|r| {
                let mut cells = vec![cell(format!("{}", r.index + 1), false, true)];
                for (v, (_, q)) in r.values.iter().zip(&run.names) {
                    cells.push(cell(ui::readout(*v, *q, units).0, false, false));
                }
                cells.push(cell(if r.goal.is_finite() { ui::readout(r.goal, goal_q, units).0 } else { "—".into() }, false, false));
                cells.push(cell(if r.feasible { "✓".into() } else { "✗".into() }, false, false));
                let highlighted = Some(r.index) == best;
                container(row(cells).spacing(SPACE_2))
                    .padding([1.0, SPACE_3])
                    .width(Fill)
                    .style(move |theme: &Theme| container::Style {
                        background: highlighted.then(|| theme::tokens(theme).bg_300.into()),
                        ..container::Style::default()
                    })
                    .boxed()
            })
            .collect::<Vec<_>>(),
    )
    .spacing(1);
    column![head, rule(), scrollable(rows).direction(theme::thin_scrollbar()).style(theme::scroll).height(Fill)].boxed()
}
