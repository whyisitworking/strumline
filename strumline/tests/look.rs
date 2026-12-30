mod common;
use common::{strums, timing};
use skia_safe::Color4f;
use strumline::circles::Circles;
use strumline::curl::Curl;
use strumline::draw::Scene;
use strumline::fern::Fern;
use strumline::look::{Look, PALETTES, lightness, palette_names};
use strumline::one_line::OneLine;
use strumline::ring::Ring;
use strumline::spectrum::frame_rate;
use strumline::unfurl::Unfurl;
use strumline::video::{DRAFT, picture};

/// Every palette, and codes that are hard to use: very strong, or without any hue.
fn looks() -> Vec<(String, Look)> {
    let palettes = palette_names().into_iter().map(|n| (n.to_owned(), Look::palette(n).unwrap()));
    let codes = [0x0000ff, 0xff0000, 0xffff00, 0x000000, 0x808080, 0xffffff];
    palettes.chain(codes.map(|c| (format!("#{c:06x}"), Look::codes(&[c])))).collect()
}

fn channels(c: Color4f) -> [f32; 3] {
    [c.r, c.g, c.b]
}

#[test]
fn every_palette_is_complete() {
    let names = palette_names();
    assert_eq!(names.len(), 10);
    for p in &PALETTES {
        let plain = p.name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        assert!(plain && p.name.starts_with(|c: char| c.is_ascii_lowercase()), "{}", p.name);
        assert!(!["auto", "none", "original"].contains(&p.name));
        assert_eq!(names.iter().filter(|n| **n == p.name).count(), 1, "{} is there twice", p.name);
        assert!((3..=5).contains(&p.figure.len()), "{}", p.name);
        assert!(p.figure.iter().chain([&p.sky, &p.haze]).all(|c| *c <= 0xffffff), "{}", p.name);
    }
    assert!(Look::palette("embr").is_none());
}

#[test]
fn nothing_gets_lighter_and_white_stays_white() {
    for (name, look) in looks() {
        for own in [0xff5a3c, 0x5a4bff, 0xc93c94, 0xe9fdff, 0xffffff, 0x808080] {
            for place in [0.0, 0.3, 0.5, 1.0] {
                let new = look.colour(own, place);
                assert!(channels(new).iter().all(|v| (0.0..=1.0).contains(v)), "{name}: {new:?}");
                let (was, is) = (lightness(Look::default().colour(own, 0.0)), lightness(new));
                assert!(is < was + 0.01, "{name} at {place}: {own:06x} goes from {was:.3} up to {is:.3}");
                if [0xffffff, 0x808080].contains(&own) {
                    assert!((was - is).abs() < 0.01, "{name} at {place}: {own:06x} goes from {was:.3} to {is:.3}");
                }
            }
        }
    }
}

#[test]
fn a_light_and_strong_colour_stays_strong() {
    // The fern's yellow. No red or blue is as light as that, so it has to get darker to be seen as red or blue.
    for code in [0xff5a3c, 0x7fa8ff, 0x9a6bff, 0xff5f8f] {
        let c = channels(Look::codes(&[code]).hsl(62.0, 0.85, 0.62, 0.0));
        let strength = c.iter().copied().fold(0.0, f32::max) - c.iter().copied().fold(1.0, f32::min);
        assert!(strength > 0.33, "{code:06x} gives {c:?}");
    }
}

#[test]
fn hue_comes_from_the_palette() {
    let blue = Look::codes(&[0x2f9dff]).colour(0xff5a3c, 0.0);
    assert!(blue.b > blue.r + 0.2, "{blue:?}");
    let blue = Look::codes(&[0x2f9dff]).hsl(38.0, 0.95, 0.7, 0.0);
    assert!(blue.b > blue.r + 0.2, "{blue:?}");
}

#[test]
fn codes_follow_each_other_along_the_figure() {
    let look = Look::codes(&[0xff0000, 0x00ff00, 0x0000ff]);
    let strongest = |place: f64| {
        let c = channels(look.colour(0x808080, place));
        (0..3).max_by(|a, b| c[*a].total_cmp(&c[*b])).unwrap()
    };
    assert_eq!([0.0, 0.5, 1.0].map(strongest), [0, 1, 2]);
}

#[test]
fn grey_codes_give_grey() {
    for code in [0x808080, 0x000000, 0xffffff] {
        let [r, g, b] = channels(Look::codes(&[code]).colour(0xff5a3c, 0.0));
        assert!((r - g).abs() < 0.01 && (g - b).abs() < 0.01 && r > 0.4, "{code:06x}: {r} {g} {b}");
    }
}

#[test]
fn pale_stays_pale() {
    let pale = Look::palette("ember").unwrap().colour(0xe9fdff, 0.0);
    assert!(channels(pale).iter().all(|v| *v > 0.8), "{pale:?}");
}

/// All six figures of one song.
fn figures(look: Look) -> [(&'static str, Box<dyn Scene>); 6] {
    let mut song = timing(strums((0..90).map(|i| 0.1 + i as f64 * 0.11)), 10.0);
    let frames = (10.0 * frame_rate()) as usize;
    song.pitches = (0..frames).map(|i| std::array::from_fn(|k| 0.5 + 0.5 * (k as f32 * 0.3 + i as f32 * 0.02).sin())).collect();
    [
        ("ring", Box::new(Ring::from_timing(&song, look.clone()))),
        ("curl", Box::new(Curl::from_timing(&song, look.clone()))),
        ("unfurl", Box::new(Unfurl::from_timing(&song, look.clone()))),
        ("fern", Box::new(Fern::from_timing(&song, look.clone()))),
        ("circles", Box::new(Circles::from_timing(&song, look.clone()))),
        ("one-line", Box::new(OneLine::from_timing(&song, look).unwrap())),
    ]
}

/// The sum of blue, green and red over a picture.
fn sums(scene: &dyn Scene) -> [u64; 3] {
    let pixels = picture(scene, 5.0, DRAFT);
    std::array::from_fn(|c| pixels.iter().skip(c).step_by(4).map(|v| *v as u64).sum())
}

#[test]
fn every_figure_takes_its_colours() {
    for ((name, blue), (_, red)) in figures(Look::codes(&[0x2f9dff])).iter().zip(&figures(Look::codes(&[0xff5a3c]))) {
        let ([b, _, r], [b2, _, r2]) = (sums(&**blue), sums(&**red));
        println!("{name}: blue {b} over {r}, red {r2} over {b2}");
        assert!(b > r && r2 > b2, "{name}");
    }
}

#[test]
fn a_figure_without_a_hue_is_grey_and_still_seen() {
    for code in [0x000000, 0x808080, 0xffffff] {
        for (name, scene) in &figures(Look::codes(&[code])) {
            let pixels = picture(&**scene, 5.0, DRAFT);
            let lit = pixels.as_chunks::<4>().0.iter().filter(|p| p[1] > 60).count();
            assert!(lit > 20, "{name} in #{code:06x}: {lit} lit pixels");
            let tinted = pixels.as_chunks::<4>().0.iter().filter(|p| p[0].abs_diff(p[2]) > 6).count();
            assert_eq!(tinted, 0, "{name} in #{code:06x}");
        }
    }
}
