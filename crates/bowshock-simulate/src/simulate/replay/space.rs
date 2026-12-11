//! Coordinates and sampling: east-north-up to viewport conversions, a body's mesh matrix and interpolation along a trajectory.

use bowshock_sim::{FlightResult, Sample};
use glam::{DVec3, Mat3, Mat4, Quat, Vec3};

/// The replay's viewport point of a simulation position (east, north, up): `(e, -n, -u)`.
pub(super) fn to_view(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0] as f32, -p[1] as f32, -p[2] as f32)
}

/// The replay's viewport point of a single-precision east-north-up point (see [`to_view`]).
pub(super) fn to_view_f32(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], -p[1], -p[2])
}

/// A viewport direction in east-north-up (`to_view` for directions, which is its own inverse).
pub(super) fn from_view(d: Vec3) -> DVec3 {
    DVec3::new(f64::from(d.x), -f64::from(d.y), -f64::from(d.z))
}

/// The viewport bounds of every trajectory of `result` and the pad.
pub(super) fn bounds(result: &FlightResult) -> Option<(Vec3, Vec3)> {
    let mut points = result.trajectory.samples.iter().chain(result.branches.iter().flat_map(|b| &b.trajectory.samples)).map(|s| to_view(s.position)).peekable();
    points.peek()?;
    Some(points.fold((Vec3::ZERO, Vec3::ZERO), |(lo, hi), p| (lo.min(p), hi.max(p))))
}

/// The mesh-to-viewport matrix of a piece with station `pivot` at `position` (ENU, m), turned by `attitude` (`[w, x, y, z]`, into ENU), `scale`× life size:
/// `T(to_view(position)) · C · R · B · S(scale) · T(0, 0, -pivot)`; `B` maps mesh (-Z, +X, +Y) to body (+x, +y, -z), `C = diag(1, -1, -1)` ENU to viewport.
pub(super) fn model_matrix(position: [f64; 3], attitude: [f64; 4], pivot: f64, scale: f32) -> Mat4 {
    let [w, x, y, z] = attitude.map(|c| c as f32);
    let r = Quat::from_xyzw(x, y, z, w).normalize();
    let b = Mat3::from_cols(Vec3::Y, Vec3::NEG_Z, Vec3::NEG_X);
    let c = Mat3::from_diagonal(Vec3::new(1.0, -1.0, -1.0));
    Mat4::from_translation(to_view(position))
        * Mat4::from_mat3(c)
        * Mat4::from_quat(r)
        * Mat4::from_mat3(b)
        * Mat4::from_scale(Vec3::splat(scale))
        * Mat4::from_translation(Vec3::new(0.0, 0.0, -(pivot as f32)))
}

/// The state at `t` between the recorded samples (clamped to the ends): position and CG interpolated linearly, the attitude by normalised lerp along the
/// shorter arc, every other field the earlier sample's. `None` without samples.
pub(in crate::simulate) fn sample_at(samples: &[Sample], t: f64) -> Option<Sample> {
    let (first, last) = (samples.first()?, samples.last()?);
    if t <= first.t {
        return Some(*first);
    }
    if t >= last.t {
        return Some(*last);
    }
    let i = samples.partition_point(|s| s.t <= t);
    let (a, b) = (&samples[i - 1], &samples[i]);
    let span = b.t - a.t;
    let k = if span > 0.0 { (t - a.t) / span } else { 0.0 };
    let lerp = |p: f64, q: f64| p + (q - p) * k;
    let dot: f64 = a.attitude.iter().zip(&b.attitude).map(|(p, q)| p * q).sum();
    let sign = if dot < 0.0 { -1.0 } else { 1.0 };
    let q: [f64; 4] = std::array::from_fn(|j| lerp(a.attitude[j], sign * b.attitude[j]));
    let n = q.iter().map(|c| c * c).sum::<f64>().sqrt();
    let attitude = if n > 1e-12 { q.map(|c| c / n) } else { a.attitude };
    Some(Sample { t, position: std::array::from_fn(|j| lerp(a.position[j], b.position[j])), cg: lerp(a.cg, b.cg), attitude, ..*a })
}
