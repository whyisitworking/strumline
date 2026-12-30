// Lamps of a city at night, far out of focus.
struct Lamp { place: vec4f, colour: vec4f }
struct Numbers { view: View, night: vec4f, streets: vec3f, count: u32, lamps: array<Lamp, 1024> }
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var result: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let cells = textureDimensions(result);
    if (any(id.xy >= cells)) { return; }
    let at = vec2f(n.view.left, n.view.top) + (vec2f(id.xy) + 0.5) / vec2f(cells) * vec2f(n.view.wide, n.view.high) - 0.5;
    let down = (at.y - 740) / 260;
    var sum = n.night.rgb + n.streets * exp(-down * down) * n.view.mood.y;
    for (var i = 0u; i < n.count; i++) {
        let lamp = n.lamps[i]; let away = distance(at, lamp.place.xy); let radius = lamp.place.z;
        if (away < radius) { sum += min((radius - away) / 9, 1) * (0.75 + 0.35 * pow(away / radius, 4)) * lamp.colour.rgb; }
    }
    textureStore(result, id.xy, vec4f(sum, 1));
}
