
// Dynamic geometry (`Scene::dynamic`, dynamic.rs): the Simulate replay's cords, shroud lines and canopy fabric, rebuilt every frame
// in world coordinates and drawn after the environment and the mesh. Appended to body.wgsl (its `u` uniforms). Lit by the body's
// light with soft wrap lighting for fabric, double-sided (the normal flips on back faces), and a face lit from behind lets a
// little light through. Colours arrive packed for the target with straight alpha; the output is premultiplied like the body's.

struct DynOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) color: vec4<f32>,
};

// How far round the terminator the light wraps (0 = Lambert); fabric and rope have no hard shadow line.
const DYN_WRAP: f32 = 0.6;
// Light level of a face turned from the light, before the wrap adds to it.
const DYN_AMBIENT: f32 = 0.42;
// Share of the light that a face lit from behind lets through (thin canopy fabric glowing).
const DYN_THROUGH: f32 = 0.3;

@vertex
fn vs_dynamic(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) color: vec4<f32>) -> DynOut {
    var out: DynOut;
    out.clip = u.view_proj * vec4<f32>(position, 1.0);
    // The fragment shader normalises it (a zero normal stays zero here, not NaN).
    out.normal = normal;
    out.world = position;
    out.color = color;
    return out;
}

@fragment
fn fs_dynamic(in: DynOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var view = u.view_dir.xyz;
    if u.eye.w > 0.5 {
        view = normalize(u.eye.xyz - in.world);
    }
    var n = view;
    let len = length(in.normal);
    if len > 1.0e-6 {
        n = in.normal / len;
        if !front {
            n = -n;
        }
    }
    let ndl = dot(n, u.light_dir.xyz);
    let diffuse = max((ndl + DYN_WRAP) / (1.0 + DYN_WRAP), 0.0);
    let through = DYN_THROUGH * max(-ndl, 0.0);
    // Edge-on faces a little darker, like the body's rim, so folds and a rope's sides read.
    let facing = clamp(abs(dot(n, view)), 0.0, 1.0);
    let rim = mix(0.78, 1.0, smoothstep(0.0, 0.5, facing));
    let shade = (DYN_AMBIENT + (1.0 - DYN_AMBIENT) * diffuse + through) * rim;
    let a = in.color.a;
    return vec4<f32>(in.color.rgb * shade * a, a);
}
