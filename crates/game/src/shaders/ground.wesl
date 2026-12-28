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
    // Corner of the picture of the wild land, 1 / its size. Then: walls of stacked turf
    wild: vec4<f32>,
    // Then: how often the pictures from BEACH on lie side by side in their layer
    path: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> g: Ground;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var field: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var field_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var colours: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var reliefs: texture_2d_array<f32>;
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

fn layer(i: i32, uv: vec2<f32>, tile: f32, d: Slopes) -> Layer {
    let scale = tile * select(1.0, g.path.w, i >= BEACH);
    let q = uv / scale;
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

// How much of a line of this half width is seen where one pixel is `px` wide.
fn line(d: f32, half: f32, px: f32) -> f32 {
    return (1.0 - smoothstep(half - px, half + px, abs(d))) * min(1.0, half * 2.0 / max(px, 1e-4));
}

fn rock_layer(p: vec3<f32>, n: vec3<f32>, macro_n: f32, away: f32) -> Layer {
    // From the side as long as there is one, so that the beds run along the slope.
    var w = max(pow(abs(n), vec3(4.0)) - 0.002, vec3(0.0));
    w.y *= smoothstep(0.84, 0.95, n.y);
    let k = w / (w.x + w.y + w.z);
    let dpx = dpdx(p);
    let dpy = dpdy(p);
    // Seen from far the picture is larger, or a cliff would show its repeats.
    let wide = smoothstep(60.0, 170.0, away);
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
    // Ledges: light on top of each bed, shade below the one above, and cracks from bed to bed.
    let along = select(p.x, p.z, abs(n.x) > abs(n.z));
    let wave = textureSampleGrad(noise_t, layer_s, vec2(along, p.y * 0.4) / 23.0, vec2(dpdx(along), dpx.y * 0.4) / 23.0, vec2(dpdy(along), dpy.y * 0.4) / 23.0).x;
    let blur = abs(dpx.y) + abs(dpy.y);
    let side = 1.0 - k.y;
    for (var i = 0; i < 2; i++) {
        let tall = select(1.7, 6.3, i == 1);
        let q = p.y / tall + wave * select(1.4, 0.9, i == 1) + macro_n * 1.5;
        let t = fract(q);
        let seen = side * clamp(1.4 - blur / tall * 2.5, 0.0, 1.0) * select(0.8, 1.0, i == 1);
        o.colour *= mix(1.0, mix(0.50, 1.12, smoothstep(0.0, 0.30, 1.0 - t)) * mix(0.86, 1.0, smoothstep(0.0, 0.10, t)), seen);
        // Each bed has cracks of its own.
        let own = fract(sin(floor(q) * 12.99) * 43758.5);
        let crack = textureSampleGrad(noise_t, layer_s, vec2(along, p.y * 0.35) / 8.0 + own, vec2(dpdx(along), dpx.y * 0.35) / 8.0, vec2(dpdy(along), dpy.y * 0.35) / 8.0).x;
        o.colour *= 1.0 - 0.55 * seen * line(crack - 0.5, 0.014, fwidth(crack) * 0.5) * smoothstep(5.0, 40.0, away);
    }
    // Dark and wet near the sea.
    if g.has_sea > 0.5 {
        let wet = 1.0 - smoothstep(0.25, 1.5 + macro_n, p.y);
        o.colour *= mix(1.0, 0.42, wet);
        o.rough = mix(o.rough, 0.35, wet);
    }
    return o;
}

// Sods laid on each other, seen from the side. `n` is noise from broad to fine.
fn turf_wall(p: vec3<f32>, normal: vec3<f32>, n: vec3<f32>) -> Layer {
    let dpx = dpdx(p);
    let dpy = dpdy(p);
    let across = abs(normal.x) > abs(normal.z);
    var o = layer(ROUGH, vec2(select(p.x, p.z, across), -p.y), 1.3, Slopes(vec2(select(dpx.x, dpx.z, across), -dpx.y), vec2(select(dpy.x, dpy.z, across), -dpy.y)));
    let q = p.y / 0.13 + n.x * 2.0 + n.y * 0.8;
    // From far the layers flow into one tone.
    let seen = clamp(1.3 - (abs(dpx.y) + abs(dpy.y)) / 0.13 * 1.6, 0.0, 1.0);
    let t = fract(q);
    let dry = fract(sin(floor(q) * 12.99) * 43758.5) * 0.5 + n.z * 0.5;
    o.colour = mix(o.colour, vec3(0.135, 0.108, 0.058), mix(0.50, 0.30 + 0.55 * dry, seen));
    o.colour *= mix(0.72, mix(0.36, 1.02, smoothstep(0.02, 0.42, t)), seen);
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
    // The mirror view is below the sea, so it must not see the seabed.
    if mirrored && p.y < 0.02 {
        discard;
    }
    if cup < g.cup_radius {
        discard;
    }

    let a = textureSampleLevel(field, field_s, uv, 0, 0.0);
    let b = textureSampleLevel(field, field_s, uv, 1, 0.0);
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

    // Every hole begins at zero: each has patches of its own. Long grass does the same.
    let own = xz + g.origin * 7.3;
    let n1 = textureSampleGrad(noise_t, layer_s, own / 61.0, d.dx / 61.0, d.dy / 61.0);
    // Shifted by the broad ones, or a small picture shows its repeats from above.
    let n2 = textureSampleGrad(noise_t, layer_s, own.yx / 13.0 + n1.xz * 0.4, d.dx.yx / 13.0, d.dy.yx / 13.0);
    let n3 = textureSampleGrad(noise_t, layer_s, own / 190.0, d.dx / 190.0, d.dy / 190.0);
    let n4 = textureSampleGrad(noise_t, layer_s, own / 4.7 + n1.zx + n2.xz * 0.3, d.dx / 4.7, d.dy / 4.7).x;
    let soft = max(0.05, px * 0.75);
    let frayed = (n2.x - 0.5) * 0.35;
    let normal = normalize(in.world_normal);

    // Past the end of the picture nobody can tell one grove from another.
    let at = (xz - g.wild.xy) * g.wild.z;
    let ends = smoothstep(0.47, 0.50, max(abs(at.x - 0.5), abs(at.y - 0.5)));
    let wild = mix(textureSampleLevel(wild_t, field_s, at, 0.0), vec4(n3.x, 0.0, 0.5, 0.0), ends);

    // How much of each cover there is. What lies fully under another is skipped.
    bumpy = away < 45.0;
    let level = smoothstep(0.76, 0.86, normal.y);
    let cut = max(edge(fairway - 2.2 + frayed, soft + 0.08), edge(tee - 1.4 + (n4 - 0.5) * 1.8 + frayed, 0.7)) * level;
    let mown = edge(fairway + frayed * 0.3, soft) * level;
    let on_tee = edge(tee, soft);
    let fringe = edge(green - 1.4, soft);
    let on_green = edge(green, soft);
    // Turf lies on top of a wall too.
    let in_sand = edge(bunker + frayed * 0.35 + g.wild.w * 0.6, soft);
    let top = max(on_green, in_sand);

    var turf = Layer(vec3(0.0), vec2(0.0), 0.9, 1.0);
    if max(cut, fringe) > 0.0 && top < 1.0 {
        turf = layer(FAIRWAY, xz, 3.0, d);
    }

    // Rough first, everything else on top.
    var o = turf;
    if max(max(cut, on_tee), max(top, fringe)) < 1.0 {
        let far_mix = smoothstep(14.0, 60.0, away);
        if far_mix < 1.0 {
            o = layer(ROUGH, xz, 2.0, d);
        }
        if far_mix > 0.0 {
            // Its blades would be as long as a man here, so only the patches of this picture are seen.
            let blur = max(1.0, 0.3 / px);
            o = blend(o, layer(ROUGH, xz.yx, 11.0, Slopes(d.dx.yx * blur, d.dy.yx * blur)), far_mix);
        }
        o.colour = hue(o.colour, (n1.x - 0.5) * 0.55, 0.86 + n2.x * 0.18 + n3.x * 0.22);
        // What lies past the rough: dry patches in grass, or bare country with a clear edge.
        let ragged = (n1.x - 0.5) * mix(3.0, 22.0, g.reach.w) + (n2.x - 0.5) * 1.2;
        let round = smoothstep(7.0, mix(8.0, 20.0, g.reach.w), green) * smoothstep(1.5, 13.0, tee + (n1.x - 0.5) * 8.0 + (n2.x - 0.5) * 3.0);
        let deep = smoothstep(g.reach.x, g.reach.y, fairway + ragged) * round;
        let spots = clamp(0.25 + n1.x * 0.9, 0.0, 0.85) * smoothstep(0.42, 0.62, n1.x + n2.x * 0.25);
        let dry = deep * g.reach.z * mix(1.0, max(spots, wild.b * 1.35), g.reach.w);
        // Nobody waters or mows the country.
        o.colour *= mix(vec3(1.0), vec3(1.10, 0.86, 0.72), deep * g.reach.w);
        if dry > 0.01 {
            var bare = layer(SCRUB, xz, 4.0, d);
            let wide = smoothstep(10.0, 60.0, away) * 0.62;
            if wide > 0.0 {
                bare = blend(bare, layer(SCRUB, xz.yx, 17.0, Slopes(d.dx.yx, d.dy.yx)), wide);
            }
            bare.colour *= 0.86 + n2.x * 0.10 + n3.x * 0.18;
            o = blend(o, bare, dry);
        }
        // Low scrub on open slopes.
        let maquis = smoothstep(0.44, 0.66, n4 * 0.55 + n2.x * 0.45 + (n1.x - 0.5) * 0.20) * deep * g.reach.w * (1.0 - wild.r) * smoothstep(12.0, 34.0, fairway);
        o.colour *= mix(vec3(1.0), vec3(0.46, 0.56, 0.50), maquis * 0.85);
        // Undergrowth and shade below the groves, darker and lighter by the bush.
        let shade = smoothstep(0.22, 0.55, wild.r + (n2.x - 0.5) * 0.35 + (n4 - 0.5) * 0.45);
        o.colour *= mix(vec3(1.0), vec3(0.56, 0.58, 0.60) * (0.45 + 1.1 * n4), shade);
        // Walls of old terraces follow the slope.
        if wild.a > 0.2 {
            let blur = (abs(dpdx(p.y)) + abs(dpdy(p.y))) / 2.4;
            let t = fract(p.y / 2.4 + n1.x * 1.6 + n2.x * 0.25);
            let kept = smoothstep(0.35, 0.60, wild.a + (n4 - 0.5) * 0.7 + (n2.x - 0.5) * 0.5);
            let wall = line(t - 0.5, 0.13, blur) * kept;
            o.colour *= 1.0 - 0.45 * kept * line(t - 0.30, 0.09, blur);
            if wall > 0.0 {
                var stones = layer(ROCK, vec2(xz.x + xz.y, p.y * 2.0), 5.0, Slopes(vec2(d.dx.x + d.dx.y, dpdx(p.y) * 2.0), vec2(d.dy.x + d.dy.y, dpdy(p.y) * 2.0)));
                stones.colour *= vec3(0.50, 0.46, 0.38);
                o = blend(o, stones, wall * 0.9);
            }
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
    let on_path = edge(path + frayed + (n4 - 0.5) * 0.5, soft + 0.20);
    if on_path > 0.0 {
        var gravel = layer(PATH, xz, 2.5, d);
        gravel.colour *= vec3(0.80, 0.72, 0.60) * g.path.rgb * (0.80 + n3.x * 0.22 + n4 * 0.18);
        o = blend(o, gravel, on_path * edge(-green + 1.0, 0.2) * edge(-tee, 0.2));
    }

    // The bed of a pond, with bare earth at the edge.
    if shore < 1.2 && p.y > 0.05 && abs(beach) < 0.01 {
        var mud = layer(WET, xz, 4.0, d);
        mud.colour *= mix(vec3(0.40, 0.40, 0.30), vec3(0.18, 0.22, 0.13), smoothstep(-0.2, -1.4, shore));
        o = blend(o, mud, edge(shore + 0.1 + (n2.x - 0.5) * 0.9, 0.35));
    }

    // Rock wherever it is steep, beach near the water.
    // Its edge is broken, with turf in the gaps.
    let rugged = (n2.x - 0.5) * 0.10 + (n4 - 0.5) * 0.14;
    let cliff = 1.0 - smoothstep(0.72, 0.755, normal.y + rugged);
    let bare_rock = max(wild.g, -beach) + rugged * 2.5;
    // Beside a fairway only a real cliff is bare.
    let steep = max(cliff, smoothstep(0.50, 0.60, bare_rock)) * edge(-fairway + 5.0, 2.0);
    let wild_side = edge(-fairway + 7.0, 3.0) * edge(-green + 4.0, 1.5) * edge(-tee + 11.0, 4.0) * edge(-bunker + 1.4, 0.6);
    // Scree and thin scrub between turf and rock.
    let scruff = max(1.0 - smoothstep(0.76, 0.85, normal.y + rugged * 1.5), smoothstep(0.24, 0.46, bare_rock)) * wild_side;
    if scruff > 0.01 {
        var scree = layer(SCRUB, xz, 5.0, d);
        scree.colour = mix(scree.colour * vec3(0.60, 0.60, 0.50), vec3(0.075, 0.105, 0.035), smoothstep(0.50, 0.68, n4 * 0.7 + n2.x * 0.3) * 0.75);
        o = blend(o, scree, scruff * 0.85);
    }
    if g.has_sea > 0.5 || steep > 0.0 || p.y > g.fair.w - 150.0 {
        // Sand lies at the foot of the land, not on its sides.
        let sandy = smoothstep(0.42, 0.54, beach + rugged) * edge(shore - 13.0 + (n1.x - 0.5) * 9.0, 0.9) * edge(p.y - 2.6 + (n2.x - 0.5) * 1.6, 0.35) * smoothstep(0.80, 0.88, normal.y);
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
            var rock = rock_layer(p, normal, n1.x, away);
            // Rock that lies in the grass is weathered, with lichen on it.
            rock.colour *= mix(vec3(0.60, 0.57, 0.52) * (0.70 + 0.6 * n4), vec3(0.80, 0.77, 0.73) * (0.72 + 0.36 * n3.x + 0.30 * n2.x), max(cliff, sheer));
            o = blend(o, rock, stone);
        }
        let white = smoothstep(g.fair.w - 40.0, g.fair.w + 40.0, p.y + (n3.x - 0.5) * 160.0 + (n1.x - 0.5) * 30.0) * smoothstep(0.42, 0.66, normal.y);
        if white > 0.0 {
            o = blend(o, Layer(vec3(0.86, 0.90, 0.96), vec2(0.0), 0.7, 1.0), white);
        }
        if g.has_sea > 0.5 && p.y < 0.1 {
            let floor_l = layer(SEABED, xz, 7.0, d);
            o = blend(o, floor_l, smoothstep(0.1, -0.6, p.y) * mix(0.35, 1.0, max(beach, 0.0)));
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

    // Bunkers: raked sand, darker under the lip.
    if in_sand > 0.0 {
        let deep_in = smoothstep(0.2, 1.6, -bunker);
        var s = blend(layer(SMOOTH, xz, 3.0, d), layer(SAND, xz, 2.6, d), deep_in * 0.85);
        s.colour *= mix(0.72, 1.0, smoothstep(0.0, 0.55, -bunker)) * 0.97;
        o = blend(o, s, in_sand);
    }
    // Faces of pot bunkers and upright banks.
    let sod = g.wild.w * (1.0 - smoothstep(0.80, 0.88, normal.y)) * max(edge(bunker - 0.1, 0.1), edge(shore - 2.6, 0.5));
    if sod > 0.0 {
        o = blend(o, turf_wall(p, normal, vec3(n1.x, n2.x, n4)), sod);
    }
    // A bright cut edge of turf round the sand.
    let lip = edge(abs(bunker - 0.18) - 0.16, soft) * (1.0 - in_sand) * (1.0 - g.wild.w);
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
    let grassy = (1.0 - in_sand) * (1.0 - steep) * (1.0 - sod);
    let rim = pow(1.0 - clamp(dot(pbr.V, normal), 0.0, 1.0), 4.0);
    out.color = vec4(out.color.rgb * (1.0 + rim * 0.30 * grassy) + glow * out.color.g * 2.0 + glow * 0.2, out.color.a);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
}
    return out;
}
