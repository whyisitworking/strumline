//! One line that curls into a dragon curve as the music fills, and lets go again.
use crate::curves::PER_SECOND;
use crate::draw::{CENTRE, Curve, Page, Pulse, Scene, darkness, ease, follow, halo, mix, neon, neon_outward, point, recent};
use crate::look::Look;
use crate::strums::Strum;
use crate::timing::Timing;
use skia_safe::{Canvas, Color4f, PathBuilder};
use std::f64::consts::{FRAC_PI_2, PI};

const FOLDS: usize = 9;
const STEPS: usize = 1 << FOLDS;
/// Seconds a light takes from the middle to the ends.
const REACH: f64 = 1.6;
/// Seconds it takes at least to curl up fully, or to let go.
const SLOW: f64 = 10.0;
/// Camera positions a second.
const CAMERA_RATE: f64 = 10.0;

/// The height it takes at most, measured over whole songs.
const NEEDS: f64 = 690.0;

pub struct Curl {
    page: Page,
    pulse: Pulse,
    /// How sharply every crease is folded, in degrees.
    angle: Curve,
    /// Which way the line lies, and the logarithm of its size, smoothed over seconds.
    lie: Curve,
    size: Curve,
    outward: [Color4f; 3],
    light: Color4f,
    tip: Color4f,
    heart: Color4f,
}

/// How tightly to curl for how full the music is.
fn fold(energy: f64) -> f64 {
    let points = [(0.0, 12.0), (0.5, 55.0), (0.85, 90.0), (1.0, 99.0)];
    let i = points.partition_point(|p| p.0 <= energy).clamp(1, 3);
    let ((a, from), (b, to)) = (points[i - 1], points[i]);
    mix(from, to, ((energy - a) / (b - a)).clamp(0.0, 1.0))
}

fn smooth(values: &[f64], deviation: f64) -> Vec<f64> {
    let (n, reach) = (values.len() as i64, (2.5 * deviation) as i64);
    (0..n)
        .map(|i| {
            let (mut sum, mut weight) = (0.0, 0.0);
            for j in -reach..=reach {
                let f = (-((j * j) as f64) / (2.0 * deviation * deviation)).exp();
                sum += values[(i + j).clamp(0, n - 1) as usize] * f;
                weight += f;
            }
            sum / weight
        })
        .collect()
}

impl Curl {
    /// Draws on a page of another shape.
    pub fn on(self, page: Page) -> Curl {
        Curl { page, ..self }
    }

    /// Answers the strums with this many times the light.
    pub fn glowing(mut self, glow: f64) -> Curl {
        self.pulse.lift = glow;
        self
    }

    pub fn from_timing(timing: &Timing, look: impl Into<Look>) -> Curl {
        let angles: Vec<f64> = timing.energy.iter().map(|e| fold(*e as f64)).collect();
        // It opens almost straight, and lets go at the end. A short song curls less, so that it never snaps shut.
        let end = timing.end;
        let long = (0.08 * end).max(SLOW).min((end - 0.5) / 2.0).max(0.1);
        let full = (long / SLOW).min(1.0);
        let angles = follow(smooth(&angles, 2.0 * PER_SECOND), PER_SECOND);
        let angle = move |t: f64| mix(4.0, angles(t), full * ease(t / long) * ease((end - 0.5 - t) / long));
        Curl { pulse: Pulse::hear(timing), ..Curl::new(&timing.strums, end, Box::new(angle), look) }
    }

    pub fn new(strums: &[Strum], end: f64, angle: Curve, look: impl Into<Look>) -> Curl {
        let look = look.into();
        let mut curl = Curl {
            page: Page::TALL,
            pulse: Pulse::new(strums, end),
            angle,
            lie: Box::new(|_| 0.0),
            size: Box::new(|_| 0.0),
            outward: [(0x7df3ff, 0.0), (0x2f9dff, 0.5), (0x5a4bff, 1.0)].map(|(c, place)| look.colour(c, place)),
            light: look.colour(0xbff6ff, 0.0),
            tip: look.colour(0xe9fdff, 0.0),
            heart: look.colour(0x8ff4ff, 0.0),
        };
        // The camera is worked out ahead: it keeps the long side upright and the size steady.
        let (mut lies, mut sizes, mut before) = (vec![], vec![], 0.0f64);
        for i in 0..(end * CAMERA_RATE).ceil() as usize + 2 {
            // The camera looks a little past the end, and must not change with what rests there.
            let p = curl.shape(i as f64 / CAMERA_RATE, Pulse::sway_in_song);
            let sum = |f: &dyn Fn(f64, f64) -> f64| p.iter().map(|p| f(p[0], p[1])).sum::<f64>();
            let lie = 0.5 * sum(&|x, y| 2.0 * x * y).atan2(sum(&|x, y| x * x - y * y));
            before = lie - ((lie - before) / PI).round() * PI;
            lies.push(before);
            sizes.push((sum(&|x, y| x * x + y * y) / p.len() as f64).sqrt().ln());
        }
        curl.lie = follow(smooth(&lies, 10.0), CAMERA_RATE);
        curl.size = follow(smooth(&sizes, 10.0), CAMERA_RATE);
        curl
    }

