//! The meshes of the 3D scene: the vehicle's wall surface and the cut sheets.

use std::sync::Arc;

/// One vertex of the wall surface: a node of a wall face as seen from one part, with the mean normal and the two wall scalars there.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct WallVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// Cp, |Cf|.
    pub values: [f32; 2],
}

/// One vertex of a cut sheet: a point of the sheet and the four scalars there ([`Scalar3`] order; the schlieren as log10).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SheetVertex {
    pub pos: [f32; 3],
    pub values: [f32; 4],
}

/// The wall surface of the vehicle: one vertex per `(node, part)`, two triangles per wall face.
#[derive(Debug, Default)]
pub struct WallMesh {
    pub vertices: Vec<WallVertex>,
    /// Three indices per triangle, counter-clockwise seen from the fluid; the triangles of the vehicle come first, those of
    /// `Part::Other` (the sting) after them.
    pub triangles: Vec<u32>,
    /// Indices (not triangles) of the vehicle's part of `triangles`.
    pub body_indices: u32,
    /// The wall face (index into `Field3::walls`) of each triangle.
    pub face_of: Vec<u32>,
}

/// A cut sheet: a layer of cells drawn on the mid-surface of its two node layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    /// Cell layer `k` around the axis: the meridian sheet.
    Meridian(usize),
    /// Cell layer `i` along the axis: the cross-flow sheet.
    Cross(usize),
}

/// The vertices and triangles of a [`Sheet`].
#[derive(Debug, Default)]
pub struct SheetMesh {
    /// Changes with every mesh built: the GPU side uploads a mesh when it sees a new one.
    pub id: u64,
    pub vertices: Vec<SheetVertex>,
    /// Three indices per triangle, flow cells only.
    pub triangles: Vec<u32>,
    /// The cell `(i, j, k)` index of each triangle (two per cell).
    pub cell_of: Vec<u32>,
}

/// Which copies of the solved domain a sheet is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileSel {
    /// Only the tile with this index.
    One(u32),
    /// Every tile.
    All,
}

/// A sheet mesh and where it is drawn.
#[derive(Clone, Debug)]
pub struct SheetDraw {
    pub mesh: Arc<SheetMesh>,
    pub tiles: TileSel,
}
