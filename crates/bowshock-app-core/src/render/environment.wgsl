
// The procedural surroundings of the Simulate replay (`Scene::environment`), appended to body.wgsl (its `u` uniforms) and drawn
// first over the whole view. World -Z is up and the ground is the plane z = u.sky.z; ground coordinates are east = x,
// north = -y. Below the horizon: farmland (field plots, woods, roads), the cleared launch site with its pad at the origin, a faint
// metric grid whose spacing follows the pixel footprint, and distance haze; where the site has satellite imagery
// (`Scene::imagery`, u.imagery) it replaces the farmland. Above it: a sky darkening with height, a sun and a cloud deck seen from
// below or above. Colours are written as sRGB and converted to linear when the target wants it (u.sky.y).
// The ground writes its own depth so the mesh sorts against it; the sky stays at the far plane.

struct EnvOut {
    @builtin(position) clip: vec4<f32>,
    // The pixel's position in the view, -1..1 both ways (y up).
    @location(0) ndc: vec2<f32>,
};

struct EnvFrag {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// Height (m) of the cloud deck above the ground.
const CLOUD_HEIGHT: f32 = 1500.0;
// Distance (m) over which the haze takes about two thirds of a colour.
const HAZE: f32 = 14000.0;
// Farthest (m) the ground is traced.
const FAR: f32 = 400000.0;
// Towards the sun (world: east, -north, -up; normalised where used), high in the south-west.
const SUN: vec3<f32> = vec3<f32>(-0.42, 0.58, -0.70);
// Size (m) of a field plot along and across its rows, and the lattice's turn from the compass (rad).
const PLOT: vec2<f32> = vec2<f32>(340.0, 210.0);
const PLOT_TURN: f32 = 0.35;
// Radius (m) of the mown launch site round the pad.
const SITE: f32 = 320.0;
// Share of a level's side over which its imagery fades into the coarser level round it, so the seam never shows.
const IMAGERY_FADE: f32 = 0.06;

// The satellite imagery: one layer per level (finest first), its rows running south from the north-west corner, RGBA8 holding
// the sRGB colour premultiplied by its coverage. Group 1 of the environment pass, bindings 1 and 2 (the body's instance block is
// group 1, binding 0).
@group(1) @binding(1) var env_imagery_texture: texture_2d_array<f32>;
@group(1) @binding(2) var env_imagery_sampler: sampler;

@vertex
fn vs_environment(@builtin(vertex_index) i: u32) -> EnvOut {
    // One triangle covering the view.
    let ndc = vec2<f32>(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1));
    var out: EnvOut;
    out.clip = vec4<f32>(ndc, 0.5, 1.0);
    out.ndc = ndc;
    return out;
}

// A hash of an integer lattice point and a seed, 0..1.
fn env_hash(p: vec2<i32>, seed: u32) -> f32 {
    var h = (bitcast<u32>(p.x) * 0x8da6b343u) ^ (bitcast<u32>(p.y) * 0xd8163841u) ^ (seed * 0x9e3779b9u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) / 16777215.0;
}

// Smooth value noise at `p` (lattice units), 0..1.
fn env_noise(p: vec2<f32>, seed: u32) -> f32 {
    let i = floor(p);
    let f = p - i;
    let c = vec2<i32>(i);
    let w = f * f * (3.0 - 2.0 * f);
    let a = env_hash(c, seed);
    let b = env_hash(c + vec2<i32>(1, 0), seed);
    let d = env_hash(c + vec2<i32>(0, 1), seed);
    let e = env_hash(c + vec2<i32>(1, 1), seed);
    return mix(mix(a, b, w.x), mix(d, e, w.x), w.y);
}

// Texture that looks alike at every distance: six octaves of value noise at world-fixed wavelengths (powers of two metres) from
// a few pixels up, the finest fading out and a coarser one fading in as the footprint `fw` (m per pixel) grows, so zooming never
// pops and the pattern never swims. 0..1 around 0.5.
fn env_detail(g: vec2<f32>, fw: f32, seed: u32) -> f32 {
    let level = log2(max(fw, 1.0e-3) * 3.0);
    let base = floor(level);
    let k = level - base;
    var sum = 0.0;
    var norm = 0.0;
    for (var j = 0; j < 6; j++) {
        let wl = exp2(base + f32(j));
        var weight = pow(1.25, f32(j));
        if j == 0 {
            weight *= 1.0 - k;
        } else if j == 5 {
            weight *= k;
        }
        // Each wavelength has its own seed and a fixed turn, so octaves do not line up.
        let a = 0.7 * (base + f32(j));
        let q = vec2<f32>(g.x * cos(a) - g.y * sin(a), g.x * sin(a) + g.y * cos(a));
        sum += weight * env_noise(q / wl, seed + bitcast<u32>(i32(base) + j + 64));
        norm += weight;
    }
    return sum / norm;
}

