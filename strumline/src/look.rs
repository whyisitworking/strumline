//! The colours a figure is drawn in: its own, its own turned round the colour wheel, or a palette.
use crate::draw;
use skia_safe::Color4f;

/// Colours that go together. A palette gives hue and strength of colour. How light it is stays mostly
/// with what it colours: see `recolour`.
pub struct Palette {
    pub name: &'static str,
    /// The colours of the figure. The first is the main one, the others follow through the figure.
    pub figure: &'static [u32],
    /// For the scene behind the figure.
    pub sky: u32,
    pub haze: u32,
}

#[rustfmt::skip]
pub const PALETTES: [Palette; 10] = [
    Palette { name: "ember",     figure: &[0xff5a3c, 0xff8a3d, 0xffc27a], sky: 0x2a1420, haze: 0x3a2018 },
    Palette { name: "moonlight", figure: &[0x7fa8ff, 0xb9a8ff, 0xe6ecff], sky: 0x101c3a, haze: 0x1c2a4a },
    Palette { name: "moss",      figure: &[0x7fd66a, 0xc8e06a, 0xf0f3b0], sky: 0x0c2018, haze: 0x1c2e1a },
    Palette { name: "rose",      figure: &[0xff5f8f, 0xff9ab0, 0xffd9c9], sky: 0x24101e, haze: 0x38202c },
    Palette { name: "lagoon",    figure: &[0x2fd3c9, 0x4aa8ff, 0xc4fff0], sky: 0x082030, haze: 0x10343a },
    Palette { name: "violet",    figure: &[0x9a6bff, 0xe066e0, 0xffc4f0], sky: 0x160e34, haze: 0x2a1c44 },
    Palette { name: "honey",     figure: &[0xffb52e, 0xffd96a, 0xfff0c0], sky: 0x1c1830, haze: 0x36280f },
    Palette { name: "coral",     figure: &[0xff7a66, 0xffb36b, 0x6fe0d0], sky: 0x10242c, haze: 0x2c2424 },
    Palette { name: "frost",     figure: &[0x8fe6ff, 0xc9d8ff, 0xffffff], sky: 0x0e1e30, haze: 0x22323e },
    Palette { name: "dusk",      figure: &[0xff8a5c, 0xc85ca8, 0x6a6cff], sky: 0x1c1238, haze: 0x34203c },
];

pub fn palette_names() -> Vec<&'static str> {
    PALETTES.iter().map(|p| p.name).collect()
}

/// Lightness, and the two directions of colour, in OKLab: https://bottosson.github.io/posts/oklab/
type Lab = [f64; 3];

/// No palette pulls a figure down below this lightness, so that dark codes still give a figure that glows.
const DARKEST: f64 = 0.6;

const SOFT_WHITE: u32 = 0xf2eee6;

#[derive(Clone, Debug)]
pub struct Look(Kind);

#[derive(Clone, Debug)]
enum Kind {
    /// The figure's own colours, turned by so many degrees.
    Turned(f64),
    Palette(Vec<Lab>),
}

impl Default for Look {
    fn default() -> Look {
        Look::from(0.0)
    }
}

impl From<f64> for Look {
    fn from(degrees: f64) -> Look {
        Look(Kind::Turned(degrees))
    }
}

impl Look {
    pub fn palette(name: &str) -> Option<Look> {
        PALETTES.iter().find(|p| p.name == name).map(|p| Look::codes(p.figure))
    }

    /// Colours of your own, such as 0xff5a3c. At least one.
    pub fn codes(codes: &[u32]) -> Look {
        assert!(!codes.is_empty(), "a look needs a colour");
        Look(Kind::Palette(codes.iter().map(|&c| lab(draw::colour(c, 0.0))).collect()))
    }

