//! Building the next run's solver while the current one iterates: the hint and the GPU solver built ahead.

use crate::engine::three_d::case::Case3;
#[cfg(feature = "gpu")]
use crate::engine::three_d::gpu::GpuRunner3;
#[cfg(feature = "gpu")]
use crate::error::Error;

#[cfg(doc)]
use crate::analysis::Analysis;

/// The case of the run that follows the current one ([`Analysis::hint_next`]), until the GPU sweep starts building it ahead.
pub(super) static NEXT_HINT: std::sync::Mutex<Option<Case3>> = std::sync::Mutex::new(None);

/// A GPU solver of the run that follows, being built on a background thread while the GPU iterates the current point: the key it answers to ([`Case3::build_key`], extended
/// precision) and the thread. One is held.
#[cfg(feature = "gpu")]
pub(super) static AHEAD: std::sync::Mutex<Option<((String, bool), std::thread::JoinHandle<Result<GpuRunner3, Error>>)>> = std::sync::Mutex::new(None);

/// Whether the GPU solver of the next run is built ahead too (the host solver is, always): not with `BOWSHOCK_NO_RUNNER_AHEAD` (the measurement switch of the A/B runs).
#[cfg(feature = "gpu")]
pub(super) fn runner_ahead() -> bool {
    std::env::var_os("BOWSHOCK_NO_RUNNER_AHEAD").is_none()
}

/// Starts the build of the hinted case, once (the hint is taken): its GPU solver (host solver, the geometry arrays and the state on the device) on a background thread, or only its
/// host solver. Luma's context is shared between threads, each with its own recordings: the uploads of the next run overlap with the iterations of this one.
#[cfg(feature = "gpu")]
pub(super) fn fire_next_hint(now: &GpuRunner3) {
    let Some(case) = NEXT_HINT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() else { return };
    if !runner_ahead() || !now.room_for_next() {
        case.prefetch_solver();
        return;
    }
    let key = (case.build_key(), false);
    let spawned = std::thread::Builder::new().name("prefetch-runner".into()).spawn(move || GpuRunner3::new(&case, crate::solver::gpu::Precision::F32));
    if let Ok(handle) = spawned {
        *AHEAD.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((key, handle));
    }
}

/// The GPU solver built ahead for `key`, waited for when it is still being built; `None` when there is none, it is for another case or it failed (the caller builds its own).
#[cfg(feature = "gpu")]
pub(super) fn take_ahead(key: &(String, bool)) -> Option<GpuRunner3> {
    let (k, handle) = AHEAD.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take()?;
    if k != *key {
        return None;
    }
    let t = std::time::Instant::now();
    let mut runner = handle.join().ok()?.ok()?;
    runner.built_ahead(t.elapsed().as_secs_f64());
    Some(runner)
}

/// Ends the building ahead (the end of a solve): the hint is dropped and the solvers built ahead and not taken are let go.
#[doc(hidden)]
pub fn release_prefetch() {
    *NEXT_HINT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    #[cfg(feature = "gpu")]
    drop(AHEAD.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take());
    crate::engine::three_d::cache::release_prebuilt();
}
