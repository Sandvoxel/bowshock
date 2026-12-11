//! Ear-clipping triangulation of a polygon with holes.

pub(super) type P = (f64, f64);

pub(super) fn cross(o: P, a: P, b: P) -> f64 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

pub(super) fn same(a: P, b: P) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

fn on_segment(a: P, b: P, p: P) -> bool {
    cross(a, b, p).abs() < 1e-9 && p.0 >= a.0.min(b.0) - 1e-9 && p.0 <= a.0.max(b.0) + 1e-9 && p.1 >= a.1.min(b.1) - 1e-9 && p.1 <= a.1.max(b.1) + 1e-9
}

/// Whether segment `h`–`v` is crossed or touched by segment `a`–`b` anywhere but at its own ends.
fn blocked(h: P, v: P, a: P, b: P) -> bool {
    if same(a, h) || same(a, v) || same(b, h) || same(b, v) {
        return false;
    }
    let (d1, d2, d3, d4) = (cross(a, b, h), cross(a, b, v), cross(h, v, a), cross(h, v, b));
    (d1 * d2 < 0.0 && d3 * d4 < 0.0) || on_segment(h, v, a) || on_segment(h, v, b)
}

pub(super) fn inside(poly: &[P], p: P) -> bool {
    let mut inside = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    inside
}

/// Triangles `(i, j, k)` over the points of `rings` that fill the first ring (counter-clockwise) minus the others (clockwise, inside
/// it, disjoint). Holes are bridged to the outline and ear-cut; a bridge point is used twice, by its own index.
pub(super) fn triangulate(rings: &[Vec<P>]) -> Result<Vec<[usize; 3]>, String> {
    let fail = || "the outline could not be filled".to_string();
    let mut pool: Vec<P> = Vec::new();
    let mut index: Vec<Vec<usize>> = Vec::new();
    for ring in rings {
        let start = pool.len();
        pool.extend_from_slice(ring);
        index.push((start..pool.len()).collect());
    }
    let mut ring = index[0].clone();
    let mut holes: Vec<Vec<usize>> = index[1..].to_vec();
    holes.sort_by(|a, b| {
        let max = |h: &Vec<usize>| h.iter().map(|&i| pool[i].0).fold(f64::MIN, f64::max);
        max(b).total_cmp(&max(a))
    });
    while !holes.is_empty() {
        let hole = holes.remove(0);
        let hi = (0..hole.len()).max_by(|&a, &b| pool[hole[a]].0.total_cmp(&pool[hole[b]].0)).ok_or_else(fail)?;
        let h = pool[hole[hi]];
        let mut candidates: Vec<usize> = (0..ring.len()).collect();
        candidates.sort_by(|&a, &b| {
            let d = |c: usize| (pool[ring[c]].0 - h.0).powi(2) + (pool[ring[c]].1 - h.1).powi(2);
            d(a).total_cmp(&d(b))
        });
        let edges_of = |r: &[usize]| -> Vec<(P, P)> { (0..r.len()).map(|i| (pool[r[i]], pool[r[(i + 1) % r.len()]])).collect() };
        let mut edges = edges_of(&ring);
        edges.extend(edges_of(&hole));
        for other in &holes {
            edges.extend(edges_of(other));
        }
        let ring_points: Vec<P> = ring.iter().map(|&i| pool[i]).collect();
        let hole_points = |hh: &[usize]| -> Vec<P> { hh.iter().map(|&i| pool[i]).collect() };
        let found = candidates.into_iter().find(|&c| {
            let v = pool[ring[c]];
            let mid = ((h.0 + v.0) / 2.0, (h.1 + v.1) / 2.0);
            !edges.iter().any(|&(a, b)| blocked(h, v, a, b))
                && inside(&ring_points, mid)
                && !inside(&hole_points(&hole), mid)
                && !holes.iter().any(|o| inside(&hole_points(o), mid))
        });
        let c = found.ok_or_else(fail)?;
        let mut next = ring[..=c].to_vec();
        for k in 0..=hole.len() {
            next.push(hole[(hi + k) % hole.len()]);
        }
        next.push(ring[c]);
        next.extend_from_slice(&ring[c + 1..]);
        ring = next;
    }

    let n = ring.len();
    let mut prev: Vec<usize> = (0..n).map(|i| (i + n - 1) % n).collect();
    let mut next: Vec<usize> = (0..n).map(|i| (i + 1) % n).collect();
    let p = |i: usize| pool[ring[i]];
    let mut out = Vec::with_capacity(n.saturating_sub(2));
    let (mut alive, mut cur, mut stall, mut lenient) = (n, 0usize, 0usize, false);
    while alive > 3 {
        let (a, b, c) = (prev[cur], cur, next[cur]);
        let turn = cross(p(a), p(b), p(c));
        let convex = turn > 1e-9 || (lenient && turn >= -1e-9);
        let blocked = convex && {
            let mut w = next[c];
            let mut hit = false;
            while w != a {
                let q = p(w);
                let corner = [a, b, c].iter().any(|&k| ring[k] == ring[w] || same(p(k), q));
                if !corner && cross(p(prev[w]), q, p(next[w])) <= 1e-9 {
                    let (d1, d2, d3) = (cross(p(a), p(b), q), cross(p(b), p(c), q), cross(p(c), p(a), q));
                    if d1 >= -1e-9 && d2 >= -1e-9 && d3 >= -1e-9 {
                        hit = true;
                        break;
                    }
                }
                w = next[w];
            }
            hit
        };
        if convex && !blocked {
            out.push([ring[a], ring[b], ring[c]]);
            next[a] = c;
            prev[c] = a;
            alive -= 1;
            cur = a;
            stall = 0;
        } else {
            cur = next[cur];
            stall += 1;
            if stall > alive {
                if lenient {
                    return Err(fail());
                }
                lenient = true;
                stall = 0;
            }
        }
    }
    let (a, b, c) = (prev[cur], cur, next[cur]);
    out.push([ring[a], ring[b], ring[c]]);
    Ok(out)
}
