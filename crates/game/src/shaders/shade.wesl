// SPDX-License-Identifier: Apache-2.0
// Darkens a side of the picture, so that light words can be read there. The engine's own shader for
// pictures also rounds corners, which costs six times as much over so much of the screen.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var picture_s: sampler;
@group(1) @binding(2) var<uniform> tint: vec4<f32>;
// 1 across or down to look at the picture the other way round
@group(1) @binding(3) var<uniform> turned: vec4<f32>;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    return tint * textureSample(picture, picture_s, mix(in.uv, 1.0 - in.uv, turned.xy));
}
