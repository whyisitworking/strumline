//! Finds one steady beat, when the song has one.
use crate::spectrum::{frame_rate, percentile, rise, spectrum};
use realfft::num_complex::Complex64;
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub struct Beat {
    pub bpm: f64,
    /// Time of a half beat, in seconds; the others follow every half beat.
    pub offset: f64,
}

/// How much of the sound has to pull towards one beat. Free playing reaches 0.2 by chance; steady songs start near 0.34.
const STEADY: f64 = 0.25;

pub fn find_beat(samples: &[f32]) -> Option<Beat> {
    let fine = spectrum(samples, 1024);
    let full = percentile(&fine.data, 99.9);
    let deep = spectrum(samples, 2048);
    let deep_full = percentile(&deep.data, 99.9);
    if full <= 0.0 || deep_full <= 0.0 {
        return None;
    }
    let guess = guess_tempo(&rise(&fine, 100.0, full, 30.0, 9000.0, 0))?;
    let kick = scaled(rise(&deep, 60.0, deep_full, 35.0, 110.0, 0));
    let clap = scaled(rise(&fine, 100.0, full, 2000.0, 8000.0, 0));
    let mut hits: Vec<f64> = kick.iter().zip(&clap).map(|(a, b)| a.max(*b) as f64).collect();
    let mean = hits.iter().sum::<f64>() / hits.len() as f64;
    hits.iter_mut().for_each(|h| *h -= mean);

    // Try every tempo near the guess and keep the one the hits agree with most.
    let (mut best, mut bpm) = (Complex64::default(), guess);
    for i in 0..300 {
        let tempo = guess * (0.985 + 0.0001 * i as f64);
        let sum = pull(&hits, 0, tempo);
        if sum.norm() > best.norm() {
            (best, bpm) = (sum, tempo);
        }
    }
    steady(&hits, bpm, best).then(|| {
        let half = 30.0 / bpm;
        Beat { bpm, offset: (-best.arg() / TAU * half).rem_euclid(half) }
    })
}

fn scaled(mut curve: Vec<f32>) -> Vec<f32> {
    let top = percentile(&curve, 99.0) + 1e-9;
    curve.iter_mut().for_each(|v| *v /= top);
    curve
}

/// How strongly hits gather at one point of the half beat, and which point (the angle).
fn pull(hits: &[f64], first: usize, bpm: f64) -> Complex64 {
    let turn = -TAU / (30.0 / bpm) / frame_rate();
    hits.iter().enumerate().map(|(i, &h)| Complex64::from_polar(h, turn * (first + i) as f64)).sum()
}

/// A beat that wanders between stretches of 20 seconds, or a third of a short part, is not one steady beat.
fn steady(hits: &[f64], bpm: f64, whole: Complex64) -> bool {
    let long = ((20.0 * frame_rate()) as usize).min(hits.len() / 3);
    let half = 30.0 / bpm;
    let off: Vec<f32> = hits
        .chunks(long)
        .enumerate()
        .filter(|(_, c)| c.len() > long / 2 && c.iter().any(|h| *h > 0.2))
        .map(|(k, c)| ((pull(c, k * long, bpm) * whole.conj()).arg() / TAU * half).abs() as f32)
        .collect();
    let agreement = whole.norm() / hits.iter().map(|h| h.abs()).sum::<f64>().max(1e-9);
    off.len() >= 3 && agreement > STEADY && percentile(&off, 75.0) < 0.035
}

/// The likeliest tempo between 70 and 150 beats a minute.
fn guess_tempo(onsets: &[f32]) -> Option<f64> {
    if onsets.len() < 400 {
        return None;
    }
    let mut o: Vec<f64> = (0..onsets.len())
        .map(|i| {
            let near = &onsets[i.saturating_sub(40)..(i + 40).min(onsets.len())];
            (onsets[i] as f64 - near.iter().map(|&v| v as f64).sum::<f64>() / 80.0).max(0.0)
        })
        .collect();
    let mean = o.iter().sum::<f64>() / o.len() as f64;
    o.iter_mut().for_each(|v| *v -= mean);
    let again: Vec<f64> = (0..400).map(|lag| o[lag..].iter().zip(&o).map(|(a, b)| a * b).sum()).collect();
    if again[0] <= 0.0 {
        return None;
    }
    let score = |bpm: f64| {
        let beat = 60.0 / bpm * frame_rate();
        let sum: f64 = [1.0, 2.0, 4.0f64]
            .iter()
            .map(|k| {
                let at = (beat * k).min(398.999);
                let i = at as usize;
                (again[i] + (again[i + 1] - again[i]) * at.fract()) / k.sqrt()
            })
            .sum();
        sum * (-0.5 * ((bpm / 100.0).log2() / 0.6).powi(2)).exp()
    };
    (0..800).map(|i| 70.0 + 0.1 * i as f64).max_by(|a, b| score(*a).total_cmp(&score(*b)))
}
