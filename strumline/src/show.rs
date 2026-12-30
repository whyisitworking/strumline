//! Several figures over the time of one video. Each is seen as much as the timeline says.
use crate::bright::{VALUES, half, light};
use crate::draw::Scene;
use crate::film::Film;
use crate::stage::{Actor, Role, Stage};
use crate::timeline::Timeline;
use crate::video::{Size, picture};

/// The figures on black.
pub struct OnBlack<'a> {
    pub timeline: &'a Timeline,
    /// Each with the number of its song.
    pub figures: Vec<(usize, &'a dyn Scene)>,
}

/// The figures in a scene that they light.
pub struct InScene<'a> {
    pub timeline: &'a Timeline,
    pub stage: &'a Stage,
    /// Each with the number of its song.
    pub actors: Vec<(usize, &'a Actor)>,
}

/// The songs that are seen at a moment: what stands for each, how much of it is seen, and how far into its song that is.
fn seen<'a, T: Copy>(timeline: &'a Timeline, songs: &'a [(usize, T)], t: f64) -> impl Iterator<Item = (T, f64, f64)> + 'a {
    songs.iter().filter_map(move |&(song, it)| {
        let strength = timeline.strength(song, t);
        (strength > 0.0).then(|| (it, strength, timeline.inside(song, t)))
    })
}

impl Film for OnBlack<'_> {
    fn picture(&self, t: f64, size: Size) -> Vec<u8> {
        let mut figures = seen(self.timeline, &self.figures, t);
        let Some((figure, mut under, inside)) = figures.next() else {
            return picture(&Dark, t, size);
        };
        let mut sum = picture(figure, inside, size);
        for (figure, over, inside) in figures {
            add(&mut sum, under, &picture(figure, inside, size), over);
            under = 1.0;
        }
        // A figure alone stays as it is, but one that is not fully seen still has to be made faint.
        if under < 1.0 {
            let black = vec![0; sum.len()];
            add(&mut sum, under, &black, 0.0);
        }
        sum
    }

    fn light(&self, t: f64, size: Size) -> Vec<u16> {
        let mut sum = vec![0f32; size.width as usize * size.height as usize * 4];
        for (figure, strength, inside) in seen(self.timeline, &self.figures, t) {
            for (sum, v) in sum.iter_mut().zip(light(figure, inside, size)) {
                *sum += strength as f32 * VALUES[v as usize].powf(2.2);
            }
        }
        sum.iter().map(|v| half(v.powf(1.0 / 2.2))).collect()
    }
}

impl InScene<'_> {
    fn roles(&self, t: f64) -> Vec<Role<'_>> {
        seen(self.timeline, &self.actors, t).map(|(actor, strength, inside)| Role { actor, inside, strength }).collect()
    }
}

impl Film for InScene<'_> {
    fn picture(&self, t: f64, size: Size) -> Vec<u8> {
        self.stage.with(&self.roles(t), t, size)
    }

    fn light(&self, t: f64, size: Size) -> Vec<u16> {
        self.stage.light_with(&self.roles(t), t, size)
    }

    fn has_grain(&self) -> bool {
        true
    }
}

struct Dark;

impl Scene for Dark {
    fn draw(&self, canvas: &skia_safe::Canvas, _: f64) {
        crate::draw::darkness(canvas);
    }
}

/// Puts into `sum` the light of both pictures, each times its strength. Light adds up, which numbers on the screen do not.
fn add(sum: &mut [u8], under: f64, other: &[u8], over: f64) {
    let light: [f64; 256] = std::array::from_fn(|v| (v as f64 / 255.0).powf(2.2));
    // What every pair of values gives.
    let both: Vec<u8> = (0..1 << 16)
        .map(|i| {
            let light = under * light[i >> 8] + over * light[i & 255];
            (light.min(1.0).powf(1.0 / 2.2) * 255.0).round() as u8
        })
        .collect();
    for (a, b) in sum.chunks_exact_mut(4).zip(other.chunks_exact(4)) {
        for c in 0..3 {
            a[c] = both[(a[c] as usize) << 8 | b[c] as usize];
        }
    }
}
