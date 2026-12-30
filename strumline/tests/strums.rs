mod common;
use common::*;
use strumline::audio::{Part, decode};
use strumline::beat::find_beat;
use strumline::strums::*;

fn found(samples: &[f32]) -> Vec<Strum> {
    find_strums(samples, find_beat(samples))
}
fn check(name: &str, times: &[f64], end: f64, least: f64, extra: usize) {
    let s = found(&plucks(times, end));
    let at: Vec<f64> = s.iter().map(|s| s.0).collect();
    let (hits, wrong) = compare(&at, times, 0.02);
    println!("{name}: {hits} of {}, {wrong} extra", times.len());
    assert!(hits as f64 >= least * times.len() as f64 && wrong <= extra, "{name}: {hits} of {}, {wrong} extra", times.len());
    assert!(s.iter().all(|s| (0.0..=1.0).contains(&s.1)));
}

#[test]
fn steady_strums_are_all_found_and_silence_is_left_alone() {
    let times: Vec<f64> = (0..160).map(|i| 3.0 + i as f64 * 0.3).collect();
    check("steady", &times, 54.0, 1.0, 0);
}

#[test]
fn triplets_are_found() {
    let times: Vec<f64> = (0..240).map(|i| 0.5 + i as f64 * 60.0 / 90.0 / 3.0).collect();
    check("triplets", &times, 55.0, 0.95, 6);
}

#[test]
fn a_drifting_tempo_is_followed() {
    let (mut t, mut times) = (0.5, vec![]);
    while t < 80.0 {
        times.push(t);
        t += 30.0 / (90.0 + 20.0 * t / 80.0);
    }
    check("drifting", &times, 81.0, 0.95, 6);
}

#[test]
fn soft_swells_are_not_strums() {
    // Three held notes whose loudness ripples slowly, with four real plucks on top.
    let real = [4.0, 9.0, 15.0, 22.0];
    let mut x = plucks(&real, 30.0);
    for (i, v) in x.iter_mut().enumerate() {
        let t = i as f64 / RATE;
        for (k, f) in [220.0, 277.2, 329.6].iter().enumerate() {
            let ripple = 1.0 + 0.4 * (t * (7.0 + 2.0 * k as f64)).sin();
            *v += (0.05 * ripple * (1..6).map(|h| (t * f * h as f64 * std::f64::consts::TAU).sin() / h as f64).sum::<f64>()) as f32;
        }
    }
    let at: Vec<f64> = found(&x).iter().map(|s| s.0).collect();
    let (hits, extra) = compare(&at, &real, 0.03);
    println!("swells: {hits} of 4, {extra} extra");
    assert!(hits == 4 && extra <= 3, "{hits} of 4, {extra} extra: {at:?}");
}

#[test]
fn silence_has_no_strums() {
    assert!(found(&vec![0.0; 220_500]).is_empty());
}

#[test]
fn the_test_song_matches_the_approved_timings() {
    // The song is private. Without it there is nothing to check here.
    let song = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fractals3/track.mp3");
    if !song.exists() {
        eprintln!("Not checked: {} is missing", song.display());
        return;
    }
    let samples = decode(&song, 22_050, 1, &Part::default()).unwrap();
    let notes: serde_json::Value = serde_json::from_str(include_str!("notes.json")).unwrap();
    let wanted: Vec<f64> = notes["strum"].as_array().unwrap().iter().map(|s| s[0].as_f64().unwrap()).collect();
    let beat = find_beat(&samples);
    println!("{beat:?}");
    let s = find_strums(&samples, beat);
    let at: Vec<f64> = s.iter().map(|s| s.0).collect();
    let (hits, extra) = compare(&at, &wanted, 0.02);
    println!("test song: {hits} of {}, {extra} extra", wanted.len());
    assert!(
        hits as f64 >= 0.95 * wanted.len() as f64 && extra as f64 <= 0.05 * wanted.len() as f64,
        "{hits} of {}, {extra} extra",
        wanted.len()
    );
}

#[test]
fn weak_swung_strums_are_kept() {
    let times: Vec<f64> = (0..200).map(|i| 0.5 + (i / 2) as f64 * 0.5 + if i % 2 == 1 { 1.0 / 3.0 } else { 0.0 }).collect();
    let x = plucks_at(&times, 51.5, |n| if n % 2 == 1 { 0.3 } else { 1.0 });
    let at: Vec<f64> = found(&x).iter().map(|s| s.0).collect();
    let (hits, extra) = compare(&at, &times, 0.02);
    println!("swung: {hits} of 200, {extra} extra");
    assert!(hits >= 190 && extra <= 6, "{hits} of 200, {extra} extra");
}

#[test]
fn hiss_is_not_strummed() {
    let times: Vec<f64> = (0..100).map(|i| 10.0 + i as f64 * 0.3).collect();
    let mut x = plucks(&times, 50.0);
    let mut seed = 7u32;
    for v in &mut x {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *v += (seed as f32 / u32::MAX as f32 - 0.5) * 0.022;
    }
    let at: Vec<f64> = found(&x).iter().map(|s| s.0).collect();
    let (hits, extra) = compare(&at, &times, 0.02);
    println!("hiss: {hits} of 100, {extra} extra");
    assert!(hits >= 98 && extra <= 4, "{hits} of 100, {extra} extra");
}

#[test]
fn a_strum_at_the_very_start_is_found() {
    for first in [0.0, 0.01, 0.03] {
        let at = found(&plucks(&[first, 1.0, 2.0], 4.0));
        assert!(at.len() == 3 && (at[0].0 - first).abs() < 0.02, "{first}: {at:?}");
    }
}

#[test]
fn free_time_is_not_called_steady() {
    let mut called = 0;
    for run in 0..20u32 {
        let (mut seed, mut t, mut times) = (run * 7919 + 1, 0.3, vec![]);
        while t < 25.0 + run as f64 {
            times.push(t);
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            t += 0.2 + 0.6 * seed as f64 / u32::MAX as f64;
        }
        called += find_beat(&plucks(&times, t + 0.5)).is_some() as usize;
    }
    println!("free time called steady: {called} of 20");
    assert!(called <= 3, "{called} of 20");
    let steady: Vec<f64> = (0..60).map(|i| 0.4 + i as f64 * 0.3).collect();
    assert!(find_beat(&plucks(&steady, 19.0)).is_some());
}
