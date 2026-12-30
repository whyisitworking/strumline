//! In a playlist a figure is also seen before its song starts and after it ends. There it rests.
mod common;
use common::{strums, timing};
use strumline::circles::Circles;
use strumline::curl::Curl;
use strumline::draw::{Pulse, Scene};
use strumline::fern::Fern;
use strumline::one_line::OneLine;
use strumline::ring::Ring;
use strumline::spectrum::frame_rate;
use strumline::timing::Timing;
use strumline::unfurl::Unfurl;
use strumline::video::{DRAFT, picture};

/// The last strum falls just before the end.
const END: f64 = 19.82;
const FRAME: f64 = 1.0 / 60.0;
const NAMES: [&str; 6] = ["unfurl", "curl", "fern", "circles", "ring", "one line"];

/// Strums from the very first moment to the very last.
fn times() -> impl Iterator<Item = f64> {
    (0..100).map(|i| i as f64 * 0.2)
}

/// Loud from its first moment to its last, at every pitch or at none. The sound hits with every strum, or holds steady.
fn song(pitch: f32, steady: bool) -> Timing {
    let mut song = timing(strums(times()), END);
    let frames = (END * frame_rate()) as usize + 1;
    let hit = |t: f64| (-(t - times().take_while(|s| *s <= t).last().unwrap_or(0.0)) / 0.13).exp() as f32;
    song.punch = (0..frames).map(|i| if steady { 1.0 } else { hit(i as f64 / frame_rate()) }).collect();
    song.pitches = vec![[pitch; 96]; frames];
    song
}

fn figure(name: &str, song: &Timing) -> Box<dyn Scene> {
    match name {
        "unfurl" => Box::new(Unfurl::from_timing(song, 0.0)),
        "curl" => Box::new(Curl::from_timing(song, 0.0)),
        "fern" => Box::new(Fern::from_timing(song, 0.0)),
        "circles" => Box::new(Circles::from_timing(song, 0.0)),
        "ring" => Box::new(Ring::from_timing(song, 0.0)),
        _ => Box::new(OneLine::from_timing(song, 0.0).unwrap()),
    }
}

/// Runs `test` on every figure of the loud song, all at once.
fn every_figure(steady: bool, test: impl Fn(&str, &dyn Scene) + Sync) {
    std::thread::scope(|scope| {
        for name in NAMES {
            let test = &test;
            scope.spawn(move || test(name, &*figure(name, &song(1.0, steady))));
        }
    });
}

fn frames(scene: &dyn Scene, from: f64, count: usize) -> impl Iterator<Item = Vec<u8>> + '_ {
    (0..count).map(move |i| picture(scene, from + i as f64 * FRAME, DRAFT))
}

/// How bright a picture is on average. Every fourth byte is not a colour.
fn light(a: &[u8]) -> f64 {
    a.chunks_exact(4).flat_map(|p| &p[..3]).map(|v| *v as f64).sum::<f64>() / (a.len() * 3 / 4) as f64
}

/// How much two pictures differ on average.
fn change(a: &[u8], b: &[u8]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / (a.len() * 3 / 4) as f64
}

/// The largest change from one picture to the next.
fn fastest(pictures: impl Iterator<Item = Vec<u8>>) -> f64 {
    let mut before: Option<Vec<u8>> = None;
    let mut most = 0.0f64;
    for p in pictures {
        if let Some(b) = &before {
            most = most.max(change(b, &p));
        }
        before = Some(p);
    }
    most
}

#[test]
fn before_the_start_and_after_the_end_nothing_jumps() {
    every_figure(false, |name, scene| {
        let inside = fastest(frames(scene, 0.0, (END / FRAME) as usize));
        // From the last frame of the song to 5 s after it.
        let after = fastest(frames(scene, END - FRAME, 302));
        // Up to the last picture before the start: the first strum may strike.
        let before = fastest(frames(scene, -5.0, 300));
        println!("{name}: at most {inside:.3} between frames inside, {before:.3} before, {after:.3} after");
        // The fern's last wave runs on while its light slows down, a hair faster than any wave in the song.
        assert!(before <= inside && after <= inside * 1.05, "{name}: {before} before, {after} after, {inside} inside");
    });
}

#[test]
fn the_end_is_no_blink() {
    // With the sound held steady, the step into the rest is no larger than the steps of the song before it.
    every_figure(true, |name, scene| {
        let inside = fastest(frames(scene, END - 61.0 * FRAME, 61));
        let step = change(&picture(scene, END - FRAME, DRAFT), &picture(scene, END, DRAFT));
        println!("{name}: {step:.3} into the rest, at most {inside:.3} in the last second");
        assert!(step <= inside * 1.2, "{name}: {step}, and {inside} inside");
    });
}

#[test]
fn before_the_start_it_is_no_brighter_than_at_the_start() {
    every_figure(false, |name, scene| {
        let start = light(&picture(scene, 0.0, DRAFT));
        let most = (0..=50).map(|i| light(&picture(scene, -5.0 + i as f64 * 0.099, DRAFT))).fold(0.0, f64::max);
        println!("{name}: light {most:.3} before, {start:.3} at the start");
        assert!(most <= start * 1.01, "{name}: {most} before, {start} at the start");
        assert!(most > 0.05, "{name} is black before the start: {most}");
    });
}

#[test]
fn three_seconds_after_the_end_it_holds() {
    every_figure(false, |name, scene| {
        let [soon, later] = [3.0, 5.0].map(|d| light(&picture(scene, END + d, DRAFT)));
        let moving = change(&picture(scene, END + 3.0, DRAFT), &picture(scene, END + 3.0 + FRAME, DRAFT));
        println!("{name}: light {soon:.3} then {later:.3}, {moving:.4} between frames");
        assert!((later - soon).abs() < soon * 0.05, "{name}: {soon} becomes {later}");
        assert!(moving < 0.5, "{name}: still moving by {moving}");
    });
}

#[test]
fn the_rings_bars_rest_outside_the_song() {
    let (loud, silent) = (figure("ring", &song(1.0, false)), figure("ring", &song(0.0, false)));
    for (t, most) in [(-5.0, 0.0), (-FRAME, 0.0), (END + 4.0, 0.01)] {
        let off = change(&picture(&*loud, t, DRAFT), &picture(&*silent, t, DRAFT));
        assert!(off <= most, "at {t} s the bars still stand: {off}");
    }
}

#[test]
fn the_glow_eases_out_after_the_end() {
    // A length that falls between the steps of the glow, and one that falls on a step.
    for end in [10.0, 10.0023] {
        let pulse = Pulse::new(&strums((0..50).map(|i| i as f64 * 0.2).chain([end - 0.02])), end);
        for (name, at) in [("glow", Pulse::glow as fn(&Pulse, f64) -> f64), ("beat", Pulse::beat), ("sway", Pulse::sway)] {
            let last = at(&pulse, end);
            assert!(last > 0.05, "{name} at {end}: {last}");
            assert!((at(&pulse, end - 1e-6) - last).abs() < 1e-3, "{name} jumps at {end}");
            for d in [1e-6, 0.1, 0.4, 3.0] {
                let wanted = last * (-d / 0.4f64).exp();
                assert!((at(&pulse, end + d) - wanted).abs() < 1e-9, "{name} {d} s after {end}");
            }
            assert!(at(&pulse, end + 3.0) < 0.001);
        }
        assert_eq!((pulse.glow(-1.0), pulse.beat(-1.0)), (0.0, 0.0));
    }
}
