//! Cloudy noise, made from the random numbers of the approved scenes.
use super::gpu::{Gpu, Texture};
use anyhow::Result;
use serde::Deserialize;
use wgpu::TextureFormat;

/// Several grids of random numbers, each finer and fainter than the one before.
#[derive(Deserialize)]
pub struct Noise {
    width: usize,
    height: usize,
    mean: f32,
    spread: f32,
    grids: Vec<Grid>,
}

#[derive(Deserialize)]
struct Grid {
    across: usize,
    down: usize,
    /// In thousandths, row by row.
    values: Vec<u16>,
}

#[derive(Deserialize)]
struct Mist {
    first: Noise,
    second: Noise,
}

/// How much each of the four values around a place counts, the first being one before it. As OpenCV does it.
fn cubic(f: f32) -> [f32; 4] {
    const A: f32 = -0.75;
    let far = |x: f32| ((A * x - 5.0 * A) * x + 8.0 * A) * x - 4.0 * A;
    let near = |x: f32| ((A + 2.0) * x - (A + 3.0)) * x * x + 1.0;
    [far(1.0 + f), near(f), near(1.0 - f), far(2.0 - f)]
}

impl Noise {
    /// The noise as a texture of one number for each unit.
    pub fn texture(&self, gpu: &Gpu) -> Texture {
        let texture = gpu.keep(self.width as u32, self.height as u32, 0, TextureFormat::R32Float);
        gpu.fill(&texture, bytemuck::cast_slice(&self.picture()));
        texture
    }

    /// The noise in units, row by row, from 0 to 1.
    pub fn picture(&self) -> Vec<f32> {
        let mut sum = vec![0.0f32; self.width * self.height];
        let mut strength = 1.0;
        for grid in &self.grids {
            let place = |i: usize, cells: usize, size: usize| {
                let at = (i * cells) as f32 / size as f32 + 1.0;
                (0..4).map(|k| (at as usize + k - 1) % cells).zip(cubic(at.fract())).collect::<Vec<_>>()
            };
            let columns: Vec<_> = (0..self.width).map(|x| place(x, grid.across, self.width)).collect();
            for (y, line) in sum.chunks_exact_mut(self.width).enumerate() {
                let mut row = vec![0.0; grid.across];
                for (from, weight) in place(y, grid.down, self.height) {
                    for (r, v) in row.iter_mut().zip(&grid.values[from * grid.across..]) {
                        *r += weight * *v as f32 / 1000.0;
                    }
                }
                for (out, column) in line.iter_mut().zip(&columns) {
                    *out += strength * column.iter().map(|(i, weight)| row[*i] * weight).sum::<f32>();
                }
            }
            strength *= 0.5;
        }
        sum.iter().map(|v| ((v - self.mean) / self.spread * 0.2 + 0.5).clamp(0.0, 1.0)).collect()
    }
}

/// Two noises of the same size in one texture.
pub fn pair(gpu: &Gpu, noises: [&Noise; 2]) -> Texture {
    let (width, height) = (noises[0].width as u32, noises[0].height as u32);
    let [first, second] = std::thread::scope(|scope| {
        noises.map(|noise| scope.spawn(|| noise.picture())).map(|layer| layer.join().expect("noise is only maths"))
    });
    let both: Vec<[f32; 2]> = first.into_iter().zip(second).map(|(a, b)| [a, b]).collect();
    let texture = gpu.keep(width, height, 0, TextureFormat::Rg32Float);
    gpu.fill(&texture, bytemuck::cast_slice(&both));
    texture
}

/// The two layers of mist, side by side in one picture.
pub fn mist(gpu: &Gpu) -> Result<Texture> {
    let mist: Mist = serde_json::from_str(include_str!("../../scenes/mist.json"))?;
    Ok(pair(gpu, [&mist.first, &mist.second]))
}
