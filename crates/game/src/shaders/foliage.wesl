// SPDX-License-Identifier: Apache-2.0
// Leaves and bark that move in the wind.
// Vertex colour: r sway, g phase, b light reaching the leaf.
import bevy_pbr::render::{
    mesh_functions,
    mesh_bindings::mesh,
    pbr_types,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, visibility_range_dither},
    view_transformations::position_world_to_clip,
};

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex};
@else
import bevy_pbr::render::{
    mesh_view_bindings::{globals, lights, view},
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@if(PREPASS_PIPELINE)
import bevy_render::globals::Globals;
@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;

struct Foliage {
    // wind x, z, strength, 1 for leaves
    wind: vec4<f32>,
    // colour scale, variation
    tint: vec4<f32>,
}

@if(BINDLESS) {
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage> foliage_places: array<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<storage> foliages: array<Foliage>;
}
@else
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> foliage: Foliage;

@vertex
fn vertex(input: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(input, input.instance_index);
@if(BINDLESS)
    let f = foliages[foliage_places[mesh[input.instance_index].material_and_lightmap_bind_group_slot & 0xffffu]];
@else
    let f = foliage;
    let m = mesh_functions::get_world_from_local(input.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(m, vec4(v.position, 1.0));
@if(VERTEX_COLORS) {
    let t = globals.time;
    let root = m[3].xz;
    let phase = v.color.g * 6.283 + root.x * 0.13 + root.y * 0.17;
    let gust = 0.55 + 0.45 * sin(t * 0.7 + root.x * 0.03 + root.y * 0.021);
    let slow = sin(t * 1.3 + phase * 0.4) * 0.5 + 0.6;
    let quick = sin(t * 4.7 + phase * 2.0 + v.position.y * 1.7);
    let s = v.color.r * v.color.r * f.wind.z * gust;
    p.x += (f.wind.x * slow * 0.30 + quick * 0.035 * f.wind.w) * s;
    p.z += (f.wind.y * slow * 0.30 + quick * 0.030 * f.wind.w) * s;
    p.y += quick * 0.03 * s * f.wind.w;
}
    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(!PREPASS_PIPELINE)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, input.instance_index);
@if(PREPASS_PIPELINE && NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, input.instance_index);
@if(VERTEX_TANGENTS && !PREPASS_PIPELINE)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(m, v.tangent, input.instance_index);
@if(VERTEX_TANGENTS && PREPASS_PIPELINE && NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(m, v.tangent, input.instance_index);
@if(MOTION_VECTOR_PREPASS)
    out.previous_world_position = p;
@if(VERTEX_COLORS)
    out.color = v.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = input.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(input.instance_index, m[3]);
    return out;
}

@if(!PREPASS_PIPELINE && GLOW)
// Sun that comes through the leaves of a crown: most at its edge, and when looking into the light.
fn glow(leaf: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let sun = &lights.directional_lights[0];
    let to = (*sun).direction_to_light.xyz;
    let behind = clamp(0.35 - dot(n, to), 0.0, 1.0);
    let into = pow(clamp(-dot(v, to), 0.0, 1.0), 3.0);
    let edge = 1.0 - abs(dot(n, v));
    let much = behind * (0.24 + 1.2 * into * edge * edge);
    return leaf * vec3(1.35, 1.15, 0.45) * (*sun).color.rgb * (view.exposure * much / 3.14159);
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(in_v: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = in_v;
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var ao = 1.0;
    var phase = 0.5;
@if(VERTEX_COLORS) {
    ao = in.color.b;
    phase = in.color.g;
    in.color = vec4(1.0);
}
@if(BINDLESS)
    let f = foliages[foliage_places[mesh[in.instance_index].material_and_lightmap_bind_group_slot & 0xffffu]];
@else
    let f = foliage;
    let leaf = f.wind.w;
    // Crown normals point outwards already, so the back of a leaf keeps them.
    var pbr = pbr_input_from_standard_material(in, is_front || leaf > 0.5);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    let vary = (phase - 0.5) * f.tint.w;
    pbr.material.base_color = vec4(pbr.material.base_color.rgb * f.tint.rgb * vec3(1.0 + vary, 1.0 + vary * 0.3, 1.0 - vary), pbr.material.base_color.a);
    pbr.diffuse_occlusion *= mix(0.30, 1.0, ao);
    pbr.specular_occlusion *= ao * ao;
    if leaf > 0.5 {
        pbr.material.diffuse_transmission = 0.32;
        pbr.material.thickness = 0.0;
        pbr.material.reflectance = vec3(0.28);
        pbr.material.base_color = vec4(pbr.material.base_color.rgb * mix(0.62, 1.0, ao), pbr.material.base_color.a);
    }
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
@if(GLOW) {
    if leaf > 0.5 {
        out.color += vec4(glow(pbr.material.base_color.rgb, pbr.N, pbr.V) * mix(0.4, 1.0, ao), 0.0);
    }
}
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
