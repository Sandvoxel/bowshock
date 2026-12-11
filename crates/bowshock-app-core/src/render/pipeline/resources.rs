//! Pipeline resources built from scene data: the terrain mesh, imagery textures, instance and dynamic buffers.

use std::num::NonZeroU64;

use bowshock_sim::terrain::Terrain;
use iced::wgpu::{self, util::DeviceExt};

use super::{ImageryTexture, InstanceBuffer, TerrainVertex, DYNAMIC_MIN_BYTES, INSTANCE_SIZE};

/// The terrain's triangles as [`Terrain`] defines them: the pad vertex (0) and one per ring point, a fan to the first ring, then each
/// quad split along its `(i, j)` to `(i + 1, j + 1)` diagonal as [`Terrain::height`] interpolates. Normals span the neighbouring points.
pub(super) fn terrain_mesh(terrain: &Terrain) -> (Vec<TerrainVertex>, Vec<u32>) {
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
/// group; `id` is the [`GroundImagery::id`](crate::render::scene::GroundImagery::id) it is for (`None` for the blank stand-in).
pub(super) fn imagery_texture(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    id: Option<u64>,
    size: u32,
    layers: u32,
) -> ImageryTexture {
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
pub(super) fn halve(texels: &[u8], size: u32) -> Vec<u8> {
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
pub(super) fn instance_buffer(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, packed: &[u8], stride: u64) -> InstanceBuffer {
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
pub(super) fn upload(device: &wgpu::Device, queue: &wgpu::Queue, slot: &mut Option<wgpu::Buffer>, bytes: &[u8], usage: wgpu::BufferUsages, label: &str) {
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
