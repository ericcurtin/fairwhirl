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
    // Soft edge, fill, sheen at the outline, light through hair. Below zero: how much strong light is held back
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
    if s.look.w > 0.65 {
        // Loose hair: a strand turned away from us is lit like one that faces us, and its inner side is a little deeper.
        let facing = dot(pbr.N, pbr.V);
        pbr.N = normalize(pbr.N + pbr.V * (max(abs(facing), 0.2) - facing));
        pbr.world_normal = select(-pbr.world_normal, pbr.world_normal, is_front);
        pbr.material.base_color = vec4(pbr.material.base_color.rgb * select(vec3(0.80, 0.70, 0.56), vec3(1.0), is_front), pbr.material.base_color.a);
    }
    var out: FragmentOutput;
    if s.look.w < 0.0 && lights.n_directional_lights > 0u {
        // A low sun behind her leaves no grey glint on nose and lip.
        pbr.material.reflectance *= mix(0.12, 1.0, smoothstep(-0.35, 0.45, dot(pbr.V, lights.directional_lights[0].direction_to_light)));
    }
    out.color = apply_pbr_lighting(pbr);
    let plain = dot(out.color.rgb, vec3(0.3, 0.6, 0.1));
    if lights.n_directional_lights > 0u {
        let to = lights.directional_lights[0].direction_to_light;
        let sun = lights.directional_lights[0].color.rgb * view.exposure * 0.3183;
        let through = max(s.look.w, 0.0);
        let own = pbr.material.base_color.rgb;
        let nl = dot(pbr.N, to);
        let nv = clamp(dot(pbr.N, pbr.V), 0.0, 1.0);
        // Shadows of other things count, that of the skin on itself does not.
        let at = vec4(in.world_position.xyz + to * 0.03 + pbr.world_normal * 0.02, 1.0);
        let depth = dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), at);
        let open = fetch_directional_shadow(0u, at, to, depth, in.position.xy);
        // On satin skin only sun that truly arrives counts: the side of the nose may lie in its own shadow.
        let bright = plain / max(dot(own * sun, vec3(0.3, 0.6, 0.1)), 0.0001);
        let extra = max(bright - 0.14, 0.0);
        let real = select(open, open * smoothstep(0.2, 0.7, extra / max(nl, 0.05)), s.look.w < 0.0);
        let past = max(smoothstep(-0.5, 0.3, nl) * 0.45 - max(nl, 0.0), 0.0);
        // Fair satin skin: its own share of warmth and sun.
        let fair = step(-0.6, s.look.w) * step(s.look.w, -0.01);
        // On satin skin a strong glow would draw a pale line where the sun ends.
        var more = own * mix(vec3(1.0, 0.40, 0.26), vec3(0.97, 0.64, 0.56), fair) * past * s.look.x * mix(0.25, select(1.0, 0.3, s.look.w < 0.0), open);
        more += own * vec3(1.0, 0.94, 0.90) * s.look.y * (0.55 + 0.45 * nv) * (1.0 - 0.6 * real * clamp(nl * 2.0, 0.0, 1.0));
        // Loose hair stays golden where it turns from the sun, without the green of the grass.
        more += own * vec3(1.0, 0.86, 0.62) * step(0.65, s.look.w) * mix(0.22, 0.10, f32(is_front)) * (1.0 - clamp(nl * 1.6, 0.0, 1.0));
        more += mix(own, vec3(1.0, 0.9, 0.8), 0.4 * through) * pow(1.0 - nv, 3.0) * s.look.z * mix(0.3, 1.0, open);
        more += own * pow(max(dot(-pbr.V, to), 0.0), 2.0) * through * (1.0 - nv * 0.6) * open;
        out.color = vec4(out.color.rgb + more * sun, out.color.a);
        if s.look.w < 0.0 {
            // Deep skin keeps its colour in the full sun, is cooler in the shade, and has a satin light where its picture is smooth.
            // Shade and sun are worked out side by side and the stronger one wins: brightness only ever grows with the light, so no pale line where the sun ends.
            let got = dot(out.color.rgb, vec3(0.3, 0.6, 0.1)) / max(dot(own * sun, vec3(0.3, 0.6, 0.1)), 0.0001);
            let day = smoothstep(0.45, 1.05, got);
            let smooth_ = clamp((0.6 - pbr.material.perceptual_roughness) * 2.4, 0.0, 1.0);
            let high = pow(max(dot(pbr.N, normalize(to + pbr.V)), 0.0), mix(10.0, 48.0, smooth_)) * smooth_ * clamp(nl * 3.0, 0.0, 1.0) * real;
            // The sky lays a broad warm light on brow, cheekbones, nose and chin where the sun does not reach.
            let above = pow(max(dot(pbr.N, normalize(pbr.V + vec3(0.0, 0.75, 0.0))), 0.0), mix(4.0, 14.0, smooth_)) * (0.25 + 0.75 * smooth_) * (1.0 - 0.45 * day);
            // It has a direction, or a face in the shade is flat: most where it looks at us and up, none at its sides.
            let faces = smoothstep(0.15, 1.0, dot(pbr.N, normalize(pbr.V + vec3(0.0, 0.45, 0.0))));
            // Light from the grass below makes no olive chin.
            let grass = smoothstep(0.15, -0.6, pbr.N.y) * (1.0 - day);
            let calm = out.color.rgb / sqrt(sqrt(1.0 + pow(got / 0.50, 4.0))) * mix(vec3(1.44, 1.42, 1.62), vec3(1.46, 1.46, 1.68), fair)
                * vec3(1.14, 1.14, 1.12) * mix(0.94, 1.58, faces) * mix(vec3(1.0), vec3(1.07, 0.93, 1.05), grass);
            let hot = out.color.rgb * mix(vec3(0.715, 0.79, 1.06), vec3(0.93, 1.0, 1.21), fair) * mix(1.0, mix(1.15, 1.26, fair), faces) * mix(1.0, mix(0.74, 0.90, fair), smoothstep(0.25, 0.8, nl) * real);
            let lit = sqrt(sqrt(calm * calm * calm * calm + hot * hot * hot * hot));
            out.color = vec4(lit / (1.0 - s.look.w * max(lit.r, max(lit.g, lit.b))) + (mix(vec3(0.21, 0.178, 0.145), vec3(0.27, 0.228, 0.190), fair) * high + mix(vec3(0.050, 0.034, 0.020), vec3(0.085, 0.066, 0.050), fair) * above) * sun, out.color.a);
        }
    }
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
