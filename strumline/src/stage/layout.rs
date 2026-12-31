//! Where the scene and the figure stand in a frame of any shape. Scenes are described in the units of the approved picture,
//! which is 1920 wide and 1080 high.
use crate::draw::{CENTRE, SHORT, ease};
use crate::video::{Size, Stand};

pub const WIDTH: f64 = 1920.0;
pub const HEIGHT: f64 = 1080.0;
/// The middle of a figure is a little above the middle of its page.
const MIDDLE: f64 = 0.447;
/// In a wide scene a figure is as bright as ever this far from its middle, in its own units. That is all of unfurl. From there it
/// fades, down to nothing at the side of the frame, but never sooner than after `SOON` units.
const BRIGHT: f64 = 455.0;
const SOON: f64 = 600.0;

/// The place a scene has for the figure, in units.
#[derive(Clone, Copy)]
pub struct Home {
    /// Where the middle of the figure is.
    pub middle: [f64; 2],
    /// How wide the figure's page is.
    pub width: f64,
    /// The scene is made of pictures, which end at 1920 x 1080 units. Other scenes are drawn, and go on.
    pub pictures: bool,
}

/// The part of the scene that the frame shows.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    /// The left and top edge of the frame, in units.
    pub left: f64,
    pub top: f64,
    /// Pixels of the frame for each unit.
    pub scale: f64,
}

/// What the user wants to be different.
#[derive(Clone, Copy)]
pub struct Wish {
    /// 1 is the scene's own size.
    pub size: f64,
    /// The middle of the figure, from 0 at the left and top of the frame to 1 at the right and bottom.
    pub x: Option<f64>,
    pub y: Option<f64>,
    /// How brightly the figure lights the scene, and how much mist there is. 1 is the scene's own.
    pub light: f64,
    pub haze: f64,
}

/// The figure's page, always 9 wide and 16 high. In a wide scene the figure goes on beyond it, see `beyond`.
#[derive(Clone, Copy, Debug)]
pub struct Page {
    pub x: f64,
    pub y: f64,
    pub width: f64,
}

impl Home {
    pub const RAIN_WINDOW: Home = Home { middle: [960.0, 458.97], width: 860.0, pictures: false };
    pub const STAR_CHART: Home = Home { middle: [960.0, 548.0], width: 0.7431 * 1080.0, pictures: false };

    /// The place of the glowing plane in the light pictures: left, top, width and height.
    pub fn on_plane([x, y, w, h]: [f64; 4]) -> Home {
        Home { middle: [x + w / 2.0, y + MIDDLE * h], width: w, pictures: true }
    }
}

impl Default for Wish {
    fn default() -> Wish {
        Wish { size: 1.0, x: None, y: None, light: 1.0, haze: 1.0 }
    }
}

impl Page {
    pub fn height(&self) -> f64 {
        self.width * 16.0 / 9.0
    }

    /// Where the middle of the figure is.
    pub fn middle(&self) -> [f64; 2] {
        [self.x + self.width / 2.0, self.y + self.width * CENTRE[1] / SHORT]
    }

    /// How large a unit of the figure is.
    pub fn unit(&self) -> f64 {
        self.width / SHORT
    }

    /// The same page in the units of the scene, when this one is in pixels of the frame.
    pub fn in_units(&self, window: &Window) -> Page {
        Page { x: window.left + self.x / window.scale, y: window.top + self.y / window.scale, width: self.width / window.scale }
    }
}

pub fn window(home: &Home, size: Size) -> Window {
    let (w, h) = (size.width as f64, size.height as f64);
    if home.pictures {
        let scale = (w / WIDTH).max(h / HEIGHT);
        let left = (home.middle[0] - w / scale / 2.0).clamp(0.0, (WIDTH - w / scale).max(0.0));
        Window { left, top: (HEIGHT - h / scale).max(0.0) / 2.0, scale }
    } else {
        let scale = h / HEIGHT.max(home.width * h / w);
        Window { left: (WIDTH - w / scale) / 2.0, top: (HEIGHT - h / scale) / 2.0, scale }
    }
}

