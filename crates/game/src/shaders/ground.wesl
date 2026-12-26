// SPDX-License-Identifier: Apache-2.0
// The course surface. Distance fields decide what grows where, so every edge
// stays sharp at any distance.
import bevy_pbr::render::{
    pbr_types,
    pbr_types::PbrInput,
    pbr_fragment::pbr_input_from_vertex_output,
    mesh_view_bindings::view,
};

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{VertexOutput, FragmentOutput};
@else
import bevy_pbr::render::{
    mesh_view_bindings::globals,
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@if(PREPASS_PIPELINE)
import bevy_render::globals::Globals;
@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;

struct Ground {
    origin: vec2<f32>,
    size: vec2<f32>,
    cup: vec2<f32>,
    cup_radius: f32,
    has_sea: f32,
    grid: f32,
    detail: f32,
    // 0 bands, 1 diamonds, 2 halves, 3 no pattern
    mowing: f32,
    // Strength of the beds in the rock
    bands: f32,
    // Colour factors. Then: height of the snow line
    fair: vec4<f32>,
    rough: vec4<f32>,
    sand: vec4<f32>,
    rock: vec4<f32>,
    cover: vec4<f32>,
    // Where the cover past the rough begins and is complete, how much, how patchy
    reach: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> g: Ground;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var field_a: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var field_b: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var field_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var colours: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var reliefs: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var layer_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var noise_t: texture_2d<f32>;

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

struct Layer {
    colour: vec3<f32>,
    // xz tilt of the surface
    tilt: vec2<f32>,
    rough: f32,
    ao: f32,
}

struct Slopes {
    dx: vec2<f32>,
    dy: vec2<f32>,
}

// Bumps are only looked up where they can be seen.
var<private> bumpy: bool = true;
// The level of a layer that repeats every metre.
@if(LOW)
var<private> fine: f32 = 0.0;

fn layer(i: i32, uv: vec2<f32>, scale: f32, d: Slopes) -> Layer {
    let q = uv / scale;
    // Without extra care for slanted looks both ways give the same picture, and this one is quicker.
@if(LOW)
    let c = textureSampleLevel(colours, layer_s, q, i, fine - log2(scale));
@if(!LOW)
    let c = textureSampleGrad(colours, layer_s, q, i, d.dx / scale, d.dy / scale);
    var r = vec4(0.5, 0.5, 0.92, 0.92);
    if bumpy {
        r = textureSampleGrad(reliefs, layer_s, q, i, d.dx / scale, d.dy / scale);
    }
    // Mown turf is warmer and less vivid than the pictures.
    var k = vec3(1.0);
    if i == FAIRWAY {
        k = vec3(1.05, 0.78, 1.6) * g.fair.rgb;
    } else if i == GREEN {
        k = vec3(1.24, 0.86, 1.9) * mix(vec3(1.0), g.fair.rgb, 0.7);
    } else if i == ROUGH {
        k = vec3(1.35, 0.92, 1.5) * g.rough.rgb;
    } else if i == SCRUB {
        k = g.cover.rgb;
    } else if i == SAND || i == SMOOTH {
        k = g.sand.rgb;
    } else if i == ROCK {
        k = g.rock.rgb;
    }
    return Layer(c.rgb * k, r.xy * 2.0 - 1.0, r.z, r.w);
}

fn blend(a: Layer, b: Layer, t: f32) -> Layer {
    return Layer(mix(a.colour, b.colour, t), mix(a.tilt, b.tilt, t), mix(a.rough, b.rough, t), mix(a.ao, b.ao, t));
}

fn edge(d: f32, soft: f32) -> f32 {
    return 1.0 - smoothstep(-soft, soft, d);
}

fn hue(c: vec3<f32>, warm: f32, light: f32) -> vec3<f32> {
    return c * light * vec3(1.0 + warm, 1.0 + warm * 0.25, 1.0 - warm * 0.9);
}

fn rock_at(p: vec3<f32>, k: vec3<f32>, s: f32, dpx: vec3<f32>, dpy: vec3<f32>) -> Layer {
    var a = Layer(vec3(0.0), vec2(0.0), 0.0, 0.0);
    var b = a;
    var c = a;
    if k.x > 0.02 {
        a = layer(ROCK, p.zy * vec2(1.0, -1.0), s, Slopes(dpx.zy, dpy.zy));
    }
    if k.y > 0.02 {
        b = layer(ROCK, p.xz, s, Slopes(dpx.xz, dpy.xz));
    }
    if k.z > 0.02 {
        c = layer(ROCK, p.xy * vec2(1.0, -1.0), s, Slopes(dpx.xy, dpy.xy));
    }
    return Layer(
        a.colour * k.x + b.colour * k.y + c.colour * k.z,
        vec2(a.tilt.x * k.x * 0.4 + b.tilt.x * k.y + c.tilt.x * k.z, b.tilt.y * k.y + a.tilt.x * k.x + c.tilt.x * k.z * 0.4),
        0.9,
        a.ao * k.x + b.ao * k.y + c.ao * k.z,
    );
}

fn rock_layer(p: vec3<f32>, n: vec3<f32>, macro_n: f32, away: f32) -> Layer {
    // Mostly from one side, and in one size, when it must be cheap.
    @if(LOW) let w = pow(abs(n), vec3(14.0));
    @if(!LOW) let w = max(pow(abs(n), vec3(4.0)) - 0.02, vec3(0.0));
    let k = w / (w.x + w.y + w.z);
    let dpx = dpdx(p);
    let dpy = dpdy(p);
    // Seen from far the picture is larger, or a cliff would show its repeats.
    @if(LOW) let wide = step(110.0, away);
    @if(!LOW) let wide = smoothstep(60.0, 170.0, away);
    var o = Layer(vec3(0.0), vec2(0.0), 0.0, 0.0);
    if wide < 1.0 {
        o = rock_at(p, k, 9.0, dpx, dpy);
    }
    if wide > 0.0 {
        o = blend(o, rock_at(p, k, 31.0, dpx, dpy), wide);
    }
    // Beds of warmer and paler stone.
    let band = sin(p.y * 1.15 + macro_n * 6.0) * 0.5 + 0.5;
    o.colour *= mix(vec3(1.0), mix(vec3(0.94, 0.84, 0.72), vec3(1.08, 1.04, 0.98), band), g.bands);
    // Dark and wet near the sea.
    if g.has_sea > 0.5 {
        let wet = 1.0 - smoothstep(0.25, 1.5 + macro_n, p.y);
        o.colour *= mix(1.0, 0.42, wet);
        o.rough = mix(o.rough, 0.35, wet);
    }
    return o;
}

// Shadows only need the depth. Many phones cannot leave out this step.
@if(PREPASS_PIPELINE && !NORMAL_PREPASS)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    var out: FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
    return out;
}

@if(!PREPASS_PIPELINE || NORMAL_PREPASS)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_vertex_output(in, is_front, false);
    let p = in.world_position.xyz;
    let xz = p.xz;
    let uv = (xz - g.origin) / g.size;
    let d = Slopes(dpdx(xz), dpdy(xz));
    let px = max(length(d.dx), length(d.dy));
    let away = distance(p, view.world_position);
    let mirrored = view.world_position.y < 0.0;

    let cup = distance(xz, g.cup);
    // Phones only skip hidden land when no pixel can drop out.
@if(!LOW) {
    // The mirror view is below the sea, so it must not see the seabed.
    if mirrored && p.y < 0.02 {
        discard;
    }
    if cup < g.cup_radius {
        discard;
    }
}

    let a = textureSampleLevel(field_a, field_s, uv, 0.0);
    let b = textureSampleLevel(field_b, field_s, uv, 0.0);
    var fairway = a.x;
    var green = a.y;
    var bunker = a.z;
    var tee = a.w;
    var path = b.x;
    var shore = b.y;
    let side = b.z;
    var beach = b.w;
    if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) {
        fairway = 90.0;
        green = 90.0;
        bunker = 90.0;
        tee = 90.0;
        path = 90.0;
@if(VERTEX_COLORS) {
        shore = in.color.r * 100.0;
        beach = in.color.g;
}
    }

