// A soft blur in one direction. At the edges the picture is mirrored.
struct Numbers { along: vec2f, spread: f32, reach: f32 }
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var sharp: texture_2d<f32>;
@group(0) @binding(2) var result: texture_storage_2d<rgba16float, write>;

fn mirror(at: i32, size: i32) -> i32 {
    let round = max(2 * (size - 1), 1); let p = ((at % round) + round) % round;
    return min(p, round - p) % size;
}

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2i(textureDimensions(result)); let at = vec2i(id.xy);
    if (any(at >= size)) { return; }
    var sum = vec3f(0); var all = 0.0; let reach = i32(n.reach);
    for (var i = -reach; i <= reach; i++) {
        let k = exp(-f32(i * i) / (2 * n.spread * n.spread)); let p = at + vec2i(n.along) * i;
        sum += k * textureLoad(sharp, vec2i(mirror(p.x, size.x), mirror(p.y, size.y)), 0).rgb; all += k;
    }
    textureStore(result, id.xy, vec4f(sum / all, 1));
}
