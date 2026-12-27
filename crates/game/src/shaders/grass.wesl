// SPDX-License-Identifier: Apache-2.0
// Blades near the camera. One patch mesh is drawn many times; the field
// textures say how tall the grass is and where there is none.
import bevy_pbr::render::{
    pbr_types,
    pbr_types::pbr_input_new,
    mesh_functions,
    mesh_bindings::mesh,
    mesh_view_bindings::{view, globals},
    view_transformations::position_world_to_clip,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing, calculate_view},
};

struct Grass {
    origin: vec2<f32>,
    size: vec2<f32>,
    // direction x, z, strength, reach of the blades
    wind: vec4<f32>,
    // Colour factors. Then: mowing pattern, height of the rough
    fair: vec4<f32>,
    rough: vec4<f32>,
    // Where bare country begins and is complete, how much, how patchy
    reach: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> g: Grass;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var field_a: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var field_b: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var field_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var height_t: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var noise_t: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var noise_s: sampler;

struct In {
    @builtin(instance_index) instance: u32,
    // Root x, share of height, root z
    @location(0) position: vec3<f32>,
    // Sideways direction of the blade, scaled by half its width
    @location(1) normal: vec3<f32>,
    // Two random numbers
    @location(2) uv: vec2<f32>,
}

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec3<f32>,
    @location(3) up: f32,
    @location(4) @interpolate(flat) instance: u32,
}

fn height(xz: vec2<f32>) -> f32 {
    let q = xz - g.origin - 0.5;
    let i = floor(q);
    let f = q - i;
    let a = vec2<i32>(i);
    let top = vec2<i32>(textureDimensions(height_t)) - 1;
    let h00 = textureLoad(height_t, clamp(a, vec2(0), top), 0).r;
    let h10 = textureLoad(height_t, clamp(a + vec2(1, 0), vec2(0), top), 0).r;
    let h01 = textureLoad(height_t, clamp(a + vec2(0, 1), vec2(0), top), 0).r;
    let h11 = textureLoad(height_t, clamp(a + vec2(1, 1), vec2(0), top), 0).r;
    return mix(mix(h00, h10, f.x), mix(h01, h11, f.x), f.y);
}

