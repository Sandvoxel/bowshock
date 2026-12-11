use super::update::{grid_with_solid, random_case};
use super::*;

/// convected and diffused.
struct WithPassive(Sst);

impl TurbModel<3> for WithPassive {
    fn inf(&self) -> [f64; 3] {
        let i = self.0.inf();
        [i[0], i[1], 0.0]
    }
    fn sigmas(&self, e: usize) -> [f64; 2] {
        if e < 2 {
            self.0.sigmas(e)
        } else {
            [1.0, 1.0]
        }
    }
    fn blend(&self, c: &CellIn<3>) -> Blend {
        self.0.blend(&two(c))
    }
    fn terms(&self, c: &CellIn<3>, b: &Blend) -> ([f64; 3], [f64; 3]) {
        let (s, d) = self.0.terms(&two(c), b);
        ([s[0], s[1], c.rho * 2.0], [d[0], d[1], 2.0])
    }
    fn wall_value(&self, e: usize, wall: &[f64; 3]) -> Option<f64> {
        if e < 2 {
            self.0.wall_value(e, wall)
        } else {
            None
        }
    }
    fn wall_cell(&self, e: usize, solved: f64, y_plus: f64, u_tau: f64, nu: f64) -> f64 {
        if e < 2 {
            self.0.wall_cell(e, solved, y_plus, u_tau, nu)
        } else {
            solved
        }
    }
    fn clip(&self, e: usize, old: f64, new: f64) -> f64 {
        if e < 2 {
            self.0.clip(e, old, new)
        } else {
            new
        }
    }
    fn eddy_viscosity(&self, c: &CellIn<3>) -> f64 {
        self.0.eddy_viscosity(&two(c))
    }
}

fn two(c: &CellIn<3>) -> CellIn<2> {
    CellIn { rho: c.rho, nu: c.nu, d: c.d, phi: [c.phi[0], c.phi[1]], grad: [c.grad[0], c.grad[1]], s2: c.s2, mu_t: c.mu_t, a2: c.a2 }
}

#[test]
fn a_third_scalar_is_an_addition() {
    let mut rng = Rng::new(21);
    let (nodes, n, cells, turb, ksv) = random_case(&mut rng, 3e-4);
    let case = Case::new(
        grid_with_solid(&nodes, n),
        &cells,
        [false; 6],
        [ScalarBc::Inf, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Cell],
        &ksv,
        0.2,
        turb.clone(),
        SST_RE,
    );
    let model2 = Sst::new(SST_RE);
    let model3 = WithPassive(model2);
    let a = update(&case.input(), &model2);
    let turb3: Vec<[f64; 3]> = turb.iter().enumerate().map(|(c, t)| [t[0], t[1], if case.solid[c] { 0.0 } else { 0.3 }]).collect();
    let cx3 = TurbIn {
        grid: &case.grid,
        solid: &case.solid,
        w: &case.w,
        dirs: &case.dirs,
        bc: &case.bc,
        mu: &case.mu,
        mu_t: &case.mu_t,
        grad: &case.grad,
        wall: &case.wall,
        iso: None,
        ks: &[],
        gamma: &[],
        law_strain: false,
        law_i_walls: false,
        dwall: &case.dwall,
        fi: &case.f[0],
        fj: &case.f[1],
        fk: &case.f[2],
        dt: &case.dt,
        turb: &turb3,
    };
    let b = update(&cx3, &model3);
    for c in 0..case.solid.len() {
        if case.solid[c] {
            continue;
        }
        for e in 0..2 {
            assert_eq!(a.turb[c][e], b.turb[c][e], "cell {c} scalar {e} is independent of the third equation");
        }
        assert_eq!(a.mu_t[c], b.mu_t[c]);
        assert!(
            b.turb[c][2].is_finite() && b.turb[c][2] > 0.0,
            "the passive scalar relaxes from 0.3 towards 1 (and is advected from the far field, 0): {}",
            b.turb[c][2]
        );
    }
}

