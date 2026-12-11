//! Pieces, their cross-sections and their layout on the print bed.

use super::*;

/// The cross-section through the axis of a piece that is a solid of revolution, in the piece's print frame.
#[derive(Clone, Debug)]
pub struct Section {
    /// The closed loop of `(radius, height)` points of the material.
    pub profile: Vec<(f64, f64)>,
    /// The widest radius: the axis stands this far from the two sides of the piece's bounding box.
    pub radius: f64,
}

/// One part of the export: the file's name ends with `label` (nothing for a lone file) and `mesh` is in the print frame.
#[derive(Clone, Debug)]
pub struct Piece {
    pub label: String,
    pub mesh: Mesh,
    /// The cross-section, for a solid of revolution (a nose cone, a transition, a shoulder); `None` for a plate.
    pub section: Option<Section>,
}

/// The triangles that fill the closed `profile` of a [`Section`], each as three `(radius, height)` points, counter-clockwise.
pub fn section_triangles(profile: &[(f64, f64)]) -> Result<Vec<[(f64, f64); 3]>, String> {
    let ring = oriented(profile, true);
    if ring.len() < 3 {
        return Ok(Vec::new());
    }
    let tris = triangulate(std::slice::from_ref(&ring))?;
    Ok(tris.iter().map(|t| [ring[t[0]], ring[t[1]], ring[t[2]]]).collect())
}

/// Where the pieces sit on the print bed, millimetres: the lower left corner of each piece's bounding box and the size of what they
/// cover together.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub corners: Vec<(f64, f64)>,
    pub extent: (f64, f64),
}

/// Space left between the pieces on the bed, mm.
pub const PIECE_GAP: f64 = 10.0;

/// The pieces laid out on the bed. With a square `bed` of that side they stand in rows from its corner, a row ending where the
/// next piece would pass the bed's far edge; without one they stand in one row, centred on one another.
pub fn layout(pieces: &[Piece], bed: Option<f64>) -> Layout {
    let sizes: Vec<(f64, f64)> = pieces.iter().map(|p| p.mesh.bounds().map_or((0.0, 0.0), |(lo, hi)| (hi[0] - lo[0], hi[1] - lo[1]))).collect();
    let mut corners = Vec::with_capacity(pieces.len());
    let (mut x, mut y, mut row) = (0.0f64, 0.0f64, 0.0f64);
    let mut extent = (0.0f64, 0.0f64);
    match bed {
        Some(side) => {
            for &(w, d) in &sizes {
                if x > 0.0 && x + w > side {
                    x = 0.0;
                    y += row + PIECE_GAP;
                    row = 0.0;
                }
                corners.push((x, y));
                extent = (extent.0.max(x + w), extent.1.max(y + d));
                x += w + PIECE_GAP;
                row = row.max(d);
            }
        }
        None => {
            let deepest = sizes.iter().map(|s| s.1).fold(0.0, f64::max);
            for &(w, d) in &sizes {
                corners.push((x, (deepest - d) / 2.0));
                x += w + PIECE_GAP;
            }
            extent = ((x - PIECE_GAP).max(0.0), deepest);
        }
    }
    Layout { corners, extent }
}