// How much of a pixel a line `width` m wide covers at distance `d` m from its centre, the footprint `fw` m: an antialiased edge
// when it is wider than a pixel, thinned to its share of the pixel when not.
fn env_line(d: f32, width: f32, fw: f32) -> f32 {
    let w = max(width, fw);
    return (width / w) * (1.0 - smoothstep(0.5 * (w - fw), 0.5 * (w + fw), d));
}

// How much of a pixel the box of half-size `half` m round the origin covers at `g`.
fn env_box(g: vec2<f32>, half: f32, fw: f32) -> f32 {
    let d = abs(g) - vec2<f32>(half);
    let sd = length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
    return (1.0 - smoothstep(-0.5 * fw, 0.5 * fw, sd)) * clamp(2.0 * half / fw, 0.0, 1.0);
}

// The grid lines of spacing `s` m through the pad at `g`: coverage of the nearer east or north line, `fw` the footprint per axis.
fn env_grid_lines(g: vec2<f32>, s: f32, fw: vec2<f32>) -> f32 {
    let d = abs(fract(g / s + 0.5) - 0.5) * s;
    let px = d / max(fw, vec2<f32>(1.0e-4));
    let line = 1.0 - smoothstep(vec2<f32>(0.35), vec2<f32>(1.25), px);
    return max(line.x, line.y);
}

// The metric grid's coverage at `g`: spacings 1-2-5 x 10^n m, each appearing as its lines move 24 px apart and full from 72 px,
// so it always shows two or three levels and the fading ones never shimmer.
fn env_grid(g: vec2<f32>, fw2: vec2<f32>) -> f32 {
    let fw = max(max(fw2.x, fw2.y), 1.0e-4);
    let n = floor(log2(fw * 24.0) * 0.30103);
    let decade = pow(10.0, n);
    var steps = array<f32, 5>(2.0, 5.0, 10.0, 20.0, 50.0);
    var cover = 0.0;
    for (var k = 0; k < 5; k++) {
        let s = steps[k] * decade;
        let px = s / fw;
        let strength = smoothstep(24.0, 72.0, px) * (0.55 + 0.45 * smoothstep(72.0, 400.0, px));
        cover = max(cover, strength * env_grid_lines(g, s, fw2));
    }
    return cover;
}

// The satellite imagery at `g` (east, north, m), `gx` and `gy` its change to the next pixel across and down: the sRGB colour
// premultiplied by its coverage, and the coverage (0 where there is none). The levels are squares round the pad (u.imagery: the
// finest one's half side, how many, the ratio between them); each finer one is laid over the coarser ones and fades out towards
// its edge.
fn env_imagery(g: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> {
    var out = vec4<f32>(0.0);
    for (var k = i32(u.imagery.y) - 1; k >= 0; k--) {
        let side = 2.0 * u.imagery.x * pow(u.imagery.z, f32(k));
        let uv = vec2<f32>(g.x, -g.y) / side + 0.5;
        let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
        if edge <= 0.0 {
            continue;
        }
        let s = textureSampleGrad(env_imagery_texture, env_imagery_sampler, uv, k, vec2<f32>(gx.x, -gx.y) / side, vec2<f32>(gy.x, -gy.y) / side)
            * smoothstep(0.0, IMAGERY_FADE, edge);
        out = s + out * (1.0 - s.a);
    }
    // The extra finest level centred where the view looks (the layer after the concentric ones), over all of them.
    if u.focus.z > 0.0 {
        let side = 2.0 * u.focus.z;
        let uv = vec2<f32>(g.x - u.focus.x, -(g.y - u.focus.y)) / side + 0.5;
        let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
        if edge > 0.0 {
            let s = textureSampleGrad(env_imagery_texture, env_imagery_sampler, uv, i32(u.imagery.y), vec2<f32>(gx.x, -gx.y) / side, vec2<f32>(gy.x, -gy.y) / side)
                * smoothstep(0.0, IMAGERY_FADE, edge);
            out = s + out * (1.0 - s.a);
        }
    }
    return out;
}

// The finest imagery level that covers `g` (0 is the finest, as is the extra one round the view's focus), clear of its fading edge; the
// coarsest where none does.
fn env_level(g: vec2<f32>) -> f32 {
    if u.focus.z > 0.0 {
        let uv = vec2<f32>(g.x - u.focus.x, -(g.y - u.focus.y)) / (2.0 * u.focus.z) + 0.5;
        if min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)) >= IMAGERY_FADE {
            return 0.0;
        }
    }
    var level = f32(max(i32(u.imagery.y) - 1, 0));
    for (var k = i32(u.imagery.y) - 1; k >= 0; k--) {
        let side = 2.0 * u.imagery.x * pow(u.imagery.z, f32(k));
        let uv = vec2<f32>(g.x, -g.y) / side + 0.5;
        if min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)) >= IMAGERY_FADE {
            level = f32(k);
        }
    }
    return level;
}

