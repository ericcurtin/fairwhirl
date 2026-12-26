
// From here on added by Fairwhirl for the lowest quality: colour, metal and glow, no relief.
fn pbr_input_from_standard_material(in: VertexOutput, is_front: bool) -> pbr_types::PbrInput {
    var o = pbr_types::pbr_input_new();
@if(BINDLESS)
    let at = material_indices[mesh[in.instance_index].material_and_lightmap_bind_group_slot & 0xffffu];
@if(BINDLESS)
    let m = &pbr_bindings::material_array[at.material];
@if(!BINDLESS)
    let m = &pbr_bindings::material;
    let flags = (*m).flags;
    var colour = (*m).base_color;
    var glow = (*m).emissive;
    var rough = (*m).perceptual_roughness;
    var metal = (*m).metallic;
@if(VERTEX_COLORS)
    colour *= in.color;
@if(VERTEX_UVS_A) {
    let uv = ((*m).uv_transform * vec3(in.uv, 1.0)).xy;
    if (flags & pbr_types::STANDARD_MATERIAL_FLAGS_BASE_COLOR_TEXTURE_BIT) != 0u {
@if(BINDLESS)
        colour *= textureSample(bindless_textures_2d[at.base_color_texture], bindless_samplers_filtering[at.base_color_sampler], uv);
@if(!BINDLESS)
        colour *= textureSample(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, uv);
    }
    if (flags & pbr_types::STANDARD_MATERIAL_FLAGS_METALLIC_ROUGHNESS_TEXTURE_BIT) != 0u {
@if(BINDLESS)
        let t = textureSample(bindless_textures_2d[at.metallic_roughness_texture], bindless_samplers_filtering[at.metallic_roughness_sampler], uv);
@if(!BINDLESS)
        let t = textureSample(pbr_bindings::metallic_roughness_texture, pbr_bindings::metallic_roughness_sampler, uv);
        rough *= t.g;
        metal *= t.b;
    }
    if (flags & pbr_types::STANDARD_MATERIAL_FLAGS_EMISSIVE_TEXTURE_BIT) != 0u {
@if(BINDLESS)
        glow = vec4(glow.rgb * textureSample(bindless_textures_2d[at.emissive_texture], bindless_samplers_filtering[at.emissive_sampler], uv).rgb, glow.a);
@if(!BINDLESS)
        glow = vec4(glow.rgb * textureSample(pbr_bindings::emissive_texture, pbr_bindings::emissive_sampler, uv).rgb, glow.a);
    }
}
    o.flags = package::render::mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT;
    o.frag_coord = in.position;
    o.world_position = in.world_position;
    o.V = normalize(view.world_position - in.world_position.xyz);
    var n = normalize(in.world_normal);
    if (flags & pbr_types::STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT) != 0u && !is_front {
        n = -n;
    }
    o.world_normal = n;
    o.N = n;
    o.material.flags = flags;
    o.material.base_color = colour;
    o.material.emissive = glow;
    o.material.metallic = metal;
    o.material.perceptual_roughness = rough;
    o.material.diffuse_transmission = (*m).diffuse_transmission;
    o.material.alpha_cutoff = (*m).alpha_cutoff;
    return o;
}
