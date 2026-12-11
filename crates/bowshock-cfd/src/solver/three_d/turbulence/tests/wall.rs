use super::*;
use crate::solver::sst::aupoix_wall;
use crate::solver::three_d::turbulence::wall::*;

/// The Newton inversion of the law of the wall reproduces the friction velocity it was built from, at every `y+` from the viscous sublayer to `1e4`.
#[test]
fn law_of_the_wall_inversion_round_trips() {
    let nu = 1.3e-6;
    for yp in [0.01, 0.1, 0.5, 1.0, 3.0, 5.0, 10.0, 15.0, 30.0, 60.0, 100.0, 300.0, 1e3, 1e4] {
        let u_star = 0.37;
        let d = yp * nu / u_star;
        let u = u_star * law_uplus(yp);
        let got = u_tau_law(nu, u, d);
        assert!((got / u_star - 1.0).abs() < 1e-11, "y+ {yp}: {got} vs {u_star}");
    }
    assert_eq!(u_tau_law(nu, 0.0, 1e-4), 0.0);
}

/// `reichardt_duplus` / `law_duplus` are the derivatives of `reichardt_uplus` / `law_uplus`, and `strain_law` is the wall shear rate `U / d` in the sublayer and `u_tau / (kappa d)` in the log layer.
#[test]
fn law_of_the_wall_strain() {
    for yp in [0.1, 1.0, 5.0, 15.0, 30.0, 300.0] {
        let h = 1e-5 * yp;
        let fd = (reichardt_uplus(yp + h) - reichardt_uplus(yp - h)) / (2.0 * h);
        assert!((reichardt_duplus(yp) - fd).abs() < 1e-8 * (1.0 + fd), "y+ {yp}: {} vs {fd}", reichardt_duplus(yp));
        let fd = (law_uplus(yp + h) - law_uplus(yp - h)) / (2.0 * h);
        assert!((law_duplus(yp) - fd).abs() < 1e-8 * (1.0 + fd), "law y+ {yp}: {} vs {fd}", law_duplus(yp));
    }
    let nu = 1.0e-6;
    for (yp, tol) in [(0.1, 2e-3), (300.0, 2.5e-2)] {
        let u_star = 0.3;
        let d = yp * nu / u_star;
        let speed = u_star * law_uplus(yp);
        let s = strain_law(nu, speed, d);
        let want = if yp < 1.0 { speed / d } else { u_star / (KAPPA * d) };
        assert!((s / want - 1.0).abs() < tol, "y+ {yp}: {s} vs {want}");
    }
}

/// The `k` cap of a wall-adjacent cell: untouched where the layer is resolved (`y+ <= 2`: weight `<= 4e-3`), never a raise, the log-layer value `k_wall` where the cell is in the
/// buffer / log layer (`y+ >= 8`), `omega` never touched.
#[test]
fn k_cap_of_the_wall_cell() {
    let sst = Sst::new(2.5e7);
    let (u_tau, nu) = (0.01, 4.0e-8);
    let k_big = 31.0 * u_tau * u_tau;
    assert!((sst.wall_cell(0, k_big, 0.5, u_tau, nu) / k_big - 1.0).abs() < 1e-6);
    assert!((sst.wall_cell(0, k_big, 2.0, u_tau, nu) / k_big - 1.0).abs() < 5e-3 * (1.0 - k_wall(u_tau, 2.0) / k_big) + 1e-12);
    for yp in [8.0, 15.0, 40.0] {
        let got = sst.wall_cell(0, k_big, yp, u_tau, nu);
        // weight 0.996 at y+ = 8 (0.4 % of the solved value stays: 0.12 u_tau^2 on 0.55), 1 - 3e-5 at 15
        let tol = if yp < 10.0 { 0.25 } else { 0.01 };
        assert!(got >= k_wall(u_tau, yp) && got / k_wall(u_tau, yp) - 1.0 < tol, "y+ {yp}: {got} vs {}", k_wall(u_tau, yp));
        let small = 1e-3 * k_wall(u_tau, yp);
        assert_eq!(sst.wall_cell(0, small, yp, u_tau, nu), small, "a cap, never a raise");
    }
    assert_eq!(sst.wall_cell(1, 123.0, 15.0, u_tau, nu), 123.0);
}

