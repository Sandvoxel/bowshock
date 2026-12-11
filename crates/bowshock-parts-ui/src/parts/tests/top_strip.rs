//! The live preview of a manufactured part.

use super::*;

/// The example with a 50 mm shoulder on its nose cone, and the screen on it.
fn shouldered() -> (Ctx, State) {
    let mut ctx = Ctx::new();
    ctx.doc.replace(Rocket::from_bytes(include_bytes!("../../../../bowshock/scripts/fixtures/print-shoulder.bowshock")).expect("the fixture loads"), None);
    ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.units, false);
    let mut state = State::new();
    let boot = Boot { active: Active::bundled(), inventory: Ok(Inventory::default()), settings: Ok(Settings::default()) };
    let _ = state.update(Message::Booted(Some(boot)), &mut ctx);
    (ctx, state)
}

fn preview_of(state: &State, ctx: &Ctx) -> Option<Rc<preview::Preview>> {
    state.manufactured_preview(ctx, &derived(state, ctx))
}

fn solid_of(p: &preview::Preview) -> &preview::Solid {
    match p {
        preview::Preview::Solid(s) => s,
        other => panic!("not a solid preview: {other:?}"),
    }
}

#[test]
fn the_top_strip_previews_a_part_to_print_and_the_rocket_when_it_is_bought() {
    let (mut ctx, mut state) = shouldered();
    let nose = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Nose { .. })).expect("a nose cone").part;
    let _ = state.update(Message::Select(Some(nose)), &mut ctx);
    // Bought: the rocket drawing.
    assert!(preview_of(&state, &ctx).is_none());
    let _ = state.update(Message::SetMethod(nose, MethodPick::Print), &mut ctx);
    let one = preview_of(&state, &ctx).expect("a preview");
    let s = solid_of(&one);
    assert!(s.revolved && s.instances.len() == 1 && s.title.contains("3D print") && s.title.contains("1 piece"), "{}", s.title);
    // The mesh is the export's: its triangles are those of the piece, and the cutaway has the section's faces at both planes.
    let piece = &export::print_pieces(ctx.doc.rocket(), nose, &Default::default()).unwrap()[0];
    assert_eq!(s.mesh.outer.len(), 3 * piece.mesh.triangles.len());
    assert!(!s.mesh.caps.is_empty());
    // Nothing changed: the same preview, not a new one.
    assert!(Rc::ptr_eq(&one, &preview_of(&state, &ctx).unwrap()));
    // Two pieces: two drawings of the mesh, one each, and a plain grid under them.
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Pieces(bowshock_model::Pieces::Two)), &mut ctx);
    let two = preview_of(&state, &ctx).expect("a preview");
    assert!(!Rc::ptr_eq(&one, &two));
    let s = solid_of(&two);
    assert_eq!((s.instances.len(), s.instances[0].parts, s.instances[1].parts), (2, (0, 0), (1, 1)));
    assert!(s.title.contains("2 pieces") && !s.bed.is_empty());
    // The pieces stand in a row across the view, 10 mm apart.
    let (a, b) = (s.instances[0].model.w_axis, s.instances[1].model.w_axis);
    assert!((b.y - a.y).abs() > 0.07 && (b.x - a.x).abs() < 1e-6, "{a:?} {b:?}");
    // A bed height: the split pieces on a bed outline of that side.
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Pieces(bowshock_model::Pieces::One)), &mut ctx);
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Set(PrintField::Bed, Some(0.12))), &mut ctx);
    let split = preview_of(&state, &ctx).expect("a preview");
    let s = solid_of(&split);
    assert_eq!(s.instances.len(), 3);
    assert!(s.title.contains("on a 120 mm bed"));
    // The bed's outline reaches 120 mm along each side (the box the camera frames is the bed's at least).
    assert!(s.max.x >= 0.1199 && -s.min.y >= 0.1199, "{:?} {:?}", s.min, s.max);
    // An eye-bolt hole too big for the shoulder: nothing to show, and why.
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Set(PrintField::Eyebolt, Some(0.2))), &mut ctx);
    assert!(matches!(&*preview_of(&state, &ctx).unwrap(), preview::Preview::Failed(why) if why.contains("eye-bolt")));
    // Buying it brings the rocket back.
    let _ = state.update(Message::SetMethod(nose, MethodPick::Premade), &mut ctx);
    assert!(preview_of(&state, &ctx).is_none());
}

#[test]
fn building_the_preview_of_a_nose_cone_takes_milliseconds() {
    let (mut ctx, mut state) = shouldered();
    let nose = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Nose { .. })).expect("a nose cone").part;
    let _ = state.update(Message::Select(Some(nose)), &mut ctx);
    let _ = state.update(Message::SetMethod(nose, MethodPick::Print), &mut ctx);
    let key = preview::Key {
        part: nose,
        method: Method::Print,
        print: Default::default(),
        cut: export::CutFormat::Dxf,
        paper: bowshock_parts::outline::Paper::A4,
        revision: 0,
    };
    let started = std::time::Instant::now();
    for _ in 0..5 {
        let _ = preview::build(ctx.doc.rocket(), &key, "Nose cone").expect("a preview");
    }
    let each = started.elapsed() / 5;
    eprintln!("preview of a nose cone: {each:?}");
    assert!(each < std::time::Duration::from_millis(250), "{each:?}");
}

