//! Anything that gives a finished picture for a moment: a figure on black, or a figure in a scene.
use crate::bright;
use crate::draw::Scene;
use crate::video::{Size, picture};
use skia_safe::Canvas;

pub trait Film: Sync {
    /// Rows of blue, green, red and an unused byte. The same moment always gives the same picture.
    fn picture(&self, t: f64, size: Size) -> Vec<u8>;

    /// The same with light brighter than white, as `bright` describes.
    fn light(&self, t: f64, size: Size) -> Vec<u16>;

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
    fn picture(&self, t: f64, size: Size) -> Vec<u8> {
        picture(self, t, size)
    }

    fn light(&self, t: f64, size: Size) -> Vec<u16> {
        bright::light(self, t, size)
    }
}

impl Scene for Box<dyn Scene> {
    fn draw(&self, canvas: &Canvas, t: f64) {
        (**self).draw(canvas, t);
    }
}
