//! The per-frame work of the viewport: uploads, the body and composite passes.

use bowshock_sim::terrain::Terrain;
use iced::wgpu::{self, util::DeviceExt};
use iced::widget::shader::Viewport;
use iced::Rectangle;

use super::resources::{halve, imagery_texture, instance_buffer, terrain_mesh, upload};
use super::{pack_instances, DrawPlan, InstanceUniforms, Offscreen, Pipeline, TerrainMesh, Uniforms, DEPTH_FORMAT, SAMPLES};
use crate::render::dynamic::DynamicGeometry;
use crate::render::mesh::Mesh;
use crate::render::scene::GroundImagery;

/// What [`Pipeline::draw_body`] draws: the bind groups, `count` instances of the mesh `vertices` (when there is a mesh) in three
/// `ranges`, and the dynamic geometry as (vertex buffer, index buffer, index count).
pub(super) struct BodyDraw<'a> {
    pub frame: &'a wgpu::BindGroup,
    pub instances: &'a wgpu::BindGroup,
    pub count: u32,
    pub vertices: Option<&'a wgpu::Buffer>,
    pub ranges: &'a [std::ops::Range<u32>; 3],
    pub plan: DrawPlan,
    pub dynamic: Option<(&'a wgpu::Buffer, &'a wgpu::Buffer, u32)>,
}

/// Begins the offscreen pass that resolves the MSAA colour and depth, cleared (transparent, far).
pub(super) fn body_pass<'e>(encoder: &'e mut wgpu::CommandEncoder, off: &Offscreen, label: &str) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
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
    })
}

impl Pipeline {
    /// Uploads the mesh (when it changed), the frame uniforms, one [`InstanceUniforms`] per drawing of the mesh, the `dynamic`
    /// geometry (rewritten every frame) and the layers of the ground `imagery` that changed.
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

    pub(super) fn create_offscreen(&self, device: &wgpu::Device, size: (u32, u32)) -> Offscreen {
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
            let mut pass = body_pass(encoder, off, "viewport.body_pass");
            let [x, y, w, h] = self.viewport;
            pass.set_viewport(x, y, w.max(1.0), h.max(1.0), 0.0, 1.0);
            pass.set_scissor_rect(sx, sy, sw, sh);
            let draw = BodyDraw {
                frame: &self.uniform_group,
                instances: &self.instances.group,
                count: self.instance_count,
                vertices,
                ranges: &self.ranges,
                plan: self.plan,
                dynamic,
            };
            self.draw_body(&mut pass, &draw);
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

    /// Draws the environment (when planned), per instance the three mesh ranges (solids, cutaway faces, airframe: blended when
    /// translucent), then the dynamic geometry so its fabric blends over everything behind it.
    pub(super) fn draw_body(&self, pass: &mut wgpu::RenderPass<'_>, draw: &BodyDraw) {
        let BodyDraw { frame, instances, count, vertices, ranges, plan, dynamic } = *draw;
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
}
