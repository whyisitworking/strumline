//! Dunes under the Milky Way, one small person, the figure standing behind the far ridge.
use super::gpu::{Frame, Gpu, Shader, Texture};
use super::noise::{Noise, mist};
use super::plates::{Files, files};
use super::stars::{Star, stars};
use super::{Backdrop, Ground, Rules, Site, Tools, View, scene_shader};
use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use serde::Deserialize;
use std::f64::consts::TAU;

pub const FILES: Files = files!("../../scenes/desert");

/// The faint light that is there without the figure: the picture of it, times this.
const FAINT: [f32; 3] = [0.8; 3];
/// The sky high up, what is added towards the horizon, and the Milky Way.
const SKY: [f32; 3] = [0.0018, 0.00315, 0.0081];
const HORIZON: [f32; 3] = [0.009, 0.0117, 0.02025];
const MILKY_WAY: [f32; 3] = [0.014, 0.012, 0.021];
/// The haze over far dunes.
const HAZE: [f32; 3] = [0.005, 0.007, 0.013];

pub const RULES: Rules = Rules { light: 0.20, faint: FAINT, edge: [0.0, 0.0], framed: false };

#[derive(Deserialize)]
struct Layout {
    stars: Vec<Star>,
    twinkle: Noise,
}

pub struct Desert {
    shader: Shader,
    clouds: Texture,
    stars: Texture,
    twinkle: Texture,
    horizon: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    view: View,
    sky: [f32; 3],
    horizon: f32,
    low_sky: [f32; 3],
    twinkle: f32,
    milky_way: [f32; 4],
    haze: [f32; 4],
}

impl Backdrop for Desert {
    fn prepare(gpu: &Gpu, site: &Site) -> Result<Desert> {
        let layout: Layout = serde_json::from_str(include_str!("../../scenes/desert/layout.json"))?;
        Ok(Desert {
            shader: scene_shader(gpu, "desert", include_str!("desert.wgsl")),
            clouds: mist(gpu)?,
            stars: stars(gpu, site, &layout.stars),
            twinkle: layout.twinkle.texture(gpu),
            horizon: site.horizon as f32,
        })
    }

    fn draw(&self, frame: &mut Frame, tools: &Tools, view: &View, ground: &Ground, t: f64) -> Texture {
        let near = tools.blur(frame, view, &ground.figure, 40.0, 8.0);
        let far = tools.blur(frame, view, &ground.figure, 170.0, 16.0);
        let close = tools.blur(frame, view, &ground.figure, 30.0, 8.0);
        let result = frame.texture(ground.figure.width(), ground.figure.height());
        let numbers = Numbers {
            view: *view,
            sky: SKY,
            horizon: self.horizon,
            low_sky: HORIZON,
            twinkle: (t * 2.0 % TAU) as f32,
            milky_way: [MILKY_WAY[0], MILKY_WAY[1], MILKY_WAY[2], 0.0],
            haze: [HAZE[0], HAZE[1], HAZE[2], 0.0],
        };
        let inputs = [&ground.figure, &ground.lit, &ground.maps, &self.clouds, &near, &far, &close, &self.stars, &self.twinkle];
        frame.run(&self.shader, &numbers, &inputs, &result);
        result
    }
}
