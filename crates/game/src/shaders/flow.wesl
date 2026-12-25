// SPDX-License-Identifier: Apache-2.0
// Falling water and steam. Neither has a picture: both are drawn from noise that moves.
import bevy_pbr::render::{
    mesh_view_bindings::globals,
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Flow {
    // 0 water, 1 steam; speed; streaks per metre; strength
    look: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> flow: Flow;

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2(0.1031, 0.1130));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x * 7.31);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x);
    let b = mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x);
    return mix(a, b, u.y);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let t = globals.time * flow.look.y;
    let p = in.world_position.xyz;
    var alpha = 1.0;
    var colour = vec3(1.0);
@if(VERTEX_UVS_A) {
    if flow.look.x < 0.5 {
        // Across the sheet, whichever way it is turned.
        let n = normalize(in.world_normal.xz + vec2(0.0001, 0.0));
        let across = dot(p.xz, vec2(-n.y, n.x)) * flow.look.z;
        let down = p.y + t;
        let threads = noise(vec2(across * 5.0, down * 0.55)) * 0.55 + noise(vec2(across * 13.0 + 7.0, down * 1.1)) * 0.45;
        let sheet = noise(vec2(across * 0.9, down * 0.22 + 3.0));
        let white = smoothstep(0.30, 0.78, threads * 0.7 + sheet * 0.5);
        let side = smoothstep(0.0, 0.06, in.uv.x) * smoothstep(1.0, 0.94, in.uv.x);
        colour = mix(vec3(0.42, 0.66, 0.74), vec3(0.97, 0.99, 1.0), white);
        alpha = (0.42 + 0.55 * white) * mix(1.0, side, flow.look.w);
    } else {
        // Puffs that climb a card, widen and thin out.
        let c = in.uv * 2.0 - 1.0;
        let up = 1.0 - in.uv.y;
        let own = floor(p.xz * 0.5);
        let q = vec2(c.x * 0.55 + hash(own) * 9.0, in.uv.y * 1.9 + t);
        let puff = noise(q * 1.7) * 0.55 + noise(q * 3.7 + 5.0) * 0.3 + noise(q * 7.9) * 0.15;
        let wide = 0.35 + 0.6 * up;
        let edge = smoothstep(wide, wide * 0.25, abs(c.x)) * smoothstep(0.0, 0.12, up) * smoothstep(1.0, 0.45, up);
        alpha = smoothstep(0.28, 0.75, puff) * edge * flow.look.w;
        colour = vec3(0.96);
        pbr.N = vec3(0.0, 1.0, 0.0);
        pbr.world_normal = pbr.N;
    }
}
    pbr.material.base_color = vec4(colour, alpha);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
