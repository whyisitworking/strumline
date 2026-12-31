//! Where the scene and the figure stand in a frame of any shape. Scenes are described in the units of the approved picture,
//! which is 1920 wide and 1080 high.
use crate::video::Size;

pub const WIDTH: f64 = 1920.0;
pub const HEIGHT: f64 = 1080.0;
/// The middle of a figure is a little above the middle of its page.
const MIDDLE: f64 = 0.447;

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

/// The figure's page, always 9 wide and 16 high.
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
