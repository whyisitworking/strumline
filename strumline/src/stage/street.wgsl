// What is behind the glass: the city, and the light of the figure in the mist.
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var lights: texture_2d<f32>;
@group(0) @binding(2) var clouds: texture_2d<f32>;
@group(0) @binding(3) var near: texture_2d<f32>;
@group(0) @binding(4) var far: texture_2d<f32>;
@group(0) @binding(5) var result: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let frame = textureDimensions(result); let p = id.xy;
    if (any(p >= frame)) { return; }
    let air = blurred(near, p, frame) * (0.8 * view.mood.x) + blurred(far, p, frame) * (2.2 * view.mood.x);
    let fog = 0.7 + 0.6 * drift(clouds, units(view, p)).x;
    textureStore(result, p, vec4f(blurred(lights, p, frame) + air * (0.55 * view.mood.y) * fog, 1));
}
