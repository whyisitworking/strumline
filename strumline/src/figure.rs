//! The shape that One line draws: one Sierpinski arrowhead, or a ring of smaller ones.
use std::f64::consts::{PI, TAU};

pub type Spot = [f64; 2];

/// Corner points, one unit apart, with y pointing up.
pub struct Figure {
    pub points: Vec<Spot>,
}

/// Fewer strums than this cannot fill even the smallest figure.
pub const FEWEST: usize = 81;

/// The figure whose number of steps is closest to the number of strums, with at most `spare` steps too many.
/// Gives how many arrowheads it has, and how many times each is folded.
pub fn choose(strums: usize, spare: usize) -> Option<(usize, u32)> {
    if strums < FEWEST {
        return None;
    }
    let heads = std::iter::once(1).chain(3..=24);
    heads
        .flat_map(|h| (3..=6).map(move |order| (h, order)))
        .filter(|&(h, order)| h * 3usize.pow(order) <= strums + spare)
        .min_by_key(|&(h, order)| ((h * 3usize.pow(order)).abs_diff(strums), h))
}

/// One arrowhead from (0, 0) along the x axis, with its body above.
fn arrowhead(order: u32) -> Vec<Spot> {
    let mut rule = String::from("A");
    for _ in 0..order {
        rule = rule
            .chars()
            .map(|c| match c {
                'A' => "B-A-B",
                'B' => "A+B+A",
                '+' => "+",
                _ => "-",
            })
            .collect();
    }
    // An odd number of folds leaves the arrowhead leaning by a sixth of a turn.
    let mut sixths = (order % 2) as i32;
    let mut points = vec![[0.0, 0.0]];
    for c in rule.chars() {
        match c {
            '+' => sixths += 1,
            '-' => sixths -= 1,
            _ => {
                let [x, y] = points[points.len() - 1];
                let a = sixths as f64 * PI / 3.0;
                points.push([x + a.cos(), y + a.sin()]);
            }
        }
    }
    points
}

impl Figure {
    pub fn new(heads: usize, order: u32) -> Figure {
        let one = arrowhead(order);
        let mut points = vec![[0.0, 0.0]];
        for h in 0..heads {
            // Clockwise round a polygon, so that every arrowhead points outward.
            let (sin, cos) = (-TAU * h as f64 / heads as f64).sin_cos();
            let [x0, y0] = points[points.len() - 1];
            points.extend(one[1..].iter().map(|[x, y]| [x0 + x * cos - y * sin, y0 + x * sin + y * cos]));
        }
        Figure { points }
    }

    pub fn steps(&self) -> usize {
        self.points.len() - 1
    }

    /// The lowest and highest corner of the box around it.
    pub fn bounds(&self) -> (Spot, Spot) {
        self.points
            .iter()
            .fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]))
    }
}
