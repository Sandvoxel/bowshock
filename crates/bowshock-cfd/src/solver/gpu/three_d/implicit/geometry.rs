/// The geometry of one line end (the boundary faces of one side of direction `dir`) on its edge cells (f32): the raw unit normal of the boundary face (for wall reflections)
/// and arrays of the edge slice (`[1, nj, nk]` for the i ends, `[ni, 1, nk]`, `[ni, nj, 1]`).
struct EdgeGeo3 {
    raw: N3,
}

/// Uploaded f32 geometry of one direction: unit normal and area of its faces, zeros and ones of the face shape, and the masks of the cells
/// `[ni, nj, nk]` that decide how the line ends and the solid cells fold into the blocks.
struct LDir3 {
    n: N3,
    area: F,
    zero: F,
    one: F,
    /// First / last cell of its line (`m = 0`, `m = n - 1`): the ghost Jacobian folds in.
    first: Array<bool>,
    last: Array<bool>,
    /// The lower / upper neighbour along the line is solid: the wall reflection folds in (`None` without solid boxes).
    lower_solid: Option<Array<bool>>,
    upper_solid: Option<Array<bool>>,
    /// The `lo` (`up`) block is dropped: the first (last) cell of the line, or the lower (upper) neighbour is solid.
    cut_lo: Array<bool>,
    cut_up: Array<bool>,
    /// Faces with a solid cell on one side only: the state of the solid side is the reflection of the fluid side. `wall_l`: the lower cell is solid,
    /// `wall_r`: the upper one (`None` without solid boxes).
    wall_l: Option<Array<bool>>,
    wall_r: Option<Array<bool>>,
}

/// The f32 geometry of the left-hand side, uploaded once from the grid (the arrays of `Geo3` are of the precision `S`).
struct LGeo3 {
    dir: [LDir3; 3],
    /// Cell volume `V`.
    vol: F,
    /// Zeros and ones `[ni, nj, nk]`.
    zero: F,
    one: F,
    /// Solid cells (`None` without solid boxes).
    solid: Option<Array<bool>>,
    /// `A1 n1 - A0 n0` of the two k faces of every cell (the wedge's pressure source), `None` except for a wedge.
    ksrc: Option<[F; 3]>,
    /// `edge[dir][side]`, side 0 = lower end (`m = 0`), 1 = upper end.
    edge: [[EdgeGeo3; 2]; 3],
}

