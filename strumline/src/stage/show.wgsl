// The last step of every picture: colours from 0 to 1 become bytes in the order blue, green, red.
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> bytes: array<u32>;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) at: vec3u) {
    let size = textureDimensions(picture);
    if (at.x >= size.x || at.y >= size.y) { return; }
    let c = vec3u(clamp(textureLoad(picture, at.xy, 0).rgb, vec3f(0), vec3f(1)) * 255 + 0.5);
    bytes[at.y * size.x + at.x] = c.b | c.g << 8 | c.r << 16 | 0xff000000;
}
