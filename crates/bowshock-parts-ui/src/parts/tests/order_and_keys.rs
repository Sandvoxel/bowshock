//! Marking the order and keyboard handling.

use super::*;
use bowshock_app_core::document::Document;
use bowshock_model::{ClusterLayout, InternalKind, MotorCluster, PartKind, SaveInfo};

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
    assert_eq!(left, 0, "the bought parts are owned now");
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

const SHORT: &str = "test:stock:short";
const LONG: &str = "test:stock:long";
const OTHER: &str = "test:other:0";

fn receipt_screen(ctx: &mut Ctx, path: &std::path::Path) -> State {
    let catalog = Catalog::from_json(
        br#"{"generated":"","parts":[
        {"id":"test:stock:short","vendor":"test","title":"Tube stock","variant":"Short","url":"","price_usd":6,"category":"body_tube","dims":{"length_m":0.5}},
        {"id":"test:stock:long","vendor":"test","title":"Tube stock","variant":"Long","url":"","price_usd":10,"category":"body_tube","dims":{"length_m":1.0}},
        {"id":"test:other:0","vendor":"test","title":"Other stock","url":"","price_usd":8,"category":"body_tube","dims":{"length_m":0.5}}
    ]}"#,
    )
    .expect("catalog");
    let mut state = State::new();
    state.paths.inventory = Some(path.to_path_buf());
    let boot = Boot { active: Active::cached(catalog), inventory: Inventory::load(path), settings: Ok(Settings::default()) };
    let _ = state.update(Message::Booted(Some(boot)), ctx);
    state
}

fn choose_product(rocket: &mut Rocket, part: PartId, product: &str) {
    assert!(rocket.set_sourcing(part, Some(Choice { product: Some(product.to_string()), ..Choice::default() })));
}

fn purchases(state: &State, ctx: &Ctx) -> BTreeMap<String, (u32, Vec<PartId>)> {
    derived(state, ctx).order.lines.iter().filter_map(|l| Some((l.product.clone()?, (l.qty, l.for_parts.clone())))).collect()
}

#[test]
fn substituted_stock_is_received_once_even_after_undo_and_first_save() {
    let path = temp("received-substitute");
    let mut ctx = Ctx::new();
    let parts = ctx.doc.edit("Choose short stock", |r| {
        let parts = [0, 1].map(|i| r.insert(i, PartKind::BodyTube { length: 0.45, diameter: 0.08 }).unwrap());
        for &part in &parts {
            choose_product(r, part, SHORT);
        }
        parts
    });
    let mut state = receipt_screen(&mut ctx, &path);
    assert_eq!(purchases(&state, &ctx), [(LONG.to_owned(), (1, parts.to_vec()))].into());
    assert!(ctx.doc.rocket().info.id.is_empty());

    let _ = state.update(Message::MarkOrdered, &mut ctx);
    let inventory = Inventory::load(&path).unwrap();
    let [item] = inventory.items.as_slice() else { panic!("one long tube was received") };
    assert_eq!((item.catalog_id.as_deref(), item.qty), (Some(LONG), 1));
    for part in parts {
        assert_eq!(choice(&ctx, part).and_then(|c| c.inventory), Some(item.id));
    }
    let _ = state.update(Message::MarkOrdered, &mut ctx);
    assert_eq!(state.inventory, inventory);

    assert_eq!(ctx.doc.undo().as_deref(), Some("Mark parts ordered"));
    for part in parts {
        assert!(choice(&ctx, part).is_some_and(|c| c.product.as_deref() == Some(SHORT) && c.inventory.is_none()));
    }
    assert!(purchases(&state, &ctx).is_empty());
    let _ = state.update(Message::MarkOrdered, &mut ctx);
    assert_eq!(Inventory::load(&path).unwrap(), inventory);

    let id = ctx.doc.rocket().info.id.clone();
    let file = path.with_extension("bowshock");
    ctx.doc.save_as(&file, &SaveInfo::anonymous()).unwrap();
    let mut reopened = Ctx::new();
    reopened.doc = Document::open(&file).unwrap();
    assert_eq!(reopened.doc.rocket().info.id, id);
    let mut screen = receipt_screen(&mut reopened, &path);
    assert!(purchases(&screen, &reopened).is_empty());
    let _ = screen.update(Message::MarkOrdered, &mut reopened);
    assert_eq!(Inventory::load(&path).unwrap(), inventory);
}

