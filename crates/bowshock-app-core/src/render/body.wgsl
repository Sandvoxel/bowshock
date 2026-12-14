// The model shader. One uniform block decides the view mode (solid, cutaway, X-ray, exploded); vertices say which layer and
// system they belong to. Output is premultiplied alpha so the translucent shell of X-ray composites over the internals. Layer 6
// (a coupler: internal, but part of the body) is drawn exactly like the shell, layer 0.
// The mesh is drawn once per instance (group 1, at a dynamic offset): each places it, draws a run of its airframe parts (each with
// everything on and in it) and tints it.

struct Uniforms {
    view_proj: mat4x4<f32>,
    light_dir: vec4<f32>,
    // Eye position; w is 1 for a perspective view (per-fragment view vector), 0 when orthographic (use view_dir).
    eye: vec4<f32>,
    view_dir: vec4<f32>,
    // mode (0 solid, 1 cutaway, 2 X-ray, 3 exploded), reveal (shell ghosted around a selected internal part), explode 0..1.
    params: vec4<f32>,
    // Cut wedge: centre direction xy, cos(half span), enabled.
    cut: vec4<f32>,
    // Physical pixels per metre at the target, device pixel ratio.
    screen: vec4<f32>,
    // body, fin, accent, structure, aero, propulsion, recovery, avionics, cut-face, cut-interior, bg-000, ink (linear).
    colors: array<vec4<f32>, 12>,
    // The environment's view rays (environment.wgsl): screen right in world space, w the half-width (tangent of the half angle
    // in perspective, metres when orthographic); screen up likewise; drawn, linear output, ground z, unused.
    sky_right: vec4<f32>,
    sky_up: vec4<f32>,
    sky: vec4<f32>,
    // Where the scene's coordinates are measured from in the environment's frame (the replay draws about the rocket it follows
    // so its coordinates stay small); w unused.
    origin: vec4<f32>,
    // The ground's satellite imagery (environment.wgsl): half the side of the finest level (m), how many levels (0: none), how
    // many times wider each level is than the one inside it; and the radius (m) of the terrain mesh over the ground (0: none).
    imagery: vec4<f32>,
    // The imagery's extra finest level: its centre east and north (m), its half side (m, 0: none), unused.
    focus: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

struct Instance {
    // Places the mesh in the world (identity in Build; a body's flight pose in the Simulate replay).
    model: mat4x4<f32>,
    // Airframe parts drawn: fragments whose owning part (the vertex's index in the drawn stack) is outside [x, y] are discarded.
    parts: vec4<f32>,
    // Colour mixed over the shaded surface, w the mix (0 = the materials' own colours).
    tint: vec4<f32>,
};

@group(1) @binding(0) var<uniform> inst: Instance;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) edge: vec2<f32>,
    @location(3) state: f32,
    @location(4) material: f32,
    @location(5) system: f32,
    @location(6) layer: f32,
    // The mesh-frame position (before `model`): the cut wedge and the dropped-stage fade test against it.
    @location(7) local: vec3<f32>,
    // The airframe part (index in the drawn stack) the vertex's part belongs to; one per triangle.
    @location(8) @interpolate(flat) owner: f32,
};

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) explode: vec3<f32>,
    @location(3) edge: vec2<f32>,
    @location(4) state: f32,
    @location(5) material: f32,
    @location(6) system: f32,
    @location(7) layer: f32,
    @location(8) owner: f32,
) -> VsOut {
    var out: VsOut;
    let local = position + explode * u.params.z;
    let world = (inst.model * vec4<f32>(local, 1.0)).xyz;
    out.clip = u.view_proj * vec4<f32>(world, 1.0);
    // The fragment shader normalises it (a zero edge normal stays zero here, not NaN).
    out.normal = (inst.model * vec4<f32>(normal, 0.0)).xyz;
    out.world = world;
    out.local = local;
    out.edge = edge;
    out.state = state;
    out.material = material;
    out.system = system;
    out.layer = layer;
    out.owner = owner;
    return out;
}

const BODY = 0;
const FIN = 1;
const ACCENT = 2;
const STRUCTURE = 3;
const CUT_FACE = 8;
const CUT_INTERIOR = 9;
const BG = 10;
const INK = 11;

