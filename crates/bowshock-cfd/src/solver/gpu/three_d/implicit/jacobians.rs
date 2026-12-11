/// The preconditioning of a run, f32 view of `lowmach::LowMach`: the lower bound of the reference velocity `U_r` squared.
#[derive(Clone, Copy)]
struct LmGpu3 {
    ur_min2: f32,
}

/// What a preconditioned step carries: the parameters and the entries of `P` of every cell.
struct Pc3 {
    lm: LmGpu3,
    p: [F; 25],
}

impl LmGpu3 {
    /// The preconditioning of the free stream `fs` when `p.low_mach_precond` is set.
    fn of(p: &ImplicitParams, fs: &[f64; 5]) -> Option<LmGpu3> {
        crate::solver::three_d::lowmach::LowMach::of(p, fs).map(|l| LmGpu3 { ur_min2: (l.ur_min * l.ur_min) as f32 })
    }

    /// `U_r^2 = clamp(|u|^2, U_min^2, c^2)` (`U_r = c`, i.e. `P = I`, is reached exactly).
    fn ur2(&self, q2: &F, c2: &F) -> F {
        q2.maximum(self.ur_min2).minimum(c2)
    }
}

/// `g_0..g_3` of `g = (g - 1)(q^2 / 2, -u, -v, -w, 1)`: `g_4 = g - 1` is a constant.
fn pressure_row5(u: &F, v: &F, w: &F) -> [F; 4] {
    let g1 = cf(G1);
    [0.5f32 * g1 * (u * u + v * v + w * w), -(g1 * u), -(g1 * v), -(g1 * w)]
}

/// `coef (1, u, v, w, h)`.
fn scaled_a5(coef: &F, u: &F, v: &F, w: &F, h: &F) -> V5 {
    [coef.clone(), coef * u, coef * v, coef * w, coef * h]
}

/// `(I + coef a g^T) X` for `a = (1, u, v, w, h)`, given `ca = coef a`: with `coef = kappa` the matrix `P` applied to `X`, with `coef = -kappa / (1 + kappa c^2)` its
/// inverse (`g . a = c^2`). Rank one, so `g^T X` is one row of five dot products.
fn left_rank1_5(x: &Blk5, ca: &V5, g: &[F; 4]) -> Blk5 {
    let g1 = cf(G1);
    let row: [E; 5] = std::array::from_fn(|j| x.0[j].scale(&g[0]).add(&x.0[5 + j].scale(&g[1])).add(&x.0[10 + j].scale(&g[2])).add(&x.0[15 + j].scale(&g[3])).add(&x.0[20 + j].muls(g1)));
    Blk5(std::array::from_fn(|n| x.0[n].add(&row[n % 5].scale(&ca[n / 5]))))
}

/// Dissipation matrix `P |P^-1 A|` of the Roe-averaged state (`lowmach::abs_jacobian_pc3`): `|M|` for `M = P^-1 A` (eigenvalues `a` three times and `u' +- c'`) is the
/// quadratic polynomial through the entropy-fixed `|a|`, `|u' + c'|`, `|u' - c'|` (Newton form), multiplied by `P` (both `P` and `P^-1` applied as rank-one updates).
fn abs_jacobian_pc_f5(wl: &V5, wr: &V5, n: &N3, eps_fix: f32, lm: &LmGpu3) -> Blk5 {
    let (sl, sr) = (wl[0].sqrt(), wr[0].sqrt());
    let inv = 1.0f32 / (&sl + &sr);
    let u = (&sl * &wl[1] + &sr * &wr[1]) * &inv;
    let v = (&sl * &wl[2] + &sr * &wr[2]) * &inv;
    let w = (&sl * &wl[3] + &sr * &wr[3]) * &inv;
    let ke = |q: &V5| 0.5f32 * (&q[1] * &q[1] + &q[2] * &q[2] + &q[3] * &q[3]);
    let hl = cf(GAMMA) * &wl[4] / (cf(G1) * &wl[0]) + ke(wl);
    let hr = cf(GAMMA) * &wr[4] / (cf(G1) * &wr[0]) + ke(wr);
    let h = (&sl * &hl + &sr * &hr) * &inv;
    let q2 = &u * &u + &v * &v + &w * &w;
    let c2 = (cf(G1) * (&h - 0.5f32 * &q2)).maximum(1e-30f32);
    let c = c2.sqrt();
    let ur2 = lm.ur2(&q2, &c2);
    let a = &u * &n[0] + &v * &n[1] + &w * &n[2];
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
    let am = flux_jacobian_h5(&u, &v, &w, &h, n);
    let kappa = kappa_f(&ur2, &c2);
    let g = pressure_row5(&u, &v, &w);
    let ca_p = scaled_a5(&kappa, &u, &v, &w, &h);
    let ca_inv = scaled_a5(&(-&kappa / (1.0f32 + &kappa * &c2)), &u, &v, &w, &h);
    let m = left_rank1_5(&am, &ca_inv, &g);
    let (b1, b2) = (m.sub_diag(&a), m.sub_diag(&l2));
    let prod = b1.mm(&b2);
    let pm = b1.scale(&d1).add(&prod.scale(&d2)).add_diag(&e1);
    left_rank1_5(&pm, &ca_p, &g)
}