@vertex
fn vertex(in: In) -> Out {
    var out: Out;
    let root = mesh_functions::get_world_from_local(in.instance)[3].xyz;
    let xz = root.xz + in.position.xz;
    let uv = (xz - g.origin) / g.size;
    let a = textureSampleLevel(field_a, field_s, uv, 0.0);
    let b = textureSampleLevel(field_b, field_s, uv, 0.0);
    let own = xz + g.origin * 7.3;
    let n1 = textureSampleLevel(noise_t, noise_s, own / 61.0, 0.0);
    let n2 = textureSampleLevel(noise_t, noise_s, own.yx / 13.0 + n1.xz * 0.4, 0.0);
    let n3 = textureSampleLevel(noise_t, noise_s, own / 4.3, 0.0);

    let fairway = a.x;
    let green = a.y;
    // Long grass grows up over a few metres, in a line that no ruler has drawn.
    let ragged = (n3.x - 0.5) * 1.8 + (n2.x - 0.5) * 1.6;
    let rough = smoothstep(1.7, 4.6, fairway + ragged) * smoothstep(1.4, 3.6, green + ragged * 0.4) * smoothstep(0.4, 3.4, a.w + ragged);
    let deep = smoothstep(16.0, 30.0, fairway);
    var tall = mix(0.032, mix(0.075, 0.12, n3.x) + deep * 0.14 * n1.x, rough);
    tall *= mix(1.0, g.rough.w, rough);
    let bare = smoothstep(g.reach.x, g.reach.y, fairway + (n1.x - 0.5) * 3.0) * smoothstep(7.0, 8.0, green) * smoothstep(5.0, 6.5, a.w);
    tall *= 1.0 - bare * (1.0 - g.reach.w) * step(0.6, g.reach.z);
    tall = mix(tall, 0.013, smoothstep(0.15, -0.15, min(fairway, a.w)));
    tall *= smoothstep(1.35, 1.6, green) * smoothstep(0.02, 0.22, a.z) * smoothstep(0.0, 0.25, b.x) * smoothstep(3.5, 6.0, b.y + (1.0 - b.w) * 4.0);
    let e = 0.5;
    let h = height(xz);
    let ground = normalize(vec3(h - height(xz + vec2(e, 0.0)), e, h - height(xz + vec2(0.0, e))));
    tall *= smoothstep(0.70, 0.84, ground.y);
    // The heights are known no further.
    let left = min(xz - g.origin, g.origin + g.size - xz);
    tall *= smoothstep(1.0, 5.0, min(left.x, left.y));
    let away = distance(vec3(xz.x, h, xz.y), view.world_position);
    // Blades sink into the ground towards the edge of the patch field.
    let keep = smoothstep(g.wind.w, g.wind.w * 0.55, away * (0.8 + in.uv.x * 0.4));
    tall *= keep * (0.65 + in.uv.y * 0.7);

    let up = in.position.y;
    let gust = textureSampleLevel(noise_t, noise_s, xz / 34.0 - g.wind.xy * globals.time * 0.09, 0.0).b;
    let sway = g.wind.xy * (0.12 + gust * 0.75) * g.wind.z + vec2(in.uv.x - 0.5, in.uv.y - 0.5) * 0.7;
    let lean = sway * up * up * tall;
    var p = vec3(xz.x, h, xz.y);
    p += in.normal * (1.0 - up * 0.85) * smoothstep(0.004, 0.02, tall);
    p += vec3(lean.x, tall * up - 0.006, lean.y);
    if tall < 0.004 {
        p.y -= 0.5;
    }

    out.world = p;
    out.position = position_world_to_clip(p);
    out.normal = normalize(ground + vec3(lean.x, 0.0, lean.y) * 2.0 + in.normal * 9.0);
    // Match the ground below so the blades grow out of it.
    let short_c = vec3(0.275, 0.43, 0.105) * g.fair.rgb;
    let rough_c = vec3(0.155, 0.29, 0.045) * g.rough.rgb;
    var stripe = smoothstep(-0.05, 0.05, sin(b.z * 0.4488) * 0.5);
    if g.fair.w > 2.5 {
        stripe = 0.35 + n2.x * 0.5;
    } else if g.fair.w > 1.5 {
        stripe = smoothstep(-0.25, 0.25, b.z);
    } else if g.fair.w > 0.5 {
        let q = vec2(xz.x + xz.y, xz.x - xz.y) * 0.318;
        stripe = (smoothstep(-0.05, 0.05, sin(q.x) * 0.5) + smoothstep(-0.05, 0.05, sin(q.y) * 0.5)) * 0.5;
    }
    let lane = smoothstep(-0.05, 0.05, sin(xz.x * 1.9) * 0.5);
    let on_short = 1.0 - rough;
    var c = mix(rough_c, short_c * mix(0.93, 1.13, select(stripe, lane, a.w < 0.3)), on_short);
    let warm = (n1.x - 0.5) * 0.55 * rough + (in.uv.x - 0.5) * 0.25;
    c *= vec3(1.0 + warm, 1.0 + warm * 0.25, 1.0 - warm * 0.9);
    c *= 0.86 + n2.x * 0.18 + (in.uv.y - 0.5) * 0.25;
    out.colour = c * mix(mix(0.42, 0.85, on_short), 1.22, up);
    out.up = up;
    out.instance = in.instance;
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = vec4(in.world, 1.0);
    pbr.world_normal = normalize(in.normal);
    pbr.N = pbr.world_normal;
    pbr.V = calculate_view(pbr.world_position, false);
    pbr.flags = mesh[in.instance].flags;
    pbr.material.base_color = vec4(in.colour, 1.0);
    pbr.material.perceptual_roughness = 0.72;
    pbr.material.reflectance = vec3(0.25);
    pbr.material.diffuse_transmission = 0.25;
    pbr.material.flags = pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    pbr.diffuse_occlusion = vec3(mix(0.6, 1.0, in.up));
    let c = apply_pbr_lighting(pbr);
    return main_pass_post_lighting_processing(pbr, c);
}
