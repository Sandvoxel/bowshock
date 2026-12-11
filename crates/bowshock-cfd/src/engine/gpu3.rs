//! GPU runner of a [`Case3`]: the procedure and stop rule of [`bowshock_cfd::engine::run3::run3_on`] with the iterations executed by
//! `bowshock_cfd::solver::gpu::GpuSolver3` (the facade runs `Precision::F32`; the runner takes any precision).
//!
//! The GPU records [`SYNC`] iterations back to back and reads their residuals. CN is sampled once per full chunk from the downloaded
//! state, so the stop rule sees the same samples as the CPU loop; the reported stop iteration is the CPU-equivalent one, the GPU may
//! execute up to `SYNC - 1` further iterations and the final forces are those of the state after them.

use crate::engine::case3::Case3;
use crate::engine::result::StopReason;
use crate::engine::run3::{
    breakdown_from, coefficients, collapsed, drag_parts_from, forces_from, wall_class, wall_faces, zero_incidence, CflControl, CflEvent, DragParts,
    LiftBreakdown, LiftForces, PointResult3, StopRule3, Wall, WallForces, MEAN_EVERY, ROLLBACK_RESIDUAL, SAMPLE_EVERY,
};
use crate::engine::timing::{no_fixedcost, record_timing, PointTiming};
use crate::error::Error;
use crate::solver::gpu::{GpuSolver3, Precision, TractionFace3, WallFace3};
use crate::solver::grid3::Face3;
use crate::solver::solver3::{Config3, Scheme3, Solver3};
use std::time::Instant;

/// Iterations between two synchronisations (the CN sampling interval).
pub const SYNC: usize = SAMPLE_EVERY;

/// The grid shape and precision of the last solver built in this process: the idle buffers Luma pools are sized for it (see [`make_room`]).
static LAST_SHAPE: std::sync::Mutex<Option<([usize; 3], Precision)>> = std::sync::Mutex::new(None);

/// Grids below this many cells (the seed wedges) do not count as a change of shape in [`make_room`].
const SMALL_GRID_CELLS: usize = 200_000;

/// Before a 3D solver is built on `ctx`: gives the idle buffers of the other grid shapes back to the device (`Context::trim`; a solver of the same shape as the last one finds its
/// buffers in the pool and keeps them: a table rebuilds its solver for every node) and refuses a grid that the device cannot hold ([`bowshock_cfd::solver::gpu::device_bytes3`]
/// against the context's budget less what the solvers still alive hold), with the error "grid of N cells needs ~X GiB, device budget Y GiB" instead of a failed allocation.
fn make_room(ctx: &luma::Context, host: &Solver3, prec: Precision) -> Result<(), Error> {
    let shape = ([host.grid.ni, host.grid.nj, host.grid.nk], prec);
    let cells = host.grid.ni * host.grid.nj * host.grid.nk;
    // a seed wedge (a few ten thousand cells) between two finned solvers is no change of shape: its buffers are of other size classes, and trimming the pool for it and again for the
    // next finned solver would give back and allocate again the gigabytes the finned ones share
    if cells >= SMALL_GRID_CELLS || no_fixedcost() {
        let changed = LAST_SHAPE.lock().map_err(|_| Error::Internal("the shape of the last GPU solver is poisoned".into()))?.replace(shape) != Some(shape);
        if changed {
            ctx.trim()?;
        }
    }
    let sub_iters = match host.cfg.scheme {
        Scheme3::Implicit(p) => p.sub_iters,
        Scheme3::Explicit => 0,
    };
    if std::env::var_os("BOWSHOCK_GPU_MEM_GUARD").is_some_and(|v| v == "off") {
        return Ok(());
    }
    let need = crate::solver::gpu::device_bytes3(cells, prec, sub_iters, host.rans().is_some());
    let m = ctx.memory_stats();
    fits(cells, need, m.resident_bytes, m.budget_bytes)
}

/// Luma keeps 80 % of the device's memory as its budget for array data (`ContextOptions::memory_budget`), and the trace of a loop takes the rest: the 6.8 M-cell sector peaked at
/// 14.7 GiB on the 24 GiB 3090 (22.1 GiB with Luma 231c986), the 4.8 M-cell one at 13.2 GiB (DESIGN3D item 53). The guard lets a solver use the device, 5/4 of the budget, less 5 % for
/// the driver and the desktop.
const DEVICE_PER_BUDGET: (u64, u64) = (5, 4);
const DEVICE_USABLE: (u64, u64) = (19, 20);

