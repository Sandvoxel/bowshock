//! The exploded view's side rows: where each internal part and loaded motor stands below the rocket.

use bowshock_model::PartId;

/// One item of the exploded view's side rows: an internal part or a loaded motor, as the layout sees it.
#[derive(Debug, Clone, Copy)]
pub(super) struct ExplodedItem {
    /// The part's id (a motor carries its mount's id).
    pub id: PartId,
    /// Whether this is the loaded motor of mount `id` rather than the part itself.
    pub motor: bool,
    /// The airframe part it sits in; only items of one parent nest.
    pub parent: PartId,
    /// Axial span in rocket coordinates, including the parent's own exploded shift.
    pub z0: f32,
    pub z1: f32,
    pub r_out: f32,
    /// Bore radius (0 for solids).
    pub r_in: f32,
}

/// Axial clearance (metres) kept between neighbours on one sub-row.
const ROW_Z_GAP: f32 = 0.008;
/// Tolerance when asking whether a part fits in another's bore.
const NEST_TOL: f32 = 1e-6;
/// The lateral offset `y` (negative = below the rocket) of each item, in the order given: items are banded by nesting depth (the
/// shallowest nearest the rocket) and packed first-fit by `z0` into sub-rows of axially disjoint items, stacked outwards from `rmax + 30 mm`.
pub(super) fn exploded_rows(items: &[ExplodedItem], rmax: f32) -> Vec<f32> {
    let n = items.len();
    let overlap = |a: &ExplodedItem, b: &ExplodedItem| a.z0 < b.z1 && b.z0 < a.z1;
    let contains =
        |a: &ExplodedItem, b: &ExplodedItem| a.parent == b.parent && a.r_in > 0.0 && b.r_out < a.r_out && b.r_out <= a.r_in + NEST_TOL && overlap(a, b);
    // Containers are strictly wider, so visiting widest first sees every container before what it holds.
    let mut by_width: Vec<usize> = (0..n).collect();
    by_width.sort_by(|&a, &b| items[b].r_out.total_cmp(&items[a].r_out).then(a.cmp(&b)));
    let mut depth = vec![0usize; n];
    for (k, &b) in by_width.iter().enumerate() {
        depth[b] = by_width[..k].iter().filter(|&&a| contains(&items[a], &items[b])).map(|&a| depth[a] + 1).max().unwrap_or(0);
    }

    let mut rows: Vec<Vec<usize>> = Vec::new();
    for d in 0..=depth.iter().copied().max().unwrap_or(0) {
        let mut band: Vec<usize> = (0..n).filter(|&i| depth[i] == d).collect();
        band.sort_by(|&a, &b| items[a].z0.total_cmp(&items[b].z0).then(items[a].id.cmp(&items[b].id)).then(items[a].motor.cmp(&items[b].motor)));
        let first = rows.len();
        for i in band {
            let it = &items[i];
            let fits = |row: &Vec<usize>| row.iter().all(|&j| it.z0 >= items[j].z1 + ROW_Z_GAP || items[j].z0 >= it.z1 + ROW_Z_GAP);
            match rows[first..].iter().position(fits) {
                Some(r) => rows[first + r].push(i),
                None => rows.push(vec![i]),
            }
        }
    }

    let gap = (0.25 * rmax).max(0.012);
    let mut edge = rmax + 0.03;
    let mut y = vec![0.0; n];
    for row in &rows {
        let height = row.iter().map(|&i| 2.0 * items[i].r_out).fold(0.0f32, f32::max);
        for &i in row {
            y[i] = -(edge + height / 2.0);
        }
        edge += height + gap;
    }
    y
}
