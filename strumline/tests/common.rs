#![allow(dead_code)]
use skia_safe::{AlphaType, Canvas, Color, Color4f, ColorType, Data, EncodedImageFormat, Image, ImageInfo, Paint, Rect};
use skia_safe::{image::CachingHint, images};
use std::path::{Path, PathBuf};
use std::process::Command;
use strumline::circles::Circles;
use strumline::curl::Curl;
use strumline::draw::{Page, Scene, ease, mix};
use strumline::fern::Fern;
use strumline::figure::Figure;
use strumline::look::Look;
use strumline::one_line::{Camera, OneLine};
use strumline::ring::Ring;
use strumline::spectrum::frame_rate;
use strumline::stage::gpu::Gpu;
use strumline::strums::Strum;
use strumline::timing::Timing;
use strumline::unfurl::Unfurl;
use strumline::video::{DRAFT, Size, picture};

pub const RATE: f64 = 22_050.0;
pub const FIGURES: [&str; 6] = ["unfurl", "curl", "fern", "circles", "ring", "one-line"];

/// The graphics chip. Some test machines have none, and then the test says so and ends. With NEEDS_GPU=1 it fails instead.
pub fn gpu() -> Option<Gpu> {
    match Gpu::new() {
        Ok(gpu) => Some(gpu),
        Err(why) if std::env::var("NEEDS_GPU").is_ok_and(|v| v == "1") => panic!("{why:#}"),
        Err(why) => {
            eprintln!("Not checked: {why:#}");
            None
        }
    }
}

/// A fresh folder that belongs to one test.
pub fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The names of everything in a folder, in order.
pub fn names(dir: &Path) -> Vec<String> {
    let mut all: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    all.sort();
    all
}

/// Runs a program that has to work, and gives what it printed.
pub fn run(command: &mut Command) -> Vec<u8> {
    let out = command.output().unwrap_or_else(|e| panic!("{command:?}: {e}"));
    assert!(out.status.success(), "{command:?}: {}", String::from_utf8_lossy(&out.stderr));
    out.stdout
}

/// What ffprobe says about the pictures of a video.
pub fn probe(video: &Path, entries: &str) -> String {
    let mut ffprobe = Command::new("ffprobe");
    ffprobe.args(["-v", "error", "-select_streams", "v", "-show_entries", entries, "-of", "csv=p=0"]).arg(video);
    String::from_utf8(run(&mut ffprobe)).unwrap()
}

/// Runs the tool in a folder. Gives whether it worked, what it printed and what it complained of.
pub fn tool(dir: &Path, args: &[&str]) -> (bool, String, String) {
    // What is kept between runs goes where the tests are, and not to the user's own.
    let caches = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("caches");
    let mut strumline = Command::new(env!("CARGO_BIN_EXE_strumline"));
    let out = strumline.current_dir(dir).args(args).env("XDG_CACHE_HOME", caches).output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap().trim().to_owned();
    (out.status.success(), text(out.stdout), text(out.stderr))
}

/// Runs the tool, which has to work, and gives what it printed.
pub fn good(dir: &Path, args: &[&str]) -> String {
    let (worked, said, why) = tool(dir, args);
    assert!(worked, "{args:?}: {why}\n{said}");
    said
}