/// `Err` ("grid of N cells needs ~X GiB, device budget Y GiB") when `need` bytes do not fit in the device that the `budget` (`None`: no limit) belongs to, less the `resident` bytes
/// already held.
fn fits(cells: usize, need: u64, resident: u64, budget: Option<u64>) -> Result<(), Error> {
    let gib = |b: u64| b as f64 / f64::from(1u32 << 30);
    match budget {
        Some(budget) if need.saturating_add(resident) > budget / DEVICE_PER_BUDGET.1 * DEVICE_PER_BUDGET.0 / DEVICE_USABLE.1 * DEVICE_USABLE.0 => {
            Err(Error::Gpu(format!(
                "grid of {cells} cells needs ~{:.1} GiB, device budget {:.1} GiB{}",
                gib(need),
                gib(budget),
                if resident > 0 { format!(" ({:.1} GiB already held)", gib(resident)) } else { String::new() }
            )))
        }
        _ => Ok(()),
    }
}

/// What the end of [`GpuRunner3::run_on`] read from the device state, kept for the facade's report of the same state (it takes these instead of reading them again): the wall forces
/// per class, `(all faces, faces up to the base station)`, and the viscous face fluxes of a RANS run. Valid until the next run.
pub struct EndReadings {
    pub forces: (WallForces, WallForces),
    pub flux: Option<[Vec<[f64; 5]>; 3]>,
}

/// GPU solver plus the host solver (grid and config) of one 3D case.
pub struct GpuRunner3 {
    pub gpu: GpuSolver3,
    pub host: Solver3,
    /// The wall classes of the device force integration, in the order of `GpuSolver3::set_wall_faces`.
    classes: Vec<Wall>,
    /// The viscous parameters of a RANS run (`None`: Euler).
    visc: Option<crate::solver::sst::Viscous>,
    /// Kernel build + geometry upload, seconds.
    pub setup_seconds: f64,
    /// Parts of the set-up: host grid + solver, default context, `from_host`, seconds.
    pub build_seconds: f64,
    pub ctx_seconds: f64,
    pub upload_seconds: f64,
    /// The answers of the CFL controller to failures of the last run ([`CflControl`]); empty when it never had to step in. The same list is in the result's `cfl_events`.
    pub cfl_events: Vec<CflEvent>,
    /// The CFL the next warm run starts its ramp at instead of restarting it at `cfl0` (taken by [`GpuRunner3::run_on`]; at most the run's `cfl_max`): a run that goes on from
    /// a converged field (a neighbouring Mach number, the next angle) is not a start-up, so it need not creep up from `cfl0`. `None`: the ramp restarts.
    pub start_cfl: Option<f64>,
    /// The readings of the end of the last run (`None` before it and while it runs; the host solver's `u` is the state they belong to).
    pub end: Option<EndReadings>,
    /// The finer parts of the set-up (see [`PointTiming::parts`]), moved to the timing of the first run.
    setup_parts: Vec<(&'static str, f64)>,
    /// No run yet: the first run's timing carries the set-up (build, context, upload) whether it is warm (a seeded or neighbour start) or not.
    fresh: bool,
}

impl GpuRunner3 {
    /// Builds the host solver of `case` (viscous with SST when `Case3::viscous` is set: the wall forces of the runner then include the shear of the no-slip faces) and
    /// uploads it to the default GPU context.
    pub fn new(case: &Case3, prec: Precision) -> Result<GpuRunner3, Error> {
        let t0 = Instant::now();
        let ctx = luma::default_context()?;
        if ctx.is_cpu() {
            return Err(Error::Gpu("no GPU: Luma opened its CPU backend".into()));
        }
        GpuRunner3::new_in(case, prec, ctx, t0.elapsed().as_secs_f64())
    }

    /// [`GpuRunner3::new`] on Luma's native CPU backend (the host-side cost of the set-up measured without a GPU: `Analysis::host_build_probe`; the tests of a runner built on another
    /// thread).
    #[doc(hidden)]
    pub fn new_cpu(case: &Case3, prec: Precision) -> Result<GpuRunner3, Error> {
        GpuRunner3::new_in(case, prec, luma::Context::cpu()?, 0.0)
    }

