//! Position-based constraints and contacts: stretch limits, tethers to sticks, the ground and collisions between sections and particles.

use glam::DVec3;

use super::topology::{Edge, End, Pin, Stick, Topology};
use super::{CLOTH_PAD, CONTACT_FRICTION, FRICTION, MAX_PUSH, ROPE_PAD, SECTION_PASSES};

/// The position (or velocity) of `end` among `x`.
pub(super) fn end_pos(x: &[DVec3], end: End) -> DVec3 {
    match end {
        End::P(p) => x[p as usize],
        End::S(a, k) => x[a as usize].lerp(x[a as usize + 1], k),
    }
}

/// The mean of `x` weighted by `m`; zero when they weigh nothing.
pub(super) fn weighted_mean(m: &[f64], x: &[DVec3]) -> DVec3 {
    let total: f64 = m.iter().sum();
    if total > 0.0 {
        m.iter().zip(x).map(|(m, x)| *x * *m).sum::<DVec3>() / total
    } else {
        DVec3::ZERO
    }
}

/// Moves the ends of `e` to its rest length (only when stretched, unless `rigid`), weighted by their inverse masses.
pub(super) fn project_edge(x: &mut [DVec3], w: &[f64], e: &Edge, rigid: bool) {
    let (a, b) = (e.a as usize, e.b as usize);
    let d = x[b] - x[a];
    let len = d.length();
    let c = len - e.rest;
    if (!rigid && c <= 0.0) || len < 1e-12 {
        return;
    }
    let sum = w[a] + w[b];
    if sum <= 0.0 {
        return;
    }
    let corr = d * (c / (len * sum));
    x[a] += corr * w[a];
    x[b] -= corr * w[b];
}

/// Pulls the particle of `p` back within its distance of its stick point, moving both by their inverse masses.
pub(super) fn project_pin(x: &mut [DVec3], w: &[f64], p: &Pin) {
    let (i, a, k) = (p.p as usize, p.a as usize, p.k);
    let at = x[a].lerp(x[a + 1], k);
    let d = x[i] - at;
    let len = d.length();
    if len <= p.rest || len < 1e-12 {
        return;
    }
    let sum = w[i] + (1.0 - k) * (1.0 - k) * w[a] + k * k * w[a + 1];
    let n = d / len;
    let lambda = (len - p.rest) / sum;
    x[i] -= n * (lambda * w[i]);
    x[a] += n * (lambda * (1.0 - k) * w[a]);
    x[a + 1] += n * (lambda * k * w[a + 1]);
}

/// Lifts every particle of `x` under its lowest height `low` onto it, taking [`FRICTION`] of its horizontal motion since `prev`
/// away.
pub(super) fn lift_to_floor(x: &mut [DVec3], prev: &[DVec3], low: &[f64]) {
    for ((xi, pi), &floor) in x.iter_mut().zip(prev).zip(low) {
        if xi.z < floor {
            xi.z = floor;
            xi.x = pi.x + (xi.x - pi.x) * (1.0 - FRICTION);
            xi.y = pi.y + (xi.y - pi.y) * (1.0 - FRICTION);
        }
    }
}

/// Restores the sticks' lengths.
pub(super) fn project_rigid(top: &Topology, x: &mut [DVec3]) {
    for e in &top.rigid {
        project_edge(x, &top.w, e, true);
    }
}

/// Keeps each island's sections apart (by inverse mass, at most [`MAX_PUSH`] a pass over [`SECTION_PASSES`] passes) and, with
/// `particles`, its rope and fabric particles out of them. A freshly opened joint's pair is left alone until it first clears (`parted`).
pub(super) fn collide(top: &Topology, low: &[f64], x: &mut [DVec3], prev: &[DVec3], parted: &mut [bool], particles: bool) {
    for island in &top.islands {
        let sticks = island.sticks.clone();
        let mut touching = false;
        for _ in 0..SECTION_PASSES {
            for i in sticks.clone() {
                for j in i + 1..sticks.end {
                    let (s1, s2) = (&top.sticks[i], &top.sticks[j]);
                    let fresh = (s1.last + 1 == s2.first).then_some(s1.last).filter(|&joint| !parted.get(joint).copied().unwrap_or(true));
                    let (a1, b1, r1, k1) = capsule(x, s1);
                    let (a2, b2, r2, k2) = capsule(x, s2);
                    let (u, t) = closest_segments(a1, b1, a2, b2);
                    let d = a1.lerp(b1, u) - a2.lerp(b2, t);
                    let dist = d.length();
                    if dist >= r1 + r2 {
                        if let Some(joint) = fresh {
                            parted[joint] = true;
                        }
                        continue;
                    }
                    if fresh.is_some() {
                        continue;
                    }
                    let n = d.try_normalize().or_else(|| ((a1 + b1) - (a2 + b2)).try_normalize()).unwrap_or_else(|| (b1 - a1).any_orthonormal_vector());
                    let (e1, e2) = (End::S(s1.p, k1.0 + u * (k1.1 - k1.0)), End::S(s2.p, k2.0 + t * (k2.1 - k2.0)));
                    resolve_contact(x, prev, top, low, e1, e2, n, (r1 + r2 - dist).min(MAX_PUSH));
                    touching = true;
                }
            }
        }
        if !particles {
            continue;
        }
        // Where sections touch each other or the ground, a rope or fabric particle between them pushed out of one can be pushed
        // into the other: a second pass settles it.
        let loose = island.loose_particles();
        let grounded = (island.particles.start..loose.start).any(|i| x[i].z <= low[i] + CLOTH_PAD);
        for _ in 0..if touching || grounded { 2 } else { 1 } {
            for si in sticks.clone() {
                let stick = &top.sticks[si];
                let (a, b, r, (k0, k1)) = capsule(x, stick);
                let pad = r + CLOTH_PAD.max(ROPE_PAD);
                let (lo, hi) = (a.min(b) - pad, a.max(b) + pad);
                for i in loose.clone() {
                    let p = x[i];
                    if p.cmplt(lo).any() || p.cmpgt(hi).any() || top.exempt[i] == si as u32 + 1 {
                        continue;
                    }
                    let t = closest_on_segment(a, b, p);
                    let d = p - a.lerp(b, t);
                    let (dist, reach) = (d.length(), r + top.pad[i]);
                    if dist >= reach {
                        continue;
                    }
                    let n = d.try_normalize().unwrap_or_else(|| (b - a).any_orthonormal_vector());
                    resolve_contact(x, prev, top, low, End::P(i as u32), End::S(stick.p, k0 + t * (k1 - k0)), n, reach - dist);
                }
            }
        }
    }
}

