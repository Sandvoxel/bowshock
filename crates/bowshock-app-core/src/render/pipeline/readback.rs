//! Image export: renders a [`Capture`] offscreen and reads the pixels back.

use iced::wgpu::{self, util::DeviceExt};

use super::frame::{body_pass, BodyDraw};
use super::resources::instance_buffer;
use super::{pack_instances, DrawPlan, InstanceUniforms, Pipeline, Uniforms};
use crate::render::capture::Capture;

impl Pipeline {
    /// Renders `capture`'s mesh once per instance at its size with `uniforms` (already in its pixels: device pixel ratio 1) and reads
    /// the resolved texture back as straight RGBA8, top row first. Dynamic geometry is not exported.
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
            let mut pass = body_pass(&mut encoder, &off, "viewport.capture_pass");
            let ranges = [mesh.inner.clone(), mesh.caps.clone(), mesh.outer.clone()];
            let draw = BodyDraw {
                frame: &group,
                instances: &instance_group.group,
                count: instances.len() as u32,
                vertices: Some(&vertices),
                ranges: &ranges,
                plan,
                dynamic: None,
            };
            self.draw_body(&mut pass, &draw);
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
        crate::render::capture::to_rgba(&mut pixels, bgra, capture.transparent, capture.background);
        Ok(pixels)
    }
}
