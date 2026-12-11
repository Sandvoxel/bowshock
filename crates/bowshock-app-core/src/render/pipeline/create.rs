//! Creates the viewport's GPU pipelines, bind-group layouts and buffers.

use std::num::NonZeroU64;

use iced::wgpu;
use iced::widget::shader;

use super::resources::{imagery_texture, instance_buffer};
use super::{instance_stride, pack_instances, DrawPlan, Pipeline, TerrainVertex, Uniforms, BLIT_WGSL, DEPTH_FORMAT, INSTANCE_SIZE, SAMPLES};
use crate::render::dynamic::DynVertex;
use crate::render::solids::GpuVertex;

/// What differs between the viewport's render pipelines: all draw unculled triangle lists from one shader module.
struct PassSpec<'a> {
    label: &'a str,
    layout: &'a wgpu::PipelineLayout,
    module: &'a wgpu::ShaderModule,
    entries: (&'a str, &'a str),
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    depth_stencil: Option<wgpu::DepthStencilState>,
    multisample: wgpu::MultisampleState,
    blend: Option<wgpu::BlendState>,
}

fn render_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat, spec: PassSpec) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(spec.label),
        layout: Some(spec.layout),
        vertex: wgpu::VertexState {
            module: spec.module,
            entry_point: Some(spec.entries.0),
            buffers: spec.buffers,
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: spec.depth_stencil,
        multisample: spec.multisample,
        fragment: Some(wgpu::FragmentState {
            module: spec.module,
            entry_point: Some(spec.entries.1),
            targets: &[Some(wgpu::ColorTargetState { format, blend: spec.blend, write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn depth_state(write: bool, compare: wgpu::CompareFunction, bias: wgpu::DepthBiasState) -> Option<wgpu::DepthStencilState> {
    Some(wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: wgpu::StencilState::default(),
        bias,
    })
}

const MSAA: wgpu::MultisampleState = wgpu::MultisampleState { count: SAMPLES, mask: !0, alpha_to_coverage_enabled: false };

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
        let body_source = [include_str!("../body.wgsl"), include_str!("../environment.wgsl"), include_str!("../dynamic.wgsl")].concat();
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
            render_pipeline(
                device,
                format,
                PassSpec {
                    label,
                    layout: &body_pipeline_layout,
                    module: &body_shader,
                    entries: ("vs_main", "fs_main"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<GpuVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Float32, 5 => Float32, 6 => Float32, 7 => Float32, 8 => Float32],
                    })],
                    depth_stencil: depth_state(depth_write, wgpu::CompareFunction::Less, bias),
                    multisample: MSAA,
                    blend: Some(premultiplied),
                },
            )
        };
        let body = make("viewport.body_pipeline", true, wgpu::DepthBiasState::default());
        let translucent = make("viewport.translucent_pipeline", false, wgpu::DepthBiasState::default());
        // The cutaway faces lie in the cut planes, where the edges of the cut shells and solids end: a polygon offset towards
        // the eye keeps those coplanar edges from fighting the faces.
        let caps = make("viewport.caps_pipeline", true, wgpu::DepthBiasState { constant: -2, slope_scale: -1.0, clamp: 0.0 });
        // The environment covers every pixel, opaque: the sky at the far plane, the ground at its own depth so the mesh sorts
        // against it.
        let environment = render_pipeline(
            device,
            format,
            PassSpec {
                label: "viewport.environment_pipeline",
                layout: &environment_pipeline_layout,
                module: &body_shader,
                entries: ("vs_environment", "fs_environment"),
                buffers: &[],
                depth_stencil: depth_state(true, wgpu::CompareFunction::Always, wgpu::DepthBiasState::default()),
                multisample: MSAA,
                blend: None,
            },
        );
        // The terrain: the polar mesh of the site's heightfield in the environment's frame, shaded like its ground. Nothing is
        // culled: a camera that dips under a ridge still sees its far side.
        let terrain_pipeline = render_pipeline(
            device,
            format,
            PassSpec {
                label: "viewport.terrain_pipeline",
                layout: &environment_pipeline_layout,
                module: &body_shader,
                entries: ("vs_terrain", "fs_terrain"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<TerrainVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                })],
                depth_stencil: depth_state(true, wgpu::CompareFunction::Less, wgpu::DepthBiasState::default()),
                multisample: MSAA,
                blend: None,
            },
        );
        // Cords and fabric sort against the ground and the bodies like the mesh does; nothing is culled (the shader lights the
        // back faces).
        let dynamic = render_pipeline(
            device,
            format,
            PassSpec {
                label: "viewport.dynamic_pipeline",
                layout: &frame_pipeline_layout,
                module: &body_shader,
                entries: ("vs_dynamic", "fs_dynamic"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<DynVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4],
                })],
                depth_stencil: depth_state(true, wgpu::CompareFunction::Less, wgpu::DepthBiasState::default()),
                multisample: MSAA,
                blend: Some(premultiplied),
            },
        );
        let blit = render_pipeline(
            device,
            format,
            PassSpec {
                label: "viewport.blit_pipeline",
                layout: &blit_pipeline_layout,
                module: &blit_shader,
                entries: ("vs_main", "fs_main"),
                buffers: &[],
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                blend: Some(premultiplied),
            },
        );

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