/// The capsule of `stick`: its axis ends drawn in by the radius so it ends where the section does (a point at the middle when
/// shorter than its width), the radius, and where the ends lie along the stick (0 fore to 1 aft).
pub(super) fn capsule(x: &[DVec3], stick: &Stick) -> (DVec3, DVec3, f64, (f64, f64)) {
    let (f, a) = (x[stick.p as usize], x[stick.p as usize + 1]);
    let length = f.distance(a);
    let k = if length > 2.0 * stick.radius { stick.radius / length } else { 0.5 };
    (f.lerp(a, k), f.lerp(a, 1.0 - k), stick.radius, (k, 1.0 - k))
}

/// How far (0 to 1) along segment `a`-`b` the point nearest `p` lies.
pub(super) fn closest_on_segment(a: DVec3, b: DVec3, p: DVec3) -> f64 {
    let d = b - a;
    let len = d.length_squared();
    if len > 1e-18 {
        ((p - a).dot(d) / len).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// How far (0 to 1) along segments `p1`-`q1` and `p2`-`q2` their nearest points lie (Ericson, Real-Time Collision Detection,
/// 5.1.9).
pub(super) fn closest_segments(p1: DVec3, q1: DVec3, p2: DVec3, q2: DVec3) -> (f64, f64) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.length_squared(), d2.length_squared(), d2.dot(r));
    const EPS: f64 = 1e-18;
    if a <= EPS && e <= EPS {
        return (0.0, 0.0);
    }
    if a <= EPS {
        return (0.0, (f / e).clamp(0.0, 1.0));
    }
    let c = d1.dot(r);
    if e <= EPS {
        return ((-c / a).clamp(0.0, 1.0), 0.0);
    }
    let b = d1.dot(d2);
    let denom = a * e - b * b;
    let s = if denom > EPS { ((b * f - c * e) / denom).clamp(0.0, 1.0) } else { 0.0 };
    let t = (b * s + f) / e;
    if t < 0.0 {
        ((-c / a).clamp(0.0, 1.0), 0.0)
    } else if t > 1.0 {
        (((b - c) / a).clamp(0.0, 1.0), 1.0)
    } else {
        (s, t)
    }
}

/// The inverse masses of `end`'s particles in `top` for a push along `dir`: none for a particle on the ground (at its lowest
/// height `low`) pushed down into it, which the ground holds.
fn end_masses(top: &Topology, low: &[f64], x: &[DVec3], end: End, dir: DVec3) -> [f64; 2] {
    let of = |i: usize| if dir.z < 0.0 && x[i].z <= low[i] + 1e-6 { 0.0 } else { top.w[i] };
    match end {
        End::P(p) => [of(p as usize), 0.0],
        End::S(a, _) => [of(a as usize), of(a as usize + 1)],
    }
}

/// The inverse mass of `end` for a push at it, its particles' being `m`.
fn end_weight(end: End, m: [f64; 2]) -> f64 {
    match end {
        End::P(_) => m[0],
        End::S(_, k) => (1.0 - k) * (1.0 - k) * m[0] + k * k * m[1],
    }
}

/// Moves `end` by `lambda` scaled by its particles' inverse masses `m` (a stick point's two particles by their lever shares).
fn move_end(x: &mut [DVec3], end: End, m: [f64; 2], lambda: DVec3) {
    match end {
        End::P(p) => x[p as usize] += lambda * m[0],
        End::S(a, k) => {
            x[a as usize] += lambda * ((1.0 - k) * m[0]);
            x[a as usize + 1] += lambda * (k * m[1]);
        }
    }
}

/// Pushes `one` along `n` and `other` against it by `depth` between them, by inverse mass (the ground holding what it
/// supports, at `low`), then takes [`CONTACT_FRICTION`] of their sliding across `n` this step (since `prev`) away.
#[allow(clippy::too_many_arguments)]
fn resolve_contact(x: &mut [DVec3], prev: &[DVec3], top: &Topology, low: &[f64], one: End, other: End, n: DVec3, depth: f64) {
    let (m1, m2) = (end_masses(top, low, x, one, n), end_masses(top, low, x, other, -n));
    let sum = end_weight(one, m1) + end_weight(other, m2);
    if sum <= 0.0 {
        return;
    }
    let lambda = n * (depth / sum);
    move_end(x, one, m1, lambda);
    move_end(x, other, m2, -lambda);
    let slide = (end_pos(x, one) - end_pos(prev, one)) - (end_pos(x, other) - end_pos(prev, other));
    let friction = (slide - n * slide.dot(n)) * (CONTACT_FRICTION / sum);
    move_end(x, one, m1, -friction);
    move_end(x, other, m2, friction);
}
