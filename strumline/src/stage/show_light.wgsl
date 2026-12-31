// The last step of a picture with light brighter than white: 16-bit floats for red, green, blue and an unused one.
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> halves: array<vec2u>;
// Left after the last pixel, see `Gpu::finish`.
@group(0) @binding(2) var<uniform> stamp: vec4u;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) at: vec3u) {
    let size = textureDimensions(picture);
    if (at.x >= size.x || at.y >= size.y) { return; }
    if (all(at.xy == vec2u(0))) { halves[size.x * size.y] = stamp.xx; }
    let c = max(textureLoad(picture, at.xy, 0).rgb, vec3f(0));
    halves[at.y * size.x + at.x] = vec2u(pack2x16float(c.rg), pack2x16float(vec2f(c.b, 1)));
}
