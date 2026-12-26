
// From here on added by Fairwhirl for the lowest quality: the first of the shadow pictures is the
// only one, it looks along the light without perspective, and one look at it is enough.
fn fetch_directional_shadow(
    light_id: u32,
    at: vec4<f32>,
    normal: vec3<f32>,
    view_z: f32,
    frag_coord: vec2<f32>,
) -> f32 {
    let sun = &view_bindings::lights.directional_lights[light_id];
    let c = &(*sun).cascades[0];
    // It ends softly at its reach. Behind that the picture has only some of the things.
    let w = view_bindings::view.view_from_world;
    let away = -dot(vec4(w[0].z, w[1].z, w[2].z, w[3].z), at) / (*c).far_bound;
    if away >= 1.0 {
        return 1.0;
    }
    let start = at.xyz + normal * ((*sun).shadow_normal_bias * (*c).texel_size) + (*sun).direction_to_light * (*sun).shadow_depth_bias;
    let q = ((*c).clip_from_world * vec4(start, 1.0)).xyz;
    if max(abs(q.x), abs(q.y)) >= 1.0 || q.z < 0.0 || q.z > 1.0 {
        return 1.0;
    }
    let lit = package::render::shadow_sampling::sample_shadow_map_hardware(q.xy * vec2(0.5, -0.5) + 0.5, q.z, i32((*sun).depth_texture_base_index));
    return max(lit, away * 5.0 - 4.0);
}
