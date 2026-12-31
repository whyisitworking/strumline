// For the flicker of an HDR video: the sums of the blue, green and red bytes that an ordinary video would have, for each row of
// pixels in each of the squares that lie side by side. They go behind the pixels of `video.wgsl`.
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> halves: array<u32>;
// The stamp of `Gpu::finish`, and how many squares lie side by side.
@group(0) @binding(2) var<uniform> stamp: vec4u;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(picture); let across = stamp.y;
    if (id.x >= across || id.y >= size.y) { return; }
    let pixels = size.x * size.y / 2 * 3;
    if (all(id.xy == vec2u(0))) { halves[pixels + across * size.y * 3] = stamp.x; }
    var sum = vec3u(0);
    for (var x = id.x * size.x / across; x < (id.x + 1) * size.x / across; x++) {
        sum += vec3u(clamp(textureLoad(picture, vec2u(x, id.y), 0).bgr, vec3f(0), vec3f(1)) * 255 + 0.5);
    }
    let first = pixels + (id.y * across + id.x) * 3;
    halves[first] = sum.x; halves[first + 1] = sum.y; halves[first + 2] = sum.z;
}
