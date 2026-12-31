// The light of two pictures together, each times its strength. Light adds up, which values on the screen do not.
struct Numbers { under: f32, over: f32, most: f32, unused: f32 }
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var under: texture_2d<f32>;
@group(0) @binding(2) var over: texture_2d<f32>;
@group(0) @binding(3) var result: texture_storage_2d<rgba16float, write>;

fn light(c: vec3f) -> vec3f { return pow(clamp(c, vec3f(0), vec3f(n.most)), vec3f(2.2)); }

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    if (any(id.xy >= textureDimensions(result))) { return; }
    let sum = n.under * light(textureLoad(under, id.xy, 0).rgb) + n.over * light(textureLoad(over, id.xy, 0).rgb);
    textureStore(result, id.xy, vec4f(pow(sum, vec3f(1 / 2.2)), 1));
}
