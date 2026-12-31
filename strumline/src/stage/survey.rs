//! The pass before drawing. It draws the figure small for every moment, to know what depends on more than one of them:
//! the light the figure gives, which fades slowly, how bright the scene has to be, and whether light touches the edges.
use super::layout::{Page, Sheet, left_at};
use crate::draw::Scene;
use crate::timing::sum;
use crate::video::{DRAFT, Size, Stand, picture_in, workers};
use bytemuck::{Pod, Zeroable};
use skia_safe::{IRect, Region, region::RegionOp};

/// The light patches of a figure.
pub const ACROSS: usize = 5;
pub const DOWN: usize = 8;
pub const PATCHES: usize = ACROSS * DOWN;
/// Red, green and blue for each patch, row by row.
pub type Colours = [[f32; 3]; PATCHES];

/// Moments looked at in a second. More would take too long, and light that fades slowly looks the same.
const RATE: f64 = 30.0;
/// How much light stays from one of these moments to the next.
const STAYS: f32 = 0.55;
/// The brightness is measured on pictures this many times smaller.
pub const SMALLER: usize = 5;

pub struct Survey {
    colours: Vec<Colours>,
    /// How many of those are from before the song.
    before: usize,
    /// How bright each patch is in the brighter moments: a fifth of the time it is brighter.
    pub bright: Colours,
    /// The light of the brightest moment.
    pub brightest: Colours,
    /// How much light touches the left and right edges of the page at most, from 0 to 1.
    pub sides: f32,
    /// The same for the top and bottom.
    pub ends: f32,
}

/// The numbers of a survey as they are kept in a file. The colours follow.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Head {
    before: u64,
    bright: Colours,
    brightest: Colours,
    sides: f32,
    ends: f32,
}

/// The small picture of the figure that is looked at.
struct View {
    size: Size,
    stand: Stand,
    /// Where the picture is in the scene: left, top, width and height in units.
    place: [f64; 4],
    /// How much of its light each pixel keeps, row by row. Empty if they keep it all.
    left: Vec<f32>,
}

/// What one moment tells.
struct Moment {
    colours: Colours,
    small: Colours,
    sides: f32,
    ends: f32,
}

impl Survey {
    /// For a figure that nothing has to be known about.
    pub fn none() -> Survey {
        let dark = [[0.0; 3]; PATCHES];
        Survey { colours: vec![dark], before: 0, bright: dark, brightest: dark, sides: 0.0, ends: 0.0 }
    }

    /// A checksum, the numbers and the colours.
    pub fn to_bytes(&self) -> Vec<u8> {
        let Survey { bright, brightest, sides, ends, .. } = *self;
        let head = Head { before: self.before as u64, bright, brightest, sides, ends };
        let rest = [bytemuck::bytes_of(&head), bytemuck::cast_slice(self.colours.as_flattened().as_flattened())].concat();
        [&sum(&rest).to_le_bytes()[..], &rest].concat()
    }

    /// `None` if the bytes are not a whole survey.
    pub fn from_bytes(bytes: &[u8]) -> Option<Survey> {
        let (check, rest) = bytes.split_first_chunk::<8>()?;
        if u64::from_le_bytes(*check) != sum(rest) {
            return None;
        }
        let (head, colours) = rest.split_at_checked(size_of::<Head>())?;
        let Head { before, bright, brightest, sides, ends } = bytemuck::pod_read_unaligned(head);
        let colours: Vec<Colours> = colours.chunks_exact(size_of::<Colours>()).map(bytemuck::pod_read_unaligned).collect();
        (before < colours.len() as u64).then_some(Survey { colours, before: before as usize, bright, brightest, sides, ends })
    }

    /// Finds the light of the figure from `margin` seconds before the song until `margin` after it. Everything else comes from
    /// the song itself. `page` and `plane`, the plane that lit the pictures of the scene, are both in units. Scenes that are
    /// drawn have no plane.
    pub fn around(figure: &dyn Scene, end: f64, margin: f64, page: &Page, plane: Option<[f64; 4]>) -> Survey {
        let place = [page.x, page.y, page.width, page.height()];
        Survey::of(figure, end, margin, &View { size: DRAFT, stand: Stand::on_page(DRAFT), place, left: vec![] }, plane)
    }

    /// The same for a figure in a wide scene, which fades after `side` of its own units instead of ending with its page.
    /// `sheet` is counted in units of the scene.
    pub fn beyond(figure: &dyn Scene, end: f64, margin: f64, page: &Page, side: f64, sheet: &Sheet, plane: [f64; 4]) -> Survey {
        let size = sheet.size(DRAFT.fps);
        let stand = sheet.stand(page.middle(), page.unit());
        let [width, height] = [size.width, size.height].map(|v| v as f64 / sheet.scale);
        let middle: [f64; 2] = std::array::from_fn(|i| (page.middle()[i] - sheet.start[i]) * sheet.scale);
        let far = |x: i32, y: i32| (x as f64 + 0.5 - middle[0]).hypot(y as f64 + 0.5 - middle[1]) / (page.unit() * sheet.scale);
        let left = (0..size.height).flat_map(|y| (0..size.width).map(move |x| left_at(far(x, y), side) as f32)).collect();
        Survey::of(figure, end, margin, &View { size, stand, place: [sheet.start[0], sheet.start[1], width, height], left }, Some(plane))
    }

