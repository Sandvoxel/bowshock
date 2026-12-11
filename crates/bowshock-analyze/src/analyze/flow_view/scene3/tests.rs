use super::super::axi::field3_from_2d;
use super::super::map::SCHLIEREN_DECADES;
use super::super::prepared::tests::small2d;
use super::super::prepared::Prepared;
use super::build::{mid, scalar_ranges};
use super::*;
use bowshock_cfd::Part;
use std::time::Instant;

/// The committed fixture: the Army-Navy finner at Mach 2, 4 degrees, 20 352 cells (`field3_dump --case tiny`).
pub(in crate::analyze::flow_view) fn anf() -> Arc<Field3> {
    Arc::new(decode_fixture(include_bytes!("../../../../../bowshock/tests/data/anf_m2_a4.field3")).expect("the fixture decodes"))
}

#[test]
fn the_fixture_is_the_finner_at_mach_2_with_its_fins() {
    let f = anf();
    assert_eq!((f.mach, f.alpha_deg), (2.0, 4.0));
    assert_eq!(f.cells(), 20352);
    assert_eq!(f.nodes.len(), (f.ni + 1) * (f.nj + 1) * (f.nk + 1));
    assert_eq!(f.fin_theta.len(), 2);
    assert!(f.walls.iter().any(|w| matches!(w.part, Part::Fin(0))));
    assert_eq!(f.mesh_id, bowshock_cfd::engine::three_d::field::mesh_id(&f));
}

#[test]
fn the_solvers_two_degree_wedge_is_drawn_in_as_many_copies_as_fit_the_circle() {
    use bowshock_cfd::engine::three_d::case::Case3;
    let case = Case3::wedge(2.0, Case3::anf_body(), 0);
    let s = case.build_solver().unwrap();
    let f = bowshock_cfd::engine::three_d::field::field3_of_solver(&case, &s, 0, 1.0);
    let p = Prepared3::new(Arc::new(f));
    assert_eq!(p.tiles.len(), 180);
    assert!(p.tiles.len() <= super::super::gpu3::MAX_TILES, "the GPU side has room for every copy");
    assert!(p.sheet_draws(Sheet::Meridian(0), p.window, true).iter().all(|d| !d.mesh.triangles.is_empty()));
}

#[test]
fn the_rows_next_to_the_axis_take_the_gradient_of_the_row_beyond_them_and_the_wall_rows_keep_their_own() {
    let f = anf();
    // ahead of the nose (the sting grid's axis cells are the first 10 columns): no grey line along the axis
    for k in [0, 3, 7] {
        for i in [2, 5, 8] {
            let beyond = f.density_gradient_at(i, 2, k);
            assert!(beyond.is_finite());
            assert_eq!((f.density_gradient_at(i, 0, k), f.density_gradient_at(i, 1, k)), (beyond, beyond), "column {i} layer {k}");
        }
    }
    // on the body the first row is the wall's: the boundary layer's own gradient, not the row beyond
    assert!(f.density_gradient_at(20, 0, 0) != f.density_gradient_at(20, 2, 0));
    // a solid cell has none
    let solid = (0..f.cells()).find(|&c| f.solid[c]).unwrap();
    let (i, j, k) = (solid % f.ni, solid / f.ni % f.nj, solid / (f.ni * f.nj));
    assert!(f.density_gradient_at(i, j, k).is_nan());
    // so the line is as dark as the free stream beside it
    let ahead = (0..8).map(|i| f.density_gradient_at(i, 0, 0)).fold(0.0f32, f32::max);
    let beside = (0..8).map(|i| f.density_gradient_at(i, 2, 0)).fold(0.0f32, f32::max);
    assert_eq!(ahead, beside);
}