/// `y+` behaviour of the smooth wall state at `y+ = 0.5, 1, 5, 15, 30, 100` (printed with `--nocapture`): the wall shear is the viscous one in the sublayer and the log-law value at `y+ >= 30`;
/// `omega_w` is Menter's `60 nu / (beta1 d^2)` up to `y+ ~ 1`, then never below `omega_log`; `k_w` is 0 in the sublayer and `u_tau^2 / sqrt(beta*)` in the log layer.
#[test]
fn wall_state_follows_the_sublayer_and_the_log_layer() {
    let (rho, nu) = (1.2, 1.0e-6);
    println!("  y+   tau_w/tau_visc  tau_w/tau_law  tau_blend/tau_law  omega_w/omega_2D  omega_w/omega_log  k_w+  mu_t,w/mu");
    for yp in [0.5, 1.0, 5.0, 15.0, 30.0, 100.0] {
        let (u_star, d) = (0.2, yp * 1.0e-6 / 0.2);
        let u = u_star * law_uplus(yp);
        let s = wall_state_smooth(rho, nu, u, d);
        let tau = s.u_tau * s.u_tau;
        let tau_visc = nu * u / d;
        let tau_log = {
            // the log law U+ = ln(E y+) / kappa at this speed: u_log by fixed point
            let mut ul = u_star;
            for _ in 0..50 {
                ul = KAPPA * u / (LOG_E * d * ul / nu).ln();
            }
            ul * ul
        };
        let tau_blend = u_tau_blend(nu, u, d).powi(2);
        let om_2d = 60.0 * nu / (BETA1 * d * d);
        let om_log = s.u_tau / (BETA_STAR.sqrt() * KAPPA * d);
        println!(
            "{yp:5}   {:.4}   {:.4}   {:.4}    {:.4}   {:.4}   {:.4}   {:.3}",
            tau / tau_visc,
            tau / (u_star * u_star),
            tau_blend / (u_star * u_star),
            s.omega_w / om_2d,
            s.omega_w / om_log,
            s.k_w / tau,
            s.mu_t_w / (rho * nu)
        );
        assert!((tau / (u_star * u_star) - 1.0).abs() < 1e-10);
        assert!(s.omega_w >= om_log * (1.0 - 1e-12));
        if yp <= 1.0 {
            // the 2D wall state: mu_t,w = 0, k_w ~ 0, omega_w within 0.5 % of 60 nu / (beta1 d^2); the wall shear within 1 % of the viscous one
            assert_eq!(s.mu_t_w, 0.0, "y+ {yp}");
            assert!(s.k_w < 1e-3 * tau, "y+ {yp}: k_w+ {}", s.k_w / tau);
            assert!((s.omega_w / om_2d - 1.0).abs() < 5e-3, "y+ {yp}: omega_w / omega_2D = {}", s.omega_w / om_2d);
            assert!((tau / tau_visc - 1.0).abs() < 1e-2, "y+ {yp}");
        }
        if yp <= 5.0 {
            assert!((tau / tau_visc - 1.0).abs() < 0.1, "y+ {yp}: {}", tau / tau_visc);
        }
        if yp >= 30.0 {
            assert!((tau / tau_log - 1.0).abs() < 0.04, "y+ {yp}: the law of the wall against the log law {}", tau / tau_log);
            assert!((s.omega_w / om_log - 1.0).abs() < 0.06, "y+ {yp}: omega_w / omega_log = {}", s.omega_w / om_log);
            assert!((s.k_w / tau * BETA_STAR.sqrt() - 1.0).abs() < 0.07, "y+ {yp}: k_w+ sqrt(beta*) = {}", s.k_w / tau * BETA_STAR.sqrt());
        }
    }
}

/// A rough cell within the roughness layer (`d <= ks`) takes `turbulence::aupoix_wall` verbatim (state and `mu_t,w = rho nu_t,w`, `u_tau^2 = (nu + nu_t,w) U / d`); `ks = 0` is the
/// automatic treatment, and so is a tiny `ks` (the rough law of a cell far above the roughness: no shift); at rest everything is finite.
#[test]
fn rough_wall_state_is_aupoix_verbatim_inside_the_roughness_layer() {
    let (rho, nu, d, speed) = (0.9, 1.0e-6, 2.0e-4, 1.3);
    for ks in [2e-4, 1e-3, 1e-2] {
        let s = wall_state(rho, nu, speed, d, ks);
        let [k_w, om_w, nut] = aupoix_wall(nu, speed, d, ks);
        assert_eq!((s.k_w, s.omega_w, s.mu_t_w), (k_w, om_w, rho * nut));
        assert!((s.u_tau * s.u_tau - (nu + nut) * speed / d).abs() < 1e-15);
    }
    let (tiny, smooth) = (wall_state(rho, nu, speed, d, 1e-12), wall_state_smooth(rho, nu, speed, d));
    for (a, b) in [(tiny.u_tau, smooth.u_tau), (tiny.k_w, smooth.k_w), (tiny.omega_w, smooth.omega_w), (tiny.mu_t_w, smooth.mu_t_w)] {
        assert!((a - b).abs() <= 1e-6 * b.abs().max(1e-30), "{a} vs {b}");
    }
    assert_eq!(wall_state(rho, nu, speed, d, 0.0), smooth);
    for ks in [0.0, 1e-4, 1e-6] {
        let s = wall_state(rho, nu, 0.0, d, ks);
        assert!(s.u_tau.is_finite() && s.k_w.is_finite() && s.omega_w.is_finite() && s.mu_t_w.is_finite() && s.omega_w > 0.0);
    }
}

