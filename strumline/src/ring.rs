//! A ring of light in which every bar is one pitch, as bright and long as it is loud. Low pitches start at the upper left.
use crate::draw::{CENTRE, Page, Pulse, SHORT, Scene, darkness, halo, mix, neon, point, stroke};
use crate::look::Look;
use crate::loudness::PITCHES;
use crate::spectrum::frame_rate;
use crate::timing::Timing;
use skia_safe::{Canvas, Color4f, PathBuilder, PathDirection};
use std::f64::consts::{FRAC_PI_2, TAU};

const RADIUS: f64 = 172.0;
/// The part of the circle left open at the top.
const OPEN: f64 = 0.16;
/// Bars that share one cloud of light.
const CLOUD: usize = 6;

pub struct Ring {
    page: Page,
    pulse: Pulse,
    pitches: Vec<[f32; PITCHES]>,
    bar: Color4f,
    hot: Color4f,
    cloud: Color4f,
    end: f64,
}

impl Ring {
    /// Draws on a page of another shape.
    pub fn on(self, page: Page) -> Ring {
        Ring { page, ..self }
    }

    /// Answers the strums with this many times the light.
    pub fn glowing(mut self, glow: f64) -> Ring {
        self.pulse.lift = glow;
        self
    }

    pub fn from_timing(timing: &Timing, look: impl Into<Look>) -> Ring {
        let look = look.into();
        let [bar, hot, cloud] = [(0xff5a3c, 0.0), (0xffc9a8, 1.0), (0xff2a1a, 0.5)].map(|(c, place)| look.colour(c, place));
        Ring { page: Page::TALL, pulse: Pulse::hear(timing), pitches: timing.pitches.clone(), bar, hot, cloud, end: timing.end }
    }

    fn loud(&self, k: usize, t: f64) -> f64 {
        let i = t.max(0.0) * frame_rate();
        let at = |i: usize| self.pitches.get(i).map_or(0.0, |p| p[k] as f64);
        mix(at(i as usize), at(i as usize + 1), i.fract())
    }
}

impl Scene for Ring {
    fn draw(&self, canvas: &Canvas, t: f64) {
        darkness(canvas);
        self.page.enter(canvas, SHORT);
        let (beat, glow) = (self.pulse.beat(t), self.pulse.glow(t));
        let (flash, lift) = (self.pulse.flash(t), self.pulse.lift);
        let radius = RADIUS * (1.0 + 0.05 * beat);
        // Anticlockwise from the upper left, over the bottom, to the upper right.
        let way = |k: f64| -FRAC_PI_2 - TAU * mix(OPEN / 2.0, 1.0 - OPEN / 2.0, k / (PITCHES - 1) as f64);
        let on = |a: f64, r: f64| [CENTRE[0] + a.cos() * r, CENTRE[1] + a.sin() * r];
        // Before the song the bars rest, and after it they die away with the glow.
        let (moment, left) = self.pulse.heard(t);
        // What dies away is the last that was heard, not the silence after the last analysis frame.
        let last = self.pitches.len().saturating_sub(1) as f64 / frame_rate();
        let moment = if t < self.end { moment } else { moment.min(last) };
        let left = if t < 0.0 { 0.0 } else { left };
        let level: Vec<f64> = (0..PITCHES).map(|k| self.loud(k, moment) * left).collect();
        for (c, bars) in level.chunks(CLOUD).enumerate() {
            // The cloud lingers behind the bars like smoke.
            let k = c * CLOUD;
            let late = (0..CLOUD).map(|j| self.loud(k + j, moment - 0.12) * left).sum::<f64>() / CLOUD as f64;
            let v = (bars.iter().sum::<f64>() / CLOUD as f64).max(0.7 * late);
            let middle = way(k as f64 + (CLOUD - 1) as f64 / 2.0);
            halo(canvas, on(middle, radius + 26.0 + 40.0 * v), 50.0 + 80.0 * v, self.cloud, 0.45 * v * lift);
        }
        let mut outer = PathBuilder::new();
        outer.add_circle(point(CENTRE), (radius * 1.38) as f32, PathDirection::CW);
        stroke(canvas, &outer.detach(), self.cloud, 0.08 + 0.3 * glow, 14.0);
        for (k, &v) in level.iter().enumerate() {
            let a = way(k as f64);
            let mut path = PathBuilder::new();
            path.move_to(point(on(a, radius - 3.0 - 30.0 * v))).line_to(point(on(a, radius + 3.0 + 52.0 * v)));
            let path = path.detach();
            neon(canvas, &path, self.bar, 0.35 + 0.65 * v * lift, 2.4);
            stroke(canvas, &path, self.hot, 0.8 * v * v * lift, 1.6);
        }
        halo(canvas, CENTRE, 40.0 + 70.0 * flash, self.bar, 0.12 + 0.6 * glow);
        halo(canvas, CENTRE, 10.0 + 10.0 * flash, self.hot, 0.6 + 0.4 * glow);
    }
}
