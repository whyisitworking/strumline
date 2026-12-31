//! Scenes that a figure lights.
mod desert;
mod forest;
pub mod gpu;
mod hall;
mod lake;
pub mod layout;
mod noise;
mod plates;
mod rain_window;
mod star_chart;
mod stars;
pub mod survey;

use crate::bright::light;
use crate::draw::Scene;
use crate::film::{Film, Shot};
use crate::flicker::{across, brightness};
use crate::video::{Size, Undrawn, picture};
use anyhow::{Context, Result};
use bytemuck::{Pod, Zeroable};
use gpu::{Frame, Gpu, Out, Shader, Texture};
use layout::{Home, Page, Window, Wish, page, window};
use plates::{Files, Mix, Plates};
use std::f64::consts::TAU;
use std::sync::Arc;
use survey::{Colours, Survey, gain};

/// How far the picture is pushed in, slowly.
const PUSH: f64 = 0.035;
/// Longer videos are pushed in and out again, once in this many seconds.
const BREATH: f64 = 40.0;
/// How strong the grain is, and how many pictures of it there are, 30 in a second.
const GRAIN: f32 = 0.0085;
const GRAINS: u64 = 7;
/// How fast the two layers of mist move in most scenes, in units a second, and how wide they are before they start again.
const MIST: [f64; 2] = [16.0, -9.0];
const MIST_WIDTH: f64 = 2880.0;
/// How many times brighter than its light a scene can get. Songs that are silent for most of the part would flash without this.
/// No approved pair comes near it.
const BRIGHTEST: f32 = 5.0;
/// The figure is drawn at least this wide and then made smaller. Thin lines would lose light if they were drawn small.
const DRAWN: f64 = 1080.0;
/// And at most this wide. A larger figure reaches far beyond the frame.
const DRAWN_MOST: f64 = 3840.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Lake,
    Forest,
    Hall,
    RainWindow,
    Desert,
    StarChart,
}

impl Place {
    pub const ALL: [Place; 6] = [Place::Lake, Place::Forest, Place::Hall, Place::RainWindow, Place::Desert, Place::StarChart];

    pub fn name(self) -> &'static str {
        match self {
            Place::Lake => "lake",
            Place::Forest => "forest",
            Place::Hall => "hall",
            Place::RainWindow => "rain-window",
            Place::Desert => "desert",
            Place::StarChart => "star-chart",
        }
    }
}

/// A figure in a scene that it lights.
pub struct Stage {
    gpu: Arc<Gpu>,
    tools: Tools,
    backdrop: Box<dyn Backdrop>,
    /// Only scenes that were built in Blender have them.
    plates: Option<Plates>,
    rules: Rules,
    home: Home,
    /// The plane that lit the pictures, in units. Drawn scenes have none.
    plane: Option<[f64; 4]>,
    end: f64,
    size: Size,
    grain: f32,
    /// What lights the scene when the stage is a film of its own.
    figures: Vec<Actor>,
}

/// A figure, and what the pass before drawing found out about it.
pub struct Actor {
    figure: Box<dyn Scene>,
    /// Where the user wants it.
    wish: Wish,
    survey: Survey,
    /// What its light is multiplied with, so that the scene is as bright as it should be.
    gain: f32,
    /// How wide its soft edges are, across and down, as a part of the page.
    soft: [f32; 2],
}

/// A figure as it is in one picture.
pub struct Role<'a> {
    pub actor: &'a Actor,
    /// Seconds into its own song.
    pub inside: f64,
    /// How much of it is seen, from 0 to 1.
    pub strength: f64,
}

/// What makes a scene look as it does, apart from its shader.
#[derive(Clone, Copy)]
struct Rules {
    /// How bright the brighter parts of the scene are. Not used in scenes that are drawn.
    light: f32,
    faint: [f32; 3],
    /// How wide the soft edges of the figure are, across and down.
    edge: [f32; 2],
    /// Something in the scene hides the sides of the figure.
    framed: bool,
}

/// A scene behind the figure.
trait Backdrop: Send + Sync {
    /// Everything that is the same in every picture.
    fn prepare(gpu: &Gpu, site: &Site) -> Result<Self>
    where
        Self: Sized;

    /// The scene with the figure in it, ready for the screen but without the push in and the grain.
    fn draw(&self, frame: &mut Frame, tools: &Tools, view: &View, ground: &Ground, t: f64) -> Texture;
}

/// Where a scene is looked at from.
struct Site {
    window: Window,
    size: Size,
    /// How far down the horizon is, in units.
    horizon: f64,
}

