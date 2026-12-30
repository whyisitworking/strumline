//! One light draws one unbroken line, and turns a corner on every strum.
use crate::curves::PER_SECOND;
use crate::draw::{CENTRE, Page, Pulse, SHORT, Scene, darkness, ease, halo, mix, neon, point, recent};
use crate::figure::{FEWEST, Figure, Spot, choose};
use crate::look::Look;
use crate::strums::Strum;
use crate::timing::Timing;
use anyhow::{Result, bail};
use skia_safe::{Canvas, Color4f, Path, PathBuilder};

const COLOURS: [u32; 8] = [0xff9a4d, 0xff6b6b, 0xe858b8, 0x8f7bff, 0x48b6ff, 0x4fe3c1, 0xc8f06a, 0xffd35c];
/// Seconds for each step left over after the last strum.
const LEFT_OVER: f64 = 0.35;
/// Camera positions a second.
const CAMERA_RATE: f64 = 20.0;

/// How the view moves out over the song. Zoom is in drawing units for each step of the line.
pub struct Camera {
    /// The zoom at the start.
    pub first: f64,
    /// Seconds of slow zooming out from the start.
    pub zoom_for: f64,
    /// When the view starts to pull back to the whole figure, and for how long.
    pub out_from: f64,
    pub out_for: f64,
    /// The zoom that shows the whole figure.
    pub last: f64,
}

impl Camera {
    /// Scaled to the length of the song, ending on the whole figure at 80% of the shorter side.
    pub fn fit(end: f64, figure: &Figure) -> Camera {
        let (lo, hi) = figure.bounds();
        let out_for = (0.12 * end).clamp(8.0, 17.0);
        let hold = (0.028 * end).clamp(3.0, 5.0);
        // Strums push corners outward by up to half a step on each side.
        let last = 0.8 * SHORT / (hi[0] - lo[0] + 1.0).max(hi[1] - lo[1] + 1.0);
        // Very fast playing starts further out, or the light would dart about.
        let first = 66.0 * (5.0 * end / figure.steps() as f64).min(1.0);
        Camera { first, zoom_for: 0.75 * end, out_from: end - hold - out_for, out_for, last }
    }
}

pub struct OneLine {
    page: Page,
    pulse: Pulse,
    camera: Camera,
    colours: Vec<Color4f>,
    /// The corners after the music has shaped them, and which way each one leans.
    points: Vec<Spot>,
    lean: Vec<Spot>,
    middle: Spot,
    /// When the light reaches each corner, and its speed there.
    times: Vec<f64>,
    speeds: Vec<f64>,
    /// The corner each strum turns. The weakest strums turn none if there are too many.
    corners: Vec<Option<usize>>,
    path: Vec<Spot>,
}

/// The view at one moment.
struct View {
    t: f64,
    /// How far along the line the light is, in steps.
    along: f64,
    zoom: f64,
    centre: Spot,
    out: f64,
}

impl View {
    fn spot(&self, p: Spot) -> Spot {
        [CENTRE[0] + (p[0] - self.centre[0]) * self.zoom, CENTRE[1] - (p[1] - self.centre[1]) * self.zoom]
    }
}

fn between(a: Spot, b: Spot, k: f64) -> Spot {
    [mix(a[0], b[0], k), mix(a[1], b[1], k)]
}

