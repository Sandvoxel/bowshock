//! Canopy meshes in the canopy's frame: a dome for a parachute, a strip for a streamer.

use glam::DVec3;

use super::{BAG_SHARE, DOME_ANGLE, FABRIC_DENSITY, LINE_SEGMENTS, NORMAL_CD};
use crate::simulate::rig;

/// A canopy's cloth and lines, in the canopy's frame: the confluence at the origin, `+z` towards the apex (a streamer's tail).
#[derive(Debug, Clone)]
pub(super) struct CanopyMesh {
    /// Rest (inflated) vertex positions; a dome's apex first.
    pub(super) rest: Vec<DVec3>,
    /// Fabric edges: vertices and rest length.
    pub(super) edges: Vec<(u32, u32, f64)>,
    /// Triangles, wound so their normals point out of the canopy.
    pub(super) indices: Vec<u32>,
    /// By triangle: its rest area (m^2).
    pub(super) areas: Vec<f64>,
    /// By line: the vertex it is tied to.
    pub(super) lines: Vec<u32>,
    /// By line: its length (m).
    pub(super) line_lengths: Vec<f64>,
    /// Segments of each line.
    pub(super) line_segments: usize,
    /// By vertex: the shortest path (m) from the confluence through the lines and fabric at rest.
    pub(super) reach: Vec<f64>,
    /// Mass of each vertex (kg).
    pub(super) mass: f64,
    /// By vertex: isotropic drag area (m^2).
    pub(super) iso: Vec<f64>,
    /// Inflation pressure as a share of the dynamic pressure, at full inflation.
    pub(super) pressure: f64,
    /// The vertices tethered to the confluence (long-range attachments): those whose rest path to it is straight enough to
    /// bind, a dome's apex and the meridians under its lines, every vertex of a streamer.
    pub(super) spine: Vec<u32>,
}

/// The mesh of `canopy`: a dome for a parachute, a strip for a streamer.
pub(super) fn canopy_mesh(canopy: &rig::Canopy) -> CanopyMesh {
    match canopy.streamer {
        Some(length) => streamer_mesh(canopy.diameter.max(0.01), length.max(0.05), canopy.cd_area),
        None => dome_mesh(canopy.diameter.max(0.05), canopy.lines, canopy.line_length, canopy.cd_area),
    }
}

/// A parachute of flat `diameter` with `lines` shroud lines of `line_length` and drag area `cd_area`: a spherical cap whose
/// meridians are half the flat diameter long, its skirt at [`DOME_ANGLE`], in gores a whole number per line.
fn dome_mesh(diameter: f64, lines: u32, line_length: f64, cd_area: f64) -> CanopyMesh {
    let lines = (lines as usize).clamp(3, 16);
    let per_line = (18 / lines).max(1);
    let gores = lines * per_line;
    let rings = if diameter >= 0.6 { 6 } else { 4 };
    let radius = diameter / 2.0 / DOME_ANGLE;
    let mouth = radius * DOME_ANGLE.sin();
    let line_length = if line_length > 0.0 { line_length } else { diameter };
    let depth = (line_length * line_length - mouth * mouth).max(0.0).sqrt();
    let vertex = |ring: usize, gore: usize| (1 + (ring - 1) * gores + gore % gores) as u32;
    let mut rest = vec![DVec3::new(0.0, 0.0, depth + radius * (1.0 - DOME_ANGLE.cos()))];
    for ring in 1..=rings {
        let theta = DOME_ANGLE * ring as f64 / rings as f64;
        for gore in 0..gores {
            let phi = std::f64::consts::TAU * gore as f64 / gores as f64;
            let r = radius * theta.sin();
            rest.push(DVec3::new(r * phi.cos(), r * phi.sin(), depth + radius * (theta.cos() - DOME_ANGLE.cos())));
        }
    }
    let mut pairs = Vec::new();
    let mut indices = Vec::new();
    for gore in 0..gores {
        pairs.push((0, vertex(1, gore)));
        indices.extend([0, vertex(1, gore), vertex(1, gore + 1)]);
        for ring in 1..=rings {
            pairs.push((vertex(ring, gore), vertex(ring, gore + 1)));
            if ring < rings {
                let (a, b, c, d) = (vertex(ring, gore), vertex(ring, gore + 1), vertex(ring + 1, gore), vertex(ring + 1, gore + 1));
                pairs.extend([(a, c), (a, d), (b, c)]);
                indices.extend([a, c, d, a, d, b]);
            }
        }
    }
    let tied: Vec<u32> = (0..lines).map(|l| vertex(rings, l * per_line)).collect();
    let line_lengths = vec![line_length; lines];
    let flat = std::f64::consts::PI * diameter * diameter / 4.0;
    // Axial force of the full dome in a flow along `-z`, per unit dynamic pressure: normal force and pressure.
    let (mut normal, mut pressure) = (0.0, 0.0);
    for t in indices.as_chunks::<3>().0 {
        let cross = (rest[t[1] as usize] - rest[t[0] as usize]).cross(rest[t[2] as usize] - rest[t[0] as usize]);
        let (area, nz) = (cross.length() / 2.0, cross.normalize_or_zero().z);
        normal += area * nz.abs().powi(3);
        pressure += area * nz;
    }
    let pressure = if pressure > 0.0 { ((cd_area - NORMAL_CD * normal).max(0.0) / pressure).min(4.0) } else { 0.0 };
    let mut mesh = assemble(rest, pairs, indices, tied, line_lengths, LINE_SEGMENTS, FABRIC_DENSITY * flat, cd_area * BAG_SHARE, pressure);
    mesh.spine = std::iter::once(0).chain((1..=rings).flat_map(|ring| (0..lines).map(move |l| vertex(ring, l * per_line)))).collect();
    mesh
}