/// How a scene was made.
enum Scenery {
    Built(Files),
    Drawn(Home),
}

type Prepare = fn(&Gpu, &Site) -> Result<Box<dyn Backdrop>>;

fn prepare<B: Backdrop + 'static>(gpu: &Gpu, site: &Site) -> Result<Box<dyn Backdrop>> {
    Ok(Box::new(B::prepare(gpu, site)?))
}

/// What a scene gets for one picture.
struct Ground {
    /// The light of the figures, in place.
    figure: Texture,
    /// The scene lit by them, if it was built in Blender.
    lit: Texture,
    maps: Texture,
}

/// See `View` in common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct View {
    left: f32,
    top: f32,
    wide: f32,
    high: f32,
    scale: f32,
    push: f32,
    mist: [f32; 2],
    mood: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Placing {
    view: View,
    page: [f32; 4],
    bounds: [f32; 4],
    soft: [f32; 4],
    strength: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Finish {
    view: View,
    middle: [f32; 2],
    spread: f32,
    moment: f32,
}

/// The shaders that all scenes use.
struct Tools {
    place: Shader,
    lights: Shader,
    shrink: Shader,
    mix: Shader,
    blur: Shader,
    finish: Shader,
    unpack: Shader,
    /// One pixel of nothing, and one that hides nothing.
    dark: Texture,
    clear: Texture,
}

/// How far the two layers of mist have moved. They start again after their width, so that the numbers stay small.
fn drift(speeds: [f64; 2], t: f64) -> [f32; 2] {
    speeds.map(|speed| (speed * t).rem_euclid(MIST_WIDTH) as f32)
}

fn scene_shader(gpu: &Gpu, name: &str, wgsl: &str) -> Shader {
    gpu.shader(name, &[include_str!("common.wgsl"), wgsl].concat())
}

impl Tools {
    fn new(gpu: &Gpu) -> Tools {
        let dark = gpu.keep(1, 1, 0, wgpu::TextureFormat::Rgba16Float);
        gpu.fill(&dark, &[0; 8]);
        let clear = gpu.keep(1, 1, 0, wgpu::TextureFormat::Rgba8Unorm);
        gpu.fill(&clear, &[255; 4]);
        Tools {
            place: scene_shader(gpu, "place", include_str!("place.wgsl")),
            lights: gpu.shader("lights", include_str!("lights.wgsl")),
            shrink: gpu.shader("shrink", include_str!("shrink.wgsl")),
            mix: gpu.shader("mix", include_str!("mix.wgsl")),
            blur: gpu.shader("blur", include_str!("blur.wgsl")),
            finish: scene_shader(gpu, "finish", include_str!("finish.wgsl")),
            unpack: gpu.shader("unpack", include_str!("unpack.wgsl")),
            dark,
            clear,
        }
    }

    /// Soft light around the figure, `spread` units wide. It is worked out on a grid with cells of `cell` units, whatever the
    /// size of the frame, and enlarged by `blurred` in common.wgsl.
    fn blur(&self, frame: &mut Frame, view: &View, light: &Texture, spread: f32, cell: f32) -> Texture {
        let cells = |units: f32| ((units / cell + 1e-3) as u32).max(1);
        let (w, h) = (cells(view.wide), cells(view.high));
        let [small, half, done] = [(); 3].map(|_| frame.texture(w, h));
        let narrow = frame.texture(w, light.height());
        frame.run(&self.shrink, &[1u32; 4], &[light], &narrow);
        frame.run(&self.shrink, &[0u32; 4], &[&narrow], &small);
        let spread = spread / cell;
        let reach = ((spread * 8.0 + 1.0).round() as u32 | 1) / 2;
        frame.run(&self.blur, &[1.0, 0.0, spread, reach as f32], &[&small], &half);
        frame.run(&self.blur, &[0.0, 1.0, spread, reach as f32], &[&half], &done);
        done
    }
}

impl Stage {
    /// Makes `figure` ready to be drawn in a scene, until `end` and at `size`.
    pub fn new(place: Place, figure: Box<dyn Scene>, end: f64, size: Size, wish: Wish) -> Result<Stage> {
        let mut stage = Stage::empty(place, end, size)?;
        let actor = stage.actor(figure, end, 0.0, &wish);
        stage.figures.push(actor);
        // One picture to try, because a picture needs more than the scene does.
        stage.draw(&stage.own(0.0), 0.0, size, Out::Bytes).with_context(|| too_large(size))?;
        Ok(stage)
    }

    /// A scene without a figure yet, for a video that lasts until `end`.
    pub fn empty(place: Place, end: f64, size: Size) -> Result<Stage> {
        let (scenery, rules, prepare): (_, _, Prepare) = match place {
            Place::Hall => (Scenery::Built(hall::FILES), hall::RULES, prepare::<hall::Hall>),
            Place::Forest => (Scenery::Built(forest::FILES), forest::RULES, prepare::<forest::Forest>),
            Place::Lake => (Scenery::Built(lake::FILES), lake::RULES, prepare::<lake::Lake>),
            Place::Desert => (Scenery::Built(desert::FILES), desert::RULES, prepare::<desert::Desert>),
            Place::StarChart => (Scenery::Drawn(Home::STAR_CHART), star_chart::RULES, prepare::<star_chart::StarChart>),
            Place::RainWindow => (Scenery::Drawn(Home::RAIN_WINDOW), rain_window::RULES, prepare::<rain_window::RainWindow>),
        };
        let (files, plane, horizon, home) = match scenery {
            Scenery::Built(files) => {
                let plane = files.plane()?;
                let horizon = files.horizon()?;
                (Some(files), Some(plane), horizon, Home::on_plane(plane))
            }
            Scenery::Drawn(home) => (None, None, 0.0, home),
        };
        let window = window(&home, size);
        let site = Site { window, size, horizon };
        // Asked first, so that nobody waits for a survey that is of no use.
        let gpu = Gpu::shared()?;
        let made = gpu.careful(|| {
            let tools = Tools::new(&gpu);
            let plates = files.map(|files| Plates::new(&gpu, &tools, &files, &window, size)).transpose()?;
            anyhow::Ok((tools, plates, prepare(&gpu, &site)?))
        });
        let (tools, plates, backdrop) = made.with_context(|| too_large(size))??;
        let stage = Stage { gpu, tools, backdrop, plates, rules, home, plane, end, size, grain: GRAIN, figures: vec![] };
        stage.draw(&[], 0.0, size, Out::Bytes).with_context(|| too_large(size))?;
        Ok(stage)
    }

    /// Looks at a figure from `margin` seconds before its song until `margin` after it.
    pub fn actor(&self, figure: Box<dyn Scene>, end: f64, margin: f64, wish: &Wish) -> Actor {
        let window = window(&self.home, self.size);
        let place = page(&self.home, wish, &window, self.size).in_units(&window);
        let survey = Survey::around(&*figure, end, margin, &place, self.plane);
        let moved = wish.size != 1.0 || wish.x.is_some() || wish.y.is_some();
        let gain = self
            .plates
            .as_ref()
            .map_or(0.0, |plates| gain(self.rules.light, plates.top(&survey.bright).max(plates.top(&survey.brightest) / BRIGHTEST)));
        let soft = soft_edges(&self.rules, &survey, moved);
        Actor { gain, soft, wish: *wish, figure, survey }
    }

    /// The picture of the scene at the moment `t` of the video, lit by these figures.
    pub fn with(&self, roles: &[Role], t: f64, size: Size) -> Result<Vec<u8>> {
        self.draw(roles, t, size, Out::Bytes).context(Undrawn)
    }

    /// The same with light brighter than white, as `bright` describes.
    pub fn light_with(&self, roles: &[Role], t: f64, size: Size) -> Result<Vec<u16>> {
        Ok(bytemuck::pod_collect_to_vec(&self.draw(roles, t, size, Out::Light).context(Undrawn)?))
    }

    /// The figures that the stage was made with, at a moment.
    fn own(&self, t: f64) -> Vec<Role<'_>> {
        self.figures.iter().map(|actor| Role { actor, inside: t, strength: 1.0 }).collect()
    }

    /// Where the figures stand: between their own places, so that they stand together and move smoothly from one to the next.
    fn shared_page(&self, roles: &[Role], window: &Window, size: Size) -> Page {
        let mean = |part: fn(&Page) -> f64| between(roles, |wish| part(&page(&self.home, wish, window, size)));
        Page { x: mean(|p| p.x), y: mean(|p| p.y), width: mean(|p| p.width) }
    }

    /// For comparing pictures.
    pub fn without_grain(self) -> Stage {
        Stage { grain: 0.0, ..self }
    }

    fn push(&self, t: f64) -> f64 {
        let far = if self.end <= BREATH / 2.0 { t / self.end } else { (1.0 - (TAU * t / BREATH).cos()) / 2.0 };
        1.0 + PUSH * far
    }
}