/// The tip cell of the example rocket's fin (`d = 0.1`, `U = 1.1`, `nu = 5.9e-7`, `ks` 60 and 150 um): far above the roughness the Aupoix state had two fixed points (`cf` 1e-5 and 0.8); the rough law has one,
/// satisfies its own equation, is 1.5 to 3 times the smooth shear, and the blend is continuous across the band `ks <= d <= 4 ks`.
#[test]
fn a_rough_cell_far_above_the_roughness_takes_the_rough_law_of_the_wall() {
    let (rho, nu, speed, d) = (1.0, 5.9e-7, 1.1, 0.1);
    let smooth = wall_state_smooth(rho, nu, speed, d);
    for ks in [7.87e-4, 1.6e-3] {
        let s = wall_state(rho, nu, speed, d, ks);
        let ratio = s.u_tau * s.u_tau / (smooth.u_tau * smooth.u_tau);
        assert!(ratio > 1.5 && ratio < 3.0, "ks {ks}: shear {ratio} times the smooth value");
        let (yp, kp) = (d * s.u_tau / nu, ks * s.u_tau / nu);
        let u = s.u_tau * (law_uplus(yp) - rough_shift(kp).0);
        assert!((u - speed).abs() < 1e-9 * speed, "the law's own equation: {u} vs {speed}");
        assert!(s.mu_t_w < 1e3 * rho * nu, "mu_t,w / mu = {}", s.mu_t_w / (rho * nu));
        assert!(wall_state(rho, nu, speed, d, ks) == s);
    }
    // the blend across the band: ratios of 1.03 in d change no component of the state by more than 30 % (`omega_w` alone falls with `d^-2`: 6 % a step)
    let ks = 7.87e-4;
    let mut prev = wall_state(rho, nu, speed, 0.5 * ks, ks);
    let mut x = 0.5 * ks;
    while x < 10.0 * ks {
        x *= 1.03;
        let s = wall_state(rho, nu, speed, x, ks);
        for (a, b) in [(s.u_tau, prev.u_tau), (s.k_w, prev.k_w), (s.omega_w, prev.omega_w), (s.mu_t_w, prev.mu_t_w)] {
            assert!((a - b).abs() < 0.3 * b.abs().max(a.abs()).max(1e-30), "d = {x:e}: {a:e} after {b:e}");
        }
        prev = s;
    }
}

