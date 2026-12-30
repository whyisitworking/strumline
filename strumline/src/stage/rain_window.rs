//! A rainy window over a city at night; every drop holds a small upside-down figure.
use super::gpu::{Frame, Gpu, Shader, Texture};
use super::layout::{HEIGHT, WIDTH};
use super::noise::{Chance, mist};
use super::{Backdrop, Ground, Rules, Site, Tools, View, scene_shader};
use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use serde::Deserialize;
use wgpu::TextureFormat;

/// The colours of the lamps. Where they stand and how strong they are is in the layout.
const LAMPS: [[f32; 3]; 7] =
    [[1.0, 0.55, 0.2], [1.0, 0.72, 0.42], [1.0, 0.35, 0.15], [0.25, 0.6, 1.0], [0.2, 0.85, 0.8], [1.0, 0.2, 0.3], [0.95, 0.9, 0.8]];
/// The lights of cars that drive away and that come nearer, and how strong they are.
const CARS: [[f32; 3]; 2] = [[1.0, 0.1, 0.06], [1.0, 0.85, 0.6]];
const CAR_LIGHT: f32 = 0.085;
/// The night, and the glow over the streets.
const NIGHT: [f32; 3] = [0.004, 0.006, 0.012];
const STREETS: [f32; 3] = [0.028, 0.018, 0.022];

pub const RULES: Rules = Rules { light: 0.0, faint: [0.0; 3], edge: [0.10, 0.03], framed: false };

/// How long the trail of a sliding drop is.
const TRAIL: f64 = 330.0;
/// Sliding drops start again above the picture when their trail has left it.
const TOP: f64 = -900.0;
const BOTTOM: f64 = 1500.0;
/// The most lamps and sliding drops the shaders can take.
const MOST_LAMPS: usize = 1024;
const MOST_SLIDES: usize = 128;

/// Place, radius, colour and strength.
type Lamp = (f32, f32, f32, usize, f32);
/// Place, radius and how much higher than wide it is.
type Drop = [f32; 4];

#[derive(Deserialize)]
struct Layout {
    lamps: Vec<Lamp>,
    /// Place, speed and radius.
    cars: Vec<[f64; 4]>,
    /// The drops that stay, in the order in which they fell.
    drops: Vec<Drop>,
    /// Place, radius, speed, and where in its sway it is.
    slides: Vec<[f64; 5]>,
}

