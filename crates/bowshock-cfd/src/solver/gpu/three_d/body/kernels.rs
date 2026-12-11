/// `rho = q0, u = q1 / rho, v = q2 / rho, w = q3 / rho, p = (g - 1) (E - rho (u^2 + v^2 + w^2) / 2)`. One division (`1 / rho`) and three products: a
/// double-float division is the most expensive operation of the record, and this one is evaluated for every cell of the padded state.
pub fn cons_to_prim3(q: Rec3) -> Rec3 {
    let inv = c(1.0) / &q[0];
    let u = &q[1] * &inv;
    let v = &q[2] * &inv;
    let w = &q[3] * &inv;
    let p = c(G1) * (&q[4] - c(0.5) * &q[0] * (&u * &u + &v * &v + &w * &w));
    let [rho, ..] = q;
    [rho, u, v, w, p]
}

/// One side of a face with the quantities both Riemann solvers need, built once: normal velocity `u_n = u.n`, total energy
/// `E = p / (g - 1) + rho |u|^2 / 2`, sound speed `c = sqrt(g p / rho)` and the flux `F.n = [rho u_n, rho u u_n + p n, (E + p) u_n]`.
struct Side3<'a> {
    w: &'a Rec3,
    un: A,
    e: A,
    c: A,
    f: Rec3,
}

