mod common;
use common::RATE;
use strumline::loudness::{PITCHES, hear};

#[test]
fn every_hit_glows_as_hard_as_it_sounds() {
    // A bass drum every half second, every other one soft, over a steady hum.
    let mut sound: Vec<f32> =
        (0..(10.0 * RATE) as usize).map(|i| 0.05 * (i as f64 / RATE * 330.0 * std::f64::consts::TAU).sin() as f32).collect();
    for n in 0..19 {
        for i in 0..(0.15 * RATE) as usize {
            let s = i as f64 / RATE;
            sound[((0.5 + n as f64 * 0.5) * RATE) as usize + i] +=
                ([0.8, 0.3][n % 2] * (-s * 25.0).exp() * (s * 60.0 * std::f64::consts::TAU).sin()) as f32;
        }
    }
    let (punch, _) = hear(&sound);
    let most = |from: f64, to: f64| punch[(from * 100.227) as usize..(to * 100.227) as usize].iter().copied().fold(0.0, f32::max);
    for n in 0..19 {
        let t = 0.5 + n as f64 * 0.5;
        let (hit, rest) = (most(t, t + 0.06), most(t + 0.4, t + 0.45));
        assert!(rest < 0.2, "{t} s still glows at {rest}");
        assert!(if n % 2 == 0 { hit > 0.85 } else { (0.2..0.7).contains(&hit) }, "{t} s glows at {hit}");
    }
}

#[test]
fn each_pitch_lights_its_own_bar() {
    let mut sound = vec![0.0f32; (4.0 * RATE) as usize];
    for i in (2.0 * RATE) as usize..(2.5 * RATE) as usize {
        sound[i] = 0.5 * (i as f64 / RATE * 1000.0 * std::f64::consts::TAU).sin() as f32;
    }
    let (_, pitches) = hear(&sound);
    let frame = pitches[225];
    let top = (0..PITCHES).max_by(|a, b| frame[*a].total_cmp(&frame[*b])).unwrap();
    let wanted = ((1000.0f32 / 40.0).ln() / (9000.0f32 / 40.0).ln() * PITCHES as f32) as usize;
    assert!(top.abs_diff(wanted) <= 1, "bar {top}, not {wanted}");
    assert!(pitches[100].iter().all(|v| *v == 0.0));
}

#[test]
fn silence_stays_dark() {
    let (punch, pitches) = hear(&vec![0.0; RATE as usize]);
    assert!(punch.iter().all(|v| *v == 0.0) && pitches.iter().flatten().all(|v| *v == 0.0));
}
