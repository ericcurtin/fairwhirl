
// From here on added by Fairwhirl for the lowest quality: one sun, one shadow, one look at the sky.
fn apply_pbr_lighting(in: pbr_types::PbrInput) -> vec4<f32> {
    let m = in.material;
    let through = m.base_color.rgb * m.diffuse_transmission;
    // Metal has nothing to mirror here, so it keeps some colour of its own.
    let own = m.base_color.rgb * (1.0 - m.metallic * 0.55) * (1.0 - m.diffuse_transmission);
    var light = vec3(0.0);
    if view_bindings::lights.n_directional_lights > 0u {
        let sun = &view_bindings::lights.directional_lights[0];
        let to = (*sun).direction_to_light;
        let nl = dot(in.N, to);
        var shadow = 1.0;
        if (in.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u && ((*sun).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            let w = view_bindings::view.view_from_world;
            let view_z = dot(vec4(w[0].z, w[1].z, w[2].z, w[3].z), in.world_position);
            shadow = shadows::fetch_directional_shadow(0u, in.world_position, in.world_normal, view_z, in.frag_coord.xy);
        }
        let flat = 1.0 - m.perceptual_roughness;
        let glint = pow(max(dot(in.N, normalize(to + in.V)), 0.0), 6.0 + 120.0 * flat * flat) * flat * flat;
        let gloss = mix(vec3(0.3), m.base_color.rgb * 2.0, m.metallic) * glint;
        light = (*sun).color.rgb * shadow * ((own / 3.14159) * max(nl, 0.0) + (through / 3.14159) * max(-nl, 0.0) + gloss * max(nl, 0.0));
    }
    var sky = view_bindings::lights.ambient_color.rgb;
@if(ENVIRONMENT_MAP) {
    var layer: lighting::LayerLightingInput;
    layer.N = in.N;
    layer.R = in.N;
    layer.perceptual_roughness = 1.0;
    layer.roughness = 1.0;
    var nothing: clustering::ClusterableObjectIndexRanges;
    sky += environment_map::compute_radiances(layer, &nothing, in.world_position.xyz, false).irradiance;
}
    light += sky * (own + through + 0.03) * in.diffuse_occlusion;
    let glow = m.emissive.rgb * m.base_color.a * mix(1.0, view_bindings::view.exposure, m.emissive.a);
    return vec4(view_bindings::view.exposure * light + glow, m.base_color.a);
}
