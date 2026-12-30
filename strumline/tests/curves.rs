use strumline::audio::{Part, decode};
use strumline::curves::*;

fn noise(n: usize, level: f32) -> Vec<f32> {
    let mut x = 12345u32;
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x as f32 / u32::MAX as f32 * 2.0 - 1.0) * level
        })
        .collect()
}

#[test]
fn energy_rises_smoothly_from_quiet_to_loud() {
    let mut x = noise(441_000, 0.02);
    x.extend(noise(441_000, 0.5));
    let e = energy(&x);
    assert!(e[50] < 0.2 && e[350] > 0.8, "{} {}", e[50], e[350]);
    assert!(e.windows(2).all(|w| (w[1] - w[0]).abs() <= 0.05));
}

#[test]
fn height_follows_a_rising_scale() {
    let mut phase = 0.0f32;
    let x: Vec<f32> = (0..441_000)
        .map(|i| {
            phase += 220.0 * 2f32.powf((i / 44_100) as f32 * 2.0 / 12.0) / 22_050.0;
            (1..5).map(|h| (phase * h as f32 * std::f32::consts::TAU).sin() / h as f32).sum::<f32>() * 0.2
        })
        .collect();
    let h = height(&x);
    assert!(h[20] < 0.3 && h[100] > h[20] && h[180] > 0.7, "{} {} {}", h[20], h[100], h[180]);
}

#[test]
fn silence_gives_plain_numbers() {
    let quiet = vec![0.0; 44_100];
    assert!(energy(&quiet).iter().chain(&height(&quiet)).all(|v| v.is_finite()));
}

#[test]
fn choruses_are_fuller_than_quiet_sections() {
    // The song is private. Without it there is nothing to check here.
    let song = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fractals3/track.mp3");
    if !song.exists() {
        eprintln!("Not checked: {} is missing", song.display());
        return;
    }
    let e = energy(&decode(&song, 22_050, 1, &Part::default()).unwrap());
    let notes: serde_json::Value = serde_json::from_str(include_str!("notes.json")).unwrap();
    let (mut full, mut quiet) = (vec![], vec![]);
    for s in notes["sec"].as_array().unwrap() {
        let part = &e[(s[1].as_f64().unwrap() * 10.0) as usize..(s[2].as_f64().unwrap() * 10.0) as usize];
        let mean = part.iter().sum::<f32>() / part.len() as f32;
        println!("{} {:.0}s {mean:.2}", s[0], s[1].as_f64().unwrap());
        match s[0].as_str().unwrap() {
            "chorus" => full.push(mean),
            "verse" => {}
            _ => quiet.push(mean),
        }
    }
    let least = full.iter().copied().fold(1.0, f32::min);
    assert!(quiet.iter().all(|q| *q < least), "{full:?} {quiet:?}");
}
