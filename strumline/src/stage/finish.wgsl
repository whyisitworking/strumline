// The slow push in, then a fine grain, which keeps the dark parts free of bands.
struct Numbers { view: View, middle: vec2f, spread: f32, moment: f32 }
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var result: texture_storage_2d<rgba16float, write>;

fn scramble(p: vec3u) -> vec3u {
    var v = p * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> vec3u(16);
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return v;
}

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    if (any(id.xy >= textureDimensions(result))) { return; }
    let z = n.view.push; let from_middle = (units(n.view, id.xy) - n.middle) / z;
    let at = (from_middle + n.middle - vec2f(n.view.left, n.view.top) + 0.5) * n.view.scale - 0.5;
    var c = remap(picture, at).rgb;
    if (n.spread > 0) {
        // One grain for each unit, or for each pixel where pixels are larger.
        let r = vec3f(scramble(vec3u(vec2u(vec2f(id.xy) / max(n.view.scale, 1)), u32(n.moment)))) / 4294967296.0;
        c += n.spread * sqrt(-2 * log(max(r.x, 1e-7))) * cos(6.2831853 * r.y);
    }
    textureStore(result, id.xy, vec4f(c, 1));
}
