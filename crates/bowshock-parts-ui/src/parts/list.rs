//! The lower centre: the candidates of the selected part as a table (in the manner of Simulate's tables: fixed number columns,
//! right-aligned mono numbers, the unit in the column title), with its toolbar. A flat part cut from composite plate (G10,
//! carbon) lists that plate with prices; one cut from the user's own wood stock, or sent out as DXF, gets a card saying what
//! to cut and which parts share the stock. A bay selected as a whole lists its components, each a way in to that component's own
//! source; a bay's rod or bolt gets a card saying what to ask for at the hardware store. Under it, the action bar: what the hovered or picked product does to the design, and
//! the buttons that use it.

use iced::widget::{button, column, container, mouse_area, row, scrollable, text, text_input, Space};
use iced::{mouse, Background, Element, Fill, Length, Theme, Widget};

use bowshock_app_core::Ctx;
use bowshock_model::{Joint, Pieces};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{CONTROL_H, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::{self, Quantity};
use bowshock_ui::widgets::button::{button as push, icon_button, Weight};
use bowshock_ui::widgets::empty::empty;
use bowshock_ui::widgets::field::{checkbox, rule};
use bowshock_ui::widgets::glyph::{icon, Mark, Tone};
use bowshock_ui::widgets::segmented::{segmented_dense, Dense};
use bowshock_ui::widgets::target;
use bowshock_ui::widgets::tip;
use bowshock_ui::widgets::unit_input::{unit_input, State as UnitState};

use super::derive::{mass_delta, CandRow, Cell, Column, Derived, Detail, ListMode, Tone as RowTone, TreeRow, MAX_ROWS};
use super::tree::square;
use super::{Band, Message, PrintEdit, PrintField, State};

/// Width of the price column.
const PRICE_W: f32 = 72.0;
/// Width of the store column.
const STORE_W: f32 = 112.0;
/// Width of the leading mark column (warning or chosen).
const MARK_W: f32 = 18.0;
/// Width of the link column.
const LINK_W: f32 = 24.0;
/// Width of the picked row's accent edge.
const EDGE_W: f32 = 2.0;
/// Width of a stock card.
const CARD_W: f32 = 460.0;
/// Width of a card row's label.
const CARD_LABEL_W: f32 = 120.0;
/// Width of a component's source column.
const COMPONENT_SOURCE_W: f32 = 150.0;
/// Height of a component row.
const COMPONENT_H: f32 = 40.0;
/// Height of the action bar.
pub const BAR_H: f32 = 52.0;

/// The pane: toolbar and table, a stock card, or the empty state.
pub fn pane<'a>(state: &'a State, ctx: &'a Ctx, d: &Derived) -> Element<'a, Message> {
    let Some(detail) = &d.detail else {
        return container(Element::from(empty("Click a part in the drawing or the list."))).center(Fill).boxed();
    };
    match detail.mode {
        ListMode::Products | ListMode::Sheets => {
            let mut parts: Vec<Element<'a, Message>> = vec![toolbar(state, ctx, detail)];
            parts.extend(materials_row(detail));
            if detail.rows.is_empty() {
                parts.push(container(nothing(state, detail)).center(Fill).boxed());
            } else {
                parts.push(header(detail));
                parts.push(rule());
                parts.push(rows(state, detail));
            }
            column(parts).height(Fill).width(Fill).boxed()
        }
        ListMode::OwnStock => own_stock_card(detail),
        ListMode::Print => print_card(ctx, detail),
        ListMode::Local => local_card(d, detail),
        ListMode::Bay => components(d, detail),
    }
}

/// What a bay's rod or bolt is: not in the catalog, asked for at a hardware store (or taken from the user's own stock); and what a
/// cup is: one piece to turn or print.
fn local_card<'a>(d: &Derived, detail: &Detail) -> Element<'a, Message> {
    let mut rows = vec![card_row("Ask for", detail.ask.clone())];
    if let Some(bay) = d.bay_of(detail.part) {
        rows.push(card_row("Part of", bay.label.clone()));
    }
    if d.needs.iter().any(|n| n.part == detail.part && matches!(n.kind, bowshock_parts::require::NeedKind::Cup { .. })) {
        return card(
            "Make it".to_string(),
            rows,
            "No catalog sells a cup: it is one piece, a solid top with sides that fit over the motor tube, to turn from stock or print. It is \
             on the order as an unpriced line.",
        );
    }
    card(
        "Buy at a hardware store".to_string(),
        rows,
        "No catalog sells all-thread, nuts or U-bolts as parts of a bay, so there is nothing to match: they are on the order as an unpriced \
         shopping list, or take them from your own stock.",
    )
}

/// The components of a bay selected as a whole: each one's name, what it needs, where it comes from and its status. Picking one
/// selects it, which lists its products (or says what to buy).
fn components<'a>(d: &Derived, detail: &Detail) -> Element<'a, Message> {
    let Some(bay) = d.bay_of(detail.part) else { return Space::new().boxed() };
    let count = format!("{} {}", detail.components.len(), if detail.components.len() == 1 { "COMPONENT" } else { "COMPONENTS" });
    let toolbar =
        container(row![ui::label(count), ui::label(format!("{}/{} SOURCED", bay.sourced, detail.components.len()))].spacing(SPACE_3).align_y(iced::Center))
            .padding([0.0, SPACE_3])
            .height(34)
            .center_y(34)
            .width(Fill);
    let head = container(
        row![
            Space::new().width(EDGE_W + MARK_W).boxed(),
            title("Component".into(), Length::FillPortion(3), false),
            title("Needs".into(), Length::FillPortion(4), false),
            title("Source".into(), Length::Fixed(COMPONENT_SOURCE_W), true),
            Space::new().width(LINK_W).boxed()
        ]
        .spacing(SPACE_2)
        .align_y(iced::Center),
    )
    .padding([0.0, SPACE_3])
    .height(24)
    .center_y(24);
    let rows: Vec<Element<'a, Message>> = detail.components.iter().map(|r| component_row(bay.short(&r.label).to_string(), r)).collect();
    let note = container(
        text("A bay is not bought whole: it is a mix of parts you buy or make separately. Pick one to choose where it comes from.")
            .size(TEXT_LABEL + 1.0)
            .style(theme::faint),
    )
    .padding([SPACE_2, SPACE_3]);
    column![toolbar, head, rule(), scrollable(column(rows)).direction(theme::thin_scrollbar()).style(theme::scroll).width(Fill).height(Fill), rule(), note]
        .height(Fill)
        .width(Fill)
        .boxed()
}

/// One component of a bay: its status square, name, requirement and source (`$12.40 · Fruity Chutes`, `local · hardware store`, `no match`).
fn component_row<'a>(name: String, r: &TreeRow) -> Element<'a, Message> {
    let part = r.part;
    let tone = r.tone;
    let mut source: Vec<Element<'a, Message>> = vec![text(r.right.clone())
        .font(MONO)
        .size(TEXT_BODY)
        .wrapping(text::Wrapping::None)
        .style(move |theme: &Theme| {
            let t = theme::tokens(theme);
            text::Style {
                color: Some(match tone {
                    RowTone::Ink => t.ink,
                    RowTone::Muted => t.ink_muted,
                    RowTone::Warn => t.warn,
                }),
                selection: None,
            }
        })
        .boxed()];
    if !r.sub.is_empty() {
        source.push(text(r.sub.clone()).size(TEXT_LABEL).style(theme::faint).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).boxed());
    }
    let source = column(source).spacing(1).align_x(iced::Right);
    let cells: Vec<Element<'a, Message>> = vec![
        container(square(r.status.dot())).width(MARK_W).center_x(MARK_W).boxed(),
        container(text(name).size(TEXT_BODY).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End)).width(Length::FillPortion(3)).boxed(),
        container(text(r.requirement.clone()).font(MONO).size(TEXT_LABEL).style(theme::muted).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End))
            .width(Length::FillPortion(4))
            .boxed(),
        container(source).width(COMPONENT_SOURCE_W).align_right(COMPONENT_SOURCE_W).boxed(),
        container(text("\u{203a}").size(TEXT_BODY).style(theme::faint)).width(LINK_W).center_x(LINK_W).boxed(),
    ];
    let content = container(row(cells).spacing(SPACE_2).align_y(iced::Center)).padding([0.0, SPACE_3]).width(Fill).height(COMPONENT_H).center_y(COMPONENT_H);
    let button = button(content).padding(0).width(Fill).on_press(Message::Select(Some(part))).style(|theme: &Theme, status| {
        let t = theme::tokens(theme);
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style { background: hot.then_some(Background::Color(t.bg_400)), text_color: t.ink, ..button::Style::default() }
    });
    mouse_area(button).on_enter(Message::HoverPart(Some(part))).on_exit(Message::HoverPart(None)).interaction(mouse::Interaction::Pointer).boxed()
}

