/// The preconditioning of a run, f32 view of the CPU `LowMach` (Weiss-Smith `P`, dissipation `P |P^-1 A|`, preconditioned spectral radius);
/// holds the lower bound of the reference velocity `U_r` squared.
#[derive(Clone, Copy)]
struct LmGpu {
    ur_min2: f32,
}

impl LmGpu {
    /// The preconditioning of the free stream `fs` when `p.low_mach_precond` is set.
    fn of(p: &ImplicitParams, fs: &[f64; 4]) -> Option<LmGpu> {
        p.low_mach_precond.then(|| {
            let ur_min = crate::solver::axisymmetric::implicit::LowMach::for_freestream(fs).ur_min;
            LmGpu { ur_min2: (ur_min * ur_min) as f32 }
        })
    }

    /// `U_r^2 = clamp(|u|^2, U_min^2, c^2)` (`U_r = c`, i.e. `P = I`, is reached exactly).
    fn ur2(&self, q2: &F, c2: &F) -> F {
        q2.maximum(self.ur_min2).minimum(c2)
    }
}

/// `(g_0, g_1, g_2)` of `g = (g - 1)(q^2 / 2, -u, -v, 1)`: `g_3 = g - 1` is a constant.
fn pressure_row(u: &F, v: &F) -> [F; 3] {
    let g1 = cf(G1);
    [0.5f32 * g1 * (u * u + v * v), -(g1 * u), -(g1 * v)]
}

/// `(I + coef a g^T) X` for `a = (1, u, v, h)`, given `ca = coef a`: with `coef = kappa` the preconditioning matrix `P` applied to
/// `X`, with `coef = -kappa / (1 + kappa c^2)` its inverse (`g . a = c^2`). Rank one, so `g^T X` is one row of four dot products.
fn left_rank1(x: &Blk, ca: &[F; 4], g: &[F; 3]) -> Blk {
    let g1 = cf(G1);
    let row: [E; 4] = std::array::from_fn(|j| x.0[j].scale(&g[0]).add(&x.0[4 + j].scale(&g[1])).add(&x.0[8 + j].scale(&g[2])).add(&x.0[12 + j].muls(g1)));
    Blk(std::array::from_fn(|n| x.0[n].add(&row[n % 4].scale(&ca[n / 4]))))
}

/// `coef (1, u, v, h)`.
fn scaled_a(coef: &F, u: &F, v: &F, h: &F) -> [F; 4] {
    [coef.clone(), coef * u, coef * v, coef * h]
}

/// Dissipation matrix `P |P^-1 A|` of the Roe-averaged state (`abs_jacobian_pc`): the quadratic polynomial through the entropy-fixed `|a|`, `|u' + c'|`, `|u' - c'|`
/// (Newton form) times `P`, both applied as rank-one updates; with `U_r = c` it is [`abs_jacobian_f`].
fn abs_jacobian_pc_f(wl: &V4, wr: &V4, nx: &F, nr: &F, eps_fix: f32, lm: &LmGpu) -> Blk {
    let (sl, sr) = (wl[0].sqrt(), wr[0].sqrt());
    let inv = 1.0f32 / (&sl + &sr);
    let u = (&sl * &wl[1] + &sr * &wr[1]) * &inv;
    let v = (&sl * &wl[2] + &sr * &wr[2]) * &inv;
    let hl = cf(GAMMA) * &wl[3] / (cf(G1) * &wl[0]) + 0.5f32 * (&wl[1] * &wl[1] + &wl[2] * &wl[2]);
    let hr = cf(GAMMA) * &wr[3] / (cf(G1) * &wr[0]) + 0.5f32 * (&wr[1] * &wr[1] + &wr[2] * &wr[2]);
    let h = (&sl * &hl + &sr * &hr) * &inv;
    let q2 = &u * &u + &v * &v;
    let c2 = (cf(G1) * (&h - 0.5f32 * &q2)).maximum(1e-30f32);
    let c = c2.sqrt();
    let ur2 = lm.ur2(&q2, &c2);
    let a = &u * nx + &v * nr;
    // preconditioned eigenvalue data: b = U_r^2 / c^2, u' = a (1 + b) / 2, c' = sqrt(a^2 (1 - b)^2 + 4 b c^2) / 2
    let b = &ur2 / &c2;
    let u1 = 0.5f32 * &a * (1.0f32 + &b);
    let omb = 1.0f32 - &b;
    let c1 = 0.5f32 * (&a * &a * &omb * &omb + 4.0f32 * &b * &c2).sqrt();
    let (l2, l3) = (&u1 + &c1, &u1 - &c1);
    let eps = eps_fix * &c;
    let fix = |l: &F| -> F {
        let al = l.abs();
        select(&al.ge(&eps), &al, 0.5f32 * (l * l / &eps + &eps))
    };
    let (e1, e2, e3) = (fix(&a), fix(&l2), fix(&l3));
    let d1 = (&e2 - &e1) / (&l2 - &a);
    let d2 = ((&e3 - &e1) / (&l3 - &a) - &d1) / (&l3 - &l2);
    let kappa = kappa_f(&ur2, &c2);
    let f = &kappa / (1.0f32 + &kappa * &c2);
    let g = pressure_row(&u, &v);
    let am = flux_jacobian_h(&u, &v, &h, nx, nr);
    let m = left_rank1(&am, &scaled_a(&-&f, &u, &v, &h), &g);
    let b1 = m.sub_diag(&a);
    let b2 = m.sub_diag(&l2);
    let prod = b1.mm(&b2);
    let pm = b1.scale(&d1).add(&prod.scale(&d2)).add_diag(&e1);
    left_rank1(&pm, &scaled_a(&kappa, &u, &v, &h), &g)
}

