// The picture in the middle of the window, enlarged or made smaller smoothly.
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var smoothly: sampler;

struct Corner { @builtin(position) place: vec4f, @location(0) at: vec2f }

@vertex fn corner(@builtin(vertex_index) i: u32) -> Corner {
    let at = vec2f(f32(i & 1), f32(i >> 1)) * 2;
    return Corner(vec4f(at.x * 2 - 1, 1 - at.y * 2, 0, 1), at);
}

@fragment fn colour(corner: Corner) -> @location(0) vec4f {
    return vec4f(textureSampleLevel(picture, smoothly, corner.at, 0).rgb, 1);
}
