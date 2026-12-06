//! Preferences > Checks: every warning and verdict the app raises, one row each, with an on/off switch and, where the check judges a
//! number, its threshold in the user's units. A row that differs from the default has a Reset; the page has a Reset all. The checks
//! that make a flight impossible are listed as locked rows. The stability bands are a property of each rocket, so this page links to
//! them instead of repeating them.

use iced::widget::{column, container, row, text, Space};
use iced::{Center, Element, Fill, Widget};

use super::{card, group, Message};
use bowshock_app_core::checks::{Group, Id};
use bowshock_app_core::Ctx;
use bowshock_ui::theme;
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY};
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::field::checkbox;
use bowshock_ui::widgets::tip;
use bowshock_ui::widgets::unit_input::unit_input;

/// Width of the threshold column, its field and the Reset button.
const THRESHOLD_W: f32 = 150.0;
const FIELD_W: f32 = 112.0;
const RESET_W: f32 = 48.0;

/// What the page says under its head.
pub const NOTE: &str = "A check that is off is not counted in the status strip and shows no note in the Inspector. Thresholds apply to every rocket.";

/// What the stability row's link says.
pub const BANDS_NOTE: &str = "Marginal, stable and over-stable limits belong to each rocket: Inspector, Rocket, Stability limits.";

/// One row: the name and what it says, then the threshold (a blank slot when the check has none, so the switches line up), the
/// switch and Reset.
fn check_row<'a>(ctx: &'a Ctx, id: Id) -> Element<'a, Message> {
    let names = column![text(id.label()).size(TEXT_BODY).style(theme::ink), text(id.note()).size(12.0).style(theme::muted)].spacing(2).width(Fill);
    let threshold: Element<'a, Message> = match id.threshold().filter(|_| !id.locked()) {
        Some(t) => {
            let field = unit_input(t.label, ctx.checks.value(id), t.quantity, &ctx.units).label_width(0.0).on_commit(move |v| Message::CheckValue(id, v));
            let mut line = row![container(field).width(FIELD_W)].spacing(SPACE_1).align_y(Center);
            if !t.suffix.is_empty() {
                line = line.push(text(t.suffix).size(12.0).style(theme::muted).boxed());
            }
            tip::hover(container(line).width(THRESHOLD_W).boxed(), t.label)
        }
        None => Space::new().width(THRESHOLD_W).height(1).boxed(),
    };
    let controls: Element<'a, Message> = if id.locked() {
        text("Always on").size(12.0).style(theme::faint).boxed()
    } else {
        let on = checkbox("On", ctx.checks.on(id), move |on| Message::CheckOn(id, on));
        let reset: Element<'a, Message> = if ctx.checks.is_default(id) {
            Space::new().width(RESET_W).height(1).boxed()
        } else {
            button("Reset", Weight::Ghost).small().tooltip("Back to the default").on_press(Message::CheckReset(id)).width(RESET_W).into()
        };
        row![on, reset].spacing(SPACE_1).align_y(Center).boxed()
    };
    let body = row![names, threshold, controls].spacing(SPACE_2).align_y(Center);
    container(body).padding([SPACE_2 + 2.0, SPACE_3]).width(Fill).boxed()
}

/// One check as a card of its own (the search results).
pub fn card_of<'a>(ctx: &'a Ctx, id: Id) -> Element<'a, Message> {
    card(vec![check_row(ctx, id)])
}

/// The rows of one group, with the link to the stability bands under the stability row.
fn rows<'a>(ctx: &'a Ctx, which: Group, locked: bool) -> Vec<Element<'a, Message>> {
    let mut out = Vec::new();
    for id in Id::ALL.into_iter().filter(|id| id.group() == which && id.locked() == locked) {
        out.push(check_row(ctx, id));
        if id == Id::Stability {
            let link = button("Stability limits…", Weight::Ghost).small().on_press(Message::StabilityLimits);
            let link: Element<'a, Message> = link.into();
            out.push(
                container(row![text(BANDS_NOTE).size(12.0).style(theme::muted).width(Fill), link].spacing(SPACE_3).align_y(Center))
                    .padding([SPACE_2, SPACE_3])
                    .width(Fill)
                    .boxed(),
            );
        }
    }
    out
}

/// The page body.
pub fn view(ctx: &Ctx) -> Element<'_, Message> {
    let reset_all = {
        let b = button("Reset all to default", Weight::Secondary).on_press(Message::CheckResetAll);
        let b = if ctx.checks.all_default() { b.disabled("Every check is as shipped") } else { b };
        Element::from(b)
    };
    let head = row![text(NOTE).size(12.0).style(theme::muted).width(Fill), reset_all].spacing(SPACE_3).align_y(Center);
    column![
        head,
        group("FLIGHT: STATUS STRIP AND INSPECTOR", card(rows(ctx, Group::Flight, false)), None),
        group("SIMULATE: RESULTS", card(rows(ctx, Group::Simulate, false)), None),
        group("BUILD: THE STATUS STRIP", card(rows(ctx, Group::Build, false)), None),
        group("CANNOT BE SWITCHED OFF", card(rows(ctx, Group::Build, true)), None),
    ]
    .spacing(SPACE_3 + 4.0)
    .boxed()
}
