// SPDX-License-Identifier: Apache-2.0
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::{view, globals}};
@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::tone_mapping;

struct Sky {
    haze: vec4<f32>,
    // turn, brightness
    look: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> s: Sky;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var pano: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var pano_s: sampler;

const PI = 3.14159265;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let v = normalize(in.world_position.xyz - view.world_position);
    // Clouds drift slowly.
    let turn = s.look.x + globals.time * 0.0006;
    let u = fract(atan2(v.x, -v.z) / (2.0 * PI) + 0.5 + turn);
    let up = asin(clamp(v.y, -1.0, 1.0)) / (PI * 0.5);
    let c = textureSampleLevel(pano, pano_s, vec2(u, clamp(1.0 - up, 0.002, 0.997)), 0.0).rgb;
    let low = smoothstep(0.05, -0.01, up);
    let colour = vec4(mix(c, s.haze.rgb, low) * s.look.y, 1.0);
@if(TONEMAP_IN_SHADER)
    return tone_mapping(colour, view.color_grading);
@else
    return colour;
}
