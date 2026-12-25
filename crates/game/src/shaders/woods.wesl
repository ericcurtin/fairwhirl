// SPDX-License-Identifier: Apache-2.0
// Cards for far trees. They turn about their trunk to face the camera and
// show the side of the tree that is seen.
import bevy_pbr::render::{
    mesh_view_bindings::view,
    pbr_bindings::base_color_sampler,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    view_transformations::position_world_to_clip,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(101) var normals: texture_2d<f32>;

@vertex
fn vertex(input: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(input, input.instance_index);
    let base = v.position;
    let to = view.world_position.xz - base.xz;
    let far = length(vec3(to, view.world_position.y - base.y));
    let dir = to / max(length(to), 0.01);
    // A nearer tree is drawn as a model.
    if far < v.normal.y {
        out.position = vec4(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let right = vec3(dir.y, 0.0, -dir.x);
    let p = base + right * v.uv_b.x + vec3(0.0, v.uv_b.y, 0.0);
    let s = sin(v.normal.x);
    let c = cos(v.normal.x);
    // Which side of the tree is this?
    let own = vec2(dir.x * c - dir.y * s, dir.x * s + dir.y * c);
    let across = abs(own.x) > abs(own.y);
    let behind = select(own.y < 0.0, own.x < 0.0, across);
    var u = fract(v.uv.x * 8.0);
    let cell = floor(v.uv.x * 8.0) + select(0.0, 1.0, across);
    if behind {
        u = 1.0 - u;
    }
    out.uv = vec2((cell + u) / 8.0, v.uv.y);
    out.uv_b = vec2(v.normal.z, select(1.0, -1.0, behind));
    out.world_position = vec4(p, 1.0);
    out.position = position_world_to_clip(p);
    out.world_normal = vec3(dir.x, 0.0, dir.y);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = input.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let dir = normalize(in.world_normal);
    let right = vec3(dir.z, 0.0, -dir.x);
    var pbr = pbr_input_from_standard_material(in, true);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    let t = textureSample(normals, base_color_sampler, in.uv).xyz * 2.0 - 1.0;
    let n = normalize(right * t.x * in.uv_b.y + vec3(0.0, t.y, 0.0) + dir * t.z);
    pbr.N = n;
    pbr.world_normal = n;
    pbr.material.base_color = vec4(pbr.material.base_color.rgb * in.uv_b.x, 1.0);
    pbr.material.diffuse_transmission = 0.32;
    pbr.material.reflectance = vec3(0.15);
    pbr.diffuse_occlusion *= 0.85;
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