// The ground's colour (sRGB) at `g` (east, north, m), `fw2` metres per pixel along each axis, `sat` the satellite imagery there
// (`env_imagery`): it covers the farmland and the site, under the pad and the grid.
fn env_ground(g: vec2<f32>, fw2: vec2<f32>, sat: vec4<f32>) -> vec3<f32> {
    let fw = max(max(fw2.x, fw2.y), 1.0e-4);
    let texture = env_detail(g, fw, 7u);

    // Field plots: a brick lattice turned off the compass, each plot its own crop, hedges between them.
    let cs = vec2<f32>(cos(PLOT_TURN), sin(PLOT_TURN));
    let q = vec2<f32>(g.x * cs.x - g.y * cs.y, g.x * cs.y + g.y * cs.x);
    let row = floor(q.y / PLOT.y);
    let shift = env_hash(vec2<i32>(i32(row), 17), 3u) * PLOT.x;
    let col = floor((q.x + shift) / PLOT.x);
    let local = vec2<f32>(q.x + shift - col * PLOT.x, q.y - row * PLOT.y);
    let id = vec2<i32>(i32(col), i32(row));
    let pick = env_hash(id, 5u);
    var crops = array<vec3<f32>, 6>(
        vec3<f32>(0.40, 0.49, 0.25),
        vec3<f32>(0.55, 0.52, 0.31),
        vec3<f32>(0.31, 0.40, 0.21),
        vec3<f32>(0.47, 0.40, 0.29),
        vec3<f32>(0.46, 0.54, 0.29),
        vec3<f32>(0.36, 0.45, 0.24),
    );
    var field = crops[min(u32(pick * 6.0), 5u)];
    // Crop rows 5 m apart in some plots, along or across the plot, while they are wider than a few pixels.
    let rows = env_hash(id, 9u);
    if rows > 0.45 {
        let along = select(local.x, local.y, rows > 0.72);
        let stripe = 0.5 + 0.5 * sin(along * 1.2566);
        field *= 1.0 + 0.10 * (stripe - 0.5) * (1.0 - smoothstep(0.6, 1.6, fw));
    }
    field *= 0.94 + 0.12 * env_hash(id, 6u);
    // Far away the plots are smaller than pixels: their average.
    let mean = vec3<f32>(0.42, 0.47, 0.27);
    field = mix(field, mean, smoothstep(PLOT.y / 12.0, PLOT.y / 3.0, fw));
    let edge = min(min(local.x, PLOT.x - local.x), min(local.y, PLOT.y - local.y));
    let hedge = env_line(edge, 4.0, fw);

    // Woods over the farmland, kilometres across.
    let land = env_noise(g / 6800.0, 11u) * 0.65 + env_noise(g / 2100.0, 12u) * 0.35;
    let wood = smoothstep(0.58, 0.63, land);
    let crowns = env_noise(g / 7.0, 13u) * (1.0 - smoothstep(1.0, 3.0, fw)) + 0.5 * smoothstep(1.0, 3.0, fw);
    let forest = vec3<f32>(0.19, 0.28, 0.16) * (0.8 + 0.4 * crowns);

    var c = mix(field, vec3<f32>(0.24, 0.31, 0.18), hedge * 0.8);
    c = mix(c, forest, wood);

    // Roads: every sixth row boundary and every 2.9 km across the rows, and the range road north-south through the site.
    let ry = abs(q.y - round(q.y / (PLOT.y * 6.0)) * PLOT.y * 6.0);
    let rx = abs(q.x - round(q.x / 2900.0) * 2900.0);
    let road = max(max(env_line(ry, 7.0, fw), env_line(rx, 7.0, fw)), env_line(abs(g.x), 5.0, fw) * smoothstep(SITE * 0.1, SITE * 0.1 + 1.0, abs(g.y)));
    c = mix(c, vec3<f32>(0.50, 0.49, 0.46), road);

    // The launch site: mown grass round the pad, then the imagery, a gravel apron (where there is no imagery) and the concrete
    // pad with its blast mark.
    let r = length(g);
    let site = 1.0 - smoothstep(SITE - 25.0, SITE + 25.0, r);
    c = mix(c, vec3<f32>(0.43, 0.50, 0.31), site * (1.0 - road));
    c = c * (1.0 - sat.a) + sat.rgb;
    c = mix(c, vec3<f32>(0.56, 0.53, 0.47), env_box(g, 12.0, fw) * (1.0 - sat.a));
    c = mix(c, vec3<f32>(0.70, 0.69, 0.66), env_box(g, 4.0, fw));
    let soot = (1.0 - smoothstep(0.2, 1.5, r)) * clamp(2.0 / fw, 0.0, 1.0);
    c = mix(c, vec3<f32>(0.36, 0.35, 0.33), 0.5 * soot);

    // Texture over the procedural ground. Imagery has its own: the grain is only a faint mottle that hides the blur of a pixel
    // smaller than the texel of the level showing (the finest one that covers `g`, `fw` m per pixel against that level's texel),
    // stronger the coarser that level is than the finest, never changing the mean colour and never louder than the photograph.
    let level = env_level(g);
    let finest = 2.0 * u.imagery.x / max(f32(textureDimensions(env_imagery_texture).x), 1.0);
    let texel = finest * pow(u.imagery.z, level);
    let magnified = 1.0 - smoothstep(0.25, 1.0, fw / texel);
    // Its wavelengths start at a quarter of the finest texel however close the eye, so the grain stays a visible mottle, not
    // sub-pixel dust.
    let grain = env_detail(g, max(fw, 0.25 * finest), 7u);
    // The octave sum sits close to 0.5 with a spread of about 0.1: +-3 % on the finest level, +-9 % from the third on.
    let strength = 0.3 * (1.0 + min(level, 2.0));
    c *= mix(0.84 + 0.32 * texture, 1.0 + strength * magnified * (grain - 0.5), sat.a);
    // The grid.
    c = mix(c, vec3<f32>(0.95, 0.96, 0.92), 0.28 * env_grid(g, fw2));
    return c;
}

