//! The Scale overlay: multiply the whole rocket (or the selected parts) by one factor as a single undo step, from the Inspector's More menu or the part menu.
//! State lives in [`Ctx::scale`]; for the whole rocket a *Target length* field gives the factor as target / current length.

use bowshock_model::Rocket;
use iced::widget::{column, row, text, text_input, Space};
use iced::{Element, Fill, Widget};

use crate::app::overlay::ScaleDialog;
use crate::app::{Ctx, Message as AppMessage};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{CONTROL_H, SPACE_2, SPACE_3, TEXT_BODY};
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::field::{checkbox, labeled};

/// Text-input id of the factor field, so the overlay can focus it when it opens.
pub const FACTOR_ID: &str = "scale-factor";
pub(super) const TARGET_ID: &str = "scale-target";

/// Messages of the overlay.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// Open it for the whole rocket.
    OpenWhole,
    /// Open it for the selected parts.
    OpenParts,
    /// The factor text changed.
    Factor(String),
    /// The target length text changed.
    Target(String),
    /// The "Scale mass overrides" checkbox.
    Masses(bool),
    /// Apply and close.
    Apply,
    /// Close without applying.
    Close,
}

/// Carries out a message of the overlay.
pub fn update(ctx: &mut Ctx, scale: &mut Option<ScaleDialog>, message: Message) -> iced::Task<AppMessage> {
    let unit = Quantity::Length.unit_for(ctx.settings.units);
    let length = ctx.doc.rocket().length();
    match message {
        Message::OpenWhole => {
            if !ctx.doc.rocket().instances().is_empty() {
                ctx.notify("Ungroup the assemblies to scale the whole rocket");
                return iced::Task::none();
            }
            *scale = Some(ScaleDialog::whole(ctx));
            return focus_factor();
        }
        Message::OpenParts => {
            let parts = ctx.selected_parts();
            if let Some(&member) = parts.iter().find(|&&id| ctx.is_member(id)) {
                bowshock_build::assembly::refuse_member(ctx, member);
                return iced::Task::none();
            }
            if !parts.is_empty() {
                *scale = Some(ScaleDialog::parts(parts));
                return focus_factor();
            }
        }
        Message::Factor(text) => {
            if let Some(d) = scale.as_mut() {
                d.set_factor(text, length, unit);
            }
        }
        Message::Target(text) => {
            if let Some(d) = scale.as_mut().filter(|d| d.parts.is_none()) {
                d.set_target(text, length, unit);
            }
        }
        Message::Masses(on) => {
            if let Some(d) = scale.as_mut() {
                d.masses = on;
            }
        }
        Message::Close => *scale = None,
        Message::Apply => {
            let Some(dialog) = scale.as_ref() else { return iced::Task::none() };
            let Ok(factor) = dialog.value(length, unit) else { return iced::Task::none() };
            let whole = dialog.parts.is_none();
            let (scope, masses) = (dialog.scope(), dialog.masses);
            *scale = None;
            let changed = ctx.doc.edit(&format!("Scale ×{factor:.3}"), |r: &mut Rocket| r.scale(factor, &scope, masses));
            if changed > 0 && whole {
                ctx.camera_fit = true;
            }
            ctx.notify(match (whole, changed) {
                (_, 0) => "Nothing to scale".to_string(),
                (true, _) => format!("Scaled the rocket ×{factor:.3}"),
                (false, n) => format!("Scaled {n} part{} ×{factor:.3}", if n == 1 { "" } else { "s" }),
            });
        }
    }
    iced::Task::none()
}

/// Focuses the factor field with its text selected, so typing replaces it.
fn focus_factor() -> iced::Task<AppMessage> {
    iced::Task::batch([iced::widget::operation::focus(FACTOR_ID), iced::widget::operation::text_input::select_all(FACTOR_ID)])
}

/// The overlay: a dimmed backdrop that takes every click and a centred card; `None` while it is closed.
pub fn view<'a>(ctx: &'a Ctx, scale: &'a Option<ScaleDialog>) -> Option<Element<'a, AppMessage>> {
    let dialog = scale.as_ref()?;
    let unit = Quantity::Length.unit_for(ctx.settings.units);
    let wrap = AppMessage::Scale;
    let nothing = || AppMessage::Chrome(bowshock_chrome::chrome::Message::Nothing);
    let blurb = text(if dialog.parts.is_none() {
        "Scales dimensions and positions together. Angles, counts, materials and motors stay unchanged."
    } else {
        "Scales the selected parts' dimensions. Their positions stay; parts behind them move to follow."
    })
    .size(TEXT_BODY)
    .style(theme::muted);
    fn field<'a>(value: &'a str, on_input: fn(String) -> Message, id: &'static str) -> Element<'a, AppMessage> {
        text_input("", value)
            .id(id)
            .on_input(move |s| AppMessage::Scale(on_input(s)))
            .on_submit(AppMessage::Scale(Message::Apply))
            .size(TEXT_BODY)
            .font(MONO)
            .padding([CONTROL_H / 2.0 - 10.0, SPACE_2])
            .style(theme::input)
            .boxed()
    }
    let mut fields: Vec<Element<'_, AppMessage>> = vec![labeled("Factor", field(&dialog.factor, Message::Factor, FACTOR_ID))];
    let length = ctx.doc.rocket().length();
    let value = dialog.value(length, unit);
    if dialog.parts.is_none() {
        let target = row![field(&dialog.target, Message::Target, TARGET_ID), text(unit.symbol).size(TEXT_BODY).style(theme::muted)]
            .spacing(SPACE_2)
            .align_y(iced::Center)
            .boxed();
        fields.push(labeled("Target length", target));
    }
    let valid = value.is_ok();
    match value {
        Ok(f) if dialog.parts.is_none() => {
            let (a, b) = (bowshock_ui::units::format_in(length, unit), bowshock_ui::units::format_in(length * f, unit));
            fields.push(text(format!("{a} → {b} {}", unit.symbol)).size(TEXT_BODY).font(MONO).style(theme::muted).boxed());
        }
        Err(error) => fields.push(text(error.to_string()).size(TEXT_BODY).style(theme::colored(|t| t.err)).boxed()),
        Ok(_) => {}
    }
    fields.push(checkbox("Scale mass overrides", dialog.masses, move |on| wrap(Message::Masses(on))));
    let cancel: Element<'_, AppMessage> = button("Cancel", Weight::Secondary).key("Esc").on_press(wrap(Message::Close)).into();
    let mut apply = button("Apply", Weight::Primary).key("↵");
    if valid {
        apply = apply.on_press(wrap(Message::Apply));
    }
    let apply: Element<'_, AppMessage> = apply.into();
    let buttons = row![Space::new().width(Fill), cancel, apply].spacing(SPACE_2).align_y(iced::Center);
    let body = column![blurb, column(fields).spacing(SPACE_2)].spacing(SPACE_3 + 2.0).boxed();
    Some(bowshock_ui::widgets::modal::modal(heading(dialog), body, buttons.boxed(), 440.0, nothing(), nothing()))
}

/// The overlay's title: what is being scaled.
fn heading(dialog: &ScaleDialog) -> String {
    match dialog.parts.as_deref() {
        None => "Scale rocket".to_string(),
        Some([_]) => "Scale part".to_string(),
        Some(ids) => format!("Scale {} parts", ids.len()),
    }
}