/// When the line turns each corner, and which strum turns it. If there are more strums than corners, the
/// weakest turn none. If there are fewer, the light first turns on after the last strum, then in the longest pauses.
fn turns(strums: &[Strum], end: f64, steps: usize) -> Vec<(f64, Option<usize>)> {
    let mut strongest: Vec<usize> = (0..strums.len()).collect();
    strongest.sort_by(|&a, &b| strums[b].1.total_cmp(&strums[a].1));
    strongest.truncate(steps);
    strongest.sort();
    let mut turns: Vec<_> = strongest.into_iter().map(|i| (strums[i].0, Some(i))).collect();
    while turns.len() < steps {
        let last = turns.last().map_or(0.0, |t| t.0);
        if last + LEFT_OVER < end - 0.5 && turns.len() - strums.len() < 6 {
            turns.push((last + LEFT_OVER, None));
            continue;
        }
        let before = |i: usize| if i == 0 { 0.0 } else { turns[i - 1].0 };
        let widest = (0..turns.len()).max_by(|&a, &b| (turns[a].0 - before(a)).total_cmp(&(turns[b].0 - before(b)))).unwrap_or(0);
        let middle = (before(widest) + turns.get(widest).map_or(end, |t| t.0)) / 2.0;
        turns.insert(widest, (middle, None));
    }
    turns
}

impl OneLine {
    /// Draws on a page of another shape.
    pub fn on(self, page: Page) -> OneLine {
        OneLine { page, ..self }
    }

    /// Answers the strums with this many times the light.
    pub fn glowing(mut self, glow: f64) -> OneLine {
        self.pulse.lift = glow;
        self
    }

    pub fn from_timing(timing: &Timing, look: impl Into<Look>) -> Result<OneLine> {
        // Strums too close to tell apart turn one corner together.
        let mut timing = timing.clone();
        timing.strums.dedup_by(|b, a| {
            let same = b.0 - a.0 < 0.03;
            if same {
                a.1 = a.1.max(b.1);
            }
            same
        });
        let strums = &timing.strums;
        let spare = (strums.len() / 50).max(6);
        let Some((heads, order)) = choose(strums.len(), spare) else {
            bail!("One line needs at least {FEWEST} strums, and this has {}. Use a longer part, or another visual", strums.len());
        };
        let figure = Figure::new(heads, order);
        let camera = Camera::fit(timing.end, &figure);
        let height = |t: f64| timing.height.get((t * PER_SECOND).round() as usize).or(timing.height.last()).map_or(0.5, |h| *h as f64);
        let heights: Vec<f64> = strums.iter().map(|s| height(s.0)).collect();
        let pulse = Pulse::hear(&timing);
        Ok(OneLine { pulse, ..OneLine::new(strums, &heights, timing.end, &figure, camera, look) })
    }

    /// `heights` says how high the melody sits at each strum, from 0 to 1.
    pub fn new(strums: &[Strum], heights: &[f64], end: f64, figure: &Figure, camera: Camera, look: impl Into<Look>) -> OneLine {
        let look = look.into();
        let steps = figure.steps();
        let turns = turns(strums, end, steps);
        let mut corners = vec![None; strums.len()];
        for (k, turn) in turns.iter().enumerate() {
            if let Some(i) = turn.1 {
                corners[i] = Some(k + 1);
            }
        }

        let plain = &figure.points;
        let lean: Vec<Spot> = (0..=steps)
            .map(|j| {
                if j == 0 || j == steps {
                    return [0.0, 0.0];
                }
                let half = between(plain[j - 1], plain[j + 1], 0.5);
                [plain[j][0] - half[0], plain[j][1] - half[1]]
            })
            .collect();
        // A hard strum swings a wide loop, a soft one stays tight, and the melody nudges it up or down.
        let points = (0..=steps)
            .map(|j| {
                let Some(i) = turns.get(j.wrapping_sub(1)).filter(|_| j < steps).and_then(|t| t.1) else { return plain[j] };
                let f = strums[i].1.powf(0.7) * 1.15 - 0.38;
                [plain[j][0] + lean[j][0] * f, plain[j][1] + lean[j][1] * f + (heights[i] - 0.5) * 0.42]
            })
            .collect();

        // If a strum comes at once, the light is already on its way when the song starts.
        let mut times = vec![turns.first().map_or(0.0, |t| t.0 - 0.25).min(0.0)];
        for (time, _) in &turns {
            times.push(time.max(times[times.len() - 1] + 0.03));
        }
        // Smooth speed through every corner, so the light never stops dead or jumps.
        let gap: Vec<f64> = times.windows(2).map(|w| 1.0 / (w[1] - w[0])).collect();
        let speeds = (0..=steps)
            .map(|i| match i {
                0 => gap[0],
                _ if i == steps => 0.0,
                _ => 2.0 * gap[i - 1] * gap[i] / (gap[i - 1] + gap[i]),
            })
            .collect();

        let (lo, hi) = figure.bounds();
        let mut line = OneLine {
            page: Page::TALL,
            pulse: Pulse::new(strums, end),
            camera,
            colours: COLOURS.iter().enumerate().map(|(k, &c)| look.colour(c, k as f64 / (COLOURS.len() - 1) as f64)).collect(),
            points,
            lean,
            middle: between(lo, hi, 0.5),
            times,
            speeds,
            corners,
            path: vec![],
        };
        line.path = (0..=(end * CAMERA_RATE) as usize)
            .map(|k| {
                let (mut sum, mut weight) = ([0.0, 0.0], 0.0);
                for j in -9..=9 {
                    let p = line.light(line.along(k as f64 / CAMERA_RATE + j as f64 * 0.3), None);
                    let f = (-(j * j) as f64 / 30.0).exp();
                    sum = [sum[0] + p[0] * f, sum[1] + p[1] * f];
                    weight += f;
                }
                sum.map(|s| s / weight)
            })
            .collect();
        line
    }

