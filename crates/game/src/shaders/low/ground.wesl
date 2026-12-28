// SPDX-License-Identifier: Apache-2.0
// The course surface for the lowest quality. What changes slowly is worked out at the corners,
// and a pixel mixes two pictures at most.
import bevy_pbr::render::{mesh_functions, view_transformations::position_world_to_clip};

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex};
@else
import bevy_pbr::render::{
    mesh_view_bindings,
    mesh_view_bindings::{view, globals, lights},
    forward_io::{Vertex, decompress_vertex},
    shadows::fetch_directional_shadow,
};
@if(TONEMAP_IN_SHADER && !PREPASS_PIPELINE) import bevy_core_pipeline::tonemapping::tone_mapping;
@if(DISTANCE_FOG && !PREPASS_PIPELINE) import bevy_pbr::render::mesh_view_bindings::fog;

struct Ground {
    origin: vec2<f32>,
    size: vec2<f32>,
    cup: vec2<f32>,
    cup_radius: f32,
    has_sea: f32,
    grid: f32,
    detail: f32,
    mowing: f32,
    bands: f32,
    fair: vec4<f32>,
    rough: vec4<f32>,
    sand: vec4<f32>,
    rock: vec4<f32>,
    cover: vec4<f32>,
    reach: vec4<f32>,
    // Corner of the picture of the wild land, 1 / its size. Then: walls of stacked turf
    wild: vec4<f32>,
    path: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> g: Ground;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var field: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var field_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var colours: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var layer_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var noise_t: texture_2d<f32>;
// Groves, bare stone, dry meadows, terraces
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var wild_t: texture_2d<f32>;

const FAIRWAY = 0;
const ROUGH = 1;
const GREEN = 2;
const SAND = 3;
const SMOOTH = 4;
const BEACH = 5;
const ROCK = 6;
const SCRUB = 7;
const PATH = 8;
const SEABED = 9;
const WET = 10;

// Shadows only need the depth.
@if(PREPASS_PIPELINE)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    var out: FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
    return out;
}

@if(!PREPASS_PIPELINE) {
struct Out {
    @builtin(position) position: vec4<f32>,
    // Metres to the edge of fairway, green, bunker and tee
    @location(0) a: vec4<f32>,
    // Path, shore, side, beach
    @location(1) b: vec4<f32>,
    // Place, broad noise
    @location(2) p: vec4<f32>,
    // Normal, more broad noise
    @location(3) n: vec4<f32>,
    // Metres from the eye, sheen, groves, bare stone or dry meadow
    @location(4) e: vec4<f32>,
}

@vertex
fn vertex(input: Vertex) -> Out {
    var out: Out;
    let v = decompress_vertex(input, input.instance_index);
    let m = mesh_functions::get_world_from_local(input.instance_index);
    let p = mesh_functions::mesh_position_local_to_world(m, vec4(v.position, 1.0)).xyz;
    out.position = position_world_to_clip(p);
    let uv = (p.xz - g.origin) / g.size;
    out.a = textureSampleLevel(field, field_s, uv, 0, 0.0);
    out.b = textureSampleLevel(field, field_s, uv, 1, 0.0);
    if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) {
        out.a = vec4(90.0);
        out.b.x = 90.0;
@if(VERTEX_COLORS) {
        out.b.y = v.color.r * 100.0;
        out.b.w = v.color.g;
}
    }
    let to = view.world_position - p;
    let away = length(to);
    let broad = textureSampleLevel(noise_t, layer_s, (p.xz + g.origin * 7.3) / 61.0, 1.0 + log2(1.0 + away * 0.05));
    out.p = vec4(p, broad.x);
    // The land is never turned.
    out.n = vec4(v.normal, broad.z);
    let slant = 1.0 - clamp(dot(to, v.normal) / away, 0.0, 1.0);
    let wild = textureSampleLevel(wild_t, field_s, (p.xz - g.wild.xy) * g.wild.z, 0.0);
    // One number for two covers that exclude each other: stone below 0, dry above.
    out.e = vec4(away, slant * slant * slant * slant * 0.3, wild.r, wild.b - wild.g * 2.0);
    return out;
}

struct Cover {
    tint: vec3<f32>,
    layer: i32,
    uv: vec2<f32>,
    level: f32,
}

// What lies below and above, and how much of the upper one is seen.
var<private> low: Cover;
var<private> high: Cover;
var<private> share: f32;

fn put(layer: i32, tint: vec3<f32>, uv: vec2<f32>, level: f32, much: f32) {
    if share > 0.5 {
        low = high;
    }
    high = Cover(tint, layer, uv, level);
    share = much;
}

fn step_down(a: f32, b: f32, x: f32) -> f32 {
    return clamp((b - x) / (b - a), 0.0, 1.0);
}

