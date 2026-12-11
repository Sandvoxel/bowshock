/// The loop state at one iteration, in host memory: see [`LazySolver3::snapshot`]. The raw elements of every array of the state (`S`, bit for bit) and its shape.
#[derive(Clone)]
pub struct Snapshot3 {
    state: Vec<(Vec<S>, luma::Shape)>,
    iter: usize,
}

/// The time-step cap of a wedge's axis cells (`WEDGE_AXIS_DT r_c`, in the solver's precision and in f32 for the implicit left-hand side).
struct AxisDt3 {
    mask: Array<bool>,
    cap: A,
    cap_f: Array<f32>,
}

/// A loop traced by `luma::compile_until_all` and the setting it was traced for.
struct CompiledLoop3 {
    key: (Limiter, Staging, [bool; 5], usize),
    /// The steps it was compiled for (shorter runs use `run_steps`).
    max: usize,
    run: luma::CompiledUntil<State3>,
}

/// The solver: state, geometry and the loops that advance it. Mirrors `bowshock_cfd::solver::three_d::solver::Solver3` with `Scheme3::Explicit` (`eval_residual` and
/// `rk3_step`) or `Scheme3::Implicit` (`implicit.rs`).
pub struct LazySolver3 {
    ctx: Context,
    pub ni: usize,
    pub nj: usize,
    pub nk: usize,
    cfg: Config3,
    /// How the evaluation is ordered (see [`Staging`]).
    pub staging: Staging,
    geo: Geo3,
    state: Option<State3>,
    pub iter: usize,
    /// Wedge-mode switches of the implicit scheme (on for a [`bowshock_cfd::solver::three_d::grid::Symmetry::Wedge`] grid, as `Solver3::is_wedge`; `GpuSolver3::set_wedge_parts` changes them). `skip_k`: no k factor;
    /// `no_dt_k`: no `L_k` in dt; `k_wall_flux`: the flux through the k planes is the cell pressure `[0, p n, 0]`; `k_src`: its point-implicit Jacobian joins the j-factor diagonal.
    pub skip_k: bool,
    pub no_dt_k: bool,
    pub k_wall_flux: bool,
    pub k_src: bool,
    /// The f32 geometry of the implicit left-hand side.
    lg: LGeo3,
    /// The wall faces of the on-device force integration (`set_wall_faces`).
    forces: Option<ForceGeo3>,
    /// The viscous terms (`viscous.rs`): the host-built face data; `None` for the Euler equations.
    visc: Option<VGeo3>,
    /// The no-slip faces of the viscous force reduction.
    traction: Option<TractionGeo3>,
    /// The SST model of a viscous run (`rans.rs`); `None`: laminar or Euler.
    turb: Option<TurbRun3>,
    /// The per-cell update mask on the host (set-up of the turbulence state).
    solid_host: Vec<bool>,
    /// Back pressure of the `i = ni` static-pressure outflow of a viscous run (`RansOpts3::pressure_outflow`); `None`: the characteristic ghost.
    p_out: Option<f64>,
    /// The runs of columns `i` of `j = 0` that are the no-slip body surface of a viscous run (`Grid3::wall_j0`; the axis columns excluded): the ghost layers there are the
    /// no-slip ghost, not the mirror image (`Solver3::fill_ghosts`).
    wall_j0: Vec<std::ops::Range<usize>>,
    /// The same columns as a mask `[ni, 1, nk]` for the ghost Jacobian of the left-hand side (`None` without any).
    wall_j0_cols: Option<Array<bool>>,
    /// `(sin, cos)` of half the wedge angle in a viscous wedge run: the azimuthal momentum of the residual is projected out (`Solver3::add_viscous_residual`).
    swirl: Option<(f64, f64)>,
    /// The motor jet: its state and the jet cells (`None`: no jet).
    jet: Option<JetGpu>,
    /// The force monitor of the loop (`set_force_monitor`).
    monitor: Option<MonitorGeo3>,
    /// The loop of [`LazySolver3::run_monitored`] traced once for its key (limiter, staging, wedge switches, sync interval).
    compiled: Option<CompiledLoop3>,
    /// The mask of the density residual's cells (fluid cells off the axis runs; `None` when the solid cells, whose residual is zero, are the only ones left out) and their count.
    norm: Option<Array<bool>>,
    n_norm: usize,
    /// The axis cells of a wedge and `WEDGE_AXIS_DT r_c` of every cell: the time step there is at most `cap / c`.
    axis_dt: Option<AxisDt3>,
}

