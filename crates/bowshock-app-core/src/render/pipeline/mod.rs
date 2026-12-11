//! GPU side of the viewport: a 4x MSAA body pass (environment, mesh, dynamic geometry) into an offscreen texture, composited
//! premultiplied onto the target, which already holds the canvas sheet and must never be cleared.

mod create;
mod frame;
mod readback;
mod resources;
#[cfg(test)]
mod tests;

use iced::wgpu;

/// The composite pass's shader: a fullscreen triangle that blends an offscreen colour texture onto the target. The CFD flow view
/// composites its own offscreen pass with it too.
pub const BLIT_WGSL: &str = include_str!("../blit.wgsl");

const SAMPLES: u32 = 4;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Least size of a dynamic geometry buffer, bytes (growth doubles from here).
const DYNAMIC_MIN_BYTES: u64 = 16 * 1024;

/// The per-frame uniforms (group 0): camera, light, view mode and colours, shared by every instance.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uniforms {
    pub view_proj: [[f32; 4]; 4],
    pub light_dir: [f32; 4],
    /// Eye position; `w` is 1 for a perspective view and 0 when orthographic.
    pub eye: [f32; 4],
    pub view_dir: [f32; 4],
    /// View mode (0 solid, 1 cutaway, 2 X-ray, 3 exploded), reveal, explosion 0 to 1.
    pub params: [f32; 4],
    /// Cut wedge: centre direction xy, cosine of half the span, enabled.
    pub cut: [f32; 4],
    /// Logical px per metre (the pipeline multiplies by the device pixel ratio), device pixel ratio.
    pub screen: [f32; 4],
    /// Body, fin, accent, structure, aero, propulsion, recovery, avionics, cut-face, cut-interior, bg-000, ink (linear).
    pub colors: [[f32; 4]; 12],
    /// The environment's view rays (see `environment.wgsl`): screen right in world space, `w` the view's half-width (the tangent
    /// of the half angle in perspective, metres when orthographic).
    pub sky_right: [f32; 4],
    /// Screen up in world space, `w` the view's half-height like `sky_right`'s.
    pub sky_up: [f32; 4],
    /// The environment: drawn (1) or not (0); its colours converted to linear (1) or drawn as written (0) like the packed theme
    /// colours; the `z` of the ground in the environment's frame (world `-Z` is up); unused.
    pub sky: [f32; 4],
    /// Where the scene's coordinates are measured from in the environment's frame ([`super::scene::Environment::origin`]): the
    /// replay draws about the rocket it follows so single-precision coordinates stay fine; zero in Build. `w` unused.
    pub origin: [f32; 4],
    /// The ground's satellite imagery ([`super::scene::GroundImagery`]): half the side of its finest level (m), how many levels (0: none),
    /// the width ratio between levels; and the radius (m) of the terrain mesh over the ground (0: none).
    pub imagery: [f32; 4],
    /// The imagery's extra finest level ([`super::scene::GroundImagery::focus`]): its centre east and north (m) and half side (m);
    /// the half side is 0 when there is none.
    pub focus: [f32; 4],
}

/// The uniforms of one drawing of the mesh (group 0 binding is the frame; this is group 1, bound at a dynamic offset per instance).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct InstanceUniforms {
    /// Mesh to world (column-major): identity in Build, a body's flight pose in the Simulate replay.
    pub model: [[f32; 4]; 4],
    /// The airframe parts drawn, first and last index in the drawn stack ([`GpuVertex::owner`](super::solids::GpuVertex::owner));
    /// fragments of other parts are discarded; `z`, `w` unused.
    pub parts: [f32; 4],
    /// Colour mixed over the shaded surface (in the shader's colour space), `w` the mix (0 = no tint).
    pub tint: [f32; 4],
}

/// Size of one [`InstanceUniforms`] as the shader sees it (and the bound range at each dynamic offset).
const INSTANCE_SIZE: u64 = std::mem::size_of::<InstanceUniforms>() as u64;

/// Byte distance between consecutive instances in the instance buffer: [`InstanceUniforms`] rounded up to the device's
/// `min_uniform_buffer_offset_alignment` (dynamic offsets must be multiples of it).
fn instance_stride(alignment: u32) -> u64 {
    INSTANCE_SIZE.next_multiple_of(u64::from(alignment.max(1)))
}

