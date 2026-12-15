//! Triangulation of a polygon with holes (earcut).

pub(super) type P = (f64, f64);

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

/// Triangles `(i, j, k)`, counter-clockwise, over the points of `rings` (indexed as if concatenated) that fill the first ring minus the
/// others (inside it, disjoint). Fails when the triangles do not add up to the outline's area.
pub(super) fn triangulate(rings: &[Vec<P>]) -> Result<Vec<[usize; 3]>, String> {
    let pool: Vec<P> = rings.iter().flatten().copied().collect();
    let flat: Vec<f64> = pool.iter().flat_map(|p| [p.0, p.1]).collect();
    let holes: Vec<usize> = rings.iter().scan(0, |n, r| Some(std::mem::replace(n, *n + r.len()))).skip(1).collect();
    let fail = || "the outline could not be filled".to_string();
    let idx = earcutr::earcut(&flat, &holes, 2).map_err(|_| fail())?;
    let cross = |t: &[usize]| (pool[t[1]].0 - pool[t[0]].0) * (pool[t[2]].1 - pool[t[0]].1) - (pool[t[1]].1 - pool[t[0]].1) * (pool[t[2]].0 - pool[t[0]].0);
    let area: f64 = idx.chunks(3).map(|t| cross(t).abs() / 2.0).sum();
    let ring_area = |r: &Vec<P>| (0..r.len()).map(|i| r[i].0 * r[(i + 1) % r.len()].1 - r[(i + 1) % r.len()].0 * r[i].1).sum::<f64>().abs() / 2.0;
    let want = rings.first().map_or(0.0, ring_area) - rings.iter().skip(1).map(ring_area).sum::<f64>();
    if (area - want).abs() > 1e-6 * want.abs().max(1.0) {
        return Err(fail());
    }
    Ok(idx.chunks(3).map(|t| if cross(t) < 0.0 { [t[0], t[2], t[1]] } else { [t[0], t[1], t[2]] }).collect())
}