    pub fn angle(&self, t: f64) -> f64 {
        (self.angle)(t)
    }

    /// Every corner of the line, around its own middle, in steps.
    fn shape(&self, t: f64, sway: fn(&Pulse, f64) -> f64) -> Vec<[f64; 2]> {
        // The larger creases lead and the finer ones follow, so a change ripples down through the line.
        let turns: [f64; FOLDS] = std::array::from_fn(|j| {
            self.angle((t - j as f64 * 0.28).max(0.0)).to_radians() + 0.05 * sway(&self.pulse, t - j as f64 * 0.09)
        });
        let (mut points, mut way) = (vec![[0.0, 0.0]], 0.0f64);
        for i in 0..STEPS {
            if i > 0 {
                let halvings = i.trailing_zeros() as usize;
                let side = if (i >> halvings) % 4 == 1 { 1.0 } else { -1.0 };
                way += side * turns[FOLDS - 1 - halvings];
            }
            let [x, y] = points[i];
            points.push([x + way.cos(), y + way.sin()]);
        }
        let middle = [0, 1].map(|n| points.iter().map(|p| p[n]).sum::<f64>() / points.len() as f64);
        points.iter().map(|p| [p[0] - middle[0], p[1] - middle[1]]).collect()
    }
}

impl Scene for Curl {
    fn draw(&self, canvas: &Canvas, t: f64) {
        darkness(canvas);
        self.page.enter(canvas, NEEDS);
        let (beat, glow) = (self.pulse.beat(t), self.pulse.glow(t));
        let zoom = 165.0 / (self.size)(t).exp() * (1.0 + 0.07 * beat);
        let (sin, cos) = (FRAC_PI_2 - (self.lie)(t) + 0.16 * (t * 0.13).sin()).sin_cos();
        let p: Vec<[f64; 2]> = self
            .shape(t, Pulse::sway)
            .iter()
            .map(|[x, y]| [CENTRE[0] + (x * cos - y * sin) * zoom, CENTRE[1] + (x * sin + y * cos) * zoom])
            .collect();
        // Rounded corners: each piece runs from the middle of one step to the middle of the next.
        let half = |i: usize, j: usize| point([(p[i][0] + p[j][0]) / 2.0, (p[i][1] + p[j][1]) / 2.0]);
        let piece = |path: &mut PathBuilder, i: usize, first: bool| {
            if first {
                path.move_to(half(i, i.saturating_sub(1)));
            }
            path.quad_to(point(p[i]), half(i, (i + 1).min(STEPS)));
        };
        let width = (zoom * 0.13).clamp(1.5, 2.6);
        let middle = STEPS / 2;
        let mut all = PathBuilder::new();
        (0..=STEPS).for_each(|i| piece(&mut all, i, i == 0));
        // The sketch's colours start 10 units from the centre of a circle of 360.
        let places = [10.0, 10.0 + 0.45 * 350.0, 360.0].map(|r: f32| r / 360.0);
        neon_outward(canvas, &all.detach(), &self.outward, &places, 360.0, 0.4 + 0.5 * glow, width);

        for (_, time, bright) in recent(&self.pulse.accents, t, REACH + 0.4) {
            let head = (t - time) / REACH * middle as f64;
            let (from, to) = ((head - 26.0).max(0.0) as usize, middle.min(head as usize));
            if head <= 0.0 || from > to {
                continue;
            }
            let fade = bright * self.pulse.lift * (1.0 - 0.55 * (head / middle as f64).min(1.0));
            let mut path = PathBuilder::new();
            (from..=to).for_each(|j| piece(&mut path, middle + j, j == from));
            (from..=to).for_each(|j| piece(&mut path, middle - to + (j - from), j == from));
            neon(canvas, &path.detach(), self.light, fade * 0.5, width * 1.35);
            if head <= middle as f64 {
                for i in [middle as f64 + head, middle as f64 - head] {
                    let j = (i as usize).min(STEPS - 1);
                    let k = i - j as f64;
                    halo(canvas, [mix(p[j][0], p[j + 1][0], k), mix(p[j][1], p[j + 1][1], k)], 20.0, self.tip, fade * 0.3);
                }
            }
        }
        halo(canvas, p[middle], 30.0 + 70.0 * glow, self.heart, 0.2 + 0.45 * glow);
    }
}