/// `instances` laid out `stride` bytes apart (zero padding between them), ready for the instance buffer; at least one stride
/// long so the buffer is never empty.
fn pack_instances(instances: &[InstanceUniforms], stride: u64) -> Vec<u8> {
    let stride = stride as usize;
    let mut bytes = vec![0u8; stride * instances.len().max(1)];
    for (chunk, instance) in bytes.chunks_mut(stride).zip(instances) {
        chunk[..INSTANCE_SIZE as usize].copy_from_slice(bytemuck::bytes_of(instance));
    }
    bytes
}

/// A uniform buffer holding packed instances and its bind group (binding 0 at a dynamic offset).
struct InstanceBuffer {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// How many instances fit.
    capacity: usize,
}

/// Which parts of the mesh to draw this frame.
#[derive(Debug, Clone, Copy)]
pub struct DrawPlan {
    /// Draw the cutaway cap faces.
    pub caps: bool,
    /// The airframe is translucent (X-ray, auto-reveal): no depth writes.
    pub translucent: bool,
    /// Draw the procedural environment (ground, sky, clouds) behind the mesh.
    pub environment: bool,
}

struct Offscreen {
    size: (u32, u32),
    msaa_view: wgpu::TextureView,
    resolve: wgpu::Texture,
    resolve_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    blit_group: wgpu::BindGroup,
}

/// The ground imagery on the GPU: a 2D array texture (one layer per level, with mipmaps) and its bind group (the environment pass's
/// group 1). A blank 1 × 1 texture until a scene brings imagery.
struct ImageryTexture {
    /// The [`GroundImagery::id`](super::scene::GroundImagery::id) it holds (`None`: the blank texture).
    id: Option<u64>,
    /// The revision of each layer as uploaded.
    revisions: Vec<u64>,
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
}

/// A vertex of the terrain mesh: metres east, north and up from the pad, and the surface's unit normal (east, north, up).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct TerrainVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}

/// The terrain mesh on the GPU.
struct TerrainMesh {
    /// The [`Terrain::id`](bowshock_sim::terrain::Terrain::id) it was built from.
    id: u64,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

pub struct Pipeline {
    format: wgpu::TextureFormat,
    body: wgpu::RenderPipeline,
    translucent: wgpu::RenderPipeline,
    caps: wgpu::RenderPipeline,
    /// The full-screen environment pass (drawn first, writing the ground's depth).
    environment: wgpu::RenderPipeline,
    /// The dynamic geometry's lit, double-sided triangles (drawn last, writing depth).
    dynamic: wgpu::RenderPipeline,
    blit: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    uniform_group: wgpu::BindGroup,
    uniform_layout: wgpu::BindGroupLayout,
    instance_layout: wgpu::BindGroupLayout,
    /// The instances of the last prepared frame, grown as needed.
    instances: InstanceBuffer,
    /// How many instances the last prepared frame draws.
    instance_count: u32,
    /// See [`instance_stride`].
    stride: u64,
    blit_layout: wgpu::BindGroupLayout,
    vertices: Option<(u64, wgpu::Buffer)>,
    /// The dynamic geometry's vertices and indices, grown as needed and rewritten every frame.
    dynamic_vertices: Option<wgpu::Buffer>,
    dynamic_indices: Option<wgpu::Buffer>,
    /// How many dynamic indices the last prepared frame draws (0 = none).
    dynamic_count: u32,
    ranges: [std::ops::Range<u32>; 3],
    plan: DrawPlan,
    offscreen: Option<Offscreen>,
    /// Widget bounds in physical pixels: x, y, width, height.
    viewport: [f32; 4],
    /// Layout of the ground imagery's bind group: the texture array (binding 1) and its sampler (binding 2).
    imagery_layout: wgpu::BindGroupLayout,
    imagery_sampler: wgpu::Sampler,
    imagery: ImageryTexture,
    /// The terrain's triangles, drawn after the environment (writing depth, so the mesh sorts against them).
    terrain_pipeline: wgpu::RenderPipeline,
    /// The terrain mesh, once a scene brought terrain.
    terrain: Option<TerrainMesh>,
    /// The last prepared frame draws the terrain.
    terrain_on: bool,
}
