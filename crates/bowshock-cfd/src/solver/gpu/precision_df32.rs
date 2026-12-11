use luma::Df32;

pub type S = Df32;

fn c(x: f64) -> S {
    Df32::from(x)
}

fn up(ctx: &Context, data: &[f64], shape: impl Into<luma::Shape>) -> Result<A> {
    let v: Vec<Df32> = data.iter().map(|&x| Df32::from(x)).collect();
    Array::from_slice_on(ctx, &v, shape)
}

fn to_f64(a: &A) -> Result<Vec<f64>> {
    Ok(a.to_vec()?.into_iter().map(|d| d.to_f64()).collect())
}

/// The density residual of every step, recorded on the GPU as two `f32` values: the history of `iterate_until_all` is
/// `f32`, so the double-float residual `hi + lo` is recorded as its high word and its low word.
fn records(until: luma::Until<'static, State>) -> luma::Until<'static, State> {
    until.record("residual", |s: &State| s[4].to_f32()).record("residual_lo", |s: &State| (&s[4] - s[4].to_f32().to_df32()).to_f32())
}

fn read_history<T>(run: &luma::Run<T>) -> Result<Vec<f64>> {
    let missing = || luma::LumaError::Unsupported("the run recorded no residual history".into());
    let (hi, lo) = (run.history("residual").ok_or_else(missing)?, run.history("residual_lo").ok_or_else(missing)?);
    Ok(hi.iter().zip(lo).map(|(&h, &l)| f64::from(h) + f64::from(l)).collect())
}

/// The 3D counterpart of `records`: the double-float residual (`State3` index 5) as its high and low word; with `monitor`, the three force sums (`State3`
/// index 10) as high and low words too.
fn records3(until: luma::Until<'static, State3>, monitor: bool) -> luma::Until<'static, State3> {
    let mut until = until.record("residual", |s: &State3| s[5].to_f32()).record("residual_lo", |s: &State3| (&s[5] - s[5].to_f32().to_df32()).to_f32());
    if monitor {
        for (q, name) in ["fx", "fz", "mz"].into_iter().enumerate() {
            until = until
                .record(name, move |s: &State3| s[10].slice(0, q..q + 1).to_f32())
                .record(&format!("{name}_lo"), move |s: &State3| (&s[10].slice(0, q..q + 1) - s[10].slice(0, q..q + 1).to_f32().to_df32()).to_f32());
        }
    }
    until
}

/// The force monitor of every step (`[Fx, Fz, Mz]`, see `records3`).
fn read_forces3(run: &luma::Run<State3>) -> Result<Vec<[f64; 3]>> {
    let missing = || luma::LumaError::Unsupported("the run recorded no force history".into());
    let word = |name: &str| run.history(name).ok_or_else(missing);
    let (x, z, m) = (word("fx")?, word("fz")?, word("mz")?);
    let (xl, zl, ml) = (word("fx_lo")?, word("fz_lo")?, word("mz_lo")?);
    Ok((0..x.len()).map(|i| [f64::from(x[i]) + f64::from(xl[i]), f64::from(z[i]) + f64::from(zl[i]), f64::from(m[i]) + f64::from(ml[i])]).collect())
}

/// The left-hand side of the implicit scheme runs in f32: the f32 view of `a` and back.
fn lhs(a: &A) -> Array<f32> {
    a.to_f32()
}

fn from_lhs(a: &Array<f32>) -> A {
    a.to_df32()
}