// How far (physical px) a fragment of an airframe wall is from the fore or aft face of the part it belongs to; huge where the
// surface carries no end distances (bores, end faces, internals). The edge distances are mesh metres: the instance's scale (the
// replay draws a far-off rocket larger than life) turns them into world metres before the pixels per metre do.
fn seam_distance(edge: vec2<f32>) -> f32 {
    return min(edge.x, edge.y) * length(inst.model[0].xyz) * u.screen.x;
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let mode = i32(u.params.x + 0.5);
    let reveal = u.params.y > 0.5;
    // Skin (6) is shaded as shell (0).
    var layer = i32(in.layer + 0.5);
    let skin = layer == 6;
    if skin {
        layer = 0;
    }
    let sys = i32(in.system + 0.5);
    let ghosted = mode == 2 || (reveal && mode == 0);
    let accent = u.colors[ACCENT].rgb;

    // A body of the replay's recovery rig draws only its own parts of the shared mesh, with everything mounted in them (an
    // avionics bay's coupler shoulders reach into the tubes either side).
    if in.owner < inst.parts.x - 0.5 || in.owner > inst.parts.y + 0.5 {
        discard;
    }

    // Cutaway: the wedge is removed from the airframe and the internals (fins and cord stay).
    if mode == 1 && u.cut.w > 0.5 && (layer == 0 || layer == 2) {
        let l = length(in.local.xy);
        if l > 1.0e-6 && dot(in.local.xy / l, u.cut.xy) > u.cut.z {
            discard;
        }
    }

    var n = normalize(in.normal);
    if !front {
        n = -n;
    }
    var view = u.view_dir.xyz;
    if u.eye.w > 0.5 {
        view = normalize(u.eye.xyz - in.world);
    }
    let facing = clamp(dot(n, view), 0.0, 1.0);
    // Faces turned from the light stay at 93 % of the shell colour, so a light-theme shell reads silver (the kit's flat 185/194/205).
    let lit = 0.93 + 0.07 * max(dot(n, u.light_dir.xyz), 0.0);
    let rim = mix(0.45, 1.0, smoothstep(0.0, 0.55, facing));

    // Part states: 0 normal, 1 ghost (dragged in: pulled towards the accent), 2 hovered (a little brighter), 3 selected
    // (the silhouette edge tinted accent, like an outline), 4..5 flashing (just dropped or edited, strength state - 4), 6..7
    // flashing and selected (strength state - 6).
    var base = vec3<f32>(0.0);
    var alpha = 1.0;
    var shaded = true;

    if layer == 3 {
        // A cut wall: diagonal hatching in cut-face over the shell colour, in screen space (design/components/InsideViews).
        let spacing = 5.0 * u.screen.y;
        let p = (in.clip.x + in.clip.y) / spacing;
        let line = smoothstep(0.30, 0.38, abs(fract(p) - 0.5) * 2.0 - 0.0);
        base = mix(u.colors[BODY].rgb, u.colors[CUT_FACE].rgb, 1.0 - line);
        shaded = false;
    } else if layer == 4 {
        // A cut solid: flat in its system colour.
        base = u.colors[STRUCTURE + sys].rgb;
        shaded = false;
    } else if layer == 0 {
        // X-ray's shell is a faint pane: nothing but its rim says where one section ends and the next begins, so each part's
        // ends are stroked as rings (see the end of main). The far side of a ring is kept too; every other far face is dropped.
        let ring_halo = 1.0 - smoothstep(1.5, 2.7, seam_distance(in.edge) / max(u.screen.y, 1.0));
        // material 2 marks the bore: the inner surface of a hollow shell, which faces the axis.
        let bore = in.material > 1.5;
        if (!front || bore) && mode == 1 {
            // The inside of the retained half-shell seen through the cut: the shell colour a little in shade, so the half reads
            // as a lit pale shell with the internals opened above it (the design kit's InsideViews 02).
            base = mix(u.colors[BODY].rgb, u.colors[CUT_INTERIOR].rgb, 0.3) * (0.78 + 0.22 * lit);
        } else if ghosted {
            if !front && ring_halo <= 0.0 {
                discard;
            }
            base = u.colors[BODY].rgb;
            alpha = select(0.0, 0.10 + 0.75 * pow(1.0 - facing, 2.0), front);
            if bore {
                alpha = alpha * 0.5;
            }
        } else if bore {
            // Looking into an open end: the bore is the body colour in shade.
            base = mix(u.colors[BODY].rgb, u.colors[CUT_INTERIOR].rgb, 0.45);
        } else {
            base = u.colors[BODY].rgb;
        }
    } else if layer == 1 {
        if mode == 1 || mode == 2 || mode == 3 {
            base = u.colors[STRUCTURE + 1].rgb;
            if mode == 2 {
                alpha = 0.22 + 0.6 * pow(1.0 - facing, 1.6);
            }
        } else {
            base = mix(u.colors[BODY].rgb, u.colors[FIN].rgb, in.material);
        }
    } else {
        // Internal solids (2) and cord (5): system colours; plain grey from outside in Solid (the motor's nozzle end), a little
        // in shade as it sits down a bore.
        if mode == 0 && !reveal {
            base = u.colors[FIN].rgb * 0.8;
        } else {
            base = u.colors[STRUCTURE + sys].rgb;
        }
    }

    if in.state > 2.5 {
        // Selected: the base colour is unchanged.
    } else if in.state > 1.5 {
        base = min(base * 1.1 + vec3<f32>(0.05), vec3<f32>(1.0));
    } else if in.state > 0.5 {
        base = u.colors[BODY].rgb * 0.62;
    }

    var c = base;
    if shaded {
        c = base * lit * rim;
    }
    if in.state > 2.5 {
        // A flashing part (state 4 + strength, or 6 + strength when it is also selected) gets a wider, stronger outline and a
        // soft accent pulse over its body, both fading with the strength.
        var pulse = 0.0;
        var weight = 1.0;
        if in.state > 5.5 {
            pulse = in.state - 6.0;
        } else if in.state > 3.5 {
            pulse = in.state - 4.0;
            weight = pulse;
        }
        let k = pow(1.0 - facing, 3.0 - 0.8 * pulse);
        c = mix(c, accent, min(0.7 + 0.3 * pulse, 1.0) * k * weight);
        c = mix(c, accent, 0.08 * pulse);
        alpha = max(alpha, 0.8 * k * weight);
    }
    if in.state > 0.5 && in.state < 1.5 {
        // A part being dragged in: a see-through grey body with an accent edge (design/components/ViewportOverlay).
        let k = pow(1.0 - facing, 2.0);
        c = mix(c, accent, k);
        // A parked ghost under the cursor or selected (state 1.25) is more opaque and a little brighter.
        let lit = in.state > 1.2;
        c = mix(c, accent, select(0.0, 0.25, lit));
        alpha = max(select(0.34, 0.62, lit), k);
    }

    // A thin bg-000 line (50 %) where stacked parts meet.
    if layer == 0 && front && !ghosted {
        let line = 1.0 - smoothstep(0.6, 1.4, seam_distance(in.edge));
        c = mix(c, u.colors[BG].rgb, 0.5 * line);
    }
    // The same seams in the see-through shell (X-ray, or a selected internal part's reveal): a ring of ink with a faint bg-000
    // halo round it, so it reads over the sky, the shell and the parts inside alike in either theme. The parts either side of a
    // joint each draw one, so a thin band shows as two rings. The far side of a ring is quieter, and so are the ends of a coupler
    // (inside the tubes it joins) beside the joints between airframe parts.
    if layer == 0 && ghosted {
        let d = seam_distance(in.edge) / max(u.screen.y, 1.0);
        let k = select(0.55, 1.0, front) * select(1.0, 0.5, skin);
        let halo = (1.0 - smoothstep(1.5, 2.7, d)) * k;
        let core = (1.0 - smoothstep(0.7, 1.5, d)) * k;
        let ring = select(u.colors[INK].rgb, accent, in.state > 0.5 && in.state < 1.5);
        c = mix(c, u.colors[BG].rgb, 0.6 * halo);
        alpha = max(alpha, 0.5 * halo);
        c = mix(c, ring, core);
        alpha = max(alpha, 0.9 * core);
    }
    // The instance's tint (a compared flight's colour), over the lit surface.
    c = mix(c, inst.tint.rgb, inst.tint.w);
    // Stages that have dropped away in the phase on show (aft of `params.w`) are faint.
    if in.local.z > u.params.w {
        alpha = alpha * 0.18;
    }
    return vec4<f32>(c * alpha, alpha);
}
