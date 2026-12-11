// The 3D SST turbulence update in array ops: the port of `crate::solver::three_d::turbulence` (its module header is the specification), `include!`d after `viscous.rs`.
// Solid cells are masked at the end of each stage; `u_tau = 0` at rest, `hypot` and `a^4` avoid 0/0 and f32 overflow; line solves are f32.

use crate::solver::sst as sst2;
use crate::solver::three_d::turbulence as cpu3;
use crate::solver::three_d::viscous as cv3;

/// What a model needs of every cell, as arrays of `[ni, nj, nk]` (the CPU `CellIn`).
pub struct CellIn3<const N: usize> {
    pub rho: A,
    pub nu: A,
    /// Distance of the centroid to the nearest wall.
    pub d: A,
    pub phi: [A; N],
    /// Gradient `[d_x, d_y, d_z]` of each of the `N` scalars.
    pub grad: [[A; 3]; N],
    /// `S^2` of the mean flow.
    pub s2: A,
    /// Current eddy viscosity.
    pub mu_t: A,
    /// Squared speed of sound `gamma p / rho` (the CPU `CellIn::a2`).
    pub a2: A,
}

/// Blending function `F1` and the cross diffusion `X` of every cell.
pub struct Blend3 {
    pub f1: A,
    pub x: A,
}

/// A turbulence model as a list of `N` scalar transport equations (the CPU `TurbModel<N>` on arrays): free-stream values, the diffusion coefficients, sources and
/// linearised destruction, the wall face values, the clipping and the eddy viscosity.
pub trait TurbModel3<const N: usize> {
    /// Free-stream values (`Inf` ghosts, clipping floors).
    fn inf(&self) -> [f64; N];
    /// `[sigma_1, sigma_2]` of equation `e`.
    fn sigmas(&self, e: usize) -> [f64; 2];
    /// `F1` and `X` of every cell.
    fn blend(&self, cell: &CellIn3<N>) -> Blend3;
    /// Sources `S_e` and the linearised destruction coefficients `D_e`.
    fn terms(&self, cell: &CellIn3<N>, b: &Blend3) -> ([A; N], [A; N]);
    /// The face value of equation `e` at a no-slip wall from the wall state `[k_w, omega_w, mu_t,w]` (`None`: zero gradient).
    fn wall_value(&self, e: usize, wall: &[A; 3]) -> Option<A>;
    /// The new value of equation `e` in a smooth wall-adjacent cell (`y_plus`, `u_tau`, `nu` of the cell) from the value of its own equation (`solved`); the default keeps it
    /// (the CPU `TurbModel::wall_cell`).
    fn wall_cell(&self, _e: usize, solved: &A, _y_plus: &A, _u_tau: &A, _nu: &A) -> A {
        solved.clone()
    }
    /// Clip of the updated value of equation `e`.
    fn clip(&self, e: usize, old: &A, new: &A) -> A;
    /// The eddy viscosity from the (new) scalars of every cell.
    fn eddy_viscosity(&self, cell: &CellIn3<N>) -> A;
}

/// The Menter SST-2003 model `[k, omega]` (the CPU `Sst`), optionally with a dilatation-dissipation correction.
#[derive(Clone, Copy, Debug)]
pub struct Sst3 {
    /// Reynolds number `rho_inf c_inf d / mu_inf` (`omega_inf = 1e-6 re_c`, the eddy-viscosity cap `1e5 / re_c`).
    pub re_c: f64,
    /// Compressibility correction of the destruction terms (`Off`: the plain model).
    pub comp: sst2::Compressibility,
}

impl Sst3 {
    /// The plain SST model.
    pub fn new(re_c: f64) -> Self {
        Sst3 { re_c, comp: sst2::Compressibility::Off }
    }

    /// This model with the compressibility correction `comp`.
    pub fn with_compressibility(self, comp: sst2::Compressibility) -> Self {
        Sst3 { comp, ..self }
    }

    /// `(sqrt(k) / (beta* omega d), 500 nu / (d^2 omega))`.
    fn args(nu: &A, k: &A, om: &A, d: &A) -> (A, A) {
        (k.sqrt() / (c(sst2::BETA_STAR) * om * d), c(500.0) * nu / (d * d * om))
    }

    /// `xi F(M_t)` of the correction (`Compressibility::xi_f`) from `k`, the squared speed of sound and `F1`.
    fn xi_f(&self, k: &A, a2: &A, f1: &A) -> A {
        use sst2::Compressibility as K;
        let mt2 = match self.comp {
            K::WilcoxShear => c(2.0) * k / a2 * (c(1.0) - f1),
            _ => c(2.0) * k / a2,
        };
        let f = match self.comp {
            K::Off => &mt2 * c(0.0),
            K::Sarkar => mt2,
            K::Wilcox | K::WilcoxShear => (mt2 - c(sst2::MT0_WILCOX * sst2::MT0_WILCOX)).maximum(c(0.0)),
            K::Zeman => {
                let x = (mt2.sqrt() - c(sst2::MT0_ZEMAN)).maximum(c(0.0)) / c(sst2::LAMBDA_ZEMAN);
                c(1.0) - (-(&x * &x)).exp()
            }
        };
        c(self.comp.xi()) * f
    }
}