/// The wall state of the cells of a box with solid rows: one state per wall cell (zero elsewhere), the roughness taken per cell, and a junction cell (two wall
/// faces) takes the distance of the nearest wall for both.
#[test]
fn wall_state_pass_takes_ks_per_cell_and_the_nearest_wall_at_a_junction() {
    let (n, h) = ([3, 5, 5], [0.01, 0.0004, 0.001]);
    let mut g = box_grid(n, h);
    // walls: y = 0 (solid row j = 0) and z = 0 (solid layer k = 0); the cell (·, 1, 1) touches both
    set_solids(&mut g, vec![SolidBox { i: 0..3, j: 0..1, k: 0..5 }, SolidBox { i: 0..3, j: 1..5, k: 0..1 }]);
    let solid = solid_mask(&g);
    let dirs = face_dirs(&g, &solid, &[false; 6]);
    let nc = solid.len();
    let cells = vec![[1.0, 0.8, 0.0, 0.0, 0.7]; nc];
    let w = padded(&g, &solid, &cells);
    let mu = vec![1.0e-6; nc];
    let dwall = wall_distance3(&g, &solid, &wall_faces(&g, &solid));
    let mut ks = vec![0.0; nc];
    ks[g.cell(1, 1, 1)] = 1e-4; // rough junction cell
    ks[g.cell(1, 2, 1)] = 0.0; // smooth: a cell above the z wall only (j = 2 is beside no y wall)
    let mut out = vec![[0.0; 3]; nc];
    wall_state_pass(&g, &solid, &dirs, &w, &mu, &dwall, &ks, &[], None, false, &mut out);
    let st = |c: usize, k: f64| {
        let s = wall_state(1.0, 1.0e-6, 0.8, dwall[c], k);
        [s.k_w, s.omega_w, s.mu_t_w]
    };
    // junction (1, 1, 1): distance to y = 0 is 0.0002 (h_y / 2), to z = 0 is 0.0005: the nearest wall is y
    let jn = g.cell(1, 1, 1);
    assert!((dwall[jn] - 0.5 * h[1]).abs() < 1e-15);
    assert_eq!(out[jn], st(jn, 1e-4));
    // a cell with a wall face only on z, smooth
    let cz = g.cell(1, 2, 1);
    assert!((dwall[cz] - 0.5 * h[2]).abs() < 1e-15);
    assert_eq!(out[cz], st(cz, 0.0));
    // a cell far from every wall, a solid cell
    assert_eq!(out[g.cell(1, 3, 3)], [0.0; 3]);
    assert_eq!(out[g.cell(1, 0, 2)], [0.0; 3]);
}

/// The wall classes: a cell with only an `i` wall gets the plain state (speed 0: `k_w = 0`, `mu_t,w = 0`, Menter's `omega_w`) unless `law_i_walls`;
/// a cell with a `j` wall takes the law at the largest tangential speed of its law-class faces, whether or not it also has an `i` wall.
#[test]
fn i_walls_get_the_plain_wall_state_unless_the_switch_is_on() {
    let (n, h) = ([5, 4, 3], [0.01, 0.0004, 0.001]);
    let mut g = box_grid(n, h);
    // an `i` wall: the slab i < 2; a streamwise wall: the floor under the fluid at i >= 2 (cell (2, 1, 1) has both)
    set_solids(&mut g, vec![SolidBox { i: 0..2, j: 0..4, k: 0..3 }, SolidBox { i: 2..5, j: 0..1, k: 0..3 }]);
    let solid = solid_mask(&g);
    let dirs = face_dirs(&g, &solid, &[false; 6]);
    let nc = solid.len();
    let w = padded(&g, &solid, &vec![[1.0, 0.8, 0.3, 0.0, 0.7]; nc]);
    let mu = vec![1.0e-6; nc];
    let dwall = wall_distance3(&g, &solid, &wall_faces(&g, &solid));
    let state = |c: usize, speed: f64| {
        let s = wall_state(1.0, 1.0e-6, speed, dwall[c], 0.0);
        [s.k_w, s.omega_w, s.mu_t_w]
    };
    let (only_i, floor, both) = (g.cell(2, 2, 1), g.cell(3, 1, 1), g.cell(2, 1, 1));
    let cell = w[pidx3(n[0], n[1], n[2], 2, 2, 1)];
    assert_eq!(wall_speed(&g, &dirs, 2, 2, 1, &cell, false), None);
    assert!((wall_speed(&g, &dirs, 2, 2, 1, &cell, true).unwrap() - 0.3).abs() < 1e-14, "tangential to the i wall: the v component");
    assert!((wall_speed(&g, &dirs, 3, 1, 1, &cell, false).unwrap() - 0.8).abs() < 1e-14, "tangential to the floor: the u component");
    let mut out = vec![[0.0; 3]; nc];
    wall_state_pass(&g, &solid, &dirs, &w, &mu, &dwall, &[], &[], None, false, &mut out);
    let same = |a: [f64; 3], b: [f64; 3]| a.iter().zip(&b).all(|(x, y)| (x - y).abs() <= 1e-12 * (x.abs() + y.abs()));
    assert!(same(out[only_i], state(only_i, 0.0)), "{:?}", out[only_i]);
    assert_eq!(out[only_i][0], 0.0);
    assert_eq!(out[only_i][2], 0.0);
    let menter = 60.0 * 1.0e-6 / (BETA1 * dwall[only_i] * dwall[only_i]);
    assert!((out[only_i][1] / menter - 1.0).abs() < 1e-12, "Menter's 2D value {} vs {menter}", out[only_i][1]);
    assert!(same(out[floor], state(floor, 0.8)), "{:?}", out[floor]);
    assert!(same(out[both], state(both, 0.8)), "the i wall does not enter the speed of a cell with a streamwise wall: {:?}", out[both]);
    wall_state_pass(&g, &solid, &dirs, &w, &mu, &dwall, &[], &[], None, true, &mut out);
    assert!(same(out[only_i], state(only_i, 0.3)), "{:?}", out[only_i]);
    assert!(same(out[floor], state(floor, 0.8)));
    assert!(same(out[both], state(both, 0.8)));
}

