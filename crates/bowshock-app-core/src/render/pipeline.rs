//! GPU side of the viewport: a 4x MSAA body pass into an offscreen texture (the procedural environment first when the scene has
//! one, then the mesh, then the scene's dynamic geometry), then a premultiplied-alpha composite onto the target (which already
//! holds the canvas sheet and must never be cleared).

use std::num::NonZeroU64;

use bowshock_sim::terrain::Terrain;
use iced::wgpu::{self, util::DeviceExt};
use iced::widget::shader::{self, Viewport};
use iced::Rectangle;

use super::capture::Capture;
use super::dynamic::{DynVertex, DynamicGeometry};
use super::mesh::Mesh;
use super::scene::GroundImagery;
use super::solids::GpuVertex;

/// The composite pass's shader: a fullscreen triangle that blends an offscreen colour texture onto the target. The CFD flow view
/// composites its own offscreen pass with it too.
pub const BLIT_WGSL: &str = include_str!("blit.wgsl");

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
    /// The ground's satellite imagery ([`super::scene::GroundImagery`]): half the side of its finest level (m), how many levels
    /// (0: none), how many times wider each level is than the one inside it; and the radius (m) of the terrain mesh drawn over
    /// the environment's ground (0: none).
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
    /// The airframe parts drawn, first and last index in the drawn stack ([`GpuVertex::owner`]): fragments of the parts of others
    /// are discarded; `z`, `w` unused.
    pub parts: [f32; 4],
    /// Colour mixed over the shaded surface (in the shader's colour space), `w` the mix (0 = no tint).
    pub tint: [f32; 4],
}

/// Size of one [`InstanceUniforms`] as the shader sees it (and the bound range at each dynamic offset).
const INSTANCE_SIZE: u64 = std::mem::size_of::<InstanceUniforms>() as u64;

/// Byte distance between consecutive instances in the instance buffer: [`InstanceUniforms`] rounded up to the device's
/// `min_uniform_buffer_offset_alignment` (dynamic offsets must be multiples of it).
pub fn instance_stride(alignment: u32) -> u64 {
    INSTANCE_SIZE.next_multiple_of(u64::from(alignment.max(1)))
}

/// `instances` laid out `stride` bytes apart (zero padding between them), ready for the instance buffer; at least one stride
/// long so the buffer is never empty.
pub fn pack_instances(instances: &[InstanceUniforms], stride: u64) -> Vec<u8> {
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
    /// The [`GroundImagery::id`] it holds (`None`: the blank texture).
    id: Option<u64>,
    /// The revision of each layer as uploaded.
    revisions: Vec<u64>,
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
}

/// A vertex of the terrain mesh: metres east, north and up from the pad, and the surface's unit normal (east, north, up).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TerrainVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}

