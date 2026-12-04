//! The ground's shape round the pad, for flights that land on real terrain (see [`crate::SimInput::terrain`]).
//!
//! The terrain is a **polar heightfield** centred on the pad: rings of [`Terrain::SEGMENTS`] points at radii growing by the
//! same factor from ring to ring ([`Terrain::INNER`] metres for the first), so the points are about as far apart round a ring as
//! from one ring to the next and the detail falls off with distance from the pad (centimetres beside it, about 37 m at 3 km,
//! a few hundred metres tens of kilometres out). Between the points the ground is made of flat triangles: each quad of two
//! neighbouring rings and segments split along its diagonal from the inner ring's first corner to the outer ring's second, and
//! a fan from the pad to the first ring. A renderer that draws those same triangles (the Simulate replay does) shows exactly the
//! ground the flight landed on.
//!
//! Heights are metres above the pad's ground (the pad is at 0), in the launch's local frame: `x` east, `y` north. They fade
//! to 0 over the outer tenth of the radius and are 0 beyond it, so the terrain meets a flat plain at the pad's level. Every
//! height lookup is a pure function of the stored heights: flights over the same terrain are the same flight.

use std::f64::consts::TAU;
use std::sync::atomic::{AtomicU64, Ordering};

/// The ground round the pad as a polar heightfield (see the [module](self)).
#[derive(Clone)]
pub struct Terrain {
    /// Identifies this terrain (every built terrain has its own): what a renderer or a cache keys on.
    id: u64,
    /// Height of the pad's ground above sea level (m), from the same elevation data.
    base: f64,
    /// Rings of points.
    rings: usize,
    /// Heights above the pad (m), ring by ring from the innermost, [`Terrain::SEGMENTS`] per ring counterclockwise from east.
    heights: Vec<f32>,
}

impl PartialEq for Terrain {
    /// The same terrain: built once, so its identity says it all.
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl std::fmt::Debug for Terrain {
    /// Its identity, base and size, not its hundreds of thousands of heights.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Terrain").field("id", &self.id).field("base", &self.base).field("rings", &self.rings).finish_non_exhaustive()
    }
}

/// Share of the radius over which the heights fade to the pad's level at the edge.
const EDGE_FADE: f64 = 0.1;

impl Terrain {
    /// Points round each ring.
    pub const SEGMENTS: usize = 512;
    /// Radius of the innermost ring (m).
    pub const INNER: f64 = 2.0;

    /// The factor from one ring's radius to the next: the points round a ring are as far apart as the rings.
    fn ratio() -> f64 {
        1.0 + TAU / Self::SEGMENTS as f64
    }

    /// The terrain out to `radius` metres from the pad whose ground stands `height(east, north)` metres above the pad's (0 at the
    /// pad), on a pad `base` metres above sea level: the heights sampled at the rings' points, faded to 0 at the edge.
    pub fn sampled(base: f64, radius: f64, height: impl Fn(f64, f64) -> f64) -> Terrain {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let rings = ((radius.max(Self::INNER * 2.0) / Self::INNER).ln() / Self::ratio().ln()).floor() as usize + 1;
        let outer = Self::ring_radius(rings - 1);
        let mut heights = Vec::with_capacity(rings * Self::SEGMENTS);
        for i in 0..rings {
            let r = Self::ring_radius(i);
            let fade = 1.0 - smoothstep((1.0 - EDGE_FADE) * outer, outer, r);
            for j in 0..Self::SEGMENTS {
                let [e, n] = Self::point(i, j);
                heights.push((height(e, n) * fade) as f32);
            }
        }
        Terrain { id: NEXT.fetch_add(1, Ordering::Relaxed), base, rings, heights }
    }

    /// This terrain's identity.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Height of the pad's ground above sea level (m).
    pub fn base(&self) -> f64 {
        self.base
    }

    /// How many rings of points there are.
    pub fn rings(&self) -> usize {
        self.rings
    }

    /// How far out (m) the terrain reaches: its outermost ring; flat beyond.
    pub fn radius(&self) -> f64 {
        Self::ring_radius(self.rings - 1)
    }

    /// Radius (m) of ring `i`.
    pub fn ring_radius(i: usize) -> f64 {
        Self::INNER * Self::ratio().powi(i as i32)
    }

    /// Where point `j` of ring `i` lies: metres east and north of the pad.
    pub fn point(i: usize, j: usize) -> [f64; 2] {
        let (r, a) = (Self::ring_radius(i), TAU * j as f64 / Self::SEGMENTS as f64);
        [r * a.cos(), r * a.sin()]
    }

