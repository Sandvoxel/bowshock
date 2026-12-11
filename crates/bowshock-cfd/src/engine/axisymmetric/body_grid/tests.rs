use super::*;

fn params() -> LargeGridParams {
    LargeGridParams {
        body: BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 7.0),
        x_up: 50.0,
        x_down: 50.0,
        r_far: 50.0,
        n_up: 30,
        n_nose: 40,
        n_seg: vec![30],
        n_ext: 30,
        nj: 40,
        dx_tip: 0.02,
        dr_wall: 0.02,
    }
}

#[test]
fn nodes_hit_tip_shoulder_and_extents_with_requested_end_cells() {
    let p = params();
    let xs = axial_nodes(&p).expect("grid");
    assert_eq!(xs.len(), 30 + 40 + 30 + 30 + 1);
    assert!(xs.windows(2).all(|w| w[1] > w[0]));
    assert!((xs[0] + 50.0).abs() < 1e-12);
    assert!(xs[30].abs() < 1e-12, "tip node");
    assert!((xs[70] - 3.0).abs() < 1e-12, "shoulder node");
    assert!((xs[100] - 10.0).abs() < 1e-12);
    assert!((xs[130] - 53.0).abs() < 1e-12, "outflow plane");
    assert!((xs[31] - xs[30] - 0.02).abs() < 1e-9, "tip cell");
    assert!((xs[70] - xs[69] - 0.02).abs() < 1e-9, "shoulder cell");
    assert!((xs[30] - xs[29] - 0.02).abs() < 1e-9, "upstream first cell");
    // growth ratios moderate everywhere (stretching smoothness)
    let worst = xs.windows(3).map(|w| ((w[2] - w[1]) / (w[1] - w[0])).max((w[1] - w[0]) / (w[2] - w[1]))).fold(1.0, f64::max);
    assert!(worst < 1.35, "max neighbouring cell-size ratio {worst}");
}

#[test]
fn grid_is_valid_and_wall_and_far_field_are_where_expected() {
    for nose in [Nose::TangentOgive { fineness: 3.0 }, Nose::Cone { half_angle: 10f64.to_radians() }] {
        let p = LargeGridParams { body: BaseBody::cylinder(Body { nose }, 7.0), ..params() };
        let g = large_domain_grid(&p).expect("grid");
        let (ni, nj) = (g.ni, g.nj);
        for i in 0..=ni {
            let (x0, r0) = g.node(i, 0);
            assert!((r0 - p.body.r(x0)).abs() < 1e-12);
            let (_, rt) = g.node(i, nj);
            assert!((rt - p.r_far).abs() < 1e-12);
        }
        // first wall cell height equals dr_wall (far from the axis)
        let i = ni - 1;
        assert!((g.node(i, 1).1 - g.node(i, 0).1 - p.dr_wall * (p.r_far - 0.5) / p.r_far).abs() < 1e-9);
        // body radius reaches R on the cylinder
        assert!((p.body.r(5.0) - 0.5).abs() < 1e-14);
    }
}

#[test]
fn nose_shapes_reach_the_shoulder_radius_monotonically() {
    let f = 3.0;
    for nose in [
        Nose::cone_fineness(f),
        Nose::TangentOgive { fineness: f },
        Nose::Power { fineness: f, n: 0.5 },
        Nose::Parabolic { fineness: f, k: 1.0 },
        Nose::Haack { fineness: f, c: 0.0 },
        Nose::Haack { fineness: f, c: 1.0 / 3.0 },
    ] {
        let b = Body { nose };
        assert!((b.nose_length() - f).abs() < 1e-12, "{nose:?}");
        assert!((b.r(f - 1e-12) - 0.5).abs() < 1e-6, "{nose:?} shoulder radius {}", b.r(f - 1e-12));
        let mut prev = 0.0;
        for k in 1..=300 {
            let r = b.r(f * k as f64 / 300.0);
            assert!(r > prev, "{nose:?} not monotone at {k}");
            prev = r;
        }
    }
    // fineness-3 cone half angle = atan(0.5/3) = 9.46 deg
    assert!((Body { nose: Nose::cone_fineness(3.0) }.tip_half_angle().to_degrees() - 9.4623).abs() < 1e-3);
    // parabolic K = 0 is the cone
    let (p, c) = (Body { nose: Nose::Parabolic { fineness: f, k: 0.0 } }, Body { nose: Nose::cone_fineness(f) });
    assert!((p.r(1.3) - c.r(1.3)).abs() < 1e-12);
}

