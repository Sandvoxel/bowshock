//! Tests of the model mesh.

mod basic;
mod bores;
mod carried;
mod exploded;
mod internals;

use super::exploded::{exploded_rows, ExplodedItem};
use super::*;
use crate::render::scene::{HOVERED, NORMAL, SELECTED};
use crate::render::solids::{LAYER_CAP, LAYER_FILL, LAYER_INTERNAL, LAYER_RADIAL, LAYER_SHELL, LAYER_SKIN};
use bowshock_model::{Bulkhead, Face, Hardware, Hole, NoseShape, PartKind, RadialKind};
use glam::Vec2;
use std::f32::consts::FRAC_PI_2;

fn nose() -> PartKind {
    PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }
}

fn tube() -> PartKind {
    PartKind::BodyTube { length: 0.5, diameter: 0.1 }
}

fn shell(mesh: &Mesh) -> &[GpuVertex] {
    &mesh.vertices[mesh.outer.start as usize..mesh.outer.end as usize]
}