#[test]
fn the_ranges_follow_the_flow() {
    let p = Prepared3::new(anf());
    let (m, cp, s) = (p.ranges[Scalar3::Mach.index()], p.ranges[Scalar3::Cp.index()], p.ranges[Scalar3::Schlieren.index()]);
    assert_eq!(m.0, 0.0);
    assert!(m.1 >= 2.0 && m.1 <= 3.0, "{m:?}");
    assert_eq!(cp.0, -cp.1);
    assert!(cp.1 >= 0.2);
    assert!((s.1 - s.0 - SCHLIEREN_DECADES).abs() < 1e-6);
    assert_eq!(p.ranges[Scalar3::Eddy.index()], (0.0, 1.0), "an Euler run has no eddy viscosity");
    // a RANS run: the top of the eddy range is the 95th percentile rounded to a round number, not the maximum of a few wake cells
    let mut f = (*anf()).clone();
    let fluid: Vec<usize> = (0..f.cells()).filter(|&c| !f.solid[c]).collect();
    f.eddy_ratio = vec![0.0; f.cells()];
    for (n, &c) in fluid.iter().enumerate() {
        f.eddy_ratio[c] = 30.0 * (n % 100) as f32 / 100.0; // 0 to 29.7 over the cells
    }
    f.eddy_ratio[fluid[0]] = 5000.0; // one wake cell
    let (lo, hi) = scalar_ranges(&f)[Scalar3::Eddy.index()];
    assert_eq!(lo, 0.0);
    assert!((10.0..=30.0).contains(&hi), "the range follows the bulk, not the 5000 of one cell: {hi}");
    // an Euler run has no friction: the range is a placeholder; the wall Cp range holds 95 % of the wall faces
    assert!(p.wall_ranges[WallScalar::Cf.index()].1 > 0.0);
    let wall = p.wall_ranges[WallScalar::Cp.index()];
    let faces: Vec<_> = p.field.walls.iter().filter(|w| w.part != Part::Other).collect();
    let inside = faces.iter().filter(|w| w.cp >= wall.0 && w.cp <= wall.1).count();
    assert!(inside as f32 >= 0.945 * faces.len() as f32, "{inside} of {} inside {wall:?}", faces.len());
}

#[test]
fn the_wall_mesh_has_two_triangles_a_face_vehicle_first_and_normals_out_of_the_body() {
    let p = Prepared3::new(anf());
    let f = &*p.field;
    let m = &p.walls;
    assert_eq!(m.triangles.len(), 6 * f.walls.len());
    assert_eq!(m.face_of.len(), 2 * f.walls.len());
    let body = f.walls.iter().filter(|w| w.part != Part::Other).count();
    assert_eq!(m.body_indices as usize, 6 * body);
    assert!(m.triangles[..m.body_indices as usize / 3 * 3].chunks(3).enumerate().all(|(t, _)| f.walls[m.face_of[t] as usize].part != Part::Other));
    assert!(m.triangles[m.body_indices as usize..]
        .chunks(3)
        .enumerate()
        .all(|(t, _)| f.walls[m.face_of[m.body_indices as usize / 3 + t] as usize].part == Part::Other));
    // vertices are shared inside a part: fewer than four per face
    assert!(m.vertices.len() < 3 * f.walls.len(), "{} vertices for {} faces", m.vertices.len(), f.walls.len());
    assert!(m.triangles.iter().all(|&i| (i as usize) < m.vertices.len()));
    assert!(m.vertices.iter().all(|v| (v.normal.iter().map(|c| c * c).sum::<f32>().sqrt() - 1.0).abs() < 1e-4));
    // a body wall face's mean vertex normal points away from the axis at the face's centre
    for (fi, w) in f.walls.iter().enumerate().filter(|(_, w)| matches!(w.part, Part::Nose | Part::Body)) {
        let t = m.face_of.iter().position(|&x| x as usize == fi).unwrap();
        let ids = [m.triangles[3 * t], m.triangles[3 * t + 1], m.triangles[3 * t + 2]];
        let n: Vec<[f32; 3]> = ids.iter().map(|&i| m.vertices[i as usize].normal).collect();
        let centre = [0, 1, 2].map(|c| ids.iter().map(|&i| m.vertices[i as usize].pos[c]).sum::<f32>() / 3.0);
        let out: f32 = n.iter().map(|n| n[1] * centre[1] + n[2] * centre[2]).sum();
        assert!(out > 0.0, "{w:?} {n:?} {centre:?}");
    }
}