#[test]
fn cone_geometry() {
    let b = Body { nose: Nose::Cone { half_angle: 10f64.to_radians() } };
    assert!((b.r(b.nose_length()) - 0.5).abs() < 1e-14);
    assert!((b.nose_length() - 0.5 / 10f64.to_radians().tan()).abs() < 1e-14);
    assert!((b.slope(1.0) - 10f64.to_radians().tan()).abs() < 1e-14);
}

fn base_params(sting: f64, boat: f64) -> BaseGridParams {
    let mut body = BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 3.0).with_sting(sting);
    if boat > 0.0 {
        body = body.with_boattail(boat, 10f64.to_radians());
    }
    BaseGridParams {
        body,
        x_up: 20.0,
        x_down: 20.0,
        r_far: 20.0,
        n_up: 12,
        n_nose: 24,
        n_seg: if boat > 0.0 { vec![16, 8] } else { vec![16] },
        n_wake: 16,
        wake_near: None,
        n_sting: if sting > 0.0 { 4 } else { 0 },
        n_gap: 8,
        nj_out: 20,
        dx_tip: 0.05,
        dr_wall: 0.05,
        gap_one_sided: false,
        dr_gap: None,
        nozzle: None,
    }
}

#[test]
fn base_grid_wall_lines_block_and_metrics_are_consistent() {
    for (sting, boat) in [(0.0, 0.0), (0.13, 1.0), (0.0, 1.0)] {
        let p = base_params(sting, boat);
        let (g, b) = base_domain_grid(&p).expect("grid");
        let bb = &p.body;
        assert_eq!(b.j_end, p.n_sting + p.n_gap);
        assert_eq!(b.j_sting, p.n_sting);
        assert_eq!(b.i_end, p.n_up + p.n_nose + p.n_seg.iter().sum::<usize>());
        // the base plane is at x_base, the wall row follows the body radius, the far field is at r_far
        assert!((g.node(b.i_end, 0).0 - bb.x_base()).abs() < 1e-12, "base plane");
        for i in 0..=b.i_end {
            let (x, r) = g.node(i, b.j_end);
            assert!((r - bb.r(x)).abs() < 1e-12, "wall radius at i={i}");
            assert!((g.node(i, g.nj).1 - p.r_far).abs() < 1e-12 || i > b.i_end);
        }
        // behind the base the row j_end sits at the base radius, the row j_sting at the sting radius (or the axis)
        for i in b.i_end..=g.ni {
            assert!((g.node(i, b.j_end).1 - bb.base_radius()).abs() < 1e-12);
            assert!((g.node(i, b.j_sting).1 - bb.sting_radius).abs() < 1e-12 || b.j_sting == 0);
            assert!(g.node(i, 0).1.abs() < 1e-12 || p.n_sting > 0);
        }
        // base face area (annulus between the sting and the base radius) equals pi (r_b^2 - r_s^2) in the r^2 weights
        let mut a = 0.0;
        for j in b.j_sting..b.j_end {
            let (n0, n1) = (g.node(b.i_end, j), g.node(b.i_end, j + 1));
            a += n1.1 * n1.1 - n0.1 * n0.1;
        }
        assert!((a - (bb.base_radius().powi(2) - bb.sting_radius.powi(2))).abs() < 1e-12);
        // geometric consistency: base face normal points downstream (+x) for the i-face at i_end
        assert!(g.iface[(b.j_end - 1) * (g.ni + 1) + b.i_end].nx > 0.99);
        // cell sizes grow smoothly through the base plane
        let xs: Vec<f64> = (0..=g.ni).map(|i| g.node(i, g.nj).0).collect();
        let worst = xs.windows(3).map(|w| ((w[2] - w[1]) / (w[1] - w[0])).max((w[1] - w[0]) / (w[2] - w[1]))).fold(1.0, f64::max);
        assert!(worst < 2.5, "neighbouring cell-size ratio {worst}");
    }
}

#[test]
fn one_sided_gap_clusters_at_the_base_corner_only() {
    for sting in [0.0, 0.13] {
        let mut p = base_params(sting, 1.0);
        p.gap_one_sided = true;
        p.n_gap = 12;
        p.dr_wall = 0.005; // thin first cells: the gap rows grow away from the base corner
        let (g, b) = base_domain_grid(&p).expect("grid");
        let (re, rs) = (p.body.base_radius(), p.body.sting_radius);
        let col = g.ni - 1;
        let h: Vec<f64> = (b.j_sting..b.j_end).map(|j| g.node(col, j + 1).1 - g.node(col, j).1).collect();
        assert!((h[h.len() - 1] - p.dr_wall).abs() < 1e-12, "cell at the base corner {}", h[h.len() - 1]);
        assert!(h.windows(2).all(|w| w[0] > w[1]), "cells shrink towards the base corner");
        assert!((g.node(col, b.j_sting).1 - rs).abs() < 1e-12 && (g.node(col, b.j_end).1 - re).abs() < 1e-12);
    }
}

