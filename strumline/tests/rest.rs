//! In a playlist a figure is also seen before its song starts and after it ends. There it rests.
mod common;
use common::{FIGURES, average, difference, figure, glowing, strums, timing};
use strumline::draw::{Pulse, Scene};
use strumline::spectrum::frame_rate;
use strumline::strums::Strum;
use strumline::timing::Timing;
use strumline::video::{DRAFT, picture};

/// The last strum falls just before the end.
const END: f64 = 19.82;
const FRAME: f64 = 1.0 / 60.0;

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

/// Runs `test` on every figure of the loud song, all at once.
fn every_figure(steady: bool, test: impl Fn(&str, &dyn Scene) + Sync) {
    std::thread::scope(|scope| {
        for name in FIGURES {
            let test = &test;
            scope.spawn(move || test(name, &*figure(name, &song(1.0, steady), 0.0)));
        }
    });
}

fn frames(scene: &dyn Scene, from: f64, count: usize) -> impl Iterator<Item = Vec<u8>> + '_ {
    (0..count).map(move |i| picture(scene, from + i as f64 * FRAME, DRAFT))
}

/// The largest change from one picture to the next.
fn fastest(pictures: impl Iterator<Item = Vec<u8>>) -> f64 {
    let mut before: Option<Vec<u8>> = None;
    let mut most = 0.0f64;
    for p in pictures {
        if let Some(b) = &before {
            most = most.max(difference(b, &p));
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
        // With the longest join, a figure is seen from 14.5 s before its song.
        let before = fastest(frames(scene, -15.0, 900));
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
        let step = difference(&picture(scene, END - FRAME, DRAFT), &picture(scene, END, DRAFT));
        println!("{name}: {step:.3} into the rest, at most {inside:.3} in the last second");
        assert!(step <= inside * 1.2, "{name}: {step}, and {inside} inside");
    });
}

#[test]
fn before_the_start_it_is_no_brighter_than_at_the_start() {
    every_figure(false, |name, scene| {
        let start = average(&picture(scene, 0.0, DRAFT));
        let most = (0..=100).map(|i| average(&picture(scene, -15.0 + i as f64 * 0.1499, DRAFT))).fold(0.0, f64::max);
        println!("{name}: light {most:.3} before, {start:.3} at the start");
        assert!(most <= start * 1.01, "{name}: {most} before, {start} at the start");
        assert!(most > 0.05, "{name} is black before the start: {most}");
    });
}

#[test]
fn three_seconds_after_the_end_it_holds() {
    every_figure(false, |name, scene| {
        let [soon, later] = [3.0, 5.0].map(|d| average(&picture(scene, END + d, DRAFT)));
        let moving = difference(&picture(scene, END + 3.0, DRAFT), &picture(scene, END + 3.0 + FRAME, DRAFT));
        println!("{name}: light {soon:.3} then {later:.3}, {moving:.4} between frames");
        assert!((later - soon).abs() < soon * 0.05, "{name}: {soon} becomes {later}");
        assert!(moving < 0.5, "{name}: still moving by {moving}");
    });
}

#[test]
fn the_rings_bars_rest_outside_the_song() {
    let (loud, silent) = (figure("ring", &song(1.0, false), 0.0), figure("ring", &song(0.0, false), 0.0));
    for (t, most) in [(-5.0, 0.0), (-FRAME, 0.0), (END + 4.0, 0.01)] {
        let off = difference(&picture(&*loud, t, DRAFT), &picture(&*silent, t, DRAFT));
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

/// Two seconds between strong strums, so that each one flashes alone. Its sound dies away in about `fall` seconds.
fn slow_song(fall: f64) -> Timing {
    let hits: Vec<f64> = (0..100).map(|i| 1.0 + i as f64 * 2.0).collect();
    let end = 202.0;
    let mut song = timing(hits.iter().map(|t| Strum(*t, 0.9)).collect(), end);
    let frames = (end * frame_rate()) as usize + 1;
    let since = |t: f64| hits.iter().rev().find(|h| **h <= t).map_or(9.0, |h| t - h);
    song.punch = (0..frames).map(|i| (-since(i as f64 / frame_rate()) / fall).exp() as f32).collect();
    song.pitches = song.punch.iter().map(|p| [*p; 96]).collect();
    song
}

/// The moment of a strum in the middle of that song.
const STRUM: f64 = 101.0;

#[test]
fn glow_changes_how_bright_a_strum_is() {
    let song = slow_song(0.13);
    for name in FIGURES {
        let [none, some, more] = [0.0, 1.0, 2.0].map(|glow| average(&picture(&*glowing(name, &song, 0.0, glow), STRUM + 0.05, DRAFT)));
        println!("{name}: light {none:.3}, {some:.3}, {more:.3}");
        assert!(none < some * 0.95 && some * 1.05 < more, "{name}: {none}, {some}, {more}");
    }
}

#[test]
fn without_glow_a_strum_does_not_flash() {
    let song = slow_song(0.13);
    for name in FIGURES {
        let flash = |glow: f64| {
            let figure = glowing(name, &song, 0.0, glow);
            let light = |d: f64| average(&picture(&*figure, STRUM + d, DRAFT));
            let before = light(-0.02);
            [0.05, 0.15, 0.3, 0.6, 1.0, 1.5].map(|d| (light(d) - before).abs())
        };
        let (still, usual) = (flash(0.0), flash(1.0));
        println!("{name}: a strum changes the light by {still:.3?}, usually {usual:.3?}");
        // The bars of the ring still grow, and that alone is a fifth of its change here.
        let most = |changes: [f64; 6]| changes.into_iter().fold(0.0, f64::max);
        assert!(most(still) < most(usual) / 4.0, "{name}: {still:?}, usually {usual:?}");
    }
}

#[test]
fn glow_does_not_change_movement() {
    let song = slow_song(0.13);
    let usual = Pulse::hear(&song);
    for lift in [0.0, 2.0] {
        let mut pulse = Pulse::hear(&song);
        pulse.lift = lift;
        for t in (0..400).map(|i| 99.0 + i as f64 * 0.01) {
            assert_eq!((pulse.beat(t), pulse.sway(t), pulse.way(t)), (usual.beat(t), usual.sway(t), usual.way(t)));
            assert_eq!((pulse.glow(t), pulse.flash(t)), (usual.glow(t) * lift, usual.beat(t) * lift));
        }
    }
}

#[test]
fn travelling_lights_and_rings_follow_the_glow() {
    let song = slow_song(0.03);
    for name in ["unfurl", "curl", "circles", "one-line"] {
        // The flash is long over, and they are all that a strum has left.
        let [none, usual, more] = [0.0, 1.0, 2.0].map(|glow| average(&picture(&*glowing(name, &song, 0.0, glow), STRUM + 0.4, DRAFT)));
        println!("{name}: light {none:.4}, {usual:.4}, {more:.4}");
        assert!(none * 1.01 < usual && usual * 1.005 < more, "{name}: {none}, {usual}, {more}");
    }
}
