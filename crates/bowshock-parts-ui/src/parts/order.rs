//! The right panel: the order, in the right-panel pattern of Simulate and Analyze. A head with the counts, one numbered section
//! per store with its lines (each names the parts it is for and selects them on a click), the cutting-service jobs, the hardware
//! store's shopping list (a bay's rods and bolts: unpriced), and a pinned foot with the totals, what is still unsourced, and the export and Mark ordered buttons.

use iced::widget::{button, column, container, mouse_area, popover, row, scrollable, text, Space};
use iced::{font, mouse, Background, Element, Fill, Theme, Widget};

use bowshock_app_core::Ctx;
use bowshock_model::{MaterialId, PartId};
use bowshock_parts::plan::{OrderLine, DXF_VENDOR, LOCAL_VENDOR, MADE_VENDOR};
use bowshock_parts::vendor_name;
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units;
use bowshock_ui::widgets::button::{button as push, icon_button, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::empty::empty;
use bowshock_ui::widgets::field::{rule, section_head};
use bowshock_ui::widgets::glyph::Mark;

use super::derive::Derived;
use super::{Message, State};

/// Width of the export menu.
const MENU_W: f32 = 168.0;
/// Height of a line row.
const LINE_H: f32 = 38.0;

fn money(v: f64) -> String {
    format!("${:.2}", v + 0.0)
}

/// `Parachute`, `Centering ring ×2`: the parts a line is for.
fn parts_of(d: &Derived, parts: &[PartId]) -> String {
    let mut names: Vec<(String, usize)> = Vec::new();
    for p in parts {
        let name = d.label(*p).unwrap_or("?").to_string();
        match names.iter_mut().find(|(n, _)| *n == name) {
            Some((_, c)) => *c += 1,
            None => names.push((name, 1)),
        }
    }
    names.into_iter().map(|(n, c)| if c > 1 { format!("{n} \u{d7}{c}") } else { n }).collect::<Vec<_>>().join(", ")
}

/// One line: `1× title` and its price; under it the parts it is for, and the product link.
fn line<'a>(d: &Derived, l: &OrderLine, title: String, price: String, hover: Option<PartId>) -> Element<'a, Message> {
    let first = l.for_parts.first().copied();
    let linked = first.is_some() && hover == first;
    let top = row![
        text(title).size(TEXT_BODY).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).width(Fill),
        text(price).font(MONO).size(12.5).wrapping(text::Wrapping::None)
    ]
    .spacing(SPACE_2)
    .align_y(iced::Center);
    let link: Element<'a, Message> = if l.url.is_empty() {
        Space::new().boxed()
    } else {
        icon_button(Mark::External, "Open the product page").width(20).on_press(Message::OpenUrl(l.url.clone())).into()
    };
    let bottom = row![
        text(parts_of(d, &l.for_parts)).size(TEXT_LABEL).style(theme::faint).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).width(Fill),
        link
    ]
    .align_y(iced::Center);
    let body = container(column![top, bottom].spacing(1)).padding([0.0, SPACE_3]).height(LINE_H).center_y(LINE_H).width(Fill);
    let tile = button(body).padding(0).width(Fill).on_press_maybe(first.map(|p| Message::Select(Some(p)))).style(move |theme: &Theme, status| {
        let t = theme::tokens(theme);
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed) || linked;
        button::Style { background: hot.then_some(Background::Color(t.bg_400)), text_color: t.ink, ..button::Style::default() }
    });
    mouse_area(tile).on_enter(Message::HoverPart(first)).on_exit(Message::HoverPart(None)).interaction(mouse::Interaction::Pointer).boxed()
}

/// A section head: `01 ESTES` and its subtotal at the right.
fn section<'a>(index: usize, name: &str, aside: String) -> Element<'a, Message> {
    container(
        row![section_head(index, name), Space::new().width(Fill).boxed(), text(aside).font(MONO).size(TEXT_LABEL).style(theme::faint).boxed()]
            .align_y(iced::Center),
    )
    .padding([SPACE_2, SPACE_3])
    .boxed()
}

/// A foot row: `Items … $59.28`.
fn total_row<'a>(label: &'a str, value: String, big: bool) -> Element<'a, Message> {
    let value = if big { text(value).font(MONO.weight(font::Weight::Semibold)).size(20).boxed() } else { text(value).font(MONO).size(12.5).boxed() };
    row![text(label).size(TEXT_BODY).style(theme::muted).width(Fill), value].align_y(iced::Center).height(if big { 28 } else { 22 }).boxed()
}

