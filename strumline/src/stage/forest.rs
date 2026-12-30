//! A misty forest clearing at night, trunks and grass lit from the middle.
use super::gpu::{Frame, Gpu, Shader, Texture};
use super::noise::mist;
use super::plates::{Files, files};
use super::{Backdrop, Ground, Rules, Site, Tools, View, scene_shader};
use anyhow::Result;
use bytemuck::{Pod, Zeroable};

pub const FILES: Files = files!("../../../skills/glow-scenes/scenes/forest");

/// The faint light that is there without the figure: the picture of it, times this.
const FAINT: [f32; 3] = [0.7; 3];
/// What the mist looks like without the figure.
const HAZE: [f32; 3] = [0.0096, 0.016, 0.0208];

pub const RULES: Rules = Rules { light: 0.15, faint: FAINT, edge: [0.16, 0.0], framed: false };

pub struct Forest {
    shader: Shader,
    clouds: Texture,
    horizon: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    view: View,
    haze: [f32; 3],
    horizon: f32,
}

impl Backdrop for Forest {
    fn prepare(gpu: &Gpu, site: &Site) -> Result<Forest> {
        let shader = scene_shader(gpu, "forest", include_str!("forest.wgsl"));
        Ok(Forest { shader, clouds: mist(gpu)?, horizon: site.horizon as f32 })
    }

    fn draw(&self, frame: &mut Frame, tools: &Tools, view: &View, ground: &Ground, _t: f64) -> Texture {
        let near = tools.blur(frame, view, &ground.figure, 45.0, 8.0);
        let far = tools.blur(frame, view, &ground.figure, 190.0, 16.0);
        let result = frame.texture(ground.figure.width(), ground.figure.height());
        let numbers = Numbers { view: *view, haze: HAZE, horizon: self.horizon };
        let inputs = [&ground.figure, &ground.lit, &ground.maps, &self.clouds, &near, &far];
        frame.run(&self.shader, &numbers, &inputs, &result);
        result
    }
}