impl TurbModel3<2> for Sst3 {
    fn inf(&self) -> [f64; 2] {
        [sst2::K_INF, sst2::omega_inf(self.re_c)]
    }

    fn sigmas(&self, e: usize) -> [f64; 2] {
        if e == 0 {
            [sst2::SIGMA_K1, sst2::SIGMA_K2]
        } else {
            [sst2::SIGMA_W1, sst2::SIGMA_W2]
        }
    }

    fn blend(&self, cell: &CellIn3<2>) -> Blend3 {
        let [k, om] = &cell.phi;
        let g = &cell.grad;
        let x = c(2.0) * &cell.rho * c(sst2::SIGMA_W2) * (&g[0][0] * &g[1][0] + &g[0][1] * &g[1][1] + &g[0][2] * &g[1][2]) / om;
        let cd = x.maximum(c(1e-20));
        let (t1, t2) = Sst3::args(&cell.nu, k, om, &cell.d);
        let t3 = c(4.0) * &cell.rho * c(sst2::SIGMA_W2) * k / (&cd * &cell.d * &cell.d);
        // (`a` is bounded by `1e3` only to keep `a^4` finite in f32: `tanh` is 1 there)
        let a = t1.maximum(t2).minimum(t3).minimum(c(1e3));
        let a2 = &a * &a;
        Blend3 { f1: (&a2 * &a2).tanh(), x }
    }

    fn terms(&self, cell: &CellIn3<2>, b: &Blend3) -> ([A; 2], [A; 2]) {
        let [k, om] = &cell.phi;
        let rho = &cell.rho;
        let prod = (&cell.mu_t * &cell.s2).minimum(c(10.0 * sst2::BETA_STAR) * rho * k * om);
        let beta = &b.f1 * c(sst2::BETA1) + (c(1.0) - &b.f1) * c(sst2::BETA2);
        let gamma = &b.f1 * c(sst2::GAMMA1) + (c(1.0) - &b.f1) * c(sst2::GAMMA2);
        // dilatation dissipation (`Compressibility`): beta*_c = beta* (1 + xi F), beta_c = beta - beta* xi F (floored at 0); not built for `Off`
        let (sink_k, d_k, beta) = if self.comp == sst2::Compressibility::Off {
            (c(sst2::BETA_STAR) * rho * om * k, c(sst2::BETA_STAR) * om, beta)
        } else {
            let xf = self.xi_f(k, &cell.a2, &b.f1);
            let beta_star = c(sst2::BETA_STAR) * (c(1.0) + &xf);
            (&beta_star * rho * om * k, &beta_star * om, (beta - c(sst2::BETA_STAR) * &xf).maximum(c(0.0)))
        };
        (
            [&prod - sink_k, &gamma * rho * &prod / cell.mu_t.maximum(c(1e-30)) - &beta * rho * om * om + (c(1.0) - &b.f1) * &b.x],
            [d_k, c(2.0) * &beta * om],
        )
    }

    fn wall_value(&self, e: usize, wall: &[A; 3]) -> Option<A> {
        Some(wall[e].clone())
    }

    /// `k` of a smooth wall-adjacent cell is capped at the law-of-the-wall value [`k_wall3`] with the weight `x / (1 + x)`, `x = (y+ / Y_PIN)^8`: `min(solved, (1 - w) solved +
    /// w k_wall)`; `omega` solves its equation.
    fn wall_cell(&self, e: usize, solved: &A, y_plus: &A, u_tau: &A, _nu: &A) -> A {
        if e != 0 {
            return solved.clone();
        }
        let y = y_plus / c(cpu3::Y_PIN);
        let y2 = &y * &y;
        let y4 = &y2 * &y2;
        // (bounded: `x^8` of a huge `y+` would overflow, the weight is 1 there)
        let x = (&y4 * &y4).minimum(c(1e30));
        let w = &x / (c(1.0) + &x);
        ((c(1.0) - &w) * solved + &w * k_wall3(u_tau, y_plus)).minimum(solved)
    }

    fn clip(&self, e: usize, old: &A, new: &A) -> A {
        let inf = self.inf();
        new.maximum(c(0.1) * old).maximum(c(1e-3 * inf[e]))
    }

    fn eddy_viscosity(&self, cell: &CellIn3<2>) -> A {
        let [k, om] = &cell.phi;
        let (t1, t2) = Sst3::args(&cell.nu, k, om, &cell.d);
        // (`b` is bounded like the `a` of `blend`)
        let b = (c(2.0) * t1).maximum(t2).minimum(c(1e3));
        let f2 = (&b * &b).tanh();
        let s = cell.s2.maximum(c(0.0)).sqrt();
        (&cell.rho * c(sst2::A1) * k / (c(sst2::A1) * om).maximum(s * f2)).minimum(c(1e5 / self.re_c))
    }
}