impl LazySolver3 {
    /// Uploads the geometry (rounded from the grid's f64 metrics to `S`) and starts from the free stream.
    pub fn new(ctx: &Context, grid: &Grid3, cfg: &Config3) -> Result<LazySolver3> {
        Self::new_with_jet(ctx, grid, cfg, None)
    }

    /// [`LazySolver3::new`] for a grid whose `Part::Jet` cells hold the jet state `jet` (`Solver3::set_jet`): they are solid but no wall.
    pub fn new_with_jet(ctx: &Context, grid: &Grid3, cfg: &Config3, jet: Option<&crate::solver::three_d::solver::JetState3>) -> Result<LazySolver3> {
        let (ni, nj, nk) = (grid.ni, grid.nj, grid.nk);
        let nc = ni * nj * nk;
        // never updated: walls and dead cells (`Grid3::part != PART_FLUID`, the CPU `Solver3::solid`); `wall`: the ones that reflect (`Solver3::wall`); a jet cell is none
        let solid: Vec<bool> = grid.part.iter().map(|&p| p != crate::solver::three_d::grid::PART_FLUID).collect();
        let jet_mask: Vec<bool> = (0..nc).map(|c| jet.is_some() && crate::solver::three_d::viscous::is_jet_cell(grid, c)).collect();
        let wall: Vec<bool> = (0..nc).map(|c| grid.part[c] != crate::solver::three_d::grid::PART_FLUID && grid.part[c] != crate::solver::three_d::grid::PART_DEAD && !jet_mask[c]).collect();
        let wedge = grid.sym == crate::solver::three_d::grid::Symmetry::Wedge;
        let n_active = solid.iter().filter(|s| !**s).count();
        let has_solid = n_active < nc;
        // the residual norm leaves the cells of the axis runs out; a wedge limits the time step of its axis cells (`Solver3::in_norm`, `WEDGE_AXIS_DT`)
        let axis: Vec<bool> = (0..nc).map(|c| grid.is_axis(c % ni, (c / ni) % nj)).collect();
        let any_axis = axis.iter().any(|a| *a);
        let n_norm = (0..nc).filter(|&c| !solid[c] && !axis[c]).count();
        let norm = if any_axis { Some(Array::from_slice_on(ctx, &(0..nc).map(|c| !solid[c] && !axis[c]).collect::<Vec<_>>(), [ni, nj, nk])?) } else { None };
        let axis_dt = if wedge && any_axis {
            let cap: Vec<f64> = (0..nc).map(|c| crate::solver::three_d::solver::WEDGE_AXIS_DT * grid.xc[c][1].hypot(grid.xc[c][2])).collect();
            Some(AxisDt3 {
                mask: Array::from_slice_on(ctx, &axis, [ni, nj, nk])?,
                cap: up(ctx, &cap, [ni, nj, nk])?,
                cap_f: Array::from_slice_on(ctx, &cap.iter().map(|&x| x as f32).collect::<Vec<_>>(), [ni, nj, nk])?,
            })
        } else {
            None
        };

        let face_geo = |faces: &[Face3], shape: [usize; 3]| -> Result<FaceGeo3> {
            let get = |g: &dyn Fn(&Face3) -> f64| up(ctx, &faces.iter().map(g).collect::<Vec<_>>(), shape);
            let rots: Vec<[f64; 2]> = faces.iter().map(|f| face_rot(f.c)).collect();
            let rot = |q: usize| up(ctx, &rots.iter().map(|r| r[q]).collect::<Vec<_>>(), shape);
            Ok(FaceGeo3 { n: [get(&|f| f.n[0])?, get(&|f| f.n[1])?, get(&|f| f.n[2])?], area: get(&|f| f.area)?, rot: [rot(0)?, rot(1)?] })
        };
        // normals of a list of faces (in the order of the array to build), each multiplied by `sign`
        let normals = |faces: Vec<&Face3>, sign: f64, shape: [usize; 3]| -> Result<Vec3> {
            let get = |q: usize| up(ctx, &faces.iter().map(|f| sign * f.n[q]).collect::<Vec<_>>(), shape);
            Ok([get(0)?, get(1)?, get(2)?])
        };
        // i boundaries `[layer, j, k]`
        let iface_at =
            |i: usize| -> Vec<&Face3> { (0..nk).flat_map(|k| (0..nj).flat_map(move |j| [(k * nj + j) * (ni + 1) + i; 2])).map(|q| &grid.iface[q]).collect() };
        let t_bc = std::time::Instant::now();
        let imin = normals(iface_at(0), -1.0, [2, nj, nk])?;
        let imax = normals(iface_at(ni), 1.0, [2, nj, nk])?;
        // j boundaries `[i, layer, k]`
        let jface_row = |j: usize, i0: usize, i1: usize| -> Vec<&Face3> {
            (0..nk).flat_map(|k| (0..2).flat_map(move |_| (i0..i1).map(move |i| (k * (nj + 1) + j) * ni + i))).map(|q| &grid.jface[q]).collect()
        };
        let jmax = normals(jface_row(nj, 0, ni), 1.0, [ni, 2, nk])?;
        // the columns of `j = 0` outside the axis runs at `j = 0` are the slip wall: one entry per run of such columns
        let mut slip = Vec::new();
        let mut i0 = 0;
        while i0 < ni {
            if grid.is_axis(i0, 0) {
                i0 += 1;
                continue;
            }
            let mut i1 = i0;
            while i1 < ni && !grid.is_axis(i1, 0) {
                i1 += 1;
            }
            slip.push((i0, i1, normals(jface_row(0, i0, i1), 1.0, [i1 - i0, 2, nk])?));
            i0 = i1;
        }
        // symmetry planes `[i, j, layer]`
        let kplane = |k: usize| -> Vec<&Face3> {
            (0..2).flat_map(|_| (0..nj).flat_map(move |j| (0..ni).map(move |i| (k * nj + j) * ni + i))).map(|q| &grid.kface[q]).collect()
        };
        let ksym = [normals(kplane(0), 1.0, [ni, nj, 2])?, normals(kplane(nk), 1.0, [ni, nj, 2])?];
        crate::solver::timing::note("g_boundaries", t_bc.elapsed().as_secs_f64());
        // the axis runs: the ghost rows below the row of a run are the weighted state across the axis
        let t_ax = std::time::Instant::now();
        let axis = crate::solver::three_d::axis::AxisMap::new(grid).runs.iter().map(|run| AxisGeo3::new(ctx, grid, run)).collect::<Result<Vec<_>>>()?;
        crate::solver::timing::note("g_axis", t_ax.elapsed().as_secs_f64());
        let t_geo = std::time::Instant::now();
        let geo = Geo3 {
            f: [face_geo(&grid.iface, [ni + 1, nj, nk])?, face_geo(&grid.jface, [ni, nj + 1, nk])?, face_geo(&grid.kface, [ni, nj, nk + 1])?],
            inv_v: up(ctx, &grid.vol.iter().zip(&solid).map(|(v, s)| if *s { 0.0 } else { 1.0 / v }).collect::<Vec<_>>(), [ni, nj, nk])?,
            vol: up(ctx, &grid.vol.iter().zip(&solid).map(|(v, s)| if *s { 1.0 } else { *v }).collect::<Vec<_>>(), [ni, nj, nk])?,
            fluid: if has_solid { Some(Array::from_slice_on(ctx, &solid.iter().map(|s| !s).collect::<Vec<_>>(), [ni, nj, nk])?) } else { None },
            imin,
            imax,
            jmax,
            slip,
            axis,
            ksym,
            solid_faces: if has_solid {
                [
                    solid_faces3(ctx, &solid, &wall, &jet_mask, [ni, nj, nk], 0)?,
                    solid_faces3(ctx, &solid, &wall, &jet_mask, [ni, nj, nk], 1)?,
                    solid_faces3(ctx, &solid, &wall, &jet_mask, [ni, nj, nk], 2)?,
                ]
            } else {
                [None, None, None]
            },
        };
        crate::solver::timing::note("g_faces_cells_solid", t_geo.elapsed().as_secs_f64());
        let lg = crate::solver::timing::timed("g_lgeo", || LGeo3::new(ctx, grid, &solid, &jet_mask))?;
        let jet_gpu = match jet {
            Some(j) => {
                let cells: Vec<usize> = (0..nc).filter(|&c| jet_mask[c]).collect();
                let behind: Vec<bool> = (0..nc).map(|c| jet_mask[c] && c % ni + 1 < ni && !solid[c + 1]).collect();
                Some(JetGpu {
                    state: *j,
                    cells,
                    mask: Array::from_slice_on(ctx, &jet_mask, [ni, nj, nk])?,
                    behind: Array::from_slice_on(ctx, &behind, [ni, nj, nk])?,
                })
            }
            None => None,
        };
        let mut s = LazySolver3 {
            ctx: ctx.clone(),
            ni,
            nj,
            nk,
            cfg: cfg.clone(),
            staging: DEFAULT_STAGING,
            geo,
            state: None,
            iter: 0,
            skip_k: wedge,
            no_dt_k: wedge,
            k_wall_flux: wedge,
            k_src: wedge,
            lg,
            forces: None,
            visc: None,
            traction: None,
            turb: None,
            solid_host: solid,
            p_out: None,
            wall_j0: Vec::new(),
            wall_j0_cols: None,
            swirl: None,
            jet: jet_gpu,
            monitor: None,
            compiled: None,
            norm,
            n_norm,
            axis_dt,
        };
        let q = prim_to_cons3(&cfg.freestream);
        s.set_state(&vec![q; nc])?;
        Ok(s)
    }

