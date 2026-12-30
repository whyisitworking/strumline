//! Wheels turning on wheels, with a light at the tip that draws one flower after another.
use crate::draw::{CENTRE, Page, Pulse, SHORT, Scene, darkness, ease, halo, neon, point, recent, stroke};
use crate::look::Look;
use crate::strums::Strum;
use crate::timing::Timing;
use skia_safe::{Canvas, Color4f, PathBuilder, PathDirection};
use std::f64::consts::{FRAC_PI_2, TAU};

const WHEELS: usize = 4;
/// How fast each wheel turns compared with the one before, how much smaller it is, and the hue of the flower.
const FLOWERS: [(f64, f64, f64); 6] =
    [(-4.0, 0.36, 38.0), (-3.0, 0.42, 345.0), (4.0, 0.36, 190.0), (-5.0, 0.31, 280.0), (5.0, 0.3, 150.0), (-3.0, 0.36, 18.0)];
/// Points along the trail, and the pieces it fades in.
const TRAIL: usize = 3000;
const PIECES: usize = 20;

pub struct Circles {
    page: Page,
    pulse: Pulse,
    /// Seconds for one flower.
    flower: f64,
    look: Look,
    ring: Color4f,
    wheel: Color4f,
    light: Color4f,
}

impl Circles {
    /// Draws on a page of another shape.
    pub fn on(self, page: Page) -> Circles {
        Circles { page, ..self }
    }

    /// Answers the strums with this many times the light.
    pub fn glowing(mut self, glow: f64) -> Circles {
        self.pulse.lift = glow;
        self
    }

    /// Flowers of about 23 seconds, of which the last closes as the song ends.
    pub fn from_timing(timing: &Timing, look: impl Into<Look>) -> Circles {
        let fewer = (timing.end / 23.0).floor().max(1.0);
        let off = |flowers: f64| (timing.end / flowers - 23.0).abs();
        let flowers = if off(fewer) <= off(fewer + 1.0) { fewer } else { fewer + 1.0 };
        Circles { pulse: Pulse::hear(timing), ..Circles::new(&timing.strums, timing.end, timing.end / flowers, look) }
    }

    pub fn new(strums: &[Strum], end: f64, flower: f64, look: impl Into<Look>) -> Circles {
        let look = look.into();
        let [ring, wheel, light] = [(0xffe9bd, 0.0), (0x9fb4d8, 1.0), (0xffd98a, 0.0)].map(|(c, place)| look.colour(c, place));
        Circles { page: Page::TALL, pulse: Pulse::new(strums, end), flower, look, ring, wheel, light }
    }

    /// Close to 0 where one flower changes into the next, and 1 everywhere else.
    fn settled(&self, t: f64) -> f64 {
        let into = self.pulse.way(t).rem_euclid(self.flower);
        ease(into.min(self.flower - into) / 0.5)
    }

    /// The centre of each wheel, and last the light. A strum stretches the smallest wheels.
    pub fn wheels(&self, t: f64) -> [[f64; 2]; WHEELS + 1] {
        let way = self.pulse.way(t);
        let n = (way / self.flower).floor().max(0.0);
        let (speed, shrink, _) = FLOWERS[n as usize % FLOWERS.len()];
        let round = (way / self.flower - n) * TAU;
        let sum: f64 = (0..WHEELS as i32).map(|i| shrink.powi(i)).sum();
        let sway = self.pulse.sway(t) * self.settled(t);
        let mut at = [CENTRE; WHEELS + 1];
        for i in 0..WHEELS {
            let a = round * speed.powi(i as i32) - FRAC_PI_2;
            let stretch = 1.0 + (i as f64 - 1.0).max(0.0) * 0.75 * sway;
            let r = 236.0 / sum * shrink.powi(i as i32) * stretch;
            at[i + 1] = [at[i][0] + a.cos() * r, at[i][1] + a.sin() * r];
        }
        at
    }

    fn tip(&self, t: f64) -> [f64; 2] {
        self.wheels(t)[WHEELS]
    }
}

impl Scene for Circles {
    fn draw(&self, canvas: &Canvas, t: f64) {
        darkness(canvas);
        self.page.enter(canvas, SHORT);
        // The whole flower swells a little with every strum.
        let beat = self.pulse.beat(t);
        let swell = (1.0 + 0.06 * beat) as f32;
        canvas.save();
        canvas.translate(point(CENTRE)).scale((swell, swell)).translate(-point(CENTRE));
        let flash = self.pulse.flash(t);
        halo(canvas, CENTRE, 40.0 + 60.0 * flash, self.light, 0.05 + 0.5 * flash);
        // Points at fixed moments in the song, so the finished curve holds perfectly still behind the light.
        let gap = self.flower * 0.98 / TRAIL as f64;
        // After the song the flower stays whole.
        let newest = (self.pulse.heard(t).0 / gap) as usize;
        for b in 0..PIECES {
            let Some(to) = newest.checked_sub(b * TRAIL / PIECES).filter(|n| *n > 0) else { break };
            let from = to.saturating_sub(TRAIL / PIECES);
            let k = b as f64 / PIECES as f64;
            let strength = 0.75 * (1.0 - k).powf(1.15) + 0.06 + 0.45 * self.pulse.glow(t - k * 0.25) * (1.0 - 0.6 * k);
            // Every flower keeps its own colour, also where a piece crosses from one into the next.
            let flower = |i: usize| (self.pulse.way(i as f64 * gap) / self.flower) as usize;
            let mut start = self.tip(if b == 0 { t } else { to as f64 * gap });
            for n in (flower(from)..=flower(to)).rev() {
                let mut path = PathBuilder::new();
                path.move_to(point(start));
                for i in (from..=to).rev().filter(|i| flower(*i) == n) {
                    start = self.tip(i as f64 * gap);
                    path.line_to(point(start));
                }
                let kind = n % FLOWERS.len();
                let place = kind as f64 / (FLOWERS.len() - 1) as f64;
                neon(canvas, &path.detach(), self.look.hsl(FLOWERS[kind].2, 0.95, 0.70 - 0.12 * k, place), strength, 2.0);
            }
        }
        for (_, time, bright) in recent(&self.pulse.accents, t, 3.2) {
            let age = t - time;
            let mut path = PathBuilder::new();
            path.add_circle(point(self.tip(time)), (3.0 + 52.0 * bright * (1.0 - (-age * 4.0).exp())) as f32, PathDirection::CW);
            neon(canvas, &path.detach(), self.ring, bright * self.pulse.lift * (-age * 1.7).exp() * 0.7, 1.2);
        }
        let (wheels, glow) = (self.wheels(t), self.pulse.glow(t));
        let mut path = PathBuilder::new();
        for w in wheels.windows(2) {
            path.add_circle(point(w[0]), (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) as f32, PathDirection::CW);
            path.move_to(point(w[0])).line_to(point(w[1]));
        }
        stroke(canvas, &path.detach(), self.wheel, (0.24 + 0.14 * glow) * self.settled(t), 1.0);
        halo(canvas, wheels[WHEELS], 26.0 + 38.0 * glow, self.light, 0.65 + 0.35 * glow);
        halo(canvas, wheels[WHEELS], 9.0 + 7.0 * glow, Color4f::new(1.0, 1.0, 1.0, 1.0), 1.0);
        canvas.restore();
    }
}
