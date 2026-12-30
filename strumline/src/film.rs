//! Anything that gives a finished picture for a moment: a figure on black, or a figure in a scene.
use crate::bright::{self, half};
use crate::draw::Scene;
use crate::video::{Size, picture};

pub trait Film: Sync {
    /// Rows of blue, green, red and an unused byte. The same moment always gives the same picture.
    fn picture(&self, t: f64, size: Size) -> Vec<u8>;

    /// The same with light brighter than white, as `bright` describes.
    fn light(&self, t: f64, size: Size) -> Vec<u16> {
        self.picture(t, size).chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255].map(|v| half(v as f32 / 255.0))).collect()
    }

    /// Whether `picture` gives what `light` gives, as bytes.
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

impl Film for Box<dyn Scene> {
    fn picture(&self, t: f64, size: Size) -> Vec<u8> {
        picture(&**self, t, size)
    }

    fn light(&self, t: f64, size: Size) -> Vec<u16> {
        bright::light(&**self, t, size)
    }
}
