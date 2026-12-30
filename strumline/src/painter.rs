//! Draws pictures a little ahead of the sound, on several threads.
use crate::film::Film;
use crate::video::{Size, workers};
use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Instant;

/// Pictures a second.
const RATE: f64 = 60.0;
/// The most pictures that are ready or being drawn.
const AHEAD: usize = 12;

/// Picture `number` belongs to the moment `number / 60`.
pub struct Picture {
    pub number: usize,
    pub size: Size,
    /// What the film gives, four bytes in each.
    pub pixels: Vec<u32>,
}

pub struct Painter {
    work: Mutex<Work>,
    changed: Condvar,
    last: usize,
}

struct Work {
    /// The moment being heard.
    now: f64,
    size: Size,
    /// Goes up with each jump, so that pictures drawn for an old place or size are known.
    place: usize,
    /// The first picture to draw after a jump, however long it takes.
    first: Option<usize>,
    /// The earliest picture not drawn or being drawn.
    next: usize,
    drawing: usize,
    ready: BTreeMap<usize, Picture>,
    shown: Option<usize>,
    /// Average seconds to draw a picture.
    effort: f64,
    stop: bool,
    failed: bool,
}

/// The picture due at `t`. A picture due at that very moment counts, whatever the rounding.
fn due(t: f64) -> usize {
    (t * RATE + 1e-6) as usize
}

impl Painter {
    /// Starts the threads, runs `body`, then stops them.
    pub fn run<R>(film: &(impl Film + ?Sized), end: f64, size: Size, body: impl FnOnce(&Painter) -> R) -> R {
        let work = Work {
            now: 0.0,
            size,
            place: 0,
            first: Some(0),
            next: 0,
            drawing: 0,
            ready: BTreeMap::new(),
            shown: None,
            effort: 0.0,
            stop: false,
            failed: false,
        };
        let painter = Painter { work: Mutex::new(work), changed: Condvar::new(), last: due(end) };
        std::thread::scope(|scope| {
            for _ in 0..workers() {
                scope.spawn(|| painter.draw(film));
            }
            // Dropped when `body` ends or panics. Without it the threads would wait for ever.
            let _stop = OnDrop(|| {
                painter.lock().stop = true;
                painter.changed.notify_all();
            });
            body(&painter)
        })
    }

    /// The newest picture due by `t` that was not shown yet.
    pub fn show(&self, t: f64) -> Option<Picture> {
        let mut work = self.lock();
        assert!(!work.failed, "a picture could not be drawn");
        work.now = t;
        let later = work.ready.split_off(&(due(t) + 1));
        let newest = std::mem::replace(&mut work.ready, later).pop_last();
        self.changed.notify_all();
        let (number, picture) = newest.filter(|(number, _)| work.shown.is_none_or(|shown| *number > shown))?;
        work.shown = Some(number);
        Some(picture)
    }

    /// Throws away everything drawn or being drawn for the old place, and starts at `t`.
    pub fn jumped(&self, t: f64) {
        self.start_at(t, self.lock());
    }

    /// Draws at another size from now on, starting at `t`.
    pub fn resized(&self, size: Size, t: f64) {
        let mut work = self.lock();
        work.size = size;
        self.start_at(t, work);
    }

    fn start_at(&self, t: f64, mut work: MutexGuard<'_, Work>) {
        let first = due(t).min(self.last);
        work.now = t;
        work.place += 1;
        work.first = Some(first);
        work.next = first;
        work.drawing = 0;
        work.ready.clear();
        work.shown = None;
        self.changed.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// What each thread does until it is told to stop.
    fn draw(&self, film: &(impl Film + ?Sized)) {
        let _failed = OnDrop(|| {
            if std::thread::panicking() {
                self.lock().failed = true;
            }
        });
        let mut work = self.lock();
        while !work.stop {
            if work.next > self.last || work.ready.len() + work.drawing >= AHEAD {
                work = self.changed.wait(work).unwrap_or_else(|broken| broken.into_inner());
                continue;
            }
            // A picture that cannot be ready in time is skipped, except the last, which stays on screen.
            let soonest = due(work.now + work.effort) + 1;
            let number = work.first.take().unwrap_or(work.next.max(soonest).min(self.last));
            // Heavy pictures are spread out, so that they do not come in bursts.
            let step = (work.effort * RATE / workers() as f64).round().max(1.0) as usize;
            work.next = if number < self.last { (number + step).min(self.last) } else { number + 1 };
            work.drawing += 1;
            let (place, size) = (work.place, work.size);
            drop(work);

            let start = Instant::now();
            let pixels = film.picture(number as f64 / RATE, size);
            let pixels = pixels.as_chunks::<4>().0.iter().map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect();
            let took = start.elapsed().as_secs_f64();

            work = self.lock();
            work.effort = if work.effort == 0.0 { took } else { work.effort * 0.8 + took * 0.2 };
            if work.place == place {
                work.drawing -= 1;
                work.ready.insert(number, Picture { number, size, pixels });
            }
        }
    }
}

struct OnDrop<F: FnMut()>(F);

impl<F: FnMut()> Drop for OnDrop<F> {
    fn drop(&mut self) {
        self.0();
    }
}