/// The terrain mesh on the GPU.
struct TerrainMesh {
    /// The [`Terrain::id`] it was built from.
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

impl shader::Pipeline for Pipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let stride = instance_stride(device.limits().min_uniform_buffer_offset_alignment);
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport.uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport.uniform_layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let uniform_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport.uniform_group"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        let instance_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport.instance_layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(INSTANCE_SIZE),
                },
                count: None,
            }],
        });
        let instances = instance_buffer(device, &instance_layout, &pack_instances(&[], stride), stride);

        let blit_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport.blit_layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        // The ground imagery: group 1 of the environment pass, at bindings 1 and 2 so they never meet the instance block (group 1,
        // binding 0) the body's entry points read from the same shader module.
        let imagery_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport.imagery_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let imagery_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("viewport.imagery_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            // The ground is mostly seen at a grazing angle: sharp along the view, not only across it.
            anisotropy_clamp: 16,
            ..wgpu::SamplerDescriptor::default()
        });
        let imagery = imagery_texture(device, &imagery_layout, &imagery_sampler, None, 1, 1);

        // The environment's and the dynamic geometry's entry points share the body shader's uniforms.
        let body_source = [include_str!("body.wgsl"), include_str!("environment.wgsl"), include_str!("dynamic.wgsl")].concat();
        let body_shader =
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("viewport.body"), source: wgpu::ShaderSource::Wgsl(body_source.into()) });
        let blit_shader =
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("viewport.blit"), source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()) });

        let body_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport.body_layout"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&instance_layout)],
            immediate_size: 0,
        });
        let blit_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport.blit_pipeline_layout"),
            bind_group_layouts: &[Some(&blit_layout)],
            immediate_size: 0,
        });
        // The dynamic geometry reads only the frame uniforms; the environment also the ground imagery.
        let frame_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport.frame_layout"),
            bind_group_layouts: &[Some(&uniform_layout)],
            immediate_size: 0,
        });
        let environment_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport.environment_layout"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&imagery_layout)],
            immediate_size: 0,
        });

        let premultiplied = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        };
        // Opaque parts write depth; the translucent airframe (X-ray, auto-reveal) only tests it, so what is behind a pane of
        // shell is still drawn. Back faces are handled in the shader, so nothing is culled.
        let make = |label: &str, depth_write: bool, bias: wgpu::DepthBiasState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&body_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &body_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<GpuVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Float32, 5 => Float32, 6 => Float32, 7 => Float32, 8 => Float32],
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, front_face: wgpu::FrontFace::Ccw, cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: wgpu::StencilState::default(),
                    bias,
                }),
                multisample: wgpu::MultisampleState { count: SAMPLES, mask: !0, alpha_to_coverage_enabled: false },
                fragment: Some(wgpu::FragmentState {
                    module: &body_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(premultiplied), write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let body = make("viewport.body_pipeline", true, wgpu::DepthBiasState::default());
        let translucent = make("viewport.translucent_pipeline", false, wgpu::DepthBiasState::default());
        // The cutaway faces lie in the cut planes, where the edges of the cut shells and solids end: a polygon offset towards
        // the eye keeps those coplanar edges from fighting the faces.
        let caps = make("viewport.caps_pipeline", true, wgpu::DepthBiasState { constant: -2, slope_scale: -1.0, clamp: 0.0 });
        // The environment covers every pixel, opaque: the sky at the far plane, the ground at its own depth so the mesh sorts
        // against it.
        let environment = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport.environment_pipeline"),
            layout: Some(&environment_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &body_shader,
                entry_point: Some("vs_environment"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState { count: SAMPLES, mask: !0, alpha_to_coverage_enabled: false },
            fragment: Some(wgpu::FragmentState {
                module: &body_shader,
                entry_point: Some("fs_environment"),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            multiview_mask: None,
            cache: None,
        });
        // The terrain: the polar mesh of the site's heightfield in the environment's frame, shaded like its ground. Nothing is
        // culled: a camera that dips under a ridge still sees its far side.
        let terrain_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport.terrain_pipeline"),
            layout: Some(&environment_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &body_shader,
                entry_point: Some("vs_terrain"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<TerrainVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState { count: SAMPLES, mask: !0, alpha_to_coverage_enabled: false },
            fragment: Some(wgpu::FragmentState {
                module: &body_shader,
                entry_point: Some("fs_terrain"),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            multiview_mask: None,
            cache: None,
        });
        // Cords and fabric sort against the ground and the bodies like the mesh does; nothing is culled (the shader lights the
        // back faces).
        let dynamic = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport.dynamic_pipeline"),
            layout: Some(&frame_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &body_shader,
                entry_point: Some("vs_dynamic"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<DynVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4],
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState { count: SAMPLES, mask: !0, alpha_to_coverage_enabled: false },
            fragment: Some(wgpu::FragmentState {
                module: &body_shader,
                entry_point: Some("fs_dynamic"),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(premultiplied), write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            multiview_mask: None,
            cache: None,
        });

        let blit = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport.blit_pipeline"),
            layout: Some(&blit_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &blit_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &blit_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            multiview_mask: None,
            cache: None,
        });

        Self {
            format,
            body,
            translucent,
            caps,
            environment,
            dynamic,
            blit,
            uniforms,
            uniform_group,
            uniform_layout,
            instance_layout,
            instances,
            instance_count: 0,
            stride,
            blit_layout,
            vertices: None,
            dynamic_vertices: None,
            dynamic_indices: None,
            dynamic_count: 0,
            ranges: [0..0, 0..0, 0..0],
            plan: DrawPlan { caps: false, translucent: false, environment: false },
            offscreen: None,
            viewport: [0.0; 4],
            imagery_layout,
            imagery_sampler,
            imagery,
            terrain_pipeline,
            terrain: None,
            terrain_on: false,
        }
    }
}

impl Pipeline {
    /// Uploads the mesh (when it changed), the frame uniforms, one [`InstanceUniforms`] per drawing of the mesh, the `dynamic`
    /// geometry (rewritten every frame) and the layers of the ground `imagery` that changed.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        uniforms: &Uniforms,
        instances: &[InstanceUniforms],
        plan: DrawPlan,
        mesh: &Mesh,
        dynamic: Option<&DynamicGeometry>,
        (imagery, terrain): (Option<&GroundImagery>, Option<&Terrain>),
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let physical = viewport.physical_size();
        let size = (physical.width.max(1), physical.height.max(1));
        if self.offscreen.as_ref().is_none_or(|o| o.size != size) {
            self.offscreen = Some(self.create_offscreen(device, size));
        }

        if mesh.is_empty() {
            // Nothing to draw (and wgpu rejects zero-size buffers).
            self.vertices = None;
        } else if self.vertices.as_ref().is_none_or(|(id, ..)| *id != mesh.id) {
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("viewport.vertices"),
                contents: bytemuck::cast_slice(&mesh.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            self.vertices = Some((mesh.id, buffer));
        }

        let scale = viewport.scale_factor();
        let mut uniforms = *uniforms;
        uniforms.screen = [uniforms.screen[0] * scale, scale, 0.0, 0.0];
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        let packed = pack_instances(instances, self.stride);
        if instances.len() > self.instances.capacity {
            self.instances = instance_buffer(device, &self.instance_layout, &packed, self.stride);
        } else {
            queue.write_buffer(&self.instances.buffer, 0, &packed);
        }
        self.instance_count = instances.len() as u32;
        match dynamic.filter(|d| !d.is_empty()) {
            Some(d) => {
                upload(device, queue, &mut self.dynamic_vertices, bytemuck::cast_slice(&d.vertices), wgpu::BufferUsages::VERTEX, "viewport.dynamic_vertices");
                upload(device, queue, &mut self.dynamic_indices, bytemuck::cast_slice(&d.indices), wgpu::BufferUsages::INDEX, "viewport.dynamic_indices");
                self.dynamic_count = d.indices.len() as u32;
            }
            None => self.dynamic_count = 0,
        }
        self.ranges = [mesh.inner.clone(), mesh.caps.clone(), mesh.outer.clone()];
        self.plan = plan;
        self.viewport = [bounds.x * scale, bounds.y * scale, bounds.width * scale, bounds.height * scale];
        if let Some(imagery) = imagery {
            self.upload_imagery(device, queue, imagery);
        }
        self.terrain_on = plan.environment && terrain.is_some();
        if let Some(terrain) = terrain.filter(|t| self.terrain.as_ref().is_none_or(|m| m.id != t.id())) {
            let (vertices, indices) = terrain_mesh(terrain);
            self.terrain = Some(TerrainMesh {
                id: terrain.id(),
                vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("viewport.terrain_vertices"),
                    contents: bytemuck::cast_slice(&vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("viewport.terrain_indices"),
                    contents: bytemuck::cast_slice(&indices),
                    usage: wgpu::BufferUsages::INDEX,
                }),
                count: indices.len() as u32,
            });
        }
    }

    /// Brings the imagery texture in step with `imagery`: a new texture for a new set of levels, then every layer whose revision
    /// differs from the one uploaded, with its mipmaps.
    fn upload_imagery(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, imagery: &GroundImagery) {
        let layers = imagery.layers.len() as u32;
        if layers == 0 || imagery.size == 0 {
            return;
        }
        if self.imagery.id != Some(imagery.id) {
            self.imagery = imagery_texture(device, &self.imagery_layout, &self.imagery_sampler, Some(imagery.id), imagery.size, layers);
        }
        for (layer, ((revision, texels), uploaded)) in imagery.layers.iter().zip(self.imagery.revisions.iter_mut()).enumerate() {
            if *uploaded == *revision {
                continue;
            }
            *uploaded = *revision;
            let mut size = imagery.size;
            let mut level = std::borrow::Cow::Borrowed(texels.as_slice());
            for mip in 0..self.imagery.texture.mip_level_count() {
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.imagery.texture,
                        mip_level: mip,
                        origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &level,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * size), rows_per_image: Some(size) },
                    wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
                );
                if size > 1 {
                    level = std::borrow::Cow::Owned(halve(&level, size));
                    size /= 2;
                }
            }
        }
    }

    fn create_offscreen(&self, device: &wgpu::Device, size: (u32, u32)) -> Offscreen {
        let extent = wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 };
        let texture = |label: &str, format, samples, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let view = |texture: &wgpu::Texture| texture.create_view(&wgpu::TextureViewDescriptor::default());
        let msaa_view = view(&texture("viewport.msaa", self.format, SAMPLES, wgpu::TextureUsages::RENDER_ATTACHMENT));
        // COPY_SRC: an image export reads the resolved pixels back.
        let resolve = texture(
            "viewport.resolve",
            self.format,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        );
        let resolve_view = view(&resolve);
        let depth_view = view(&texture("viewport.depth", DEPTH_FORMAT, SAMPLES, wgpu::TextureUsages::RENDER_ATTACHMENT));
        let blit_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport.blit_group"),
            layout: &self.blit_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&resolve_view) }],
        });
        Offscreen { size, msaa_view, resolve, resolve_view, depth_view, blit_group }
    }

    pub fn render(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, clip: &Rectangle<u32>) {
        let Some(off) = &self.offscreen else {
            return;
        };
        let vertices = self.vertices.as_ref().map(|(_, buffer)| buffer);
        let dynamic = match (&self.dynamic_vertices, &self.dynamic_indices) {
            (Some(v), Some(i)) if self.dynamic_count > 0 => Some((v, i, self.dynamic_count)),
            _ => None,
        };
        if vertices.is_none() && dynamic.is_none() && !self.plan.environment {
            return;
        }
        if clip.width == 0 || clip.height == 0 {
            return;
        }
        // Keep the scissor inside the offscreen texture.
        let sx = clip.x.min(off.size.0.saturating_sub(1));
        let sy = clip.y.min(off.size.1.saturating_sub(1));
        let sw = clip.width.min(off.size.0 - sx).max(1);
        let sh = clip.height.min(off.size.1 - sy).max(1);

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("viewport.body_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &off.msaa_view,
                    depth_slice: None,
                    resolve_target: Some(&off.resolve_view),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &off.depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let [x, y, w, h] = self.viewport;
            pass.set_viewport(x, y, w.max(1.0), h.max(1.0), 0.0, 1.0);
            pass.set_scissor_rect(sx, sy, sw, sh);
            self.draw_body(&mut pass, &self.uniform_group, &self.instances.group, self.instance_count, vertices, &self.ranges, self.plan, dynamic);
        }

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("viewport.blit_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(0.0, 0.0, off.size.0 as f32, off.size.1 as f32, 0.0, 1.0);
            pass.set_scissor_rect(sx, sy, sw, sh);
            pass.set_pipeline(&self.blit);
            pass.set_bind_group(0, &off.blit_group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Binds `frame`, draws the environment first when `plan` asks for it, then binds `vertices` (when there is a mesh) and for
    /// each of the `count` instances in `instances` binds its offset and draws the three ranges: internal solids, then the cutaway
    /// faces, then the airframe (blended over the rest when it is translucent). Last the `dynamic` geometry (vertex buffer, index
    /// buffer, index count), so its translucent fabric blends over everything behind it.
    #[allow(clippy::too_many_arguments)]
    fn draw_body(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        frame: &wgpu::BindGroup,
        instances: &wgpu::BindGroup,
        count: u32,
        vertices: Option<&wgpu::Buffer>,
        ranges: &[std::ops::Range<u32>; 3],
        plan: DrawPlan,
        dynamic: Option<(&wgpu::Buffer, &wgpu::Buffer, u32)>,
    ) {
        pass.set_bind_group(0, frame, &[]);
        if plan.environment {
            pass.set_pipeline(&self.environment);
            pass.set_bind_group(1, &self.imagery.group, &[]);
            pass.draw(0..3, 0..1);
            if let Some(mesh) = self.terrain.as_ref().filter(|_| self.terrain_on) {
                pass.set_pipeline(&self.terrain_pipeline);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.count, 0, 0..1);
            }
        }
        if let Some(vertices) = vertices {
            pass.set_vertex_buffer(0, vertices.slice(..));
            for i in 0..u64::from(count) {
                pass.set_bind_group(1, instances, &[(i * self.stride) as u32]);
                pass.set_pipeline(&self.body);
                pass.draw(ranges[0].clone(), 0..1);
                if plan.caps {
                    pass.set_pipeline(&self.caps);
                    pass.draw(ranges[1].clone(), 0..1);
                }
                pass.set_pipeline(if plan.translucent { &self.translucent } else { &self.body });
                pass.draw(ranges[2].clone(), 0..1);
            }
        }
        if let Some((vertices, indices, count)) = dynamic {
            pass.set_pipeline(&self.dynamic);
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..count, 0, 0..1);
        }
    }

    /// Renders `capture`'s mesh once per instance at the capture's size with `uniforms` (which must already be in the capture's
    /// pixels: the device pixel ratio is 1) and reads the resolved texture back as straight RGBA8, top row first. Dynamic
    /// geometry is not part of an export.
    pub fn capture(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        uniforms: &Uniforms,
        instances: &[InstanceUniforms],
        plan: DrawPlan,
        capture: &Capture,
    ) -> Result<Vec<u8>, String> {
        let (width, height) = (capture.width, capture.height);
        let max = device.limits().max_texture_dimension_2d;
        if width == 0 || height == 0 || width > max || height > max {
            return Err(format!("The image size {width}×{height} is outside what the graphics device can render (up to {max})"));
        }
        let bgra = match self.format {
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => true,
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => false,
            other => return Err(format!("The window's pixel format {other:?} cannot be read back")),
        };
        let mesh = &capture.mesh;
        if mesh.is_empty() {
            return Err("There is nothing to draw".to_string());
        }
        let off = self.create_offscreen(device, (width, height));
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("viewport.capture_vertices"),
            contents: bytemuck::cast_slice(&mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("viewport.capture_uniforms"),
            contents: bytemuck::bytes_of(uniforms),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport.capture_group"),
            layout: &self.uniform_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform_buffer.as_entire_binding() }],
        });
        let instance_group = instance_buffer(device, &self.instance_layout, &pack_instances(instances, self.stride), self.stride);
        // Rows in the copy are padded to 256 bytes.
        let row = (width * 4) as usize;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport.capture_readback"),
            size: (padded * height as usize) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("viewport.capture_encoder") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("viewport.capture_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &off.msaa_view,
                    depth_slice: None,
                    resolve_target: Some(&off.resolve_view),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &off.depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let ranges = [mesh.inner.clone(), mesh.caps.clone(), mesh.outer.clone()];
            self.draw_body(&mut pass, &group, &instance_group.group, instances.len() as u32, Some(&vertices), &ranges, plan, None);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &off.resolve, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded as u32), rows_per_image: Some(height) },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        queue.submit(Some(encoder.finish()));
        let (tx, rx) = std::sync::mpsc::channel();
        readback.slice(..).map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("The graphics device failed while rendering the image: {e}"))?;
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| format!("Could not read the rendered image back: {e}"))?;
        let mut pixels = Vec::with_capacity(row * height as usize);
        {
            let mapped = readback.slice(..).get_mapped_range().map_err(|e| format!("Could not read the rendered image back: {e}"))?;
            for line in mapped.chunks(padded).take(height as usize) {
                pixels.extend_from_slice(&line[..row]);
            }
        }
        readback.unmap();
        super::capture::to_rgba(&mut pixels, bgra, capture.transparent, capture.background);
        Ok(pixels)
    }
}