/// A sound file with nothing added at its start, so that moments stay where they are.
pub fn wav(file: &Path, samples: &[f32]) {
    let data: Vec<u8> = samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
    let rate = RATE as u32;
    let mut all = b"RIFF".to_vec();
    all.extend((36 + data.len() as u32).to_le_bytes());
    all.extend(b"WAVEfmt ");
    all.extend([16u32.to_le_bytes(), [1, 0, 1, 0], rate.to_le_bytes(), (rate * 2).to_le_bytes(), [2, 0, 16, 0]].concat());
    all.extend(b"data");
    all.extend((data.len() as u32).to_le_bytes());
    all.extend(data);
    std::fs::write(file, all).unwrap();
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

/// A figure as the program makes it from the timings of a song.
pub fn figure(name: &str, song: &Timing, look: impl Into<Look>) -> Box<dyn Scene> {
    glowing(name, song, look, 1.0)
}

/// The same, with its answer to the strums this many times as bright.
pub fn glowing(name: &str, song: &Timing, look: impl Into<Look>, glow: f64) -> Box<dyn Scene> {
    match name {
        "unfurl" => Box::new(Unfurl::from_timing(song, look).glowing(glow)),
        "curl" => Box::new(Curl::from_timing(song, look).glowing(glow)),
        "fern" => Box::new(Fern::from_timing(song, look).glowing(glow)),
        "circles" => Box::new(Circles::from_timing(song, look).glowing(glow)),
        "ring" => Box::new(Ring::from_timing(song, look).glowing(glow)),
        "one-line" => Box::new(OneLine::from_timing(song, look).unwrap().glowing(glow)),
        other => panic!("there is no figure called {other}"),
    }
}

/// A white rectangle on black, in the units of the figures, between two moments of its own song.
pub struct Block {
    pub place: Rect,
    pub from: f64,
    pub until: f64,
}

impl Block {
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Block {
        Block { place: Rect::from_ltrb(left, top, right, bottom), from: -1e9, until: 1e9 }
    }
}

impl Scene for Block {
    fn draw(&self, canvas: &Canvas, t: f64) {
        canvas.clear(Color::BLACK);
        if t >= self.from - 1e-6 && t < self.until - 1e-6 {
            canvas.draw_rect(self.place, &Paint::new(Color4f::new(1.0, 1.0, 1.0, 1.0), None));
        }
    }
}

/// How bright a picture is on average. Every fourth byte is not a colour.
pub fn average(picture: &[u8]) -> f64 {
    picture.chunks_exact(4).flat_map(|p| &p[..3]).map(|v| *v as f64).sum::<f64>() / (picture.len() * 3 / 4) as f64
}

/// How much two pictures differ on average.
pub fn difference(a: &[u8], b: &[u8]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / (a.len() * 3 / 4) as f64
}

pub fn save_png(pixels: &[u8], size: Size, file: &Path) {
    let info = ImageInfo::new((size.width, size.height), ColorType::BGRA8888, AlphaType::Premul, None);
    let image = images::raster_from_data(&info, Data::new_copy(pixels), size.width as usize * 4).unwrap();
    std::fs::write(file, image.encode(None, EncodedImageFormat::PNG, None).unwrap().as_bytes()).unwrap();
}

/// Compares eight moments with pictures of the approved look, which this tool drew itself from the same timings on 30 December 2026.
pub fn same_as_sketch(figure: &str) {
    same_as(&*approved(figure), &format!("sketches/{figure}"), &["3", "20", "45", "80", "110", "150", "168", "178.5"], DRAFT);
}

/// Compares moments with the pictures `tests/<name>-<moment>.png`. What it draws itself is saved in the test folder.
pub fn same_as(scene: &dyn Scene, name: &str, moments: &[&str], size: Size) {
    let dir = folder(&name.replace('/', "-"));
    let (w, h) = (size.width as usize, size.height as usize);
    let info = ImageInfo::new((size.width, size.height), ColorType::BGRA8888, AlphaType::Premul, None);
    let (mut worst, mut squares) = (0.0f64, 0);
    for t in moments {
        let ours = picture(scene, t.parse().unwrap(), size);
        save_png(&ours, size, &dir.join(format!("{t}.png")));
        let file = format!("{}/tests/{name}-{t}.png", env!("CARGO_MANIFEST_DIR"));
        let image = Image::from_encoded(Data::new_copy(&std::fs::read(file).unwrap())).unwrap();
        let mut theirs = vec![0; ours.len()];
        assert_eq!((image.width(), image.height()), (size.width, size.height), "{name}");
        assert!(image.read_pixels(&info, &mut theirs, w * 4, (0, 0), CachingHint::Disallow));
        let difference = difference(&ours, &theirs);
        println!("{name} at {t} s: difference {difference:.4}");
        worst = worst.max(difference);
        // Small things such as a ring or a glow vanish in the average, so every little square has to match too.
        for y in (0..h).step_by(30) {
            for x in (0..w).step_by(30) {
                let at = |r: usize, c: usize| ((y + r) * w + x + c) * 4;
                let sum: i32 = (0..30)
                    .flat_map(|r| (0..30).map(move |c| (r, c)))
                    .map(|(r, c)| (0..3).map(|n| (ours[at(r, c) + n] as i32 - theirs[at(r, c) + n] as i32).abs()).sum::<i32>())
                    .sum();
                squares += (sum >= 2700) as usize;
            }
        }
    }
    println!("{name}: {squares} small squares differ");
    assert!(worst < 0.25 && squares == 0, "{worst} {squares}");
}

pub struct Song {
    pub strums: Vec<Strum>,
    /// Name, start and end of each part of the song.
    pub parts: Vec<(String, f64, f64)>,
    /// When each note of the melody starts, and how high it is.
    melody: Vec<(f64, f64)>,
    lowest: f64,
    highest: f64,
    bar: f64,
    end: f64,
}

/// The approved timings.
pub fn approved_song() -> Song {
    let notes: serde_json::Value = serde_json::from_str(include_str!("notes.json")).unwrap();
    let number = |v: &serde_json::Value| v.as_f64().unwrap();
    let list = |key: &str| notes[key].as_array().unwrap().clone();
    Song {
        strums: list("strum").iter().map(|s| Strum(number(&s[0]), number(&s[1]))).collect(),
        parts: list("sec").iter().map(|s| (s[0].as_str().unwrap().into(), number(&s[1]), number(&s[2]))).collect(),
        melody: list("mel").iter().map(|m| (number(&m[0]), number(&m[1]))).collect(),
        lowest: number(&notes["lo"]),
        highest: number(&notes["hi"]),
        bar: number(&notes["bar"]),
        end: number(&notes["end"]),
    }
}

/// The figures as they were approved, each with the same song.
pub fn approved(figure: &str) -> Box<dyn Scene> {
    approved_on(figure, Page::TALL)
}

pub fn approved_on(figure: &str, page: Page) -> Box<dyn Scene> {
    let Song { strums, parts, end, bar, .. } = approved_song();
    match figure {
        "unfurl" => Box::new(approved_unfurl(&strums, parts, end).on(page)),
        "curl" => Box::new(approved_curl(&strums, parts, end).on(page)),
        "fern" => Box::new(Fern::new(&strums, end, 0.0).on(page)),
        "circles" => Box::new(Circles::new(&strums, end, bar * 6.0, 0.0).on(page)),
        "ring" => Box::new(approved_ring(strums, end).on(page)),
        "one-line" => Box::new(approved_line().on(page)),
        other => panic!("there is no figure called {other}"),
    }
}

fn approved_unfurl(strums: &[Strum], parts: Vec<(String, f64, f64)>, end: f64) -> Unfurl {
    let open = move |t: f64| {
        let (mut sum, mut weight) = (0.0, 0.0);
        for k in -6..=6 {
            let u = (t + k as f64 * 0.6).clamp(0.0, end - 0.01);
            let part = parts.iter().find(|p| u < p.2).or(parts.last()).unwrap();
            let level = match part.0.as_str() {
                "verse" => 0.4,
                "chorus" => 1.0,
                "break" => 0.2,
                _ => 0.05,
            };
            let g = (-((k * k) as f64) / 14.0).exp();
            sum += level * g;
            weight += g;
        }
        sum / weight
    };
    Unfurl::new(strums, end, Box::new(open), 0.0)
}

fn approved_curl(strums: &[Strum], parts: Vec<(String, f64, f64)>, end: f64) -> Curl {
    let e: Vec<f64> = parts.iter().map(|p| p.1).collect();
    let keys = [
        (0.0, 3.0),
        (e[1], 24.0),
        (e[2] - 3.0, 52.0),
        (e[2] + 7.0, 88.0),
        (e[3] - 2.0, 97.0),
        (e[3] + 8.0, 64.0),
        (e[4] - 2.0, 58.0),
        (e[4] + 8.0, 91.0),
        (e[5] - 2.0, 99.0),
        (e[5] + 12.0, 36.0),
        (e[6] - 14.0, 12.0),
        (e[6] - 1.0, 50.0),
        (e[6] + 9.0, 90.0),
        (e[7] + 2.0, 97.0),
        (end - 0.5, 4.0),
    ];
    let angle = move |t: f64| match keys.iter().position(|k| t < k.0) {
        Some(i) => mix(keys[i - 1].1, keys[i].1, ease((t - keys[i - 1].0) / (keys[i].0 - keys[i - 1].0))),
        None => 4.0,
    };
    Curl::new(strums, end, Box::new(angle), 0.0)
}

fn approved_ring(strums: Vec<Strum>, end: f64) -> Ring {
    let mut song = timing(strums, end);
    // Waves of loudness that run around the ring.
    let frames = (end * frame_rate()) as usize;
    song.pitches = (0..frames).map(|i| std::array::from_fn(|k| 0.5 + 0.5 * (k as f32 * 0.3 + i as f32 * 0.02).sin())).collect();
    Ring::from_timing(&song, 0.0)
}

/// The song and camera of the approved sketch.
fn approved_line() -> OneLine {
    let Song { strums, melody, lowest, highest, end, .. } = approved_song();
    let note = |i: i64| ((melody[i.clamp(0, melody.len() as i64 - 1) as usize].1 - lowest) / (highest - lowest)).clamp(0.0, 1.0);
    let heights: Vec<f64> = strums
        .iter()
        .map(|&Strum(t, _)| {
            let i = (melody.partition_point(|m| m.0 <= t) as i64 - 1).clamp(0, melody.len() as i64 - 2);
            (note(i - 1) + 2.0 * note(i) + 2.0 * note(i + 1) + note(i + 2)) / 6.0
        })
        .collect();
    let camera = Camera { first: 66.0, zoom_for: 135.0, out_from: end - 22.0, out_for: 17.0, last: 7.7 };
    OneLine::new(&strums, &heights, end, &Figure::new(1, 6), camera, 0.0)
}