/// The whole column.
pub fn view<'a>(state: &'a State, ctx: &'a Ctx, d: &Derived) -> Element<'a, Message> {
    let order = &d.order;
    let priced: Vec<&OrderLine> = order.lines.iter().filter(|l| l.product.is_some()).collect();
    let stores = order.per_vendor.len();
    let aside =
        format!("{} {} \u{b7} {stores} {}", priced.len(), if priced.len() == 1 { "line" } else { "lines" }, if stores == 1 { "store" } else { "stores" });
    let more: Element<'a, Message> = icon_button(Mark::Ellipsis, "Stores, shipping and catalog").width(22).on_press(Message::OpenStores).into();
    let head = container(
        row![
            text("Order").font(SANS_SEMIBOLD).size(15).boxed(),
            Space::new().width(Fill).boxed(),
            text(aside).font(MONO).size(TEXT_LABEL).style(theme::faint).boxed(),
            more
        ]
        .spacing(SPACE_2)
        .align_y(iced::Center),
    )
    .padding(SPACE_3)
    .boxed();

    let mut body: Vec<Element<'a, Message>> = Vec::new();
    let mut index = 0;
    for (vendor, (items, shipping)) in &order.per_vendor {
        index += 1;
        body.push(section(index, vendor_name(vendor), format!("{} + {}", money(*items), money(*shipping))));
        for l in priced.iter().filter(|l| l.vendor == *vendor) {
            let price = l.unit_price.map_or_else(|| "quote".to_string(), |p| money(p * f64::from(l.qty)));
            body.push(line(d, l, format!("{}\u{d7} {}", l.qty, l.title), price, state.hover_part));
        }
    }
    let jobs: Vec<&OrderLine> = order.lines.iter().filter(|l| l.vendor == DXF_VENDOR).collect();
    if !jobs.is_empty() {
        index += 1;
        body.push(section(index, "Cutting service", "quoted".to_string()));
        for l in jobs {
            let group = order.send_out.iter().find(|g| l.for_parts.iter().any(|p| g.owners.contains(p)));
            let title = match group {
                Some(g) => {
                    let material = g.material.as_deref().and_then(MaterialId::from_key).map_or("Sheet", |m| m.name());
                    format!("DXF \u{b7} {material} {} {}", units::len(g.thickness, ctx.units), units::len_unit(ctx.units))
                }
                None => l.title.clone(),
            };
            body.push(line(d, l, title, "quote".to_string(), state.hover_part));
        }
    }
    let shopping: Vec<&OrderLine> = order.lines.iter().filter(|l| l.vendor == LOCAL_VENDOR).collect();
    if !shopping.is_empty() {
        index += 1;
        body.push(section(index, "Hardware store", "no price".to_string()));
        for l in shopping {
            body.push(line(d, l, format!("{}\u{d7} {}", l.qty, l.title), String::new(), state.hover_part));
        }
    }
    let made: Vec<&OrderLine> = order.lines.iter().filter(|l| l.vendor == MADE_VENDOR).collect();
    if !made.is_empty() {
        index += 1;
        body.push(section(index, "To make", "no price".to_string()));
        for l in made {
            body.push(line(d, l, format!("{}\u{d7} {}", l.qty, l.title), String::new(), state.hover_part));
        }
    }
    let body: Element<'a, Message> = if body.is_empty() {
        container(Element::from(empty("Nothing chosen yet.").action("Suggest cheapest", Message::Suggest))).center(Fill).boxed()
    } else {
        scrollable(column(body)).direction(theme::thin_scrollbar()).style(theme::scroll).height(Fill).boxed()
    };

    let items: f64 = order.per_vendor.values().map(|v| v.0).sum::<f64>() + 0.0;
    let shipping: f64 = order.per_vendor.values().map(|v| v.1).sum::<f64>() + 0.0;
    let mut foot: Vec<Element<'a, Message>> =
        vec![total_row("Items", money(items), false), total_row("Shipping", money(shipping), false), total_row("Total", money(order.total), true)];
    if let Some(&first) = order.missing.first() {
        let n = order.missing.len();
        foot.push(chip(Severity::Warn, format!("{n} {} unsourced", if n == 1 { "part" } else { "parts" })).on_press(Message::Select(Some(first))).into());
    }
    let has_priced = !priced.is_empty();
    let mut ordered = push("Mark ordered", Weight::Secondary).width(Fill).tooltip("Move the products into your inventory, reserved for this design");
    ordered = if has_priced { ordered.on_press(Message::MarkOrdered) } else { ordered.disabled("There are no products to mark") };
    foot.push(row![export_menu(state, d), Element::from(ordered)].spacing(SPACE_2).boxed());
    let header = state.loaded.as_ref().map(|l| l.active.header()).unwrap_or_default();
    foot.push(ui::label(header.to_uppercase()));
    let foot = container(column(foot).spacing(SPACE_2)).padding(SPACE_3).width(Fill).boxed();

    column![head, rule(), body, rule(), foot].height(Fill).boxed()
}

/// `Export ▾`: the order as CSV, the DXF files of the parts sent out.
fn export_menu<'a>(state: &'a State, d: &Derived) -> Element<'a, Message> {
    let trigger = button(container(text("Export \u{25be}").size(TEXT_BODY)).center_x(Fill))
        .width(Fill)
        .padding([SPACE_1 + 1.0, SPACE_2])
        .on_press(Message::ExportMenu(!state.export_open))
        .style(|theme: &Theme, status| theme::ghost(theme, status));
    let item = |label: &'a str, message: Message, reason: Option<&'a str>| -> Element<'a, Message> {
        let b = push(label, Weight::Ghost).small().width(Fill);
        match reason {
            Some(r) => b.disabled(r).into(),
            None => b.on_press(message).into(),
        }
    };
    let items = vec![
        item("Order as CSV\u{2026}", Message::ExportCsv, d.order.lines.is_empty().then_some("The order is empty")),
        item("DXF files\u{2026}", Message::ExportDxf, d.order.send_out.is_empty().then_some("No part is set to send out")),
    ];
    let list = state.export_open.then(move || container(column(items).spacing(SPACE_1)).width(MENU_W).padding(SPACE_1).style(|t: &Theme| theme::tooltip(t)));
    let menu = popover(container(trigger).width(Fill), list).position(popover::Position::Top).gap(SPACE_1).on_close(Message::ExportMenu(false));
    container(menu).width(Fill).boxed()
}
