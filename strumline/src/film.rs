//! Anything that gives a finished picture for a moment: a figure on black, or a figure in a scene.
use crate::draw::Scene;
use crate::video::{Size, picture};

pub trait Film: Sync {
    /// Rows of blue, green, red and an unused byte. The same moment always gives the same picture.
    fn picture(&self, t: f64, size: Size) -> Vec<u8>;

    /// Fine grain hides bands in soft glows, but takes a lot of space in a video.
    fn has_grain(&self) -> bool {
        false
    }
}

impl<S: Scene + ?Sized> Film for S {
    fn picture(&self, t: f64, size: Size) -> Vec<u8> {
        picture(self, t, size)
    }
}

impl Film for Box<dyn Scene> {
    fn picture(&self, t: f64, size: Size) -> Vec<u8> {
        picture(&**self, t, size)
    }
}
