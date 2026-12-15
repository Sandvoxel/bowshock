//! Gas-dynamics solutions the aerodynamics uses (blunt noses and trailing edges, fin wave drag), reference solutions it is validated
//! against (Taylor-Maccoll cone flow, tangent-cone / shock-expansion theory) and published wind-tunnel data ([`arcas`], [`tp2005`]).

/// Ratio of specific heats of air.
pub const GAMMA: f64 = 1.4;

/// The midpoint of `[lo, hi]` after `iters` halvings: `lo` moves up to the midpoint where `above(mid)` holds, `hi` down to it otherwise.
pub fn bisect(mut lo: f64, mut hi: f64, iters: usize, above: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..iters {
        let mid = 0.5 * (lo + hi);
        if above(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

pub mod anf;
pub mod arcas;
pub mod arcas_stab;
pub mod blunt_nose;
pub mod blunt_trailing_edge;
pub mod fin_wave;
pub mod shock_expansion;
pub mod taylor_maccoll;
pub mod tp2005;