#[test]
fn the_bounds_hold_the_whole_rocket_in_the_world_frame() {
    let p = Prepared3::new(anf());
    let (lo, hi) = p.bounds;
    // Z runs along the rocket from the tip: the finner is 10 diameters long; the half domain is mirrored, so X and Y are centred
    assert!(lo[2] <= 0.01 && hi[2] > 9.0 && hi[2] < 12.0, "{lo:?} {hi:?}");
    assert!((lo[0] + hi[0]).abs() < 1e-3 && (lo[1] + hi[1]).abs() < 1e-3, "{lo:?} {hi:?}");
    assert!(hi[0] > 0.5 && hi[0] < 2.0, "the fins reach about 1.5 diameters: {hi:?}");
}

#[test]
fn a_meridian_sheet_is_the_mid_surface_of_its_layer_with_flow_cells_only() {
    let p = Prepared3::new(anf());
    let f = &*p.field;
    let k = f.layer_of_theta(0.0);
    let s = p.sheet(Sheet::Meridian(k), p.window);
    assert_eq!(s.vertices.len(), (f.ni + 1) * (f.nj + 1));
    let touches = |c: usize| {
        let (i, j) = (c % f.ni, c / f.ni);
        let q = |di: usize, dj: usize| mid(f.node(i + di, j + dj, k), f.node(i + di, j + dj, k + 1));
        p.window.overlaps([q(0, 0), q(1, 0), q(1, 1), q(0, 1)])
    };
    let fluid = (0..f.ni * f.nj).filter(|&c| f.is_fluid(f.cell_index(c % f.ni, c / f.ni, k)) && touches(c)).count();
    let all_fluid = (0..f.ni * f.nj).filter(|&c| f.is_fluid(f.cell_index(c % f.ni, c / f.ni, k))).count();
    assert_eq!(s.triangles.len(), 6 * fluid);
    assert_eq!(s.cell_of.len(), 2 * fluid);
    assert!(fluid < all_fluid, "the window leaves the far field out: {fluid} of {all_fluid}");
    // the far field is there when asked for
    let far = p.sheet(Sheet::Meridian(k), p.window_of(Extent::Far));
    assert_eq!(far.triangles.len(), 6 * all_fluid);
    assert!(p.sheet(Sheet::Meridian(k), p.window_of(Extent::Wide)).triangles.len() > s.triangles.len());
    // the window holds the vehicle with room to spare: nose to a little past the base, out past the fins
    assert!(p.window.x.0 < 0.0 && p.window.x.1 > 10.0 && p.window.r_max > 4.0);
    let (i, j) = (f.ni / 2, 3);
    let v = s.vertices[j * (f.ni + 1) + i];
    let want = mid(f.node(i, j, k), f.node(i, j, k + 1));
    assert!((0..3).all(|m| (v.pos[m] - want[m]).abs() < 1e-6));
    assert!(v.values[0].is_finite() && v.values[0] > 0.0 && v.values[0] < 4.0, "{v:?}");
}

#[test]
fn a_cross_sheet_is_a_constant_station_surface() {
    let p = Prepared3::new(anf());
    let f = &*p.field;
    let i = f.ni * 3 / 5;
    let s = p.sheet(Sheet::Cross(i), p.window);
    assert_eq!(s.vertices.len(), (f.nj + 1) * (f.nk + 1));
    let x0 = f.node(i, 0, 0)[0];
    let x1 = f.node(i + 1, 0, 0)[0];
    assert!(s.vertices.iter().all(|v| v.pos[0] >= x0 - 1e-4 && v.pos[0] <= x1 + 1e-4));
    // outside the body the sheet covers the half circle; the fins make some cells solid
    assert!(!s.triangles.is_empty() && s.triangles.len() <= 6 * f.nj * f.nk);
}

