#![allow(dead_code)]
use skia_safe::{AlphaType, ColorType, Data, EncodedImageFormat, Image, ImageInfo, image::CachingHint, images};
use std::path::PathBuf;
use strumline::draw::Scene;
use strumline::strums::Strum;
use strumline::timing::Timing;
use strumline::video::{DRAFT, picture};
pub const RATE: f64 = 22_050.0;

/// A fresh folder that belongs to one test.
pub fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Plucked strings at the given times.
pub fn plucks(times: &[f64], end: f64) -> Vec<f32> {
    plucks_at(times, end, |_| 1.0)
}

/// Plucked strings, each with its own loudness.
pub fn plucks_at(times: &[f64], end: f64, level: impl Fn(usize) -> f64) -> Vec<f32> {
    let mut out = vec![0.0f32; (end * RATE) as usize];
    for (n, &t) in times.iter().enumerate() {
        let first = (t * RATE) as usize;
        let root = [196.0, 220.0, 261.6, 293.7][n / 4 % 4];
        for i in 0..(0.6 * RATE) as usize {
            let s = i as f64 / RATE;
            let tone: f64 =
                (1..14).map(|h| (s * root * h as f64 * std::f64::consts::TAU).sin() * (-s * (4.0 + 2.0 * h as f64)).exp() / h as f64).sum();
            if let Some(x) = out.get_mut(first + i) {
                *x += (0.2 * level(n) * tone) as f32;
            }
        }
    }
    out
}

/// How many of `wanted` were found within `near` seconds, and how many finds match nothing.
pub fn compare(found: &[f64], wanted: &[f64], near: f64) -> (usize, usize) {
    let mut left = found.to_vec();
    let mut hits = 0;
    for w in wanted {
        if let Some(k) = (0..left.len()).min_by(|&a, &b| (left[a] - w).abs().total_cmp(&(left[b] - w).abs()))
            && (left[k] - w).abs() <= near
        {
            left.remove(k);
            hits += 1;
        }
    }
    (hits, left.len())
}

/// Strums of mixed strength.
pub fn strums(times: impl IntoIterator<Item = f64>) -> Vec<Strum> {
    times.into_iter().enumerate().map(|(i, t)| Strum(t, [0.9, 0.2, 0.6, 0.35][i % 4])).collect()
}

pub fn timing(strums: Vec<Strum>, end: f64) -> Timing {
    let n = (end * 10.0) as usize + 1;
    Timing {
        song: String::new(),
        from: 0.0,
        to: None,
        strums_from: None,
        end,
        bpm: None,
        strums,
        energy: vec![0.5; n],
        height: vec![0.5; n],
        punch: vec![],
        pitches: vec![],
    }
}

pub fn save_png(pixels: &[u8], file: &std::path::Path) {
    let info = ImageInfo::new((DRAFT.width, DRAFT.height), ColorType::BGRA8888, AlphaType::Premul, None);
    let image = images::raster_from_data(&info, Data::new_copy(pixels), DRAFT.width as usize * 4).unwrap();
    std::fs::write(file, image.encode(None, EncodedImageFormat::PNG, None).unwrap().as_bytes()).unwrap();
}

/// Compares eight moments with pictures of the approved look, which this tool drew itself from the same timings on 30 December 2026.
/// `changed` little squares, of 4608, may differ where a visual was improved on purpose.
pub fn same_as_sketch(scene: &dyn Scene, name: &str, changed: usize) {
    let dir = folder(name);
    let info = ImageInfo::new((DRAFT.width, DRAFT.height), ColorType::BGRA8888, AlphaType::Premul, None);
    let (mut worst, mut squares) = (0.0f64, 0);
    for t in ["3", "20", "45", "80", "110", "150", "168", "178.5"] {
        let ours = picture(scene, t.parse().unwrap(), DRAFT);
        save_png(&ours, &dir.join(format!("{t}.png")));
        let file = format!("{}/tests/sketches/{name}-{t}.png", env!("CARGO_MANIFEST_DIR"));
        let image = Image::from_encoded(Data::new_copy(&std::fs::read(file).unwrap())).unwrap();
        let mut theirs = vec![0; ours.len()];
        assert!(image.read_pixels(&info, &mut theirs, DRAFT.width as usize * 4, (0, 0), CachingHint::Disallow));
        let sum: f64 = ours.iter().zip(&theirs).map(|(a, b)| a.abs_diff(*b) as f64).sum();
        let difference = sum / (ours.len() * 3 / 4) as f64;
        println!("sketch {name} at {t} s: difference {difference:.4}");
        worst = worst.max(difference);
        // Small things such as a ring or a glow vanish in the average, so every little square has to match too.
        for y in (0..960).step_by(30) {
            for x in (0..540).step_by(30) {
                let at = |r: usize, c: usize| ((y + r) * 540 + x + c) * 4;
                let sum: i32 = (0..30)
                    .flat_map(|r| (0..30).map(move |c| (r, c)))
                    .map(|(r, c)| (0..3).map(|n| (ours[at(r, c) + n] as i32 - theirs[at(r, c) + n] as i32).abs()).sum::<i32>())
                    .sum();
                squares += (sum >= 2700) as usize;
            }
        }
    }
    println!("sketch {name}: {squares} small squares differ");
    assert!(worst < 0.25 && squares <= changed, "{worst} {squares}");
}
