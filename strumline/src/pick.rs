//! What `auto` picks, so that songs next to each other do not look alike.
use crate::figure::FEWEST;
use crate::language::{self, Colour};
use crate::look::{PALETTES, hue};

/// Every figure with the main one of its own colours, in the order they are picked.
const FIGURES: [(&str, u32); 6] =
    [("ring", 0xff5a3c), ("fern", 0xf3ff8a), ("curl", 0x7df3ff), ("circles", 0xffe9bd), ("unfurl", 0xff946c), ("one-line", 0xff9a4d)];

/// Main colours closer than this on the colour wheel are alike, in degrees.
const ALIKE: f64 = 40.0;

/// A figure for each song. Given ones stay. `strums` says how many each song has.
pub fn visuals(given: &[Option<&str>], strums: &[usize]) -> Vec<String> {
    let chosen = |i: usize| given.get(i).copied().flatten().filter(|v| *v != "auto");
    let mut picked = Vec::<String>::with_capacity(given.len());
    for i in 0..given.len() {
        let next = chosen(i + 1);
        let visual = match (chosen(i), picked.last()) {
            (Some(visual), _) => visual,
            (None, None) => FIGURES[0].0,
            (None, Some(before)) => FIGURES
                .iter()
                .map(|(name, _)| *name)
                .filter(|&name| name != before && Some(name) != next && (name != "one-line" || strums[i] >= FEWEST))
                .min_by_key(|name| picked.iter().filter(|p| p == name).count())
                .expect("two figures cannot rule out all the others"),
        };
        picked.push(visual.into());
    }
    picked
}

/// A palette for each song. Given colours stay. `visuals` are the figures of the same songs.
pub fn colours(given: &[Option<&str>], visuals: &[String]) -> Vec<String> {
    let chosen = |i: usize| given.get(i).copied().flatten().filter(|c| *c != "auto");
    let mut picked = Vec::<String>::with_capacity(given.len());
    for i in 0..given.len() {
        let colour = match (chosen(i), picked.last()) {
            (Some(colour), _) => colour,
            (None, None) => "original",
            (None, Some(before)) => {
                let mut near = vec![main_hue(before, &visuals[i - 1])];
                near.extend(chosen(i + 1).map(|next| main_hue(next, &visuals[i + 1])));
                let distance = |name: &str| {
                    let own = main_hue(name, &visuals[i]);
                    near.iter().map(|&other| apart(own, other)).fold(f64::INFINITY, f64::min)
                };
                let names = || PALETTES.iter().map(|p| p.name);
                names()
                    .filter(|name| distance(name) >= ALIKE)
                    .min_by_key(|name| picked.iter().filter(|p| p == name).count())
                    // Reversed, so that the first of equals wins.
                    .or_else(|| names().rev().max_by(|a, b| distance(a).total_cmp(&distance(b))))
                    .expect("there are palettes")
            }
        };
        picked.push(colour.into());
    }
    picked
}

/// Songs next to each other whose colours are alike: the later one's number, counted from 0.
pub fn alike(colours: &[String], visuals: &[String]) -> Vec<usize> {
    let hues: Vec<f64> = colours.iter().zip(visuals).map(|(c, v)| main_hue(c, v)).collect();
    (1..hues.len()).filter(|&i| apart(hues[i - 1], hues[i]) < ALIKE).collect()
}

/// Where the main colour of a song lies on the colour wheel.
fn main_hue(colour: &str, visual: &str) -> f64 {
    let code = match language::colour(colour).expect("colours are read before they are picked") {
        Colour::Palette(name) => PALETTES.iter().find(|p| p.name == name).expect("only palettes that exist are read").figure[0],
        Colour::Codes(codes) => codes[0],
        Colour::Auto | Colour::Original => FIGURES.iter().find(|f| f.0 == visual).expect("figures are read before colours").1,
    };
    hue(code)
}

/// The shorter way round the colour wheel, in degrees.
fn apart(a: f64, b: f64) -> f64 {
    let way = (a - b).abs();
    way.min(360.0 - way)
}