/// A card row: `Material   Birch plywood`.
fn card_row<'a>(label: &'a str, value: String) -> Element<'a, Message> {
    row![
        text(label).size(TEXT_BODY).style(theme::muted).width(CARD_LABEL_W),
        text(value).font(MONO).size(12.5).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End)
    ]
    .height(22)
    .align_y(iced::Center)
    .boxed()
}

/// What the part is cut from: material, thickness, pieces.
fn stock_rows<'a>(detail: &Detail) -> Vec<Element<'a, Message>> {
    let mut rows = Vec::new();
    if !detail.material.is_empty() {
        rows.push(card_row("Material", detail.material.clone()));
    }
    if !detail.thickness.is_empty() {
        rows.push(card_row("Thickness", detail.thickness.clone()));
    }
    if detail.pieces > 0 {
        rows.push(card_row("Pieces", detail.pieces.to_string()));
    }
    rows
}

/// The other parts on the same stock, each a link that selects it.
fn shares<'a>(detail: &Detail, title: &'a str) -> Option<Element<'a, Message>> {
    if detail.shares.is_empty() {
        return None;
    }
    let mut links: Vec<Element<'a, Message>> = vec![text(title).size(TEXT_BODY).style(theme::muted).width(CARD_LABEL_W).boxed()];
    let mut names: Vec<Element<'a, Message>> = Vec::new();
    for (part, name, n) in &detail.shares {
        let label = if *n > 1 { format!("{name} \u{d7}{n}") } else { name.clone() };
        names.push(
            button(text(label).size(TEXT_BODY))
                .padding([1.0, SPACE_1])
                .style(|theme: &Theme, status| theme::ghost(theme, status))
                .on_press(Message::Select(Some(*part)))
                .boxed(),
        );
    }
    links.push(column(names).spacing(2).boxed());
    Some(row(links).boxed())
}