/// The terrain's triangles as [`Terrain`] defines them: a vertex at the pad (index 0) and one per ring point, ring by ring; a fan
/// from the pad to the first ring, then each quad of rings `i`, `i + 1` and segments `j`, `j + 1` split along its diagonal from
/// `(i, j)` to `(i + 1, j + 1)`, as [`Terrain::height`] interpolates. Normals from the neighbouring points round and across the
/// rings.
fn terrain_mesh(terrain: &Terrain) -> (Vec<TerrainVertex>, Vec<u32>) {
    let (rings, seg) = (terrain.rings(), Terrain::SEGMENTS);
    let at = |i: usize, j: usize| {
        let [e, n] = Terrain::point(i, j % seg);
        glam::DVec3::new(e, n, f64::from(terrain.point_height(i, j % seg)))
    };
    let mut vertices = Vec::with_capacity(1 + rings * seg);
    vertices.push(TerrainVertex { position: [0.0; 3], normal: [0.0, 0.0, 1.0] });
    for i in 0..rings {
        for j in 0..seg {
            let inward = if i == 0 { glam::DVec3::ZERO } else { at(i - 1, j) };
            let across = at((i + 1).min(rings - 1), j) - inward;
            let round = at(i, j + 1) - at(i, j + seg - 1);
            let normal = across.cross(round).try_normalize().unwrap_or(glam::DVec3::Z);
            vertices.push(TerrainVertex { position: at(i, j).as_vec3().to_array(), normal: normal.as_vec3().to_array() });
        }
    }
    let index = |i: usize, j: usize| (1 + i * seg + j % seg) as u32;
    let mut indices = Vec::with_capacity(3 * seg + 6 * (rings - 1) * seg);
    for j in 0..seg {
        indices.extend([0, index(0, j), index(0, j + 1)]);
    }
    for i in 0..rings - 1 {
        for j in 0..seg {
            let (a, b, c, d) = (index(i, j), index(i + 1, j), index(i + 1, j + 1), index(i, j + 1));
            indices.extend([a, b, c, a, c, d]);
        }
    }
    (vertices, indices)
}

