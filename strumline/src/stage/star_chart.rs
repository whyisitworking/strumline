//! An old star chart on dark blue paper, gold ink that only shows where the figure lights it.
use super::gpu::{Frame, Gpu, Shader, Texture};
use super::noise::{Chance, Noise, mist, side_by_side};
use super::{Backdrop, Ground, Rules, Site, Tools, View, scene_shader};
use anyhow::{Context, Result, bail};
use bytemuck::{Pod, Zeroable};
use serde::Deserialize;
use serde_json::Value;
use skia_safe::{AlphaType, BlendMode, Canvas, Color, ColorType, ImageInfo, Paint, PaintStyle, PathBuilder, PathFillType, Rect, surfaces};
use std::collections::HashMap;
use wgpu::TextureFormat;

/// The light on the chart without the figure, the paper and the ink.
const FAINT: [f32; 3] = [0.05, 0.045, 0.04];
const PAPER: [f32; 3] = [0.16, 0.19, 0.26];
const INK: [f32; 3] = [1.0625, 0.782, 0.408];

pub const RULES: Rules = Rules { light: 0.0, faint: [0.0; 3], edge: [0.04, 0.04], framed: false };

/// How far the outer and the inner disc turn in a second, in degrees.
const TURNS: [f64; 2] = [-0.5, 1.2];
/// The discs are drawn on squares this wide.
const DISC: f64 = 2400.0;
/// Lines of OpenCV, which drew the approved chart, are a little wider than they say.
const WIDER: f32 = 0.35;
/// How far the fibres of the paper spread.
const FIBRE: f32 = 1.1;

/// The letter, its place, how it is turned, its size, where it starts from its middle, and its brightness.
type Letter = (String, f32, f32, f32, f32, f32, f32, f32);

#[derive(Deserialize)]
struct Layout {
    /// Circles, dots, lines and ellipses, each with its name first.
    outer: Vec<Vec<Value>>,
    inner: Vec<Vec<Value>>,
    letters: Vec<Letter>,
    /// The outlines of each letter at size 1.
    glyphs: HashMap<String, Vec<Vec<f32>>>,
    paper: Noise,
}

pub struct StarChart {
    shader: Shader,
    clouds: Texture,
    /// The cloudy pattern of the paper, and its fibres.
    paper: Texture,
    discs: [Texture; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    view: View,
    /// Cosine and sine for the outer and the inner disc.
    turns: [f32; 4],
    faint: [f32; 4],
    paper: [f32; 4],
    ink: [f32; 4],
}

impl Backdrop for StarChart {
    fn prepare(gpu: &Gpu, site: &Site) -> Result<StarChart> {
        let layout: Layout = serde_json::from_str(include_str!("../../scenes/star-chart/layout.json"))?;
        let outer = disc(gpu, site, |canvas| {
            layout.outer.iter().try_for_each(|shape| draw(canvas, shape))?;
            write(canvas, &layout)
        })?;
        let inner = disc(gpu, site, |canvas| layout.inner.iter().try_for_each(|shape| draw(canvas, shape)))?;
        let (width, height) = (layout.paper.width, layout.paper.height);
        Ok(StarChart {
            shader: scene_shader(gpu, "star chart", include_str!("star_chart.wgsl")),
            clouds: mist(gpu)?,
            paper: side_by_side(gpu, width, layout.paper.picture(), fibres(width, height)),
            discs: [outer, inner],
        })
    }

