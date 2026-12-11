use bowshock_sim::terrain::Terrain;

use super::resources::terrain_mesh;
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