#[test]
fn a_sheet_of_the_wedge_has_the_values_the_2d_picture_has() {
    // the one-cell wedge of the 2D fixture: the meridian sheet carries the 2D picture's three scalars at every node
    let f = Arc::new(field3_from_2d(&small2d(2.0)));
    let flat = Prepared::new(f.clone());
    let s = {
        let p = Prepared3::new(f);
        p.sheet(Sheet::Meridian(0), p.window_of(Extent::Far))
    };
    assert_eq!(s.vertices.len(), flat.vertices.len());
    for (a, b) in s.vertices.iter().zip(&flat.vertices) {
        for m in 0..3 {
            let (x, y) = (a.values[m], b.values[m]);
            assert!((x.is_nan() && y.is_nan()) || (x - y).abs() < 1e-3 * (1.0 + x.abs()), "{a:?} vs {b:?}");
        }
    }
}

#[test]
fn a_plane_through_the_axis_is_the_layer_and_the_one_across_it_in_some_tile() {
    // the half domain, 0 to pi: the lee layer (tile 0) and the windward one, which is the last layer under the mirror
    let p = Prepared3::new(anf());
    let f = &*p.field;
    assert_eq!(plane_through(f, &p.tiles, 0), [(0, 0), (1, f.nk - 1)]);
    assert_eq!(plane_through(f, &p.tiles, f.nk - 1), [(0, f.nk - 1), (1, 0)]);
    // a one-cell wedge of an axisymmetric flow: the half turn is 36 of its 72 copies
    let w = Prepared3::new(Arc::new(field3_from_2d(&small2d(2.0))));
    assert_eq!(plane_through(&w.field, &w.tiles, 0), [(0, 0), (36, 0)]);
}

#[test]
fn a_meridian_sheet_draw_is_the_plane_and_a_tiled_one_is_every_copy() {
    let p = Prepared3::new(anf());
    let draws = p.sheet_draws(Sheet::Meridian(0), p.window, false);
    assert_eq!(draws.iter().map(|d| d.tiles).collect::<Vec<_>>(), [TileSel::One(0), TileSel::One(1)]);
    assert_ne!(draws[0].mesh.id, draws[1].mesh.id);
    assert_eq!(p.sheet_draws(Sheet::Meridian(0), p.window, true).iter().map(|d| d.tiles).collect::<Vec<_>>(), [TileSel::All]);
    assert_eq!(p.sheet_draws(Sheet::Cross(10), p.window, false).iter().map(|d| d.tiles).collect::<Vec<_>>(), [TileSel::All]);
    // an axisymmetric wedge: both halves of the plane are the same layer
    let w = Prepared3::new(Arc::new(field3_from_2d(&small2d(2.0))));
    let d = w.sheet_draws(Sheet::Meridian(0), w.window, false);
    assert_eq!(d[0].mesh.id, d[1].mesh.id, "one mesh drawn twice");
    assert_eq!(d[1].tiles, TileSel::One(36));
}

