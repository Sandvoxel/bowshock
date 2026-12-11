/// Face geometry of one direction: unit normal, area and the `[sin, cos]` of the azimuth of the centroid (`face_rot`), in the face layout of
/// `Grid3::{iface, jface, kface}`.
struct FaceGeo3 {
    n: Vec3,
    area: A,
    rot: [A; 2],
}

/// The faces of direction `dir` that see a solid cell in their stencil, as the box `lo..hi` of face indices containing them and the case masks over it (the rules of `Family::fluxes`:
/// `z` flux zero, `ma`/`mb` solid cell before/after the face, `mc`/`md`/`m2s`/`m1s` the outer-solid variants; stencil cells reflected by `R(w, n)` about the wall normal).
struct SolidFaces3 {
    lo: [usize; 3],
    hi: [usize; 3],
    z: Array<bool>,
    ma: Array<bool>,
    mb: Array<bool>,
    mc: Array<bool>,
    md: Array<bool>,
    m2s: Array<bool>,
    m1s: Array<bool>,
    /// The cell before / after the face is a jet cell: its state is both stencil cells on that side (`m1 = m2 = jet`, `p0 = p1 = jet`).
    ja: Array<bool>,
    jb: Array<bool>,
}

/// The motor jet of a run (`Solver3::set_jet`): the jet state `[rho, u, v, w, p]` and `[k, omega]`, the flat indices of the `Part::Jet` cells, their mask over the grid, and the
/// mask of the jet cells that have a fluid cell behind them (`+i`; those take its velocity / temperature gradient as the ghost of the exit face).
struct JetGpu {
    state: crate::solver::three_d::solver::JetState3,
    cells: Vec<usize>,
    mask: Array<bool>,
    behind: Array<bool>,
}

/// Geometry and cell metrics, uploaded once from the grid.
struct Geo3 {
    /// `[i, j, k]` faces: `[ni + 1, nj, nk]`, `[ni, nj + 1, nk]`, `[ni, nj, nk + 1]`.
    f: [FaceGeo3; 3],
    /// `1 / V` (zero in solid cells) and `V` (one in solid cells) per cell.
    inv_v: A,
    vol: A,
    /// Fluid cells (`None` without solid boxes).
    fluid: Option<Array<bool>>,
    /// Outward unit normals of the two ghost layers of the far-field boundaries: `i = 0` (`[2, nj, nk]`), `i = ni` (`[2, nj, nk]`), `j = nj` (`[ni, 2, nk]`).
    imin: Vec3,
    imax: Vec3,
    jmax: Vec3,
    /// Unit normals of the slip-wall faces of `j = 0` (the columns outside the axis runs at `j = 0`), one entry per run of columns `(i0, i1, normals)`
    /// (`[i1 - i0, 2, nk]`, same face in both layers).
    slip: Vec<(usize, usize, Vec3)>,
    /// The axis runs: the ghost rows below the row of a run are the weighted state across the axis (`AxisMap`).
    axis: Vec<AxisGeo3>,
    /// Unit normals of the symmetry planes `k = 0` and `k = nk`: `[ni, nj, 2]`.
    ksym: [Vec3; 2],
    solid_faces: [Option<SolidFaces3>; 3],
}

/// The ghosts of one axis run (the CPU `AxisMapRun`), `[i1 - i0, 2, nk]` arrays, layers outermost first: flat cell indices of the two sources, their weights and the 2x2 matrices
/// acting on `(v, w)`. A one-source ghost has weights 1 and 0 and a harmless second index.
struct AxisGeo3 {
    j: usize,
    i0: usize,
    i1: usize,
    idx: [Array<u32>; 2],
    w: [A; 2],
    m: [[A; 4]; 2],
}

impl AxisGeo3 {
    fn new(ctx: &Context, grid: &Grid3, map: &crate::solver::three_d::axis::AxisMapRun) -> Result<AxisGeo3> {
        let (ni, nj, nk) = (grid.ni, grid.nj, grid.nk);
        let n = map.i1 - map.i0;
        let shape = [n, 2, nk];
        let len = n * 2 * nk;
        let mut idx = [Vec::with_capacity(len), Vec::with_capacity(len)];
        let mut w = [Vec::with_capacity(len), Vec::with_capacity(len)];
        let mut m: [[Vec<f64>; 4]; 2] = std::array::from_fn(|_| std::array::from_fn(|_| Vec::with_capacity(len)));
        for k in 0..nk {
            for layer in 0..2 {
                for i in map.i0..map.i1 {
                    let ghost = &map.ghost[(i - map.i0) * nk + k];
                    let row = map.j + 1 - layer;
                    for s in 0..2 {
                        let src = &ghost.src[s];
                        idx[s].push(((src.k * nj + row) * ni + i) as u32);
                        w[s].push(if ghost.n == 1 && s == 1 { 0.0 } else { src.w });
                        for q in 0..4 {
                            m[s][q].push(src.m[q]);
                        }
                    }
                }
            }
        }
        let arr = |v: &Vec<f64>| up(ctx, v, shape);
        Ok(AxisGeo3 {
            j: map.j,
            i0: map.i0,
            i1: map.i1,
            idx: [Array::from_slice_on(ctx, &idx[0], shape)?, Array::from_slice_on(ctx, &idx[1], shape)?],
            w: [arr(&w[0])?, arr(&w[1])?],
            m: [[arr(&m[0][0])?, arr(&m[0][1])?, arr(&m[0][2])?, arr(&m[0][3])?], [arr(&m[1][0])?, arr(&m[1][1])?, arr(&m[1][2])?, arr(&m[1][3])?]],
        })
    }
}

