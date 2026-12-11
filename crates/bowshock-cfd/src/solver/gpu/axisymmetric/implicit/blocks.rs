// The line-implicit scheme `Scheme::Implicit` in array ops, `include!`d after `body.rs`; mirrors `crate::solver::axisymmetric::implicit`. The left-hand side (Jacobians,
// dissipation, dt, line solves) is plain f32: it only steers the iteration, the fixed point is that of the `S`-precision residual.

use crate::solver::axisymmetric::solver::Scheme;

/// Four f32 fields (primitive state, or a conserved vector).
type V4 = [F; 4];

/// A 4x4 block, row-major (`m[4 r + c]`, the CPU `M4`), one entry per row / column pair.
#[derive(Clone)]
struct Blk([E; 16]);

impl Blk {
    fn zero() -> Blk {
        Blk(std::array::from_fn(|_| E::Z))
    }

    fn eye() -> Blk {
        Blk(std::array::from_fn(|k| if k % 5 == 0 { E::O } else { E::Z }))
    }

    fn zip(&self, o: &Blk, f: impl Fn(&E, &E) -> E) -> Blk {
        Blk(std::array::from_fn(|k| f(&self.0[k], &o.0[k])))
    }

    fn add(&self, o: &Blk) -> Blk {
        self.zip(o, E::add)
    }

    fn sub(&self, o: &Blk) -> Blk {
        self.zip(o, E::sub)
    }

    /// Every entry times the array `s`.
    fn scale(&self, s: &F) -> Blk {
        Blk(std::array::from_fn(|k| self.0[k].scale(s)))
    }

    /// `self + d I`.
    fn add_diag(&self, d: &F) -> Blk {
        Blk(std::array::from_fn(|k| if k % 5 == 0 { self.0[k].add(&E::A(d.clone())) } else { self.0[k].clone() }))
    }

    /// `self - d I`.
    fn sub_diag(&self, d: &F) -> Blk {
        Blk(std::array::from_fn(|k| if k % 5 == 0 { self.0[k].sub(&E::A(d.clone())) } else { self.0[k].clone() }))
    }

    /// `self o`: `c[4 i + j] = sum_k a[4 i + k] b[4 k + j]`, `k` ascending like the CPU `mm`.
    fn mm(&self, o: &Blk) -> Blk {
        Blk(std::array::from_fn(|n| {
            let (i, j) = (n / 4, n % 4);
            (0..4).fold(E::Z, |acc, k| acc.add(&self.0[4 * i + k].mul(&o.0[4 * k + j])))
        }))
    }

    /// The part `range` of every array entry along `axis`.
    fn slice(&self, axis: usize, range: std::ops::Range<usize>) -> Blk {
        Blk(std::array::from_fn(|k| match &self.0[k] {
            E::A(a) => E::A(a.slice(axis, range.clone())),
            e => e.clone(),
        }))
    }

    /// All sixteen entries as arrays (`z` and `o` the arrays of zeros and ones of the shape).
    fn dense(&self, z: &F, o: &F) -> [F; 16] {
        std::array::from_fn(|k| match &self.0[k] {
            E::Z => z.clone(),
            E::O => o.clone(),
            E::A(a) => a.clone(),
        })
    }

    fn of(dense: &[F; 16]) -> Blk {
        Blk(std::array::from_fn(|k| E::A(dense[k].clone())))
    }
}

/// `y = a x` for a block of arrays: `y_i = a_i0 x_0 + a_i1 x_1 + a_i2 x_2 + a_i3 x_3`.
fn mv(a: &[F; 16], x: &V4) -> V4 {
    std::array::from_fn(|i| &a[4 * i] * &x[0] + &a[4 * i + 1] * &x[1] + &a[4 * i + 2] * &x[2] + &a[4 * i + 3] * &x[3])
}
