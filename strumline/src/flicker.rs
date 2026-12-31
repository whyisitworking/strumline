//! How much of the picture flashes faster than 3 times a second. A flash is a rise and a fall of a tenth in relative brightness.
use crate::video::Size;
use std::collections::VecDeque;

/// The picture is looked at in squares, about as many as 48 x 27.
const SQUARES: f64 = 48.0 * 27.0;
const CHANGE: f32 = 0.1;
const MOST_FLASHES: u32 = 3;
/// Scenes should stay under this many percent.
pub const LIMIT: f64 = 2.0;

#[derive(Clone, Copy, Debug)]
pub struct Flicker {
    /// The most of the picture that flashes too fast within any second, in percent.
    pub worst: f64,
    /// When that second ends.
    pub at: f64,
}

/// How many squares lie side by side.
pub fn across(size: Size) -> usize {
    ((SQUARES * size.width as f64 / size.height as f64).sqrt().round() as usize).clamp(1, size.width as usize)
}

/// The relative brightness of each square of a picture.
pub fn squares(picture: &[u8], size: Size) -> Vec<f32> {
    let (width, across) = (size.width as usize, across(size));
    let edges: Vec<usize> = (0..=across).map(|x| x * width / across).collect();
    let mut rows = Vec::with_capacity(across * size.height as usize);
    for row in picture.chunks_exact(width * 4) {
        for edge in edges.windows(2) {
            let mut sum = [0u32; 3];
            for pixel in row[edge[0] * 4..edge[1] * 4].chunks_exact(4) {
                for c in 0..3 {
                    sum[c] += pixel[c] as u32;
                }
            }
            rows.push(sum);
        }
    }
    brightness(&rows, size)
}

/// The same from the sums of the blue, green and red bytes in each row of pixels of each square, row by row.
pub fn brightness(rows: &[[u32; 3]], size: Size) -> Vec<f32> {
    let (width, height, across) = (size.width as usize, size.height as usize, across(size));
    let down = ((SQUARES / across as f64).round() as usize).clamp(1, height);
    let square = |y: usize| ((y * down + down - 1) / height).min(down - 1);
    let mut sums = vec![[0u32; 3]; across * down];
    let mut high = vec![0; down];
    for (y, row) in rows.chunks_exact(across).enumerate() {
        high[square(y)] += 1;
        for (sum, part) in sums[square(y) * across..].iter_mut().zip(row) {
            for c in 0..3 {
                sum[c] += part[c];
            }
        }
    }
    let linear = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let light = |(i, sum): (usize, &[u32; 3])| {
        let x = i % across;
        let pixels: usize = high[i / across] * ((x + 1) * width / across - x * width / across);
        let [blue, green, red] = sum.map(|s| linear(s as f32 / (pixels.max(1) as f32 * 255.0)));
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    };
    sums.iter().enumerate().map(light).collect()
}

/// Looks at every picture of a video, in order.
pub struct Watch {
    fps: usize,
    seen: usize,
    /// The highest or lowest brightness since the last change, and which of them it is.
    last: Vec<f32>,
    up: Vec<bool>,
    /// The squares that flashed in each picture of the last second, and how often each did.
    second: VecDeque<Vec<bool>>,
    flashes: Vec<u32>,
    worst: Flicker,
}

impl Watch {
    pub fn new(fps: u32) -> Watch {
        let worst = Flicker { worst: 0.0, at: 0.0 };
        Watch { fps: fps as usize, seen: 0, last: vec![], up: vec![], second: VecDeque::new(), flashes: vec![], worst }
    }

    pub fn see(&mut self, light: Vec<f32>) {
        if self.seen == 0 {
            (self.up, self.flashes) = (vec![false; light.len()], vec![0; light.len()]);
            self.last = light.clone();
        }
        let mut fell = vec![false; light.len()];
        for (i, new) in light.into_iter().enumerate() {
            let (last, up) = (&mut self.last[i], &mut self.up[i]);
            fell[i] = *up && *last - new >= CHANGE;
            if fell[i] || (!*up && new - *last >= CHANGE) {
                (*last, *up) = (new, !*up);
            } else {
                *last = if *up { last.max(new) } else { last.min(new) };
            }
            self.flashes[i] += fell[i] as u32;
        }
        self.second.push_back(fell);
        self.seen += 1;
        if self.second.len() > self.fps {
            let old = self.second.pop_front().expect("it is not empty");
            for (count, fell) in self.flashes.iter_mut().zip(old) {
                *count -= fell as u32;
            }
        }
        let fast = self.flashes.iter().filter(|count| **count > MOST_FLASHES).count();
        let share = 100.0 * fast as f64 / self.flashes.len() as f64;
        if share > self.worst.worst {
            self.worst = Flicker { worst: share, at: self.seen as f64 / self.fps as f64 };
        }
    }

    pub fn result(&self) -> Flicker {
        self.worst
    }
}
