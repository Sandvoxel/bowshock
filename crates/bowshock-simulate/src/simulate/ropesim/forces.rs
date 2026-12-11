//! The air's side forces on canopies and its drag on sections.

use std::ops::Range;

use glam::DVec3;

use super::topology::Stick;
use super::{CONE, DT, MAX_BODY_GUST, MAX_GUST, SIDE_CN, SPIN_CN, TRIM_ANGLE};

/// Side force ([`SIDE_CN`], turned by [`CONE`]) and spin ([`SPIN_CN`], sign by `canopy`) on canopy `verts` about `centre`;
/// `axis` runs confluence to apex, `downstream` is the air's way, `q_area` is dynamic pressure x drag area x inflation.
#[allow(clippy::too_many_arguments)]
pub(super) fn canopy_moments(
    x: &[DVec3],
    v: &mut [DVec3],
    w: &[f64],
    verts: Range<usize>,
    axis: DVec3,
    downstream: DVec3,
    q_area: f64,
    centre: DVec3,
    canopy: usize,
) {
    let n = verts.len() as f64;
    let turn = if canopy.is_multiple_of(2) { 1.0 } else { -1.0 };
    if let Some(side) = (axis - downstream * axis.dot(downstream)).try_normalize() {
        let alpha = axis.angle_between(downstream);
        let trim = TRIM_ANGLE * TRIM_ANGLE;
        let cn = SIDE_CN * alpha.sin() * (trim - alpha * alpha) / (trim + alpha * alpha);
        let along = side * CONE.cos() + downstream.cross(side) * (turn * CONE.sin());
        let dv = along * (q_area * cn * DT / n);
        for i in verts.clone() {
            v[i] += (dv * w[i]).clamp_length_max(MAX_GUST);
        }
    }
    let spin = q_area * SPIN_CN * turn * DT / n;
    for i in verts {
        if let Some(around) = axis.cross(x[i] - centre).try_normalize() {
            v[i] += (around * (spin * w[i])).clamp_length_max(MAX_GUST);
        }
    }
}

/// The air on `stick` in `wind` of density `rho`: end-on drag on its frontal area and side drag on each lump at its place along it,
/// so a section with side area aft of its CG turns into the flow. Each push is capped at [`MAX_BODY_GUST`] and at stopping the flow.
pub(super) fn body_air(stick: &Stick, x: &[DVec3], v: &mut [DVec3], w: &[f64], wind: DVec3, rho: f64) {
    let (f, a) = (stick.p as usize, stick.p as usize + 1);
    let Some(n) = (x[f] - x[a]).try_normalize() else { return };
    let (wf, wa) = (w[f], w[a]);
    let (mf, ma) = (1.0 / wf, 1.0 / wa);
    let along = ((v[f] * mf + v[a] * ma) / (mf + ma) - wind).dot(n);
    let limit = along.abs().min(MAX_BODY_GUST);
    let dv = (0.5 * rho * stick.frontal * along * along.abs() * DT / (mf + ma)).clamp(-limit, limit);
    v[f] -= n * dv;
    v[a] -= n * dv;
    for &(cda, k) in &stick.lumps {
        let flow = v[f].lerp(v[a], k) - wind;
        let across = flow - n * flow.dot(n);
        let speed = across.length();
        if speed < 1e-9 {
            continue;
        }
        let weight = wf * (1.0 - k) * (1.0 - k) + wa * k * k;
        let impulse = (0.5 * rho * cda * speed * speed * DT).min(speed.min(MAX_BODY_GUST) / weight);
        let j = across * (-impulse / speed);
        v[f] += j * ((1.0 - k) * wf);
        v[a] += j * (k * wa);
    }
}