impl LGeo3 {
    fn new(ctx: &Context, grid: &Grid3, solid: &[bool], jet: &[bool]) -> Result<LGeo3> {
        let (ni, nj, nk) = (grid.ni, grid.nj, grid.nk);
        let dims = [ni, nj, nk];
        let has_solid = solid.iter().any(|s| *s);
        let is_solid = |c: [isize; 3]| {
            c[0] >= 0
                && c[1] >= 0
                && c[2] >= 0
                && (c[0] as usize) < ni
                && (c[1] as usize) < nj
                && (c[2] as usize) < nk
                && solid[(c[2] as usize * nj + c[1] as usize) * ni + c[0] as usize]
        };
        let is_wall = |c: [isize; 3]| is_solid(c) && !jet[(c[2] as usize * nj + c[1] as usize) * ni + c[0] as usize];
        let mask = |shape: [usize; 3], f: &dyn Fn(usize, usize, usize) -> bool| -> Result<Array<bool>> {
            let mut v = Vec::with_capacity(shape[0] * shape[1] * shape[2]);
            for k in 0..shape[2] {
                for j in 0..shape[1] {
                    for i in 0..shape[0] {
                        v.push(f(i, j, k));
                    }
                }
            }
            Array::from_slice_on(ctx, &v, shape)
        };
        let ones = |shape: [usize; 3], x: f64| up_lhs(ctx, &vec![x; shape[0] * shape[1] * shape[2]], shape);
        let direction = |dir: usize, faces: &[Face3]| -> Result<LDir3> {
            let nf = [ni + (dir == 0) as usize, nj + (dir == 1) as usize, nk + (dir == 2) as usize];
            let get = |g: &dyn Fn(&Face3) -> f64| up_lhs(ctx, &faces.iter().map(g).collect::<Vec<_>>(), nf);
            let mut e = [0isize; 3];
            e[dir] = 1;
            let at = |i: usize, j: usize, k: usize| [i, j, k][dir];
            let nl = dims[dir];
            let cell = |i: usize, j: usize, k: usize, s: isize| [i as isize + s * e[0], j as isize + s * e[1], k as isize + s * e[2]];
            let lower = |i, j, k| is_solid(cell(i, j, k, -1));
            let upper = |i, j, k| is_solid(cell(i, j, k, 1));
            // a motor-jet cell is solid (no line passes through it) but no wall: no wall ghost, no wall Jacobian (the fixed jet state of the padded array stands there)
            let lower_wall = |i, j, k| is_wall(cell(i, j, k, -1));
            let upper_wall = |i, j, k| is_wall(cell(i, j, k, 1));
            // a neighbour that does not exist is not solid (the ghost state stands there): `is_solid` is false out of range
            Ok(LDir3 {
                n: [get(&|f| f.n[0])?, get(&|f| f.n[1])?, get(&|f| f.n[2])?],
                area: get(&|f| f.area)?,
                zero: ones(nf, 0.0)?,
                one: ones(nf, 1.0)?,
                first: mask(dims, &|i, j, k| at(i, j, k) == 0)?,
                last: mask(dims, &|i, j, k| at(i, j, k) + 1 == nl)?,
                lower_solid: if has_solid { Some(mask(dims, &|i, j, k| lower_wall(i, j, k))?) } else { None },
                upper_solid: if has_solid { Some(mask(dims, &|i, j, k| upper_wall(i, j, k))?) } else { None },
                cut_lo: mask(dims, &|i, j, k| at(i, j, k) == 0 || lower(i, j, k))?,
                cut_up: mask(dims, &|i, j, k| at(i, j, k) + 1 == nl || upper(i, j, k))?,
                wall_l: if has_solid { Some(mask(nf, &|i, j, k| lower_wall(i, j, k) && !is_solid(cell(i, j, k, 0)))?) } else { None },
                wall_r: if has_solid { Some(mask(nf, &|i, j, k| is_wall(cell(i, j, k, 0)) && !lower(i, j, k))?) } else { None },
            })
        };
        let edge = |faces: Vec<&Face3>, shape: [usize; 3]| -> Result<EdgeGeo3> {
            let get = |q: usize, s: f64| up_lhs(ctx, &faces.iter().map(|f| s * f.n[q]).collect::<Vec<_>>(), shape);
            Ok(EdgeGeo3 { raw: [get(0, 1.0)?, get(1, 1.0)?, get(2, 1.0)?] })
        };
        // i ends `[1, nj, nk]`, j ends `[ni, 1, nk]`, k ends `[ni, nj, 1]`
        let iend = |i: usize| -> Vec<&Face3> { (0..nk * nj).map(|q| &grid.iface[q * (ni + 1) + i]).collect() };
        let jend = |j: usize| -> Vec<&Face3> { (0..nk).flat_map(|k| (0..ni).map(move |i| (k * (nj + 1) + j) * ni + i)).map(|q| &grid.jface[q]).collect() };
        let kend = |k: usize| -> Vec<&Face3> { (0..nj * ni).map(|q| &grid.kface[k * nj * ni + q]).collect() };
        Ok(LGeo3 {
            dir: [direction(0, &grid.iface)?, direction(1, &grid.jface)?, direction(2, &grid.kface)?],
            vol: up_lhs(ctx, &grid.vol, dims)?,
            zero: ones(dims, 0.0)?,
            one: ones(dims, 1.0)?,
            solid: if has_solid { Some(Array::from_slice_on(ctx, solid, dims)?) } else { None },
            ksrc: if grid.sym == crate::solver::three_d::grid::Symmetry::Wedge {
                let plane = ni * nj;
                let comp = |r: usize| {
                    let v: Vec<f64> = (0..ni * nj * nk)
                        .map(|c| {
                            let (a0, a1) = (&grid.kface[c], &grid.kface[c + plane]);
                            a1.area * a1.n[r] - a0.area * a0.n[r]
                        })
                        .collect();
                    up_lhs(ctx, &v, dims)
                };
                Some([comp(0)?, comp(1)?, comp(2)?])
            } else {
                None
            },
            edge: [
                [edge(iend(0), [1, nj, nk])?, edge(iend(ni), [1, nj, nk])?],
                [edge(jend(0), [ni, 1, nk])?, edge(jend(nj), [ni, 1, nk])?],
                [edge(kend(0), [ni, nj, 1])?, edge(kend(nk), [ni, nj, 1])?],
            ],
        })
    }
}
