//! The wgpu pipelines of the 3D scene: buffers, offscreen targets and the render and blit passes.

use super::super::scene3::{Prepared3, SheetVertex, TileSel, WallVertex};
use super::{Uniforms, View3, MAX_TILES};
use iced::wgpu::{self, util::DeviceExt};
use iced::widget::shader::{self, Viewport};
use iced::Rectangle;

const SAMPLES: u32 = 4;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

struct WallGpu {
    id: u64,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    body_indices: u32,
}

struct SheetGpu {
    id: u64,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

struct Offscreen {
    size: (u32, u32),
    msaa_view: wgpu::TextureView,
    resolve_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    blit_group: wgpu::BindGroup,
}

pub struct Pipeline {
    format: wgpu::TextureFormat,
    wall: wgpu::RenderPipeline,
    sheet: wgpu::RenderPipeline,
    blit: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    group: wgpu::BindGroup,
    blit_layout: wgpu::BindGroupLayout,
    walls: Option<WallGpu>,
    /// The sheets on the GPU, by mesh id.
    sheets: Vec<SheetGpu>,
    draw_walls: bool,
    tiles: u32,
    /// What to draw: an index into `sheets` and the instances (tiles) to draw it in.
    sheet_draws: Vec<(usize, std::ops::Range<u32>)>,
    offscreen: Option<Offscreen>,
    /// Widget bounds in physical pixels: x, y, width, height.
    viewport: [f32; 4],
}

impl shader::Pipeline for Pipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("flow3.uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("flow3.layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("flow3.group"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        let blit_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("flow3.blit_layout"),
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
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("flow3.shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../scene3.wgsl").into()),
        });
        let blit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("flow3.blit"),
            source: wgpu::ShaderSource::Wgsl(bowshock_app_core::render::pipeline::BLIT_WGSL.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("flow3.pipeline_layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let blit_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("flow3.blit_pipeline_layout"),
            bind_group_layouts: &[Some(&blit_layout)],
            immediate_size: 0,
        });
        let make = |label: &str, vs: &str, fs: &str, stride: u64, attributes: &[wgpu::VertexAttribute], bias: wgpu::DepthBiasState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    buffers: &[Some(wgpu::VertexBufferLayout { array_stride: stride, step_mode: wgpu::VertexStepMode::Vertex, attributes })],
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
                    bias,
                }),
                multisample: wgpu::MultisampleState { count: SAMPLES, mask: !0, alpha_to_coverage_enabled: false },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::REPLACE), write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let wall = make(
            "flow3.wall",
            "vs_wall",
            "fs_wall",
            std::mem::size_of::<WallVertex>() as u64,
            &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
            wgpu::DepthBiasState::default(),
        );
        // a sheet that touches the wall (the cut layer's edge lies on the wall faces) wins the depth test
        let sheet = make(
            "flow3.sheet",
            "vs_sheet",
            "fs_sheet",
            std::mem::size_of::<SheetVertex>() as u64,
            &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
            wgpu::DepthBiasState { constant: -2, slope_scale: -1.0, clamp: 0.0 },
        );
        let blit = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("flow3.blit_pipeline"),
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
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            multiview_mask: None,
            cache: None,
        });
        Pipeline {
            format,
            wall,
            sheet,
            blit,
            uniforms,
            group,
            blit_layout,
            walls: None,
            sheets: Vec::new(),
            draw_walls: true,
            tiles: 1,
            sheet_draws: Vec::new(),
            offscreen: None,
            viewport: [0.0; 4],
        }
    }
}

