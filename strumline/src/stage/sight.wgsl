// What the drops show: everything behind the glass, brighter, with the figure.
@group(0) @binding(1) var street: texture_2d<f32>;
@group(0) @binding(2) var close: texture_2d<f32>;
@group(0) @binding(3) var result: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let frame = textureDimensions(result); let p = id.xy;
    if (any(p >= frame)) { return; }
    textureStore(result, p, vec4f(textureLoad(street, p, 0).rgb * 1.5 + blurred(close, p, frame) * 2.2, 1));
}
