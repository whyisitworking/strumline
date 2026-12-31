// A smaller picture, each pixel the average of what it covers. In two steps, first `across` and then down, which gives the same
// and reads far fewer pixels.
struct Numbers { across: vec4u }
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var large: texture_2d<f32>;
@group(0) @binding(2) var result: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let small = textureDimensions(result);
    if (any(id.xy >= small)) { return; }
    let along = select(1u, 0u, n.across.x == 1);
    let step = f32(textureDimensions(large)[along]) / f32(small[along]);
    let low = f32(id[along]) * step; let high = low + step;
    let last = min(i32(ceil(high - 1e-3)), i32(textureDimensions(large)[along]));
    var sum = vec3f(0); var all = 0.0;
    var at = id.xy;
    for (var i = i32(low + 1e-3); i < last; i++) {
        let part = min(f32(i) + 1, high) - max(f32(i), low);
        at[along] = u32(i);
        sum += part * textureLoad(large, at, 0).rgb; all += part;
    }
    textureStore(result, id.xy, vec4f(sum / all, 1));
}