/// The preconditioning matrix `P` of every cell (`[ni, nj]` entries, `P = I` where `U_r = c` and in solid cells) from the cell
/// primitives `wk`; `solid` masks the solid cells.
fn precond_p(wk: &V4, lm: &LmGpu, solid: Option<&Array<bool>>) -> [F; 16] {
    let [rho, u, v, p] = wk;
    let q2 = u * u + v * v;
    let c2 = cf(GAMMA) * p / rho;
    let h = cf(GAMMA) * p / (cf(G1) * rho) + 0.5f32 * &q2;
    let kappa = kappa_f(&lm.ur2(&q2, &c2), &c2);
    let ka = scaled_a(&kappa, u, v, &h);
    let g = pressure_row(u, v);
    let g1 = cf(G1);
    std::array::from_fn(|n| {
        let (i, j) = (n / 4, n % 4);
        let gj = if j < 3 { &ka[i] * &g[j] } else { &ka[i] * g1 };
        let e = if i == j { 1.0f32 + gj } else { gj };
        match solid {
            Some(s) => select(s, if i == j { 1.0f32 } else { 0.0f32 }, &e),
            None => e,
        }
    })
}


/// `rho = q0, u = q1 / rho, v = q2 / rho, p = (g - 1) (E - rho (u^2 + v^2) / 2)` in f32.
fn cons_to_prim_f(q: &V4) -> V4 {
    let u = &q[1] / &q[0];
    let v = &q[2] / &q[0];
    let p = cf(G1) * (&q[3] - 0.5f32 * &q[0] * (&u * &u + &v * &v));
    [q[0].clone(), u, v, p]
}

/// `[rho, rho u, rho v, p / (g - 1) + rho (u^2 + v^2) / 2]` in f32.
fn prim_to_cons_f(w: &V4) -> V4 {
    let [rho, u, v, p] = w;
    [rho.clone(), rho * u, rho * v, p / cf(G1) + 0.5f32 * rho * (u * u + v * v)]
}

/// `A = d(F.n)/dU` of the primitive state `w` for the unit normal `(n_x, n_r)` (conservative variables `(rho, rho u, rho v, E)`):
/// `h = g p / ((g - 1) rho) + q^2 / 2` and the rows of [`flux_jacobian_h`].
fn flux_jacobian_f(w: &V4, nx: &F, nr: &F) -> Blk {
    let [rho, u, v, p] = w;
    let h = cf(GAMMA) * p / (cf(G1) * rho) + 0.5f32 * (u * u + v * v);
    flux_jacobian_h(u, v, &h, nx, nr)
}

