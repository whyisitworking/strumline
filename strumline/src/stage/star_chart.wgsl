struct Numbers { view: View, turns: vec4f, faint: vec4f, paper: vec4f, ink: vec4f }
@group(0) @binding(0) var<uniform> n: Numbers;
@group(0) @binding(1) var figure: texture_2d<f32>;
@group(0) @binding(2) var clouds: texture_2d<f32>;
@group(0) @binding(3) var close: texture_2d<f32>;
@group(0) @binding(4) var near: texture_2d<f32>;
@group(0) @binding(5) var far: texture_2d<f32>;
@group(0) @binding(6) var sheet: texture_2d<f32>;
@group(0) @binding(7) var outer: texture_2d<f32>;
@group(0) @binding(8) var inner: texture_2d<f32>;
@group(0) @binding(9) var result: texture_storage_2d<rgba16float, write>;

// The ink of a disc that has turned about the middle of the figure.
fn turned(disc: texture_2d<f32>, at: vec2f, turn: vec2f) -> f32 {
    let d = at - vec2f(960, 548);
    let on = vec2f(turn.x * d.x - turn.y * d.y, turn.y * d.x + turn.x * d.y) + 1200;
    if (any(on < vec2f(0)) || any(on > vec2f(2399))) { return 0; }
    return remap(disc, (on + 0.5) * f32(textureDimensions(disc).x) / 2400 - 0.5).r;
}

fn fold(away: f32) -> f32 { return exp(-abs(away) / 3); }

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
    let frame = textureDimensions(result); let p = id.xy;
    if (any(p >= frame)) { return; }
    let at = units(n.view, p); let c = drift(clouds, at); let s = drift(sheet, at);
    let mood = n.view.mood.x;
    let light = blurred(close, p, frame) * (1.6 * mood) + blurred(near, p, frame) * (3.4 * mood) + blurred(far, p, frame) * (7 * mood) + n.faint.rgb;
    let folds = 1 - 0.35 * fold(at.x - 640 - 24 * c.x) - 0.35 * fold(at.x - 1290 - 20 * c.y) - 0.3 * fold(at.y - 548 - 14 * c.y);
    let paper = (0.55 + 0.9 * s.x + 0.1 * s.y) * folds * n.paper.rgb;
    let ink = saturate(turned(outer, at, n.turns.xy) + turned(inner, at, n.turns.zw)) * (0.45 + 0.9 * c.y);
    textureStore(result, p, together(n.view, at, tone(light * (paper * (1 - ink) + n.ink.rgb * ink)), glow(textureLoad(figure, p, 0).rgb)));
}