pub fn page(home: &Home, wish: &Wish, window: &Window, size: Size) -> Page {
    let x = wish.x.map_or((home.middle[0] - window.left) * window.scale, |x| x * size.width as f64);
    let y = wish.y.map_or((home.middle[1] - window.top) * window.scale, |y| y * size.height as f64);
    let width = home.width * wish.size * window.scale;
    Page { x: x - width / 2.0, y: y - MIDDLE * width * 16.0 / 9.0, width }
}

/// How far from its middle a figure is seen in a wide frame, in its own units: to the sides, where it has faded, and up or down.
/// It is the same wherever the user puts the figure and however large it is, so all of it moves and grows together.
/// `None` in tall and square frames, where the figure ends with its page.
pub fn beyond(home: &Home, size: Size) -> Option<[f64; 2]> {
    let (w, h) = (size.width as f64, size.height as f64);
    let page = page(home, &Wish::default(), &window(home, size), size);
    let [x, y] = page.middle();
    (w > h).then(|| [(x.max(w - x) / page.unit()).max(SOON), y.max(h - y) / page.unit()])
}

/// How much of the light is left at `far` units from the middle of a figure that has faded after `side` units.
pub fn left_at(far: f64, side: f64) -> f64 {
    (1.0 - ease((far - BRIGHT) / (side - BRIGHT))).powf(2.2)
}

/// Where that starts and ends, for the shader.
pub fn fading(side: f64) -> [f64; 2] {
    [BRIGHT, side]
}

/// The part of an area, such as the frame, that a figure without a page can light, as a picture of its own.
#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    /// The left and top edge, in pixels of the frame.
    pub start: [f64; 2],
    /// Pixels of the sheet for each pixel of the frame.
    pub scale: f64,
    pub width: i32,
    pub height: i32,
}

impl Sheet {
    /// For a figure around `middle` that has faded after `far`. The area is from `low` to `high`, all in pixels of the frame. The
    /// sheet gets `scale` pixels for each of them, or fewer, so that there are about `most` in all. Its sides are whole numbers of
    /// `step` pixels.
    pub fn new(middle: [f64; 2], far: f64, [low, high]: [[f64; 2]; 2], scale: f64, most: f64, step: i32) -> Sheet {
        let part = |i: usize| {
            let start = (middle[i] - far).clamp(low[i], high[i] - 1.0);
            (start, (middle[i] + far).clamp(start + 1.0, high[i]) - start)
        };
        let ((left, wide), (top, high)) = (part(0), part(1));
        let scale = scale.min((most / (wide * high)).sqrt());
        let pixels = |long: f64| (long * scale / step as f64 - 1e-6).ceil() as i32 * step;
        Sheet { start: [left, top], scale, width: pixels(wide), height: pixels(high) }
    }

    /// The same with this many more pixels on every side.
    pub fn with_margin(self, pixels: i32) -> Sheet {
        let start = self.start.map(|v| v - pixels as f64 / self.scale);
        Sheet { start, width: self.width + 2 * pixels, height: self.height + 2 * pixels, ..self }
    }

    /// The same counted in the units of the scene instead of pixels of the frame.
    pub fn in_units(self, window: &Window) -> Sheet {
        let start = [window.left + self.start[0] / window.scale, window.top + self.start[1] / window.scale];
        Sheet { start, scale: self.scale * window.scale, ..self }
    }

    pub fn size(&self, fps: u32) -> Size {
        Size { width: self.width, height: self.height, fps }
    }

    /// How a figure with its middle there is drawn on it. `unit` is as large as one of its units, in pixels of the frame.
    pub fn stand(&self, middle: [f64; 2], unit: f64) -> Stand {
        let scale = unit * self.scale;
        Stand { scale: scale as f32, start: [0, 1].map(|i| ((middle[i] - self.start[i]) * self.scale - CENTRE[i] * scale) as f32) }
    }
}
