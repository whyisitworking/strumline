// Everything but the water, as light.
struct Numbers { view: View, sky: vec3f, horizon: f32, low_sky: vec4f, haze: vec4f }
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var lit: texture_2d<f32>;
@group(0) @binding(2) var maps: texture_2d<f32>;
@group(0) @binding(3) var clouds: texture_2d<f32>;
@group(0) @binding(4) var near: texture_2d<f32>;
@group(0) @binding(5) var far: texture_2d<f32>;
@group(0) @binding(6) var close: texture_2d<f32>;
@group(0) @binding(7) var stars: texture_2d<f32>;
@group(0) @binding(8) var result: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let frame = textureDimensions(result); let p = id.xy;
    if (any(p >= frame)) { return; }
    let at = units(n.view, p);
    let map = enlarge(maps, p, frame); let open = saturate(map.g);
    let light = n.view.mood.x; let haze = n.view.mood.y;
    let fog = 1 - exp(-max(map.b, 0) / 420 * haze);
    let from_horizon = (at.y - n.horizon) / 60; let low = exp(-from_horizon * from_horizon);
    let air = blurred(near, p, frame) * (0.8 * light) + blurred(far, p, frame) * (2.2 * light);
    let m = mist(clouds, n.view, at);
    let sky = max(enlarge(stars, p, frame).rgb, vec3f(0)) + n.sky + n.low_sky.rgb * min(exp((at.y - n.horizon) / 150), 1);
    // Stars fade behind the light of the figure.
    let bright = saturate(blurred(close, p, frame) * (6 * light));
    let behind = 1 - 0.7 * max(bright.r, max(bright.g, bright.b));
    let scene = sky * open * behind + max(enlarge(lit, p, frame).rgb, vec3f(0)) * (1 - 0.5 * fog) * (1 - open)
        + air * (0.25 * haze + 0.55 * fog * m) + (air * 0.9 + n.haze.rgb) * low * m * 1.2 * haze;
    textureStore(result, p, vec4f(scene, 1));
}