/// [`flux_jacobian_f`] from the velocity and the total enthalpy `h` (the density does not enter `A(u, v, H)`);
/// with `th = u n_x + v n_r`, `phi = (g - 1) q^2 / 2` the rows are the standard Euler Jacobian.
fn flux_jacobian_h(u: &F, v: &F, h: &F, nx: &F, nr: &F) -> Blk {
    let g1 = cf(G1);
    let q2 = u * u + v * v;
    let th = u * nx + v * nr;
    let phi = (0.5f32 * g1) * &q2;
    let a = E::A;
    Blk([
        E::Z,
        a(nx.clone()),
        a(nr.clone()),
        E::Z,
        a(&phi * nx - u * &th),
        a(&th + (cf(2.0 - GAMMA) * u) * nx),
        a(u * nr - (g1 * v) * nx),
        a(g1 * nx),
        a(&phi * nr - v * &th),
        a(v * nx - (g1 * u) * nr),
        a(&th + (cf(2.0 - GAMMA) * v) * nr),
        a(g1 * nr),
        a(&th * (&phi - h)),
        a(h * nx - (g1 * u) * &th),
        a(h * nr - (g1 * v) * &th),
        a(cf(GAMMA) * &th),
    ])
}

/// `|u_n| + c` of the primitive state `w` for the unit normal `(n_x, n_r)`.
fn spectral_f(w: &V4, nx: &F, nr: &F) -> F {
    (&w[1] * nx + &w[2] * nr).abs() + (cf(GAMMA) * &w[3] / &w[0]).sqrt()
}

/// `|A|` of the Roe-averaged state of `wl`, `wr`: `d1 (A - a I) + d2 (A - a I)(A - (a + c) I) + e1 I` with `a = u~_n`, entropy-fixed moduli `e1, e2, e3` of
/// `a`, `a + c`, `a - c`, `d1 = (e2 - e1) / c`, `d2 = (e2 + e3 - 2 e1) / (2 c^2)`.
fn abs_jacobian_f(wl: &V4, wr: &V4, nx: &F, nr: &F, eps_fix: f32) -> Blk {
    let (sl, sr) = (wl[0].sqrt(), wr[0].sqrt());
    let inv = 1.0f32 / (&sl + &sr);
    let u = (&sl * &wl[1] + &sr * &wr[1]) * &inv;
    let v = (&sl * &wl[2] + &sr * &wr[2]) * &inv;
    let hl = cf(GAMMA) * &wl[3] / (cf(G1) * &wl[0]) + 0.5f32 * (&wl[1] * &wl[1] + &wl[2] * &wl[2]);
    let hr = cf(GAMMA) * &wr[3] / (cf(G1) * &wr[0]) + 0.5f32 * (&wr[1] * &wr[1] + &wr[2] * &wr[2]);
    let h = (&sl * &hl + &sr * &hr) * &inv;
    let c = (cf(G1) * (&h - 0.5f32 * (&u * &u + &v * &v))).maximum(1e-30f32).sqrt();
    let a = &u * nx + &v * nr;
    let eps = eps_fix * &c;
    let fix = |l: &F| -> F {
        let al = l.abs();
        select(&al.ge(&eps), &al, 0.5f32 * (l * l / &eps + &eps))
    };
    let (e1, e2, e3) = (fix(&a), fix(&(&a + &c)), fix(&(&a - &c)));
    let d1 = (&e2 - &e1) / &c;
    let d2 = (&e2 + &e3 - 2.0f32 * &e1) / (2.0f32 * &c * &c);
    let am = flux_jacobian_h(&u, &v, &h, nx, nr);
    let b1 = am.sub_diag(&a);
    let b2 = am.sub_diag(&(&a + &c));
    let prod = b1.mm(&b2);
    b1.scale(&d1).add(&prod.scale(&d2)).add_diag(&e1)
}

/// Dissipation matrix of the face between `l` and `r`: Roe-type `|A|` blended with the scalar Rusanov `lambda I` (`lambda = max(|u_n| + c)`)
/// by the shock weight `t`; `roe = false`: `lambda I` alone.
fn dissipation_f(l: &V4, r: &V4, nx: &F, nr: &F, p: &ImplicitParams) -> Blk {
    let lam = spectral_f(l, nx, nr).maximum(spectral_f(r, nx, nr));
    if p.roe {
        let t = shock_weight_f(&l[3], &r[3]);
        abs_jacobian_f(l, r, nx, nr, cf(p.eps_fix)).scale(&(1.0f32 - &t)).add_diag(&(&t * &lam))
    } else {
        Blk::zero().add_diag(&lam)
    }
}