impl Pipeline {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        picture: &Prepared3,
        view: &View3,
        uniforms: &Uniforms,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let physical = viewport.physical_size();
        let size = (physical.width.max(1), physical.height.max(1));
        if self.offscreen.as_ref().is_none_or(|o| o.size != size) {
            self.offscreen = Some(self.create_offscreen(device, size));
        }
        let buffer = |label: &str, contents: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        if self.walls.as_ref().is_none_or(|w| w.id != picture.id) {
            let m = &picture.walls;
            self.walls = (m.body_indices > 0).then(|| WallGpu {
                id: picture.id,
                vertices: buffer("flow3.wall_vertices", bytemuck::cast_slice(&m.vertices), wgpu::BufferUsages::VERTEX),
                indices: buffer("flow3.wall_indices", bytemuck::cast_slice(&m.triangles[..m.body_indices as usize]), wgpu::BufferUsages::INDEX),
                body_indices: m.body_indices,
            });
        }
        // the sheets drawn: upload those not on the GPU yet, drop those no longer drawn
        self.sheets.retain(|g| view.sheets.iter().any(|s| s.mesh.id == g.id));
        for d in &view.sheets {
            let s = &d.mesh;
            if s.triangles.is_empty() || self.sheets.iter().any(|g| g.id == s.id) {
                continue;
            }
            self.sheets.push(SheetGpu {
                id: s.id,
                vertices: buffer("flow3.sheet_vertices", bytemuck::cast_slice(&s.vertices), wgpu::BufferUsages::VERTEX),
                indices: buffer("flow3.sheet_indices", bytemuck::cast_slice(&s.triangles), wgpu::BufferUsages::INDEX),
                count: s.triangles.len() as u32,
            });
        }
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(uniforms));
        self.draw_walls = view.walls;
        let tiles = picture.tiles.len().clamp(1, MAX_TILES) as u32;
        self.tiles = if view.tile_walls { tiles } else { 1 };
        self.sheet_draws = view
            .sheets
            .iter()
            .filter_map(|d| {
                let at = self.sheets.iter().position(|g| g.id == d.mesh.id)?;
                let instances = match d.tiles {
                    TileSel::All => 0..tiles,
                    TileSel::One(t) => t.min(tiles - 1)..t.min(tiles - 1) + 1,
                };
                Some((at, instances))
            })
            .collect();
        let scale = viewport.scale_factor();
        self.viewport = [bounds.x * scale, bounds.y * scale, bounds.width * scale, bounds.height * scale];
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
        let msaa_view = view(&texture("flow3.msaa", self.format, SAMPLES, wgpu::TextureUsages::RENDER_ATTACHMENT));
        let resolve_view = view(&texture("flow3.resolve", self.format, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING));
        let depth_view = view(&texture("flow3.depth", DEPTH_FORMAT, SAMPLES, wgpu::TextureUsages::RENDER_ATTACHMENT));
        let blit_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("flow3.blit_group"),
            layout: &self.blit_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&resolve_view) }],
        });
        Offscreen { size, msaa_view, resolve_view, depth_view, blit_group }
    }

    pub(super) fn render(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, clip: &Rectangle<u32>) {
        let Some(off) = &self.offscreen else { return };
        if clip.width == 0 || clip.height == 0 || self.viewport[2] < 1.0 || self.viewport[3] < 1.0 {
            return;
        }
        // keep the scissor inside the offscreen texture
        let sx = clip.x.min(off.size.0.saturating_sub(1));
        let sy = clip.y.min(off.size.1.saturating_sub(1));
        let sw = clip.width.min(off.size.0 - sx).max(1);
        let sh = clip.height.min(off.size.1 - sy).max(1);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("flow3.pass"),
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
            pass.set_bind_group(0, &self.group, &[]);
            if let (true, Some(walls)) = (self.draw_walls, &self.walls) {
                pass.set_pipeline(&self.wall);
                pass.set_vertex_buffer(0, walls.vertices.slice(..));
                pass.set_index_buffer(walls.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..walls.body_indices, 0, 0..self.tiles);
            }
            pass.set_pipeline(&self.sheet);
            for (at, instances) in &self.sheet_draws {
                let s = &self.sheets[*at];
                pass.set_vertex_buffer(0, s.vertices.slice(..));
                pass.set_index_buffer(s.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..s.count, 0, instances.clone());
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("flow3.blit_pass"),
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
}