/// The compressibility corrections ([`Compressibility`]) multiply the destruction of `k` by `1 + xi F` and lower the `omega` coefficient by `beta* xi F`; `Off` and every variant
/// below its threshold (`M_t < 1/4` Wilcox) are the plain model bit for bit; the shear-layer variant is plain where `F1 = 1`.
#[test]
fn compressibility_corrections_change_the_destruction_above_their_threshold() {
    let plain = Sst::new(SST_RE);
    let (rho, om, a2) = (1.1, 40.0, 1.5);
    let cell = |mt2: f64| CellIn { rho, nu: 1e-3, d: 0.1, phi: [0.5 * mt2 * a2, om], grad: [[0.0; 3]; 2], s2: 0.0, mu_t: 1e-3, a2 };
    let terms = |m: &Sst, mt2: f64, f1: f64| m.terms(&cell(mt2), &Blend { f1, x: 0.3 });
    for comp in [Compressibility::Off, Compressibility::Sarkar, Compressibility::Wilcox, Compressibility::Zeman, Compressibility::WilcoxShear] {
        let m = plain.with_compressibility(comp);
        for f1 in [0.0, 0.4, 1.0] {
            for mt2 in [1e-4, 0.04] {
                // (Sarkar acts at any M_t: its ratio is checked below)
                if comp == Compressibility::Sarkar {
                    continue;
                }
                assert_eq!(terms(&m, mt2, f1), terms(&plain, mt2, f1), "{comp:?} below its threshold, F1 {f1}");
            }
        }
    }
    for (comp, mt2) in [(Compressibility::Sarkar, 0.3), (Compressibility::Wilcox, 0.5), (Compressibility::Zeman, 0.9), (Compressibility::WilcoxShear, 1.2)] {
        let f1 = 0.0;
        let k = 0.5 * mt2 * a2;
        let xf = comp.xi_f(mt2);
        assert!(xf > 0.0);
        let ((src0, d0), (src1, d1)) = (terms(&plain, mt2, f1), terms(&plain.with_compressibility(comp), mt2, f1));
        let beta = BETA2;
        // k: destruction beta* (1 + xf) rho omega k; omega: beta - beta* xf
        assert!((d1[0] / d0[0] - (1.0 + xf)).abs() < 1e-14, "{comp:?}: D_k ratio {}", d1[0] / d0[0]);
        assert!(((src0[0] - src1[0]) - BETA_STAR * xf * rho * om * k).abs() < 1e-12 * src0[0].abs().max(1.0), "{comp:?}: k source");
        assert!((d1[1] - 2.0 * (beta - BETA_STAR * xf).max(0.0) * om).abs() < 1e-14 * d0[1], "{comp:?}: D_omega");
        assert!(
            (src1[1] - src0[1] - (beta - (beta - BETA_STAR * xf).max(0.0)) * rho * om * om).abs() < 1e-10 * src0[1].abs().max(1.0),
            "{comp:?}: omega source"
        );
    }
    // the closed forms of F: Sarkar M_t^2, Wilcox M_t^2 - 1/16, Zeman 1 - exp(-1) at M_t = M_t0 + Lambda
    assert!((Compressibility::Sarkar.xi_f(0.3) - 0.3).abs() < 1e-15);
    assert!((Compressibility::Wilcox.xi_f(0.5) - 1.5 * (0.5 - 0.0625)).abs() < 1e-15);
    let mt = crate::solver::sst::MT0_ZEMAN + crate::solver::sst::LAMBDA_ZEMAN;
    assert!((Compressibility::Zeman.xi_f(mt * mt) - 0.75 * (1.0 - (-1.0f64).exp())).abs() < 1e-14);
    // the shear-layer variant: plain in a wall layer (F1 = 1), the Wilcox correction in the free shear layer (F1 = 0)
    let shear = plain.with_compressibility(Compressibility::WilcoxShear);
    assert_eq!(terms(&shear, 1.2, 1.0), terms(&plain, 1.2, 1.0));
    assert_eq!(terms(&shear, 1.2, 0.0), terms(&plain.with_compressibility(Compressibility::Wilcox), 1.2, 0.0));
    // beta_c never goes negative (the omega destruction stays a destruction at large M_t)
    let (_, d) = terms(&plain.with_compressibility(Compressibility::Wilcox), 9.0, 1.0);
    assert!(d[1] >= 0.0);
}