    /// How far along the line the light is, in steps.
    pub fn along(&self, t: f64) -> f64 {
        let last = self.times.len() - 1;
        if t <= self.times[0] {
            return 0.0;
        }
        if t >= self.times[last] {
            return last as f64;
        }
        let i = self.times.partition_point(|&x| x <= t) - 1;
        let h = self.times[i + 1] - self.times[i];
        let s = (t - self.times[i]) / h;
        let (s2, s3) = (s * s, s * s * s);
        let k = (s3 - 2.0 * s2 + s) * h * self.speeds[i] + (3.0 * s2 - 2.0 * s3) + (s3 - s2) * h * self.speeds[i + 1];
        i as f64 + k.clamp(0.0, 1.0)
    }

    pub fn steps(&self) -> usize {
        self.points.len() - 1
    }

    /// Where the light is on the picture.
    pub fn light_at(&self, t: f64) -> Spot {
        let view = self.view(t);
        view.spot(self.light(view.along, Some(&view)))
    }

    fn view(&self, t: f64) -> View {
        let c = &self.camera;
        let out = ease((t - c.out_from) / c.out_for);
        let zoom = mix(mix(c.first.ln(), 24f64.min(c.first).max(c.last).ln(), ease(t / c.zoom_for)), c.last.ln(), out).exp();
        let k = (t * CAMERA_RATE).clamp(0.0, (self.path.len() - 1) as f64);
        let next = (k as usize + 1).min(self.path.len() - 1);
        let near = between(self.path[k as usize], self.path[next], k.fract());
        View { t, along: self.along(t), zoom, centre: between(near, self.middle, out), out }
    }

    /// A corner. While drawing, each strum sends a small ripple back along the line.
    fn corner(&self, j: usize, view: Option<&View>) -> Spot {
        let p = self.points[j];
        let Some(view) = view else { return p };
        let behind = view.along - j as f64;
        if !(-1.0..=26.0).contains(&behind) {
            return p;
        }
        let behind = behind.max(0.0);
        let e = 0.9 * self.pulse.sway(view.t - behind * 0.045) * (-behind / 9.0).exp();
        [p[0] + self.lean[j][0] * e, p[1] + self.lean[j][1] * e]
    }

    /// The curve round a corner: start, bend and finish.
    fn curve(&self, j: usize, view: Option<&View>) -> [Spot; 3] {
        let b = self.corner(j, view);
        let to = |i: usize| between(self.corner(i, view), b, 0.5);
        [if j > 0 { to(j - 1) } else { b }, b, if j < self.steps() { to(j + 1) } else { b }]
    }

