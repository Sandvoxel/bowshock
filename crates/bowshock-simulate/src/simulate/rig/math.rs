//! Interpolation along recorded samples, easing and quaternion helpers.

use bowshock_sim::Sample;
use glam::DQuat;

/// Field `f` of the samples at `t`, interpolated linearly (clamped to the first and last sample); 0 without samples.
pub(super) fn field(samples: &[Sample], t: f64, f: impl Fn(&Sample) -> f64) -> f64 {
    let (Some(first), Some(last)) = (samples.first(), samples.last()) else { return 0.0 };
    if t <= first.t {
        return f(first);
    }
    if t >= last.t {
        return f(last);
    }
    let i = samples.partition_point(|s| s.t <= t);
    let (a, b) = (&samples[i - 1], &samples[i]);
    let k = if b.t > a.t { (t - a.t) / (b.t - a.t) } else { 0.0 };
    f(a) + (f(b) - f(a)) * k
}

/// Vector field `f` of the samples at `t`, interpolated like [`field`].
pub(super) fn field3(samples: &[Sample], t: f64, f: impl Fn(&Sample) -> [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|j| field(samples, t, |s| f(s)[j]))
}

/// Ease-out over `0..1` (clamped): `1 - (1 - x)^2`.
pub(super) fn ease(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x) * (1.0 - x)
}

/// The quaternion of `[w, x, y, z]`, normalised (the identity for a zero one).
pub(super) fn quat(a: [f64; 4]) -> DQuat {
    let q = DQuat::from_xyzw(a[1], a[2], a[3], a[0]);
    if q.length_squared() > 1e-24 {
        q.normalize()
    } else {
        DQuat::IDENTITY
    }
}

/// `q` as `[w, x, y, z]`.
pub(super) fn wxyz(q: DQuat) -> [f64; 4] {
    [q.w, q.x, q.y, q.z]
}
