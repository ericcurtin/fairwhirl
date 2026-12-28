// SPDX-License-Identifier: Apache-2.0
//! What the graphics card allows. A golfer who bends and smiles needs the most buffers at once.

use bevy::render::settings::{WgpuFeatures, WgpuLimits};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// With these a material is chosen by its number, which saves work for every picture.
pub const ARRAYS: WgpuFeatures = WgpuFeatures::PARTIALLY_BOUND_BINDING_ARRAY
    .union(WgpuFeatures::TEXTURE_BINDING_ARRAY)
    .union(WgpuFeatures::BUFFER_BINDING_ARRAY)
    .union(WgpuFeatures::STORAGE_RESOURCE_BINDING_ARRAY);

/// Storage buffers for the corners of a golfer: 1 for distances, 6 for the body, 4 to choose materials.
const ALL: u32 = 11;
/// With every material handed over by itself. The engine always makes a list of 8 for a body.
const PLAIN: u32 = 8;

/// The ground takes 16 pictures, and soft shade in corners is one more.
const SHADE: u32 = 17;

static BARE: AtomicBool = AtomicBool::new(false);
static CROWDED: AtomicBool = AtomicBool::new(false);

/// There are no storage buffers, or too few.
pub fn bare() -> bool {
    BARE.load(Relaxed)
}

/// No room for the shade in corners.
pub fn crowded() -> bool {
    CROWDED.load(Relaxed)
}

/// Takes the best way of drawing that the card has room for.
pub fn fit(features: &mut WgpuFeatures, limits: &mut WgpuLimits) {
    let room = limits.max_storage_buffers_per_shader_stage;
    BARE.store(room < PLAIN, Relaxed);
    CROWDED.store(room < PLAIN || limits.max_sampled_textures_per_shader_stage < SHADE, Relaxed);
    if room < ALL {
        features.remove(ARRAYS);
    }
    if room < PLAIN {
        // The engine then draws as in browsers, with small buffers and nothing worked out on the card.
        let none = WgpuLimits::downlevel_webgl2_defaults();
        limits.max_storage_buffers_per_shader_stage = 0;
        limits.max_storage_textures_per_shader_stage = 0;
        limits.max_dynamic_storage_buffers_per_pipeline_layout = 0;
        limits.max_storage_buffer_binding_size = none.max_storage_buffer_binding_size;
        limits.max_compute_workgroup_storage_size = 0;
        limits.max_compute_invocations_per_workgroup = 0;
        limits.max_compute_workgroup_size_x = 0;
        limits.max_compute_workgroup_size_y = 0;
        limits.max_compute_workgroup_size_z = 0;
        limits.max_compute_workgroups_per_dimension = 0;
    }
}

/// The limits of a small card, to try the game with: `least` is the least the game needs, which is
/// what Vulkan promises on every device but for the two sizes named below.
pub fn small(words: &str) -> WgpuLimits {
    let mut l = WgpuLimits::unlimited();
    for w in words.split(',') {
        let (name, n) = w.split_once('=').unwrap_or((w, ""));
        let n = n.parse().unwrap_or(0);
        match name {
            "least" => {
                // Promised are 4096 and 256.
                l.max_texture_dimension_2d = 8192;
                l.max_texture_dimension_3d = 2048;
                l.max_texture_array_layers = 256;
                l.max_bind_groups = 4;
                l.max_dynamic_uniform_buffers_per_pipeline_layout = 8;
                l.max_dynamic_storage_buffers_per_pipeline_layout = 4;
                l.max_sampled_textures_per_shader_stage = 16;
                l.max_samplers_per_shader_stage = 16;
                l.max_storage_buffers_per_shader_stage = 4;
                l.max_storage_textures_per_shader_stage = 4;
                l.max_uniform_buffers_per_shader_stage = 12;
                l.max_uniform_buffer_binding_size = 16 << 10;
                l.max_storage_buffer_binding_size = 128 << 20;
                l.max_vertex_buffers = 16;
                l.max_vertex_attributes = 16;
                l.max_vertex_buffer_array_stride = 2048;
                l.max_inter_stage_shader_variables = 15;
                l.min_uniform_buffer_offset_alignment = 256;
                l.min_storage_buffer_offset_alignment = 256;
                l.max_color_attachments = 4;
                l.max_compute_workgroup_storage_size = 16 << 10;
                l.max_compute_invocations_per_workgroup = 128;
                l.max_compute_workgroup_size_x = 128;
                l.max_compute_workgroup_size_y = 128;
                l.max_compute_workgroup_size_z = 64;
                l.max_immediate_size = 128;
            }
            "storage" => l.max_storage_buffers_per_shader_stage = n,
            "textures" => l.max_sampled_textures_per_shader_stage = n,
            "samplers" => l.max_samplers_per_shader_stage = n,
            "uniforms" => l.max_uniform_buffers_per_shader_stage = n,
            "size" => l.max_texture_dimension_2d = n,
            "between" => l.max_inter_stage_shader_variables = n,
            _ => eprintln!("unknown limit {name}"),
        }
    }
    l
}