fn card<'a>(title: String, rows: Vec<Element<'a, Message>>, note: &'a str) -> Element<'a, Message> {
    let mut body: Vec<Element<'a, Message>> = vec![text(title).font(theme::SANS_SEMIBOLD).size(TEXT_BODY + 1.0).boxed()];
    body.extend(rows);
    body.push(text(note).size(TEXT_LABEL + 1.0).style(theme::faint).boxed());
    container(container(column(body).spacing(SPACE_2)).width(CARD_W)).padding(SPACE_3 + 4.0).width(Fill).boxed()
}

/// A part cut from the user's own wood stock: what to cut, and which parts share the sheet.
fn own_stock_card<'a>(detail: &Detail) -> Element<'a, Message> {
    let mut rows = stock_rows(detail);
    rows.extend(shares(detail, "Same stock"));
    card(
        "Manufacture \u{b7} Cut, from your own stock".to_string(),
        rows,
        "Plywood and other wood sheet is not priced: it is cheap and easy to get. G10 and carbon plate are priced. Buy or Send out \
         are in the head above.",
    )
}

/// A 3D printed part: nothing to buy, so nothing to list; a nose cone or transition also gets the options of how it is printed.
fn print_card<'a>(ctx: &'a Ctx, detail: &Detail) -> Element<'a, Message> {
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    let part = detail.part;
    let o = detail.print;
    let dense = Dense { height: 24.0, pad: 8.0, size: 12.0 };
    let edit = move |e: PrintEdit| Message::PrintOption(part, e);
    let labelled = |label: &'static str, control: Element<'a, Message>| -> Element<'a, Message> {
        row![text(label).size(TEXT_BODY).style(theme::muted).width(CARD_LABEL_W), control].height(28).align_y(iced::Center).boxed()
    };
    // A length with a default: the default shows as automatic and a typed value says how to go back to it.
    let length = |label: &'static str, set: Option<f64>, default: f64, field: PrintField| -> Element<'a, Message> {
        let input = unit_input(label, set.unwrap_or(default), Quantity::Length, &ctx.units)
            .label_width(CARD_LABEL_W)
            .on_commit(move |v| edit(PrintEdit::Set(field, Some(v))))
            .on_scrub(move |v| edit(PrintEdit::Set(field, Some(v))));
        let input: Element<'a, Message> = match set {
            None => input.state(UnitState::Auto).into(),
            Some(_) => input.state(UnitState::AutoOff).on_badge(edit(PrintEdit::Set(field, None))).into(),
        };
        container(input).width(260).boxed()
    };
    // A length that is off until it is switched on: the switch, and beside it the length once it is.
    let optional = |label: &'static str, switch: &'static str, set: Option<f64>, on: f64, field: PrintField| -> Element<'a, Message> {
        let mut cells: Vec<Element<'a, Message>> =
            vec![container(checkbox(switch, set.is_some(), move |now| edit(PrintEdit::Set(field, now.then_some(on))))).width(220).boxed()];
        if let Some(v) = set {
            cells.push(
                container(
                    unit_input("Size", v, Quantity::Length, &ctx.units)
                        .label_width(36.0)
                        .on_commit(move |v| edit(PrintEdit::Set(field, Some(v))))
                        .on_scrub(move |v| edit(PrintEdit::Set(field, Some(v)))),
                )
                .width(180)
                .boxed(),
            );
        }
        labelled(label, row(cells).spacing(SPACE_2).align_y(iced::Center).boxed())
    };
    if let Some(body) = detail.body {
        let two = o.pieces == Pieces::Two;
        if body.shoulders {
            rows.push(labelled(
                "Pieces",
                segmented_dense(&[(Pieces::One, "One piece"), (Pieces::Two, "Two pieces")], o.pieces, move |p| edit(PrintEdit::Pieces(p)), dense, false),
            ));
            rows.push(labelled(
                if two { "Lip shape" } else { "Ring shape" },
                segmented_dense(&[(Joint::Cone, "45\u{b0} cone"), (Joint::Flat, "Flat")], o.joint, move |j| edit(PrintEdit::Joint(j)), dense, false),
            ));
            let wall = o.wall.unwrap_or(body.wall);
            rows.push(length(if two { "Lip thickness" } else { "Ring thickness" }, o.ring, wall, PrintField::Ring));
        }
        rows.push(labelled("Inside", segmented_dense(&[(false, "Hollow"), (true, "Solid")], o.solid, move |s| edit(PrintEdit::Solid(s)), dense, false)));
        if !o.solid {
            rows.push(length("Wall", o.wall, body.wall, PrintField::Wall));
        }
        if body.nose && !o.solid {
            rows.push(labelled(
                "Nose tip",
                segmented_dense(&[(false, "Closed"), (true, "Open")], o.open_tip, move |t| edit(PrintEdit::OpenTip(t)), dense, false),
            ));
        }
        if body.shoulders {
            rows.push(optional("Eye-bolt hole", "Hole in the shoulder base", o.eyebolt, 0.00635, PrintField::Eyebolt));
        }
        rows.push(optional("Print bed", "Split to the bed's height", o.bed, 0.2, PrintField::Bed));
    }
    let note = if detail.body.is_some() {
        "Nothing to buy. Export writes this part as STL or 3MF, in millimetres, from its own dimensions: a two piece part is a file for the body and one for each shoulder."
    } else {
        "Nothing to buy. Export writes this part alone as STL or 3MF, in millimetres, to slice and print: a fin set lays each fin flat on one bed."
    };
    scrollable(card("Manufacture \u{b7} 3D print".to_string(), rows, note))
        .direction(theme::thin_scrollbar())
        .style(theme::scroll)
        .width(Fill)
        .height(Fill)
        .boxed()
}