/// A streamer `width` wide and `length` long of drag area `cd_area`: a strip tied by its leading edge, its drag all bag drag.
fn streamer_mesh(width: f64, length: f64, cd_area: f64) -> CanopyMesh {
    let (along, across) = (10, 3);
    let lead = width;
    let vertex = |i: usize, j: usize| (i * across + j) as u32;
    let mut rest = Vec::new();
    for i in 0..along {
        for j in 0..across {
            let x = (j as f64 / (across - 1) as f64 - 0.5) * width;
            rest.push(DVec3::new(x, 0.0, lead + length * i as f64 / (along - 1) as f64));
        }
    }
    let mut pairs = Vec::new();
    let mut indices = Vec::new();
    for i in 0..along {
        for j in 0..across {
            if j + 1 < across {
                pairs.push((vertex(i, j), vertex(i, j + 1)));
            }
            if i + 1 < along {
                pairs.push((vertex(i, j), vertex(i + 1, j)));
                if j + 1 < across {
                    let (a, b, c, d) = (vertex(i, j), vertex(i, j + 1), vertex(i + 1, j), vertex(i + 1, j + 1));
                    pairs.extend([(a, d), (b, c)]);
                    indices.extend([a, c, d, a, d, b]);
                }
            }
        }
    }
    let tied: Vec<u32> = (0..across).map(|j| vertex(0, j)).collect();
    let line_lengths = tied.iter().map(|&v| rest[v as usize].length()).collect();
    assemble(rest, pairs, indices, tied, line_lengths, 1, FABRIC_DENSITY * width * length, cd_area, 0.0)
}

/// A canopy mesh of `rest` vertices, fabric edges `pairs`, triangles `indices` and lines of `line_lengths` (in `segments`) tied to
/// `tied`; the vertices share `mass` and isotropic drag area `iso` (more the farther from the confluence).
#[allow(clippy::too_many_arguments)]
fn assemble(
    rest: Vec<DVec3>,
    pairs: Vec<(u32, u32)>,
    indices: Vec<u32>,
    tied: Vec<u32>,
    line_lengths: Vec<f64>,
    segments: usize,
    mass: f64,
    iso: f64,
    pressure: f64,
) -> CanopyMesh {
    let edges: Vec<(u32, u32, f64)> = pairs.into_iter().map(|(a, b)| (a, b, rest[a as usize].distance(rest[b as usize]))).collect();
    // Shortest paths from the confluence: down each line, then across the fabric.
    let n = rest.len();
    let mut reach = vec![f64::INFINITY; n];
    for (&v, &l) in tied.iter().zip(&line_lengths) {
        reach[v as usize] = reach[v as usize].min(l);
    }
    let mut done = vec![false; n];
    while let Some(u) = (0..n).filter(|&i| !done[i] && reach[i].is_finite()).min_by(|&a, &b| reach[a].total_cmp(&reach[b])) {
        done[u] = true;
        for &(a, b, l) in &edges {
            let (a, b) = (a as usize, b as usize);
            if a == u && reach[u] + l < reach[b] {
                reach[b] = reach[u] + l;
            } else if b == u && reach[u] + l < reach[a] {
                reach[a] = reach[u] + l;
            }
        }
    }
    let total: f64 = reach.iter().filter(|r| r.is_finite()).sum::<f64>().max(1e-9);
    let iso = reach.iter().map(|r| if r.is_finite() { iso * r / total } else { 0.0 }).collect();
    let spine = (0..n as u32).collect();
    let areas = indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| (rest[t[1] as usize] - rest[t[0] as usize]).cross(rest[t[2] as usize] - rest[t[0] as usize]).length() / 2.0)
        .collect();
    CanopyMesh { mass: mass / n as f64, rest, edges, indices, areas, lines: tied, line_lengths, line_segments: segments, reach, iso, pressure, spine }
}
