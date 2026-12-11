/// The blocks `lo`, `d`, `up` of `I - dt J_dir` of every cell (`[ni, nj, nk]` arrays, lazy expressions of the face matrices below), and the face matrices.
struct Factor3 {
    /// The wedge's pressure-source block of the j factor: `(a_r = dt/V (A1 n1[r] - A0 n0[r]), dp)` (see `factor3`), `None` elsewhere.
    src: Option<([F; 3], [F; 5])>,
    lo: [F; 25],
    d: [F; 25],
    up: [F; 25],
    /// The face matrices `FL`, `FR` of the direction (`[.., n + 1, ..]` arrays, evaluated) and the cell coefficients `s_l`, `s_u` they enter with.
    fl: [F; 25],
    fr: [F; 25],
    s_l: F,
    s_u: F,
    /// The states of the two end cells of the lines (`m = 0`, `m = n - 1`, `[1, ..]` slices): the ghost Jacobians of the line ends depend on them (the outflow).
    edge: [V5; 2],
}

/// Roe-averaged entropy-fixed `|u_n|, |u_n + c|, |u_n - c|` of the face states `wl`, `wr` (the eigenvalues of [`abs_jacobian_f5`]).
fn roe_eigs_f5(wl: &V5, wr: &V5, n: &N3, eps_fix: f32) -> [F; 3] {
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
    [fix(&a), fix(&(&a + &c)), fix(&(&a - &c))]
}

/// The eigensystem `A(w, n) = R diag(u_n, u_n, u_n, u_n + c, u_n - c) L` in conservative variables (the CPU `diag::eig3`), as arrays over the cells; `R`
/// and `L` are applied by formula, never formed.
struct Eig {
    n: N3,
    t1: N3,
    t2: N3,
    vel: N3,
    c: F,
    k: F,
    h: F,
    th: F,
    b2: F,
    vt1: F,
    vt2: F,
}

impl Eig {
    /// From the primitive cell state `w` and the unit normal `n`; the tangents `t1 = e x n` (normalised) and `t2 = n x t1`, `e` the axis of the smallest `|n|`.
    fn new(w: &V5, n: &N3) -> Eig {
        let (a0, a1, a2) = (n[0].abs(), n[1].abs(), n[2].abs());
        // ties go to the lower axis within 1e-4, as on the CPU (`diag::tangents`): the choice of the pair changes the scheme, so it must not depend on rounding
        let c0 = a0.le(&a1 + 1e-4f32) & a0.le(&a2 + 1e-4f32);
        let c1 = a1.le(&a2 + 1e-4f32);
        let ex = select(&c0, 1.0f32, 0.0f32);
        let ey = select(&c0, 0.0f32, select(&c1, 1.0f32, 0.0f32));
        let ez = 1.0f32 - &ex - &ey;
        let t1: N3 = [&ey * &n[2] - &ez * &n[1], &ez * &n[0] - &ex * &n[2], &ex * &n[1] - &ey * &n[0]];
        let len = (&t1[0] * &t1[0] + &t1[1] * &t1[1] + &t1[2] * &t1[2]).sqrt();
        let t1: N3 = std::array::from_fn(|q| &t1[q] / &len);
        let t2: N3 = [&n[1] * &t1[2] - &n[2] * &t1[1], &n[2] * &t1[0] - &n[0] * &t1[2], &n[0] * &t1[1] - &n[1] * &t1[0]];
        let n = n.clone();
        let vel: N3 = [w[1].clone(), w[2].clone(), w[3].clone()];
        let c = (cf(GAMMA) * &w[4] / &w[0]).sqrt();
        let k = 0.5f32 * (&vel[0] * &vel[0] + &vel[1] * &vel[1] + &vel[2] * &vel[2]);
        let h = &c * &c / cf(G1) + &k;
        let th = &vel[0] * &n[0] + &vel[1] * &n[1] + &vel[2] * &n[2];
        let b2 = cf(G1) / (&c * &c);
        let vt1 = &vel[0] * &t1[0] + &vel[1] * &t1[1] + &vel[2] * &t1[2];
        let vt2 = &vel[0] * &t2[0] + &vel[1] * &t2[1] + &vel[2] * &t2[2];
        Eig { n, t1, t2, vel, c, k, h, th, b2, vt1, vt2 }
    }

    /// `y = L x`: with `a = b1 x0 - b2 u.x + b2 x4` (`b1 = b2 k`) and `q = (n.x - u_n x0) / c`: `y = (x0 - a, t1.x - vt1 x0, t2.x - vt2 x0, (a + q) / 2, (a - q) / 2)`.
    fn cons_to_char(&self, x: &V5) -> V5 {
        let ur = &self.vel[0] * &x[1] + &self.vel[1] * &x[2] + &self.vel[2] * &x[3];
        let nr = &self.n[0] * &x[1] + &self.n[1] * &x[2] + &self.n[2] * &x[3];
        let a = &self.b2 * &self.k * &x[0] - &self.b2 * &ur + &self.b2 * &x[4];
        let q = (&nr - &self.th * &x[0]) / &self.c;
        let tx = |t: &N3, vt: &F| &t[0] * &x[1] + &t[1] * &x[2] + &t[2] * &x[3] - vt * &x[0];
        [&x[0] - &a, tx(&self.t1, &self.vt1), tx(&self.t2, &self.vt2), 0.5f32 * (&a + &q), 0.5f32 * (&a - &q)]
    }

    /// `x = R y`: with `s = y3 + y4`, `d = y3 - y4`: `x = (y0 + s, vel (y0 + s) + t1 y1 + t2 y2 + c n d, k y0 + vt1 y1 + vt2 y2 + h s + c u_n d)`.
    fn char_to_cons(&self, y: &V5) -> V5 {
        let s = &y[3] + &y[4];
        let d = &y[3] - &y[4];
        let m = &y[0] + &s;
        let cd = &self.c * &d;
        let mom = |q: usize| &self.vel[q] * &m + &self.t1[q] * &y[1] + &self.t2[q] * &y[2] + &self.n[q] * &cd;
        [m.clone(), mom(0), mom(1), mom(2), &self.k * &y[0] + &self.vt1 * &y[1] + &self.vt2 * &y[2] + &self.h * &s + &self.th * &cd]
    }
}

/// The diagonal factor of one direction: the eigensystem and the scalar coefficients of the three distinct eigenvalues (`u_n`, `u_n + c`, `u_n - c`).
struct DiagFac3 {
    eig: Eig,
    lo: [F; 3],
    d: [F; 3],
    up: [F; 3],
}
