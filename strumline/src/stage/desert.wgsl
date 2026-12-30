struct Numbers { view: View, sky: vec3f, horizon: f32, low_sky: vec3f, twinkle: f32, milky_way: vec4f, haze: vec4f }
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var figure: texture_2d<f32>;
@group(0) @binding(2) var lit: texture_2d<f32>;
@group(0) @binding(3) var maps: texture_2d<f32>;
@group(0) @binding(4) var clouds: texture_2d<f32>;
@group(0) @binding(5) var near: texture_2d<f32>;
@group(0) @binding(6) var far: texture_2d<f32>;
@group(0) @binding(7) var close: texture_2d<f32>;
@group(0) @binding(8) var stars: texture_2d<f32>;
@group(0) @binding(9) var phases: texture_2d<f32>;
@group(0) @binding(10) var result: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let frame = textureDimensions(result); let p = id.xy;
    if (any(p >= frame)) { return; }
    let at = units(n.view, p);
    let map = enlarge(maps, p, frame); let open = saturate(map.g);
    let light = n.view.mood.x; let haze = n.view.mood.y;
    let fog = (1 - exp(-max(map.b, 0) / 130 * haze)) * (1 - open);
    let air = blurred(near, p, frame) * (0.7 * light) + blurred(far, p, frame) * (1.6 * light);
    // The Milky Way: a slanted band with clouds in it, which stand still.
    let b = ((at.x - 960) * 0.55 + (at.y - 330)) / 260; let c = drift(clouds, at);
    let way = exp(-b * b) * pow(c.x * c.y * 4, 2.2);
    let sky = max(enlarge(stars, p, frame).rgb, vec3f(0)) * (1 + 1.5 * way) + way * n.milky_way.rgb
        + n.sky + n.low_sky * min(exp((at.y - n.horizon) / 170), 1);
    // Stars fade behind the light of the figure.
    let bright = saturate(blurred(close, p, frame) * (6 * light));
    let behind = 1 - 0.75 * max(bright.r, max(bright.g, bright.b));
    let twinkle = 1 + 0.35 * sin(n.twinkle + remap(phases, at).r * 60);
    let scene = sky * twinkle * behind * open + max(enlarge(lit, p, frame).rgb, vec3f(0)) * (1 - 0.35 * fog)
        + n.haze.rgb * fog + air * (0.25 * haze + 0.3 * fog);
    textureStore(result, p, together(n.view, at, tone(scene), glow(textureLoad(figure, p, 0).rgb)));
}
