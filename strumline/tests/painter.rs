use skia_safe::{Canvas, Color};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use strumline::draw::Scene;
use strumline::painter::{Painter, Picture};
use strumline::video::{DRAFT, Size, workers};

static ALONE: Mutex<()> = Mutex::new(());

/// These tests measure speed and keep every core busy, so they take turns.
fn alone() -> MutexGuard<'static, ()> {
    ALONE.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Works for exactly this long. Sleeping instead takes up to three times too long on a virtual machine.
fn work(time: Duration) {
    let start = Instant::now();
    while start.elapsed() < time {
        std::hint::spin_loop();
    }
}

/// A colour that tells the picture's number, after some work.
struct Numbers(Duration);

impl Scene for Numbers {
    fn draw(&self, canvas: &Canvas, t: f64) {
        work(self.0);
        canvas.clear(Color::new(0xff00_0000 | (t * 60.0).round() as u32));
    }
}

const QUICK: Numbers = Numbers(Duration::ZERO);

fn right(p: &Picture) {
    assert_eq!(p.pixels.len(), (p.size.width * p.size.height * 4) as usize);
    let colour = (p.number as u32).to_le_bytes();
    assert!(p.pixels.chunks_exact(4).all(|c| c[..3] == colour[..3]), "picture {} shows {:x?}", p.number, &p.pixels[..4]);
}

/// Asks for the moment `from` plus the time that passes, and gives what came with when it was asked for.
fn watch(painter: &Painter, from: f64, seconds: f64) -> Vec<(f64, usize)> {
    let start = Instant::now();
    let mut seen = vec![];
    while start.elapsed().as_secs_f64() < seconds {
        let t = from + start.elapsed().as_secs_f64();
        if let Some(p) = painter.show(t) {
            right(&p);
            seen.push((t, p.number));
        }
        work(Duration::from_millis(4));
    }
    seen
}

/// Waits at `t` for its own picture.
fn wait_for(painter: &Painter, t: f64, number: usize) {
    let start = Instant::now();
    loop {
        if let Some(p) = painter.show(t) {
            right(&p);
            assert_eq!(p.number, number);
            return;
        }
        assert!(start.elapsed().as_secs_f64() < 1.0, "picture {number} did not come");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn rising(seen: &[(f64, usize)]) {
    assert!(seen.windows(2).all(|w| w[0].1 < w[1].1), "{seen:?}");
    assert!(seen.iter().all(|(t, n)| *n as f64 / 60.0 <= t + 1e-6), "a picture came too early: {seen:?}");
}

#[test]
fn a_quick_scene_shows_every_picture() {
    let _alone = alone();
    let seen = Painter::run(&QUICK, 100.0, DRAFT, |p| watch(p, 0.0, 2.0));
    rising(&seen);
    assert!(seen.len() >= 110, "{} pictures", seen.len());
}

#[test]
fn a_slow_scene_skips_but_keeps_up() {
    let _alone = alone();
    let seen = Painter::run(&Numbers(Duration::from_millis(100)), 100.0, DRAFT, |p| watch(p, 0.0, 3.0));
    rising(&seen);
    assert!(seen.len() > 20, "{} pictures", seen.len());
    assert!(seen.iter().all(|(t, n)| t - *n as f64 / 60.0 <= 0.3), "{seen:?}");
}

#[test]
fn a_very_slow_scene_is_even() {
    let _alone = alone();
    // Pictures that take half a second must not come in bursts with long gaps between them.
    let seen = Painter::run(&Numbers(Duration::from_millis(500)), 100.0, DRAFT, |p| watch(p, 0.0, 5.0));
    rising(&seen);
    let late: Vec<_> = seen.iter().filter(|(t, _)| *t > 2.0).collect();
    assert!(late.iter().all(|(t, n)| t - *n as f64 / 60.0 < 0.3), "{late:?}");
    // The threads share the work. A small machine has only one, and cannot do better than a picture every half second.
    let gap = f64::max(0.35, 0.5 / workers() as f64 + 0.2);
    assert!(late.len() >= (3.0 / gap) as usize && late.windows(2).all(|w| w[1].0 - w[0].0 < gap), "{late:?}");
}

#[test]
fn a_jump_shows_its_own_picture_first() {
    let _alone = alone();
    Painter::run(&Numbers(Duration::from_millis(20)), 100.0, DRAFT, |p| {
        watch(p, 50.0, 0.3);
        p.jumped(5.0);
        wait_for(p, 5.0, 300);
        let seen = watch(p, 5.0, 0.5);
        rising(&seen);
        assert!(seen.len() > 5 && seen.iter().all(|s| s.1 < 340), "{seen:?}");
    });
}

#[test]
fn a_new_size_draws_the_same_moment_again() {
    let _alone = alone();
    Painter::run(&QUICK, 100.0, DRAFT, |p| {
        wait_for(p, 0.0, 0);
        p.resized(Size { width: 90, height: 160, fps: 60 }, 7.0);
        let start = Instant::now();
        let picture = loop {
            if let Some(picture) = p.show(7.0) {
                break picture;
            }
            assert!(start.elapsed().as_secs_f64() < 1.0);
        };
        right(&picture);
        assert_eq!((picture.number, picture.size.width, picture.size.height), (420, 90, 160));
    });
}

#[test]
fn many_jumps_end_at_the_last_one() {
    let _alone = alone();
    Painter::run(&Numbers(Duration::from_millis(20)), 100.0, DRAFT, |p| {
        for i in 0..200 {
            p.jumped((i * 7 % 90) as f64);
        }
        p.jumped(33.0);
        wait_for(p, 33.0, 1980);
    });
}

#[test]
fn the_last_picture_comes_and_it_stops() {
    let _alone = alone();
    let late = Painter::run(&Numbers(Duration::from_millis(100)), 2.0, DRAFT, |p| {
        let seen = watch(p, 1.5, 0.5);
        if seen.last().is_none_or(|s| s.1 < 120) {
            wait_for(p, 2.0, 120);
        }
        assert!(p.show(2.0).is_none());
        p.jumped(0.0);
        wait_for(p, 0.0, 0);
        Instant::now()
    });
    assert!(late.elapsed().as_secs_f64() < 1.0);
}

#[test]
#[should_panic(expected = "the window broke")]
fn a_panic_comes_out() {
    let _alone = alone();
    Painter::run(&QUICK, 100.0, DRAFT, |_| panic!("the window broke"));
}

struct Broken;

impl Scene for Broken {
    fn draw(&self, _: &Canvas, _: f64) {
        panic!("no such line");
    }
}

#[test]
#[should_panic(expected = "a picture could not be drawn")]
fn a_scene_that_fails_does_not_leave_a_black_window() {
    let _alone = alone();
    Painter::run(&Broken, 100.0, DRAFT, |p| {
        loop {
            p.show(0.0);
            std::thread::sleep(Duration::from_millis(1));
        }
    });
}