    /// A lazy solver in the state of a host solver: grid, config, conserved state and iteration count.
    pub fn from_host(ctx: &Context, s: &Solver3) -> Result<LazySolver3> {
        let jet = s.jet();
        let mut l = crate::solver::timing::timed("up_geometry", || LazySolver3::new_with_jet(ctx, &s.grid, &s.cfg, jet.as_ref()))?;
        crate::solver::timing::timed("up_viscous", || l.set_viscous_from_host(s))?;
        if l.visc.is_some() && matches!(s.cfg.scheme, Scheme3::Implicit(p) if p.line_solve == crate::solver::implicit_params::LineSolve3::DiagonalCorrected) {
            return Err(luma::LumaError::Unsupported("the diagonal line solve of a viscous run is not ported (use LineSolve3::Block)".into()));
        }
        if matches!(s.cfg.scheme, Scheme3::Implicit(p) if p.low_mach_precond && p.line_solve == crate::solver::implicit_params::LineSolve3::DiagonalCorrected) {
            return Err(luma::LumaError::Unsupported("the diagonal line solve with the low-Mach preconditioning is not ported (it stalls on the CPU too: use LineSolve3::Block)".into()));
        }
        crate::solver::timing::timed("up_state", || l.set_state(&s.u))?;
        l.iter = s.iter;
        Ok(l)
    }
}