/// The toolbar over the table: the count, the chute's target band, the search, the stock and store filters.
fn toolbar<'a>(state: &'a State, ctx: &'a Ctx, detail: &Detail) -> Element<'a, Message> {
    let exact = detail.total - detail.near;
    let mut count = match detail.mode {
        ListMode::Sheets => format!("{} {}", detail.total, if detail.total == 1 { "SHEET" } else { "SHEETS" }),
        _ => format!("{exact} FIT"),
    };
    if detail.near > 0 {
        count.push_str(&format!(" \u{b7} {} CLOSE", detail.near));
    }
    if detail.rows.len() < detail.total {
        count.push_str(&format!(" \u{b7} BEST {}", detail.rows.len()));
    }
    let mut cells: Vec<Element<'a, Message>> = vec![ui::label(count)];
    if let Some(target) = detail.target {
        cells.push(target_fields(ctx, target.band, target.custom));
        cells.push(tip::hover(icon(Mark::Info, Tone::Faint, 14.0), "Descent rates at sea-level density. ~ means the canopy's Cd is estimated from its shape."));
    }
    cells.push(Space::new().width(Fill).boxed());
    if detail.total > MAX_ROWS || !state.search.is_empty() {
        cells.push(
            text_input("Filter products", &state.search)
                .on_input(Message::Search)
                .size(TEXT_BODY)
                .padding([3.0, SPACE_2])
                .style(theme::input)
                .width(160)
                .boxed(),
        );
    }
    cells.push(checkbox("In stock only", state.in_stock, Message::InStock));
    cells.push(stores_button(state));
    container(row(cells).spacing(SPACE_3).align_y(iced::Center)).padding([0.0, SPACE_3]).height(34).center_y(34).width(Fill).boxed()
}