@if(LOW)
    fine = log2(px * f32(textureDimensions(colours).x));
@if(LOW)
    let grain = log2(px * f32(textureDimensions(noise_t).x));
@if(LOW)
    let n1 = textureSampleLevel(noise_t, layer_s, xz / 61.0, grain - 5.93);
@if(LOW)
    let n2 = textureSampleLevel(noise_t, layer_s, xz.yx / 13.0, grain - 3.70);
@if(!LOW)
    let n1 = textureSampleGrad(noise_t, layer_s, xz / 61.0, d.dx / 61.0, d.dy / 61.0);
@if(!LOW)
    let n2 = textureSampleGrad(noise_t, layer_s, xz.yx / 13.0, d.dx.yx / 13.0, d.dy.yx / 13.0);
@if(!LOW)
    let n3 = textureSampleGrad(noise_t, layer_s, xz / 190.0, d.dx / 190.0, d.dy / 190.0);
@if(LOW)
    let n3 = n1.zxyw;
    let soft = max(0.05, px * 0.75);
    let frayed = (n2.x - 0.5) * 0.35;
    let normal = normalize(in.world_normal);

    // How much of each cover there is. What lies fully under another is skipped.
@if(!LOW)
    bumpy = away < 45.0;
@if(LOW)
    bumpy = false;
    let level = smoothstep(0.76, 0.86, normal.y);
    let cut = edge(fairway - 2.2 + frayed, soft + 0.08) * level;
    let mown = edge(fairway + frayed * 0.3, soft) * level;
    let on_tee = edge(tee, soft);
    let fringe = edge(green - 1.4, soft);
    let on_green = edge(green, soft);
    let in_sand = edge(bunker + frayed * 0.35, soft);
    let top = max(on_green, in_sand);

    var turf = Layer(vec3(0.0), vec2(0.0), 0.9, 1.0);
    if max(cut, fringe) > 0.0 && top < 1.0 {
        turf = layer(FAIRWAY, xz, 3.0, d);
    }

    // Rough first, everything else on top.
    var o = turf;
    if max(max(cut, on_tee), max(top, fringe)) < 1.0 {
@if(!LOW)
        let far_mix = smoothstep(14.0, 60.0, away);
@if(LOW)
        let far_mix = step(30.0, away);
        if far_mix < 1.0 {
            o = layer(ROUGH, xz, 2.0, d);
        }
        if far_mix > 0.0 {
            o = blend(o, layer(ROUGH, xz.yx, 11.0, Slopes(d.dx.yx, d.dy.yx)), far_mix);
        }
        o.colour = hue(o.colour, (n1.x - 0.5) * 0.55, 0.86 + n2.x * 0.18 + n3.x * 0.22);
        // What lies past the rough: dry patches in grass, or bare country with a clear edge.
        let ragged = (n1.x - 0.5) * mix(3.0, 22.0, g.reach.w) + (n2.x - 0.5) * 1.2;
        let round = smoothstep(7.0, mix(8.0, 20.0, g.reach.w), green) * smoothstep(5.0, 6.5, tee);
        let deep = smoothstep(g.reach.x, g.reach.y, fairway + ragged) * round;
        let spots = clamp(0.25 + n1.x * 0.9, 0.0, 0.85) * smoothstep(0.42, 0.62, n1.x + n2.x * 0.25);
        let dry = deep * g.reach.z * mix(1.0, spots, g.reach.w);
        if dry > 0.01 {
            var bare = layer(SCRUB, xz, 4.0, d);
            @if(LOW) let wide = 0.0;
            @if(!LOW) let wide = smoothstep(10.0, 60.0, away) * 0.62;
            if wide > 0.0 {
                bare = blend(bare, layer(SCRUB, xz.yx, 17.0, Slopes(d.dx.yx, d.dy.yx)), wide);
            }
            bare.colour *= 0.86 + n2.x * 0.10 + n3.x * 0.18;
            o = blend(o, bare, dry);
        }
    }

    // First cut and fairway. No mower climbs a steep bank.
    if cut > 0.0 {
        var first = turf;
        first.colour = hue(turf.colour, 0.0, 0.80);
        o = blend(o, first, cut);
    }
    let stripe_soft = max(0.035, px / 7.0);
    var s1 = smoothstep(-stripe_soft, stripe_soft, sin(side * 0.4488) * 0.5);
    if g.mowing > 2.5 {
        s1 = 0.35 + n2.x * 0.5;
    } else if g.mowing > 1.5 {
        s1 = smoothstep(-0.25, 0.25, side);
    } else if g.mowing > 0.5 {
        let q = vec2(xz.x + xz.y, xz.x - xz.y) * 0.318;
        let c1 = smoothstep(-stripe_soft, stripe_soft, sin(q.x) * 0.5);
        let c2 = smoothstep(-stripe_soft, stripe_soft, sin(q.y) * 0.5);
        s1 = (c1 + c2) * 0.5;
    }
    if mown > 0.0 {
        var f = turf;
        // Two mowing directions: blades leaning away shine, towards you are dark.
        // Seen flat from far away the light side would glow, so it calms down.
        let shine = mix(1.13, 1.0, smoothstep(50.0, 260.0, away));
        f.colour = hue(turf.colour, (n1.x - 0.5) * 0.16, mix(0.86, shine, s1) * (0.93 + n3.x * 0.14));
        o = blend(o, f, mown);
    }

    // Tee.
    if on_tee > 0.0 {
        var t = layer(FAIRWAY, xz, 2.4, d);
        let lane = smoothstep(-stripe_soft, stripe_soft, sin(xz.x * 1.9) * 0.5);
        t.colour = hue(t.colour, 0.0, mix(0.98, 1.16, lane));
        o = blend(o, t, on_tee);
    }

    // Path.
    let on_path = edge(path + frayed * 0.2, soft);
    if on_path > 0.0 {
        o = blend(o, layer(PATH, xz, 2.5, d), on_path * edge(-green + 1.0, 0.2) * edge(-tee, 0.2));
    }

    // The bed of a pond, with bare earth at the edge.
    if shore < 1.2 && p.y > 0.05 && beach < 0.01 {
        var mud = layer(WET, xz, 4.0, d);
        mud.colour *= mix(vec3(0.40, 0.40, 0.30), vec3(0.18, 0.22, 0.13), smoothstep(-0.2, -1.4, shore));
        o = blend(o, mud, edge(shore + 0.1 + (n2.x - 0.5) * 0.9, 0.35));
    }

    // Rock wherever it is steep, beach near the water.
    let steep = 1.0 - smoothstep(0.68, 0.80, normal.y + (n2.x - 0.5) * 0.16);
    if g.has_sea > 0.5 || steep > 0.0 || p.y > g.fair.w - 150.0 {
        let sandy = beach * edge(shore - 13.0 + (n1.x - 0.5) * 9.0, 1.6);
        if sandy > 0.0 {
            let wet = edge(p.y - 0.42 - (n1.x - 0.5) * 0.25, 0.16);
            let s = blend(layer(BEACH, xz, 4.0, d), layer(WET, xz, 4.0, d), wet);
            o = blend(o, s, sandy);
            o.rough = mix(o.rough, 0.38, wet * sandy);
        }
        // No mower climbs a cliff.
        let sheer = (1.0 - smoothstep(0.50, 0.62, normal.y)) * edge(-bunker + 1.0, 0.4);
        let stone = max(sheer, steep * (1.0 - mown) * edge(-green + 2.0, 0.6) * edge(-bunker + 1.0, 0.4) * (1.0 - sandy * 0.6));
        if stone > 0.0 {
            o = blend(o, rock_layer(p, normal, n1.x, away), stone);
        }
        let white = smoothstep(g.fair.w - 40.0, g.fair.w + 40.0, p.y + (n3.x - 0.5) * 160.0 + (n1.x - 0.5) * 30.0) * smoothstep(0.42, 0.66, normal.y);
        if white > 0.0 {
            o = blend(o, Layer(vec3(0.86, 0.90, 0.96), vec2(0.0), 0.7, 1.0), white);
        }
        if g.has_sea > 0.5 && p.y < 0.1 {
            let floor_l = layer(SEABED, xz, 7.0, d);
            o = blend(o, floor_l, smoothstep(0.1, -0.6, p.y) * mix(0.35, 1.0, beach));
        }
    }

    // Green with its fringe.
    if fringe > 0.0 {
        var f = turf;
        f.colour = hue(turf.colour, 0.0, 0.98);
        o = blend(o, f, fringe);
        if on_green > 0.0 {
            var s = layer(GREEN, xz, 1.5, d);
            let turn = vec2(xz.x * 0.94 + xz.y * 0.34, xz.y * 0.94 - xz.x * 0.34);
            let sx = smoothstep(-stripe_soft, stripe_soft, sin(turn.x * 2.6) * 0.5);
            let sy = smoothstep(-stripe_soft, stripe_soft, sin(turn.y * 2.6) * 0.5);
            s.colour = hue(s.colour, 0.0, 0.97 + 0.05 * sx + 0.045 * sy);
            s.tilt *= 0.5;
            // Trodden ring and shadow at the cup.
            s.colour *= mix(0.55, 1.0, smoothstep(g.cup_radius, g.cup_radius + 0.035, cup));
            o = blend(o, s, on_green);
        }
    }

