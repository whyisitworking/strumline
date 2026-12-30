// Cuts four pictures of whole numbers to what the frame shows, shrinks them by averaging and packs them in one.
struct Numbers {
    // The left and top edge of the part, and its width and height, in pixels of the large pictures.
    part: vec4f,
    // What each picture is multiplied with.
    scales: vec4f,
    // How the numbers were made smaller: 1 for not at all, 3 for a third root, 0 for a logarithm.
    kind: vec4f,
}
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var a: texture_2d<u32>;
@group(0) @binding(2) var b: texture_2d<u32>;
@group(0) @binding(3) var c: texture_2d<u32>;
@group(0) @binding(4) var d: texture_2d<u32>;
@group(0) @binding(5) var result: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let small = textureDimensions(result);
    if (any(id.xy >= small)) { return; }
    let step = n.part.zw / vec2f(small);
    let low = n.part.xy + vec2f(id.xy) * step; let high = low + step;
    let last = min(vec2i(ceil(high - 1e-3)), vec2i(textureDimensions(a)));
    var sum = vec4f(0); var all = 0.0;
    for (var y = i32(low.y + 1e-3); y < last.y; y++) {
        for (var x = i32(low.x + 1e-3); x < last.x; x++) {
            let at = vec2i(x, y); let part = min(vec2f(at) + 1, high) - max(vec2f(at), low); let w = part.x * part.y;
            let v = vec4f(f32(textureLoad(a, at, 0).r), f32(textureLoad(b, at, 0).r), f32(textureLoad(c, at, 0).r), f32(textureLoad(d, at, 0).r)) / 65535;
            let far = exp(v * log(1 + 1e4)) - 1;
            sum += w * select(select(v, v * v * v, n.kind == vec4f(3)), far, n.kind == vec4f(0)); all += w;
        }
    }
    textureStore(result, id.xy, sum / all * n.scales);
}