/// `rho = q0, u = q1 / rho, v = q2 / rho, w = q3 / rho, p = (g - 1) (E - rho |u|^2 / 2)` in f32.
fn cons_to_prim_f5(q: &V5) -> V5 {
    let u = &q[1] / &q[0];
    let v = &q[2] / &q[0];
    let w = &q[3] / &q[0];
    let p = cf(G1) * (&q[4] - 0.5f32 * &q[0] * (&u * &u + &v * &v + &w * &w));
    [q[0].clone(), u, v, w, p]
}

/// `A = d(F.n)/dU` of the primitive state `w` for the unit normal `n` (conservative variables `(rho, rho u, rho v, rho w, E)`):
/// `h = g p / ((g - 1) rho) + |u|^2 / 2` and the rows of [`flux_jacobian_h5`].
fn flux_jacobian_f5(w: &V5, n: &N3) -> Blk5 {
    let [rho, u, v, ww, p] = w;
    let h = cf(GAMMA) * p / (cf(G1) * rho) + 0.5f32 * (u * u + v * v + ww * ww);
    flux_jacobian_h5(u, v, ww, &h, n)
}

/// [`flux_jacobian_f5`] from the velocity and the total enthalpy `h` (the density does not enter `A(u, v, w, H)`);
/// with `th = u.n`, `phi = (g - 1) |u|^2 / 2` the rows are the standard Euler Jacobian.
fn flux_jacobian_h5(u: &F, v: &F, w: &F, h: &F, n: &N3) -> Blk5 {
    let g1 = cf(G1);
    let (nx, ny, nz) = (&n[0], &n[1], &n[2]);
    let q2 = u * u + v * v + w * w;
    let th = u * nx + v * ny + w * nz;
    let phi = (0.5f32 * g1) * &q2;
    let a = E::A;
    let tg = cf(2.0 - GAMMA);
    Blk5([
        E::Z,
        a(nx.clone()),
        a(ny.clone()),
        a(nz.clone()),
        E::Z,
        a(&phi * nx - u * &th),
        a(&th + (tg * u) * nx),
        a(u * ny - (g1 * v) * nx),
        a(u * nz - (g1 * w) * nx),
        a(g1 * nx),
        a(&phi * ny - v * &th),
        a(v * nx - (g1 * u) * ny),
        a(&th + (tg * v) * ny),
        a(v * nz - (g1 * w) * ny),
        a(g1 * ny),
        a(&phi * nz - w * &th),
        a(w * nx - (g1 * u) * nz),
        a(w * ny - (g1 * v) * nz),
        a(&th + (tg * w) * nz),
        a(g1 * nz),
        a(&th * (&phi - h)),
        a(h * nx - (g1 * u) * &th),
        a(h * ny - (g1 * v) * &th),
        a(h * nz - (g1 * w) * &th),
        a(cf(GAMMA) * &th),
    ])
}

/// `|u_n| + c` of the primitive state `w` for the unit normal `n`.
fn spectral_f5(w: &V5, n: &N3) -> F {
    (&w[1] * &n[0] + &w[2] * &n[1] + &w[3] * &n[2]).abs() + (cf(GAMMA) * &w[4] / &w[0]).sqrt()
}

/// `|A|` of the Roe-averaged state of `wl`, `wr`: `d1 (A - a I) + d2 (A - a I)(A - (a + c) I) + e1 I` with `a = u~_n`, entropy-fixed moduli `e1, e2, e3` of
/// `a`, `a + c`, `a - c`, `d1 = (e2 - e1) / c`, `d2 = (e2 + e3 - 2 e1) / (2 c^2)`.
fn abs_jacobian_f5(wl: &V5, wr: &V5, n: &N3, eps_fix: f32) -> Blk5 {
    let (sl, sr) = (wl[0].sqrt(), wr[0].sqrt());
    let inv = 1.0f32 / (&sl + &sr);
    let u = (&sl * &wl[1] + &sr * &wr[1]) * &inv;
    let v = (&sl * &wl[2] + &sr * &wr[2]) * &inv;
    let w = (&sl * &wl[3] + &sr * &wr[3]) * &inv;
    let ke = |q: &V5| 0.5f32 * (&q[1] * &q[1] + &q[2] * &q[2] + &q[3] * &q[3]);
    let hl = cf(GAMMA) * &wl[4] / (cf(G1) * &wl[0]) + ke(wl);
    let hr = cf(GAMMA) * &wr[4] / (cf(G1) * &wr[0]) + ke(wr);
    let h = (&sl * &hl + &sr * &hr) * &inv;
    let c = (cf(G1) * (&h - 0.5f32 * (&u * &u + &v * &v + &w * &w))).maximum(1e-30f32).sqrt();
    let a = &u * &n[0] + &v * &n[1] + &w * &n[2];
    let eps = eps_fix * &c;
    let fix = |l: &F| -> F {
        let al = l.abs();
        select(&al.ge(&eps), &al, 0.5f32 * (l * l / &eps + &eps))
    };
    let (e1, e2, e3) = (fix(&a), fix(&(&a + &c)), fix(&(&a - &c)));
    let d1 = (&e2 - &e1) / &c;
    let d2 = (&e2 + &e3 - 2.0f32 * &e1) / (2.0f32 * &c * &c);
    let am = flux_jacobian_h5(&u, &v, &w, &h, n);
    let b1 = am.sub_diag(&a);
    let b2 = am.sub_diag(&(&a + &c));
    let prod = b1.mm(&b2);
    b1.scale(&d1).add(&prod.scale(&d2)).add_diag(&e1)
}

