//! What every visual shares: the glow of the strums, neon strokes and soft light.
use crate::spectrum::frame_rate;
use crate::strums::Strum;
use crate::timing::Timing;
use crate::video::Size;
use skia_safe::gradient::{Colors, Gradient, Interpolation, shaders};
use skia_safe::{BlendMode, Canvas, Color, Color4f, Paint, PaintCap, PaintJoin, PaintStyle, Path, Point, Rect, Shader, TileMode};
use std::cell::Cell;

/// The middle of a figure, in the units that figures are drawn in. `Page::enter` moves it to where it belongs in the video.
pub const CENTRE: [f64; 2] = [270.0, 430.0];
/// The shorter side of a page.
pub const SHORT: f64 = 540.0;

/// What a figure is drawn on. It has the shape of the video, and its shorter side is always 540 units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Page {
    pub width: f64,
    pub height: f64,
    /// How far from its middle the figure is seen, to the sides and up or down, where the page does not end it: in a wide scene.
    pub beyond: Option<[f64; 2]>,
}

impl Page {
    /// The usual page, and the one for figures in a scene.
    pub const TALL: Page = Page { width: SHORT, height: 960.0, beyond: None };

    pub fn of(size: Size) -> Page {
        let (width, height) = (size.width as f64, size.height as f64);
        let short = width.min(height);
        Page { width: SHORT * width / short, height: SHORT * height / short, beyond: None }
    }

    /// Where the middle of the figure is: a little above the middle in tall videos, and exactly there in all others.
    pub fn centre(&self) -> [f64; 2] {
        let down = if self.height > self.width { self.height * CENTRE[1] / Page::TALL.height } else { self.height / 2.0 };
        [self.width / 2.0, down]
    }

    /// Puts the figure in the middle, and makes it smaller if the page is less than `needs` high.
    pub fn enter(&self, canvas: &Canvas, needs: f64) {
        let small = (self.height / needs).min(1.0) as f32;
        canvas.translate(point(self.centre())).scale((small, small)).translate(-point(CENTRE));
    }

    /// The left, top, right and bottom edge of the page, as a figure of full size sees them.
    pub fn edges(&self) -> [f64; 4] {
        if let Some([side, up]) = self.beyond {
            // The user can move the figure, so what is seen above it can be as far away as what is beside it.
            let far = side.max(up);
            return [CENTRE[0] - far, CENTRE[1] - far, CENTRE[0] + far, CENTRE[1] + far];
        }
        let [x, y] = self.centre();
        let (left, top) = (CENTRE[0] - x, CENTRE[1] - y);
        [left, top, left + self.width, top + self.height]
    }

    /// How far the farthest corner is from the middle of the figure.
    pub fn corner(&self) -> f64 {
        let [side, up] = self.beyond.unwrap_or_else(|| {
            let [left, top, right, bottom] = self.edges();
            [(CENTRE[0] - left).max(right - CENTRE[0]), (CENTRE[1] - top).max(bottom - CENTRE[1])]
        });
        side.hypot(up)
    }
}

/// A drawing that depends only on the moment in the song.
pub trait Scene: Sync {
    fn draw(&self, canvas: &Canvas, t: f64);

    /// Everything that decides how it looks, in a few letters, so that what was found out about it can be used again. `None` if
    /// nobody noted that.
    fn print(&self) -> Option<&str> {
        None
    }
}

/// A drawing with its fingerprint.
pub struct Known {
    pub scene: Box<dyn Scene>,
    pub print: String,
}

impl Scene for Known {
    fn draw(&self, canvas: &Canvas, t: f64) {
        self.scene.draw(canvas, t);
    }

    fn print(&self) -> Option<&str> {
        Some(&self.print)
    }
}

/// Something that changes slowly over the song.
pub type Curve = Box<dyn Fn(f64) -> f64 + Send + Sync>;

