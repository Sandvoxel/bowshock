//! What the inspector does with references between fields (design/components/UnitInput, *References*): pick mode, committing a
//! formula, the *Replace formula with a value?* question, converting a broken formula, and the `→ N` dependants list. The
//! formulas themselves are the document's (`bowshock_model::Formula`); the transient state (pick mode, the pending insert, the
//! error under a field) is `ctx.refs`.

use crate::build::BuildCtx;
use bowshock_model::{FieldRef, FormulaError};
use iced::Task;

use super::Message;
use bowshock_app_core::refs::{self, dim_quantity};
use bowshock_app_core::{Action, Ctx, Selection};
use bowshock_ui::units::{self, Unit};

/// Whether `message` is one of the reference messages this module handles.
pub fn handles(message: &Message) -> bool {
    matches!(
        message,
        Message::PickMode(_)
            | Message::PickField(_)
            | Message::PickMenuClose
            | Message::Formula(..)
            | Message::ScrubFormula(_)
            | Message::ReplaceFormula(..)
            | Message::ConvertFormula(_)
            | Message::Dependants(_)
            | Message::Jump(_)
    )
}

/// Handles a reference message.
pub fn update(message: Message, ctx: &mut BuildCtx<'_>) -> Task<Action<Message>> {
    // Nothing edits the rocket while a drag has it open.
    let editing = !ctx.doc.dragging() && !ctx.drag.active();
    match message {
        Message::PickMode(Some(target)) => ctx.refs.start(target),
        Message::PickMode(None) => ctx.refs.end(),
        Message::PickField(reference) => ctx.core.refs.pick(ctx.core.doc.rocket(), reference),
        Message::PickMenuClose => ctx.refs.close_menu(),
        Message::Formula(target, text, unit) if editing => commit(ctx, target, &text, unit),
        Message::ScrubFormula(target) => ctx.refs.confirm = Some(target),
        Message::ReplaceFormula(target, replace) => {
            ctx.refs.confirm = None;
            if replace && editing {
                ctx.doc.edit("Replace formula with value", |r| r.clear_formula(target.part, target.dim));
            }
        }
        Message::ConvertFormula(target) if editing => {
            ctx.refs.error = None;
            ctx.doc.edit("Convert formula to value", |r| r.clear_formula(target.part, target.dim));
        }
        Message::Dependants(source) => ctx.refs.dependants = (ctx.refs.dependants != Some(source)).then_some(source),
        Message::Jump(target) => {
            ctx.refs.dependants = None;
            ctx.selection = Selection::Part(target.part);
            return Task::done(Action::Own(Message::Focus(target.dim)));
        }
        _ => {}
    }
    Task::none()
}

/// A formula was typed into `target`: store it, or say why not and keep the last valid value.
fn commit(ctx: &mut Ctx, target: FieldRef, text: &str, unit: &'static Unit) {
    ctx.refs.error = None;
    ctx.refs.confirm = None;
    let quantity = dim_quantity(target.dim);
    let expr = match units::parse_formula(text, quantity, unit) {
        Ok(expr) => expr,
        Err(message) => {
            ctx.refs.error = Some((target, message));
            return;
        }
    };
    let result = ctx.doc.edit("Edit formula", |r| r.set_formula(target.part, target.dim, expr));
    if let Err(error) = result {
        let rocket = ctx.doc.rocket();
        let kept = rocket.dim(target.part, target.dim).map(|v| units::format(v, quantity, &ctx.units).0);
        let kept = kept.map(|v| format!(" The last valid value ({v}) is kept.")).unwrap_or_default();
        let message = match error {
            FormulaError::Circular { target, referenced } => format!("Circular: {}{kept}", refs::circular_message(rocket, target, referenced)),
            FormulaError::NoSuchField(r) => {
                let name = rocket.kind_of(r.part).map(|p| p.name()).unwrap_or_else(|| "That part".to_string());
                format!("Broken reference: {name} has no {}.{kept}", refs::dim_name(rocket, r.part, r.dim).to_lowercase())
            }
            other => format!("{other}.{kept}"),
        };
        ctx.refs.error = Some((target, message));
    }
}