/// The material filter: a toggle per material the candidates are made of, with how many there are; any number can be on. Shown
/// when there is a choice to make (two materials or more) or a material is picked.
fn materials_row<'a>(detail: &Detail) -> Option<Element<'a, Message>> {
    let any_on = detail.materials.iter().any(|m| m.on);
    if detail.mode != ListMode::Products || (detail.materials.len() < 2 && !any_on) {
        return None;
    }
    let mut cells: Vec<Element<'a, Message>> = vec![container(ui::label("MATERIAL")).padding([0.0, SPACE_1]).boxed()];
    for m in &detail.materials {
        let tip = if m.on {
            format!("Stop filtering by {}", m.name.to_lowercase())
        } else {
            format!("Only show {} and the other picked materials", m.name.to_lowercase())
        };
        let toggle = push(format!("{} {}", m.name, m.count), if m.on { Weight::Primary } else { Weight::Secondary })
            .small()
            .tooltip(tip)
            .on_press(Message::ToggleMaterial(m.key.clone()));
        let toggle: Element<'a, Message> = if m.on { toggle.icon(Mark::Check).into() } else { toggle.into() };
        cells.push(target::mark(toggle, target::id(target::MATERIAL, &m.name)));
    }
    if any_on {
        cells.push(push("Clear", Weight::Ghost).small().tooltip("Show every material").on_press(Message::ClearMaterials).into());
        if detail.unlisted > 0 {
            let note = format!("{} with no material listed hidden", detail.unlisted);
            cells.push(container(text(note).size(TEXT_LABEL).style(theme::faint)).padding([0.0, SPACE_1]).boxed());
        }
    }
    Some(container(row(cells).spacing(SPACE_2).align_y(iced::Center).wrap().vertical_spacing(SPACE_1)).padding([SPACE_1, SPACE_3]).width(Fill).boxed())
}

/// `Stores 21/23`: opens the stores and catalog settings.
pub fn stores_button<'a>(state: &'a State) -> Element<'a, Message> {
    let total = state.loaded.as_ref().map_or(0, |l| l.vendors.len());
    let shown = total - state.settings.excluded.iter().filter(|v| state.loaded.as_ref().is_some_and(|l| l.vendors.contains(v))).count();
    let label = if shown == total { "All stores".to_string() } else { format!("Stores {shown}/{total}") };
    button(text(label).size(TEXT_BODY).wrapping(text::Wrapping::None))
        .padding([SPACE_1, SPACE_2])
        .style(|theme: &Theme, status| theme::ghost(theme, status))
        .on_press(Message::OpenStores)
        .boxed()
}

