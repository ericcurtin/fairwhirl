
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
            shadow = shadows::fetch_directional_shadow(0u, in.world_position, in.world_normal, 0.0, in.frag_coord.xy);
        }
        let flat = 1.0 - m.perceptual_roughness;
        var gloss = vec3(0.0);
        // Nobody sees the glint of dull things.
        if flat > 0.15 {
            let glint = pow(max(dot(in.N, normalize(to + in.V)), 0.0), 6.0 + 120.0 * flat * flat) * flat * flat;
            gloss = mix(vec3(0.3), m.base_color.rgb * 2.0, m.metallic) * glint;
        }
        light = (*sun).color.rgb * shadow * ((own / 3.14159) * max(nl, 0.0) + (through / 3.14159) * max(-nl, 0.0) + gloss * max(nl, 0.0));
    }
    let sky = sky_light(in.N);
    light += sky * (own + through + 0.03) * in.diffuse_occlusion;
    let glow = m.emissive.rgb * m.base_color.a * mix(1.0, view_bindings::view.exposure, m.emissive.a);
    return vec4(view_bindings::view.exposure * light + glow, m.base_color.a);
}

// The game has one kind of haze.
fn apply_fog(
    fog: mesh_view_types::Fog,
    colour: vec4<f32>,
    at: vec3<f32>,
    eye: vec3<f32>,
    frag_coord: vec2<f32>,
) -> vec4<f32> {
    let clear = exp(-distance(at, eye) * fog.be.x);
    return vec4(mix(colour.rgb, fog.base_color.rgb, (1.0 - clear) * fog.base_color.a), colour.a);
}

fn sky_light(n: vec3<f32>) -> vec3<f32> {
    // Cube maps are left handed.
    let d = vec3(n.xy, -n.z);
@if(ENVIRONMENT_MAP && MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    let c = textureSampleLevel(view_bindings::diffuse_environment_maps[view_bindings::light_probes.view_cubemap_index], view_bindings::environment_map_sampler, d, 0.0).rgb;
@if(ENVIRONMENT_MAP && !MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    let c = textureSampleLevel(view_bindings::diffuse_environment_map, view_bindings::environment_map_sampler, d, 0.0).rgb;
@if(!ENVIRONMENT_MAP)
    let c = vec3(0.0);
    return c * view_bindings::light_probes.intensity_for_view + view_bindings::lights.ambient_color.rgb;
}
