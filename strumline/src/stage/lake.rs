//! A still mountain lake under stars, with the figure mirrored in the water.
use super::gpu::{Frame, Gpu, Shader, Texture};
use super::noise::{Noise, mist, pair};
use super::plates::{Files, files};
use super::stars::{Star, stars};
use super::{Backdrop, Ground, Rules, Site, Tools, View, drift, scene_shader};
use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use serde::Deserialize;

pub const FILES: Files = files!("../../scenes/lake");

/// The faint light that is there without the figure: the picture of it, times this.
const FAINT: [f32; 3] = [0.9; 3];
/// The sky high up, and what is added towards the horizon.
const SKY: [f32; 3] = [0.005, 0.009, 0.022];
const HORIZON: [f32; 3] = [0.014, 0.018, 0.032];
/// The mist over the water without the figure, and the water where it mirrors nothing.
const HAZE: [f32; 3] = [0.012, 0.016, 0.028];
const WATER: [f32; 3] = [0.002, 0.004, 0.007];

pub const RULES: Rules = Rules { light: 0.13, faint: FAINT, edge: [0.10, 0.0], framed: false };

/// The mist is slower than elsewhere.
const MIST: [f64; 2] = [10.0, -6.0];
/// How fast the waves move over their noise, sideways and towards us, and where they start again. Every second layer is faster.
const WAVES: [f64; 2] = [9.0, -26.0];
const FASTER: f64 = 1.3;
const AGAIN: f64 = 1023.0;

#[derive(Deserialize)]
struct Layout {
    stars: Vec<Star>,
    waves: [Noise; 2],
}

pub struct Lake {
    air: Shader,
    water: Shader,
    clouds: Texture,
    stars: Texture,
    waves: Texture,
    horizon: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Air {
    view: View,
    sky: [f32; 3],
    horizon: f32,
    low_sky: [f32; 4],
    haze: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Water {
    view: View,
    waves: [f32; 4],
    colour: [f32; 3],
    shore: f32,
}

impl Backdrop for Lake {
    fn prepare(gpu: &Gpu, site: &Site) -> Result<Lake> {
        let layout: Layout = serde_json::from_str(include_str!("../../scenes/lake/layout.json"))?;
        Ok(Lake {
            air: scene_shader(gpu, "lake", include_str!("lake.wgsl")),
            water: scene_shader(gpu, "water", include_str!("water.wgsl")),
            clouds: mist(gpu)?,
            stars: stars(gpu, site, &layout.stars),
            waves: pair(gpu, [&layout.waves[0], &layout.waves[1]]),
            horizon: site.horizon,
        })
    }

    fn draw(&self, frame: &mut Frame, tools: &Tools, view: &View, ground: &Ground, t: f64) -> Texture {
        let near = tools.blur(frame, view, &ground.figure, 45.0, 8.0);
        let far = tools.blur(frame, view, &ground.figure, 170.0, 16.0);
        let close = tools.blur(frame, view, &ground.figure, 40.0, 8.0);
        let [air, result] = [(); 2].map(|_| frame.texture(ground.figure.width(), ground.figure.height()));
        let numbers = Air {
            view: View { mist: drift(MIST, t), ..*view },
            sky: SKY,
            horizon: self.horizon as f32,
            low_sky: [HORIZON[0], HORIZON[1], HORIZON[2], 0.0],
            haze: [HAZE[0], HAZE[1], HAZE[2], 0.0],
        };
        let inputs = [&ground.lit, &ground.maps, &self.clouds, &near, &far, &close, &self.stars];
        frame.run(&self.air, &numbers, &inputs, &air);

        let moved = |speed: f64| (speed * t).rem_euclid(AGAIN) as f32;
        let numbers = Water {
            view: *view,
            waves: [moved(WAVES[0]), moved(WAVES[1]), moved(WAVES[0] * FASTER), moved(WAVES[1] * FASTER)],
            colour: WATER,
            shore: self.horizon.floor() as f32 + 7.0,
        };
        frame.run(&self.water, &numbers, &[&ground.figure, &air, &self.waves], &result);
        result
    }
}