/// A body of revolution (a 10 m long cone and tube, 1 m across) in a half domain `ni x nj x nk` cells, its interior solid, with a made-up
/// smooth flow: the scale of what the 3D solver will give (`synthetic(200, 100, 100)` is 2 million cells) without running it.
pub(in crate::analyze::flow_view) fn synthetic(ni: usize, nj: usize, nk: usize) -> Field3 {
    let (length, r_far, jb) = (10.0f32, 5.0f32, nj / 5);
    let body_r = |x: f32| if x <= 0.0 { 0.0 } else { (0.5 * x / 5.7).min(0.5) };
    let mut nodes = Vec::with_capacity((ni + 1) * (nj + 1) * (nk + 1));
    for k in 0..=nk {
        let th = std::f32::consts::PI * k as f32 / nk as f32;
        for j in 0..=nj {
            for i in 0..=ni {
                let x = -0.2 * length + 1.4 * length * i as f32 / ni as f32;
                let rb = body_r(x);
                let r = if j <= jb { rb * j as f32 / jb as f32 } else { rb + (r_far - rb) * ((j - jb) as f32 / (nj - jb) as f32).powi(2) };
                nodes.push([x, r * th.sin(), r * th.cos()]);
            }
        }
    }
    let cells = ni * nj * nk;
    let mut f = Field3 {
        mach: 2.0,
        alpha_deg: 4.0,
        iteration: 1000,
        freestream: [1.0, 2.0, 0.0, 0.0, 1.0 / bowshock_cfd::field::GAMMA],
        ni,
        nj,
        nk,
        mesh_id: 1,
        nodes,
        solid: vec![false; cells],
        prim: vec![[1.0, 2.0, 0.0, 0.0, 0.714]; cells],
        eddy_ratio: Vec::new(),
        walls: Vec::new(),
        fin_theta: Vec::new(),
        symmetry: bowshock_cfd::Symmetry::Mirror { theta0: 0.0, theta1: std::f32::consts::PI },
    };
    for k in 0..nk {
        for j in 0..nj {
            for i in 0..ni {
                let c = f.cell_index(i, j, k);
                let ce = f.centre(i, j, k);
                let r = ce[1].hypot(ce[2]);
                if j < jb && body_r(ce[0]) > 1e-3 {
                    f.solid[c] = true;
                    continue;
                }
                // a shock-like jump along a cone and a smooth decay away from the body
                let shock = 0.5 * 0.2 * ce[0].max(0.0) + 0.6;
                let behind = if r < shock { 1.0 } else { 0.0 };
                f.prim[c] = [
                    1.0 + 0.4 * behind * (-(r - 0.5).abs()).exp(),
                    2.0 - 0.3 * behind,
                    0.1 * ce[2] / (1.0 + r),
                    0.1 * ce[1] / (1.0 + r),
                    0.714 * (1.0 + 0.3 * behind),
                ];
            }
        }
    }
    // the wall faces: the top of the solid rows, where the body is
    for k in 0..nk {
        for i in 0..ni {
            let ce = f.centre(i, jb, k);
            if body_r(ce[0]) <= 1e-3 || f.solid[f.cell_index(i, jb, k)] {
                continue;
            }
            let id = |ii: usize, kk: usize| f.node_index(ii, jb, kk) as u32;
            f.walls.push(bowshock_cfd::WallFace {
                nodes: [id(i, k), id(i + 1, k), id(i + 1, k + 1), id(i, k + 1)],
                cell: f.cell_index(i, jb, k) as u32,
                part: if ce[0] < 5.7 { Part::Nose } else { Part::Body },
                cp: 0.05 * (ce[0] * 0.7).sin(),
                cf: [0.0; 3],
            });
        }
    }
    f
}

/// Cost of preparing a picture and of a sheet on the `out/field3/anf-level0.field3` fixture (352 800 cells), `cargo nextest run
/// --release -p bowshock prepared3_cost --run-ignored only --no-capture`.
#[test]
#[ignore = "needs out/field3/anf-level0.field3 from gpuq (field3_dump --case level0)"]
fn prepared3_cost_on_the_level_0_finner() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../out/field3/anf-level0.field3");
    let f = Arc::new(decode_fixture(&std::fs::read(path).expect("the level 0 fixture")).unwrap());
    let t0 = Instant::now();
    let p = Prepared3::new(f.clone());
    let new_ms = t0.elapsed().as_secs_f64() * 1e3;
    let t1 = Instant::now();
    let k = f.layer_of_theta(0.0);
    let m = p.sheet(Sheet::Meridian(k), p.window);
    let meridian_ms = t1.elapsed().as_secs_f64() * 1e3;
    let t2 = Instant::now();
    let c = p.sheet(Sheet::Cross(f.ni / 2), p.window);
    let cross_ms = t2.elapsed().as_secs_f64() * 1e3;
    println!(
        "PREPARED3 {} cells {} walls: new {new_ms:.1} ms, meridian sheet {meridian_ms:.1} ms ({} vertices), cross sheet {cross_ms:.1} ms ({} vertices)",
        f.cells(),
        f.walls.len(),
        m.vertices.len(),
        c.vertices.len()
    );
}
