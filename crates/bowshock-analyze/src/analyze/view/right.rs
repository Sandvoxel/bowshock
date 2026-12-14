//! The right panel: the values at the cursor as an accordion, and the Optimize panel.

use iced::widget::text::{Ellipsis, Wrapping};
use iced::widget::{column, container, row, scrollable, text, tooltip, Space};
use iced::{Element, Fill, Theme, Widget};

use crate::analyze::readout::{Row, Tag};
use crate::analyze::{Message, State};
use bowshock_app_core::aero::Analysis;
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::widgets::accordion;
use bowshock_ui::widgets::chip::chip;
use bowshock_ui::widgets::field::{self, rule};
use bowshock_ui::widgets::plot::SeriesColor;

/// A value longer than this many characters is set under its label, wrapped, instead of beside it.
const LONG_VALUE: usize = 16;

/// The right panel of the Optimize analysis: selected/best design vs current diff and one-click Apply.
fn optimize_right<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let head = container(text("Optimization result").size(15).font(SANS_SEMIBOLD)).padding([SPACE_3, SPACE_3]).width(Fill);
    let mut sections: Vec<Element<'a, Message>> = Vec::new();
    for (i, sec) in state.optimize.readout(ctx).into_iter().enumerate() {
        let rows: Vec<Element<'a, Message>> = sec.rows.into_iter().map(row_view).collect();
        sections.push(section(i + 1, &sec.title, i > 0, rows));
    }
    let body = scrollable(column(sections)).direction(theme::thin_scrollbar()).style(theme::scroll).width(Fill).height(Fill);
    column![head, rule(), body, rule(), state.optimize.apply_footer(ctx)].width(Fill).height(Fill).boxed()
}

/// The values at the cursor, an accordion led by the analysis on show: one section open, the others one line each.
pub(super) fn right<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    if state.analysis == Analysis::Optimize {
        return optimize_right(state, ctx);
    }
    let Some(readout) = state.readout.as_ref() else { return Space::new().boxed() };
    let mut head = row![text(readout.heading).size(15).font(SANS_SEMIBOLD), Space::new().width(Fill)].align_y(iced::Center);
    if !readout.cursor.is_empty() {
        head = head.push(text(readout.cursor.as_str()).font(MONO).size(12).style(theme::colored(|t| t.accent)).boxed());
    }
    let mut heading = column![head].spacing(SPACE_1);
    if state.analysis != Analysis::Dispersion || state.visible_run_count() == 1 {
        if let Some(run) = state.shown_run() {
            let name = text(run.name.as_str()).size(TEXT_BODY).width(Fill).wrapping(Wrapping::None).ellipsis(Ellipsis::End).style(theme::muted);
            heading = heading.push(tooltip(name, super::left::bubble(&run.name)).position(tooltip::Position::Bottom).gap(SPACE_1).boxed());
        }
    }
    let sections: Vec<accordion::Section<'a, Message>> = readout
        .sections
        .iter()
        .map(|s| {
            accordion::Section::new(s.id, s.title.as_str(), s.summary.clone(), move || s.rows.iter().cloned().map(row_view).collect::<Vec<_>>()).tone(s.tone)
        })
        .collect();
    let first = readout.sections.first().map(|s| s.id);
    let panel = state.accordion.view(crate::analyze::accordion_key(state.analysis), first, sections, Message::Section);
    scrollable(column![container(heading).padding([SPACE_3, SPACE_3]), rule(), panel])
        .direction(theme::thin_scrollbar())
        .style(theme::scroll)
        .width(Fill)
        .height(Fill)
        .boxed()
}

fn swatch<'a>(color: SeriesColor) -> Element<'a, Message> {
    container(Space::new())
        .width(10)
        .height(10)
        .style(move |theme: &Theme| container::Style { background: Some(color.resolve(theme::tokens(theme)).into()), ..container::Style::default() })
        .boxed()
}

/// A tooltip in the kit's style: a raised surface, 1 px border, 11 px text wrapped at about 320 px.
fn help_bubble<'a>(tip: &'static str) -> Element<'a, Message> {
    container(text(tip).size(TEXT_LABEL)).width(320).padding([SPACE_1, SPACE_2]).style(|t: &Theme| theme::tooltip(t)).boxed()
}

/// One `label … value unit` row of a section. A long text value (where a source comes from) is set under its label, wrapped,
/// instead of running off the panel's edge.
fn row_view<'a>(r: Row) -> Element<'a, Message> {
    let label_style: fn(&Theme) -> text::Style = if r.muted { theme::faint } else { theme::muted };
    let long = r.value.chars().count() > LONG_VALUE && r.unit.is_empty() && r.tag.is_none() && r.share.is_none();
    let line: Element<'a, Message> = if long {
        let mut label: Vec<Element<'a, Message>> = Vec::new();
        label.extend(r.swatch.map(swatch));
        label.push(text(r.label).size(TEXT_BODY).style(label_style).boxed());
        let value = text(r.value).font(MONO).size(12.0).style(if r.muted { theme::muted } else { theme::ink }).wrapping(text::Wrapping::Word);
        column![row(label).spacing(SPACE_2).align_y(iced::Center), value].spacing(2).padding([SPACE_1, 0.0]).width(Fill).boxed()
    } else {
        let mut parts: Vec<Element<'a, Message>> = Vec::new();
        parts.extend(r.swatch.map(swatch));
        parts.push(text(r.label).size(TEXT_BODY).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).style(label_style).boxed());
        parts.push(Space::new().width(Fill).boxed());
        match r.tag {
            Some(Tag::Chip(severity, label)) => parts.push(chip(severity, label).into()),
            Some(Tag::Plain(label)) => parts.push(text(label).font(MONO).size(TEXT_LABEL).style(theme::muted).boxed()),
            None => {}
        }
        if let Some(share) = r.share {
            parts.push(text(share).font(MONO).size(TEXT_LABEL).style(theme::faint).boxed());
        }
        let value =
            text(r.value).font(MONO).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).style(if r.muted { theme::muted } else { theme::ink });
        parts.push(if r.big { value.size(20).boxed() } else { value.size(12.5).boxed() });
        if !r.unit.is_empty() {
            parts.push(text(r.unit).font(MONO).size(TEXT_LABEL).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).style(theme::muted).boxed());
        }
        container(row(parts).spacing(SPACE_2).align_y(iced::Center)).height(if r.big { 30.0 } else { 26.0 }).width(Fill).boxed()
    };
    match r.help {
        Some(tip) => tooltip(line, help_bubble(tip)).position(tooltip::Position::Bottom).gap(SPACE_1).boxed(),
        None => line,
    }
}

/// A numbered section of the Optimize panel: tighter than the inspector's so the whole readout fits in 800 px.
fn section<'a>(index: usize, title: &str, ruled: bool, rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    if ruled {
        body.push(rule());
    }
    body.push(container(field::section_head(index, title)).padding([SPACE_2, 0.0]).boxed());
    body.extend(rows);
    container(column(body)).padding([SPACE_1, SPACE_3]).width(Fill).boxed()
}