    /// What one of the figure's own colours becomes. `place`, from 0 to 1, is where along the palette it lies.
    pub fn colour(&self, hex: u32, place: f64) -> Color4f {
        match &self.0 {
            Kind::Turned(degrees) => draw::colour(hex, *degrees),
            Kind::Palette(stops) => recolour(draw::colour(hex, 0.0), stops, place),
        }
    }

    /// The same for a colour given by its hue in degrees, and its saturation and lightness from 0 to 1.
    pub fn hsl(&self, hue: f64, saturation: f64, light: f64, place: f64) -> Color4f {
        match &self.0 {
            Kind::Turned(degrees) => draw::hsl(hue + degrees, saturation, light),
            Kind::Palette(stops) => recolour(draw::hsl(hue, saturation, light), stops, place),
        }
    }
}

impl Look {
    /// For words beside the figure: the palest colour of the palette, or a soft white where the figure has its own colours.
    /// Like a figure, words are never darker than `DARKEST`.
    pub fn palest(&self) -> Color4f {
        let stops = match &self.0 {
            Kind::Turned(_) => return draw::colour(SOFT_WHITE, 0.0),
            Kind::Palette(stops) => stops,
        };
        let [light, a, b] = *stops.iter().max_by(|a, b| a[0].total_cmp(&b[0])).expect("a palette has a colour");
        on_screen(strongest([light.max(DARKEST), a, b]))
    }
}

/// Where a colour lies on the colour wheel, in degrees from 0 to 360, in OKLab.
pub fn hue(code: u32) -> f64 {
    let [_, a, b] = lab(draw::colour(code, 0.0));
    b.atan2(a).to_degrees().rem_euclid(360.0)
}

/// How light a colour looks, from 0 to 1.
pub fn lightness(colour: Color4f) -> f64 {
    lab(colour)[0]
}

/// `own` with the hue and strength of colour of the palette. The stronger its own colour, the closer it comes down to the
/// lightness of the palette, because no red or blue can be as light as a yellow. It never gets lighter, and white stays white.
fn recolour(own: Color4f, stops: &[Lab], place: f64) -> Color4f {
    let i = place.clamp(0.0, 1.0) * (stops.len() - 1) as f64;
    let (from, to) = (stops[i as usize], stops[(i as usize + 1).min(stops.len() - 1)]);
    let [goal, a, b] = [0, 1, 2].map(|n| draw::mix(from[n], to[n], i.fract()));
    let strength = (own.r.max(own.g).max(own.b) - own.r.min(own.g).min(own.b)) as f64;
    let light = lightness(own);
    let light = light - strength * (light - goal.max(DARKEST)).max(0.0);
    on_screen(strongest([light, a, b]))
}

/// The amounts of light of a colour, as strong as a screen can show it at that lightness.
fn strongest([light, a, b]: Lab) -> [f64; 3] {
    let with = |strength: f64| linear([light, a * strength, b * strength]);
    let fits = |strength: f64| with(strength).iter().all(|v| (-1e-6..=1.0 + 1e-6).contains(v));
    // A screen cannot show every colour at every lightness: then it gets paler, until it can.
    let (mut good, mut bad) = (0.0, 1.0);
    if fits(bad) {
        good = bad;
    } else {
        for _ in 0..20 {
            let middle = (good + bad) / 2.0;
            *if fits(middle) { &mut good } else { &mut bad } = middle;
        }
    }
    with(good)
}

/// The colour with these amounts of light.
fn on_screen(light: [f64; 3]) -> Color4f {
    let [r, g, b] = light.map(|v| {
        let v = v.clamp(0.0, 1.0);
        (if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }).clamp(0.0, 1.0) as f32
    });
    Color4f::new(r, g, b, 1.0)
}

fn lab(colour: Color4f) -> Lab {
    let [r, g, b] = [colour.r, colour.g, colour.b].map(|v| {
        let v = v as f64;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    });
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

/// Red, green and blue as amounts of light.
fn linear([light, a, b]: Lab) -> [f64; 3] {
    let l = (light + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m = (light - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let s = (light - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ]
}