#[test]
fn wake_near_puts_cells_of_its_own_behind_the_base() {
    let mut p = base_params(0.0, 1.0);
    let (xs0, i_end) = base_axial_nodes(&p).expect("nodes");
    p.wake_near = Some((2.0, 10));
    let (xs1, i1) = base_axial_nodes(&p).expect("nodes");
    assert_eq!((xs0.len(), i_end), (xs1.len(), i1), "same cell count, same base plane");
    let xb = p.body.x_base();
    assert!((xs1[i_end + 10] - (xb + 2.0)).abs() < 1e-12, "the near region ends at its length");
    assert!((xs1[xs1.len() - 1] - (xb + p.x_down)).abs() < 1e-12);
    assert!(xs1.windows(2).all(|w| w[1] > w[0]));
}

#[test]
fn base_body_profile_is_continuous() {
    let b = base_params(0.0, 1.0).body;
    let xs = b.station(1).0;
    assert_eq!(xs, 6.0);
    assert!((b.r(xs - 1e-9) - 0.5).abs() < 1e-8);
    assert!((b.r(xs + 1e-9) - 0.5).abs() < 1e-8);
    assert!((b.r(b.x_base() - 1e-9) - b.base_radius()).abs() < 1e-8);
    assert!((b.base_radius() - (0.5 - 10f64.to_radians().tan())).abs() < 1e-14);
    assert_eq!(b.r(b.x_base() + 5.0), b.base_radius());
    assert_eq!(b.slope(b.x_base() + 5.0), 0.0);
    assert!((b.slope(xs + 0.5) + 10f64.to_radians().tan()).abs() < 1e-15);
}

fn four_segment_body() -> BaseBody {
    let mut b = BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 2.0).with_boattail(1.0, 8f64.to_radians());
    b.segments[1].slope = 0.1; // flare
    b.segments.push(Segment { length: 1.5, slope: 0.0 });
    b.with_boattail(1.0, 8f64.to_radians())
}

#[test]
fn multi_segment_grids_have_a_node_at_every_station_and_the_wall_follows_the_profile() {
    let body = four_segment_body();
    let nseg = body.segments.len();
    assert_eq!(nseg, 4);
    let stations: Vec<f64> = (0..=nseg).map(|k| body.station(k).0).collect();
    let has = |xs: &[f64], x: f64| xs.iter().any(|v| (v - x).abs() < 1e-12);
    // sting grid
    let lp = LargeGridParams {
        body: body.clone(),
        x_up: 30.0,
        x_down: 30.0,
        r_far: 30.0,
        n_up: 12,
        n_nose: 24,
        n_seg: vec![20, 10, 12, 10],
        n_ext: 12,
        nj: 24,
        dx_tip: 0.05,
        dr_wall: 0.05,
    };
    let g = large_domain_grid(&lp).expect("grid");
    let xs = axial_nodes(&lp).expect("grid");
    for (k, &x) in stations.iter().enumerate() {
        assert!(has(&xs, x), "sting grid: no node at station {k} (x = {x})");
    }
    assert!((xs[xs.len() - 1] - (body.body.nose_length() + 30.0)).abs() < 1e-12);
    for i in 0..=g.ni {
        let (x, r) = g.node(i, 0);
        assert!((r - body.r(x)).abs() < 1e-12, "sting grid wall at i={i}");
    }
    // base grid
    let bp = BaseGridParams {
        body: body.clone(),
        x_up: 30.0,
        x_down: 30.0,
        r_far: 30.0,
        n_up: 12,
        n_nose: 24,
        n_seg: vec![20, 10, 12, 10],
        n_wake: 16,
        wake_near: None,
        n_sting: 0,
        n_gap: 8,
        nj_out: 20,
        dx_tip: 0.05,
        dr_wall: 0.05,
        gap_one_sided: false,
        dr_gap: None,
        nozzle: None,
    };
    let (g, b) = base_domain_grid(&bp).expect("grid");
    let xs: Vec<f64> = (0..=g.ni).map(|i| g.node(i, g.nj).0).collect();
    for (k, &x) in stations.iter().enumerate() {
        assert!(has(&xs, x), "base grid: no node at station {k} (x = {x})");
    }
    for i in 0..=b.i_end {
        let (x, r) = g.node(i, b.j_end);
        assert!((r - body.r(x)).abs() < 1e-12, "base grid wall at i={i}");
    }
}