/// The two fields of a chute's target descent band.
fn target_fields<'a>(ctx: &'a Ctx, band: (f64, f64), custom: bool) -> Element<'a, Message> {
    let low: Element<'a, Message> = unit_input("Target", band.0, Quantity::Velocity, &ctx.units)
        .label_width(46.0)
        .on_commit(|v| Message::Target(Band::Low, v))
        .on_scrub(|v| Message::Target(Band::Low, v))
        .into();
    let high: Element<'a, Message> = unit_input("to", band.1, Quantity::Velocity, &ctx.units)
        .label_width(18.0)
        .on_commit(|v| Message::Target(Band::High, v))
        .on_scrub(|v| Message::Target(Band::High, v))
        .into();
    let mut cells = vec![container(low).width(150).boxed(), container(high).width(122).boxed()];
    if custom {
        cells.push(push("Reset", Weight::Ghost).small().tooltip("Back to the default band").on_press(Message::ResetTarget).into());
    }
    row(cells).spacing(SPACE_2).align_y(iced::Center).boxed()
}

/// A column title, right-aligned over numbers.
fn title<'a>(label: String, width: Length, num: bool) -> Element<'a, Message> {
    let t = text(label).size(TEXT_LABEL).style(theme::muted).wrapping(text::Wrapping::None);
    match width {
        Length::Fixed(w) if num => container(t).width(w).align_right(w).boxed(),
        _ => container(t).width(width).boxed(),
    }
}

fn header<'a>(detail: &Detail) -> Element<'a, Message> {
    let mut cells: Vec<Element<'a, Message>> = vec![Space::new().width(EDGE_W + MARK_W).boxed(), title("Product".into(), Fill, false)];
    for c in &detail.columns {
        cells.push(title(c.title.clone(), Length::Fixed(c.width), c.num));
    }
    cells.push(title("Price $".into(), Length::Fixed(PRICE_W), true));
    cells.push(title("Store".into(), Length::Fixed(STORE_W), false));
    cells.push(Space::new().width(LINK_W).boxed());
    container(row(cells).spacing(SPACE_2).align_y(iced::Center)).padding([0.0, SPACE_3]).height(24).center_y(24).boxed()
}

/// The rows, exact matches first, then the near misses under their own rule.
fn rows<'a>(state: &'a State, detail: &Detail) -> Element<'a, Message> {
    let mut out: Vec<Element<'a, Message>> = Vec::new();
    let mut near_ruled = false;
    for r in &detail.rows {
        if r.near && !near_ruled {
            near_ruled = true;
            let note = text("Outside the fit tolerance: use one by updating the design to it").size(TEXT_LABEL).style(theme::faint);
            out.push(container(row![ui::label("CLOSE, NOT EXACT"), note].spacing(SPACE_3).align_y(iced::Center)).padding([SPACE_2, SPACE_3]).boxed());
        }
        let picked = state.picked.as_deref() == Some(r.id.as_str());
        let chosen = detail.chosen.as_deref() == Some(r.id.as_str());
        out.push(cand_row(r, &detail.columns, picked, chosen));
    }
    scrollable(column(out)).direction(theme::thin_scrollbar()).style(theme::scroll).width(Fill).height(Fill).boxed()
}

fn cell<'a>(c: &Cell, col: &Column) -> Element<'a, Message> {
    let warn = c.warn;
    let font = if col.num { MONO } else { theme::SANS };
    let value = text(c.text.clone()).font(font).size(TEXT_BODY).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).style(move |theme: &Theme| {
        let t = theme::tokens(theme);
        text::Style { color: Some(if warn { t.warn } else { t.ink }), selection: None }
    });
    let mut parts: Vec<Element<'a, Message>> = vec![value.boxed()];
    if let Some(note) = &c.note {
        parts.push(text(note.clone()).font(MONO).size(TEXT_LABEL).style(theme::faint).wrapping(text::Wrapping::None).boxed());
    }
    let content = row(parts).spacing(3).align_y(iced::Center);
    if col.num {
        container(content).width(col.width).align_right(col.width).boxed()
    } else {
        container(content).width(col.width).boxed()
    }
}