/// The solid-face case masks of direction `dir` (see [`SolidFaces3`]); `None` if no face sees a solid cell. `solid`: cells never updated (the CPU `Solver3::solid`); `wall`: those that reflect
/// for the outer stencil of a fluid face (`Solver3::wall`: walls only, a dead cell leaves the padded state, which holds the axis ghost).
fn solid_faces3(ctx: &Context, solid: &[bool], wall: &[bool], jet: &[bool], dims: [usize; 3], dir: usize) -> Result<Option<SolidFaces3>> {
    const Z: u16 = 1;
    const MA: u16 = 2;
    const MB: u16 = 4;
    const MC: u16 = 8;
    const MD: u16 = 16;
    const M2S: u16 = 32;
    const M1S: u16 = 64;
    // the exit of a motor jet: the cell before (`JA`) / after (`JB`) the face is a `Part::Jet` cell, whose state replaces both stencil cells on its side (the CPU `jet_at`)
    const JA: u16 = 128;
    const JB: u16 = 256;
    let [ni, nj, nk] = dims;
    let at = |flags: &[bool], c: [isize; 3]| {
        c[0] >= 0
            && c[1] >= 0
            && c[2] >= 0
            && (c[0] as usize) < ni
            && (c[1] as usize) < nj
            && (c[2] as usize) < nk
            && flags[(c[2] as usize * nj + c[1] as usize) * ni + c[0] as usize]
    };
    let nf = [ni + (dir == 0) as usize, nj + (dir == 1) as usize, nk + (dir == 2) as usize];
    let mut e = [0isize; 3];
    e[dir] = 1;
    let mut class = vec![0u16; nf[0] * nf[1] * nf[2]];
    let (mut lo, mut hi) = ([usize::MAX; 3], [0usize; 3]);
    for k in 0..nf[2] {
        for j in 0..nf[1] {
            for i in 0..nf[0] {
                let p0 = [i as isize, j as isize, k as isize];
                let off = |s: isize| [p0[0] + s * e[0], p0[1] + s * e[1], p0[2] + s * e[2]];
                // `solid` decides the wall faces and the stencil next to them (`Family::fluxes`: `is_solid`), `wall` the outer stencil cell of a fluid face
                let (s_m2, s_m1, s_p0, s_p1) = (at(solid, off(-2)), at(solid, off(-1)), at(solid, p0), at(solid, off(1)));
                let (w_m2, w_p1) = (at(wall, off(-2)), at(wall, off(1)));
                if !(s_m1 || s_p0 || w_m2 || w_p1) {
                    continue;
                }
                let mut bits: u16 = 0;
                if s_m1 && s_p0 {
                    bits |= Z;
                } else if s_m1 {
                    bits |= MA | if s_p1 { MC } else { 0 } | if at(jet, off(-1)) { JA } else { 0 };
                } else if s_p0 {
                    bits |= MB | if s_m2 { MD } else { 0 } | if at(jet, p0) { JB } else { 0 };
                } else {
                    bits |= if w_m2 { M2S } else { 0 } | if w_p1 { M1S } else { 0 };
                }
                class[(k * nf[1] + j) * nf[0] + i] = bits;
                for (a, x) in [i, j, k].into_iter().enumerate() {
                    lo[a] = lo[a].min(x);
                    hi[a] = hi[a].max(x + 1);
                }
            }
        }
    }
    if hi[0] == 0 {
        return Ok(None);
    }
    let shape = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    let mask = |bit: u16| {
        let mut v = Vec::with_capacity(shape[0] * shape[1] * shape[2]);
        for k in lo[2]..hi[2] {
            for j in lo[1]..hi[1] {
                for i in lo[0]..hi[0] {
                    v.push(class[(k * nf[1] + j) * nf[0] + i] & bit != 0);
                }
            }
        }
        Array::from_slice_on(ctx, &v, shape)
    };
    Ok(Some(SolidFaces3 {
        lo,
        hi,
        z: mask(Z)?,
        ma: mask(MA)?,
        mb: mask(MB)?,
        mc: mask(MC)?,
        md: mask(MD)?,
        m2s: mask(M2S)?,
        m1s: mask(M1S)?,
        ja: mask(JA)?,
        jb: mask(JB)?,
    }))
}

/// Device arrays of the force integration, one entry per wall face (`[faces]`): the cells `a`, `b` of the wall-pressure extrapolation, its coefficient,
/// the weights of `Fx`, `Fz`, `Mz` and the class masks (all faces, and the faces of the monitor's cut).
struct ForceGeo3 {
    ia: Array<u32>,
    ib: Array<u32>,
    k: A,
    cx: A,
    cz: A,
    cm: A,
    class: Vec<Array<bool>>,
    cut_class: Vec<Array<bool>>,
}

/// The force monitor's faces: the pressure faces with the weights of `Fx`, `Fz`, `Mz` of the monitored classes (zero elsewhere) and the no-slip faces of the monitored
/// classes per family (`-sigma area` and `-sigma area x_c`).
struct MonitorGeo3 {
    ia: Array<u32>,
    ib: Array<u32>,
    k: A,
    wx: A,
    wz: A,
    wm: A,
    fam: [Option<MonitorFam3>; 3],
}

struct MonitorFam3 {
    idx: Array<u32>,
    w: A,
    wm: A,
}
