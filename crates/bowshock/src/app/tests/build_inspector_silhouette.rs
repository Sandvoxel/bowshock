//! Every part of the example has a silhouette.

use crate::app::App;
use bowshock_build::build::inspector::silhouette::*;
use bowshock_model::System;

#[test]
fn every_part_of_the_example_has_a_silhouette_in_its_system_colour() {
    let app = App::with_example();
    let rocket = app.ctx().doc.rocket();
    for id in rocket.ids() {
        let (shapes, system) = shapes(rocket, id);
        assert!(!shapes.is_empty(), "no silhouette for part {id}");
        let want = rocket.kind_of(id).unwrap().system();
        assert_eq!(system, want);
        for shape in &shapes {
            assert!(shape.points.iter().all(|&(x, y)| (-1e-3..=1.0 + 1e-3).contains(&x) && (-1e-3..=1.0 + 1e-3).contains(&y)), "{id}: {:?}", shape.points);
        }
    }
    assert!(shapes(rocket, 999).0.is_empty());
    assert_eq!(rocket.kind_of(rocket.parts()[0].id).unwrap().system(), System::Structure);
}
