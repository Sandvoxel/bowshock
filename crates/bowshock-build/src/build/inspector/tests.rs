use super::*;
use crate::build::BuildCtx;
use crate::drag::Drags;

fn send(state: &mut State, ctx: &mut Ctx, message: Message) {
    let mut drag = Drags::default();
    let _ = state.update(message, &mut BuildCtx::new(ctx, &mut drag));
}

#[test]
fn description_and_tags_edit_the_document_info() {
    let (mut state, mut ctx) = (State::new(), Ctx::default());
    send(&mut state, &mut ctx, Message::RocketDescription("Dual-deploy bay".into()));
    assert_eq!(ctx.doc.rocket().info.description, "Dual-deploy bay");
    assert_eq!(ctx.doc.undo_label(), Some("Edit description"));
    ctx.doc.undo();
    assert_eq!(ctx.doc.rocket().info.description, "");
    assert!(!ctx.doc.can_undo());

    send(&mut state, &mut ctx, Message::RocketTags(" a, b ,, c ".into()));
    assert_eq!(ctx.doc.rocket().info.tags, ["a", "b", "c"]);
    assert_eq!(ctx.doc.undo_label(), Some("Edit tags"));
    ctx.doc.undo();
    assert!(ctx.doc.rocket().info.tags.is_empty());
    assert!(!ctx.doc.can_undo());
}

#[test]
fn publisher_fields_set_and_clear_the_vendor() {
    let (mut state, mut ctx) = (State::new(), Ctx::default());
    send(&mut state, &mut ctx, Message::Publisher(PublisherField::Manufacturer, "Acme".into()));
    send(&mut state, &mut ctx, Message::Publisher(PublisherField::Price, "12.5".into()));
    send(&mut state, &mut ctx, Message::Publisher(PublisherField::Price, "12.x".into()));
    send(&mut state, &mut ctx, Message::Publisher(PublisherField::Fits, "54 mm, 75 mm".into()));
    let vendor = ctx.doc.rocket().info.vendor.clone().expect("vendor set");
    assert_eq!((vendor.manufacturer.as_str(), vendor.price_usd), ("Acme", Some(12.5)));
    assert_eq!(vendor.fits, ["54 mm", "75 mm"]);
    send(&mut state, &mut ctx, Message::Publisher(PublisherField::Price, String::new()));
    send(&mut state, &mut ctx, Message::Publisher(PublisherField::Fits, String::new()));
    send(&mut state, &mut ctx, Message::Publisher(PublisherField::Manufacturer, String::new()));
    assert_eq!(ctx.doc.rocket().info.vendor, None);
}
