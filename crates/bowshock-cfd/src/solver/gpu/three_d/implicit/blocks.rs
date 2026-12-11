// The three-factor line-implicit scheme `Scheme3::Implicit` in array ops, `include!`d after `body.rs` and the axisymmetric `implicit.rs`; mirrors `crate::solver::three_d::implicit`. The left-hand side is plain f32
// in both precisions; a 5x5 block `Blk5` has array or constant (`E`) entries, solid cells are identity rows, line solves are Luma's `solve_block_tridiagonal_parts::<25, 5>`.

/// Five f32 fields (primitive state, or a conserved vector).
type V5 = [F; 5];
/// Three f32 fields (a face normal).
type N3 = [F; 3];

/// `[b0, b1, b2, b3, b4]` of a vector of five fields.
fn v5(f: impl FnMut(usize) -> F) -> V5 {
    std::array::from_fn(f)
}


/// A 5x5 block, row-major (`m[5 r + c]`, the CPU `M5`), one entry per row / column pair.
#[derive(Clone)]
struct Blk5([E; 25]);

impl Blk5 {
    fn zero() -> Blk5 {
        Blk5(std::array::from_fn(|_| E::Z))
    }

    fn eye() -> Blk5 {
        Blk5(std::array::from_fn(|k| if k % 6 == 0 { E::O } else { E::Z }))
    }

    fn zip(&self, o: &Blk5, f: impl Fn(&E, &E) -> E) -> Blk5 {
        Blk5(std::array::from_fn(|k| f(&self.0[k], &o.0[k])))
    }

    fn add(&self, o: &Blk5) -> Blk5 {
        self.zip(o, E::add)
    }

    fn sub(&self, o: &Blk5) -> Blk5 {
        self.zip(o, E::sub)
    }

    /// Every entry times the array `s`.
    fn scale(&self, s: &F) -> Blk5 {
        Blk5(std::array::from_fn(|k| self.0[k].scale(s)))
    }

    /// Every array entry times the constant `s` (the entries of a dissipation matrix are arrays or zero).
    fn muls(&self, s: f32) -> Blk5 {
        Blk5(std::array::from_fn(|k| self.0[k].muls(s)))
    }

    /// `self + d I`.
    fn add_diag(&self, d: &F) -> Blk5 {
        Blk5(std::array::from_fn(|k| if k % 6 == 0 { self.0[k].add(&E::A(d.clone())) } else { self.0[k].clone() }))
    }

    /// `self - d I`.
    fn sub_diag(&self, d: &F) -> Blk5 {
        Blk5(std::array::from_fn(|k| if k % 6 == 0 { self.0[k].sub(&E::A(d.clone())) } else { self.0[k].clone() }))
    }

    /// `self o`: `c[5 i + j] = sum_k a[5 i + k] b[5 k + j]`, `k` ascending like the CPU `mm`.
    fn mm(&self, o: &Blk5) -> Blk5 {
        Blk5(std::array::from_fn(|n| {
            let (i, j) = (n / 5, n % 5);
            (0..5).fold(E::Z, |acc, k| acc.add(&self.0[5 * i + k].mul(&o.0[5 * k + j])))
        }))
    }

    /// The part `range` of every array entry along `axis`.
    fn slice(&self, axis: usize, range: std::ops::Range<usize>) -> Blk5 {
        Blk5(std::array::from_fn(|k| match &self.0[k] {
            E::A(a) => E::A(a.slice(axis, range.clone())),
            e => e.clone(),
        }))
    }

    /// All twenty-five entries as arrays (`z` and `o` the arrays of zeros and ones of the shape).
    fn dense(&self, z: &F, o: &F) -> [F; 25] {
        std::array::from_fn(|k| match &self.0[k] {
            E::Z => z.clone(),
            E::O => o.clone(),
            E::A(a) => a.clone(),
        })
    }

    fn of(dense: &[F; 25]) -> Blk5 {
        Blk5(std::array::from_fn(|k| E::A(dense[k].clone())))
    }
}

/// `y = a x` for a block of arrays: `y_i = sum_j a_ij x_j`.
fn mv5(a: &[F; 25], x: &V5) -> V5 {
    v5(|i| &a[5 * i] * &x[0] + &a[5 * i + 1] * &x[1] + &a[5 * i + 2] * &x[2] + &a[5 * i + 3] * &x[3] + &a[5 * i + 4] * &x[4])
}
