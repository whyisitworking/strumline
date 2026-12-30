use strumline::transport::Transport;

const RATE: u32 = 48_000;

/// Ten seconds of stereo whose samples hold their own place.
fn counting() -> Transport {
    Transport::new((0..RATE as usize * 20).map(|i| i as f32).collect(), RATE)
}

/// Lets the device take `frames` stereo frames, heard `delay` seconds later.
fn take(t: &mut Transport, frames: usize, delay: f64) -> Vec<f32> {
    let mut out = vec![-1.0; frames * 2];
    t.fill(&mut out, 2, delay);
    out
}

fn seconds(s: f64) -> usize {
    (s * RATE as f64) as usize
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} is not {b}");
}

#[test]
fn sound_comes_out_in_order() {
    let mut t = counting();
    assert_eq!(take(&mut t, 480, 0.0), (0..960).map(|i| i as f32).collect::<Vec<_>>());
    assert_eq!(take(&mut t, 480, 0.0), (960..1920).map(|i| i as f32).collect::<Vec<_>>());
}

#[test]
fn any_number_of_channels_is_filled() {
    let mut out = [-1.0; 3];
    counting().fill(&mut out, 1, 0.0);
    assert_eq!(out, [0.5, 2.5, 4.5]);
    let mut out = [-1.0; 12];
    counting().fill(&mut out, 6, 0.0);
    assert_eq!(out, [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0]);
}

#[test]
fn the_delay_of_the_device_counts() {
    let mut t = counting();
    take(&mut t, seconds(1.0), 0.2);
    take(&mut t, 480, 0.2);
    near(t.heard(0.0), 0.8);
    near(t.heard(0.1), 0.9);
}

#[test]
fn the_clock_never_runs_backwards_or_ahead() {
    let mut t = counting();
    let mut last = 0.0;
    for i in 0..1000 {
        // Blocks that come late and early, from a device whose delay wobbles.
        take(&mut t, 480, 0.2 + (i % 3) as f64 * 0.004);
        for since in [0.0, 0.007 * (i % 5) as f64] {
            let now = t.heard(since);
            assert!(now >= last, "{now} after {last}");
            assert!(now <= (i + 1) as f64 * 0.01 + 1e-9);
            last = now;
        }
    }
    assert!(last > 9.7);
    t.jump(5.0 - 10.0);
    near(t.heard(0.0), 5.0);
    t.toggle();
    take(&mut t, 480, 0.2);
    near(t.heard(0.0), 5.0);
}

#[test]
fn a_pause_is_silent_and_keeps_the_moment() {
    let mut t = counting();
    take(&mut t, seconds(1.0), 0.0);
    t.toggle();
    assert!(!t.is_playing());
    for _ in 0..50 {
        assert!(take(&mut t, 480, 0.1).iter().all(|s| *s == 0.0));
        near(t.heard(0.01), 1.0);
    }
    t.toggle();
    assert!(t.is_playing());
    assert_eq!(take(&mut t, 480, 0.1)[0], 96_000.0);
    near(t.heard(0.0), 1.0);
    near(t.heard(0.105), 1.005);
}

#[test]
fn jumps_stay_inside_the_song() {
    let mut t = counting();
    take(&mut t, seconds(2.0), 0.0);
    t.jump(-5.0);
    near(t.heard(0.0), 0.0);
    assert!(t.is_playing());
    take(&mut t, seconds(8.0), 0.0);
    t.jump(5.0);
    near(t.heard(0.0), 10.0);
    assert!(!t.is_playing());

    let mut t = counting();
    t.pause();
    t.jump(5.0);
    near(t.heard(0.0), 5.0);
    assert!(!t.is_playing());
}

#[test]
fn the_end_plays_out_and_can_start_again() {
    let mut t = counting();
    take(&mut t, seconds(9.99), 0.2);
    let out = take(&mut t, 960, 0.2);
    assert_eq!(out[959], 959_999.0);
    assert!(out[960..].iter().all(|s| *s == 0.0));
    assert!(!t.is_playing());
    // The device has yet to play the last 0.2 seconds, so the pictures are not at the end either.
    near(t.heard(0.0), 9.79);
    for _ in 0..30 {
        take(&mut t, 480, 0.2);
    }
    near(t.heard(0.0), 10.0);
    t.toggle();
    assert!(t.is_playing());
    near(t.heard(0.0), 0.0);
    assert_eq!(take(&mut t, 480, 0.2)[2], 2.0);
}

#[test]
fn a_new_rate_keeps_the_moment() {
    let mut t = counting();
    take(&mut t, seconds(4.0), 0.0);
    t.pause();
    t.replace_sound((0..44_100 * 20).map(|i| i as f32).collect(), 44_100);
    near(t.heard(0.0), 4.0);
    near(t.end(), 10.0);
    t.toggle();
    assert_eq!(take(&mut t, 441, 0.0)[0], 4.0 * 88_200.0);
    near(t.heard(0.01), 4.01);
}

#[test]
fn a_device_that_went_away_leaves_the_moment_that_was_heard() {
    let mut t = counting();
    take(&mut t, seconds(2.0), 0.2);
    take(&mut t, 480, 0.2);
    // The last 0.2 seconds were given to the device but never came out.
    t.hold(0.005);
    assert!(!t.is_playing());
    near(t.heard(1.0), 1.805);
    t.toggle();
    assert_eq!(take(&mut t, 480, 0.0)[0], (1.805f64 * 96_000.0) as f32);
}