    /// The height of point `j` of ring `i` above the pad (m).
    pub fn point_height(&self, i: usize, j: usize) -> f32 {
        self.heights[i * Self::SEGMENTS + j % Self::SEGMENTS]
    }

    /// The ground's height above the pad (m) at `east`, `north` metres from it: on the triangle of points under it, 0 beyond the
    /// outermost ring.
    pub fn height(&self, east: f64, north: f64) -> f64 {
        let r = east.hypot(north);
        if r >= self.radius() {
            return 0.0;
        }
        let seg = Self::SEGMENTS;
        let j = ((north.atan2(east).rem_euclid(TAU) / TAU * seg as f64).floor() as usize).min(seg - 1);
        let j1 = (j + 1) % seg;
        let at = |i: usize, j: usize| {
            let [x, y] = Self::point(i, j);
            [x, y, f64::from(self.point_height(i, j))]
        };
        if r < Self::INNER {
            return planar([0.0, 0.0, 0.0], at(0, j), at(0, j1), east, north);
        }
        let i = (((r / Self::INNER).ln() / Self::ratio().ln()).floor() as usize).min(self.rings - 2);
        let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j1), at(i, j1));
        // The quad's two triangles meet on its diagonal a-c: the point is in a-b-c when it lies on b's side of it.
        let side = |p: [f64; 3]| (c[0] - a[0]) * (p[1] - a[1]) - (c[1] - a[1]) * (p[0] - a[0]);
        let here = (c[0] - a[0]) * (north - a[1]) - (c[1] - a[1]) * (east - a[0]);
        if here * side(b) >= 0.0 {
            planar(a, b, c, east, north)
        } else {
            planar(a, c, d, east, north)
        }
    }
}

/// The height at `x`, `y` of the plane through the points `a`, `b`, `c` (`[x, y, height]`); `a`'s height when they are in line.
fn planar(a: [f64; 3], b: [f64; 3], c: [f64; 3], x: f64, y: f64) -> f64 {
    let det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
    if det.abs() < 1e-12 {
        return a[2];
    }
    let u = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / det;
    let v = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / det;
    a[2] + u * (b[2] - a[2]) + v * (c[2] - a[2])
}

/// 0 below `a`, 1 above `b`, smooth between.
fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plane_is_reproduced_exactly_and_the_pad_is_at_zero() {
        let slope = |e: f64, n: f64| 0.1 * e - 0.05 * n;
        let t = Terrain::sampled(100.0, 20_000.0, slope);
        assert_eq!(t.base(), 100.0);
        assert!(t.radius() <= 20_000.0 && t.radius() > 19_000.0);
        assert_eq!(t.height(0.0, 0.0), 0.0);
        // Flat triangles reproduce a plane wherever the heights are not faded (f32 heights: a millimetre or so).
        for &(e, n) in &[(1.0, 0.5), (-1.5, 0.2), (30.0, -40.0), (-850.0, 2_300.0), (5_000.0, 7_000.0), (0.0, -12_000.0)] {
            let h = t.height(e, n);
            assert!((h - slope(e, n)).abs() < 2e-3 * (1.0 + slope(e, n).abs()), "{e} {n}: {h} vs {}", slope(e, n));
        }
        // Faded at the edge, flat beyond.
        assert!(t.height(0.0, 0.995 * t.radius()).abs() < 0.05 * slope(0.0, t.radius()).abs());
        assert_eq!(t.height(25_000.0, 0.0), 0.0);
    }

    #[test]
    fn heights_are_continuous_across_the_triangles_and_the_same_every_time() {
        let bumpy = |e: f64, n: f64| 30.0 * (e / 700.0).sin() * (n / 400.0).cos();
        let (a, b) = (Terrain::sampled(0.0, 5_000.0, bumpy), Terrain::sampled(0.0, 5_000.0, bumpy));
        assert_ne!(a, b, "each built terrain is its own");
        let mut last = a.height(10.0, 0.0);
        // A slow walk round a circle and out along a spiral never jumps.
        for k in 1..20_000 {
            let s = k as f64 / 20_000.0;
            let (r, th) = (10.0 + 4_000.0 * s, 12.0 * s);
            let h = a.height(r * th.cos(), r * th.sin());
            assert!((h - last).abs() < 2.0, "jump at {r} m: {last} -> {h}");
            assert_eq!(h, b.height(r * th.cos(), r * th.sin()));
            last = h;
        }
        // At a point the height is the point's own.
        assert!((a.height(Terrain::point(40, 7)[0], Terrain::point(40, 7)[1]) - f64::from(a.point_height(40, 7))).abs() < 1e-6);
    }
}