/// A figure on its page, for an ordinary picture or a bright one.
enum Drawn {
    Bytes(Vec<u8>),
    Light(Vec<u16>),
}

/// A number of what was asked for, between those of the figures: the nearer to one, the more of it is seen.
fn between(roles: &[Role], of: impl Fn(&Wish) -> f64) -> f64 {
    match roles {
        [] => of(&Wish::default()),
        [one] => of(&one.actor.wish),
        _ => {
            let all: f64 = roles.iter().map(|r| r.strength).sum();
            roles.iter().map(|r| r.strength * of(&r.actor.wish)).sum::<f64>() / all
        }
    }
}

fn too_large(size: Size) -> String {
    format!("The graphics chip of this Mac cannot make pictures of {} x {}. Choose a smaller size.", size.width, size.height)
}

/// A figure that is cut at the edges of its page gets soft edges there.
fn soft_edges(rules: &Rules, survey: &Survey, moved: bool) -> [f32; 2] {
    let [mut across, mut down] = rules.edge;
    if across < 0.1 && survey.sides > if across > 0.0 { 0.01 } else { 0.002 } && (moved || !rules.framed) {
        across = 0.16;
    }
    if down < 0.1 && survey.ends > 0.002 && moved {
        down = 0.12;
    }
    [across, down]
}

