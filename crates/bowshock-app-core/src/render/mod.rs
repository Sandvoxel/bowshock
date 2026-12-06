//! The 3D renderer the Build viewport and the Simulate replay share: the shaded model's mesh, the scene a wgpu `shader` widget
//! draws (ground, sky, dynamic geometry), the GPU pipeline behind it and the image export. The screens own what is drawn and how
//! it is steered; this is how it is drawn.

pub mod capture;
pub mod dynamic;
pub mod held;
pub mod mesh;
pub mod pipeline;
pub mod pods;
pub mod radial;
pub mod scene;
pub mod solids;
