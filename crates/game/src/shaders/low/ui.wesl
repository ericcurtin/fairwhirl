
// From here on added by Fairwhirl for the lowest quality: the same dots as the original. Away from
// corners and edges its long way round always ends with the colour as it is.
fn draw_uinode_background(
    color: vec4<f32>,
    point: vec2<f32>,
    size: vec2<f32>,
    radius_x: vec4<f32>,
    radius_y: vec4<f32>,
    border: vec4<f32>,
    flags: u32,
) -> vec4<f32> {
    // How far inside the nearest edges.
    let left = point + size * 0.5 - border.xy;
    let right = size * 0.5 - point - border.zw;
    let deep = min(left, right);
    let round = max(vec2(max(max(radius_x.x, radius_x.y), max(radius_x.z, radius_x.w)), max(max(radius_y.x, radius_y.y), max(radius_y.z, radius_y.w))), vec2(0.5));
    if (flags & INVERT) == 0u && min(deep.x, deep.y) > 0.5 && (deep.x > round.x || deep.y > round.y) {
        return vec4(color.rgb, saturate(color.a));
    }
    return full_uinode_background(color, point, size, radius_x, radius_y, border, flags);
}
