//! Several figures over the time of one video. Each is seen as much as the timeline says.
use crate::bright::{VALUES, half, light};
use crate::draw::Scene;
use crate::film::Film;
use crate::stage::{Actor, Role, Stage};
use crate::timeline::Timeline;
use crate::video::{Size, picture};
use anyhow::Result;

/// How much of the light is gone in the middle of a change between two scenes.
pub const DARKER: f64 = 0.8;

/// The figures on black.
pub struct OnBlack<'a> {
    pub timeline: &'a Timeline,
    /// Each with the number of its song.
    pub figures: Vec<(usize, &'a dyn Scene)>,
}

/// The figures in the scenes that they light. Those in the same scene light it together. Where the scene changes, both scenes are
/// drawn whole with their figures, and one fades into the other. The picture gets darker while they mix.
pub struct InScenes<'a> {
    pub timeline: &'a Timeline,
    /// Each scene once, with its figures. Each of those comes with the number of its song.
    pub scenes: Vec<(&'a Stage, Vec<(usize, &'a Actor)>)>,
}

/// A scene at a moment, with the figures in it, and how much of the scene is seen.
type Seen<'a> = (&'a Stage, Vec<Role<'a>>, f64);

/// The songs that are seen at a moment: what stands for each, how much of it is seen, and how far into its song that is.
fn seen<'a, T: Copy>(timeline: &'a Timeline, songs: &'a [(usize, T)], t: f64) -> impl Iterator<Item = (T, f64, f64)> + 'a {
    songs.iter().filter_map(move |&(song, it)| {
        let strength = timeline.strength(song, t);
        (strength > 0.0).then(|| (it, strength, timeline.inside(song, t)))
    })
}

impl Film for OnBlack<'_> {
    fn picture(&self, t: f64, size: Size) -> Result<Vec<u8>> {
        let mut figures = seen(self.timeline, &self.figures, t);
        let Some((figure, mut under, inside)) = figures.next() else {
            return Ok([0, 0, 0, 255].repeat(size.width as usize * size.height as usize));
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
        Ok(sum)
    }

    fn light(&self, t: f64, size: Size) -> Result<Vec<u16>> {
        let mut sum = vec![0f32; size.width as usize * size.height as usize * 4];
        for (figure, strength, inside) in seen(self.timeline, &self.figures, t) {
            add_light(&mut sum, &light(figure, inside, size), strength);
        }
        Ok(on_screen(&sum))
    }
}

impl InScenes<'_> {
    fn seen(&self, t: f64) -> Vec<Seen<'_>> {
        let share = |actors: &[(usize, &Actor)]| actors.iter().map(|(song, _)| self.timeline.strength(*song, t)).sum::<f64>();
        let changes = self.scenes.iter().filter(|(_, actors)| share(actors) > 0.0).count() > 1;
        let mut scenes = Vec::new();
        for (stage, actors) in &self.scenes {
            let role = |&(song, actor): &(usize, _)| {
                let strength = self.timeline.strength(song, t);
                // Where the scene changes, a figure fades with its whole scene.
                let own = if changes { 1.0 } else { strength };
                (strength > 0.0).then(|| Role { actor, inside: self.timeline.inside(song, t), strength: own })
            };
            let roles: Vec<Role> = actors.iter().filter_map(role).collect();
            if self.scenes.len() == 1 || !roles.is_empty() {
                let share = share(actors);
                // The shares of both scenes are 1 together, so the light left is the same for both.
                let left = 1.0 - DARKER * 4.0 * share * (1.0 - share);
                scenes.push((*stage, roles, if changes { share * left } else { 1.0 }));
            }
        }
        scenes
    }
}

impl Film for InScenes<'_> {
    fn picture(&self, t: f64, size: Size) -> Result<Vec<u8>> {
        let mut scenes = self.seen(t).into_iter();
        let (stage, roles, mut under) = scenes.next().expect("a scene is seen at every moment");
        let mut sum = stage.with(&roles, t, size)?;
        for (stage, roles, over) in scenes {
            add(&mut sum, under, &stage.with(&roles, t, size)?, over);
            under = 1.0;
        }
        Ok(sum)
    }

    fn light(&self, t: f64, size: Size) -> Result<Vec<u16>> {
        let scenes = self.seen(t);
        if let [(stage, roles, _)] = &scenes[..] {
            return stage.light_with(roles, t, size);
        }
        let mut sum = vec![0f32; size.width as usize * size.height as usize * 4];
        for (stage, roles, share) in &scenes {
            add_light(&mut sum, &stage.light_with(roles, t, size)?, *share);
        }
        Ok(on_screen(&sum))
    }

    fn has_grain(&self) -> bool {
        true
    }
}

/// Adds the light of a picture that `Film::light` gave, times its strength.
fn add_light(sum: &mut [f32], light: &[u16], strength: f64) {
    for (sum, v) in sum.iter_mut().zip(light) {
        *sum += strength as f32 * VALUES[*v as usize].powf(2.2);
    }
}

/// The same light with values as on the screen, as `Film::light` gives it.
fn on_screen(sum: &[f32]) -> Vec<u16> {
    sum.iter().map(|v| half(v.powf(1.0 / 2.2))).collect()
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