    fn light(&self, along: f64, view: Option<&View>) -> Spot {
        let j = (along.round() as usize).min(self.steps());
        let k = (along - j as f64 + 0.5).clamp(0.0, 1.0);
        let [a, b, c] = self.curve(j, view);
        between(between(a, b, k), between(b, c, k), k)
    }

    /// Curves from corner `from` to corner `to`, stopping at the light. Leaves out what the view cannot show.
    fn stretch(&self, view: &View, from: usize, to: usize, all: bool) -> Path {
        let newest = (view.along + 0.5) as usize;
        let tip = (view.along - newest as f64 + 0.5).clamp(0.0, 1.0);
        let edge = view.zoom;
        let [left, top, right, bottom] = self.page.edges();
        let mut path = PathBuilder::new();
        let mut drawing = false;
        for j in from..=to {
            let [x, y] = view.spot(self.points[j]);
            if !all && !(x > left - edge && x < right + edge && y > top - edge && y < bottom + edge) {
                drawing = false;
                continue;
            }
            let [a, mut b, mut c] = self.curve(j, Some(view)).map(|p| view.spot(p));
            if j == newest {
                let q = between(a, b, tip);
                c = between(q, between(b, c, tip), tip);
                b = q;
            }
            if !drawing {
                path.move_to(point(a));
            }
            path.quad_to(point(b), point(c));
            drawing = true;
        }
        path.detach()
    }
}

impl Scene for OneLine {
    fn draw(&self, canvas: &Canvas, t: f64) {
        darkness(canvas);
        self.page.enter(canvas, SHORT);
        let view = self.view(t);
        let newest = (view.along + 0.5) as usize;
        let width = (view.zoom * 0.055).clamp(1.2, 3.4);
        let span = self.points.len() as f64 / self.colours.len() as f64;

        // What is already drawn rests dimly and answers each strum with a soft swell.
        let rest = 0.24 + 0.42 * self.pulse.glow(t) + 0.35 * view.out;
        for (k, &c) in self.colours.iter().enumerate() {
            let from = (k as f64 * span) as usize;
            if from >= newest {
                break;
            }
            let to = newest.min(((k + 1) as f64 * span) as usize);
            neon(canvas, &self.stretch(&view, from, to, false), c, rest, width);
        }

        // The hot trail behind the light.
        let hot = self.colours[((newest as f64 / span) as usize).min(self.colours.len() - 1)];
        for b in 0..6 {
            let Some(to) = newest.checked_sub(b * 4) else { break };
            let path = self.stretch(&view, to.saturating_sub(4), to, true);
            neon(canvas, &path, hot, 0.8 * (1.0 - b as f64 / 6.0).powf(1.6), width * 1.3);
        }

        // Each corner opens a small ring at the instant of its strum.
        for (i, time, bright) in recent(&self.pulse.hits, t, 0.8) {
            let since = t - time;
            let along = self.corners[i].map_or_else(|| self.along(time), |j| j as f64);
            let centre = view.spot(self.light(along, Some(&view)));
            let radius = (6.0 + 46.0 * (1.0 - (-since * 4.0).exp())) * bright * (view.zoom / 34.0).clamp(0.45, 1.3);
            let ring = Path::circle(point(centre), radius as f32, None);
            neon(canvas, &ring, hot, bright * self.pulse.lift * (-since * 4.5).exp() * 0.8, 1.3);
        }

        let at = view.spot(self.light(view.along, Some(&view)));
        let glow = self.pulse.glow(t);
        halo(canvas, at, mix(26.0, 14.0, view.out) + 44.0 * glow * mix(1.0, 0.5, view.out), hot, 0.7 + 0.3 * glow);
        halo(canvas, at, 9.0 + 7.0 * glow, Color4f::new(1.0, 1.0, 1.0, 1.0), 1.0);
    }
}
