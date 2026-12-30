//! Stars, drawn at the size of the frame, so that they are sharp in every video.
use super::Site;
use super::gpu::{Gpu, Texture};
use wgpu::TextureFormat;

/// Left, top, radius, brightness, and warmth from -1 for blue to 1 for red.
pub type Star = [f32; 5];

/// The light of the stars. In small frames they get larger and fainter, so that none falls between two pixels.
pub fn stars(gpu: &Gpu, site: &Site, stars: &[Star]) -> Texture {
    let (width, height) = (site.size.width as usize, site.size.height as usize);
    let scale = site.window.scale as f32;
    let mut light = vec![[0.0f32; 4]; width * height];
    for &[x, y, radius, brightness, warmth] in stars {
        // In pixels of the frame, counted from the middle of the first.
        let at = |v: f32, start: f64| (v + 0.5 - start as f32) * scale - 0.5;
        let (x, y) = (at(x, site.window.left), at(y, site.window.top));
        let size = (radius * scale).max(0.55);
        let brightness = brightness * (radius * scale / size).powi(2);
        let colour = [1.0 + warmth / 4.0, 1.0, 1.0 - warmth / 4.0].map(|c| c * brightness);
        let reach = size * 5.0;
        let range = |v: f32, most: usize| ((v - reach).ceil().max(0.0) as usize)..((v + reach + 1.0).max(0.0) as usize).min(most);
        for row in range(y, height) {
            for column in range(x, width) {
                let away = (column as f32 - x).powi(2) + (row as f32 - y).powi(2);
                let k = (-away / (2.0 * size * size)).exp();
                for c in 0..3 {
                    light[row * width + column][c] += k * colour[c];
                }
            }
        }
    }
    let texture = gpu.keep(width as u32, height as u32, 0, TextureFormat::Rgba32Float);
    gpu.fill(&texture, bytemuck::cast_slice(&light));
    texture
}
