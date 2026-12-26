// SPDX-License-Identifier: Apache-2.0
// Cards for far trees. They turn about their trunk to face the camera and
// show the side of the tree that is seen.
import bevy_pbr::render::{
    mesh_view_bindings::{lights, view},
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

// Sun that comes through the leaves of a crown: most at its edge, and when looking into the light.
@if(GLOW)
fn glow(leaf: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let sun = &lights.directional_lights[0];
    let to = (*sun).direction_to_light.xyz;
    let behind = clamp(0.35 - dot(n, to), 0.0, 1.0);
    let into = pow(clamp(-dot(v, to), 0.0, 1.0), 3.0);
    let edge = 1.0 - abs(dot(n, v));
    let much = behind * (0.24 + 1.2 * into * edge * edge);
    return leaf * vec3(1.35, 1.15, 0.45) * (*sun).color.rgb * (view.exposure * much / 3.14159);
}

// Redder than green leaves, duller than autumn leaves and flowers.
@if(GLOW)
fn is_bark(c: vec3<f32>) -> f32 {
    return step(0.97 * c.g, c.r) * step(c.r, 2.6 * c.g) * step(c.b, 0.92 * c.g) * step(0.22 * c.r, c.b);
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let dir = normalize(in.world_normal);
    let right = vec3(dir.z, 0.0, -dir.x);
    var pbr = pbr_input_from_standard_material(in, true);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    let t = textureSample(normals, base_color_sampler, in.uv).xyz * 2.0 - 1.0;
    // The pictures hold how far a leaf looks away. Where nothing shines through leaves, trees
    // against the sun would be black with that.
    @if(GLOW) let near = -t.z;
    @if(!GLOW) let near = t.z;
    let n = normalize(right * t.x * in.uv_b.y + vec3(0.0, t.y, 0.0) + dir * near);
    pbr.N = n;
    pbr.world_normal = n;
    pbr.material.base_color = vec4(pbr.material.base_color.rgb * in.uv_b.x, 1.0);
    pbr.material.diffuse_transmission = 0.32;
    pbr.material.reflectance = vec3(0.15);
    pbr.diffuse_occlusion *= 0.85;
@if(GLOW)
    let bark = is_bark(pbr.material.base_color.rgb);
@if(GLOW) {
    // As bright as the models, measured from all sides. Trunks stand in the shade of their crown.
    pbr.material.base_color = vec4(pbr.material.base_color.rgb * mix(0.85, 0.68, bark), 1.0);
    pbr.material.reflectance = vec3(0.28);
    pbr.diffuse_occlusion *= 0.80;
}
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
@if(GLOW)
    out.color += vec4(glow(pbr.material.base_color.rgb, n, pbr.V) * (1.0 - bark), 0.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
