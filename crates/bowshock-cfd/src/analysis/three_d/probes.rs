//! Probes of the 3D route for the app and tools: mesh check, host build cost, the next-run hint and the seed cost.

#[cfg(feature = "gpu")]
use super::gpu::Gpu3;
use super::prefetch::NEXT_HINT;
use super::runner::{Cpu3, Runner3};
use crate::analysis::{Analysis, Condition, Engine};
use crate::engine::three_d::cache;
use crate::engine::three_d::case::Tier;
#[cfg(feature = "gpu")]
use crate::engine::three_d::gpu::GpuRunner3;
use crate::error::Error;
#[cfg(feature = "gpu")]
use crate::solver::gpu::Precision;
use crate::solver::timing;

#[cfg(doc)]
use crate::engine::three_d::case::Case3;

impl Analysis {
    /// Whether the mesher can build the fins of this analysis (on the coarse Euler sector, which the solve then finds in the grid cache): the mesher's refusal, with its
    /// cause, as an error. The app asks when it maps a document's fin set.
    #[doc(hidden)]
    pub fn mesh_check(&self) -> Result<(), Error> {
        self.check_solver3(&[Condition::from(2.0)])?;
        if self.fins.is_none() {
            return Ok(());
        }
        let case = self.solver3_case(Condition::from(2.0), 0, Tier::Euler, false)?;
        case.build_solver_cached().map(|_| ())
    }

    /// The host-side set-up of condition `c` as a sweep point builds it (and of its seed wedge when `seed`): the [`bowshock_cfd::solver::timing`] notes of building the solver
    /// from an empty grid cache and the seconds of the two builds. Instrumentation of the fixed costs.
    #[doc(hidden)]
    pub fn host_build_probe(&self, c: Condition, seed: bool) -> Result<(Vec<(&'static str, f64)>, f64, f64), Error> {
        self.check_solver3(&[c])?;
        let flow = self.wall_flow(&[c.mach])?;
        let level = self.resolution.level();
        let case = self.solver3_case(c, level, Self::tier3(c, self.resolution, flow), false)?;
        *cache::shared().lock().unwrap_or_else(|e| e.into_inner()) = cache::GridCache::new(3);
        let _ = timing::take();
        let t = std::time::Instant::now();
        let s = case.build_solver_cached()?;
        let main_s = t.elapsed().as_secs_f64();
        let cells = s.grid.ni * s.grid.nj * s.grid.nk;
        drop(s);
        let mut notes = timing::take();
        notes.push(("cells", cells as f64));
        // the rest of a GPU runner's set-up (the geometry arrays and the wall faces) on Luma's CPU backend: the host work of it, the device's copy cost left out
        #[cfg(feature = "gpu")]
        {
            let t = std::time::Instant::now();
            let runner = GpuRunner3::new_cpu(&case, Precision::F32)?;
            let total = t.elapsed().as_secs_f64();
            notes.extend(runner.setup_parts().iter().copied());
            notes.push(("runner_new", total));
        }
        let wedge_s = if seed {
            let wedge = self.seed_case(&case, c, level)?;
            let t = std::time::Instant::now();
            drop(wedge.build_solver_cached()?);
            t.elapsed().as_secs_f64()
        } else {
            0.0
        };
        Ok((notes, main_s, wedge_s))
    }

    /// Tells the GPU sweep which run follows: the host solver of the first point of `next` is built on a background thread while the GPU iterates the current cold point
    /// ([`Case3::prefetch_solver`]); one hint is held. Only the 3D engine without a warm start uses it; the solver built is the one `run` would build, so the solve is unchanged.
    #[doc(hidden)]
    pub fn hint_next(&self, next: &[Condition]) {
        if crate::engine::timing::no_fixedcost() || self.engine != Engine::Solver3 || self.warm_start || next.is_empty() || self.check_solver3(next).is_err() {
            return;
        }
        let first = next
            .iter()
            .copied()
            .min_by(|a, b| (a.alpha_deg != 0.0).cmp(&(b.alpha_deg != 0.0)).then(a.mach.total_cmp(&b.mach)).then(a.alpha_deg.total_cmp(&b.alpha_deg)));
        let machs: Vec<f64> = next.iter().map(|c| c.mach).collect();
        let case = first.and_then(|c| {
            let flow = self.wall_flow(&machs).ok()?;
            self.solver3_case(c, self.resolution.level(), Self::tier3(c, self.resolution, flow), false).ok()
        });
        *NEXT_HINT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = case;
    }

    /// The seed wedge of condition `c` (a finned sector's) solved on the CPU (`cpu`) or the GPU: seconds and iterations (instrumentation).
    #[doc(hidden)]
    pub fn seed_probe(&self, c: Condition, cpu: bool) -> Result<(f64, usize), Error> {
        self.check_solver3(&[c])?;
        let flow = self.wall_flow(&[c.mach])?;
        let level = self.resolution.level();
        let case = self.solver3_case(c, level, Self::tier3(c, self.resolution, flow), false)?;
        let wedge = self.seed_case(&case, c, level)?;
        let t = std::time::Instant::now();
        let seed = if cpu {
            Cpu3.seed(&wedge)?
        } else {
            #[cfg(feature = "gpu")]
            {
                Gpu3.seed(&wedge)?
            }
            #[cfg(not(feature = "gpu"))]
            {
                return Err(Error::Unsupported("the `gpu` feature is not enabled".into()));
            }
        };
        Ok((t.elapsed().as_secs_f64(), seed.map_or(0, |s| s.iterations)))
    }
}
