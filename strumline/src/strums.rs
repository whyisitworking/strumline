//! Finds every strum: when it starts, and how strong it is among its neighbours.
use crate::beat::Beat;
use crate::spectrum::{RATE, STEP, frame_rate, percentile, rise, spectrum};
use serde::{Deserialize, Serialize};

/// Time in seconds, and strength from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Strum(pub f64, pub f64);

/// The least that counts as a full-strength attack. A clear strum measures 1.5 to 2.
const SHARP: f32 = 1.1;

/// How far a strum has to rise above the middle value of the second around it.
const RISES: f32 = 1.4;

/// Frames of silence put in front of the sound.
const LEAD: usize = 10;

pub fn find_strums(samples: &[f32], beat: Option<Beat>) -> Vec<Strum> {
    if samples.iter().all(|s| s.abs() < 1e-4) {
        return Vec::new();
    }
    // A little silence in front lets a strum at the very start stand out.
    let lead = LEAD * STEP;
    let mut padded = vec![0.0; lead];
    padded.extend_from_slice(samples);
    let lead = lead as f64 / RATE as f64;
    let s = spectrum(&padded, 1024);
    let full = s.data.iter().copied().fold(0.0, f32::max);
    let body = rise(&s, 300.0, full, 200.0, 800.0, 1);
    let pick = rise(&s, 300.0, full, 1500.0, 5000.0, 1);
    // Measured against the song's own sharpest attacks, but never against mere ripples in soft music.
    let (b, p) = (percentile(&body, 99.0).max(0.6), percentile(&pick, 99.0).max(0.4));
    let attack: Vec<f32> = body.iter().zip(&pick).map(|(x, y)| x / b + y / p).collect();

    // Hiss between strums must not pass just because nothing louder is near.
    let least = SHARP.max(0.6 * percentile(&attack, 97.0));
    let found = match beat {
        Some(beat) => on_the_beat(&attack, Beat { offset: beat.offset + lead, ..beat }, least),
        None => peaks(&attack, 0.35, least),
    };
    ranked(&found, lead, samples.len() as f64 / RATE as f64)
}

/// Strength of the attack at a frame compared with the strongest within 2.5 seconds.
fn standing(attack: &[f32], i: usize, least: f32) -> f32 {
    // Hiss rises a little all the time; a strum rises well above what is usual around it.
    if attack[i] < RISES * percentile(&attack[i.saturating_sub(50)..(i + 50).min(attack.len())], 50.0) {
        return 0.0;
    }
    attack[i] / percentile(&attack[i.saturating_sub(250)..(i + 250).min(attack.len())], 97.0).max(least)
}

/// Looks for one attack near every quarter of a beat, then adds strong ones that fall between.
fn on_the_beat(attack: &[f32], beat: Beat, least: f32) -> Vec<(usize, f32)> {
    let fr = frame_rate();
    let quarter = 15.0 / beat.bpm;
    let mut found: Vec<(usize, f32)> = Vec::new();
    let first = beat.offset % (2.0 * quarter);
    for j in 0..(attack.len() as f64 / fr / quarter) as usize + 3 {
        let centre = first - 2.0 * quarter + j as f64 * quarter + 0.015;
        let (a, b) = (((centre - 0.05) * fr).ceil(), ((centre + 0.05) * fr) as usize);
        if a < 3.0 || b + 4 > attack.len() {
            continue;
        }
        let a = a as usize;
        let i = (a..=b).rev().max_by(|&x, &y| attack[x].total_cmp(&attack[y])).expect("the window is not empty");
        // It must be a real attack, not the edge of another one.
        if attack[i] < attack[i - 1] || attack[i] < attack[i + 1] || attack[i] < 0.12 {
            continue;
        }
        let v = standing(attack, i, least);
        if v >= if j % 2 == 0 { 0.22 } else { 0.55 } && found.last().is_none_or(|l| l.0 < i) {
            found.push((i, v));
        }
    }
    let between: Vec<_> = peaks(attack, 0.6, least)
        .into_iter()
        .filter(|(i, _)| {
            let next = found.partition_point(|f| f.0 < *i);
            let clear = |f: &(usize, f32)| f.0.abs_diff(*i) >= 7;
            found.get(next).is_none_or(clear) && (next == 0 || clear(&found[next - 1]))
        })
        .collect();
    found.extend(between);
    found.sort_by_key(|f| f.0);
    found
}

/// Attacks that stand out from everything within 70 milliseconds.
fn peaks(attack: &[f32], pass: f32, least: f32) -> Vec<(usize, f32)> {
    let mut found: Vec<(usize, f32)> = Vec::new();
    for i in 1..attack.len() {
        let near = &attack[i.saturating_sub(7)..(i + 8).min(attack.len())];
        if attack[i] >= 0.12 && near.iter().all(|v| *v <= attack[i]) && found.last().is_none_or(|l| i - l.0 >= 7) {
            let v = standing(attack, i, least);
            if v >= pass {
                found.push((i, v));
            }
        }
    }
    found
}

fn ranked(found: &[(usize, f32)], lead: f64, end: f64) -> Vec<Strum> {
    let round = |v: f64, to: f64| (v * to).round() / to;
    (0..found.len())
        .map(|i| {
            let near = &found[i.saturating_sub(24)..(i + 25).min(found.len())];
            let weaker = near.iter().filter(|f| f.1 < found[i].1).count();
            Strum(round((found[i].0 as f64 / frame_rate() - lead).max(0.0), 1000.0), round(weaker as f64 / near.len() as f64, 100.0))
        })
        .filter(|s| s.0 <= end)
        .collect()
}
