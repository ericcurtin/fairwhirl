
// Shared by the shaders of the lowest quality, and put behind each of them.
fn sky_light(n: vec3<f32>) -> vec3<f32> {
    // Cube maps are left handed.
    let d = vec3(n.xy, -n.z);
@if(ENVIRONMENT_MAP && MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    let c = textureSampleLevel(mesh_view_bindings::diffuse_environment_maps[mesh_view_bindings::light_probes.view_cubemap_index], mesh_view_bindings::environment_map_sampler, d, 0.0).rgb;
@if(ENVIRONMENT_MAP && !MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    let c = textureSampleLevel(mesh_view_bindings::diffuse_environment_map, mesh_view_bindings::environment_map_sampler, d, 0.0).rgb;
@if(!ENVIRONMENT_MAP)
    let c = vec3(0.0);
    return c * mesh_view_bindings::light_probes.intensity_for_view + mesh_view_bindings::lights.ambient_color.rgb;
}
