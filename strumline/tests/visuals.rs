mod common;
use common::{approved, same_as_sketch, strums, timing};
use strumline::circles::Circles;
use strumline::curl::Curl;
use strumline::draw::Scene;
use strumline::fern::Fern;
use strumline::unfurl::Unfurl;
use strumline::video::{DRAFT, picture};

#[test]
fn unfurl_looks_like_its_sketch() {
    same_as_sketch(&*approved("unfurl"), "unfurl", 0);
}

#[test]
fn the_curl_looks_like_its_sketch() {
    same_as_sketch(&*approved("curl"), "fold", 0);
}

#[test]
fn the_fern_looks_like_its_sketch() {
    same_as_sketch(&*approved("fern"), "fern", 0);
}

#[test]
fn circles_looks_like_its_sketch() {
    same_as_sketch(&*approved("circles"), "wheels", 0);
}

#[test]
fn the_ring_looks_as_approved() {
    same_as_sketch(&*approved("ring"), "ring", 0);
}

#[test]
fn the_curl_follows_how_full_the_music_is() {
    // Quiet, then full, then in between.
    let mut song = timing(strums((0..500).map(|i| i as f64 * 0.24)), 120.0);
    for (i, e) in song.energy.iter_mut().enumerate() {
        *e = if i < 400 {
            0.05
        } else if i < 800 {
            1.0
        } else {
            0.5
        };
    }
    let curl = Curl::from_timing(&song, 0.0);
    let at = [0.0, 25.0, 60.0, 100.0, 119.5].map(|t| curl.angle(t));
    println!("angles {at:.0?}");
    assert!(at[0] < 5.0 && (10.0..20.0).contains(&at[1]) && (90.0..99.5).contains(&at[2]) && (50.0..60.0).contains(&at[3]) && at[4] < 5.0);
    let fastest = (0..1199).map(|i| (curl.angle((i + 1) as f64 / 10.0) - curl.angle(i as f64 / 10.0)).abs() * 10.0).fold(0.0, f64::max);
    println!("fastest {fastest:.1} degrees a second");
    assert!(fastest < 25.0, "it snaps shut at {fastest} degrees a second");
}

#[test]
fn the_curl_never_snaps_shut_in_a_short_song() {
    for end in [1.0, 5.0, 10.0, 30.0, 60.0, 180.0, 400.0] {
        let mut song = timing(strums((0..(end * 4.0) as usize).map(|i| i as f64 * 0.24)), end);
        song.energy.fill(1.0);
        let curl = Curl::from_timing(&song, 0.0);
        let angles: Vec<f64> = (0..=(end * 10.0) as usize).map(|i| curl.angle(i as f64 / 10.0)).collect();
        let fastest = angles.windows(2).map(|a| (a[1] - a[0]).abs() * 10.0).fold(0.0, f64::max);
        let tightest = angles.iter().copied().fold(0.0, f64::max);
        println!("{end} s: {fastest:.1} degrees a second, up to {tightest:.0}");
        assert!(fastest < 15.0 && angles[angles.len() - 1] < 5.0);
        assert!(end < 25.0 || tightest > 95.0);
    }
}

#[test]
fn unfurl_opens_as_the_music_fills() {
    let height = |energy: f32| {
        let mut song = timing(vec![], 10.0);
        song.energy.fill(energy);
        let pixels = picture(&Unfurl::from_timing(&song, 0.0), 5.0, DRAFT);
        pixels.as_chunks::<{ 540 * 4 }>().0.iter().filter(|row| row.iter().enumerate().any(|(i, v)| i % 4 < 3 && *v > 40)).count()
    };
    let (quiet, full) = (height(0.0), height(1.0));
    println!("{quiet} and {full} pixels high");
    assert!(full > quiet + 30);
}

#[test]
fn flowers_take_about_23_seconds() {
    for (end, flowers) in [(5.0, 1.0), (30.0, 1.0), (34.0, 2.0), (47.0, 2.0), (56.0, 3.0), (179.2, 8.0)] {
        let circles = Circles::from_timing(&timing(vec![], end), 0.0);
        // The light is back at the top after every flower.
        let tops = (1..(end * 100.0) as usize).filter(|i| {
            let y = |i: usize| circles.wheels(i as f64 / 100.0)[4][1];
            y(*i) < 194.05 && y(*i) <= y(i - 1) && y(*i) < y(i + 1)
        });
        assert_eq!(tops.count() as f64, flowers - 1.0, "{end} s");
    }
}

/// All four visuals of one song.
fn all(song: &strumline::timing::Timing, turn: f64) -> [Box<dyn Scene>; 4] {
    [
        Box::new(Unfurl::from_timing(song, turn)),
        Box::new(Curl::from_timing(song, turn)),
        Box::new(Fern::from_timing(song, turn)),
        Box::new(Circles::from_timing(song, turn)),
    ]
}

#[test]
fn every_visual_answers_the_strums() {
    let (with, without) = (all(&timing(strums([4.8]), 10.0), 0.0), all(&timing(vec![], 10.0), 0.0));
    for (n, (a, b)) in with.iter().zip(&without).enumerate() {
        let (a, b) = (picture(&**a, 5.0, DRAFT), picture(&**b, 5.0, DRAFT));
        let changed = a.as_chunks::<4>().0.iter().zip(b.chunks_exact(4)).filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 40)).count();
        println!("visual {n}: {changed} pixels");
        assert!(changed > 100, "visual {n}: only {changed} pixels change");
    }
}

#[test]
fn every_colour_can_be_turned() {
    // A third of the way round, red becomes green, green becomes blue and blue becomes red.
    let song = timing(strums([1.0, 2.0, 3.0, 4.0, 4.8]), 10.0);
    for (n, (plain, turned)) in all(&song, 0.0).iter().zip(all(&song, 120.0)).enumerate() {
        let (a, b) = (picture(&**plain, 5.0, DRAFT), picture(&*turned, 5.0, DRAFT));
        let off = a
            .as_chunks::<4>()
            .0
            .iter()
            .zip(b.chunks_exact(4))
            .flat_map(|(a, b)| [a[2].abs_diff(b[1]), a[1].abs_diff(b[0]), a[0].abs_diff(b[2])])
            .max();
        assert!(off <= Some(2), "visual {n}: {off:?}");
    }
}

#[test]
fn the_last_flower_closes_as_the_song_ends() {
    for end in [12.0, 47.0, 100.0, 179.2] {
        let circles = Circles::from_timing(&timing(strums([0.5, 1.0]), end), 0.0);
        let [x, y] = circles.wheels(end - 1e-6)[4];
        assert!((x - 270.0).abs() < 0.1 && (y - (430.0 - 236.0)).abs() < 0.1, "{end} s: the light ends at {x}, {y}");
    }
}

#[test]
fn any_song_can_be_drawn() {
    // No strums at all, strums on the very first and last moment, and very fast playing.
    for (list, end) in [(vec![], 5.0), (vec![0.0, 0.0, 8.0], 8.0), ((0..400).map(|i| i as f64 * 0.05).collect(), 20.0)] {
        let song = timing(strums(list), end);
        for (n, scene) in all(&song, 90.0).iter().enumerate() {
            for t in [0.0, 0.01, end / 2.0, end] {
                let pixels = picture(&**scene, t, DRAFT);
                let lit = pixels.as_chunks::<4>().0.iter().filter(|p| p[..3].iter().any(|v| *v > 60)).count();
                assert!(lit > 20 && lit < 540 * 960 / 3, "visual {n} at {t} of {end} s: {lit} lit pixels");
            }
        }
    }
}