// The sky's colour at the horizon from height `h` (m above the ground).
fn env_horizon(h: f32) -> vec3<f32> {
    return mix(vec3<f32>(0.60, 0.67, 0.75), vec3<f32>(0.47, 0.56, 0.70), smoothstep(0.0, 40000.0, h));
}

// The sky's colour (sRGB) along a ray climbing at `up` (sine of its elevation), `sun` the cosine of its angle to the sun, seen
// from `h` m above the ground.
fn env_sky(up: f32, sun: f32, h: f32) -> vec3<f32> {
    let zenith = mix(vec3<f32>(0.27, 0.42, 0.64), vec3<f32>(0.10, 0.18, 0.38), smoothstep(0.0, 40000.0, h));
    var c = mix(zenith, env_horizon(h), pow(1.0 - clamp(up, 0.0, 1.0), 3.0));
    let s = max(sun, 0.0);
    c += vec3<f32>(0.30, 0.26, 0.16) * (0.35 * pow(s, 10.0) + 0.5 * pow(s, 300.0));
    c = mix(c, vec3<f32>(1.0, 0.97, 0.88), smoothstep(0.99985, 0.99992, sun));
    return min(c, vec3<f32>(1.0));
}

// A cloud on the deck at `p` (east, north, m) seen with footprint `fw` (m per pixel), from below (`above` false) or above: its
// colour and cover.
fn env_cloud(p: vec2<f32>, fw: f32, above: bool) -> vec4<f32> {
    let fine = 1.0 - smoothstep(60.0, 240.0, fw);
    let n = env_noise(p / 4200.0, 21u) * 0.55 + env_noise(p / 1500.0, 22u) * 0.3 + mix(0.5, env_noise(p / 480.0, 23u), fine) * 0.15;
    let cover = smoothstep(0.55, 0.72, n);
    let thick = smoothstep(0.6, 0.85, n);
    var c = mix(vec3<f32>(0.86, 0.88, 0.91), vec3<f32>(0.66, 0.69, 0.75), thick);
    if above {
        c = mix(vec3<f32>(0.90, 0.91, 0.93), vec3<f32>(0.96, 0.96, 0.97), thick);
    }
    return vec4<f32>(c, cover);
}

