pub type S = f32;

fn c(x: f64) -> S {
    x as f32
}

/// Host data (row-major, `i` fastest) as an array of `shape`.
fn up(ctx: &Context, data: &[f64], shape: impl Into<luma::Shape>) -> Result<A> {
    let v: Vec<f32> = data.iter().map(|&x| x as f32).collect();
    Array::from_slice_on(ctx, &v, shape)
}

fn to_f64(a: &A) -> Result<Vec<f64>> {
    Ok(a.to_vec()?.into_iter().map(f64::from).collect())
}

/// The density residual of every step, recorded on the GPU.
fn records(until: luma::Until<'static, State>) -> luma::Until<'static, State> {
    until.record("residual", |s: &State| s[4].clone())
}

fn read_history<T>(run: &luma::Run<T>) -> Result<Vec<f64>> {
    let h = run.history("residual").ok_or_else(|| luma::LumaError::Unsupported("the run recorded no residual history".into()))?;
    Ok(h.iter().map(|&r| f64::from(r)).collect())
}

/// The density residual of every step of a 3D run, recorded on the GPU (`State3` holds it at index 5); with `monitor`, the three force sums (index 10).
fn records3(until: luma::Until<'static, State3>, monitor: bool) -> luma::Until<'static, State3> {
    let mut until = until.record("residual", |s: &State3| s[5].clone());
    if monitor {
        for (q, name) in ["fx", "fz", "mz"].into_iter().enumerate() {
            until = until.record(name, move |s: &State3| s[10].slice(0, q..q + 1));
        }
    }
    until
}

/// The force monitor of every step (`[Fx, Fz, Mz]`, see `records3`).
fn read_forces3(run: &luma::Run<State3>) -> Result<Vec<[f64; 3]>> {
    let missing = || luma::LumaError::Unsupported("the run recorded no force history".into());
    let word = |name: &str| run.history(name).ok_or_else(missing);
    let (x, z, m) = (word("fx")?, word("fz")?, word("mz")?);
    Ok((0..x.len()).map(|i| [f64::from(x[i]), f64::from(z[i]), f64::from(m[i])]).collect())
}

/// The left-hand side of the implicit scheme runs in f32: the f32 view of `a` (here `a` itself) and back.
fn lhs(a: &A) -> Array<f32> {
    a.clone()
}

fn from_lhs(a: &Array<f32>) -> A {
    a.clone()
}
