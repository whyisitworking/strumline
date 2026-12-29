//! A light circles without end. Each strong strum leaves a curl behind it that unrolls and drifts outward.
use crate::draw::{CENTRE, Pulse, Scene, colour, darkness, ease, halo, hsl, mix, neon, point, recent};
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

pub struct Fern {
    pulse: Pulse,
    turn: f64,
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
    pub fn from_timing(timing: &Timing, turn: f64) -> Fern {
        Fern::new(&timing.strums, timing.end, turn)
    }

    pub fn new(strums: &[Strum], end: f64, turn: f64) -> Fern {
        Fern { pulse: Pulse::new(strums, end), turn, light: colour(0xf3ff8a, turn) }
    }
}

impl Scene for Fern {
    fn draw(&self, canvas: &Canvas, t: f64) {
        darkness(canvas);
        let ahead = t * SPEED;
        // A place on the spiral, by how many radians it lies behind the light.
        let behind = |q: f64| {
            let r = RADIUS * (WIDEN * q).exp();
            (r, [CENTRE[0] + (ahead - q).cos() * r, CENTRE[1] + (ahead - q).sin() * r])
        };
        let reach = (ahead + 2.2).min((760.0 / RADIUS).ln() / WIDEN);
        for k in 0..BANDS {
            let share = k as f64 / BANDS as f64;
            let mut path = PathBuilder::new();
            for i in 0..=26 {
                let p = point(behind(reach * (share + i as f64 / 26.0 / BANDS as f64)).1);
                if i == 0 { path.move_to(p) } else { path.line_to(p) };
            }
            let strength = if k == 0 { 0.8 } else { 0.42 } + 0.4 * self.pulse.glow(t - k as f64 * 0.09);
            neon(canvas, &path.detach(), hsl(mix(62.0, 168.0, share) + self.turn, 0.85, 0.62), strength, 1.7 + k as f64 * 0.22);
        }
        for (_, time, bright) in recent(&self.pulse.accents, t, reach / SPEED) {
            let age = t - time;
            let q = age * SPEED;
            let (r, p) = behind(q);
            let open = ease(age / 1.5);
            let roll = mix(0.95, 0.2, open) + 0.035 * self.pulse.sway(t - q * 0.11);
            let length = r * 0.062 * (0.55 + 0.6 * bright) * mix(0.35, 1.0, open);
            let mut path = PathBuilder::new();
            curl(&mut path, p, ahead - q - 0.35, length, roll, 17, ease((r - 100.0) / 30.0));
            let born = (-age * 1.8).exp();
            let tint = hsl(mix(56.0, 165.0, (q / 22.0).min(1.0)) + self.turn, 0.9, 0.62 + 0.22 * born);
            neon(canvas, &path.detach(), tint, 0.42 + 0.55 * born + 0.42 * self.pulse.glow(t - q * 0.12), 1.2 + r * 0.0022 + born);
        }
        let (at, glow) = (behind(0.0).1, self.pulse.glow(t));
        halo(canvas, at, 28.0 + 42.0 * glow, self.light, 0.6 + 0.4 * glow);
        halo(canvas, at, 10.0 + 7.0 * glow, Color4f::new(1.0, 1.0, 1.0, 1.0), 1.0);
    }
}
