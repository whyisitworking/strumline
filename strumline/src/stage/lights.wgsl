// The scene lit by the figure: the 40 light pictures, each with the colour of its patch, and the faint light that is always there.
// Three numbers for each of 40 pictures are packed in 30 layers of four.
struct Numbers { faint: vec4f, red: array<vec4f, 30>, green: array<vec4f, 30>, blue: array<vec4f, 30> }
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var lights: texture_2d_array<f32>;
@group(0) @binding(2) var faint: texture_2d<f32>;
@group(0) @binding(3) var result: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    if (any(id.xy >= textureDimensions(result))) { return; }
    var sum = textureLoad(faint, id.xy, 0).rgb * n.faint.rgb;
    for (var i = 0; i < 30; i++) {
        let four = textureLoad(lights, id.xy, i, 0);
        sum += vec3f(dot(four, n.red[i]), dot(four, n.green[i]), dot(four, n.blue[i]));
    }
    textureStore(result, id.xy, vec4f(sum, 1));
}
