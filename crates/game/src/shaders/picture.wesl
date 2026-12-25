// SPDX-License-Identifier: Apache-2.0
// The 3D picture behind the interface. The engine's own shader for pictures also rounds corners,
// which costs a lot over a whole screen.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var picture_s: sampler;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    return vec4(textureSampleLevel(picture, picture_s, in.uv, 0.0).rgb, 1.0);
}
