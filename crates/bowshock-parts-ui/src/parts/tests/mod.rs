//! Tests of the Parts screen.

use super::*;
use bowshock_model::Rocket;
use bowshock_parts::require::{needs, NeedKind};
use bowshock_parts::Choice;

const EXAMPLE: &[u8] = include_bytes!("../../../../bowshock/assets/examples/hpr_l1_cert.bowshock");

/// A context with the example rocket (physics synced) and a screen with the built-in catalog loaded.
fn example() -> (Ctx, State) {
    let mut ctx = Ctx::new();
    ctx.doc.replace(Rocket::from_bytes(EXAMPLE).expect("example loads"), None);
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.units, false);
    let mut state = State::new();
    let boot = Boot { active: Active::bundled(), inventory: Ok(Inventory::default()), settings: Ok(Settings::default()) };
    let _ = state.update(Message::Booted(Some(boot)), &mut ctx);
    (ctx, state)
}

/// The example with its main chute selected.
fn chute() -> (Ctx, State, PartId) {
    let (mut ctx, mut state) = example();
    let part = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Chute { .. })).expect("the example has a chute").part;
    let _ = state.update(Message::Select(Some(part)), &mut ctx);
    (ctx, state, part)
}

fn choice(ctx: &Ctx, part: PartId) -> Option<Choice> {
    ctx.doc.rocket().sourcing().get(&part).cloned()
}

fn derived(state: &State, ctx: &Ctx) -> Rc<Derived> {
    state.derived(ctx).expect("catalog loaded")
}

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("bowshock-parts-ui-ui-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir.join("inventory.json")
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("bowshock-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The triangles of a binary STL.
fn stl_triangles(bytes: &[u8]) -> Vec<[[f32; 3]; 3]> {
    let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    assert_eq!(bytes.len(), 84 + 50 * count);
    let f = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    (0..count).map(|i| std::array::from_fn(|v| std::array::from_fn(|c| f(84 + 50 * i + 12 + 12 * v + 4 * c)))).collect()
}

/// The size of the mesh's bounding box, which must start at the origin.
fn stl_extent(tris: &[[[f32; 3]; 3]]) -> [f64; 3] {
    std::array::from_fn(|c| {
        let hi = tris.iter().flatten().map(|p| f64::from(p[c])).fold(f64::MIN, f64::max);
        let lo = tris.iter().flatten().map(|p| f64::from(p[c])).fold(f64::MAX, f64::min);
        assert!(lo.abs() < 1e-3, "starts at the origin, axis {c}: {lo}");
        hi
    })
}

/// Every edge of the mesh is used once each way: a closed surface, wound consistently.
fn assert_closed(tris: &[[[f32; 3]; 3]]) {
    let key = |p: [f32; 3]| p.map(|v| (f64::from(v) * 1000.0).round() as i64);
    let mut edges: std::collections::HashMap<([i64; 3], [i64; 3]), i32> = std::collections::HashMap::new();
    for t in tris {
        for i in 0..3 {
            *edges.entry((key(t[i]), key(t[(i + 1) % 3]))).or_default() += 1;
        }
    }
    for (&(a, b), &n) in &edges {
        assert_eq!(n, 1, "edge {a:?}->{b:?} used {n} times");
        assert_eq!(edges.get(&(b, a)), Some(&1), "edge {a:?}->{b:?} has no partner");
    }
}

mod bay;
mod materials;
mod order_and_keys;
mod part_files;
mod selection;
mod top_strip;