/// The friction drag is the momentum flux through the wall faces: at `y+ = 15` the viscous flux of `viscous` through every wall face and `wall_tractions` give `tau_w = rho u_tau^2` along the flow (to roundoff).
/// Without the wall state the same flux is the viscous `mu U / d`, too small by `U+ / y+`.
#[test]
fn wall_shear_is_the_momentum_flux_through_the_wall_faces() {
    let re_c = 1.0e6;
    let (n, h) = ([4, 6, 3], [0.02, 0.0002, 0.02]);
    let mut g = box_grid(n, h);
    set_solids(&mut g, vec![SolidBox { i: 0..4, j: 0..1, k: 0..3 }]);
    let solid = solid_mask(&g);
    let nc = solid.len();
    let v = visc(re_c);
    let (rho, p) = (1.0, 1.0 / crate::solver::three_d::gas::GAMMA);
    let nu = v.mu(1.0) / rho;
    let d = 0.5 * h[1];
    let u_star = 15.0 * nu / d;
    let u1 = u_star * law_uplus(15.0);
    // a profile that grows away from the wall; the first cell (j = 1) sits at y+ = 15
    let cells: Vec<Prim3> = (0..nc).map(|c| [rho, u1 * (1.0 + 0.4 * ((c / n[0]) % n[1]) as f64 - 0.4), 0.0, 0.0, p]).collect();
    let w = padded(&g, &solid, &cells);
    let dirs = face_dirs(&g, &solid, &[false; 6]);
    let (mut grad, mut mu) = (vec![[0.0; 12]; nc], vec![0.0; nc]);
    cell_pass(&v, &g, &solid, &w, None, &mut grad, &mut mu);
    let dwall = wall_distance3(&g, &solid, &wall_faces(&g, &solid));
    let mut wall = vec![[0.0; 3]; nc];
    wall_state_pass(&g, &solid, &dirs, &w, &mu, &dwall, &[], &[], None, false, &mut wall);
    let mu_t = vec![0.0; nc];
    let run = |wall: &[[f64; 3]]| {
        let (mut fi, mut fj, mut fk) = (vec![[0.0; 5]; g.iface.len()], vec![[0.0; 5]; g.jface.len()], vec![[0.0; 5]; g.kface.len()]);
        face_pass(&g, &solid, &w, &dirs, &grad, &mu, &mu_t, wall, None, &mut fi, &mut fj, &mut fk);
        wall_tractions(&g, &solid, &dirs, &fi, &fj, &fk)
    };
    let tr = run(&wall);
    assert_eq!(tr.len(), n[0] * n[2]);
    let u_tau = wall_state(rho, nu, u1, d, 0.0).u_tau;
    assert!((u_tau / u_star - 1.0).abs() < 1e-10, "the first cell is at y+ = 15");
    let mut total = 0.0;
    for t in &tr {
        assert_eq!(t.n, [0.0, -1.0, 0.0], "the wall normal points out of the fluid into the solid, i.e. -y here: {:?}", t.n);
        let shear = wall_shear_vector(rho, u_tau, [u1, 0.0, 0.0], t.n);
        assert!((t.tau[0] - shear[0]).abs() < 1e-12 * shear[0], "{:?} vs {:?}", t.tau, shear);
        assert!(t.tau[1].abs() < 1e-15 && t.tau[2].abs() < 1e-15);
        assert!(t.tau[0] > 0.0, "the fluid drags the wall along the flow");
        total += t.tau[0] * t.area;
    }
    let area = h[0] * h[2] * (n[0] * n[2]) as f64;
    assert!((total / (rho * u_tau * u_tau * area) - 1.0).abs() < 1e-12);
    // without the wall state the same machinery gives the viscous shear mu U / d
    let tr0 = run(&[]);
    let visc_shear = v.mu(1.0) * u1 / d;
    for t in &tr0 {
        assert!((t.tau[0] / visc_shear - 1.0).abs() < 1e-12);
    }
    assert!((tr[0].tau[0] / tr0[0].tau[0] - 15.0 / law_uplus(15.0)).abs() < 1e-9);
}