// sRGB to linear, per channel.
fn env_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

// The cloud deck over `c`, the colour a ray from `origin` along unit `dir` reached `t_end` metres out, seen from `h` metres above
// the ground, a pixel spanning `angle` radians: the deck in front of whatever the ray reached.
fn env_cloud_deck(c: vec3<f32>, origin: vec3<f32>, dir: vec3<f32>, t_end: f32, h: f32, angle: f32) -> vec3<f32> {
    let up = -dir.z;
    let climb = select(up, 1.0e-6, abs(up) < 1.0e-6);
    let tc = (CLOUD_HEIGHT - h) / climb;
    if tc > 0.0 && tc < t_end && abs(up) > 1.0e-4 {
        let at = origin + dir * tc;
        let cloud = env_cloud(vec2<f32>(at.x + u.origin.x, -(at.y + u.origin.y)), tc * angle / max(abs(up), 0.02), h > CLOUD_HEIGHT);
        let alpha = 0.9 * cloud.a * exp(-tc / HAZE) * smoothstep(0.0, 0.05, abs(up));
        return mix(c, cloud.rgb, alpha);
    }
    return c;
}

@fragment
fn fs_environment(in: EnvOut) -> EnvFrag {
    // The pixel's ray: from the eye in perspective, parallel to the view from the eye plane when orthographic.
    let persp = u.eye.w > 0.5;
    let back = u.view_dir.xyz;
    let across = u.sky_right.xyz * (in.ndc.x * u.sky_right.w) + u.sky_up.xyz * (in.ndc.y * u.sky_up.w);
    let dir = select(-back, normalize(across - back), persp);
    let origin = select(u.eye.xyz + across, u.eye.xyz, persp);

    // Height of the eye over the ground, and how fast the ray climbs. The scene's coordinates are measured from `u.origin`
    // (the replay draws about the rocket it follows, see `Environment::origin`): the ground and its patterns are placed in the
    // environment's own frame, the depth is the scene's.
    let h = u.sky.z - (origin.z + u.origin.z);
    let up = -dir.z;
    let climb = select(up, 1.0e-6, abs(up) < 1.0e-6);
    // Over terrain an eye below the pad's level (in a valley) sees the terrain mesh, never the plane from underneath: sky there.
    let hits = h * up < 0.0 && !(u.imagery.w > 0.0 && h < 0.0);
    let tg = select(FAR, min(-h / climb, FAR), hits);
    let p = origin + dir * tg;
    let g = vec2<f32>(p.x + u.origin.x, -(p.y + u.origin.y));
    // Derivatives before any branch: the ground footprint per axis, its change across and down a pixel, and the angle a pixel
    // spans.
    let fw2 = fwidth(g);
    let gx = dpdx(g);
    let gy = dpdy(g);
    let angle = length(fwidth(dir));

    let height = max(h, 0.0);
    var c: vec3<f32>;
    var depth = 1.0;
    if hits {
        var ground = env_ground(g, fw2, env_imagery(g, gx, gy));
        if h < 0.0 {
            ground *= 0.5;
        }
        let haze = 1.0 - exp(-tg / HAZE);
        c = mix(ground, env_horizon(height) * 0.94, haze);
        let clip = u.view_proj * vec4<f32>(p, 1.0);
        // Where the terrain mesh lies over the plane (u.imagery.w its radius) it draws the ground: the plane keeps the far
        // depth so the mesh is never hidden under it, wherever the terrain dips below the pad's level.
        let under_terrain = u.imagery.w > 0.0 && length(g) < u.imagery.w;
        depth = select(clamp(clip.z / clip.w, 0.0, 1.0), 1.0, under_terrain);
    } else {
        c = env_sky(up, dot(dir, normalize(SUN)), height);
    }
    c = env_cloud_deck(c, origin, dir, tg, h, angle);

    if u.sky.y > 0.5 {
        c = env_linear(c);
    }
    var out: EnvFrag;
    out.color = vec4<f32>(c, 1.0);
    out.depth = depth;
    return out;
}

