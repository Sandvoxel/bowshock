//! The selected part's needs, followed by a separate sourcing and file-export row when it can be manufactured.

use iced::widget::{column, container, row, text, Space};
use iced::{Element, Fill, Widget};

use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{SPACE_2, SPACE_3};
use bowshock_ui::ui;
use bowshock_ui::units::{self, Quantity};
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::segmented::{segmented_dense, Dense};

use super::derive::Detail;
use super::export::{CutFormat, PrintFormat};
use super::tree::swatch;
use super::{Message, MethodPick, State};
use bowshock_parts::outline::Paper;
use bowshock_parts::Method;

/// The selected part's name, needs and sourcing choices.
pub fn view<'a>(state: &'a State, ctx: &'a Ctx, detail: &Detail) -> Element<'a, Message> {
    let mut cells: Vec<Element<'a, Message>> =
        vec![swatch(detail.system), text(detail.label.clone()).font(SANS_SEMIBOLD).size(15).wrapping(text::Wrapping::None).boxed()];
    let mut needs = detail.requirement.clone();
    if let Some(rate) = detail.design_rate {
        needs.push_str(&format!(" \u{b7} now {}", units::with_unit(rate, Quantity::Velocity, ctx.settings.units)));
    }
    // The requirement takes what the controls leave: it is the one cell that shortens.
    cells.push(text(needs).font(MONO).size(12.5).style(theme::muted).width(Fill).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).boxed());
    if let Some(p) = &detail.packing {
        let len = |m: f64| units::with_unit(m, Quantity::Length, ctx.settings.units);
        let what = if p.wide > 1e-6 { format!("Too wide by {}", len(p.wide)) } else { format!("Past the end by {}", len(p.past_end)) };
        cells.push(chip(Severity::Warn, what).into());
    }
    if detail.chosen.is_some() {
        cells.push(push("Clear source", Weight::Ghost).small().tooltip("Forget the source recorded for this part").on_press(Message::ClearChoice).into());
    }
    let title = container(row(cells).spacing(SPACE_2 + 2.0).align_y(iced::Center)).padding([SPACE_2, SPACE_3]).width(Fill);
    let mut head = column![title].width(Fill);
    if let Some(method) = detail.method {
        let part = detail.part;
        let dense = Dense { height: 24.0, pad: 8.0, size: 12.0 };
        let mut cells: Vec<Element<'a, Message>> = vec![ui::label("SOURCE")];
        let (methods, default) = detail.manufacture;
        let mut options = vec![(MethodPick::Premade, "Buy")];
        if let Some(default) = default {
            // The Manufacture segment stands for whichever way the part is manufactured now, else for the default one.
            options.push((MethodPick::of(if methods.contains(&method) { method } else { default }), "Manufacture"));
        }
        cells.push(segmented_dense(&options, MethodPick::of(method), move |pick| Message::SetMethod(part, pick), dense, false));
        if methods.contains(&method) {
            let ways: Vec<(MethodPick, &str)> = methods.iter().map(|m| (MethodPick::of(*m), if *m == Method::Print { "3D print" } else { "Cut" })).collect();
            cells.push(segmented_dense(&ways, MethodPick::of(method), move |pick| Message::SetMethod(part, pick), dense, false));
            cells.push(Space::new().width(Fill).boxed());
            if method == Method::Print {
                let formats = [(PrintFormat::Stl, "STL"), (PrintFormat::ThreeMf, "3MF")];
                cells.push(segmented_dense(&formats, state.print_format(), Message::PrintFormat, dense, false));
                cells.push(
                    push("Export 3D model", Weight::Primary)
                        .small()
                        .tooltip("Write this part alone as a 3D model to print")
                        .on_press(Message::ExportPrint)
                        .into(),
                );
            } else {
                let formats = [(CutFormat::Dxf, "DXF"), (CutFormat::Svg, "SVG"), (CutFormat::Pdf, "PDF")];
                cells.push(segmented_dense(&formats, state.cut_format(), Message::CutFormat, dense, false));
                if state.cut_format() == CutFormat::Pdf {
                    let papers = [(Paper::A4, "A4"), (Paper::Letter, "Letter"), (Paper::A3, "A3")];
                    cells.push(segmented_dense(&papers, state.paper(), Message::Paper, dense, false));
                }
                cells.push(
                    push("Export cut outline", Weight::Primary)
                        .small()
                        .tooltip("Write this part's outline at 1:1 scale, to cut by hand or on a machine")
                        .on_press(Message::ExportCut)
                        .into(),
                );
            }
        }
        head = head.push(container(row(cells).spacing(SPACE_2).align_y(iced::Center)).padding([SPACE_2, SPACE_3]).width(Fill).boxed());
    }
    container(head).width(Fill).style(theme::panel).boxed()
}