    fn of(figure: &dyn Scene, end: f64, margin: f64, view: &View, plane: Option<[f64; 4]>) -> Survey {
        let frames = ((end * RATE).ceil() as usize).max(1);
        let before = (margin * RATE).ceil() as usize;
        let all = before + (((end + margin) * RATE).ceil() as usize).max(frames);
        let (width, height) = (view.size.width as usize, view.size.height as usize);
        let large = plane.map(|p| Patches::new(width, height, &view.place, p, view.left.clone()));
        let small = plane.map(|p| Patches::new(width / SMALLER, height / SMALLER, &view.place, p, fewer(&view.left, width)));
        let linear: [f32; 256] = std::array::from_fn(|v| (v as f32 / 255.0).powf(2.2));
        // Without a plane only the edges are looked at, so nothing else is drawn.
        let edges = || {
            let (w, h) = (width as i32, height as i32);
            let within = SMALLER as i32;
            let mut region = Region::from_rect(IRect::new(0, 0, w, h));
            region.op_rect(IRect::new(within, within, w - within, h - within), RegionOp::Difference);
            region
        };
        let look = |i: usize| {
            let region = plane.is_none().then(edges);
            let pixels = picture_in(figure, (i as f64 - before as f64) / RATE, view.size, view.stand, region.as_ref());
            let less = shrink(&pixels, width, height);
            let (w, h) = (width / SMALLER, height / SMALLER);
            let light = |x: usize, y: usize| less[(y * w + x) * 4..][..3].iter().map(|v| linear[*v as usize]).fold(0.0, f32::max);
            let column = |x: usize| (0..h).map(|y| light(x, y)).sum::<f32>() / h as f32;
            let row = |y: usize| (0..w).map(|x| light(x, y)).sum::<f32>() / w as f32;
            Moment {
                colours: large.as_ref().map_or([[0.0; 3]; PATCHES], |p| p.colours(&pixels, &linear)),
                small: small.as_ref().map_or([[0.0; 3]; PATCHES], |p| p.colours(&less, &linear)),
                sides: column(0).max(column(w - 1)),
                ends: row(0).max(row(h - 1)),
            }
        };
        let threads = workers();
        let lanes: Vec<Vec<Moment>> = std::thread::scope(|scope| {
            let look = &look;
            let lanes: Vec<_> = (0..threads).map(|n| scope.spawn(move || (n..all).step_by(threads).map(look).collect())).collect();
            lanes.into_iter().map(|lane| lane.join().expect("the figure could not be drawn")).collect()
        });
        let moments: Vec<&Moment> = (0..all).map(|i| &lanes[i % threads][i / threads]).collect();

        let mut now = moments[0].colours;
        let colours = moments.iter().enumerate().map(|(i, moment)| {
            // The song starts afresh, so that it looks the same with a margin and without.
            if i == before {
                now = moment.colours;
            }
            for (old, new) in now.as_flattened_mut().iter_mut().zip(moment.colours.as_flattened()) {
                *old = STAYS * *old + (1.0 - STAYS) * new;
            }
            now
        });
        let colours = colours.collect();
        let moments = &moments[before..before + frames];
        Survey {
            colours,
            before,
            bright: std::array::from_fn(|p| std::array::from_fn(|c| percentile(moments.iter().map(|m| m.small[p][c]).collect(), 0.8))),
            brightest: moments.iter().map(|m| m.small).max_by(|a, b| total(a).total_cmp(&total(b))).unwrap_or([[0.0; 3]; PATCHES]),
            sides: lasting(moments.iter().map(|m| m.sides).collect()),
            ends: lasting(moments.iter().map(|m| m.ends).collect()),
        }
    }

    /// The light of the figure at a moment, faded.
    pub fn colours(&self, t: f64) -> Colours {
        let last = self.colours.len() - 1;
        let at = (t * RATE).clamp(-(self.before as f64), (last - self.before) as f64);
        let i = (at.floor() + self.before as f64) as usize;
        let (before, after) = (&self.colours[i], &self.colours[(i + 1).min(last)]);
        let k = (at - at.floor()) as f32;
        std::array::from_fn(|p| std::array::from_fn(|c| before[p][c] + (after[p][c] - before[p][c]) * k))
    }
}

