/// The geometry of one domain boundary on its edge cells (f32): unit normal of the boundary face and the outward normal.
struct EdgeGeo {
    nx: F,
    nr: F,
    onx: F,
    onr: F,
}

/// Uploaded f32 geometry of one direction: unit normal, length and flux weight `len r_mid` of its faces, and the masks of the first
/// and last cell of every line.
struct LDir {
    nx: F,
    nr: F,
    len: F,
    w: F,
    first: Array<bool>,
    last: Array<bool>,
    /// Zeros and ones of the face shape.
    zero: F,
    one: F,
}

/// The f32 geometry of the left-hand side, uploaded once from the grid (the arrays of `Geo` are of the precision `S`).
struct LGeo {
    /// i faces `[ni + 1, nj]` and j faces `[ni, nj + 1]`.
    dir: [LDir; 2],
    /// Cell volume `V`, area `A` and `A / V`.
    vol: F,
    area: F,
    src: F,
    /// Zeros and ones `[ni, nj]`.
    zero: F,
    one: F,
    /// `[imin, imax, jmin, jmax]`: `[1, nj]` or `[ni, 1]` arrays.
    edge: [EdgeGeo; 4],
}

impl LGeo {
    fn new(ctx: &Context, grid: &Grid) -> Result<LGeo> {
        let (ni, nj) = (grid.ni, grid.nj);
        let face = |f: &[crate::solver::axisymmetric::grid::Face], shape: [usize; 2], g: &dyn Fn(&crate::solver::axisymmetric::grid::Face) -> f64| up_lhs(ctx, &f.iter().map(g).collect::<Vec<_>>(), shape);
        let mask = |shape: [usize; 2], f: &dyn Fn(usize, usize) -> bool| {
            let v: Vec<bool> = (0..shape[1]).flat_map(|j| (0..shape[0]).map(move |i| (i, j))).map(|(i, j)| f(i, j)).collect();
            Array::from_slice_on(ctx, &v, shape)
        };
        let dir_i = LDir {
            nx: face(&grid.iface, [ni + 1, nj], &|f| f.nx)?,
            nr: face(&grid.iface, [ni + 1, nj], &|f| f.nr)?,
            len: face(&grid.iface, [ni + 1, nj], &|f| f.len)?,
            w: face(&grid.iface, [ni + 1, nj], &|f| f.w())?,
            first: mask([ni, nj], &|i, _| i == 0)?,
            last: mask([ni, nj], &|i, _| i + 1 == ni)?,
            zero: up_lhs(ctx, &vec![0.0; (ni + 1) * nj], [ni + 1, nj])?,
            one: up_lhs(ctx, &vec![1.0; (ni + 1) * nj], [ni + 1, nj])?,
        };
        let dir_j = LDir {
            nx: face(&grid.jface, [ni, nj + 1], &|f| f.nx)?,
            nr: face(&grid.jface, [ni, nj + 1], &|f| f.nr)?,
            len: face(&grid.jface, [ni, nj + 1], &|f| f.len)?,
            w: face(&grid.jface, [ni, nj + 1], &|f| f.w())?,
            first: mask([ni, nj], &|_, j| j == 0)?,
            last: mask([ni, nj], &|_, j| j + 1 == nj)?,
            zero: up_lhs(ctx, &vec![0.0; ni * (nj + 1)], [ni, nj + 1])?,
            one: up_lhs(ctx, &vec![1.0; ni * (nj + 1)], [ni, nj + 1])?,
        };
        let edge = |side: usize| -> Result<EdgeGeo> {
            let (faces, shape, outward): (Vec<crate::solver::axisymmetric::grid::Face>, [usize; 2], f64) = match side {
                0 => ((0..nj).map(|j| grid.iface[j * (ni + 1)]).collect(), [1, nj], -1.0),
                1 => ((0..nj).map(|j| grid.iface[j * (ni + 1) + ni]).collect(), [1, nj], 1.0),
                2 => ((0..ni).map(|i| grid.jface[i]).collect(), [ni, 1], -1.0),
                _ => ((0..ni).map(|i| grid.jface[nj * ni + i]).collect(), [ni, 1], 1.0),
            };
            let get = |g: &dyn Fn(&crate::solver::axisymmetric::grid::Face) -> f64| up_lhs(ctx, &faces.iter().map(g).collect::<Vec<_>>(), shape);
            Ok(EdgeGeo { nx: get(&|f| f.nx)?, nr: get(&|f| f.nr)?, onx: get(&|f| outward * f.nx)?, onr: get(&|f| outward * f.nr)? })
        };
        Ok(LGeo {
            dir: [dir_i, dir_j],
            vol: up_lhs(ctx, &grid.vol, [ni, nj])?,
            area: up_lhs(ctx, &grid.area, [ni, nj])?,
            src: up_lhs(ctx, &grid.area.iter().zip(&grid.vol).map(|(a, v)| a / v).collect::<Vec<_>>(), [ni, nj])?,
            zero: up_lhs(ctx, &vec![0.0; ni * nj], [ni, nj])?,
            one: up_lhs(ctx, &vec![1.0; ni * nj], [ni, nj])?,
            edge: [edge(0)?, edge(1)?, edge(2)?, edge(3)?],
        })
    }
}

