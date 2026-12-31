// The last step of a picture for an HDR video: 16-bit red, green and blue in the colours of BT.2020 and the brightness curve PQ.
// The same as `bright::encoded`. Two pixels take three numbers, so each step does two.
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> halves: array<u32>;

// How bright ordinary white is, and the brightest light there is. See bright.rs for these and the next two.
const WHITE = 203.0; const PEAK = 1000.0;
const FROM = 0.25; const LIFT = 3.0;

fn lifted(light: vec3f) -> vec3f {
    let most = max(light.r, max(light.g, light.b));
    if (most <= FROM) { return light; }
    let k = min((most - FROM) / (1 - FROM), 1.0);
    let lifted = most * (1 + LIFT * k * k * (3 - 2 * k));
    let room = PEAK / WHITE - 1;
    let bright = select(1 + room * (1 - exp(-(lifted - 1) / room)), lifted, lifted <= 1);
    return light * (bright / most);
}

fn pq(light: vec3f) -> vec3f {
    let v = pow(light, vec3f(2610.0 / 16384.0));
    return pow((3424.0 / 4096.0 + 2413.0 / 128.0 * v) / (1 + 2392.0 / 128.0 * v), vec3f(2523.0 / 32.0));
}

fn encoded(at: vec2u) -> vec3u {
    let light = lifted(pow(max(textureLoad(picture, at, 0).rgb, vec3f(0)), vec3f(2.2)));
    let wide = vec3f(dot(light, vec3f(0.6274, 0.3293, 0.0433)), dot(light, vec3f(0.0691, 0.9195, 0.0114)), dot(light, vec3f(0.0164, 0.0880, 0.8956)));
    return vec3u(clamp(pq(clamp(wide * WHITE / 10000, vec3f(0), vec3f(1))), vec3f(0), vec3f(1)) * 65535 + 0.5);
}

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(picture); let at = vec2u(id.x * 2, id.y);
    if (at.x >= size.x || at.y >= size.y) { return; }
    let a = encoded(at); let b = encoded(at + vec2u(1, 0));
    let first = (at.y * size.x + at.x) / 2 * 3;
    halves[first] = a.r | a.g << 16;
    halves[first + 1] = a.b | b.r << 16;
    halves[first + 2] = b.g | b.b << 16;
}