/// How much the light pictures are multiplied with, so that the brighter parts of the scene reach `light`.
/// `top` is how bright those parts are without it.
pub fn gain(light: f32, top: f32) -> f32 {
    if top > 1e-7 { light / top } else { 0.0 }
}

/// How far the values rise for a quarter of a second in all. One short touch must not soften the edges of a whole video.
fn lasting(mut values: Vec<f32>) -> f32 {
    values.sort_by(|a, b| b.total_cmp(a));
    values[((RATE / 4.0) as usize).min(values.len() - 1)]
}

fn total(light: &Colours) -> f32 {
    light.as_flattened().iter().sum()
}

/// The value that `part` of the values are below.
pub fn percentile(mut values: Vec<f32>, part: f64) -> f32 {
    values.sort_unstable_by(f32::total_cmp);
    let at = part * (values.len() - 1) as f64;
    let (low, high) = (values[at as usize], values[at.ceil() as usize]);
    low + (high - low) * at.fract() as f32
}

/// The same picture, each pixel the average of a square of them.
fn shrink(pixels: &[u8], width: usize, height: usize) -> Vec<u8> {
    let (w, h) = (width / SMALLER, height / SMALLER);
    let mut sums = vec![0u32; w * h * 4];
    for (y, row) in pixels.chunks_exact(width * 4).enumerate() {
        let sums = &mut sums[y / SMALLER * w * 4..][..w * 4];
        for (square, sum) in row.chunks_exact(SMALLER * 4).zip(sums.chunks_exact_mut(4)) {
            for pixel in square.chunks_exact(4) {
                for c in 0..3 {
                    sum[c] += pixel[c] as u32;
                }
            }
        }
    }
    let count = (SMALLER * SMALLER) as u32;
    sums.iter().map(|s| ((s + count / 2) / count) as u8).collect()
}

/// The numbers of the smaller picture: those in the middle of each square.
fn fewer(left: &[f32], width: usize) -> Vec<f32> {
    let rows = left.chunks_exact(width).skip(SMALLER / 2).step_by(SMALLER);
    rows.flat_map(|row| row.iter().skip(SMALLER / 2).step_by(SMALLER).copied()).collect()
}

/// How much each pixel of a picture of the figure lights each patch.
struct Patches {
    width: usize,
    /// See `View`.
    left: Vec<f32>,
    columns: Vec<Vec<(usize, f32)>>,
    rows: Vec<Vec<(usize, f32)>>,
}

impl Patches {
    fn new(width: usize, height: usize, [x, y, w, h]: &[f64; 4], plane: [f64; 4], left: Vec<f32>) -> Patches {
        let columns = shares(width, *x, *w, plane[0], plane[2], ACROSS);
        Patches { width, left, columns, rows: shares(height, *y, *h, plane[1], plane[3], DOWN) }
    }

    fn colours(&self, pixels: &[u8], linear: &[f32; 256]) -> Colours {
        let mut colours = [[0.0; 3]; PATCHES];
        for (y, row) in pixels.chunks_exact(self.width * 4).enumerate() {
            if row.chunks_exact(4).all(|p| p[..3] == [0; 3]) {
                continue;
            }
            let left = self.left.get(y * self.width..).filter(|left| !left.is_empty());
            for (across, column) in self.columns.iter().enumerate() {
                let mut sum = [0.0f32; 3];
                for &(x, share) in column {
                    let share = left.map_or(share, |left| share * left[x]);
                    for c in 0..3 {
                        sum[c] += share * linear[row[x * 4 + 2 - c] as usize];
                    }
                }
                for (down, rows) in self.rows.iter().enumerate() {
                    // Each patch has a short run of rows.
                    if let Some(&(first, _)) = rows.first()
                        && let Some(&(_, share)) = y.checked_sub(first).and_then(|i| rows.get(i))
                    {
                        for c in 0..3 {
                            colours[down * ACROSS + across][c] += share * sum[c];
                        }
                    }
                }
            }
        }
        colours
    }
}

/// For each of `patches` along one direction, the pixels in it and how much of the patch each covers. `n` pixels stand on
/// `size` units from `start`, the patches on `length` units from `first`. Light beside the patches goes to the nearest one.
fn shares(n: usize, start: f64, size: f64, first: f64, length: f64, patches: usize) -> Vec<Vec<(usize, f32)>> {
    let edge = |i: usize| (start + size * i as f64 / n as f64 - first) / length * patches as f64;
    let patch = |p: usize| {
        let low = if p == 0 { -1e9 } else { p as f64 };
        let high = if p == patches - 1 { 1e9 } else { (p + 1) as f64 };
        let share = |i: usize| (i, (edge(i + 1).min(high) - edge(i).max(low)) as f32);
        (0..n).map(share).filter(|s| s.1 > 0.0).collect()
    };
    (0..patches).map(patch).collect()
}