/// `w` reflected about a wall of unit normal `(n_x, n_r)`: `v - 2 (v.n) n` (f32).
fn reflect_f(w: &V4, nx: &F, nr: &F) -> V4 {
    let un = &w[1] * nx + &w[2] * nr;
    [w[0].clone(), &w[1] - 2.0f32 * &un * nx, &w[2] - 2.0f32 * &un * nr, w[3].clone()]
}

/// The solid block seen by the implicit left-hand side (`set_block`): masks (`u32`, 1 = true) and the start of every line.
struct LBlockGeo {
    /// Solid cells `[ni, nj]`.
    solid: Array<bool>,
    /// Fluid cells (`!solid`).
    fluid: Array<bool>,
    /// First fluid cell of every i line (`row_start(j)`, `ni` for a solid row; `nj` elements) and j line (`col_start(i)`; `ni` elements).
    start: [Array<u32>; 2],
    /// First fluid cell of a line, at the domain boundary (`k0 = 0`: ghost-state Jacobian), behind the solid (`k0 > 0`: wall, reflection),
    /// and either.
    first_bc: [Array<bool>; 2],
    first_refl: [Array<bool>; 2],
    first: [Array<bool>; 2],
    /// Base-wall faces `[ni + 1, nj]`: `i = i_end`, rows `j_sting..j_end`.
    base: Array<bool>,
    /// Nozzle exit faces `[ni + 1, nj]` (`i = i_end`, rows `j < nozzle.j_end`); `None` without a nozzle.
    jet: Option<Array<bool>>,
    /// The jet rows of the base-face flux stencils: `[2, j_end - j_sting]` (faces `i_end`, `i_end + 1`) and `[1, j_end - j_sting]` (face `i_end`).
    jet_rows: Option<[Array<bool>; 2]>,
}

impl LBlockGeo {
    fn new(ctx: &Context, ni: usize, nj: usize, b: crate::solver::axisymmetric::grid::Block, nozzle: Option<crate::solver::axisymmetric::solver::Nozzle>) -> Result<LBlockGeo> {
        let mask = |shape: [usize; 2], f: &dyn Fn(usize, usize) -> bool| {
            let v: Vec<bool> = (0..shape[1]).flat_map(|j| (0..shape[0]).map(move |i| (i, j))).map(|(i, j)| f(i, j)).collect();
            Array::from_slice_on(ctx, &v, shape)
        };
        // first fluid cell of the line through (i, j) of direction `dir`, if the line has one
        let k0 = |dir: usize, i: usize, j: usize| if dir == 0 { b.row_start(j) } else { Some(b.col_start(i)) };
        let at = |dir: usize, i: usize, j: usize| k0(dir, i, j) == Some(if dir == 0 { i } else { j });
        let first_k0 = |dir: usize, i: usize, j: usize| k0(dir, i, j).filter(|_| at(dir, i, j));
        let start = |dir: usize| {
            let v: Vec<u32> = if dir == 0 { (0..nj).map(|j| b.row_start(j).unwrap_or(ni) as u32).collect() } else { (0..ni).map(|i| b.col_start(i) as u32).collect() };
            Array::from_slice_on(ctx, &v, v.len())
        };
        Ok(LBlockGeo {
            solid: mask([ni, nj], &|i, j| b.solid(i, j))?,
            fluid: mask([ni, nj], &|i, j| !b.solid(i, j))?,
            start: [start(0)?, start(1)?],
            first_bc: [mask([ni, nj], &|i, j| first_k0(0, i, j) == Some(0))?, mask([ni, nj], &|i, j| first_k0(1, i, j) == Some(0))?],
            first_refl: [
                mask([ni, nj], &|i, j| first_k0(0, i, j).is_some_and(|k| k > 0) && !nozzle.is_some_and(|n| i == b.i_end && j < n.j_end))?,
                mask([ni, nj], &|i, j| first_k0(1, i, j).is_some_and(|k| k > 0))?,
            ],
            first: [mask([ni, nj], &|i, j| at(0, i, j))?, mask([ni, nj], &|i, j| at(1, i, j))?],
            base: mask([ni + 1, nj], &|f, j| f == b.i_end && j >= b.j_sting && j < b.j_end)?,
            jet: nozzle.map(|n| mask([ni + 1, nj], &|f, j| f == b.i_end && j < n.j_end)).transpose()?,
            jet_rows: nozzle
                .map(|n| -> Result<[Array<bool>; 2]> { Ok([mask([2, b.j_end - b.j_sting], &|_, j| j < n.j_end)?, mask([1, b.j_end - b.j_sting], &|_, j| j < n.j_end)?]) })
                .transpose()?,
        })
    }
}

/// The blocks `lo`, `d`, `up` of `I - dt J_dir` of every cell (`[ni, nj]` arrays, evaluated).
struct Factor {
    lo: [F; 16],
    d: [F; 16],
    up: [F; 16],
}
