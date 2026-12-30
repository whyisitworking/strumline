//! How loud the song is at every moment, for light that follows the sound itself.
use crate::spectrum::{frame_rate, percentile, spectrum};

/// Pitches heard separately, from low to high.
pub const PITCHES: usize = 96;
const LOWEST: f32 = 40.0;
const HIGHEST: f32 = 9000.0;

/// How hard the sound hits, and how loud each pitch is, both from 0 to 1 for every analysis frame.
pub fn hear(samples: &[f32]) -> (Vec<f32>, Vec<[f32; PITCHES]>) {
    let s = spectrum(samples, 1024);
    let band = |lo: f32, hi: f32| -> Vec<f32> {
        let bins = s.band(lo, hi);
        (0..s.frames()).map(|i| s.frame(i)[bins.clone()].iter().map(|v| v * v).sum::<f32>().sqrt()).collect()
    };
    // The bass drum counts most, then the body of guitars and voices, then snares and picks.
    let mut punch = vec![0.0; s.frames()];
    for (lo, hi, share) in [(30.0, 150.0, 0.5), (200.0, 2000.0, 0.3), (2500.0, 9000.0, 0.2)] {
        for (p, v) in punch.iter_mut().zip(above_the_floor(&band(lo, hi))) {
            *p += share * v;
        }
    }
    let full = percentile(&punch, 98.0).max(0.05);
    let punch = fall(punch.iter().map(|p| (p / full).min(1.0)), 0.13);

    let loud = percentile(&s.data, 99.9).max(1e-4);
    let mut pitches = vec![[0.0; PITCHES]; s.frames()];
    for k in 0..PITCHES {
        let edge = |k: usize| LOWEST * (HIGHEST / LOWEST).powf(k as f32 / PITCHES as f32) / s.hz;
        // Low pitches are closer together than the bins, so they are read in between.
        let middle = (edge(k) + edge(k + 1)) / 2.0;
        let (i, part) = (middle as usize, middle.fract());
        let bins = (edge(k).ceil() as usize)..(edge(k + 1).ceil() as usize);
        let level: Vec<f32> = (0..s.frames())
            .map(|f| {
                let v = s.frame(f);
                let v = if bins.len() > 1 {
                    v[bins.clone()].iter().copied().fold(0.0, f32::max)
                } else {
                    v[i] * (1.0 - part) + v[i + 1] * part
                };
                (1.0 + 200.0 * v / loud).ln()
            })
            .collect();
        // High pitches are always fainter, so each is measured against its own loudest moments.
        let (low, high) = (percentile(&level, 40.0), percentile(&level, 99.5));
        let shown = level.iter().map(|v| ((v - low) / (high - low).max(1.0)).clamp(0.0, 1.0).powf(1.6));
        for (p, v) in pitches.iter_mut().zip(fall(shown, 0.12)) {
            p[k] = v;
        }
    }
    (punch, pitches)
}

/// What rises above the sound that is always there, where 1 is among the strongest.
fn above_the_floor(level: &[f32]) -> Vec<f32> {
    let full = percentile(level, 99.0).max(1e-4);
    let near = (0.4 * frame_rate()) as usize;
    (0..level.len())
        .map(|i| {
            let floor = percentile(&level[i.saturating_sub(near)..(i + near).min(level.len())], 20.0);
            ((level[i] - floor) / full).clamp(0.0, 1.0)
        })
        .collect()
}

/// Rises at once and fades over about `seconds`.
fn fall(values: impl Iterator<Item = f32>, seconds: f64) -> Vec<f32> {
    let keep = (-1.0 / (seconds * frame_rate())).exp() as f32;
    values
        .scan(0.0f32, |last, v| {
            *last = v.max(*last * keep);
            Some(*last)
        })
        .collect()
}
