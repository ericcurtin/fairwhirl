// SPDX-License-Identifier: Apache-2.0
// Skin and hair: light bleeds softly past the edge of a shadow, and a face
// never sinks into the dark.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_bindings::mesh,
    mesh_view_bindings::{lights, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    shadows::fetch_directional_shadow,
};

struct Skin {
    // Soft edge, fill, sheen at the outline, light through hair
    look: vec4<f32>,
}

@if(BINDLESS) {
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage> skin_places: array<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<storage> skins: array<Skin>;
}
@else
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> skin: Skin;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(BINDLESS)
    let s = skins[skin_places[mesh[in.instance_index].material_and_lightmap_bind_group_slot & 0xffffu]];
@else
    let s = skin;
    var pbr = pbr_input_from_standard_material(in, is_front);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    // Fine lashes and brows stay dark although they are thinner than a pixel.
    pbr.material.base_color.a = min(pbr.material.base_color.a * 1.45, 1.0);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    if lights.n_directional_lights > 0u {
        let to = lights.directional_lights[0].direction_to_light;
        let sun = lights.directional_lights[0].color.rgb * view.exposure * 0.3183;
        let own = pbr.material.base_color.rgb;
        let nl = dot(pbr.N, to);
        let nv = clamp(dot(pbr.N, pbr.V), 0.0, 1.0);
        // Shadows of other things count, that of the skin on itself does not.
        let at = vec4(in.world_position.xyz + to * 0.03 + pbr.world_normal * 0.02, 1.0);
        let depth = dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), at);
        let open = fetch_directional_shadow(0u, at, to, depth, in.position.xy);
        let past = max(smoothstep(-0.5, 0.3, nl) * 0.45 - max(nl, 0.0), 0.0);
        var more = own * vec3(1.0, 0.40, 0.26) * past * s.look.x * mix(0.25, 1.0, open);
        more += own * vec3(1.0, 0.94, 0.90) * s.look.y * (0.55 + 0.45 * nv) * (1.0 - 0.6 * open * clamp(nl * 2.0, 0.0, 1.0));
        more += mix(own, vec3(1.0, 0.9, 0.8), 0.4 * s.look.w) * pow(1.0 - nv, 3.0) * s.look.z * mix(0.3, 1.0, open);
        more += own * pow(max(dot(-pbr.V, to), 0.0), 2.0) * s.look.w * (1.0 - nv * 0.6) * open;
        out.color = vec4(out.color.rgb + more * sun, out.color.a);
    }
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
