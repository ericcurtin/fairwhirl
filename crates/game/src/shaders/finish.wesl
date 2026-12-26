// SPDX-License-Identifier: Apache-2.0
// The last step of the picture of the world, from bright colours to those of a screen, written
// straight to where it is needed.
import bevy_render::view::View;
import bevy_core_pipeline::{
    fullscreen_vertex_shader::FullscreenVertexOutput,
    tonemapping::{tone_mapping, screen_space_dither},
};

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var picture: texture_2d<f32>;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let c = tone_mapping(vec4(textureLoad(picture, vec2<i32>(in.position.xy), 0).rgb, 1.0), view.color_grading).rgb;
    // Fine noise hides the steps between dark colours.
    let even = pow(c, vec3(1.0 / 2.2)) + screen_space_dither(in.position.xy);
    return vec4(pow(max(even, vec3(0.0)), vec3(2.2)), 1.0);
}
