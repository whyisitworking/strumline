//! Two slow curves, ten values a second from 0 to 1.
use crate::spectrum::{RATE, Spectrum, frame_rate, percentile, spectrum};

pub const PER_SECOND: f64 = 10.0;

/// How full the music is, compared with the rest of the same song.
pub fn energy(samples: &[f32]) -> Vec<f32> {
    let s = spectrum(samples, 1024);
    let bright = s.band(3000.0, 9000.0);
    let level = |power: f32| 10.0 * power.log10();
    let (mut loud, mut high) = (Vec::new(), Vec::new());
    for_each_step(samples, &s, |frames| {
        let (mut all, mut top) = (0.0, 0.0);
        for i in frames.clone() {
            all += s.frame(i).iter().map(|a| a * a).sum::<f32>();
            top += s.frame(i)[bright.clone()].iter().map(|a| a * a).sum::<f32>();
        }
        loud.push(all / frames.len() as f32);
        high.push(top / frames.len() as f32);
    });
    // Anything 50 dB below the loudest moment counts as silence.
    let floor = |v: &[f32]| v.iter().copied().fold(0.0, f32::max) * 1e-5 + 1e-12;
    let (quiet, dull) = (floor(&loud), floor(&high));
    let mixed: Vec<f32> =
        loud.iter().zip(&high).map(|(l, h)| level(l.max(quiet)) + 0.5 * level(h.max(dull))).collect();
    spread(&smooth(&mixed, &vec![1.0; mixed.len()], 2.3), 6.0)
}

/// How high the strongest notes sit.
pub fn height(samples: &[f32]) -> Vec<f32> {
    let s = spectrum(samples, 4096);
    let notes: Vec<(f32, f32)> =
        (0..67).map(|k| 50.0 + 0.5 * k as f32).map(|m| (m, 440.0 * 2f32.powf((m - 69.0) / 12.0) / s.hz)).collect();
    let (mut pitch, mut weight) = (Vec::new(), Vec::new());
    for_each_step(samples, &s, |frames| {
        let frame = s.frame(frames.start + frames.len() / 2);
        let at = |x: f32| {
            let i = x as usize;
            if i + 1 < frame.len() { frame[i] + (frame[i + 1] - frame[i]) * x.fract() } else { 0.0 }
        };
        let voice = |b: f32| (1..=5).map(|h| 0.7f32.powi(h - 1) * at(b * h as f32).sqrt()).sum::<f32>();
        let best = notes.iter().map(|&(m, b)| (m, voice(b))).fold((62.0, 0.0), |a, c| if c.1 > a.1 { c } else { a });
        pitch.push(best.0);
        weight.push(best.1 + 1e-6);
    });
    spread(&smooth(&pitch, &weight, 0.4), 5.0)
}

fn for_each_step(samples: &[f32], s: &Spectrum, mut f: impl FnMut(std::ops::Range<usize>)) {
    let steps = (samples.len() as f64 / RATE as f64 * PER_SECOND).ceil() as usize + 1;
    for k in 0..steps {
        let at = |k: usize| (k as f64 / PER_SECOND * frame_rate()) as usize;
        let start = at(k).min(s.frames() - 1);
        f(start..at(k + 1).clamp(start + 1, s.frames()));
    }
}

fn smooth(values: &[f32], weights: &[f32], seconds: f64) -> Vec<f32> {
    let sigma = seconds * PER_SECOND;
    let reach = (3.0 * sigma) as usize;
    (0..values.len())
        .map(|i| {
            let (mut sum, mut total) = (0.0, 0.0);
            for j in i.saturating_sub(reach)..(i + reach + 1).min(values.len()) {
                let w = weights[j] as f64 * (-0.5 * ((j as f64 - i as f64) / sigma).powi(2)).exp();
                sum += w * values[j] as f64;
                total += w;
            }
            (sum / total) as f32
        })
        .collect()
}

/// Scales to 0..1 between the low and high ends. A curve that barely moves stays near the middle.
fn spread(values: &[f32], least: f32) -> Vec<f32> {
    let (low, high) = (percentile(values, 5.0), percentile(values, 95.0));
    let range = (high - low).max(least);
    let bottom = (low + high - range) / 2.0;
    values.iter().map(|v| (((v - bottom) / range).clamp(0.0, 1.0) * 1000.0).round() / 1000.0).collect()
}