/// Follows a list of values, `per_second` of them.
pub fn follow(values: Vec<f64>, per_second: f64) -> Curve {
    Box::new(move |t| {
        let Some(last) = values.len().checked_sub(1) else { return 0.0 };
        let i = (t * per_second).clamp(0.0, last as f64);
        mix(values[i as usize], values[(i as usize + 1).min(last)], i.fract())
    })
}

/// Pure black, for light to be added to.
pub fn darkness(canvas: &Canvas) {
    canvas.clear(Color::BLACK);
}

pub fn point(p: [f64; 2]) -> Point {
    Point::new(p[0] as f32, p[1] as f32)
}

pub fn mix(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

pub fn ease(k: f64) -> f64 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

const RATE: f64 = 200.0;
/// Seconds in which the sound falls to about a third, after the song has ended.
pub const FALL: f64 = 0.4;

/// The strums as light: a quick glow, and a slow sway for movement that never jerks.
pub struct Pulse {
    /// Time and brightness. Even the quietest strum has to be seen.
    pub hits: Vec<(f64, f64)>,
    /// The strong strums, at least a third of a second apart, so that each travelling light can be followed.
    pub accents: Vec<(f64, f64)>,
    /// How strongly the light answers the strums. 1 is normal, 0 is a steady light. Movement does not change.
    pub lift: f64,
    glow: Vec<f64>,
    sway: Vec<f64>,
    beat: Vec<f64>,
    /// How far the light has come, in seconds of steady movement.
    way: Vec<f64>,
    /// Length of the song.
    end: f64,
}

impl Pulse {
    /// From the loudness of the song itself, so that what is loud is bright. Strums are as strong as they sound.
    pub fn hear(timing: &Timing) -> Pulse {
        if timing.punch.is_empty() {
            return Pulse::new(&timing.strums, timing.end);
        }
        let punch = follow(timing.punch.iter().map(|p| *p as f64).collect(), frame_rate());
        let strums: Vec<_> =
            timing.strums.iter().map(|s| Strum(s.0, (0..8).map(|i| punch(s.0 + i as f64 * 0.01)).fold(0.0, f64::max))).collect();
        let mut pulse = Pulse::new(&strums, timing.end);
        let n = pulse.glow.len();
        pulse.glow = (0..n).map(|i| punch(i as f64 / RATE)).collect();
        // Movement starts a little softer than light.
        let mut beat = 0.0;
        pulse.beat = pulse
            .glow
            .iter()
            .map(|g| {
                beat += (g - beat) * if *g > beat { 0.25 } else { 0.08 };
                beat
            })
            .collect();
        pulse.way = way(&pulse.beat, timing.end);
        pulse
    }

    pub fn new(strums: &[Strum], end: f64) -> Pulse {
        let n = (end * RATE).ceil() as usize + 1;
        let hits: Vec<_> = strums.iter().map(|s| (s.0, 0.35 + 0.65 * s.1.clamp(0.0, 1.0).powf(0.7))).collect();
        let raw: Vec<_> = strums.iter().map(|s| (s.0, s.1)).collect();
        let mut accents: Vec<(f64, f64)> = vec![];
        for &(t, s) in &raw {
            if s > 0.45 && accents.last().is_none_or(|a| t - a.0 > 0.33) {
                accents.push((t, 0.6 + 0.4 * s));
            }
        }
        let sway = running_average(&running_average(&envelope(&raw, n, 0.03, 0.25)));
        let beat = envelope(&hits, n, 0.025, 0.12);
        let way = way(&beat, end);
        Pulse { glow: envelope(&hits, n, 0.012, 0.2), hits, accents, lift: 1.0, sway, beat, way, end }
    }

    pub fn glow(&self, t: f64) -> f64 {
        self.eased(&self.glow, t) * self.lift
    }

    /// A short push on every strum, for movement.
    pub fn beat(&self, t: f64) -> f64 {
        self.eased(&self.beat, t)
    }

    /// The same push, for light.
    pub fn flash(&self, t: f64) -> f64 {
        self.beat(t) * self.lift
    }

    /// The moment a steady light would be where this one is: it runs on every strum and nearly rests in between.
    pub fn way(&self, t: f64) -> f64 {
        let last = self.way.len() - 1;
        let i = (t * RATE).clamp(0.0, last as f64);
        mix(self.way[i as usize], self.way[(i as usize + 1).min(last)], i.fract())
    }

    /// Before the song it holds still, for the parts that follow a little behind.
    pub fn sway(&self, t: f64) -> f64 {
        self.eased(&self.sway, t.max(0.0))
    }

    /// The sway of the song alone, which is nothing after its end.
    pub fn sway_in_song(&self, t: f64) -> f64 {
        between(&self.sway, t.max(0.0))
    }

    /// After the song its sound dies away. Gives the moment to listen to at `t`, and how much of it is left.
    pub fn heard(&self, t: f64) -> (f64, f64) {
        if t < self.end { (t, 1.0) } else { (self.end, (-(t - self.end) / FALL).exp()) }
    }

    fn eased(&self, a: &[f64], t: f64) -> f64 {
        let (moment, left) = self.heard(t);
        if t < self.end {
            return between(a, moment);
        }
        // The end may fall on the very last value, which has none after it.
        let i = moment * RATE;
        let at = |i: usize| a[i.min(a.len() - 1)];
        mix(at(i as usize), at(i as usize + 1), i.fract()) * left
    }
}

/// The number, time and brightness of each strum of the last `span` seconds, newest first.
pub fn recent(hits: &[(f64, f64)], t: f64, span: f64) -> impl Iterator<Item = (usize, f64, f64)> + '_ {
    let until = hits.partition_point(|h| h.0 <= t);
    (0..until).rev().map(|i| (i, hits[i].0, hits[i].1)).take_while(move |h| h.1 > t - span)
}