/// [`dissipation_f`] with the preconditioning: the Roe-type part is `P |P^-1 A|` ([`abs_jacobian_pc_f`]); the Rusanov part (shock blend,
/// `lambda = max(|u_n| + c)` of the two states) and `roe = false` are those of the right-hand side's `lambda`.
fn dissipation_pc_f(l: &V4, r: &V4, nx: &F, nr: &F, p: &ImplicitParams, lm: &LmGpu) -> Blk {
    let lam = spectral_f(l, nx, nr).maximum(spectral_f(r, nx, nr));
    if p.roe {
        let t = shock_weight_f(&l[3], &r[3]);
        abs_jacobian_pc_f(l, r, nx, nr, cf(p.eps_fix), lm).scale(&(1.0f32 - &t)).add_diag(&(&t * &lam))
    } else {
        Blk::zero().add_diag(&lam)
    }
}


/// [`characteristic_ghost`] in f32 (the same Riemann-invariant far field).
fn characteristic_ghost_f(fs: &[f64; 4], interior: &V4, nx: &F, nr: &F) -> V4 {
    let ci = (cf(GAMMA) * &interior[3] / &interior[0]).sqrt();
    let uni = &interior[1] * nx + &interior[2] * nr;
    let m = &uni / &ci;
    let ce = (GAMMA * fs[3] / fs[0]).sqrt();
    let une = cf(fs[1]) * nx + cf(fs[2]) * nr;
    let r_out = &uni + 2.0f32 * &ci / cf(G1);
    let r_in = &une - cf(2.0 * ce / G1);
    let un_b = 0.5f32 * (&r_out + &r_in);
    let c_b = (cf(0.25 * G1) * (&r_out - &r_in)).maximum(1e-8f32);
    let from_interior = un_b.ge(0.0f32);
    let rf = [select(&from_interior, &interior[0], cf(fs[0])), select(&from_interior, &interior[1], cf(fs[1])), select(&from_interior, &interior[2], cf(fs[2]))];
    let un_ref = select(&from_interior, &uni, &une);
    let c_ref = select(&from_interior, &ci, cf(ce));
    let q = &c_b / &c_ref;
    let q2 = &q * &q;
    let rho = &rf[0] * (&q2 * &q2 * &q);
    let dn = &un_b - &un_ref;
    let riemann = [rho.clone(), &rf[1] + &dn * nx, &rf[2] + &dn * nr, &rho * &c_b * &c_b / cf(GAMMA)];
    let super_in = m.le(-1.0f32);
    let super_out = m.ge(1.0f32);
    std::array::from_fn(|k| select(&super_in, cf(fs[k]), select(&super_out, &interior[k], &riemann[k])))
}

/// [`pressure_outflow_ghost`] in f32.
fn pressure_outflow_ghost_f(p_back: f64, interior: &V4, nx: &F, nr: &F) -> V4 {
    let ci = (cf(GAMMA) * &interior[3] / &interior[0]).sqrt();
    let m = (&interior[1] * nx + &interior[2] * nr) / &ci;
    [interior[0].clone(), interior[1].clone(), interior[2].clone(), select(&m.ge(1.0f32), &interior[3], cf(p_back))]
}

/// `T = dU_ghost / dU_interior` of a boundary's first ghost layer.
#[allow(clippy::large_enum_variant)]
enum Tj {
    /// Fixed free stream.
    Zero,
    /// Zero-gradient extrapolation.
    Eye,
    Mat(Blk),
}

/// `m T`.
fn times_t(m: &Blk, t: &Tj) -> Option<Blk> {
    match t {
        Tj::Zero => None,
        Tj::Eye => Some(m.clone()),
        Tj::Mat(t) => Some(m.mm(t)),
    }
}

/// Reflection matrix of the conserved variables about the wall normal `(n_x, n_r)`: momentum mirrored, scalars kept.
fn reflection_f(nx: &F, nr: &F) -> Blk {
    let (nxx, nxr, nrr) = (nx * nx, nx * nr, nr * nr);
    let a = E::A;
    Blk([
        E::O,
        E::Z,
        E::Z,
        E::Z,
        E::Z,
        a(1.0f32 - 2.0f32 * &nxx),
        a(-2.0f32 * &nxr),
        E::Z,
        E::Z,
        a(-2.0f32 * &nxr),
        a(1.0f32 - 2.0f32 * &nrr),
        E::Z,
        E::Z,
        E::Z,
        E::Z,
        E::O,
    ])
}