fn hue(warm: f32, light: f32) -> vec3<f32> {
    return light * vec3(1.0 + warm, 1.0 + warm * 0.25, 1.0 - warm * 0.9);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let p = in.p.xyz;
    let xz = p.xz;
    let away = in.e.x;
    var a = in.a;
    var b = in.b;
    // Far land has too few corners for a path or a bunker.
    let uv = (xz - g.origin) / g.size;
    if away > 56.0 && all(abs(uv - 0.5) < vec2(0.5)) {
        a = textureSampleLevel(field, field_s, uv, 0, 0.0);
        b = textureSampleLevel(field, field_s, uv, 1, 0.0);
    }
    let fairway = a.x;
    let green = a.y;
    let bunker = a.z;
    let tee = a.w;
    let shore = b.y;
    let beach = b.w;
    let n1 = in.p.w - 0.5;
    let n3 = in.n.w;
    let dx = dpdx(xz);
    let dy = dpdy(xz);
    let wide = max(dot(dx, dx), dot(dy, dy));
    let px = sqrt(wide);
    // The level of a picture that repeats every metre
    let across = f32(textureDimensions(colours).x);
    let fine = 0.5 * log2(wide * across * across);
    let n2 = textureSample(noise_t, layer_s, (xz + g.origin * 7.3).yx / 13.0 + vec2(in.p.w, n3) * 0.4).x - 0.5;
    // How quickly an edge goes from one side to the other
    let quick = 0.5 / max(0.05, px * 0.75);
    let frayed = n2 * 0.35;

    let flat = clamp((in.n.y - 0.76) * 10.0, 0.0, 1.0);
    let cut = clamp(0.5 - min((fairway - 2.2 + frayed) * quick * 0.5, (tee - 1.4 + n2 * 1.8) * 0.8), 0.0, 1.0) * flat;
    let on_tee = clamp(0.5 - tee * quick, 0.0, 1.0);
    let fringe = clamp(0.5 - (green - 1.4) * quick, 0.0, 1.0);
    let in_sand = clamp(0.5 - (bunker + frayed * 0.35 + g.wild.w * 0.6) * quick, 0.0, 1.0);
    let turf = max(max(cut, on_tee), fringe);

    share = 0.0;
    if turf < 1.0 {
        let far = away > 30.0;
        let size = select(2.0, 11.0, far);
        low = Cover(vec3(1.35, 0.92, 1.5) * g.rough.rgb * hue(n1 * 0.55, 1.06 + n2 * 0.18 + (n3 - 0.5) * 0.22), ROUGH, select(xz, xz.yx, far) / size, select(fine - 1.0, max(fine - 3.459, 3.7), far));
        // What lies past the rough: undergrowth and shade below the groves, dry patches in grass, or bare country with a clear edge.
        let ragged = n1 * mix(3.0, 22.0, g.reach.w) + n2 * 1.2;
        let deep = smoothstep(g.reach.x, g.reach.y, fairway + ragged) * clamp((green - 7.0) * 0.3, 0.0, 1.0) * clamp((tee + n1 * 8.0 - 2.0) * 0.09, 0.0, 1.0);
        if deep > 0.0 {
            low.tint *= 1.0 + deep * g.reach.w * vec3(0.10, -0.14, -0.28);
            let spots = clamp(0.7 + n1 * 0.9, 0.0, 0.85) * smoothstep(0.42, 0.62, n1 + 0.625 + n2 * 0.25);
            put(SCRUB, g.cover.rgb * (1.0 + n2 * 0.10 + (n3 - 0.5) * 0.18), xz * 0.25, fine - 2.0, deep * g.reach.z * mix(1.0, max(spots, in.e.w * 1.35), g.reach.w));
        }
        low.tint *= 1.0 - clamp(in.e.z * 1.5 - 0.35 + n2, 0.0, 0.46);
        // Scree and thin scrub round the rock.
        let rim = clamp(-in.e.w * 2.5 - 0.6 + n2, 0.0, 1.0);
        low.tint *= 1.0 - rim * vec3(0.30, 0.46, 0.40);
        high.tint *= 1.0 - rim * vec3(0.30, 0.38, 0.44);
    }
    if turf > 0.0 {
        // First cut, then stripes, then what the green and the tee have of their own.
        var light = 0.80;
        let mown = clamp(0.5 - (fairway + frayed * 0.3) * quick, 0.0, 1.0) * flat;
        let soft = 0.5 / max(0.035, px / 7.0);
        if mown > 0.0 {
            var s = clamp(0.5 + sin(b.z * 0.4488) * soft * 0.5, 0.0, 1.0);
            if g.mowing > 2.5 {
                s = 0.6 + n2 * 0.5;
            } else if g.mowing > 1.5 {
                s = clamp(0.5 + b.z * 2.0, 0.0, 1.0);
            } else if g.mowing > 0.5 {
                let q = clamp(0.5 + sin(vec2(xz.x + xz.y, xz.x - xz.y) * 0.318) * soft * 0.5, vec2(0.0), vec2(1.0));
                s = (q.x + q.y) * 0.5;
            }
            // Seen flat from far away the light side would glow, so it calms down.
            light = mix(light, mix(0.86, 1.0 + 0.13 * step_down(50.0, 260.0, away), s) * (0.93 + n3 * 0.14), mown);
        }
        light = mix(light, 0.98 + 0.18 * clamp(0.5 + sin(xz.x * 1.9) * soft * 0.5, 0.0, 1.0), on_tee);
        light = mix(light, 0.98, fringe);
        put(FAIRWAY, vec3(1.05, 0.78, 1.6) * g.fair.rgb * hue(n1 * 0.16 * mown, light), xz / 3.0, fine - 1.585, turf);
    }
    if b.x < 1.0 {
        let on = clamp(0.5 - (b.x + n2 * 0.8) * quick, 0.0, 1.0) * step(1.0, green) * step(0.0, tee);
        if on > 0.0 {
            put(PATH, vec3(0.80, 0.72, 0.60) * g.path.rgb * (0.98 + n2 * 0.24), xz * 0.4, fine - 1.32, on);
        }
    }
    // The bed of a pond, with bare earth at the edge.
    if shore < 1.2 && p.y > 0.05 && abs(beach) < 0.01 {
        put(WET, mix(vec3(0.18, 0.22, 0.13), vec3(0.40, 0.40, 0.30), step_down(-0.2, -1.4, -shore - 1.6)), xz * 0.25, fine - 2.0, step_down(-0.25, 0.45, shore + n2 * 0.9));
    }
    let sandy = clamp((beach + n2 * 0.2 - 0.48) * 8.0 + 0.5, 0.0, 1.0) * step_down(-0.9, 0.9, shore - 13.0 + n1 * 9.0) * step_down(2.2, 3.0, p.y + n2 * 1.6);
    if sandy > 0.0 {
        let wet = p.y < 0.42 + n1 * 0.25;
        put(select(BEACH, WET, wet), vec3(1.0), xz * 0.25, fine - 2.0, sandy);
        if p.y < 0.1 {
            put(SEABED, vec3(1.0), xz / 7.0, fine - 2.8, step_down(-0.6, 0.1, p.y));
        }
    }
    // Rock wherever it is steep. Its picture lies on it from the side that suits best.
    let steep = max(step_down(0.71, 0.765, in.n.y + n2 * 0.16), clamp(max(-in.e.w * 6.0 - 5.0, -beach * 8.0 - 4.0) + n2 * 4.0, 0.0, 1.0)) * clamp(bunker * 1.25 - 0.75, 0.0, 1.0) * clamp(green * 0.83 - 1.17, 0.0, 1.0) * clamp(min(fairway * 0.4 - 1.2, tee * 0.7), 0.0, 1.0) * (1.0 - sandy * 0.6);
    if steep > 0.0 {
        let k = abs(in.n.xyz);
        let far = away > 110.0;
        let size = select(9.0, 31.0, far);
        var uv = xz;
        if in.n.y < 0.92 {
            uv = select(p.xy, p.zy, k.x > k.z) * vec2(1.0, -1.0);
        }
        // Beds of warmer and paler stone, dark and wet near the sea.
        let band = sin(p.y * 1.15 + n1 * 6.0) * 0.5 + 0.5;
        var tint = g.rock.rgb * mix(vec3(1.0), mix(vec3(0.94, 0.84, 0.72), vec3(1.08, 1.04, 0.98), band), g.bands);
        // Shade below each ledge.
        let bed = fract(p.y * 0.16 + n1 * 2.0);
        tint *= 0.62 + min(bed * 1.4, 0.48);
        // Rock that lies in the grass is weathered.
        tint *= vec3(0.86, 0.83, 0.79) - vec3(0.24, 0.26, 0.28) * clamp((in.n.y - 0.73) * 12.0, 0.0, 1.0);
        tint *= 1.0 - 0.58 * g.has_sea * step_down(0.25, 2.0 + n1, p.y);
        put(ROCK, tint, uv / size, fine - log2(size), steep);
    }
    if green < 0.5 {
        let on = clamp(0.5 - green * quick, 0.0, 1.0);
        let q = clamp(0.5 + sin(vec2(xz.x * 0.94 + xz.y * 0.34, xz.y * 0.94 - xz.x * 0.34) * 2.6) * (0.25 / max(0.035, px / 7.0)), vec2(0.0), vec2(1.0));
        // Trodden ring at the cup, and the cup itself, which is only painted here.
        let cup = distance(xz, g.cup) - g.cup_radius;
        let ring = mix(0.55, 1.0, clamp(cup * 28.0, 0.0, 1.0)) * clamp(1.0 + cup * 83.0, 0.0, 1.0);
        put(GREEN, vec3(1.24, 0.86, 1.9) * mix(vec3(1.0), g.fair.rgb, 0.7) * ((0.97 + 0.05 * q.x + 0.045 * q.y) * ring), xz / 1.5, fine - 0.585, on);
    }
    // Raked sand, darker under the lip, with a cut edge of turf round it.
    var lip = 1.0;
    if bunker < 0.6 {
        lip = 1.0 - clamp(0.5 - (abs(bunker - 0.18) - 0.16) * quick, 0.0, 1.0) * (1.0 - in_sand) * (0.22 - g.wild.w * 0.22);
        if in_sand > 0.0 {
            put(select(SMOOTH, SAND, bunker < -0.7), g.sand.rgb * mix(0.97, 0.70, step_down(0.0, 0.55, -bunker)), xz * 0.36, fine - 1.47, in_sand);
        }
    }
    // Faces of pot bunkers and upright banks: sods laid on each other.
    if g.wild.w > 0.0 && in.n.y < 0.88 && min(bunker, shore - 2.6) < 0.0 {
        let q = p.y / 0.13 + n1 * 2.0 + n2 * 0.8;
        let seen = clamp(1.3 - fwidth(p.y) * 12.0, 0.0, 1.0);
        let light = mix(0.72, 0.36 + 0.66 * clamp(fract(q) * 2.4, 0.0, 1.0), seen);
        put(ROUGH, vec3(1.45, 0.80, 0.98) * light, select(p.xy, p.zy, abs(in.n.x) > abs(in.n.z)) / 1.3, fine - 0.4, g.wild.w * step_down(0.80, 0.88, in.n.y));
        lip = 1.0;
    }

    var colour = vec3(0.0);
    if share < 1.0 {
        colour = textureSampleLevel(colours, layer_s, low.uv, low.layer, low.level).rgb * low.tint;
    }
    if share > 0.0 {
        colour = mix(colour, textureSampleLevel(colours, layer_s, high.uv, high.layer, high.level).rgb * high.tint, share);
    }
    colour *= lip;
    if p.y > g.fair.w - 150.0 {
        let white = smoothstep(g.fair.w - 40.0, g.fair.w + 40.0, p.y + (n3 - 0.5) * 160.0 + n1 * 30.0) * smoothstep(0.42, 0.66, in.n.y);
        colour = mix(colour, vec3(0.86, 0.90, 0.96), white);
    }

    // Slope grid for reading greens. Beads run downhill along it.
    var glow = vec3(0.0);
    if g.grid > 0.0 && green < 0.4 {
        let cell = abs(fract(xz) - 0.5);
        let w = max(px * 0.9, 0.006);
        let on = clamp((cell - 0.5) / w + 2.0, vec2(0.0), vec2(1.0));
        let fall = in.n.xz / in.n.y;
        let pct = length(fall) * 100.0;
        let tone = mix(vec3(0.25, 0.75, 1.0), mix(vec3(1.0, 0.85, 0.2), vec3(1.0, 0.25, 0.12), smoothstep(3.0, 5.5, pct)), smoothstep(1.0, 3.0, pct));
        let bead = clamp((0.16 - abs(fract(xz - globals.time * 14.0 * fall) - 0.5)) * 9.0, vec2(0.0), vec2(1.0)) * on.yx * step(vec2(0.004), abs(fall));
        let fade = g.grid * step_down(-0.4, 0.4, green) * step_down(18.0, 40.0, away);
        colour = mix(colour, tone, max(on.x, on.y) * 0.38 * fade);
        glow = tone * (max(bead.x, bead.y) * 0.9 * fade);
    }

    let sun = &lights.directional_lights[0];
    let face = dot(in.n.xyz, (*sun).direction_to_light);
    var lit = 0.0;
    if face > 0.0 {
        lit = face * 0.3183 * fetch_directional_shadow(0u, vec4(p, 1.0), in.n.xyz, -away, in.position.xy);
    }
    let sky = sky_light(in.n.xyz);
    let grassy = 1.0 + in.e.y * (1.0 - in_sand) * (1.0 - steep);
    var out = (colour * ((*sun).color.rgb * lit + sky) + sky * 0.03) * (view.exposure * grassy);
    out += glow * (out.g * 2.0 + 0.2);
    var seen = vec4(out, 1.0);
@if(DISTANCE_FOG)
    seen = vec4(mix(fog.base_color.rgb, out, exp(-away * fog.be.x)), 1.0);
@if(TONEMAP_IN_SHADER)
    return tone_mapping(seen, view.color_grading);
@else
    return seen;
}
}
