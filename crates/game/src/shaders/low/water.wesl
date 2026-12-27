// SPDX-License-Identifier: Apache-2.0
// Water for the lowest quality: two looks at the waves.
import bevy_pbr::render::{
    mesh_view_bindings,
    mesh_view_bindings::{view, globals},
    forward_io::VertexOutput,
    shadows::fetch_directional_shadow,
};
@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::tone_mapping;

struct Water {
    origin: vec2<f32>,
    size: vec2<f32>,
    far_origin: vec2<f32>,
    far_size: vec2<f32>,
    haze: vec4<f32>,
    sun: vec4<f32>,
    sun_colour: vec4<f32>,
    look: vec4<f32>,
    // Colour, then how soon the bottom is lost from sight
    shallow: vec4<f32>,
    deep: vec4<f32>,
    // Corner of the picture of the white water, 1 / its size, 1 where there is any
    surf: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> w: Water;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var near_h: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var waves: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var wave_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var foam_t: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(9) var surf_t: texture_2d<f32>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let from_eye = view.world_position - p;
    let away = length(from_eye);
    let v = from_eye / away;
    let t = globals.time;
    let pond = w.look.z;

    // How deep it is, from the four nearest heights. Further out it is always deep.
    var depth = 20.0;
    let q = p.xz - w.origin - 0.5;
    if all(q > vec2(0.0)) && all(q < w.size - 2.0) {
        let i = vec2<i32>(q);
        let f = fract(q);
        let a = mix(textureLoad(near_h, i, 0).r, textureLoad(near_h, i + vec2(1, 0), 0).r, f.x);
        let b = mix(textureLoad(near_h, i + vec2(0, 1), 0).r, textureLoad(near_h, i + vec2(1, 1), 0).r, f.x);
        // The map of heights ends without a line.
        let rim = min(min(q.x, q.y), min(w.size.x - q.x, w.size.y - q.y) - 2.0);
        depth = mix(20.0, max(p.y - mix(a, b, f.y), 0.0), clamp(rim * 0.04, 0.0, 1.0));
    }

    let wave = textureSample(waves, wave_s, p.xz / 17.0 + vec2(0.017, 0.011) * t).xy - 0.5;
    let broad = textureSample(waves, wave_s, p.zx / 83.0 + vec2(0.006, -0.008) * t).xy - 0.5;
    let near = 1.0 / (1.0 + away * 0.004);
    let tilt = (wave * 0.65 + broad * 0.75) * near;
    let n = normalize(vec3(tilt.x, 1.0, tilt.y));
    let facing = clamp(dot(n, v), 0.0, 1.0);
    let slant = 1.0 - facing;
    let fresnel = 0.022 + slant * slant * slant * slant * slant * mix(0.33, 0.73, pond);

    // Clear and turquoise in the shallows, deep blue further out.
    var body = mix(w.deep.rgb, w.shallow.rgb, exp(-depth * mix(0.20, 0.7, pond))) * (1.0 + broad.x * 0.6 + wave.y * 0.2);
    body *= (0.62 + 0.75 * max(w.sun.y, 0.0)) * mix(vec3(1.0), w.sun_colour.rgb, 0.5);
    // Its mirror picture of the sky is the haze above the horizon and the blue further up.
    let up = clamp(reflect(-v, n).y, 0.0, 1.0);
    let glass = mix(w.haze.rgb, w.haze.rgb * vec3(0.42, 0.62, 0.92), sqrt(up)) * w.sun.w;
    let shine = max(dot(n, normalize(v + w.sun.xyz)), 0.0);
    var colour = mix(body, glass, fresnel) + w.sun_colour.rgb * (exp2((shine - 1.0) * 420.0) * 7.0);
    var alpha = 1.0 - 0.93 * exp(-depth * mix(0.55, 0.88, pond) * w.shallow.w);

    // A wash that breathes on the shore, and a line rolling in.
    if depth < 2.4 {
        let swell = sin(t * 0.8 + (p.x + p.z) * 0.05) * 0.11 + 0.43;
        let wash = clamp((swell - depth) * 3.0, 0.0, 1.0) * (1.05 + wave.y * 1.4);
        let roll = sin(depth * 3.4 + t * 0.9 + wave.x * 5.0) * 0.5 + 0.5;
        let line = roll * roll * roll * roll * roll * roll * clamp(1.15 - depth * 0.48, 0.0, 1.0) * clamp(depth * 4.0, 0.0, 1.0) * (0.75 + wave.y);
        let foam = clamp(wash + line, 0.0, 1.0) * mix(1.0, 0.12, pond);
        colour = mix(colour, vec3(1.1), foam);
        alpha = max(alpha, foam);
    }
    // White water on the rocks. Its pictures are only looked up where there is any.
    let at = (p.xz - w.surf.xy) * w.surf.z;
    if w.surf.w > 0.5 && all(abs(at - 0.5) < vec2(0.5)) {
        let much = textureSampleLevel(surf_t, wave_s, at, 0.0).r;
        if much > 0.01 {
            let lace = textureSampleLevel(foam_t, wave_s, p.xz / 9.0 + wave * 0.3, clamp(log2(away * 0.02), 0.0, 5.0)).r;
            let beat = sin(t * 0.7 + broad.x * 14.0 + depth * 0.8) * 0.19 + 0.81;
            let full = much * beat;
            // From far away the lace is one white.
            let broken = mix(clamp((lace + wave.x * 0.25 + full - 0.80) * 3.3, 0.0, 1.0) * clamp(much * 4.0, 0.0, 1.0), full * full, clamp(away * 0.004 - 0.2, 0.0, 0.8));
            colour = mix(mix(colour, vec3(0.30, 0.52, 0.52), much * 0.45), vec3(1.1), broken);
            alpha = max(alpha, max(much * 0.7, broken));
        }
    }
    // Melt into the beach.
    alpha = max(alpha, fresnel) * clamp(depth * 28.0, 0.0, 1.0);
    colour = mix(colour, w.haze.rgb * w.sun.w, 0.85 - 0.85 * exp(-away / w.look.y));
@if(TONEMAP_IN_SHADER)
    colour = tone_mapping(vec4(colour, 1.0), view.color_grading).rgb;
    return vec4(colour * alpha, alpha);
}
