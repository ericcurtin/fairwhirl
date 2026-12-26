
// From here on added by Fairwhirl for the lowest quality: one sun, one shadow, one look at the sky.
// The first of the shadow pictures is the only one, and it looks along the light without perspective.
fn sun_reaches(at: vec3<f32>, normal: vec3<f32>) -> f32 {
    let sun = &view_bindings::lights.directional_lights[0];
    let c = &(*sun).cascades[0];
    let start = at + normal * ((*sun).shadow_normal_bias * (*c).texel_size) + (*sun).direction_to_light * (*sun).shadow_depth_bias;
    let q = ((*c).clip_from_world * vec4(start, 1.0)).xyz;
    if max(abs(q.x), abs(q.y)) >= 1.0 || q.z < 0.0 || q.z > 1.0 {
        return 1.0;
    }
    return package::render::shadow_sampling::sample_shadow_map_hardware(q.xy * vec2(0.5, -0.5) + 0.5, q.z, i32((*sun).depth_texture_base_index));
}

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
            shadow = sun_reaches(in.world_position.xyz, in.world_normal);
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