    fn draw(&self, frame: &mut Frame, tools: &Tools, view: &View, ground: &Ground, t: f64) -> Texture {
        let close = tools.blur(frame, view, &ground.figure, 16.0, 4.0);
        let near = tools.blur(frame, view, &ground.figure, 60.0, 8.0);
        let far = tools.blur(frame, view, &ground.figure, 210.0, 16.0);
        let result = frame.texture(ground.figure.width(), ground.figure.height());
        let [outer, inner] = TURNS.map(|speed| (speed * t).rem_euclid(360.0).to_radians());
        let four = |c: [f32; 3]| [c[0], c[1], c[2], 0.0];
        let numbers = Numbers {
            view: *view,
            turns: [outer.cos(), outer.sin(), inner.cos(), inner.sin()].map(|v| v as f32),
            faint: four(FAINT),
            paper: four(PAPER),
            ink: four(INK),
        };
        let inputs = [&ground.figure, &self.clouds, &close, &near, &far, &self.paper, &self.discs[0], &self.discs[1]];
        frame.run(&self.shader, &numbers, &inputs, &result);
        result
    }
}

/// Draws one disc, in white on black, as sharp as the frame can show it.
fn disc(gpu: &Gpu, site: &Site, draw: impl FnOnce(&Canvas) -> Result<()>) -> Result<Texture> {
    let side = (DISC * site.window.scale).round().max(1.0) as i32;
    let info = ImageInfo::new((side, side), ColorType::Gray8, AlphaType::Opaque, None);
    let mut pixels = vec![0u8; (side * side) as usize];
    let mut surface = surfaces::wrap_pixels(&info, &mut pixels, side as usize, None).context("The star chart is too large")?;
    let canvas = surface.canvas();
    canvas.scale((side as f32 / DISC as f32, side as f32 / DISC as f32));
    // Places are counted from the middle of the first pixel.
    canvas.translate((0.5, 0.5));
    draw(canvas)?;
    drop(surface);
    let texture = gpu.keep(side as u32, side as u32, 0, TextureFormat::R8Unorm);
    gpu.fill(&texture, &pixels);
    Ok(texture)
}

fn pen(brightness: f32) -> Paint {
    let mut paint = Paint::default();
    let v = brightness as u8;
    paint.set_color(Color::from_rgb(v, v, v)).set_anti_alias(true);
    paint
}

fn draw(canvas: &Canvas, shape: &[Value]) -> Result<()> {
    let name = shape.first().and_then(Value::as_str).unwrap_or_default();
    let numbers: Vec<f32> = shape.iter().filter_map(Value::as_f64).map(|v| v as f32).collect();
    let line = |width: f32, brightness: f32| {
        let mut paint = pen(brightness);
        paint.set_style(PaintStyle::Stroke).set_stroke_width(width + WIDER);
        paint
    };
    match (name, &numbers[..]) {
        ("circle", &[x, y, radius, width, v]) => canvas.draw_circle((x, y), radius, &line(width, v)),
        ("dot", &[x, y, radius, v]) => canvas.draw_circle((x, y), radius + WIDER, &pen(v)),
        ("line", &[x0, y0, x1, y1, width, v]) => canvas.draw_line((x0, y0), (x1, y1), &line(width, v)),
        ("ellipse", &[x, y, across, down, turned, width, v]) => {
            canvas.save();
            canvas.translate((x, y)).rotate(turned, None);
            canvas.draw_oval(Rect::from_ltrb(-across, -down, across, down), &line(width, v));
            canvas.restore();
            canvas
        }
        _ => bail!("The star chart is damaged"),
    };
    Ok(())
}

fn write(canvas: &Canvas, layout: &Layout) -> Result<()> {
    for (letter, x, y, turned, size, left, down, brightness) in &layout.letters {
        let mut path = PathBuilder::new_with_fill_type(PathFillType::EvenOdd);
        for outline in layout.glyphs.get(letter).context("The star chart is damaged")? {
            let points: Vec<_> = outline.chunks_exact(2).map(|p| skia_safe::Point::new(p[0], p[1])).collect();
            path.add_polygon(&points, true);
        }
        let mut paint = pen(*brightness);
        paint.set_blend_mode(BlendMode::Lighten);
        canvas.save();
        canvas.translate((*x, *y)).rotate(*turned, None).translate((*left, *down)).scale((*size, *size));
        canvas.draw_path(&path.detach(), &paint);
        canvas.restore();
    }
    Ok(())
}

/// Fine noise, a little blurred, whose edges fit together.
fn fibres(width: usize, height: usize) -> Vec<f32> {
    let mut chance = Chance::new(5);
    let sharp: Vec<f32> = (0..width * height).map(|_| chance.normal() as f32).collect();
    let reach = 4;
    let weights: Vec<f32> = (0..=2 * reach).map(|i| (-(i as f32 - reach as f32).powi(2) / (2.0 * FIBRE * FIBRE)).exp()).collect();
    let all: f32 = weights.iter().sum();
    let blur = |from: &[f32], along: usize, size: usize| -> Vec<f32> {
        (0..from.len())
            .map(|i| {
                let place = i / along % size;
                let line = i - place * along;
                let at = |k: usize| from[line + (place + size + k - reach) % size * along];
                weights.iter().enumerate().map(|(k, w)| w * at(k)).sum::<f32>() / all
            })
            .collect()
    };
    blur(&blur(&sharp, 1, width), width, height)
}