/// A ground imagery texture of `layers` levels `size` texels square with a full mipmap chain, holding nothing yet, and its bind
/// group; `id` is the [`GroundImagery::id`] it is for (`None` for the blank stand-in).
fn imagery_texture(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, id: Option<u64>, size: u32, layers: u32) -> ImageryTexture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("viewport.imagery"),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers },
        mip_level_count: size.max(1).ilog2() + 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        // The texels are sRGB-encoded and the shader wants them as written: it mixes them with the procedural ground's sRGB colours
        // and converts the result at the end.
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("viewport.imagery_group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    });
    ImageryTexture { id, revisions: vec![u64::MAX; layers as usize], texture, group }
}

/// The next mipmap of `texels` (`size` square RGBA8, `size` even): each texel the mean of the four it covers. The texels are
/// premultiplied, so empty (transparent) ones average in without darkening their neighbours.
fn halve(texels: &[u8], size: u32) -> Vec<u8> {
    let (size, half) = (size as usize, size as usize / 2);
    let mut out = vec![0u8; half * half * 4];
    for y in 0..half {
        for x in 0..half {
            for c in 0..4 {
                let at = |dx: usize, dy: usize| u32::from(texels[((2 * y + dy) * size + 2 * x + dx) * 4 + c]);
                out[(y * half + x) * 4 + c] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
            }
        }
    }
    out
}