impl Film for Stage {
    fn picture(&self, t: f64, size: Size) -> Result<Vec<u8>> {
        self.with(&self.own(t), t, size)
    }

    fn light(&self, t: f64, size: Size) -> Result<Vec<u16>> {
        self.light_with(&self.own(t), t, size)
    }

    fn shot(&self, t: f64, size: Size) -> Result<Shot> {
        shot(&[Part { stage: self, roles: self.own(t), share: 1.0 }], t, size)
    }

    fn has_grain(&self) -> bool {
        true
    }
}

/// A picture of these scenes for an HDR video. The graphics chip does all of it.
pub fn shot(parts: &[Part], t: f64, size: Size) -> Result<Shot> {
    let mut pixels = together(parts, t, size, Out::Video { across: across(size) as u32 }).context(Undrawn)?;
    let sums = pixels.split_off(size.width as usize * size.height as usize * 6);
    let rows: Vec<[u32; 3]> = bytemuck::pod_collect_to_vec(&sums);
    Ok(Shot { pixels, squares: brightness(&rows, size) })
}

/// One scene of a picture, with the figures in it, and how much of its light is seen.
pub struct Part<'a> {
    pub stage: &'a Stage,
    pub roles: Vec<Role<'a>>,
    pub share: f64,
}

/// A picture of all these scenes, one laid over the other. A scene alone is seen whole.
pub fn together(parts: &[Part], t: f64, size: Size, out: Out) -> Result<Vec<u8>> {
    let (first, more) = parts.split_first().expect("a scene is seen at every moment");
    debug_assert!(more.iter().all(|part| Arc::ptr_eq(&part.stage.gpu, &first.stage.gpu)));
    // The figures are drawn before the graphics chip is asked for anything.
    let bright = out != Out::Bytes;
    let ready: Vec<Ready> = parts.iter().map(|part| part.stage.ready(&part.roles, t, size, bright)).collect();
    let tools = &first.stage.tools;
    first.stage.gpu.frame(size, out, |frame| {
        let mut sum = first.stage.paint(frame, &ready[0], t, size);
        let mut under = first.share as f32;
        for (part, ready) in more.iter().zip(&ready[1..]) {
            frame.reuse(&[sum.clone()]);
            let over = part.stage.paint(frame, ready, t, size);
            let mixed = frame.texture(size.width as u32, size.height as u32);
            // An ordinary picture has nothing brighter than white.
            let most = if bright { f32::MAX } else { 1.0 };
            frame.run(&tools.mix, &[under, part.share as f32, most, 0.0], &[&sum, &over], &mixed);
            (sum, under) = (mixed, 1.0);
        }
        frame.show(&sum);
    })
}

/// Everything about one scene of a picture that the processor finds out.
struct Ready<'a> {
    view: View,
    window: Window,
    page: Page,
    drawn: Size,
    figures: Vec<(&'a Role<'a>, Drawn, Colours)>,
}

impl Stage {
    fn draw(&self, roles: &[Role], t: f64, size: Size, out: Out) -> Result<Vec<u8>> {
        let ready = self.ready(roles, t, size, out != Out::Bytes);
        self.gpu.frame(size, out, |frame| {
            let done = self.paint(frame, &ready, t, size);
            frame.show(&done);
        })
    }

