//! The pictures of a scene that was built and lit in Blender: one for the light of each patch of the figure, one for the
//! faint light that is always there, what stands in front of the figure, where the sky is, and how far away everything is.
use super::Tools;
use super::gpu::{Gpu, Texture};
use super::layout::{HEIGHT, WIDTH, Window};
use super::survey::{Colours, PATCHES, percentile};
use crate::audio::start;
use crate::video::{Size, Undrawn};
use anyhow::{Context, Result, ensure};
use bytemuck::{Pod, Zeroable};
use serde::Deserialize;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::sync_channel;
use wgpu::TextureFormat;

/// The files of one scene, which are part of the program.
pub struct Files {
    pub plates: &'static str,
    pub light: &'static [u8],
    pub mask: &'static [u8],
    pub sky: &'static [u8],
    pub depth: &'static [u8],
}

/// The files in one folder of `strumline/scenes`.
macro_rules! files {
    ($folder:literal) => {
        crate::stage::plates::Files {
            plates: include_str!(concat!($folder, "/plates.json")),
            light: include_bytes!(concat!($folder, "/light.mkv")),
            mask: include_bytes!(concat!($folder, "/mask.png")),
            sky: include_bytes!(concat!($folder, "/sky.png")),
            depth: include_bytes!(concat!($folder, "/depth.png")),
        }
    };
}
pub(super) use files;

/// What `plates.json` says. Lengths are in pixels of the pictures.
#[derive(Deserialize)]
struct Facts {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    horizon: f64,
    width: usize,
    height: usize,
    /// What the light pictures have to be multiplied with. The faint light is the last.
    scales: Vec<f32>,
}

pub struct Plates {
    /// Red, green and blue of the 40 pictures, packed in 30 layers of four numbers.
    pub lights: Texture,
    pub faint: Texture,
    /// What of the figure can be seen, the sky, and the distance.
    pub maps: Texture,
    /// The whole pictures again, very small, to know how bright the scene is whatever part of it the frame shows.
    small: Vec<Vec<f32>>,
}

/// The colours of the light, in the order of the layers, and how much faint light there is.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Mix {
    pub faint: [f32; 4],
    pub colours: [[f32; PATCHES * 3]; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Unpack {
    part: [f32; 4],
    scales: [f32; 4],
    kind: [f32; 4],
}

const PLAIN: f32 = 1.0;
const THIRD_ROOT: f32 = 3.0;
const LOGARITHM: f32 = 0.0;
/// The size of the small pictures.
const SMALL: [usize; 2] = [480, 270];

impl Files {
    fn facts(&self) -> Result<Facts> {
        serde_json::from_str(self.plates).context("The scene is damaged")
    }

    /// The plane that lit the pictures, in units: left, top, width and height.
    pub fn plane(&self) -> Result<[f64; 4]> {
        let facts = self.facts()?;
        let unit = facts.width as f64 / WIDTH;
        Ok([facts.x, facts.y, facts.w, facts.h].map(|v| v / unit))
    }

    /// How far down the horizon is, in units.
    pub fn horizon(&self) -> Result<f64> {
        let facts = self.facts()?;
        Ok(facts.horizon * WIDTH / facts.width as f64)
    }
}

impl Plates {
    /// Unpacks the pictures, cut to what the frame shows and as large as the frame, but never larger than they are.
    pub fn new(gpu: &Gpu, tools: &Tools, files: &Files, window: &Window, size: Size) -> Result<Plates> {
        let facts = files.facts()?;
        let (width, height) = (facts.width, facts.height);
        let unit = width as f64 / WIDTH;
        let part = [window.left, window.top, size.width as f64 / window.scale, size.height as f64 / window.scale].map(|v| v * unit);
        let fit = |frame: i32, part: f64| (frame as u32).min((part + 1e-6) as u32).max(1);
        let (w, h) = (fit(size.width, part[2]), fit(size.height, part[3]));
        let part = part.map(|v| v as f32);
        let (lights, faint, maps) = (
            gpu.keep(w, h, PATCHES as u32 * 3 / 4, TextureFormat::Rgba16Float),
            gpu.keep(w, h, 0, TextureFormat::Rgba16Float),
            gpu.keep(w, h, 0, TextureFormat::Rgba16Float),
        );
        let raw: [Texture; 4] = std::array::from_fn(|_| gpu.keep(width as u32, height as u32, 0, TextureFormat::R16Uint));
        let unpack = |pictures: &[(Vec<u8>, f32)], kind: [f32; 4], output: &Texture| {
            for ((pixels, _), texture) in pictures.iter().zip(&raw) {
                gpu.fill(texture, pixels);
            }
            let scales = std::array::from_fn(|i| pictures.get(i).map_or(0.0, |p| p.1));
            let numbers = Unpack { part, scales, kind };
            gpu.work(|frame| frame.run(&tools.unpack, &numbers, &[&raw[0], &raw[1], &raw[2], &raw[3]], output)).context(Undrawn)
        };

        let maps_of = [files.mask, files.sky, files.depth].map(|file| read_png(file, width, height).map(|pixels| (pixels, 1.0)));
        let [mask, sky, depth] = maps_of;
        unpack(&[mask?, sky?, depth?], [PLAIN, PLAIN, LOGARITHM, PLAIN], &maps)?;

        let mut small = vec![];
        let mut waiting: Vec<(Vec<u8>, f32)> = vec![];
        let mut layer = 0;
        let mut picture = 0;
        decode(files.light, width * height * 2, |planes| {
            let scale = facts.scales[picture];
            // ffmpeg gives green, blue and red.
            let [green, blue, red] = planes;
            let colours = [red, green, blue];
            if picture < PATCHES {
                let lanes = std::thread::scope(|scope| {
                    let lanes = colours.each_ref().map(|plane| scope.spawn(move || shrink(plane, width, height, scale)));
                    lanes.map(|lane| lane.join().expect("shrinking cannot fail"))
                });
                small.extend(lanes);
            }
            waiting.extend(colours.map(|plane| (plane, scale)));
            picture += 1;
            while waiting.len() >= 4 && layer < PATCHES as u32 * 3 / 4 {
                unpack(&waiting[..4], [THIRD_ROOT; 4], &lights.layer(layer))?;
                waiting.drain(..4);
                layer += 1;
            }
            Ok(())
        })?;
        ensure!(picture == PATCHES + 1, "The scene is damaged: it has {picture} light pictures");
        unpack(&waiting, [THIRD_ROOT; 4], &faint)?;
        Ok(Plates { lights, faint, maps, small })
    }

    /// How bright the brighter parts of the scene are in this light: 4% of it is brighter.
    pub fn top(&self, light: &Colours) -> f32 {
        let mut sum = vec![0.0; SMALL[0] * SMALL[1]];
        for (plane, colour) in self.small.iter().zip(light.as_flattened().iter().zip([0.2126, 0.7152, 0.0722].iter().cycle())) {
            let k = colour.0 * colour.1;
            for (s, v) in sum.iter_mut().zip(plane) {
                *s += k * v;
            }
        }
        percentile(sum, 0.96)
    }
}

impl Mix {
    /// Adds the light of one figure.
    pub fn add(&mut self, light: &Colours, gain: f32) {
        for (patch, colour) in light.iter().enumerate() {
            for c in 0..3 {
                self.colours[c][patch * 3 + c] += colour[c] * gain;
            }
        }
    }
}

/// A grey picture as 16-bit numbers.
fn read_png(file: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(file)).read_info().context("The scene is damaged")?;
    let mut pixels = vec![0; reader.output_buffer_size().context("The scene is damaged")?];
    let info = reader.next_frame(&mut pixels).context("The scene is damaged")?;
    ensure!((info.width as usize, info.height as usize) == (width, height), "The scene is damaged: its pictures differ in size");
    ensure!(info.color_type == png::ColorType::Grayscale, "The scene is damaged: a map is not grey");
    Ok(match info.bit_depth {
        png::BitDepth::Sixteen => pixels.chunks_exact(2).flat_map(|b| u16::from_be_bytes([b[0], b[1]]).to_ne_bytes()).collect(),
        _ => pixels.iter().flat_map(|v| (*v as u16 * 257).to_ne_bytes()).collect(),
    })
}

