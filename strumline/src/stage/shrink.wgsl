// A smaller picture, each pixel the average of what it covers.
@group(0) @binding(1) var large: texture_2d<f32>;
@group(0) @binding(2) var result: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let small = textureDimensions(result);
    if (any(id.xy >= small)) { return; }
    let step = vec2f(textureDimensions(large)) / vec2f(small);
    let low = vec2f(id.xy) * step; let high = low + step;
    let last = min(vec2i(ceil(high - 1e-3)), vec2i(textureDimensions(large)));
    var sum = vec3f(0); var all = 0.0;
    for (var y = i32(low.y + 1e-3); y < last.y; y++) {
        for (var x = i32(low.x + 1e-3); x < last.x; x++) {
            let part = min(vec2f(f32(x), f32(y)) + 1, high) - max(vec2f(f32(x), f32(y)), low);
            sum += part.x * part.y * textureLoad(large, vec2i(x, y), 0).rgb; all += part.x * part.y;
        }
    }
    textureStore(result, id.xy, vec4f(sum / all, 1));
}
