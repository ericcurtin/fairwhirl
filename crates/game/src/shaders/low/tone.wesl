
// From here on added by Fairwhirl for the lowest quality: the same as the original for what the
// game sets, which is some contrast in the midtones, the neutral curve and some saturation.
fn tone_mapping(in: vec4<f32>, grading: ColorGrading) -> vec4<f32> {
    var c = max(in.rgb, vec3(0.0));
    let level = (c.r + c.g + c.b) / 3.0;
    let mid = clamp(min(level - grading.midtone_range.x, grading.midtone_range.y - level) * 5.0 + 0.5, 0.0, 1.0);
    c = max(0.5 + (c - 0.5) * mix(1.0, grading.contrast.y, mid), vec3(0.0));
    let x = min(c.r, min(c.g, c.b));
    c -= select(0.04, x - 6.25 * x * x, x < 0.08);
    let peak = max(c.r, max(c.g, c.b));
    if peak >= 0.76 {
        let top = 1.0 - 0.0576 / (peak - 0.52);
        c = mix(vec3(top), c * (top / peak), 1.0 / (0.15 * (peak - top) + 1.0));
    }
    let grey = dot(c, vec3(0.2126, 0.7152, 0.0722));
    return vec4(max(mix(vec3(grey), c, grading.post_saturation), vec3(0.0)), in.a);
}
