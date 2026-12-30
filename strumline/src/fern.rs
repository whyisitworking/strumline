//! A light circles without end. Each strong strum leaves a curl behind it that unrolls and drifts outward.
use crate::draw::{CENTRE, FALL, Page, Pulse, SHORT, Scene, darkness, ease, halo, mix, neon, point, recent};
use crate::look::Look;
use crate::strums::Strum;
use crate::timing::Timing;
use skia_safe::{Canvas, Color4f, PathBuilder};

/// How fast the light circles, in radians a second.
const SPEED: f64 = 0.78;
/// How fast the spiral widens behind it.
const WIDEN: f64 = 0.098;
/// The circle the light runs on.
const RADIUS: f64 = 74.0;
const BANDS: usize = 9;
/// Lines in each band, and how far out the spiral goes on the usual page.
const PIECES: f64 = 26.0;
const OUTER: f64 = 760.0;
/// How much further than the farthest corner the spiral goes, so that its end is never seen.
const BEYOND: f64 = 1.27;

pub struct Fern {
    page: Page,
    pulse: Pulse,
    look: Look,
    light: Color4f,
}

/// A curl that starts at `p` heading `way`, with small ones along it, `leaves` times their full size.
fn curl(path: &mut PathBuilder, mut p: [f64; 2], mut way: f64, mut length: f64, turn: f64, pieces: usize, leaves: f64) {
    path.move_to(point(p));
    for i in 0..pieces {
        p = [p[0] + way.cos() * length, p[1] + way.sin() * length];
        path.line_to(point(p));
        if leaves > 0.0 && (2..15).contains(&i) {
            curl(path, p, way - 1.25, leaves * length * 0.34 * (1.0 - i as f64 / 20.0), 0.3, 9, 0.0);
            path.move_to(point(p));
        }
        way += turn * (1.0 + i as f64 * 0.055);
        length *= 0.945;
    }
}

impl Fern {
    /// Draws on a page of another shape.
    pub fn on(self, page: Page) -> Fern {
        Fern { page, ..self }
    }

    /// Answers the strums with this many times the light.
    pub fn glowing(mut self, glow: f64) -> Fern {
        self.pulse.lift = glow;
        self
    }

    pub fn from_timing(timing: &Timing, look: impl Into<Look>) -> Fern {
        Fern { pulse: Pulse::hear(timing), ..Fern::new(&timing.strums, timing.end, look) }
    }

    pub fn new(strums: &[Strum], end: f64, look: impl Into<Look>) -> Fern {
        let look = look.into();
        Fern { page: Page::TALL, pulse: Pulse::new(strums, end), light: look.colour(0xf3ff8a, 0.0), look }
    }
}

impl Scene for Fern {
    fn draw(&self, canvas: &Canvas, t: f64) {
        darkness(canvas);
        self.page.enter(canvas, SHORT);
        // After the song the light does not stop dead: it slows down as the glow dies away.
        let (heard, left) = self.pulse.heard(t);
        let coast = (self.pulse.way(heard) - self.pulse.way(heard - 0.05)) / 0.05 * FALL * (1.0 - left);
        let ahead = (self.pulse.way(heard) + coast) * SPEED;
        // A place on the spiral, by how many radians it lies behind the light.
        let behind = |q: f64| {
            // Each strum is a wave that runs outward along the spiral.
            let r = RADIUS * (WIDEN * q).exp() * (1.0 + 0.12 * self.pulse.beat(t - q * 0.025));
            (r, [CENTRE[0] + (ahead - q).cos() * r, CENTRE[1] + (ahead - q).sin() * r])
        };
        let [left, top, right, bottom] = self.page.edges();
        let corner = (CENTRE[0] - left).max(right - CENTRE[0]).hypot((CENTRE[1] - top).max(bottom - CENTRE[1]));
        let outer = OUTER.max(BEYOND * corner);
        let turns = |r: f64| (r / RADIUS).ln() / WIDEN;
        let reach = (ahead + 2.2).min(turns(outer));
        // A larger spiral needs more pieces to look round.
        let pieces = (PIECES * turns(outer) / turns(OUTER) * (outer / OUTER).sqrt()).ceil() as usize;
        for k in 0..BANDS {
            let share = k as f64 / BANDS as f64;
            let mut path = PathBuilder::new();
            for i in 0..=pieces {
                let p = point(behind(reach * (share + i as f64 / pieces as f64 / BANDS as f64)).1);
                if i == 0 {
                    path.move_to(p)
                } else {
                    path.line_to(p)
                };
            }
            let strength = if k == 0 { 0.7 } else { 0.34 } + 0.6 * self.pulse.glow(t - k as f64 * 0.03);
            neon(canvas, &path.detach(), self.look.hsl(mix(62.0, 168.0, share), 0.85, 0.62, share), strength, 1.7 + k as f64 * 0.22);
        }
        for (_, time, bright) in recent(&self.pulse.accents, t, 4.0 * reach / SPEED) {
            let age = t - time;
            let q = ahead - self.pulse.way(time) * SPEED;
            if q > reach {
                break;
            }
            let (r, p) = behind(q);
            let open = ease(age / 0.5);
            let roll = mix(0.95, 0.2, open) + 0.035 * self.pulse.sway(t - q * 0.11);
            let length = r * 0.062 * (0.55 + 0.6 * bright) * mix(0.35, 1.0, open);
            let mut path = PathBuilder::new();
            curl(&mut path, p, ahead - q - 0.35, length, roll, 17, ease((r - 100.0) / 30.0));
            let born = (-age * 1.8).exp();
            // Its light, while the width of its lines stays.
            let fresh = born * self.pulse.lift;
            let place = (q / 22.0).min(1.0);
            let tint = self.look.hsl(mix(56.0, 165.0, place), 0.9, (0.62 + 0.22 * fresh).min(1.0), place);
            neon(canvas, &path.detach(), tint, 0.34 + 0.5 * fresh + 0.6 * self.pulse.glow(t - q * 0.03), 1.2 + r * 0.0022 + born);
        }
        let flash = self.pulse.flash(t);
        halo(canvas, CENTRE, 44.0 + 66.0 * flash, self.light, 0.05 + 0.65 * flash);
        let (at, glow) = (behind(0.0).1, self.pulse.glow(t));
        halo(canvas, at, 28.0 + 42.0 * glow, self.light, 0.6 + 0.4 * glow);
        halo(canvas, at, 10.0 + 7.0 * glow, Color4f::new(1.0, 1.0, 1.0, 1.0), 1.0);
    }
}
