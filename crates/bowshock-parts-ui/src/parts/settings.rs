//! The stores and catalog modal (which stores the lists use, each store's shipping, the parts server, loading a catalog file),
//! and the list of what a cutting service would object to.

use iced::widget::{column, container, row, scrollable, text, text_input, Space};
use iced::{Element, Fill, Widget};

use bowshock_app_core::Ctx;
use bowshock_parts::vendor_name;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::field::{checkbox, rule, section_head};
use bowshock_ui::widgets::spinner::spinner;

use super::{Message, State};

/// Height of the stores list.
const LIST_H: f32 = 300.0;
/// Width of the shipping field.
const SHIP_W: f32 = 64.0;
/// Width of the product-count column.
const COUNT_W: f32 = 64.0;

/// The body of the stores and catalog modal.
pub fn stores_modal<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let all: Element<'a, Message> = push("All", Weight::Ghost).small().on_press(Message::IncludeAll(true)).into();
    let none: Element<'a, Message> = push("None", Weight::Ghost).small().on_press(Message::IncludeAll(false)).into();
    let title = |s: &'a str, w: Option<f32>| -> Element<'a, Message> {
        let t = text(s).size(TEXT_LABEL).style(theme::muted);
        match w {
            Some(w) => container(t).width(w).align_right(w).boxed(),
            None => container(t).width(Fill).boxed(),
        }
    };
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    if let Some(loaded) = &state.loaded {
        for vendor in &loaded.vendors {
            let included = !state.settings.excluded.contains(vendor);
            let (name, ship_name) = (vendor.clone(), vendor.clone());
            let ship = state.ship_text.get(vendor).map_or("", String::as_str);
            let count = loaded.counts.get(vendor).copied().unwrap_or(0);
            rows.push(
                row![
                    container(checkbox(vendor_name(vendor), included, move |on| Message::Include(name.clone(), on))).width(Fill),
                    container(text(count.to_string()).font(MONO).size(TEXT_LABEL).style(theme::faint)).width(COUNT_W).align_right(COUNT_W),
                    text_input("12.00", ship)
                        .on_input(move |t| Message::Shipping(ship_name.clone(), t))
                        .font(MONO)
                        .size(TEXT_BODY)
                        .padding([2.0, SPACE_2])
                        .style(theme::input)
                        .width(SHIP_W)
                ]
                .spacing(SPACE_2)
                .height(26)
                .align_y(iced::Center)
                .boxed(),
            );
        }
    }
    let stores = column![
        row![section_head(1, "Stores"), Space::new().width(Fill).boxed(), all, none].spacing(SPACE_1).align_y(iced::Center),
        row![title("Store", None), title("Products", Some(COUNT_W)), title("Shipping $", Some(SHIP_W))].spacing(SPACE_2),
        rule(),
        scrollable(column(rows)).direction(theme::thin_scrollbar()).style(theme::scroll).width(Fill).height(LIST_H)
    ]
    .spacing(SPACE_2);

    let header = state.loaded.as_ref().map(|l| l.active.header()).unwrap_or_default();
    let server_from_env = ctx.env.parts_server.as_deref();
    let server: Element<'a, Message> = match server_from_env {
        Some(url) => text(format!("{url} (set by BOWSHOCK_PARTS_SERVER)")).size(TEXT_BODY).style(theme::muted).boxed(),
        None => text_input("Parts server URL (optional)", &state.server_text)
            .on_input(Message::ServerText)
            .on_submit(Message::CommitServer)
            .size(TEXT_BODY)
            .padding([3.0, SPACE_2])
            .style(theme::input)
            .boxed(),
    };
    let load: Element<'a, Message> =
        push("Load catalog file\u{2026}", Weight::Secondary).tooltip("A catalog.bin, or a catalog.json").on_press(Message::LoadFile).into();
    let mut buttons: Vec<Element<'a, Message>> = vec![load];
    if state.server(ctx).is_some() {
        let mut check = push("Check for updates", Weight::Secondary);
        check = if state.updating { check.disabled("Checking\u{2026}") } else { check.on_press(Message::CheckUpdates) };
        buttons.push(check.into());
        if state.updating {
            buttons.push(spinner(14.0));
        }
    }
    let catalog = column![
        section_head(2, "Catalog"),
        text(header).size(TEXT_BODY).style(theme::muted),
        row![text("Server").size(TEXT_BODY).style(theme::muted).width(64), server].spacing(SPACE_2).align_y(iced::Center),
        row(buttons).spacing(SPACE_2).align_y(iced::Center)
    ]
    .spacing(SPACE_2);
    column![stores, catalog].spacing(SPACE_3 + 4.0).boxed()
}

/// What the cutting service would object to, one line each.
pub fn violations<'a>(lines: &[String]) -> Element<'a, Message> {
    let mut body: Vec<Element<'a, Message>> =
        vec![text("The files were written. These parts break the instant-quote limits of SendCutSend:").size(TEXT_BODY).style(theme::muted).boxed()];
    for l in lines {
        body.push(text(l.clone()).size(TEXT_BODY).boxed());
    }
    scrollable(column(body).spacing(SPACE_2)).direction(theme::thin_scrollbar()).style(theme::scroll).boxed()
}