/// A uniform buffer initialised with `packed` (see [`pack_instances`]) and its bind group, holding `packed.len() / stride` instances.
fn instance_buffer(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, packed: &[u8], stride: u64) -> InstanceBuffer {
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("viewport.instances"),
        contents: packed,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("viewport.instance_group"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &buffer, offset: 0, size: NonZeroU64::new(INSTANCE_SIZE) }),
        }],
    });
    InstanceBuffer { buffer, group, capacity: packed.len() / stride as usize }
}

/// Writes `bytes` (non-empty, a multiple of 4 long) to the start of `slot`'s buffer, first replacing it with one twice as big as
/// needed (at least [`DYNAMIC_MIN_BYTES`]) when it is missing or too small.
fn upload(device: &wgpu::Device, queue: &wgpu::Queue, slot: &mut Option<wgpu::Buffer>, bytes: &[u8], usage: wgpu::BufferUsages, label: &str) {
    let needed = bytes.len() as u64;
    if slot.as_ref().is_none_or(|b| b.size() < needed) {
        *slot = Some(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: (2 * needed).max(DYNAMIC_MIN_BYTES),
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
    }
    if let Some(buffer) = slot {
        queue.write_buffer(buffer, 0, bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The terrain mesh has a vertex per ring point and the pad, the fan and two triangles per quad, upward normals on flat
    /// ground and normals that lean away from the rise on a slope.
    #[test]
    fn the_terrain_mesh_is_the_polar_heightfield() {
        let flat = Terrain::sampled(0.0, 1_000.0, |_, _| 0.0);
        let (vertices, indices) = terrain_mesh(&flat);
        let seg = Terrain::SEGMENTS;
        assert_eq!(vertices.len(), 1 + flat.rings() * seg);
        assert_eq!(indices.len(), 3 * seg + 6 * (flat.rings() - 1) * seg);
        assert!(indices.iter().all(|&i| (i as usize) < vertices.len()));
        assert!(vertices.iter().all(|v| (v.normal[2] - 1.0).abs() < 1e-5));
        let ramp = Terrain::sampled(0.0, 1_000.0, |e, _| 0.5 * e);
        let (vertices, _) = terrain_mesh(&ramp);
        let v = vertices[1 + 50 * seg + 3];
        assert!((v.position[2] - 0.5 * v.position[0]).abs() < 1e-3, "on the plane: {v:?}");
        let want = glam::Vec3::new(-0.5, 0.0, 1.0).normalize();
        assert!(glam::Vec3::from_array(v.normal).dot(want) > 0.999, "{v:?}");
    }

    /// The instance block matches `body.wgsl`'s `Instance` (mat4x4 + two vec4: 96 bytes), and instances sit at
    /// alignment-rounded strides with each one's bytes at `i * stride`.
    #[test]
    fn instances_pack_at_aligned_strides() {
        assert_eq!(INSTANCE_SIZE, 96);
        assert_eq!(instance_stride(256), 256);
        assert_eq!(instance_stride(64), 128);
        assert_eq!(instance_stride(32), 96);
        assert_eq!(instance_stride(0), 96);
        let a = InstanceUniforms { model: [[1.0, 0.0, 0.0, 0.0]; 4], parts: [0.0, 2.0, 0.0, 0.0], tint: [0.5; 4] };
        let b = InstanceUniforms { model: [[2.0; 4]; 4], parts: [3.0, 3.0, 0.0, 0.0], tint: [0.0; 4] };
        let stride = instance_stride(256);
        let bytes = pack_instances(&[a, b], stride);
        assert_eq!(bytes.len(), 512);
        assert_eq!(&bytes[..96], bytemuck::bytes_of(&a));
        assert!(bytes[96..256].iter().all(|&x| x == 0), "padding is zero");
        assert_eq!(&bytes[256..352], bytemuck::bytes_of(&b));
        assert_eq!(pack_instances(&[], stride).len(), 256, "an empty frame still fills one stride");
    }
}
