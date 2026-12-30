//! Every strong strum leaves the centre as light, and splits at each fork.
use crate::curves::PER_SECOND;
use crate::draw::{CENTRE, Curve, Page, Pulse, Scene, darkness, follow, halo, mix, neon, point, recent, stroke};
use crate::look::Look;
use crate::strums::Strum;
use crate::timing::Timing;
use skia_safe::{Canvas, Color4f, PathBuilder};
use std::f64::consts::{FRAC_PI_2, TAU};

const FORKS: usize = 6;
const ARMS: usize = 6;
/// Seconds that light takes to cross one stretch of branch.
const STEP: f64 = 0.2;
const COLOURS: [u32; FORKS] = [0xffe2b8, 0xffc08a, 0xff946c, 0xff6a6a, 0xf04b7e, 0xc93c94];

/// The height it takes at most, measured over whole songs.
const NEEDS: f64 = 910.0;

pub struct Unfurl {
    page: Page,
    pulse: Pulse,
    /// How open it is, from 0 to 1.
    open: Curve,
    colours: Vec<Color4f>,
    centre: Color4f,
    bead: Color4f,
}

impl Unfurl {
    /// Draws on a page of another shape.
    pub fn on(self, page: Page) -> Unfurl {
        Unfurl { page, ..self }
    }

    /// Answers the strums with this many times the light.
    pub fn glowing(mut self, glow: f64) -> Unfurl {
        self.pulse.lift = glow;
        self
    }

    pub fn from_timing(timing: &Timing, look: impl Into<Look>) -> Unfurl {
        let energy = timing.energy.iter().map(|e| *e as f64).collect();
        Unfurl { pulse: Pulse::hear(timing), ..Unfurl::new(&timing.strums, timing.end, follow(energy, PER_SECOND), look) }
    }

    pub fn new(strums: &[Strum], end: f64, open: Curve, look: impl Into<Look>) -> Unfurl {
        let look = look.into();
        Unfurl {
            page: Page::TALL,
            pulse: Pulse::new(strums, end),
            open,
            colours: COLOURS.iter().enumerate().map(|(d, &c)| look.colour(c, d as f64 / (FORKS - 1) as f64)).collect(),
            centre: look.colour(0xffb070, 0.0),
            bead: look.colour(0xfff4e2, 0.0),
        }
    }
}

impl Scene for Unfurl {
    fn draw(&self, canvas: &Canvas, t: f64) {
        darkness(canvas);
        self.page.enter(canvas, NEEDS);
        let glow = self.pulse.glow(t);
        halo(canvas, CENTRE, 44.0 + 58.0 * glow, self.centre, 0.3 + 0.5 * glow);
        let lights: Vec<_> = recent(&self.pulse.accents, t, FORKS as f64 * STEP + 0.35).collect();
        let mut length = mix(98.0, 134.0, (self.open)(t));
        // Where each branch starts, and which way it points.
        let mut buds: Vec<([f64; 2], f64)> = (0..ARMS).map(|k| (CENTRE, -FRAC_PI_2 + k as f64 * TAU / ARMS as f64 + t * 0.035)).collect();
        for d in 0..FORKS {
            let u = t - d as f64 * 0.3;
            let spread = 1.02 + 0.2 * (u * 0.115).sin() + 0.13 * (u * 0.271 + 1.3).sin() + 0.16 * self.pulse.sway(t - d as f64 * STEP);
            let bend = 0.5 * (u * 0.163 + 0.6).sin();
            let mut path = PathBuilder::new();
            let (mut next, mut branches) = (Vec::with_capacity(buds.len() * 2), Vec::with_capacity(buds.len()));
            for (i, &(a, way)) in buds.iter().enumerate() {
                let side = if d > 0 && i % 2 == 1 { -1.0 } else { 1.0 };
                let h = way + bend * 0.5 * side;
                let m = [a[0] + way.cos() * length * 0.55, a[1] + way.sin() * length * 0.55];
                let b = [m[0] + h.cos() * length * 0.5, m[1] + h.sin() * length * 0.5];
                path.move_to(point(a)).quad_to(point(m), point(b));
                branches.push([a, m, b]);
                next.push((b, h + spread));
                next.push((b, h - spread));
            }
            let width = (2.5 * 0.86f64.powi(d as i32)).max(0.9);
            neon(canvas, &path.detach(), self.colours[d], 0.32 + 0.4 * self.pulse.glow(t - d as f64 * 0.03), width);

            // The travelling light: a short comet on this stretch of every branch.
            for &(_, time, bright) in &lights {
                let head = (t - time) / STEP - d as f64;
                let (from, to) = ((head - 0.75).clamp(0.0, 1.0), head.clamp(0.0, 1.0));
                if head <= 0.0 || from >= 1.0 {
                    continue;
                }
                let (mut comet, mut beads) = (PathBuilder::new(), PathBuilder::new());
                let pieces = if d < 3 { 5 } else { 3 };
                for [a, m, b] in &branches {
                    let on = |k: f64| {
                        let i = 1.0 - k;
                        [0, 1].map(|n| i * i * a[n] + 2.0 * i * k * m[n] + k * k * b[n])
                    };
                    comet.move_to(point(on(from)));
                    for j in 1..=pieces {
                        comet.line_to(point(on(mix(from, to, j as f64 / pieces as f64))));
                    }
                    let [x, y] = on(to);
                    beads.move_to(point([x, y])).line_to(point([x + 0.01, y]));
                }
                let strength = bright * self.pulse.lift * 0.84f64.powi(d as i32);
                neon(canvas, &comet.detach(), self.colours[d], strength * 0.95, width * 1.5);
                if head < 1.0 {
                    stroke(canvas, &beads.detach(), self.bead, strength, width * 2.6);
                }
            }
            buds = next;
            length *= 0.775;
        }
    }
}
