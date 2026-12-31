//! Anything that gives a finished picture for a moment: a figure on black, or a figure in a scene.
use crate::bright::{self, encoded, ordinary};
use crate::draw::Scene;
use crate::flicker::squares;
use crate::video::{Size, picture};
use anyhow::Result;
use skia_safe::Canvas;

/// A picture for an HDR video.
pub struct Shot {
    /// As `bright::encoded` gives them.
    pub pixels: Vec<u8>,
    /// How bright each of the squares is that `flicker` looks at, on an ordinary screen: its limit was made for that.
    pub squares: Vec<f32>,
}

impl Shot {
    /// From what `Film::light` gave.
    pub fn of(light: &[u16], size: Size) -> Shot {
        Shot { pixels: encoded(light), squares: squares(&ordinary(light), size) }
    }
}

pub trait Film: Sync {
    /// Rows of blue, green, red and an unused byte. The same moment always gives the same picture.
    /// Only the graphics chip can fail, for example when its memory is full.
    fn picture(&self, t: f64, size: Size) -> Result<Vec<u8>>;

    /// The same with light brighter than white, as `bright` describes.
    fn light(&self, t: f64, size: Size) -> Result<Vec<u16>>;

    /// The same, ready for an HDR video. The graphics chip does this much faster where it draws the picture anyway.
    fn shot(&self, t: f64, size: Size) -> Result<Shot> {
        Ok(Shot::of(&self.light(t, size)?, size))
    }

    /// Whether this is HDR, see `Bright`.
    fn is_bright(&self) -> bool {
        false
    }

    /// Fine grain hides bands in soft glows, but takes a lot of space in a video.
    fn has_grain(&self) -> bool {
        false
    }
}

impl<S: Scene + ?Sized> Film for S {
    fn picture(&self, t: f64, size: Size) -> Result<Vec<u8>> {
        Ok(picture(self, t, size))
    }

    fn light(&self, t: f64, size: Size) -> Result<Vec<u16>> {
        Ok(bright::light(self, t, size))
    }
}

impl Scene for Box<dyn Scene> {
    fn draw(&self, canvas: &Canvas, t: f64) {
        (**self).draw(canvas, t);
    }
}
