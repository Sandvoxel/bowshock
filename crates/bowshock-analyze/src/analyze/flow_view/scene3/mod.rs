//! A [`Field3`] made ready to draw as a 3D scene: colour ranges, the wall mesh and the cut sheets, built once per picture ([`super::gpu3`] draws them).
//! Vertices stay in the solver's frame (`x` downstream from the nose); the shader applies the symmetry tile, then [`world`]: `+Z` along the rocket, `+Y` the lee side.

mod build;
mod mesh;
mod scalar;
#[cfg(test)]
pub(super) mod tests;
mod window;

pub use mesh::{Sheet, SheetDraw, SheetVertex, TileSel, WallVertex};
pub use scalar::{Scalar3, WallScalar};
pub use window::{Extent, Window};

use bowshock_cfd::{Field3, Tile};
use build::{bounds_of, cell_values, cross_sheet, meridian_sheet, scalar_ranges, wall_mesh, wall_ranges_of};
use mesh::{SheetMesh, WallMesh};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// The viewport's world frame of the solver point `p`: `(y, z, x)`.
pub fn world(p: [f32; 3]) -> [f32; 3] {
    [p[1], p[2], p[0]]
}

/// The `(tile, layer)` pairs that put cell layers on the whole plane through the axis containing layer `k`: the layer itself (tile 0) and the one opposite it, in the solved
/// range or in another tile (the half domain's windward side `theta + pi`, or a copy of a sector under the symmetry).
pub fn plane_through(f: &Field3, tiles: &[Tile], k: usize) -> [(usize, usize); 2] {
    let azimuth = |t: &Tile, layer: usize| {
        let th = f.theta_of_layer(layer);
        let q = t.apply([0.0, th.sin(), th.cos()]);
        q[1].atan2(q[2])
    };
    let own = azimuth(&tiles[0], k);
    let target = own + std::f32::consts::PI;
    let dist = |a: f32| {
        let d = (a - target).rem_euclid(std::f32::consts::TAU);
        d.min(std::f32::consts::TAU - d)
    };
    let mut best = (f32::INFINITY, 0usize, k);
    for (ti, t) in tiles.iter().enumerate() {
        for layer in 0..f.nk {
            let d = dist(azimuth(t, layer));
            if d < best.0 {
                best = (d, ti, layer);
            }
        }
    }
    [(0, k), (best.1, best.2)]
}

/// A 3D field ready to draw.
#[derive(Debug)]
pub struct Prepared3 {
    /// Changes with every picture: the GPU side uploads a picture's wall mesh when it sees a new one.
    pub id: u64,
    /// The field.
    pub field: Arc<Field3>,
    /// The copies of the solved domain that make the whole flow.
    pub tiles: Vec<Tile>,
    /// The colour range of each [`Scalar3`]: Mach from 0, Cp symmetric about 0, the schlieren in log10 over `SCHLIEREN_DECADES`,
    /// the eddy ratio from 0.
    pub ranges: [(f32, f32); 4],
    /// The colour range of each [`WallScalar`]: Cp symmetric about 0, |Cf| from 0.
    pub wall_ranges: [(f32, f32); 2],
    /// The wall surface.
    pub walls: WallMesh,
    /// The box of the vehicle over all tiles in the world frame (`min`, `max`); the whole grid for a field without wall faces.
    pub bounds: ([f32; 3], [f32; 3]),
    /// The part of the grid the cut sheets show.
    pub window: Window,
    /// The axial position of the middle of each cell layer `i` (the stations a cross-flow sheet can be put at), ascending.
    pub stations: Vec<f32>,
}

impl Prepared3 {
    /// Derives everything the scene draws from `field`.
    pub fn new(field: Arc<Field3>) -> Prepared3 {
        let f = &*field;
        let tiles = f.symmetry.tiles();
        let ranges = scalar_ranges(f);
        let walls = wall_mesh(f);
        let wall_ranges = wall_ranges_of(f);
        let bounds = bounds_of(f, &tiles);
        let window = Window::around(bounds);
        let stations = (0..f.ni).map(|i| 0.5 * (f.node(i, f.nj / 2, 0)[0] + f.node(i + 1, f.nj / 2, 0)[0])).collect();
        Prepared3 { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), field, tiles, ranges, wall_ranges, walls, bounds, window, stations }
    }

    /// The four scalars of cell `(i, j, k)` (NaN in a solid cell): Mach, Cp, log10 of the density gradient, eddy ratio.
    pub fn cell_values(&self, i: usize, j: usize, k: usize) -> [f32; 4] {
        cell_values(&self.field, i, j, k)
    }

    /// The vertices and triangles of `sheet`.
    pub fn sheet(&self, sheet: Sheet, window: Window) -> SheetMesh {
        let f = &*self.field;
        match sheet {
            Sheet::Meridian(k) => meridian_sheet(f, k.min(f.nk - 1), window),
            Sheet::Cross(i) => cross_sheet(f, i.min(f.ni - 1), window),
        }
    }

    /// The window of `extent` around the vehicle (the whole grid for [`Extent::Far`]).
    pub fn window_of(&self, extent: Extent) -> Window {
        match extent {
            Extent::Near => self.window,
            Extent::Wide => self.window.scaled(2.5, self.bounds),
            Extent::Far => Window::everything(&self.field),
        }
    }

    /// What to draw for `sheet`: a meridian sheet is the whole plane through the axis (the layer and the one opposite, found through the symmetry tiles) or, `tiled`, the layer
    /// in every copy of the domain; a cross-flow sheet is the disc: the layer in every copy.
    pub fn sheet_draws(&self, sheet: Sheet, window: Window, tiled: bool) -> Vec<SheetDraw> {
        let f = &*self.field;
        match sheet {
            Sheet::Cross(i) => vec![SheetDraw { mesh: Arc::new(self.sheet(Sheet::Cross(i), window)), tiles: TileSel::All }],
            Sheet::Meridian(k) if tiled => vec![SheetDraw { mesh: Arc::new(self.sheet(Sheet::Meridian(k), window)), tiles: TileSel::All }],
            Sheet::Meridian(k) => {
                let k = k.min(f.nk - 1);
                let [(t0, l0), (t1, l1)] = plane_through(f, &self.tiles, k);
                let first = Arc::new(self.sheet(Sheet::Meridian(l0), window));
                let second = if l1 == l0 { first.clone() } else { Arc::new(self.sheet(Sheet::Meridian(l1), window)) };
                vec![SheetDraw { mesh: first, tiles: TileSel::One(t0 as u32) }, SheetDraw { mesh: second, tiles: TileSel::One(t1 as u32) }]
            }
        }
    }
}

/// Decodes a fixture written by `field3_dump` (CBOR, raw deflate).
#[cfg(any(feature = "cfd", test))]
pub fn decode_fixture(bytes: &[u8]) -> Result<Field3, String> {
    use std::io::Read;
    let mut cbor = Vec::new();
    flate2::read::DeflateDecoder::new(bytes).read_to_end(&mut cbor).map_err(|e| format!("not a deflated flow field: {e}"))?;
    ciborium::from_reader(cbor.as_slice()).map_err(|e| format!("not a flow field: {e}"))
}