fn envelope(hits: &[(f64, f64)], n: usize, rise: f64, fall: f64) -> Vec<f64> {
    let mut out = vec![0.0f64; n];
    for &(t, s) in hits {
        let first = ((t - 0.02) * RATE).floor().max(0.0) as usize;
        for i in first..n.min(first + (RATE * fall * 5.0) as usize) {
            let d = i as f64 / RATE - t + 0.02;
            if d > 0.0 {
                out[i] = out[i].max(s * (1.0 - (-d / rise).exp()) * (-d / fall).exp());
            }
        }
    }
    out
}

/// Every beat pushes the light forward, and in between it nearly rests. It arrives on time all the same.
fn way(beat: &[f64], end: f64) -> Vec<f64> {
    let mut way = vec![0.0; beat.len()];
    for i in 1..way.len() {
        way[i] = way[i - 1] + 0.25 + 1.3 * beat[i];
    }
    let last = way.len() - 1;
    let before = last.saturating_sub(1);
    let all = mix(way[before], way[last], (end * RATE - before as f64).clamp(0.0, 1.0)).max(1e-9);
    way.iter_mut().for_each(|w| *w *= end / all);
    way
}

fn running_average(a: &[f64]) -> Vec<f64> {
    const REACH: usize = 16;
    let mut sum: f64 = a.iter().take(REACH).sum();
    (0..a.len())
        .map(|i| {
            sum += a.get(i + REACH).unwrap_or(&0.0) - if i > REACH { a[i - REACH - 1] } else { 0.0 };
            sum / (2 * REACH + 1) as f64
        })
        .collect()
}

fn between(a: &[f64], t: f64) -> f64 {
    let i = t * RATE;
    if t < 0.0 || i as usize + 1 >= a.len() {
        return 0.0;
    }
    mix(a[i as usize], a[i as usize + 1], i.fract())
}