@if(LOW) {
    // The cup is painted, because nothing can drop out here.
    o.colour *= smoothstep(g.cup_radius - 0.012, g.cup_radius, cup);
}

    // Bunkers: raked sand, darker under the lip.
    if in_sand > 0.0 {
        let deep_in = smoothstep(0.2, 1.6, -bunker);
        var s = blend(layer(SMOOTH, xz, 3.0, d), layer(SAND, xz, 2.6, d), deep_in * 0.85);
        s.colour *= mix(0.72, 1.0, smoothstep(0.0, 0.55, -bunker)) * 0.97;
        o = blend(o, s, in_sand);
    }
    // A bright cut edge of turf round the sand.
    let lip = edge(abs(bunker - 0.18) - 0.16, soft) * (1.0 - in_sand);
    o.colour *= 1.0 - lip * 0.22;

    // Slope grid for reading greens.
    var glow = vec3(0.0);
    if g.grid > 0.0 && green < 1.5 {
        let cell = abs(fract(xz) - 0.5);
        let w = max(px * 0.9, 0.006);
        let line = max(smoothstep(0.5 - w * 2.0, 0.5 - w, cell.x), smoothstep(0.5 - w * 2.0, 0.5 - w, cell.y));
        let fall = normal.xz / normal.y;
        let pct = length(fall) * 100.0;
        let tone = mix(vec3(0.25, 0.75, 1.0), mix(vec3(1.0, 0.85, 0.2), vec3(1.0, 0.25, 0.12), smoothstep(3.0, 5.5, pct)), smoothstep(1.0, 3.0, pct));
        // Beads run downhill along the grid.
        let run = vec2(fract(xz.x - globals.time * fall.x * 14.0), fract(xz.y - globals.time * fall.y * 14.0));
        let bead = max(
            smoothstep(0.16, 0.05, abs(run.x - 0.5)) * smoothstep(0.5 - w * 3.0, 0.5 - w, cell.y) * step(0.004, abs(fall.x)),
            smoothstep(0.16, 0.05, abs(run.y - 0.5)) * smoothstep(0.5 - w * 3.0, 0.5 - w, cell.x) * step(0.004, abs(fall.y)),
        );
        let fade = g.grid * edge(green, 0.4) * smoothstep(40.0, 18.0, away);
        o.colour = mix(o.colour, tone, line * 0.38 * fade);
        glow = tone * bead * 0.9 * fade;
    }

    let detail = g.detail * mix(1.0, 0.25, smoothstep(5.0, 70.0, away));
    let bump = normalize(normal + vec3(o.tilt.x, 0.0, -o.tilt.y) * detail);
    pbr.N = bump;
    pbr.world_normal = normal;
    pbr.material.base_color = vec4(o.colour, 1.0);
    pbr.material.perceptual_roughness = clamp(o.rough, 0.3, 1.0);
    pbr.material.reflectance = vec3(0.22);
    pbr.material.flags = pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    pbr.diffuse_occlusion = vec3(mix(1.0, o.ao, 0.7));

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
@if(NORMAL_PREPASS)
    out.normal = vec4(normal * 0.5 + vec3(0.5), 1.0);
}
@if(!PREPASS_PIPELINE) {
    out.color = apply_pbr_lighting(pbr);
    // Soft sheen of grass seen at a low angle against the light.
    let grassy = (1.0 - in_sand) * (1.0 - steep);
    let rim = pow(1.0 - clamp(dot(pbr.V, normal), 0.0, 1.0), 4.0);
    out.color = vec4(out.color.rgb * (1.0 + rim * 0.30 * grassy) + glow * out.color.g * 2.0 + glow * 0.2, out.color.a);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
}
    return out;
}
