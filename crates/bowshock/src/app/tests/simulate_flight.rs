use super::App;
use bowshock_app_core::flight::{drag_note, Spec};
use bowshock_model::DragSource;

#[test]
fn physics_caches_cfd_plan_across_views() {
    let mut app = App::with_example();
    let (rocket, revision, units) = (app.ctx().doc.rocket().clone(), app.ctx().doc.revision(), app.ctx().units);
    app.ctx_mut().physics.sync(&rocket, revision, units, false);
    let first = app.ctx().physics.cfd_plan(1).expect("plan") as *const _;
    let spec = Spec { drag: DragSource::CfdTable, ..Spec::default() };
    for _ in 0..3 {
        assert!(drag_note(app.ctx(), &spec).is_some());
    }
    assert!(!app.ctx_mut().physics.sync(&rocket, revision, units, false), "nothing changed, nothing recomputes");
    let second = app.ctx().physics.cfd_plan(1).expect("plan") as *const _;
    assert!(std::ptr::eq(first, second));
}