    fn new_in(case: &Case3, prec: Precision, ctx: luma::Context, ctx_seconds: f64) -> Result<GpuRunner3, Error> {
        let _ = crate::solver::timing::take();
        let t_build = Instant::now();
        // the grid (mesher, face geometry) comes from the process-wide cache: one `Analysis::run` per Mach node rebuilds neither it nor, with the shared default
        // context, the compiled kernels of the previous call
        let host = case.build_solver_cached()?;
        let visc = host.rans().map(|r| r.visc);
        let build_seconds = t_build.elapsed().as_secs_f64();
        let t0 = Instant::now();
        crate::solver::timing::timed("make_room", || make_room(&ctx, &host, prec))?;
        let t1 = Instant::now();
        let gpu = GpuSolver3::from_host(&ctx, &host, prec)?;
        let upload_seconds = t1.elapsed().as_secs_f64();
        let mut runner = GpuRunner3 {
            gpu,
            host,
            classes: Vec::new(),
            visc,
            setup_seconds: t0.elapsed().as_secs_f64(),
            build_seconds,
            ctx_seconds,
            upload_seconds,
            cfl_events: Vec::new(),
            start_cfl: None,
            end: None,
            fresh: true,
            setup_parts: Vec::new(),
        };
        crate::solver::timing::timed("wall_faces", || runner.upload_wall_faces(case))?;
        runner.setup_parts = crate::solver::timing::take();
        Ok(runner)
    }

    /// Whether the device has room for a second solver of about this size while this one iterates (the next run's, built ahead: [`bowshock_cfd::analysis`] `fire_next_hint`): the memory
    /// estimate of this solver's peak plus a solver a third bigger (the angle grids are bigger than the sectors) within the guard of [`make_room`]. No budget (a CPU device) always fits.
    pub(crate) fn room_for_next(&self) -> bool {
        let g = &self.host.grid;
        let cells = g.ni * g.nj * g.nk;
        let sub_iters = match self.host.cfg.scheme {
            Scheme3::Implicit(p) => p.sub_iters,
            Scheme3::Explicit => 0,
        };
        let prec = self.gpu.precision();
        let need = crate::solver::gpu::device_bytes3(cells, prec, sub_iters, self.host.rans().is_some());
        let next = crate::solver::gpu::device_bytes3(cells + cells / 3, prec, sub_iters, self.host.rans().is_some());
        fits(cells, need.saturating_add(next), 0, self.gpu.context().memory_stats().budget_bytes).is_ok()
    }

    /// This runner was built ahead, on a background thread, and waited `wait` seconds for: its set-up time is not the point's (timing only: the seconds of the build and the upload
    /// become the parts `ahead_build` and `ahead_upload`, `ahead_wait` is what the point waited).
    pub(crate) fn built_ahead(&mut self, wait: f64) {
        self.setup_parts.push(("ahead_build", std::mem::take(&mut self.build_seconds)));
        self.setup_parts.push(("ahead_upload", std::mem::take(&mut self.upload_seconds)));
        self.setup_parts.push(("ahead_wait", wait));
    }

