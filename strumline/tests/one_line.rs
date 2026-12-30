mod common;
use common::{folder, same_as_sketch, save_png, strums, timing};
use strumline::figure::Figure;
use strumline::one_line::{Camera, OneLine};
use strumline::strums::Strum;
use strumline::video::{DRAFT, picture};

/// The song and camera of the approved sketch.
fn sketch() -> OneLine {
    let notes: serde_json::Value = serde_json::from_str(include_str!("notes.json")).unwrap();
    let pairs = |key: &str| -> Vec<(f64, f64)> {
        notes[key].as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect()
    };
    let (melody, end) = (pairs("mel"), notes["end"].as_f64().unwrap());
    let (lo, hi) = (notes["lo"].as_f64().unwrap(), notes["hi"].as_f64().unwrap());
    let note = |i: i64| ((melody[i.clamp(0, melody.len() as i64 - 1) as usize].1 - lo) / (hi - lo)).clamp(0.0, 1.0);
    let list = pairs("strum");
    let heights: Vec<f64> = list
        .iter()
        .map(|&(t, _)| {
            let i = (melody.partition_point(|m| m.0 <= t) as i64 - 1).clamp(0, melody.len() as i64 - 2);
            (note(i - 1) + 2.0 * note(i) + 2.0 * note(i + 1) + note(i + 2)) / 6.0
        })
        .collect();
    let strums: Vec<Strum> = list.iter().map(|&(t, s)| Strum(t, s as _)).collect();
    let camera = Camera { first: 66.0, zoom_for: 135.0, out_from: end - 22.0, out_for: 17.0, last: 7.7 };
    OneLine::new(&strums, &heights, end, &Figure::new(1, 6), camera, 0.0)
}

#[test]
fn it_looks_like_the_approved_sketch() {
    same_as_sketch(&sketch(), "line", 0);
}

#[test]
fn the_light_moves_smoothly_however_dense_the_strums() {
    for gap in [0.08, 0.15, 0.25, 0.9] {
        let end = (110.0f64 * gap + 6.0).max(25.0);
        let times = (0..).map(|i| 0.5 + i as f64 * gap + if i % 3 == 0 { 0.3 * gap } else { 0.0 }).take_while(|t| *t < end - 1.0);
        let line = OneLine::from_timing(&timing(strums(times), end), 0.0).unwrap();
        let spots: Vec<_> = (0..(end * 60.0) as usize).map(|i| line.light_at(i as f64 / 60.0)).collect();
        let step = |w: &[[f64; 2]]| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        let most = spots.windows(2).map(step).fold(0.0, f64::max);
        println!("a strum every {gap} s: at most {most:.1} of 540 between frames");
        assert!(most < 24.0, "{most}");
        assert!(spots.iter().all(|p| p[0] > 30.0 && p[0] < 510.0 && p[1] > 60.0 && p[1] < 800.0), "the light leaves the picture");
    }
}

#[test]
fn the_whole_figure_ends_inside_the_picture() {
    let even = |n: usize, from: f64, to: f64| strums((0..n).map(move |i| from + (to - from) * i as f64 / (n - 1) as f64));
    // Whole songs, a short part, and strums that run to the very end or stop long before it.
    for (list, end) in [
        (even(726, 0.5, 177.0), 179.0),
        (even(907, 0.2, 180.0), 180.0),
        (even(2000, 0.2, 399.0), 400.0),
        (even(100, 0.1, 25.0), 25.0),
        (even(300, 0.5, 60.0), 120.0),
    ] {
        let count = list.len();
        let line = OneLine::from_timing(&timing(list, end), 0.0).unwrap();
        assert!(line.along(end) > line.steps() as f64 - 1e-6, "{count} strums: the line is not finished");
        let pixels = picture(&line, end - 1.0 / 60.0, DRAFT);
        let lit: Vec<(usize, usize)> =
            pixels.chunks_exact(4).enumerate().filter(|(_, p)| p[..3].iter().any(|v| *v > 60)).map(|(i, _)| (i % 540, i / 540)).collect();
        let (left, right) = (lit.iter().map(|p| p.0).min().unwrap(), lit.iter().map(|p| p.0).max().unwrap());
        let (top, bottom) = (lit.iter().map(|p| p.1).min().unwrap(), lit.iter().map(|p| p.1).max().unwrap());
        println!("{count} strums, {} steps: {left} to {right} across, {top} to {bottom} down", line.steps());
        assert!(left >= 46 && right <= 494 && right - left > 300 && top > 134 && bottom < 700);
        save_png(&pixels, &folder(&format!("ending-{count}")).join("end.png"));
    }
}

#[test]
fn spare_corners_fall_in_the_pauses() {
    // 721 strums right up to the end still get the single 729-step figure, and every strum turns a corner on time.
    let times: Vec<f64> = (0..721).map(|i| 0.2 + i as f64 * 0.24 + if i > 400 { 3.0 } else { 0.0 }).collect();
    let end = times[720] + 0.3;
    let line = OneLine::from_timing(&timing(strums(times.clone()), end), 0.0).unwrap();
    assert_eq!(line.steps(), 729);
    assert!(times.iter().all(|t| (line.along(*t) - line.along(*t).round()).abs() < 1e-6), "a strum misses its corner");
    assert!(line.along(times[401]) - line.along(times[400]) > 4.0, "the long pause takes spare corners");
}

#[test]
fn empty_space_is_pure_black() {
    let pixels = picture(&sketch(), 178.0, DRAFT);
    assert!(pixels[..540 * 4 * 40].chunks_exact(4).all(|p| p == [0, 0, 0, 255]));
}

#[test]
fn too_few_strums_are_explained() {
    let error = OneLine::from_timing(&timing(strums((0..60).map(|i| i as f64)), 61.0), 0.0).err().unwrap();
    assert!(error.to_string().contains("at least 81 strums"), "{error}");
}

#[test]
fn the_camera_scales_with_the_song() {
    let camera = |end: f64| Camera::fit(end, &Figure::new(1, 6));
    let near = |a: f64, b: f64| (a - b).abs() < 0.1;
    let (long, short) = (camera(180.0), camera(30.0));
    assert!(near(long.zoom_for, 135.0) && near(long.out_from, 158.0) && near(long.out_for, 17.0));
    assert!(near(short.zoom_for, 22.5) && near(short.out_from, 19.0) && near(short.out_for, 8.0));
}

#[test]
fn crowded_and_immediate_strums_stay_calm() {
    let mut times: Vec<f64> = (0..200).map(|i| i as f64 * 0.2).collect();
    times.extend([20.0; 60]);
    times.sort_by(f64::total_cmp);
    let line = OneLine::from_timing(&timing(strums(times), 42.0), 0.0).unwrap();
    let spots: Vec<_> = (0..42 * 60).map(|i| line.light_at(i as f64 / 60.0)).collect();
    let most = spots.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).fold(0.0, f64::max);
    println!("crowded: at most {most:.1} of 540 between frames");
    assert!(most < 24.0, "{most}");
}
