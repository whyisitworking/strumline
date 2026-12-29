mod common;
use strumline::audio::*;

#[test]
fn times_are_read() {
    assert_eq!(parse_time("1:05.5").unwrap(), 65.5);
    assert_eq!(parse_time("20").unwrap(), 20.0);
    for bad in ["-3", "abc", "1:60", "", "1:", "inf", "1.5:10"] {
        assert!(parse_time(bad).is_err(), "{bad}");
    }
}

#[test]
fn sound_survives_the_round_trip_whatever_the_name() {
    let dir = common::folder("round-trip");
    let tone: Vec<f32> = (0..96_000).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.5).collect();
    let file = dir.join("-a 'b' c.m4a");
    encode_m4a(&tone, 48_000, 1, &file).unwrap();
    let whole = decode(&file, 22_050, 1, &Part::default()).unwrap();
    assert!((whole.len() as f64 / 22_050.0 - 2.0).abs() < 0.05);
    let piece = decode(&file, 22_050, 1, &Part { from: 0.5, to: Some(1.5) }).unwrap();
    assert!((piece.len() as f64 / 22_050.0 - 1.0).abs() < 0.01);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no temporary file is left");
}

#[test]
fn unusable_files_are_named() {
    let dir = common::folder("unusable");
    let text = dir.join("notes.txt");
    std::fs::write(&text, "hello").unwrap();
    for f in [dir.join("gone.mp3"), text] {
        let e = decode(&f, 22_050, 1, &Part::default()).unwrap_err().to_string();
        assert!(e.contains(f.file_name().unwrap().to_str().unwrap()), "{e}");
    }
}