    fn ready<'a>(&self, roles: &'a [Role<'a>], t: f64, size: Size, bright: bool) -> Ready<'a> {
        let (w, h) = (size.width as u32, size.height as u32);
        // The light pictures were cut for one shape of frame.
        debug_assert!((self.size.width * size.height - self.size.height * size.width).abs() <= self.size.width.max(self.size.height) * 2);
        let window = window(&self.home, size);
        let page = self.shared_page(roles, &window, size);
        let view = View {
            left: window.left as f32,
            top: window.top as f32,
            wide: (w as f64 / window.scale) as f32,
            high: (h as f64 / window.scale) as f32,
            scale: window.scale as f32,
            push: self.push(t) as f32,
            mist: drift(MIST, t),
            mood: [between(roles, |wish| wish.light) as f32, between(roles, |wish| wish.haze) as f32, 0.0, 0.0],
        };
        let drawn = page.width.ceil().clamp(DRAWN, DRAWN_MOST) as i32;
        let drawn = Size { width: drawn, height: (drawn as f64 * 16.0 / 9.0).ceil() as i32, fps: size.fps };
        let figures: Vec<(&Role, Drawn, Colours)> = roles
            .iter()
            .map(|role| {
                let figure = &*role.actor.figure;
                let pixels = match bright {
                    true => Drawn::Light(light(figure, role.inside, drawn)),
                    false => Drawn::Bytes(picture(figure, role.inside, drawn)),
                };
                (role, pixels, role.actor.survey.colours(role.inside))
            })
            .collect();
        Ready { view, window, page, drawn, figures }
    }

    /// Runs the shaders that paint the scene, and gives the picture.
    fn paint(&self, frame: &mut Frame, ready: &Ready, t: f64, size: Size) -> Texture {
        let (w, h) = (size.width as u32, size.height as u32);
        let Ready { view, window, page, drawn, figures } = ready;
        let maps = self.plates.as_ref().map_or(&self.tools.clear, |plates| &plates.maps);
        let in_units = page.in_units(window);
        // The scene takes its own size from the figure, so without one it needs an empty picture.
        let mut figure =
            if figures.is_empty() { frame.upload(w, h, &vec![0; w as usize * h as usize * 4]) } else { self.tools.dark.clone() };
        let mut mix = Mix { faint: [self.rules.faint[0], self.rules.faint[1], self.rules.faint[2], 0.0], colours: Zeroable::zeroed() };
        for (role, pixels, colours) in figures {
            let actor = role.actor;
            mix.add(colours, actor.gain * role.strength as f32 * view.mood[0]);
            let (wide, high) = (drawn.width as u32, drawn.height as u32);
            let raw = match pixels {
                Drawn::Bytes(pixels) => frame.upload(wide, high, pixels),
                Drawn::Light(light) => frame.upload_light(wide, high, light),
            };
            let placed = frame.texture(w, h);
            let numbers = Placing {
                view: *view,
                page: [in_units.x, in_units.y, in_units.width, drawn.width as f64 / page.width].map(|v| v as f32),
                // Where the frame cuts the page, the soft edge moves to the frame.
                bounds: [
                    (-page.x / page.width).max(0.0),
                    ((w as f64 - page.x) / page.width).min(1.0),
                    (-page.y / page.height()).max(0.0),
                    ((h as f64 - page.y) / page.height()).min(1.0),
                ]
                .map(|v| v as f32),
                soft: [actor.soft[0], actor.soft[0], actor.soft[1], actor.soft[1]],
                strength: [role.strength as f32; 4],
            };
            frame.run(&self.tools.place, &numbers, &[&raw, maps, &figure], &placed);
            figure = placed;
        }
        let lit = self.plates.as_ref().map_or(self.tools.dark.clone(), |plates| {
            let lit = frame.texture(maps.width(), maps.height());
            frame.run(&self.tools.lights, &mix, &[&plates.lights, &plates.faint], &lit);
            lit
        });
        let ground = Ground { figure, lit, maps: maps.clone() };
        let scene = self.backdrop.draw(frame, &self.tools, view, &ground, t);

        let done = frame.texture(w, h);
        let numbers = Finish {
            view: *view,
            // The middle of the approved picture was 960 and 540, counted from the middle of its first pixel.
            middle: [view.left + view.wide / 2.0, view.top + view.high / 2.0],
            spread: self.grain,
            moment: ((t * 30.0 + 1e-6) as u64 % GRAINS) as f32,
        };
        frame.run(&self.tools.finish, &numbers, &[&scene], &done);
        done
    }
}