fn cand_row<'a>(r: &CandRow, columns: &[Column], picked: bool, chosen: bool) -> Element<'a, Message> {
    let mark: Element<'a, Message> = if !r.warnings.is_empty() {
        tip::hover(icon(Mark::Warning, Tone::Warn, 13.0), r.warnings.join("\n"))
    } else if chosen {
        tip::hover(icon(Mark::Check, Tone::Ok, 13.0), "The product chosen for this part")
    } else {
        Space::new().boxed()
    };
    let mut name: Vec<Element<'a, Message>> = vec![text(r.title.clone()).size(TEXT_BODY).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).boxed()];
    if let Some(v) = &r.variant {
        name.push(text(v.clone()).size(TEXT_LABEL + 1.0).style(theme::faint).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).boxed());
    }
    let full = match &r.variant {
        Some(v) => format!("{} \u{b7} {v}", r.title),
        None => r.title.clone(),
    };
    let product = tip::hover(row(name).spacing(SPACE_2).align_y(iced::Center).width(Fill).boxed(), full);
    let mut cells: Vec<Element<'a, Message>> = vec![container(mark).width(MARK_W).center_x(MARK_W).boxed(), container(product).width(Fill).boxed()];
    for (c, col) in r.cells.iter().zip(columns) {
        cells.push(cell(c, col));
    }
    let price = r.price.map_or_else(|| "owned".to_string(), |p| format!("{p:.2}"));
    cells.push(container(text(price).font(MONO).size(TEXT_BODY)).width(PRICE_W).align_right(PRICE_W).boxed());
    cells.push(
        container(text(r.store.clone()).size(TEXT_LABEL + 1.0).style(theme::muted).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End))
            .width(STORE_W)
            .boxed(),
    );
    let link: Element<'a, Message> = if r.url.is_empty() {
        Space::new().width(LINK_W).boxed()
    } else {
        icon_button(Mark::External, "Open the product page").width(LINK_W).on_press(Message::OpenUrl(r.url.clone())).into()
    };
    cells.push(link);
    let content =
        container(row(cells).spacing(SPACE_2).align_y(iced::Center)).padding([0.0, SPACE_3 - EDGE_W]).width(Fill).height(CONTROL_H).center_y(CONTROL_H);
    let edge = container(Space::new()).width(EDGE_W).height(CONTROL_H).style(move |theme: &Theme| container::Style {
        background: picked.then(|| Background::Color(theme::tokens(theme).accent)),
        ..container::Style::default()
    });
    let id = r.id.clone();
    let line = container(row![edge, content]).width(Fill).style(move |theme: &Theme| container::Style {
        background: picked.then(|| Background::Color(theme::tokens(theme).bg_300)),
        ..container::Style::default()
    });
    let hover = button(line).padding(0).width(Fill).on_press(Message::Pick(id.clone())).style(move |theme: &Theme, status| {
        let t = theme::tokens(theme);
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed) && !picked;
        button::Style { background: hot.then_some(Background::Color(t.bg_400)), text_color: t.ink, ..button::Style::default() }
    });
    mouse_area(hover)
        .on_enter(Message::Hover(Some(id.clone())))
        .on_exit(Message::Hover(None))
        .on_double_click(Message::Commit(id))
        .interaction(mouse::Interaction::Pointer)
        .boxed()
}

/// Nothing to list: why, and the one way out.
fn nothing<'a>(state: &'a State, detail: &Detail) -> Element<'a, Message> {
    let filtered = state.in_stock || !state.settings.excluded.is_empty() || !state.search.is_empty();
    match detail.mode {
        ListMode::Sheets => {
            let msg = if detail.any_sheet {
                "No sheet of this thickness holds the part with the current filters.".to_string()
            } else {
                format!("No {} {} sheet in the catalog.", detail.thickness, detail.material.to_lowercase())
            };
            let e = empty(msg).tone(Tone::Warn).mark(Mark::Warning);
            if detail.any_sheet && filtered {
                e.action("Show out-of-stock and all stores", Message::ClearFilters).into()
            } else if detail.premade > 0 {
                e.action("Buy premade", Message::SetMethod(detail.part, super::MethodPick::Premade)).into()
            } else {
                e.action("3D print instead", Message::SetMethod(detail.part, super::MethodPick::Print)).into()
            }
        }
        _ => {
            let e = empty(format!("No product matches {}.", detail.requirement)).tone(Tone::Warn).mark(Mark::Warning);
            if filtered {
                e.action("Show out-of-stock and all stores", Message::ClearFilters).into()
            } else {
                e.into()
            }
        }
    }
}

