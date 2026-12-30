// What the scenes share. Positions are in units of the approved picture, counted from the middle of its first pixel.

struct View {
    // The left and top edge of the frame in units, and its width and height in units.
    left: f32, top: f32, wide: f32, high: f32,
    // Pixels of the frame for each unit, how far the picture is pushed in, and how far the two layers of mist have moved.
    scale: f32, push: f32, mist: vec2f,
    // How brightly the figure lights the scene, and how much mist there is. 1 is normal. The rest is not used.
    // The scenes multiply their own numbers with these, so that 1 keeps the pictures as they were, also in the rounding.
    mood: vec4f,
}

fn units(v: View, pixel: vec2u) -> vec2f {
    return vec2f(v.left, v.top) + (vec2f(pixel) + 0.5) / v.scale - 0.5;
}

fn luminance(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
// Light to screen, with soft highlights.
fn tone(c: vec3f) -> vec3f { return pow(1 - exp(-1.25 * max(c, vec3f(0))), vec3f(1 / 2.2)); }
// The figure itself, unchanged.
fn glow(c: vec3f) -> vec3f { return pow(max(c, vec3f(0)), vec3f(1 / 2.2)); }
fn screen(a: vec3f, b: vec3f) -> vec3f { return 1 - (1 - saturate(a)) * (1 - saturate(b)); }

// Looks a picture up between its pixels, blending the nearest four. Beyond the edge the last pixel goes on.
fn remap(t: texture_2d<f32>, at: vec2f) -> vec4f {
    let last = vec2i(textureDimensions(t)) - 1;
    let low = floor(at); let f = at - low;
    let a = clamp(vec2i(low), vec2i(0), last); let b = clamp(vec2i(low) + 1, vec2i(0), last);
    return mix(mix(textureLoad(t, a, 0), textureLoad(t, vec2i(b.x, a.y), 0), f.x), mix(textureLoad(t, vec2i(a.x, b.y), 0), textureLoad(t, b, 0), f.x), f.y);
}

fn cubic(f: f32) -> vec4f {
    let a = -0.75; let x = vec4f(1 + f, f, 1 - f, 2 - f);
    let far = ((a * x - 5 * a) * x + 8 * a) * x - 4 * a;
    let near = ((a + 2) * x - (a + 3)) * x * x + 1;
    return vec4f(far.x, near.y, near.z, far.w);
}

// A picture that covers the frame, at a pixel of the frame, whatever the size of the picture.
fn enlarge(t: texture_2d<f32>, pixel: vec2u, frame: vec2u) -> vec4f {
    let size = textureDimensions(t);
    if (all(size == frame)) { return textureLoad(t, pixel, 0); }
    let at = (vec2f(pixel) + 0.5) * vec2f(size) / vec2f(frame) - 0.5;
    let low = floor(at); let x = cubic(at.x - low.x); let y = cubic(at.y - low.y);
    var sum = vec4f(0);
    for (var j = 0; j < 4; j++) {
        for (var i = 0; i < 4; i++) {
            sum += x[i] * y[j] * textureLoad(t, clamp(vec2i(low) + vec2i(i, j) - 1, vec2i(0), vec2i(size) - 1), 0);
        }
    }
    return sum;
}

// The last part of `blur` in stage/mod.rs: the small blurred picture at a pixel of the frame.
fn blurred(t: texture_2d<f32>, pixel: vec2u, frame: vec2u) -> vec3f { return max(enlarge(t, pixel, frame).rgb, vec3f(0)); }

// Noise goes on in every direction by starting again. Its edges fit together.
fn drift(t: texture_2d<f32>, at: vec2f) -> vec2f {
    let size = vec2i(textureDimensions(t)); let low = floor(at); let f = at - low; let p = vec2i(low);
    let x0 = ((p.x % size.x) + size.x) % size.x; let x1 = (x0 + 1) % size.x;
    let y0 = ((p.y % size.y) + size.y) % size.y; let y1 = (y0 + 1) % size.y;
    return mix(mix(textureLoad(t, vec2i(x0, y0), 0), textureLoad(t, vec2i(x1, y0), 0), f.x), mix(textureLoad(t, vec2i(x0, y1), 0), textureLoad(t, vec2i(x1, y1), 0), f.x), f.y).xy;
}
// Slow mist, about 1 on average.
fn mist(t: texture_2d<f32>, v: View, at: vec2f) -> f32 {
    return drift(t, at - vec2f(v.mist.x, 0)).x * drift(t, at - vec2f(v.mist.y, 0)).y * 4;
}

// Dark corners, then the figure over the scene. `scene` and `figure` are ready for the screen.
fn together(v: View, at: vec2f, scene: vec3f, figure: vec3f) -> vec4f {
    let away = (at - vec2f(v.left + v.wide / 2, v.top + v.high / 2)) / vec2f(1250, 900);
    // Only in HDR is the figure brighter than white, which `screen` leaves out.
    return vec4f(screen(scene * (1 - 0.42 * min(dot(away, away), 1)), figure) + max(figure - 1, vec3f(0)), 1);
}
