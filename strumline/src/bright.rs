//! HDR: pictures with light brighter than white. Values are as on the screen, where 1 is the white of an ordinary video
//! and more is brighter. They are 16-bit floats, in rows of red, green, blue and an unused one.
use crate::draw::{Scene, faintly};
use crate::film::{Film, Shot};
use crate::video::{Size, Stand};
use anyhow::Result;
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};
use std::sync::LazyLock;

/// Skia never adds light beyond 1, so figures are drawn this many times fainter.
const ROOM: f32 = 16.0;
/// How bright ordinary white is, and the brightest light there is, in candelas a square metre.
const WHITE: f32 = 203.0;
const PEAK: f32 = 1000.0;
/// From this much light on, where 1 is white, things get brighter than in an ordinary video. White itself gets this many times more.
const FROM: f32 = 0.25;
const LIFT: f32 = 3.0;

/// A film whose `picture` is for a window: 16-bit floats of light, where 1 is the white of the screen.
pub struct Bright<'a>(pub Box<dyn Film + 'a>);

impl Film for Bright<'_> {
    fn picture(&self, t: f64, size: Size) -> Result<Vec<u8>> {
        let mut light = self.0.light(t, size)?;
        for p in light.chunks_exact_mut(4) {
            let colours = lifted([p[0], p[1], p[2]].map(|v| LIGHT[v as usize])).map(half);
            p[..3].copy_from_slice(&colours);
        }
        Ok(bytemuck::cast_slice(&light).to_vec())
    }

    fn light(&self, t: f64, size: Size) -> Result<Vec<u16>> {
        self.0.light(t, size)
    }

    fn shot(&self, t: f64, size: Size) -> Result<Shot> {
        self.0.shot(t, size)
    }

    fn has_grain(&self) -> bool {
        self.0.has_grain()
    }

    fn is_bright(&self) -> bool {
        true
    }
}

/// What a 16-bit float stands for.
pub static VALUES: LazyLock<Vec<f32>> = LazyLock::new(|| (0..=u16::MAX).map(wide).collect());

/// The light of each, for the values that are as on the screen.
static LIGHT: LazyLock<Vec<f32>> = LazyLock::new(|| VALUES.iter().map(|v| v.max(0.0).powf(2.2)).collect());

fn wide(half: u16) -> f32 {
    let (sign, power, rest) = (half >> 15, (half >> 10 & 31) as i32, (half & 1023) as f32);
    let size = match power {
        0 => rest * 2f32.powi(-24),
        31 => 65504.0, // endless, or no number
        _ => (1.0 + rest / 1024.0) * 2f32.powi(power - 15),
    };
    if sign == 1 { -size } else { size }
}

/// The nearest 16-bit float below a number that is not negative.
pub fn half(value: f32) -> u16 {
    if value < 2f32.powi(-14) {
        return (value.max(0.0) * 2f32.powi(24)) as u16;
    }
    (((value.min(65504.0).to_bits() >> 13) as i32) - ((127 - 15) << 10)) as u16
}

/// A figure with all its light.
pub fn light(scene: &(impl Scene + ?Sized), t: f64, size: Size) -> Vec<u16> {
    light_in(scene, t, size, Stand::on_page(size))
}

/// The same with the figure anywhere.
pub fn light_in(scene: &(impl Scene + ?Sized), t: f64, size: Size, stand: Stand) -> Vec<u16> {
    static BACK: LazyLock<Vec<u16>> = LazyLock::new(|| VALUES.iter().map(|v| half(v * ROOM)).collect());
    let row = size.width as usize * 8;
    let mut pixels = vec![0u16; size.width as usize * 4 * size.height as usize];
    let info = ImageInfo::new((size.width, size.height), ColorType::RGBAF16, AlphaType::Premul, None);
    let mut surface =
        surfaces::wrap_pixels(&info, bytemuck::cast_slice_mut(&mut pixels), row, None).expect("the buffer has the right size");
    stand.enter(surface.canvas());
    faintly(1.0 / ROOM as f64, || scene.draw(surface.canvas(), t));
    drop(surface);
    pixels.iter_mut().for_each(|v| *v = BACK[*v as usize]);
    pixels
}

/// The same picture for an ordinary screen: bytes of blue, green, red and an unused one.
pub fn ordinary(light: &[u16]) -> Vec<u8> {
    static BYTES: LazyLock<Vec<u8>> = LazyLock::new(|| VALUES.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8).collect());
    light.chunks_exact(4).flat_map(|p| [BYTES[p[2] as usize], BYTES[p[1] as usize], BYTES[p[0] as usize], 255]).collect()
}

/// For a video: 16-bit red, green and blue in the colours of BT.2020 and the brightness curve PQ.
pub fn encoded(light: &[u16]) -> Vec<u8> {
    // By the first bits of a 32-bit float from 0 to 1.
    static CURVE: LazyLock<Vec<u16>> =
        LazyLock::new(|| (0..=1f32.to_bits() >> 12).map(|i| (pq(f32::from_bits(i << 12)) * 65535.0).round() as u16).collect());
    let mut out = Vec::with_capacity(light.len() / 4 * 6);
    for p in light.chunks_exact(4) {
        let [r, g, b] = lifted([0, 1, 2].map(|c| LIGHT[p[c] as usize]));
        let wide = [0.6274 * r + 0.3293 * g + 0.0433 * b, 0.0691 * r + 0.9195 * g + 0.0114 * b, 0.0164 * r + 0.0880 * g + 0.8956 * b];
        for v in wide {
            let v = (v * WHITE / 10_000.0).clamp(0.0, 1.0);
            out.extend_from_slice(&CURVE[(v.to_bits() >> 12) as usize].to_le_bytes());
        }
    }
    out
}

/// Faint light stays as it is in an ordinary video. The bright cores of the lines are lifted well above white, and near the
/// peak softly. All three colours keep their share, so that the colour stays the same.
fn lifted(light: [f32; 3]) -> [f32; 3] {
    let most = light[0].max(light[1]).max(light[2]);
    if most <= FROM {
        return light;
    }
    let k = ((most - FROM) / (1.0 - FROM)).min(1.0);
    let lifted = most * (1.0 + LIFT * k * k * (3.0 - 2.0 * k));
    let room = PEAK / WHITE - 1.0;
    let new = if lifted <= 1.0 { lifted } else { 1.0 + room * (1.0 - (-(lifted - 1.0) / room).exp()) };
    light.map(|v| v * new / most)
}

/// The colour, with values as on the screen, that becomes this one once its light is lifted.
pub fn unlifted(colour: [f32; 3]) -> [f32; 3] {
    let most = colour.iter().fold(0.0, |a: f32, b| a.max(*b));
    let goal = most.powf(2.2);
    // More light always becomes more light, so halving finds it.
    let (mut low, mut high) = (0.0, goal);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        *if lifted([middle; 3])[0] > goal { &mut high } else { &mut low } = middle;
    }
    colour.map(|v| if most > 0.0 { v * low.powf(1.0 / 2.2) / most } else { 0.0 })
}

/// The curve of SMPTE ST 2084. 1 is 10,000 candelas a square metre.
fn pq(v: f32) -> f32 {
    let v = (v as f64).powf(2610.0 / 16384.0);
    ((3424.0 / 4096.0 + 2413.0 / 128.0 * v) / (1.0 + 2392.0 / 128.0 * v)).powf(2523.0 / 32.0) as f32
}
