// Puts the figure in the frame, as light, with soft edges and hidden behind near things.
struct Numbers {
    view: View,
    // Left, top and width of the page in units, and pixels of the drawn page for each pixel of the frame.
    page: vec4f,
    // Where the page starts and ends, from 0 to 1, across and down. The frame may cut it.
    bounds: vec4f,
    // How wide the soft edges are there.
    soft: vec4f,
    // How much of the figure is seen, from 0 to 1.
    strength: vec4f,
    // The middle of a figure without edges, and how far from there it starts to fade and has faded, in units. 0 if it has edges.
    fading: vec4f,
}
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var figure: texture_2d<f32>;
@group(0) @binding(2) var maps: texture_2d<f32>;
@group(0) @binding(3) var before: texture_2d<f32>;
@group(0) @binding(4) var result: texture_storage_2d<rgba16float, write>;

fn fade(from_edge: f32, soft: f32) -> f32 {
    if (soft == 0) { return 1; }
    let k = saturate(from_edge / soft);
    return k * k * (3 - 2 * k);
}

fn light(at: vec2i, size: vec2i) -> vec3f {
    if (any(at < vec2i(0)) || any(at >= size)) { return vec3f(0); }
    let p = vec2f(at) / vec2f(size - 1);
    let edge = n.strength.x * fade(p.x - n.bounds.x, n.soft.x) * fade(n.bounds.y - p.x, n.soft.y) * fade(p.y - n.bounds.z, n.soft.z) * fade(n.bounds.w - p.y, n.soft.w);
    return pow(textureLoad(figure, at, 0).rgb, vec3f(2.2)) * edge;
}

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let frame = textureDimensions(result);
    if (any(id.xy >= frame)) { return; }
    let size = vec2i(textureDimensions(figure));
    let step = n.page.w;
    // The approved videos were 1080 wide, and positions counted from the middle of their first pixel.
    let at = ((units(n.view, id.xy) - n.page.xy) * 1080 / n.page.z + 0.5) * f32(size.x) / 1080 - 0.5;
    var sum = vec3f(0);
    if (all(at > vec2f(-2 - step)) && all(at < vec2f(size) + 2 + step)) {
        // Each pixel of the frame is the average of what is under it.
        let taps = max(1, i32(ceil(step)));
        for (var j = 0; j < taps; j++) {
            for (var i = 0; i < taps; i++) {
                let q = at + ((vec2f(vec2i(i, j)) + 0.5) / f32(taps) - 0.5) * select(0, step, taps > 1);
                let low = vec2i(floor(q)); let f = q - floor(q);
                sum += mix(mix(light(low, size), light(low + vec2i(1, 0), size), f.x), mix(light(low + vec2i(0, 1), size), light(low + 1, size), f.x), f.y);
            }
        }
        sum = sum / f32(taps * taps) * clamp(enlarge(maps, id.xy, frame).r, 0, 1);
        if (n.fading.w > 0) {
            // See `left_at` in layout.rs.
            let k = smoothstep(n.fading.z, n.fading.w, distance(units(n.view, id.xy), n.fading.xy));
            sum *= pow(1 - k, 2.2);
        }
    }
    textureStore(result, id.xy, vec4f(sum + textureLoad(before, min(id.xy, textureDimensions(before) - 1), 0).rgb, 1));
}