// Share of the light on the terrain that does not come straight from the sun.
const TERRAIN_AMBIENT: f32 = 0.45;

struct TerrainOut {
    @builtin(position) clip: vec4<f32>,
    // East and north of the pad (m).
    @location(0) g: vec2<f32>,
    // The point in the scene's coordinates.
    @location(1) scene: vec3<f32>,
    // The ground's normal (east, north, up).
    @location(2) normal: vec3<f32>,
};

// A point of the terrain mesh (`Scene::terrain`): `position` metres east, north and up from the pad, `normal` its surface's,
// placed in the environment's frame (world -Z up, ground plane at u.sky.z) and drawn about `u.origin` like everything else.
@vertex
fn vs_terrain(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>) -> TerrainOut {
    let scene = vec3<f32>(position.x, -position.y, u.sky.z - position.z) - u.origin.xyz;
    var out: TerrainOut;
    out.clip = u.view_proj * vec4<f32>(scene, 1.0);
    // The camera's near and far planes follow its target (100 m either side of it), which would clip the terrain: the mesh would end
    // short of the ground beside the eye and past 100 m beyond the target, and the flat plane (which has no relief, so it shows a
    // different ground, or none for an eye below the pad's level) would take over there. So the mesh is placed with a clip depth for
    // planes 5 cm and a thousand kilometres away (the view depth `w` is the same), and `fs_terrain` writes the depth the scene's own
    // planes give, held between near and far.
    if u.eye.w > 0.5 {
        out.clip.z = out.clip.w - 0.05;
    }
    out.g = position.xy;
    out.scene = scene;
    out.normal = normal;
    return out;
}

// The terrain: the ground's colour (imagery over the procedural farmland) lit by the sun on its slope (flat ground exactly as
// the plane around it), then the haze and the cloud deck along the ray from the eye, as the environment pass shades its plane.
struct TerrainFrag {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_terrain(in: TerrainOut) -> TerrainFrag {
    let fw2 = fwidth(in.g);
    let gx = dpdx(in.g);
    let gy = dpdy(in.g);
    let persp = u.eye.w > 0.5;
    let back = u.view_dir.xyz;
    // The ray reaching this point: from the eye, or from the eye plane when orthographic.
    let origin = select(in.scene + back * dot(u.eye.xyz - in.scene, back), u.eye.xyz, persp);
    let to = in.scene - origin;
    let tg = length(to);
    let dir = to / max(tg, 1.0e-6);
    let angle = length(fwidth(dir));
    let h = u.sky.z - (origin.z + u.origin.z);

    var c = env_ground(in.g, fw2, env_imagery(in.g, gx, gy));
    let sun = normalize(vec3<f32>(SUN.x, -SUN.y, -SUN.z));
    let lit = TERRAIN_AMBIENT + (1.0 - TERRAIN_AMBIENT) * max(dot(normalize(in.normal), sun), 0.0);
    c *= lit / (TERRAIN_AMBIENT + (1.0 - TERRAIN_AMBIENT) * sun.z);
    c = mix(c, env_horizon(max(h, 0.0)) * 0.94, 1.0 - exp(-tg / HAZE));
    c = env_cloud_deck(c, origin, dir, tg, h, angle);
    if u.sky.y > 0.5 {
        c = env_linear(c);
    }
    let clip = u.view_proj * vec4<f32>(in.scene, 1.0);
    var out: TerrainFrag;
    out.color = vec4<f32>(c, 1.0);
    // Short of 1, where the plane under the terrain writes its depth.
    out.depth = clamp(clip.z / clip.w, 0.0, 0.99999);
    return out;
}
