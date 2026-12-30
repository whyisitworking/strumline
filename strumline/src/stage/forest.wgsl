struct Numbers { view: View, haze: vec3f, horizon: f32 }
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var figure: texture_2d<f32>;
@group(0) @binding(2) var lit: texture_2d<f32>;
@group(0) @binding(3) var maps: texture_2d<f32>;
@group(0) @binding(4) var clouds: texture_2d<f32>;
@group(0) @binding(5) var near: texture_2d<f32>;
@group(0) @binding(6) var far: texture_2d<f32>;
@group(0) @binding(7) var result: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let frame = textureDimensions(result); let p = id.xy;
    if (any(p >= frame)) { return; }
    let at = units(n.view, p);
    let depth = max(enlarge(maps, p, frame).b, 0);
    let light = n.view.mood.x; let haze = n.view.mood.y;
    let fog = 1 - exp(-max(depth - 3, 0) * (haze / 22));
    let hidden = 1 - exp(-max(depth - 9, 0) * (haze / 18));
    // The mist is thicker near the ground.
    let from_horizon = (at.y - n.horizon) / 190;
    let low = 1 + 0.9 * exp(-from_horizon * from_horizon);
    let air = blurred(near, p, frame) * (0.8 * light) + blurred(far, p, frame) * (3.2 * light);
    let scene = max(enlarge(lit, p, frame).rgb, vec3f(0)) * (1 - 0.45 * hidden)
        + (air * 0.55 + n.haze) * fog * (0.3 + 0.9 * mist(clouds, n.view, at)) * low + air * (0.07 * haze);
    textureStore(result, p, together(n.view, at, tone(scene), glow(textureLoad(figure, p, 0).rgb)));
}
