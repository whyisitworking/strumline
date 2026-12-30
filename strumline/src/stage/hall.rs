//! A tall concrete hall, the figure in a window at the far end, one person watching.
use super::gpu::{Gpu, Shader, Texture};
use super::noise::mist;
use super::plates::Files;
use super::{Backdrop, Ground, Rules, Tools, View, scene_shader};
use crate::stage::gpu::Frame;
use anyhow::Result;

pub const FILES: Files = Files {
    plates: include_str!("../../../skills/glow-scenes/scenes/hall/plates.json"),
    light: include_bytes!("../../../skills/glow-scenes/scenes/hall/light.mkv"),
    mask: include_bytes!("../../../skills/glow-scenes/scenes/hall/mask.png"),
    sky: include_bytes!("../../../skills/glow-scenes/scenes/hall/sky.png"),
    depth: include_bytes!("../../../skills/glow-scenes/scenes/hall/depth.png"),
};

/// The faint light that is there without the figure: the picture of it, times this.
const FAINT: [f32; 3] = [0.45; 3];

pub const RULES: Rules = Rules { light: 0.12, faint: FAINT, edge: [0.0, 0.0], framed: true };

pub struct Hall {
    shader: Shader,
    clouds: Texture,
}

impl Backdrop for Hall {
    fn prepare(gpu: &Gpu) -> Result<Hall> {
        Ok(Hall { shader: scene_shader(gpu, "hall", include_str!("hall.wgsl")), clouds: mist(gpu)? })
    }

    fn draw(&self, frame: &mut Frame, tools: &Tools, view: &View, ground: &Ground, _t: f64) -> Texture {
        let near = tools.blur(frame, view, &ground.figure, 40.0, 8.0);
        let far = tools.blur(frame, view, &ground.figure, 150.0, 16.0);
        let result = frame.texture(ground.figure.width(), ground.figure.height());
        let inputs = [&ground.figure, &ground.lit, &ground.maps, &self.clouds, &near, &far];
        frame.run(&self.shader, view, &inputs, &result);
        result
    }
}
