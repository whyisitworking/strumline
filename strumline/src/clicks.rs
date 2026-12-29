//! A copy of the song with a click on every strum, for checking by ear.
use crate::strums::Strum;

pub fn add_clicks(song: &mut [f32], rate: u32, channels: u16, strums: &[Strum]) {
    let ch = channels as usize;
    song.iter_mut().for_each(|s| *s = s.clamp(-1.0, 1.0) * 0.6);
    let long = rate as usize * 12 / 1000;
    for Strum(time, strength) in strums {
        let first = (time * rate as f64).round() as usize;
        for i in 0..long {
            let t = i as f32 / rate as f32;
            let click = (std::f32::consts::TAU * 1800.0 * t).cos() * (-t * 350.0).exp() * (0.1 + 0.3 * *strength as f32);
            for c in 0..ch {
                if let Some(s) = song.get_mut((first + i) * ch + c) {
                    *s += click;
                }
            }
        }
    }
}