/// A colour from its hexadecimal form, turned round the colour wheel.
pub fn colour(hex: u32, turn: f64) -> Color4f {
    let [r, g, b] = [16, 8, 0].map(|s| (hex >> s & 255) as f64 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (light, chroma) = ((max + min) / 2.0, max - min);
    if chroma == 0.0 {
        return Color4f::new(r as f32, g as f32, b as f32, 1.0);
    }
    let hue = if max == r {
        (g - b) / chroma
    } else if max == g {
        (b - r) / chroma + 2.0
    } else {
        (r - g) / chroma + 4.0
    };
    from_hue(hue + turn / 60.0, light, chroma)
}

/// A colour from its hue in degrees, and its saturation and lightness from 0 to 1.
pub fn hsl(hue: f64, saturation: f64, light: f64) -> Color4f {
    from_hue(hue / 60.0, light, saturation * (1.0 - (2.0 * light - 1.0).abs()))
}

fn from_hue(hue: f64, light: f64, chroma: f64) -> Color4f {
    let part = |shift: f64| {
        let h = (hue + shift).rem_euclid(6.0);
        (light + chroma * ((h - 3.0).abs() - 1.0).clamp(0.0, 1.0) - chroma / 2.0) as f32
    };
    Color4f::new(part(0.0), part(4.0), part(2.0), 1.0)
}

thread_local! {
    /// How much of its light everything is drawn with.
    static SHARE: Cell<f64> = const { Cell::new(1.0) };
}

/// Draws everything with only this share of its light, so that a lot of it can add up.
pub fn faintly(share: f64, draw: impl FnOnce()) {
    SHARE.set(share);
    draw();
    SHARE.set(1.0);
}

fn light(colour: Color4f, strength: f64) -> Paint {
    let mut paint = Paint::new(Color4f { a: (strength.clamp(0.0, 1.0) * SHARE.get()) as f32, ..colour }, None);
    paint.set_anti_alias(true).set_blend_mode(BlendMode::Plus).set_dither(true);
    paint
}

/// One plain line of light.
pub fn stroke(canvas: &Canvas, path: &Path, colour: Color4f, strength: f64, width: f64) {
    shaded(canvas, path, colour, None, strength, width);
}

fn shaded(canvas: &Canvas, path: &Path, colour: Color4f, shader: Option<&Shader>, strength: f64, width: f64) {
    let mut paint = light(colour, strength);
    paint.set_style(PaintStyle::Stroke).set_stroke_cap(PaintCap::Round).set_stroke_join(PaintJoin::Round);
    paint.set_stroke_width(width as f32).set_shader(shader.cloned());
    canvas.draw_path(path, &paint);
}

const NEON: [(f64, f64); 3] = [(7.0, 0.13), (3.0, 0.28), (1.0, 1.0)];

/// A neon stroke: wide and faint, then narrow and bright.
pub fn neon(canvas: &Canvas, path: &Path, colour: Color4f, strength: f64, width: f64) {
    for (wide, faint) in NEON {
        stroke(canvas, path, colour, strength * faint, width * wide);
    }
}

/// A neon stroke whose colour changes from the centre of the picture outward.
pub fn neon_outward(canvas: &Canvas, path: &Path, stops: &[Color4f], places: &[f32], reach: f64, strength: f64, width: f64) {
    let colours = Colors::new(stops, Some(places), TileMode::Clamp, None);
    let shader = shaders::radial_gradient((point(CENTRE), reach as f32), &Gradient::new(colours, Interpolation::default()), None);
    for (wide, faint) in NEON {
        shaded(canvas, path, stops[0], shader.as_ref(), strength * faint, width * wide);
    }
}

/// A soft round light.
pub fn halo(canvas: &Canvas, [x, y]: [f64; 2], radius: f64, colour: Color4f, strength: f64) {
    let (centre, r) = (Point::new(x as f32, y as f32), radius as f32);
    let stops = [colour, Color4f { a: 0.4, ..colour }, Color4f { a: 0.0, ..colour }];
    let colours = Colors::new(&stops, Some(&[0.0, 0.25, 1.0]), TileMode::Clamp, None);
    let mut paint = light(colour, strength);
    paint.set_shader(shaders::radial_gradient((centre, r), &Gradient::new(colours, Interpolation::default()), None));
    canvas.draw_rect(Rect::from_xywh(centre.x - r, centre.y - r, 2.0 * r, 2.0 * r), &paint);
}
