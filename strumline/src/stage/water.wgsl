// The lake: what is above the shore, mirrored in waves, below it.
struct Numbers { view: View, waves: vec4f, colour: vec3f, shore: f32 }
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var figure: texture_2d<f32>;
@group(0) @binding(2) var air: texture_2d<f32>;
@group(0) @binding(3) var noises: texture_2d<f32>;
@group(0) @binding(4) var result: texture_storage_2d<rgba16float, write>;

// `on` is the place on the water, `moved` how far the waves have come, `start` where this layer begins.
fn wave(on: vec2f, moved: vec2f, start: f32) -> vec2f {
    let at = on * 22 + moved + vec2f(start, start * 3);
    return remap(noises, at - floor(at / 1023) * 1023).xy - 0.5;
}

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let frame = textureDimensions(result); let p = id.xy;
    if (any(p >= frame)) { return; }
    let at = units(n.view, p); let light = textureLoad(figure, p, 0).rgb;
    let below = at.y - n.shore; let water = clamp(below + 1, 0, 2) / 2;
    var scene = tone(textureLoad(air, p, 0).rgb) * (1 - water);
    if (water > 0) {
        let near = max(below, 1.5); let on = vec2f((at.x - 960) / near * 2.2, 700 / near);
        let strength = clamp(near / 60, 0.25, 1);
        var starts = array(0.0, 170.0, 390.0);
        var mirror = vec3f(0);
        for (var i = 0; i < 3; i++) {
            let o = starts[i];
            let up = wave(on, n.waves.xy, o).x + 0.6 * wave(on * vec2f(2.3, 2.1), n.waves.zw, o + 77).y;
            let side = wave(on, n.waves.xy, o + 50).y;
            let source = vec2f(at.x + side * 34 * strength, clamp(2 * n.shore - at.y + up * 150 * strength, 0, n.shore - 2));
            let q = (source + 0.5 - vec2f(n.view.left, n.view.top)) * n.view.scale - 0.5;
            mirror += remap(air, q).rgb + remap(figure, q).rgb * 1.1;
        }
        let fade = 0.88 - 0.42 * saturate(below / (1080 - n.shore));
        scene += tone((mirror / 3 * fade + n.colour) * 1.1) * water;
    }
    textureStore(result, p, together(n.view, at, scene, glow(light) * (1 - water)));
}