#[test]
fn a_pre_id_file_remembers_receipts_when_reopened_before_its_first_save() {
    let path = temp("received-legacy");
    let file = path.with_extension("bowshock");
    let mut rocket = Rocket::default();
    let part = rocket.insert(0, PartKind::BodyTube { length: 0.45, diameter: 0.08 }).unwrap();
    choose_product(&mut rocket, part, SHORT);
    std::fs::write(&file, rocket.to_file(&SaveInfo::anonymous())).unwrap();

    let mut ctx = Ctx::new();
    ctx.doc = Document::open(&file).unwrap();
    let mut state = receipt_screen(&mut ctx, &path);
    assert_eq!(purchases(&state, &ctx), [(SHORT.to_owned(), (1, vec![part]))].into());
    let _ = state.update(Message::MarkOrdered, &mut ctx);
    let inventory = Inventory::load(&path).unwrap();

    ctx.doc = Document::open(&file).unwrap();
    assert!(ctx.doc.rocket().info.id.is_empty(), "the receipt didn't modify the rocket file");
    let state = receipt_screen(&mut ctx, &path);
    assert!(purchases(&state, &ctx).is_empty());
    ctx.doc.save(&SaveInfo::anonymous()).unwrap();

    ctx.doc = Document::open(&file).unwrap();
    let mut state = receipt_screen(&mut ctx, &path);
    assert!(purchases(&state, &ctx).is_empty());
    let _ = state.update(Message::MarkOrdered, &mut ctx);
    assert_eq!(Inventory::load(&path).unwrap(), inventory);
}

#[test]
fn mixed_stock_credits_only_its_cuts_and_never_hides_added_quantity_or_a_changed_product() {
    let path = temp("received-cluster");
    let mut ctx = Ctx::new();
    let (body, mount) = ctx.doc.edit("Choose stock for a cluster", |r| {
        let body = r.insert(0, PartKind::BodyTube { length: 0.9, diameter: 0.1016 }).unwrap();
        let mount = r
            .attach_internal(body, 0.1, InternalKind::InnerTube { outer_diameter: 0.041, thickness: 0.0015, length: 0.45, motor_mount: true, overhang: 0.0 })
            .unwrap();
        assert!(r.set_cluster(mount, Some(MotorCluster::new(ClusterLayout::Ring, 3))));
        choose_product(r, body, LONG);
        choose_product(r, mount, SHORT);
        (body, mount)
    });
    let mut state = receipt_screen(&mut ctx, &path);
    assert_eq!(purchases(&state, &ctx), [(SHORT.to_owned(), (1, vec![mount])), (LONG.to_owned(), (2, vec![body, mount])),].into());
    let _ = state.update(Message::MarkOrdered, &mut ctx);
    assert!(purchases(&state, &ctx).is_empty());

    ctx.doc.edit("Add one tube", |r| assert!(r.set_cluster(mount, Some(MotorCluster::new(ClusterLayout::Ring, 4)))));
    assert_eq!(purchases(&state, &ctx), [(SHORT.to_owned(), (1, vec![mount]))].into());
    let _ = state.update(Message::MarkOrdered, &mut ctx);
    assert!(purchases(&state, &ctx).is_empty());
    let inventory = Inventory::load(&path).unwrap();
    assert_eq!(inventory.items.iter().find(|item| item.catalog_id.as_deref() == Some(SHORT)).unwrap().qty, 2);

    ctx.doc.edit("Use a different product", |r| choose_product(r, mount, OTHER));
    assert_eq!(purchases(&state, &ctx), [(OTHER.to_owned(), (4, vec![mount]))].into());
    ctx.doc.undo().expect("undo changed product");
    assert!(purchases(&state, &ctx).is_empty());
}

#[test]
fn failed_receipt_save_does_not_change_inventory_or_sourcing() {
    let (mut ctx, mut state) = example();
    let path = temp("receipt-write-failure");
    std::fs::create_dir_all(&path).unwrap();
    state.paths.inventory = Some(path);
    let _ = state.update(Message::Suggest, &mut ctx);
    let inventory = state.inventory.clone();
    let before = ctx.doc.rocket().clone();
    let revision = ctx.doc.revision();

    let _ = state.update(Message::MarkOrdered, &mut ctx);

    assert_eq!(state.inventory, inventory);
    assert_eq!(ctx.doc.rocket(), &before);
    assert_eq!(ctx.doc.revision(), revision);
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