/// Dissipation matrix of the face between the states `l` and `r`: Roe-type `|A|` blended with the scalar Rusanov `lambda I`, `lambda = max(|u_n| + c)`
/// of the two states, by the shock weight `t` (`(1 - t) |A| + t lambda I`); `roe = false`: `lambda I` alone.
fn dissipation_f5(l: &V5, r: &V5, n: &N3, p: &ImplicitParams, lm: Option<&LmGpu3>) -> Blk5 {
    if let Some(lm) = lm {
        return dissipation_pc_f5(l, r, n, p, lm);
    }
    let lam = spectral_f5(l, n).maximum(spectral_f5(r, n));
    if p.roe {
        let t = shock_weight_f(&l[4], &r[4]);
        abs_jacobian_f5(l, r, n, cf(p.eps_fix)).scale(&(1.0f32 - &t)).add_diag(&(&t * &lam))
    } else {
        Blk5::zero().add_diag(&lam)
    }
}

/// [`dissipation_f5`] with the low-Mach preconditioning: `P |P^-1 A|` (`lowmach::abs_jacobian_pc3`) blended with the plain Rusanov `lambda I` of the right-hand side.
fn dissipation_pc_f5(l: &V5, r: &V5, n: &N3, p: &ImplicitParams, lm: &LmGpu3) -> Blk5 {
    let lam = spectral_f5(l, n).maximum(spectral_f5(r, n));
    if p.roe {
        let t = shock_weight_f(&l[4], &r[4]);
        abs_jacobian_pc_f5(l, r, n, cf(p.eps_fix), lm).scale(&(1.0f32 - &t)).add_diag(&(&t * &lam))
    } else {
        Blk5::zero().add_diag(&lam)
    }
}


/// `w` reflected about a wall of unit normal `n`: `v - 2 (v.n) n` (f32).
fn reflect_f3(w: &V5, n: &N3) -> V5 {
    let un = &w[1] * &n[0] + &w[2] * &n[1] + &w[3] * &n[2];
    [w[0].clone(), &w[1] - 2.0f32 * &un * &n[0], &w[2] - 2.0f32 * &un * &n[1], &w[3] - 2.0f32 * &un * &n[2], w[4].clone()]
}

/// Reflection matrix of the conserved variables about the wall normal `n`: momentum mirrored, scalars kept (`I - 2 n n^T` on rows / columns 1..3).
fn reflection_f3(n: &N3) -> Blk5 {
    let mut m = Blk5::eye();
    for a in 0..3 {
        for b in 0..3 {
            m.0[5 * (1 + a) + 1 + b] = E::A(if a == b { 1.0f32 - 2.0f32 * &n[a] * &n[b] } else { -2.0f32 * &n[a] * &n[b] });
        }
    }
    m
}

/// `T = dU_ghost / dU_interior` of the first ghost layer of a line end.
#[allow(clippy::large_enum_variant)]
enum Tj5 {
    /// Frozen ghost state (`implicit_bc = false`).
    Zero,
    Mat(Blk5),
}

/// `m T`.
fn times_t5(m: &Blk5, t: &Tj5) -> Option<Blk5> {
    match t {
        Tj5::Zero => None,
        Tj5::Mat(t) => Some(m.mm(t)),
    }
}

/// `a` extended along `dir` by `before` / `after` copies of its edge cells.
fn pad_dir(a: &F, dir: usize, before: usize, after: usize) -> F {
    match dir {
        0 => a.pad([(before, after)], PadMode::Edge),
        1 => a.pad([(0, 0), (before, after)], PadMode::Edge),
        _ => a.pad([(0, 0), (0, 0), (before, after)], PadMode::Edge),
    }
}