/// The action bar: the hovered (else picked) product and what it does to the design, and the buttons that use it.
pub fn actions<'a>(state: &'a State, ctx: &'a Ctx, d: &Derived) -> Option<Element<'a, Message>> {
    let detail = d.detail.as_ref()?;
    let buttons: Vec<Element<'a, Message>>;
    let summary: Element<'a, Message>;
    match detail.mode {
        ListMode::OwnStock | ListMode::Print | ListMode::Local | ListMode::Bay => return None,
        _ if detail.rows.is_empty() => return None,
        mode => {
            let shown_id = state.hover.as_deref().or(state.picked.as_deref());
            let shown = shown_id.and_then(|id| detail.rows.iter().find(|r| r.id == id));
            summary = match shown {
                Some(r) => {
                    let mut facts: Vec<String> = vec![r.store.clone(), r.price.map_or_else(|| "owned".to_string(), |p| format!("${p:.2}"))];
                    let preview = state.shown(ctx).filter(|p| Some(p.product.as_str()) == shown_id);
                    if let (Some(n), Some(now)) = (preview.and_then(|p| p.numbers), d.design) {
                        facts.push(mass_delta(n.mass - now.mass, ctx.units));
                        facts.push(format!("{:.2} cal ({:+.2})", n.margin, n.margin - now.margin));
                    } else if let (Some(dm), Some(dc)) = (r.dmass, r.dmargin) {
                        facts.push(mass_delta(dm, ctx.units));
                        facts.push(format!("{dc:+.2} cal"));
                    }
                    if let Some((rate, est)) = r.rate {
                        facts.push(format!("{}{}", if est { "~" } else { "" }, units::with_unit(rate, Quantity::Velocity, ctx.units)));
                    }
                    if let Some(cut) = &r.cut {
                        facts.push(format!("buy {cut}"));
                    }
                    column![
                        text(r.title.clone()).size(TEXT_BODY).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End),
                        text(facts.join(" \u{b7} "))
                            .font(MONO)
                            .size(TEXT_LABEL)
                            .style(theme::muted)
                            .wrapping(text::Wrapping::None)
                            .ellipsis(text::Ellipsis::End)
                    ]
                    .spacing(2)
                    .boxed()
                }
                None => text("Hover a product to preview it on the drawing. Click to pick it.").size(TEXT_BODY).style(theme::faint).boxed(),
            };
            let picked = state.picked.as_deref().and_then(|id| detail.rows.iter().find(|r| r.id == id));
            let reason = "Click a product in the list first";
            let mut out: Vec<Element<'a, Message>> = Vec::new();
            if let Some(url) = picked.map(|r| r.url.clone()).filter(|u| !u.is_empty()) {
                out.push(push("Product page", Weight::Ghost).on_press(Message::OpenUrl(url)).into());
            }
            if mode == ListMode::Sheets {
                let mut cut = push("Cut from this sheet", Weight::Primary).key("\u{21b5}").tooltip("Cut this part from the picked sheet stock");
                cut = if picked.is_some() { cut.on_press(Message::UseKeep) } else { cut.disabled(reason) };
                out.push(cut.into());
            } else if picked.is_some_and(|r| r.exact) {
                out.push(push("Use", Weight::Primary).key("\u{21b5}").tooltip("Record this product for the part").on_press(Message::UseKeep).into());
            } else {
                let near = picked.is_some_and(|r| r.near);
                let mut keep = push("Use as drawn", Weight::Secondary).tooltip("Record this product. The design keeps its own numbers.");
                keep = match picked {
                    None => keep.disabled(reason),
                    Some(_) if near => keep.disabled("A near miss only fits once the design moves to it"),
                    Some(_) => keep.on_press(Message::UseKeep),
                };
                let mut apply = push("Use and update design", Weight::Primary)
                    .key("\u{21b5}")
                    .tooltip("Record this product and write its dimensions into the design. One undo step.");
                apply = if picked.is_some() { apply.on_press(Message::Apply) } else { apply.disabled(reason) };
                out.push(keep.into());
                out.push(apply.into());
            }
            buttons = out;
        }
    }
    let bar = row![container(summary).width(Fill), row(buttons).spacing(SPACE_2).align_y(iced::Center)].spacing(SPACE_3).align_y(iced::Center);
    Some(column![rule(), container(bar).padding([0.0, SPACE_3]).height(BAR_H - 1.0).center_y(BAR_H - 1.0).width(Fill).style(theme::panel)].boxed())
}