/// Pictures that wait while another is worked on. Each takes 50 MB.
const WAITING: usize = 2;

/// Unpacks a film. `each` gets the three planes of every picture, `length` bytes each, until it fails. The next pictures are read
/// meanwhile.
fn decode(film: &'static [u8], length: usize, mut each: impl FnMut([Vec<u8>; 3]) -> Result<()>) -> Result<()> {
    let mut child = start(
        Command::new("ffmpeg")
            .args(["-v", "error", "-i", "-", "-vf"])
            .arg("scale=in_color_matrix=bt709:in_range=pc:flags=accurate_rnd+full_chroma_inp,format=gbrp16le")
            .args(["-f", "rawvideo", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped()),
    )?;
    let (mut give, mut take) = (child.stdin.take().expect("stdin was piped"), child.stdout.take().expect("stdout was piped"));
    let taken = std::thread::scope(|scope| {
        scope.spawn(move || give.write_all(film));
        let (tell, pictures) = sync_channel(WAITING);
        // When this ends, ffmpeg has nobody to give pictures to and ends too.
        scope.spawn(move || {
            loop {
                let mut planes = [(); 3].map(|_| vec![0; length]);
                if planes.iter_mut().any(|plane| take.read_exact(plane).is_err()) || tell.send(planes).is_err() {
                    break;
                }
            }
        });
        pictures.into_iter().try_for_each(&mut each)
    });
    let done = child.wait()?;
    taken?;
    ensure!(done.success(), "ffmpeg could not unpack the scene");
    Ok(())
}

/// A light picture as real light, very small.
fn shrink(plane: &[u8], width: usize, height: usize, scale: f32) -> Vec<f32> {
    let step = width / SMALL[0];
    debug_assert_eq!(height as f64, width as f64 * HEIGHT / WIDTH);
    let mut sums = vec![0.0f32; SMALL[0] * SMALL[1]];
    for (y, row) in plane.chunks_exact(width * 2).take(SMALL[1] * step).enumerate() {
        for (sum, square) in sums[y / step * SMALL[0]..].iter_mut().zip(row.chunks_exact(step * 2)) {
            for v in square.chunks_exact(2) {
                let v = u16::from_le_bytes([v[0], v[1]]) as f32 / 65535.0;
                *sum += v * v * v;
            }
        }
    }
    sums.iter().map(|s| s * scale / (step * step) as f32).collect()
}