pub struct RainWindow {
    city: Shader,
    street: Shader,
    sight: Shader,
    window: Shader,
    clouds: Texture,
    /// Where each pixel looks through a drop, and how the drop is shaded.
    bend: Texture,
    shade: Texture,
    lamps: Vec<Lamp>,
    cars: Vec<[f64; 4]>,
    /// The sliding drops, each with its number and the left edge of the part it slides in.
    slides: Vec<([f64; 5], usize, f64)>,
    top: f64,
    bottom: f64,
    left: f64,
    right: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct City {
    view: View,
    night: [f32; 4],
    streets: [f32; 3],
    count: u32,
    /// Place, radius, nothing; colour.
    lamps: [[[f32; 4]; 2]; MOST_LAMPS],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Panes {
    view: View,
    count: [u32; 4],
    /// Place, radius, sway.
    slides: [[f32; 4]; MOST_SLIDES],
}

/// The numbers of the parts, each as large as the approved picture, that the frame shows of one direction.
fn parts(from: f64, to: f64, size: f64) -> std::ops::RangeInclusive<i64> {
    (from / size).floor() as i64..=((to - 1e-6) / size).floor() as i64
}

fn seed(x: i64, y: i64) -> u64 {
    ((x as u64) << 32) ^ (y as u32 as u64) ^ 0x5eed
}

/// Lamps beside the approved picture, by the same rules.
fn more_lamps(part: i64) -> Vec<Lamp> {
    let mut chance = Chance::new(seed(part, 0));
    let shares = [0.27, 0.22, 0.13, 0.14, 0.08, 0.08, 0.08];
    let lamp = |_| {
        let y = 660.0 + chance.normal() * 150.0 - chance.normal().abs() * 70.0;
        let x = part as f64 * WIDTH + chance.between(0.0, WIDTH);
        let radius = chance.between(34.0, 92.0);
        let mut pick = chance.part();
        let colour = shares.iter().position(|share| {
            pick -= share;
            pick < 0.0
        });
        (x as f32, y as f32, radius as f32, colour.unwrap_or(6), chance.between(0.008, 0.075) as f32)
    };
    (0..95).map(lamp).collect()
}

/// Drops beside, above or below the approved picture, by the same rules.
fn more_drops(across: i64, down: i64) -> Vec<Drop> {
    let mut chance = Chance::new(seed(across, down));
    let (left, top) = (across as f64 * WIDTH, down as f64 * HEIGHT);
    let mut drops = vec![];
    for _ in 0..2600 {
        let (x, y) = (left + chance.between(0.0, WIDTH), top + chance.between(0.0, HEIGHT));
        drops.push([x, y, 1.2 + 2.2 * chance.part().powi(2), 1.12].map(|v| v as f32));
    }
    let mut large: Vec<[f64; 3]> = vec![];
    for _ in 0..1500 {
        let (x, y) = (left + chance.between(0.0, WIDTH), top + chance.between(0.0, HEIGHT));
        let radius = 4.0 + 15.0 * chance.part().powf(3.2);
        if large.iter().all(|[a, b, c]| (x - a).powi(2) + (y - b).powi(2) > (radius + c + 2.0).powi(2)) {
            large.push([x, y, radius]);
            drops.push([x, y, radius, 1.05 + 0.3 * chance.part()].map(|v| v as f32));
        }
    }
    drops
}

/// Works out the drops that stay, at the size of the frame.
fn glass(gpu: &Gpu, site: &Site, drops: impl Iterator<Item = Drop>) -> [Texture; 2] {
    let (width, height) = (site.size.width as usize, site.size.height as usize);
    let scale = site.window.scale as f32;
    let (left, top) = (site.window.left as f32, site.window.top as f32);
    let unit = |pixel: usize, start: f32| start + (pixel as f32 + 0.5) / scale - 0.5;
    let mut bend: Vec<[f32; 2]> = (0..width * height).map(|i| [unit(i % width, left), unit(i / width, top)]).collect();
    // Shade, sparkle and cover.
    let mut shade = vec![[1.0f32, 0.0, 0.0]; width * height];
    for [x, y, radius, high] in drops {
        let range = |v: f32, reach: f32, start: f32, most: usize| {
            let pixel = |v: f32| ((v + 0.5 - start) * scale - 0.5).max(0.0);
            pixel(v - reach) as usize..((pixel(v + reach) + 2.0) as usize).min(most)
        };
        for row in range(y, radius * 1.4 + 2.0, top, height) {
            for column in range(x, radius * 1.3 + 2.0, left, width) {
                let (u, v) = ((unit(column, left) - x) / radius, (unit(row, top) - y) / (radius * high));
                let away = u.hypot(v * (1.0 - 0.12 * v));
                let inside = ((1.0 - away) * radius * scale / 1.3).clamp(0.0, 1.0);
                if inside <= 0.0 {
                    continue;
                }
                let thick = (1.0 - away * away).max(0.0).sqrt();
                let k = (1.25 - thick) * (260.0 + radius * 9.0);
                let at = row * width + column;
                bend[at] = [x - u * k, y - v * k];
                let sparkle = (-((u + 0.36).powi(2) + (v + 0.42).powi(2)) / 0.022).exp() * 0.16;
                let [old, spark, cover] = shade[at];
                let blend = |old: f32, new: f32| old * (1.0 - inside) + inside * new;
                shade[at] = [blend(old, 0.35 + 0.85 * thick), blend(spark, sparkle), cover.max(inside)];
            }
        }
    }
    let [bent, shaded] = [TextureFormat::Rg32Float, TextureFormat::Rgba8Unorm].map(|f| gpu.keep(width as u32, height as u32, 0, f));
    gpu.fill(&bent, bytemuck::cast_slice(&bend));
    // As bytes. The shader undoes the 1.25 and the 5.
    let bytes: Vec<[u8; 4]> =
        shade.iter().map(|[a, b, c]| [a / 1.25, b * 5.0, *c, 0.0].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)).collect();
    gpu.fill(&shaded, bytemuck::cast_slice(&bytes));
    [bent, shaded]
}

impl RainWindow {
    /// Where the sliding drops are.
    fn sliding(&self, t: f64) -> impl Iterator<Item = [f32; 4]> {
        let (top, bottom) = (self.top, self.bottom);
        self.slides.iter().map(move |&([x, y, radius, speed, sway], number, left)| {
            let far = y + speed * t - top;
            let round = (far / (bottom - top)).floor();
            let y = far - round * (bottom - top) + top + 18.0 * (t * 1.7 + sway).sin();
            // A new path each time round.
            let path = (x - 80.0 + round * 617.3 + number as f64 * 131.0).rem_euclid(WIDTH - 160.0) + 80.0;
            [left + if round == 0.0 { x } else { path }, y, radius, sway].map(|v| v as f32)
        })
    }
}

impl Backdrop for RainWindow {
    fn prepare(gpu: &Gpu, site: &Site) -> Result<RainWindow> {
        let layout: Layout = serde_json::from_str(include_str!("../../scenes/rain-window/layout.json"))?;
        let (left, top) = (site.window.left, site.window.top);
        let (right, bottom) = (left + site.size.width as f64 / site.window.scale, top + site.size.height as f64 / site.window.scale);
        let mut lamps = layout.lamps;
        let mut slides: Vec<_> = layout.slides.iter().enumerate().map(|(i, slide)| (*slide, i, 0.0)).collect();
        for part in parts(left, right, WIDTH).filter(|part| *part != 0) {
            lamps.extend(more_lamps(part));
            let mut chance = Chance::new(seed(part, 1 << 20));
            slides.extend((0..layout.slides.len()).map(|i| {
                let slide = [(80.0, WIDTH - 80.0), (-900.0, 900.0), (9.0, 14.0), (45.0, 130.0), (0.0, 9.0)];
                (slide.map(|(low, high)| chance.between(low, high)), i, part as f64 * WIDTH)
            }));
        }
        let sides = move |down: i64| parts(left, right, WIDTH).map(move |across| (across, down));
        let around = parts(top, bottom, HEIGHT).flat_map(sides).filter(|part| *part != (0, 0));
        let drops = layout.drops.into_iter().chain(around.flat_map(|(across, down)| more_drops(across, down)));
        let near = move |d: &Drop| {
            let reach = d[2] as f64 * 1.5 + 3.0;
            let (x, y) = (d[0] as f64, d[1] as f64);
            x + reach > left && x - reach < right && y + reach > top && y - reach < bottom
        };
        let [bend, shade] = glass(gpu, site, drops.filter(near));
        Ok(RainWindow {
            city: scene_shader(gpu, "city", include_str!("city.wgsl")),
            street: scene_shader(gpu, "street", include_str!("street.wgsl")),
            sight: scene_shader(gpu, "sight", include_str!("sight.wgsl")),
            window: scene_shader(gpu, "rain window", include_str!("rain_window.wgsl")),
            clouds: mist(gpu)?,
            bend,
            shade,
            lamps,
            cars: layout.cars,
            slides,
            // Taller frames than the approved one need a longer way.
            top: TOP.min(top - 50.0),
            bottom: BOTTOM.max(bottom + TRAIL + 20.0),
            left,
            right,
        })
    }

