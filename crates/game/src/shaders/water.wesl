// SPDX-License-Identifier: Apache-2.0
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, globals, lights},
    shadows::fetch_directional_shadow,
};
@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::tone_mapping;

struct Water {
    origin: vec2<f32>,
    size: vec2<f32>,
    far_origin: vec2<f32>,
    far_size: vec2<f32>,
    haze: vec4<f32>,
    // xyz to the sun, w sky brightness
    sun: vec4<f32>,
    sun_colour: vec4<f32>,
    // turn of the sky, haze reach, 1 for a pond, share of mirror
    look: vec4<f32>,
    // Colour, then how soon the bottom is lost from sight
    shallow: vec4<f32>,
    deep: vec4<f32>,
    // Corner of the picture of the white water, 1 / its size, 1 where there is any
    surf: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> w: Water;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var near_h: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var far_h: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var waves: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var wave_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var foam_t: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var pano: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var pano_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(8) var mirror: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(9) var surf_t: texture_2d<f32>;

const PI = 3.14159265;

fn bilinear(t: texture_2d<f32>, uv: vec2<f32>) -> f32 {
    let dim = vec2<f32>(textureDimensions(t));
    let q = uv * dim - 0.5;
    let i = floor(q);
    let f = q - i;
    let top = vec2<i32>(dim) - 1;
    let a = clamp(vec2<i32>(i), vec2(0), top);
    let b = clamp(vec2<i32>(i) + 1, vec2(0), top);
    let h00 = textureLoad(t, a, 0).r;
    let h10 = textureLoad(t, vec2(b.x, a.y), 0).r;
    let h01 = textureLoad(t, vec2(a.x, b.y), 0).r;
    let h11 = textureLoad(t, b, 0).r;
    return mix(mix(h00, h10, f.x), mix(h01, h11, f.x), f.y);
}

fn land(xz: vec2<f32>) -> f32 {
    let uv = (xz - w.origin) / w.size;
    if all(uv > vec2(0.002)) && all(uv < vec2(0.998)) {
        return bilinear(near_h, uv);
    }
    let uf = (xz - w.far_origin) / w.far_size;
    if all(uf > vec2(0.0)) && all(uf < vec2(1.0)) {
        // Far samples sit on corners, not centres.
        let dim = vec2<f32>(textureDimensions(far_h));
        return bilinear(far_h, (uf * (dim - 1.0) + 0.5) / dim);
    }
    return -20.0;
}

fn sky(v: vec3<f32>) -> vec3<f32> {
    let turn = w.look.x + globals.time * 0.0006;
    let u = fract(atan2(v.x, -v.z) / (2.0 * PI) + 0.5 + turn);
    let up = asin(clamp(v.y, 0.0, 1.0)) / (PI * 0.5);
    return textureSampleLevel(pano, pano_s, vec2(u, clamp(1.0 - up, 0.002, 0.985)), 3.0).rgb * w.sun.w;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let away = distance(p, view.world_position);
    let v = (view.world_position - p) / away;
    let t = globals.time;
    let pond = w.look.z;
    let depth = max(p.y - land(p.xz), 0.0);

    let calm = mix(1.0, 0.45, pond);
    let a = textureSample(waves, wave_s, p.xz / 17.0 + vec2(0.017, 0.011) * t).xy;
    let b = textureSample(waves, wave_s, p.zx / 6.3 + vec2(-0.031, 0.024) * t).xy;
    let c = textureSample(waves, wave_s, p.xz / 71.0 + vec2(0.006, -0.008) * t).xy;
    let flat_far = 1.0 / (1.0 + away * 0.004);
    var tilt = ((a - 0.5) * 0.55 + (b - 0.5) * 0.45 + (c - 0.5) * 0.7) * calm;
    tilt *= mix(0.35, 1.0, smoothstep(0.0, 1.2, depth));
    let n = normalize(vec3(tilt.x * 0.8 * flat_far, 1.0, tilt.y * 0.8 * flat_far));

    // Clear and turquoise in the shallows, deep blue further out.
    let clear = exp(-depth * vec3(0.95, 0.30, 0.22) * (mix(1.0, 1.6, pond) * w.shallow.w));
    let shallow = w.shallow.rgb;
    let deep = w.deep.rgb;
    let patches = textureSample(waves, wave_s, p.xz / 260.0).x - 0.5;
    var body = mix(deep, shallow, exp(-depth * mix(0.20, 0.7, pond))) * (1.0 + patches * 0.5);

    let view_z = dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), vec4(p, 1.0));
    let lit = fetch_directional_shadow(0u, vec4(p, 1.0), vec3(0.0, 1.0, 0.0), view_z, in.position.xy);
    body *= mix(0.55, 1.0, lit) * (0.62 + 0.75 * max(w.sun.y, 0.0)) * mix(vec3(1.0), w.sun_colour.rgb, 0.5);

    let r = reflect(-v, n);
    var glass = sky(normalize(vec3(r.x, max(r.y, 0.015), r.z)));
    if w.look.w > 0.0 {
        // Small ripples smear the picture up and down; long swell only nudges it.
        let small = textureSample(waves, wave_s, p.xz / vec2(4.1, 2.3) + vec2(0.04, 0.05) * t).xy - 0.5;
        let near = 1.0 / (1.0 + away * 0.012);
        let screen = in.position.xy / view.viewport.zw + vec2(small.x * 0.030, small.y * 0.055 + tilt.y * 0.02) * (0.25 + near);
        var m = vec4(0.0);
        for (var i = -2; i <= 2; i++) {
            let at = screen + vec2(small.y * 0.004, 0.011) * f32(i);
            m += textureSampleLevel(mirror, pano_s, clamp(at, vec2(0.001), vec2(0.999)), 0.0) * 0.2;
        }
        // Nothing to show past the edge of the picture.
        let rim = min(min(screen.x, 1.0 - screen.x), min(screen.y, 1.0 - screen.y));
        glass = mix(glass, m.rgb / max(m.a, 0.01), m.a * 0.62 * smoothstep(0.0, 0.08, rim));
    }
    let f0 = 0.022;
    let facing = clamp(dot(n, v), 0.0, 1.0);
    // Waves keep a rough sea from turning into a flat mirror near the horizon.
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - facing, 5.0) * mix(0.34, 0.75, pond);

    let h = normalize(v + w.sun.xyz);
    let sharp = mix(420.0, 160.0, smoothstep(20.0, 600.0, away));
    let glint = pow(max(dot(n, h), 0.0), sharp) * 9.0 * lit;

    var colour = mix(body, glass, fresnel) + w.sun_colour.rgb * glint;
    var alpha = 1.0 - (clear.r * 0.45 + clear.g * 0.55) * 0.93;

    // Foam: a wash that breathes on the shore and a few lines rolling in.
    let grain = textureSample(foam_t, wave_s, p.xz / 5.5 + tilt * 0.1).r;
    let grain2 = textureSample(foam_t, wave_s, p.zx / 13.0 - vec2(0.01, 0.006) * t).r;
    let swell = sin(t * 0.8 + p.x * 0.05 + p.z * 0.04) * 0.5 + 0.5;
    let wash = smoothstep(0.32 + swell * 0.22, 0.02, depth);
    let roll = sin(depth * 3.4 + t * 0.9 + grain2 * 2.2) * 0.5 + 0.5;
    let lines = pow(roll, 9.0) * smoothstep(2.4, 0.3, depth) * smoothstep(0.0, 0.25, depth);
    var foam = clamp(wash * (0.55 + grain) + lines * (0.3 + grain * 1.2), 0.0, 1.0) * mix(1.0, 0.12, pond);
    let crest = smoothstep(0.62, 0.78, a.x + b.y * 0.35 + patches * 0.3) * grain2 * 0.35 * (1.0 - pond) * flat_far;
    foam = max(foam, crest * smoothstep(3.0, 9.0, depth));
    // White water: waves break on the rocks one after the other, and lace drifts between them.
    let at = (p.xz - w.surf.xy) * w.surf.z;
    if w.surf.w > 0.5 && all(at > vec2(0.0)) && all(at < vec2(1.0)) {
        let much = textureSampleLevel(surf_t, pano_s, at, 0.0).r;
        if much > 0.01 {
            let beat = sin(t * 0.7 + patches * 14.0 + grain2 * 3.0 + depth * 0.8) * 0.5 + 0.5;
            let full = much * (0.74 + 0.26 * beat);
            let lace = grain * 0.62 + grain2 * 0.38;
            // From far away the lace is one white.
            let broken = mix(smoothstep(0.92 - full, 1.22 - full, lace + a.x * 0.25), full * full, smoothstep(50.0, 260.0, away) * 0.8);
            colour = mix(colour, vec3(0.30, 0.52, 0.52) * mix(0.5, 1.0, lit), much * 0.45);
            alpha = max(alpha, much * 0.7);
            foam = max(foam, broken * smoothstep(0.02, 0.30, much));
        }
    }
    let white = vec3(1.0, 1.0, 0.99) * mix(0.62, 1.12, lit);
    colour = mix(colour, white, foam);
    alpha = max(max(alpha, foam), fresnel);
    // Melt into the beach.
    alpha *= smoothstep(0.0, 0.035, depth);

    let fog = 1.0 - exp(-away / w.look.y);
    colour = mix(colour, w.haze.rgb * w.sun.w, fog * 0.85);
@if(TONEMAP_IN_SHADER)
    colour = tone_mapping(vec4(colour, 1.0), view.color_grading).rgb;
    return vec4(colour * alpha, alpha);
}