    /// The named parts of the set-up of this runner (see [`PointTiming::parts`]); what [`GpuRunner3::run_on`] has not moved to its timing yet.
    #[doc(hidden)]
    pub fn setup_parts(&self) -> &[(&'static str, f64)] {
        &self.setup_parts
    }

    /// Uploads the wall faces of the force integration (`run3::wall_faces`, in the order of the CPU integration) to the device.
    fn upload_wall_faces(&mut self, case: &Case3) -> Result<(), Error> {
        let g = &self.host.grid;
        let x_max = case.body.x_base();
        let dist = |c: usize, f: &Face3| {
            let x = g.xc[c];
            ((x[0] - f.c[0]).powi(2) + (x[1] - f.c[1]).powi(2) + (x[2] - f.c[2]).powi(2)).sqrt()
        };
        let mut classes: Vec<Wall> = Vec::new();
        let faces: Vec<WallFace3> = wall_faces(g)
            .into_iter()
            .map(|w| {
                let class = classes.iter().position(|&c| c == w.class).unwrap_or_else(|| {
                    classes.push(w.class);
                    classes.len() - 1
                });
                let f = &w.face;
                let k = w.b.map_or(0.0, |b| {
                    let (d0, d1) = (dist(w.a, f), dist(b, f));
                    d0 / (d1 - d0)
                });
                let wt = f.area * w.sign;
                WallFace3 {
                    class,
                    a: w.a,
                    b: w.b,
                    k,
                    cx: wt * f.n[0],
                    cz: wt * f.n[2],
                    cm: wt * f.n[2] * f.c[0],
                    cut: f.c[0] <= x_max + 1e-9 || w.class == Wall::Base,
                }
            })
            .collect();
        // the no-slip faces of a viscous run: their friction joins the classes (a class that has shear faces only is added)
        let mut pending: Vec<(usize, TractionFace3, bool)> = Vec::new();
        if let Some(r) = self.host.rans() {
            let solid: Vec<bool> = g.part.iter().map(|&p| p != crate::solver::grid3::PART_FLUID).collect();
            let zero = |n: usize| vec![[0.0; 5]; n];
            for t in crate::solver::viscous3::wall_tractions(g, &solid, &r.dirs, &zero(g.iface.len()), &zero(g.jface.len()), &zero(g.kface.len())) {
                let [n0, n1, _] = crate::solver::viscous3::face_shape(g, t.dir);
                let q = (t.idx[2] * n1 + t.idx[1]) * n0 + t.idx[0];
                let face = match t.dir {
                    0 => &g.iface[q],
                    1 => &g.jface[q],
                    _ => &g.kface[q],
                };
                let sigma = if t.n[0] * face.n[0] + t.n[1] * face.n[1] + t.n[2] * face.n[2] > 0.0 { 1.0 } else { -1.0 };
                // the solid side: the upper cell where the fluid cell is the lower one (`sigma = +1`), else the lower one; a `j = 0` boundary face of `Grid3::wall_j0` has
                // none (its part is the run's, the class that of `wall_faces`)
                let class = if t.dir == 1 && t.idx[1] == 0 {
                    let Some((_, part)) = g.wall_j0.iter().find(|(r, _)| r.contains(&t.idx[0])) else { continue };
                    wall_class(*part, 1, false)
                } else {
                    let mut sc = t.idx;
                    if sigma < 0.0 {
                        sc[t.dir] -= 1;
                    }
                    let Some(part) = g.part_of(sc[0], sc[1], sc[2]) else { continue };
                    wall_class(part, t.dir, sigma < 0.0)
                };
                let ci = classes.iter().position(|&c| c == class).unwrap_or_else(|| {
                    classes.push(class);
                    classes.len() - 1
                });
                pending.push((
                    ci,
                    TractionFace3 { class: ci, dir: t.dir, q, sigma, area: face.area, cx: face.c[0] },
                    face.c[0] <= x_max + 1e-9 || class == Wall::Base,
                ));
            }
        }
        self.gpu.set_wall_faces(&faces, classes.len())?;
        // the shear sums `[all faces (classes 0..n), faces up to the base station (n..2n)]` like the pressure: the faces of the second set are listed again
        let n = classes.len();
        let tfaces: Vec<TractionFace3> = if self.host.rans().is_some() {
            pending
                .iter()
                .map(|(_, f, _)| *f)
                .chain(pending.iter().filter(|(_, _, cut)| *cut).map(|(ci, f, _)| TractionFace3 { class: n + ci, ..*f }))
                .collect()
        } else {
            Vec::new()
        };
        if self.host.rans().is_some() {
            self.gpu.set_traction_faces(&tfaces, 2 * n)?;
        }
        // the force monitor of the loop: the sums of `lift_forces` (the cut faces, the sting and the jet not counted), reduced in every step
        let keep: Vec<bool> = classes.iter().map(|c| !matches!(c, Wall::Sting | Wall::Jet)).collect();
        self.gpu.set_force_monitor(&faces, &tfaces, &keep)?;
        self.classes = classes;
        Ok(())
    }

    /// The wall forces per class reduced on the device, `(all faces, faces up to the base station)`; downloads a few numbers, not the state.
    pub fn wall_forces(&self) -> Result<(WallForces, WallForces), Error> {
        let sums = self.gpu.wall_forces(self.host.cfg.freestream[4])?;
        let n = self.classes.len();
        // a viscous run: the shear of the no-slip faces, reduced on the device from the viscous face fluxes (`[all faces, faces up to the base station]` like the pressure),
        // goes to `WallForces::shear`, as the CPU's `run3::wall_shear` (the base wall's shear included)
        let shear = if self.gpu.has_viscous() { Some(self.gpu.viscous_wall_forces()?) } else { None };
        let by = |off: usize| WallForces {
            by: self.classes.iter().enumerate().map(|(i, &c)| (c, sums[off + i])).collect(),
            shear: shear.as_ref().map_or_else(Vec::new, |f| self.classes.iter().enumerate().map(|(i, &c)| (c, f[off + i])).collect()),
        };
        Ok((by(0), by(n)))
    }

    /// The largest first-cell `y+` of the streamwise no-slip walls of the device state (`run3::y_plus_max` from the downloaded state and viscous face fluxes; `None` for Euler).
    pub fn y_plus_report(&self) -> Result<Option<f64>, Error> {
        let Some(fluxes) = self.gpu.viscous_flux()? else { return Ok(None) };
        self.y_plus_from(&self.gpu.state_f64()?, &fluxes)
    }

    /// [`GpuRunner3::y_plus_report`] from the state `u` and the viscous face fluxes of the device state.
    fn y_plus_from(&self, u: &[crate::solver::gas3::Cons3], fluxes: &[Vec<[f64; 5]>; 3]) -> Result<Option<f64>, Error> {
        let Some(visc) = self.visc else { return Ok(None) };
        let g = &self.host.grid;
        let r = self.host.rans().ok_or_else(|| Error::Gpu("the host solver has no viscous state".into()))?;
        let solid: Vec<bool> = g.part.iter().map(|&p| p != crate::solver::grid3::PART_FLUID).collect();
        let mut y_plus_max = 0.0f64;
        let classes = crate::engine::run3::wall_classes(g);
        for t in crate::solver::viscous3::wall_tractions(g, &solid, &r.dirs, &fluxes[0], &fluxes[1], &fluxes[2]) {
            if t.dir == 0 {
                continue;
            }
            let [i, j, k] = t.idx;
            // as the CPU `run3::y_plus_max`: not the fin tips (the cell above a tip face belongs to the far-field fan, `y+` in the thousands by design)
            if classes.get(&(t.dir, i, j, k)) == Some(&Wall::FinTip) {
                continue;
            }
            let f = match t.dir {
                1 => g.jface[(k * (g.nj + 1) + j) * g.ni + i],
                _ => g.kface[(k * g.nj + j) * g.ni + i],
            };
            // the fluid cell of the face: the cell at the face's own index, or the one below it
            let own = g.cell(i.min(g.ni - 1), j.min(g.nj - 1), k.min(g.nk - 1));
            let cell = if g.part[own] == crate::solver::grid3::PART_FLUID {
                own
            } else if t.dir == 1 {
                g.cell(i, j - 1, k)
            } else {
                g.cell(i, j, k - 1)
            };
            let x = g.xc[cell];
            let d_n = ((x[0] - f.c[0]) * t.n[0] + (x[1] - f.c[1]) * t.n[1] + (x[2] - f.c[2]) * t.n[2]).abs();
            let tau = (t.tau[0] * t.tau[0] + t.tau[1] * t.tau[1] + t.tau[2] * t.tau[2]).sqrt();
            let w = crate::solver::gas3::cons_to_prim3(&u[cell]);
            let mu = visc.mu(crate::solver::gas3::GAMMA * w[4] / w[0]);
            y_plus_max = y_plus_max.max(d_n * (w[0] * tau).sqrt() / mu);
        }
        Ok(Some(y_plus_max))
    }

    /// [`bowshock_cfd::engine::run3::lift_forces`] of the device state (the sting not counted, the wall faces up to the base station).
    pub fn lift_forces(&self, case: &Case3) -> Result<LiftForces, Error> {
        Ok(forces_from(case, &self.host.grid, &self.wall_forces()?.1))
    }

    /// [`bowshock_cfd::engine::run3::breakdown_on`] of the device state.
    pub fn breakdown(&self, case: &Case3) -> Result<LiftBreakdown, Error> {
        Ok(breakdown_from(case, &self.host.grid, &self.wall_forces()?.1))
    }

    /// [`bowshock_cfd::engine::run3::drag_parts`] of the device state (every wall face, the base included).
    pub fn drag_parts(&self, case: &Case3) -> Result<DragParts, Error> {
        Ok(drag_parts_from(case, &self.host.grid, &self.wall_forces()?.0))
    }

    /// [`GpuRunner3::drag_parts`] of the state the last run ended in, from the readings it kept (read again when there are none).
    pub fn end_drag_parts(&self, case: &Case3) -> Result<DragParts, Error> {
        match &self.end {
            Some(e) => Ok(drag_parts_from(case, &self.host.grid, &e.forces.0)),
            None => self.drag_parts(case),
        }
    }

    /// Iterate to a stop rule: as [`bowshock_cfd::engine::run3::run3_on`] (`warm`: keep the field, set the free stream of `case`, restart
    /// the CFL ramp).
    pub fn run_on(&mut self, case: &Case3, warm: bool) -> Result<PointResult3, Error> {
        let t_run = Instant::now();
        let g = &self.host.grid;
        let mut tm = PointTiming { dim: 3, mach: case.mach, alpha_deg: case.alpha.to_degrees(), warm, cells: g.ni * g.nj * g.nk, ..Default::default() };
        if std::mem::take(&mut self.fresh) {
            (tm.build_s, tm.ctx_s, tm.upload_s) = (self.build_seconds, self.ctx_seconds, self.upload_seconds);
            tm.parts = std::mem::take(&mut self.setup_parts);
            // what the caller did between the set-up and this run (the carried start field of a seeded run)
            for (k, v) in crate::solver::timing::take() {
                tm.add(k, v);
            }
        }
        let n = &case.numerics;
        let cfg = Config3 {
            freestream: case.freestream(),
            cfl: self.host.cfg.cfl,
            limiter: n.limiter,
            first_order_iters: n.first_order_iters,
            low_mach: n.low_mach,
            // the line solve: `Block` unless the case asks for the diagonal one (`numerics.line_solve = Some(DiagonalCorrected)`, Euler only: it is not ported to the viscous
            // step). The diagonal default of `Numerics3::implicit_for(true)` diverges where the block solve does not (the finned half domain at M 3 / 6 degrees: pmin 0.018 at
            // the base plane by iteration 30-100, non-finite at 110 at `cfl_max` 10 and 150 at 5, stable at 3; the wedge: ISSUES #24), so the runner never takes it by default
            scheme: Scheme3::Implicit({
                let mut p = n.implicit_for(true);
                if n.line_solve.is_none() || self.host.rans().is_some() {
                    p.line_solve = crate::solver::implicit_params::LineSolve3::Block;
                }
                p
            }),
        };
        self.end = None;
        self.gpu.set_config(&cfg)?;
        self.host.cfg = cfg;
        // the motor jet of this case (its state follows the Mach number): the jet cells of a warm state take it, a cold reset starts from it
        if let Some(jet) = case.jet_state3() {
            self.gpu.set_jet(jet)?;
        }
        // a warm run restarts the CFL ramp, or (`start_cfl`) goes on at the CFL it was given
        let start = self.start_cfl.take().filter(|_| warm);
        if warm {
            let it = self.gpu.iter().max(n.first_order_iters);
            self.gpu.set_iter(it);
            match start {
                Some(cfl) => self.gpu.set_cfl(cfl)?,
                None => self.gpu.restart_ramp()?,
            }
        } else {
            self.gpu.reset()?;
        }
        self.gpu.context().sync()?;
        tm.reset_s = t_run.elapsed().as_secs_f64();

        let mut rule = StopRule3::new(case, warm);
        let mut done = 0usize;
        let mut stop: Option<usize> = None;
        // the CFL controller by rollback ([`CflControl`], DESIGN3D "A CFL controller by rollback"): the stable CFL differs by case and a fixed cap leaves a factor of two to five on the table.
        // The state after every good chunk is kept, downloaded to host memory (`GpuSolver3::snapshot`: nothing of it stays on the device); a chunk with a residual that is not finite or above
        // `ROLLBACK_RESIDUAL`, or a non-finite force monitor, is not fed to the stop rule: the run returns to the last snapshot (to the one before it when the failure follows a
        // restore), `cfl_max` is multiplied by `CFL_BACKOFF` and the chunk is run again. The cap only goes down; the converged state does not depend on it. The CFL in force is
        // tracked on the host (the device's ramp, `cfl0 growth^k` up to the cap) and told to the stop rule, whose windows lengthen as the CFL falls below `Numerics3::cfl_ref`.
        let Scheme3::Implicit(ip) = self.host.cfg.scheme else { return Err(Error::Gpu("the GPU 3D runner needs the implicit scheme".into())) };
        // a snapshot the controller no longer keeps: its host buffers take the next one
        let mut spare: Option<crate::solver::gpu::Snapshot3> = None;
        let mut cfl_host = start.unwrap_or(ip.cfl0).min(ip.cfl_max);
        let mut ctl = CflControl::new(self.gpu.snapshot()?, ip.cfl_max, cfl_host).with_enabled(n.cfl_control);
        rule.set_cfl(cfl_host);
        while done < n.max_iter && stop.is_none() {
            // chunks of `SYNC` iterations (the sampling interval of the range rule); the forces of the rules come from the loop itself: the force monitor of the step records
            // `[Fx, Fz, Mz]` of the state each iteration started from (so the sample of an iteration count is one iteration old), the mean rule reads every `MEAN_EVERY`-th
            // of them, and the one exact `lift_forces` is the result's
            let len = SYNC.min(n.max_iter - done);
            let end = done + len;
            let t_chunk = Instant::now();
            let (h, mon) = self.gpu.run_monitored(len)?;
            let dt_chunk = t_chunk.elapsed().as_secs_f64();
            // the state's own health: a wake that collapses towards vacuum keeps a finite residual below the limit (`COLLAPSE_FLOOR`); the failure is then the chunk's last iteration
            let t_part = Instant::now();
            let [rho_min, p_min] = self.gpu.state_extrema()?;
            tm.add("extrema", t_part.elapsed().as_secs_f64());
            let failure = h
                .iter()
                .position(|r| !r.is_finite() || *r > ROLLBACK_RESIDUAL)
                .or_else(|| mon.iter().position(|m| m.iter().any(|x| !x.is_finite())))
                .or_else(|| collapsed(rho_min, p_min, &case.freestream()).then_some(len - 1));
            // fail-fast (DESIGN3D item 71): a failure after `n.giveup_rollbacks` answers of the controller is the point's end
            if let (Some(k), true) = (failure, ctl.spent(n.giveup_rollbacks)) {
                rule.abort(StopReason::GaveUp);
                stop = Some(done + k + 1);
                break;
            }
            if let Some(back) = failure.and_then(|k| ctl.fail(done + k + 1, (cfl_host * ip.growth.powi(k as i32)).min(ctl.cap()))) {
                let mut cfg = self.host.cfg.clone();
                if let Scheme3::Implicit(p) = &mut cfg.scheme {
                    p.cfl_max = back.cap;
                }
                self.gpu.set_config(&cfg)?;
                self.host.cfg = cfg;
                self.gpu.restore(&back.snapshot, Some(back.cap))?;
                (done, cfl_host) = (back.iteration, back.cfl);
                rule.set_cfl(cfl_host);
                continue;
            }
            cfl_host = (cfl_host * ip.growth.powi(len as i32)).min(ctl.cap());
            rule.set_cfl(cfl_host);
            if done == 0 {
                tm.first_chunk_s = dt_chunk;
            } else {
                tm.chunks_rest += 1;
                tm.rest_chunks_s += dt_chunk;
            }
            let t_part = Instant::now();
            let coeffs = |k: usize| coefficients(case, &self.host.grid, mon[k]);
            let by_incidence = |f: &LiftForces| if zero_incidence(&self.host.grid) || case.alpha.abs() < 1e-12 { f.ca } else { f.cn };
            for (k, r) in h.into_iter().enumerate() {
                let it = done + k;
                if rule.wants_forces(it + 1, MEAN_EVERY) {
                    rule.observe(it + 1, &coeffs(k));
                }
                let sample = (it % SYNC == SYNC - 1).then(|| by_incidence(&coeffs(k)));
                if rule.check(it, r, sample).is_some() {
                    stop = Some(it + 1);
                    break;
                }
            }
            tm.add("stop_rule", t_part.elapsed().as_secs_f64());
            done = end;
            if stop.is_none() {
                // the controller's snapshot is a download to host memory: counted with the state downloads of the point's timing
                let t_snap = Instant::now();
                let snapshot = self.gpu.snapshot_into(if no_fixedcost() { None } else { spare.take() })?;
                tm.downloads += 1;
                tm.download_s += t_snap.elapsed().as_secs_f64();
                tm.add("snapshot", t_snap.elapsed().as_secs_f64());
                spare = ctl.accept(snapshot, done, cfl_host).pop();
            }
            // the state leaves the device only at a chunk where a snapshot is due
            let on_grid = done.is_multiple_of(SYNC);
            if let Some(t) = case.snapshots.as_ref().filter(|t| stop.is_none() && on_grid && t.due(done)) {
                t.send(case, &self.host.grid, &self.gpu.state_f64()?, done);
            }
            if stop.is_none() && on_grid && rule.report(case, done).is_break() {
                rule.cancel();
                stop = Some(done);
            }
        }
        let t_final = Instant::now();
        let forces = self.wall_forces()?;
        let f = forces_from(case, &self.host.grid, &forces.1);
        tm.add("final_forces", t_final.elapsed().as_secs_f64());
        let mut result = rule.finish(case, f, stop.unwrap_or(done));
        // the `y+` of the streamwise walls (viscous runs) and the base Cp, from the device state (one state download; the host solver takes it for the pressure integration)
        let t_part = Instant::now();
        let u = self.gpu.state_f64()?;
        let flux = self.gpu.viscous_flux()?;
        result.y_plus_max = match &flux {
            Some(flux) => self.y_plus_from(&u, flux)?.unwrap_or(f64::NAN),
            None => f64::NAN,
        };
        self.host.u = u;
        if !no_fixedcost() {
            self.end = Some(EndReadings { forces, flux });
        }
        tm.add("final_download", t_part.elapsed().as_secs_f64());
        result.cp_base = crate::engine::run3::base_cp(case, &self.host);
        result.cfl_events.clone_from(&ctl.events);
        self.cfl_events = ctl.events;
        tm.final_s = t_final.elapsed().as_secs_f64();
        tm.run_s = t_run.elapsed().as_secs_f64();
        tm.iters_stop = stop.unwrap_or(done);
        tm.iters_exec = done;
        tm.stop = format!("{:?}", result.stop_reason);
        record_timing(tm);
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::{fits, GpuRunner3};
    use crate::engine::case3::Case3;
    use crate::solver::gpu::Precision;

    const GIB: u64 = 1 << 30;

    /// A solver built on another thread (the next run's, built while the GPU iterates this one: `analysis::solver3` `fire_next_hint`) runs on this thread exactly as one built here:
    /// the device arrays of its geometry are the same, whichever thread uploaded them (Luma's CPU backend: no GPU needed).
    #[test]
    fn a_runner_built_on_another_thread_runs_as_one_built_here() {
        let mut case = Case3::tiny_anf(2.0, 0.0).euler_equations();
        case.numerics.max_iter = 40;
        let mut here = GpuRunner3::new_cpu(&case, Precision::F32).unwrap();
        let there = std::thread::scope(|s| s.spawn(|| GpuRunner3::new_cpu(&case, Precision::F32)).join().unwrap()).unwrap();
        let mut there = there;
        let (a, b) = (here.run_on(&case, false).unwrap(), there.run_on(&case, false).unwrap());
        assert_eq!((a.cn.to_bits(), a.ca.to_bits(), a.iterations), (b.cn.to_bits(), b.ca.to_bits(), b.iterations));
        assert_eq!(here.host.u, there.host.u, "the same state after the same iterations");
        assert!(a.ca.is_finite() && a.iterations > 0);
    }

    /// The guard refuses what exceeds the budget less the resident bytes, says how big the grid is and what the device has, and lets everything through without a budget.
    #[test]
    fn the_memory_guard_compares_the_estimate_with_the_free_budget() {
        assert!(fits(1_000_000, 4 * GIB, 0, Some(19 * GIB)).is_ok());
        assert!(fits(1_000_000, 4 * GIB, 15 * GIB, Some(19 * GIB)).is_ok());
        // the device is 5/4 of the budget, 95 % of it usable: 22.5 GiB of a 19 GiB budget
        assert!(fits(5_000_000, 22 * GIB, 0, Some(19 * GIB)).is_ok());
        assert!(fits(5_000_000, 23 * GIB, 0, Some(19 * GIB)).is_err());
        let e = fits(6_920_000, 30 * GIB, 0, Some(19 * GIB)).unwrap_err().to_string();
        assert_eq!(e, "grid of 6920000 cells needs ~30.0 GiB, device budget 19.0 GiB");
        let e = fits(2_000_000, 8 * GIB, 16 * GIB, Some(19 * GIB)).unwrap_err().to_string();
        assert_eq!(e, "grid of 2000000 cells needs ~8.0 GiB, device budget 19.0 GiB (16.0 GiB already held)");
        assert!(fits(usize::MAX, u64::MAX, u64::MAX, None).is_ok());
    }
}
