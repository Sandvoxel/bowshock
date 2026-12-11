//! Marking the order and keyboard handling.

use super::*;

#[test]
fn marking_the_order_moves_its_lines_into_the_saved_inventory_and_points_the_choices_at_them() {
    let (mut ctx, mut state) = example();
    let path = temp("ordered");
    state.paths.inventory = Some(path.clone());
    let _ = state.update(Message::Suggest, &mut ctx);
    let lines = derived(&state, &ctx).order.lines.iter().filter(|l| l.product.is_some()).count();
    assert!(lines > 0, "the suggestion buys something");

    let _ = state.update(Message::MarkOrdered, &mut ctx);

    assert!(!state.inventory.items.is_empty());
    assert_eq!(Inventory::load(&path).expect("saved"), state.inventory);
    let left = derived(&state, &ctx).order.lines.iter().filter(|l| l.product.is_some()).count();
    assert!(left < lines, "{left} lines left of {lines}: the bought parts are owned now");
    assert!(ctx.doc.rocket().sourcing().values().any(|c| c.inventory.is_some()));
}

#[test]
fn an_unreadable_inventory_is_never_overwritten() {
    let (mut ctx, mut state) = example();
    let path = temp("unreadable");
    std::fs::write(&path, b"{ not json").expect("write");
    state.paths.inventory = Some(path.clone());
    state.inventory_error = Some("corrupt".to_string());
    let _ = state.update(Message::Suggest, &mut ctx);
    let before = ctx.doc.rocket().clone();
    let _ = state.update(Message::MarkOrdered, &mut ctx);
    assert_eq!(*ctx.doc.rocket(), before);
    assert_eq!(std::fs::read(&path).expect("still there"), b"{ not json");
}

#[test]
fn escape_drops_the_pick_then_the_selection() {
    let (mut ctx, mut state, part) = chute();
    let id = derived(&state, &ctx).detail.as_ref().expect("detail").rows[0].id.clone();
    let _ = state.update(Message::Pick(id), &mut ctx);
    let esc = keyboard::Key::Named(keyboard::key::Named::Escape);
    let m = state.on_key(&esc, keyboard::Modifiers::default(), &ctx).expect("a message");
    let _ = state.update(m, &mut ctx);
    assert!(state.picked.is_none());
    assert_eq!(ctx.selection.part(), Some(part));
    let m = state.on_key(&esc, keyboard::Modifiers::default(), &ctx).expect("a message");
    let _ = state.update(m, &mut ctx);
    assert_eq!(ctx.selection, Selection::None);
}

#[test]
fn the_screen_builds_before_and_after_the_catalog_loads() {
    let ctx = Ctx::new();
    let _ = State::new().view(&ctx);
    let (ctx, state) = example();
    let _ = state.view(&ctx);
    let (ctx, state, _) = chute();
    let _ = state.view(&ctx);
}