    fn draw(&self, frame: &mut Frame, tools: &Tools, view: &View, ground: &Ground, t: f64) -> Texture {
        let near = tools.blur(frame, view, &ground.figure, 22.0, 8.0);
        let far = tools.blur(frame, view, &ground.figure, 120.0, 8.0);
        let close = tools.blur(frame, view, &ground.figure, 5.0, 2.0);

        let mut city: Box<City> = bytemuck::zeroed_box();
        city.view = *view;
        city.night = [NIGHT[0], NIGHT[1], NIGHT[2], 0.0];
        city.streets = STREETS;
        // Cars that leave the picture come back on the other side. Wider frames show the same cars again further on.
        let road = WIDTH + 120.0;
        let cars = self.cars.iter().flat_map(|&[x, y, speed, radius]| {
            let first = (x + speed * t).rem_euclid(road) - 60.0;
            let colour = CARS[(speed < 0.0) as usize].map(|c| c * CAR_LIGHT);
            parts(self.left - 100.0, self.right + 100.0, road)
                .map(move |k| ([(first + k as f64 * road) as f32, y as f32, radius as f32, 0.0], colour))
        });
        let lamps =
            self.lamps.iter().map(|&(x, y, radius, colour, strength)| ([x, y, radius, 0.0], LAMPS[colour % 7].map(|c| c * strength)));
        for (to, (place, colour)) in city.lamps.iter_mut().zip(cars.chain(lamps)) {
            *to = [place, [colour[0], colour[1], colour[2], 0.0]];
            city.count += 1;
        }
        // The lamps are soft, so half the size is enough.
        let cells = |units: f32| ((units / 2.0) as u32).max(1);
        let lights = frame.texture(cells(view.wide), cells(view.high));
        frame.run(&self.city, &*city, &[], &lights);

        let [street, sight, result] = [(); 3].map(|_| frame.texture(ground.figure.width(), ground.figure.height()));
        frame.run(&self.street, view, &[&lights, &self.clouds, &near, &far], &street);
        frame.run(&self.sight, &(), &[&street, &close], &sight);
        let mut panes = Panes { view: *view, count: [0; 4], slides: [[0.0; 4]; MOST_SLIDES] };
        for (to, slide) in panes.slides.iter_mut().zip(self.sliding(t)) {
            *to = slide;
            panes.count[0] += 1;
        }
        let inputs = [&ground.figure, &street, &sight, &self.bend, &self.shade, &near, &far];
        frame.run(&self.window, &panes, &inputs, &result);
        result
    }
}