impl<'a> Side3<'a> {
    fn new(w: &'a Rec3, n: &Vec3) -> Side3<'a> {
        let [rho, u, v, ww, p] = w;
        let un = u * &n[0] + v * &n[1] + ww * &n[2];
        let e = p / c(G1) + c(0.5) * rho * (u * u + v * v + ww * ww);
        let f = [rho * &un, rho * u * &un + p * &n[0], rho * v * &un + p * &n[1], rho * ww * &un + p * &n[2], (&e + p) * &un];
        Side3 { w, un, e, c: (c(GAMMA) * p / rho).sqrt(), f }
    }
}

/// `w` reflected about a wall of unit normal `n`: `v - 2 (v.n) n`.
fn reflect3(w: &Rec3, n: &Vec3) -> Rec3 {
    let un = &w[1] * &n[0] + &w[2] * &n[1] + &w[3] * &n[2];
    [w[0].clone(), &w[1] - c(2.0) * &un * &n[0], &w[2] - c(2.0) * &un * &n[1], &w[3] - c(2.0) * &un * &n[2], w[4].clone()]
}


/// MUSCL reconstruction at the face between the cells `m1 | p0` (`m2`, `p1` the outer neighbours); `(v, w)` is limited in the cylindrical frame of the face (`rot = [sin, cos]` of its azimuth)
/// and rotated back. A side with non-positive reconstructed density or pressure, or vanishing slopes, is the cell value.
fn reconstruct3(m2: &Rec3, m1: &Rec3, p0: &Rec3, p1: &Rec3, lim: Limiter, rot: &[A; 2]) -> (Rec3, Rec3) {
    if lim == Limiter::FirstOrder {
        return (m1.clone(), p0.clone());
    }
    let (s, co) = (&rot[0], &rot[1]);
    // `(v, w) -> (v s + w co, v co - w s)` is its own inverse (a reflection for `s^2 + co^2 = 1`): the same map takes the states into the frame and back
    let turn = |w: &Rec3| -> Rec3 { [w[0].clone(), w[1].clone(), &w[2] * s + &w[3] * co, &w[2] * co - &w[3] * s, w[4].clone()] };
    let (a, b, cc, d) = (turn(m2), turn(m1), turn(p0), turn(p1));
    let l = rec3(|k| &b[k] + c(0.5) * limited_slope(&(&b[k] - &a[k]), &(&cc[k] - &b[k]), lim));
    let r = rec3(|k| &cc[k] - c(0.5) * limited_slope(&(&cc[k] - &b[k]), &(&d[k] - &cc[k]), lim));
    let ok_l = l[0].gt(c(0.0)) & l[4].gt(c(0.0));
    let ok_r = r[0].gt(c(0.0)) & r[4].gt(c(0.0));
    let same = |x: &Rec3, y: &Rec3| x[0].eq(&y[0]) & x[1].eq(&y[1]) & x[2].eq(&y[2]) & x[3].eq(&y[3]) & x[4].eq(&y[4]);
    let (same_l, same_r) = (same(&l, &b), same(&r, &cc));
    let (bl, br) = (turn(&l), turn(&r));
    (rec3(|k| select(&ok_l, select(&same_l, &m1[k], &bl[k]), &m1[k])), rec3(|k| select(&ok_r, select(&same_r, &p0[k], &br[k]), &p0[k])))
}

/// HLLC wave speeds `[S_L, S_R, S_M]` for the 3D Euler equations on the unit normal `n` (Roe-averaged `S_L`, `S_R`).
fn hllc_speeds3(l: &Side3, r: &Side3, n: &Vec3) -> [A; 3] {
    let [rl, ul, vl, zl, pl] = l.w;
    let [rr, ur, vr, zr, pr] = r.w;
    let (unl, unr, cl, cr, el, er) = (&l.un, &r.un, &l.c, &r.c, &l.e, &r.e);

    // Roe averages
    let sql = rl.sqrt();
    let sqr = rr.sqrt();
    let inv = c(1.0) / (&sql + &sqr);
    let uh = (&sql * ul + &sqr * ur) * &inv;
    let vh = (&sql * vl + &sqr * vr) * &inv;
    let wh = (&sql * zl + &sqr * zr) * &inv;
    let hl = (el + pl) / rl;
    let hr = (er + pr) / rr;
    let hh = (&sql * &hl + &sqr * &hr) * &inv;
    let ch2 = c(G1) * (&hh - c(0.5) * (&uh * &uh + &vh * &vh + &wh * &wh));
    let ch = ch2.maximum(c(1e-30)).sqrt();
    let unh = &uh * &n[0] + &vh * &n[1] + &wh * &n[2];

    let sl = (unl - cl).minimum(&unh - &ch);
    let sr = (unr + cr).maximum(&unh + &ch);
    let sl_un = &sl - unl;
    let sr_un = &sr - unr;
    let sm = (pr - pl + rl * unl * &sl_un - rr * unr * &sr_un) / (rl * &sl_un - rr * &sr_un);
    [sl, sr, sm]
}

/// The HLLC flux from the wave speeds of [`hllc_speeds3`]: `F_K + S_K (U*_K - U_K)`, `U*_K = fac [1, u + (S_M - u_n) n, E / rho + (S_M - u_n)
/// (S_M + p / (rho (S_K - u_n)))]`, both tangential velocity components carried passively by the contact.
fn hllc_flux3(l: &Side3, r: &Side3, n: &Vec3, speeds: &[A; 3]) -> Rec3 {
    let [sl, sr, sm] = speeds;
    let sl_un = sl - &l.un;
    let sr_un = sr - &r.un;

    let star = |k: &Side3, s: &A, s_un: &A| -> Rec3 {
        let [r, u, v, ww, p] = k.w;
        let (f, e) = (&k.f, &k.e);
        let fac = r * s_un / (s - sm);
        let sm_un = sm - &k.un;
        [
            &f[0] + s * (&fac - r),
            &f[1] + s * (&fac * (u + &sm_un * &n[0]) - r * u),
            &f[2] + s * (&fac * (v + &sm_un * &n[1]) - r * v),
            &f[3] + s * (&fac * (ww + &sm_un * &n[2]) - r * ww),
            &f[4] + s * (&fac * (e / r + &sm_un * (sm + p / (r * s_un))) - e),
        ]
    };
    let star_l = star(l, sl, &sl_un);
    let star_r = star(r, sr, &sr_un);

    let left = sl.ge(c(0.0));
    let right = sr.le(c(0.0));
    let contact_left = sm.ge(c(0.0));
    rec3(|k| select(&left, &l.f[k], select(&right, &r.f[k], select(&contact_left, &star_l[k], &star_r[k]))))
}

/// Rusanov flux `F = (F_L + F_R) / 2 - s_max (U_R - U_L) / 2`, `s_max = max(|u_nL| + c_L, |u_nR| + c_R)`.
fn rusanov3(l: &Side3, r: &Side3) -> Rec3 {
    let [rl, ul, vl, zl, _] = l.w;
    let [rr, ur, vr, zr, _] = r.w;
    let smax = (l.un.abs() + &l.c).maximum(r.un.abs() + &r.c);
    let dq = [rr - rl, rr * ur - rl * ul, rr * vr - rl * vl, rr * zr - rl * zl, &r.e - &l.e];
    rec3(|k| c(0.5) * (&l.f[k] + &r.f[k]) - c(0.5) * &smax * &dq[k])
}

/// Low-Mach scaling of the face-normal velocity jump: `z = clamp(max(M_L, M_R), 0.05, 1)`, `u_n' = u_avg + z (u_n - u_avg)` on both sides,
/// untouched for `z >= 1`.
fn low_mach_states3(l: Rec3, r: Rec3, n: &Vec3) -> (Rec3, Rec3) {
    let unl = &l[1] * &n[0] + &l[2] * &n[1] + &l[3] * &n[2];
    let unr = &r[1] * &n[0] + &r[2] * &n[1] + &r[3] * &n[2];
    let ml = (&l[1] * &l[1] + &l[2] * &l[2] + &l[3] * &l[3]).sqrt() / (c(GAMMA) * &l[4] / &l[0]).sqrt();
    let mr = (&r[1] * &r[1] + &r[2] * &r[2] + &r[3] * &r[3]).sqrt() / (c(GAMMA) * &r[4] / &r[0]).sqrt();
    let z = ml.maximum(&mr).maximum(c(LOW_MACH_FLOOR)).minimum(c(1.0));
    let active = z.lt(c(1.0));
    let avg = c(0.5) * (&unl + &unr);
    let dl = &avg + &z * (&unl - &avg) - &unl;
    let dr = &avg + &z * (&unr - &avg) - &unr;
    let fix = |w: Rec3, d: &A| -> Rec3 {
        let [rho, u, v, ww, p] = w;
        [rho, select(&active, &u + d * &n[0], &u), select(&active, &v + d * &n[1], &v), select(&active, &ww + d * &n[2], &ww), p]
    };
    (fix(l, &dl), fix(r, &dr))
}

/// Complete face kernel: MUSCL + (low-Mach) + `(1 - theta) HLLC + theta Rusanov`. `split` evaluates the reconstructed states and the shock weight
/// first (`cache`), as `face_flux_lm` does.
fn face_flux_lm3(m2: &Rec3, m1: &Rec3, p0: &Rec3, p1: &Rec3, lim: Limiter, n: &Vec3, rot: &[A; 2], low_mach: bool, split: bool) -> Rec3 {
    let (l, r) = reconstruct3(m2, m1, p0, p1, lim, rot);
    let (l, r) = if low_mach { low_mach_states3(l, r, n) } else { (l, r) };
    let t = shock_weight(&m1[4], &p0[4]);
    let (l, r, t) = if split { (l, r, t).cache() } else { (l, r, t) };
    let (sl, sr) = (Side3::new(&l, n), Side3::new(&r, n));
    let hllc = hllc_flux3(&sl, &sr, n, &hllc_speeds3(&sl, &sr, n));
    let rus = rusanov3(&sl, &sr);
    rec3(|k| (c(1.0) - &t) * &hllc[k] + &t * &rus[k])
}


/// Characteristic far field for the outward unit normal `n` (see `characteristic_ghost`): Riemann invariants `R_out`, `R_in`; entropy and tangential velocity come from the interior for
/// `u_n,b >= 0`, else from the free stream (state `ref`); `M_n <= -1`: free stream, `>= 1`: interior.
fn characteristic_ghost3(fs: &[f64; 5], interior: &Rec3, n: &Vec3) -> Rec3 {
    let ci = (c(GAMMA) * &interior[4] / &interior[0]).sqrt();
    let uni = &interior[1] * &n[0] + &interior[2] * &n[1] + &interior[3] * &n[2];
    let m = &uni / &ci;
    let ce = (GAMMA * fs[4] / fs[0]).sqrt();
    let une = c(fs[1]) * &n[0] + c(fs[2]) * &n[1] + c(fs[3]) * &n[2];
    let r_out = &uni + c(2.0) * &ci / c(G1);
    let r_in = &une - c(2.0 * ce / G1);
    let un_b = c(0.5) * (&r_out + &r_in);
    let c_b = (c(0.25 * G1) * (&r_out - &r_in)).maximum(c(1e-8));
    let from_interior = un_b.ge(c(0.0));
    let rf = [
        select(&from_interior, &interior[0], c(fs[0])),
        select(&from_interior, &interior[1], c(fs[1])),
        select(&from_interior, &interior[2], c(fs[2])),
        select(&from_interior, &interior[3], c(fs[3])),
    ];
    let un_ref = select(&from_interior, &uni, &une);
    let c_ref = select(&from_interior, &ci, c(ce));
    let q = &c_b / &c_ref;
    let q2 = &q * &q;
    let rho = &rf[0] * (&q2 * &q2 * &q);
    let dn = &un_b - &un_ref;
    let riemann = [rho.clone(), &rf[1] + &dn * &n[0], &rf[2] + &dn * &n[1], &rf[3] + &dn * &n[2], &rho * &c_b * &c_b / c(GAMMA)];
    let super_in = m.le(c(-1.0));
    let super_out = m.ge(c(1.0));
    rec3(|k| select(&super_in, c(fs[k]), select(&super_out, &interior[k], &riemann[k])))
}