#[test]
fn a_part_to_cut_previews_as_its_outline_on_the_chosen_page() {
    let (mut ctx, mut state) = example();
    let ring = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Ring { .. })).expect("a ring").part;
    let _ = state.update(Message::Select(Some(ring)), &mut ctx);
    // A ring is cut unless told otherwise.
    let on_sheet = preview_of(&state, &ctx).expect("a preview");
    let preview::Preview::Outline(o) = &*on_sheet else { panic!("{on_sheet:?}") };
    assert!(o.page.is_none() && o.title.contains("DXF") && o.shapes.len() == 1);
    let _ = state.update(Message::CutFormat(export::CutFormat::Pdf), &mut ctx);
    let mut sizes = Vec::new();
    for paper in [bowshock_parts::outline::Paper::A4, bowshock_parts::outline::Paper::Letter, bowshock_parts::outline::Paper::A3] {
        let _ = state.update(Message::Paper(paper), &mut ctx);
        let p = preview_of(&state, &ctx).expect("a preview");
        let preview::Preview::Outline(o) = &*p else { panic!("{p:?}") };
        let page = o.page.expect("the PDF's page");
        // The ring stands in the middle of the page.
        let (x0, y0, x1, y1) = bowshock_parts::outline::bounds(&o.shapes).unwrap();
        assert!(((x0 + x1) / 2.0 - page.size.0 / 2.0).abs() < 1e-6 && ((y0 + y1) / 2.0 - page.size.1 / 2.0).abs() < 1e-6);
        sizes.push(page.size);
    }
    assert_eq!(sizes, [(210.0, 297.0), (215.9, 279.4), (297.0, 420.0)]);
}

#[test]
fn the_fin_set_previews_flat_on_the_bed() {
    let (mut ctx, mut state) = example();
    let fins = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Fins { .. })).expect("fins").part;
    let _ = state.update(Message::Select(Some(fins)), &mut ctx);
    let _ = state.update(Message::SetMethod(fins, MethodPick::Print), &mut ctx);
    let p = preview_of(&state, &ctx).expect("a preview");
    let s = solid_of(&p);
    assert!(!s.revolved && s.instances.len() == 1 && s.mesh.caps.is_empty());
    // Flat: a few millimetres tall over a bed 366 mm long.
    assert!(s.min.z > -0.004 && s.max.x > 0.36, "{:?} {:?}", s.min, s.max);
}

#[test]
fn the_view_is_framed_afresh_for_a_new_part_and_kept_through_option_edits_that_leave_its_box() {
    let (mut ctx, mut state) = shouldered();
    let all = needs(ctx.doc.rocket());
    let nose = all.iter().find(|n| matches!(n.kind, NeedKind::Nose { .. })).expect("a nose cone").part;
    let ring = all.iter().find(|n| matches!(n.kind, NeedKind::Ring { .. })).expect("a ring").part;
    let _ = state.update(Message::Select(Some(nose)), &mut ctx);
    let _ = state.update(Message::SetMethod(nose, MethodPick::Print), &mut ctx);
    let camera = |state: &State, ctx: &Ctx| state.preview_camera(solid_of(&preview_of(state, ctx).unwrap()));
    let first = camera(&state, &ctx);
    // The part fills the view: its box, in a view of the strip's size, comes to within the margin.
    let p = preview_of(&state, &ctx).unwrap();
    let s = solid_of(&p);
    let size = state.preview_size.get();
    let tip = first.project(s.min, size);
    let base = first.project(s.max, size);
    assert!((tip.y - base.y).abs() > 0.8 * size.height, "{tip:?} {base:?} in {size:?}");
    // The user zooms; an edit that leaves the pieces' box alone keeps the zoom, and one that changes it frames it again.
    let _ = state.update(Message::PreviewNav(Nav::Zoom { factor: 1.5, offset: iced::Vector::new(0.0, 0.0) }), &mut ctx);
    let zoomed = camera(&state, &ctx);
    assert!(zoomed.scale > first.scale * 1.4);
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Joint(bowshock_model::Joint::Flat)), &mut ctx);
    assert_eq!(camera(&state, &ctx).scale, zoomed.scale);
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Pieces(bowshock_model::Pieces::Two)), &mut ctx);
    assert_ne!(camera(&state, &ctx).scale, zoomed.scale, "two pieces make a wider box");
    // A new part is framed afresh.
    let _ = state.update(Message::Select(Some(ring)), &mut ctx);
    let _ = state.update(Message::SetMethod(ring, MethodPick::Print), &mut ctx);
    assert_ne!(camera(&state, &ctx).scale, zoomed.scale);
}

#[test]
fn an_open_tip_is_ringed_in_the_whole_view_and_has_a_close_up_of_its_own() {
    let (mut ctx, mut state) = shouldered();
    let nose = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Nose { .. })).expect("a nose cone").part;
    let _ = state.update(Message::Select(Some(nose)), &mut ctx);
    let _ = state.update(Message::SetMethod(nose, MethodPick::Print), &mut ctx);
    let closed = preview_of(&state, &ctx).unwrap();
    assert!(solid_of(&closed).tip.is_none() && solid_of(&closed).marked.is_none());
    let _ = state.update(Message::PrintOption(nose, PrintEdit::OpenTip(true)), &mut ctx);
    let open = preview_of(&state, &ctx).unwrap();
    let s = solid_of(&open);
    let (lo, hi) = s.tip.expect("a box round the opening");
    assert!(hi.z - lo.z > 0.039 && hi.z - lo.z < 0.041 && (hi.y - lo.y - 0.0762).abs() < 1e-4, "{lo:?} {hi:?}");
    assert!(s.marked.as_ref().unwrap().vertices.len() > s.bed.vertices.len());
    // The close-up frames that box and turns the base's off.
    let whole = state.preview_camera(s);
    let _ = state.update(Message::CloseUp(true), &mut ctx);
    let _ = state.update(Message::TipCloseUp(true), &mut ctx);
    assert!(state.tip_close_up && !state.close_up);
    let near = state.preview_camera(s);
    assert!(near.scale > 3.0 * whole.scale, "{} vs {}", near.scale, whole.scale);
    assert!(near.is_ortho(), "square on to the section");
}
