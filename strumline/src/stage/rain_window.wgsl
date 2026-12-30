// The glass with its drops.
struct Numbers { view: View, count: vec4u, slides: array<vec4f, 128> }
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var figure: texture_2d<f32>;
@group(0) @binding(2) var street: texture_2d<f32>;
@group(0) @binding(3) var sight: texture_2d<f32>;
@group(0) @binding(4) var bend: texture_2d<f32>;
@group(0) @binding(5) var shades: texture_2d<f32>;
@group(0) @binding(6) var near: texture_2d<f32>;
@group(0) @binding(7) var far: texture_2d<f32>;
@group(0) @binding(8) var result: texture_storage_2d<rgba16float, write>;

const TRAIL = 330.0;

fn path(slide: vec4f, y: f32) -> f32 { return slide.x + 5 * sin(y * 0.013 + slide.w); }

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let frame = textureDimensions(result); let p = id.xy;
    if (any(p >= frame)) { return; }
    let at = units(n.view, p);
    let still = p * textureDimensions(bend) / frame;
    var look = textureLoad(bend, still, 0).xy;
    // Shade, sparkle and how much a drop covers. See `glass` in rain_window.rs for the numbers and for the shape of a drop.
    var s = textureLoad(shades, still, 0).rgb * vec3f(1.25, 0.2, 1);
    for (var i = 0u; i < n.count.x; i++) {
        let slide = n.slides[i]; let radius = slide.z; let above = slide.y - at.y;
        if (abs(at.x - slide.x) > 40 || above > TRAIL || above < -40) { continue; }
        if (above > 0 && abs(at.x - slide.x) <= 30) {
            let trail = clamp((radius * 0.62 - abs(at.x - path(slide, at.y))) / 2, 0, 1) * (1 - above / TRAIL);
            if (trail > 0.35) { look = at; }
            s = vec3f(mix(s.x, 0.9, trail), s.yz * (1 - trail));
        }
        let middle = vec2f(path(slide, slide.y), slide.y);
        let u = (at - middle) / vec2f(radius, radius * 1.35);
        let away = length(vec2f(u.x, u.y * (1 - 0.12 * u.y)));
        let inside = clamp((1 - away) * radius * n.view.scale / 1.3, 0, 1);
        if (inside > 0) {
            let thick = sqrt(max(1 - away * away, 0));
            look = middle - u * (1.25 - thick) * (260 + radius * 9);
            let glint = u + vec2f(0.36, 0.42);
            s = vec3f(mix(s.xy, vec2f(0.35 + 0.85 * thick, exp(-dot(glint, glint) / 0.022) * 0.16), inside), max(s.z, inside));
        }
    }
    let air = blurred(near, p, frame) * (0.8 * n.view.mood.x) + blurred(far, p, frame) * (2.2 * n.view.mood.x);
    let through = remap(sight, (look + 0.5 - vec2f(n.view.left, n.view.top)) * n.view.scale - 0.5).rgb;
    let scene = textureLoad(street, p, 0).rgb * (1 - s.z) + through * s.x * s.z + s.y * (0.25 + 2.5 * luminance(air)) * s.z;
    textureStore(result, p, together(n.view, at, tone(scene), glow(textureLoad(figure, p, 0).rgb) * (1 - 0.55 * s.z)));
}
