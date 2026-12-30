mod common;
use common::*;
use std::path::{Path, PathBuf};
use strumline::audio::{Part, encode_m4a, parse_time};
use strumline::clicks::add_clicks;
use strumline::strums::Strum;
use strumline::timing::*;

fn song(dir: &Path, name: &str, gap: f64, end: f64) -> PathBuf {
    let times: Vec<f64> = (1..).map(|i| i as f64 * gap).take_while(|t| *t < end - 0.5).collect();
    let file = dir.join(name);
    encode_m4a(&plucks(&times, end), 22_050, 1, &file).unwrap();
    file
}

#[test]
fn saved_timings_are_reused_only_for_the_same_request() {
    let dir = folder("reuse");
    let file = song(&dir, "a song.m4a", 0.3, 12.0);
    let all = Part::default();
    assert!(!listen(&file, &all, None, false).unwrap().1);
    let json = dir.join("a song.timing.json");
    let mut edited: Timing = serde_json::from_reader(std::fs::File::open(&json).unwrap()).unwrap();
    edited.strums[0] = Strum(0.123, 0.5);
    std::fs::write(&json, serde_json::to_string(&edited).unwrap()).unwrap();
    let (t, saved) = listen(&file, &all, None, false).unwrap();
    assert!(saved && t.strums[0] == Strum(0.123, 0.5), "hand edits are kept");

    let part = Part { from: 2.0, to: Some(9.5) };
    let (p, saved) = listen(&file, &part, None, false).unwrap();
    assert!(!saved && (p.end - 7.5).abs() < 0.05 && dir.join("a song-0m02-0m09.500.timing.json").exists());
    assert!(listen(&file, &all, None, false).unwrap().1, "a part does not replace the whole song");
    assert!(!listen(&file, &all, Some(&file), false).unwrap().1, "another strum track");
    assert!(!listen(&file, &all, None, true).unwrap().1, "asked to listen again");
    song(&dir, "a song.m4a", 0.4, 14.0);
    assert!(!listen(&file, &all, None, false).unwrap().1, "the song changed");
    assert!(dir.join("a song.timing.json.bak").exists(), "the replaced timings are kept");
    std::fs::write(&json, "{oops").unwrap();
    assert!(listen(&file, &all, None, false).unwrap_err().to_string().contains("--listen-again"));
}

#[test]
fn times_are_read_back_exactly() {
    // One that is off in its last digit is another part of the song, so its saved timings would never be used again.
    for (minute, hundredth) in (0..10).flat_map(|m| (0..6000).map(move |h| (m, h))) {
        let time = parse_time(&format!("{minute}:{}", hundredth as f64 / 100.0)).unwrap();
        let text = serde_json::to_string(&time).unwrap();
        assert_eq!(serde_json::from_str::<f64>(&text).unwrap(), time);
    }
}

#[test]
fn one_song_is_heard_by_one_at_a_time() {
    let dir = folder("together");
    let file = song(&dir, "song.m4a", 0.3, 30.0);
    let start = std::sync::Barrier::new(2);
    let hear = || {
        start.wait();
        listen(&file, &Part::default(), None, false).unwrap()
    };
    let (first, second) = std::thread::scope(|scope| {
        let other = scope.spawn(hear);
        (hear(), other.join().unwrap())
    });
    assert!(first.1 != second.1, "one listens, and the other uses what it saved");
    assert_eq!(first.0.strums, second.0.strums);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "the song and its timings");
}

#[test]
fn edits_made_by_hand_are_never_lost() {
    let dir = folder("backups");
    let file = song(&dir, "song.m4a", 0.3, 12.0);
    let json = dir.join("song.timing.json");
    let read = |ending: &str| std::fs::read_to_string(dir.join(format!("song.timing.json{ending}"))).unwrap();
    let again = || assert!(!listen(&file, &Part::default(), None, true).unwrap().1);
    let files = || std::fs::read_dir(&dir).unwrap().count();
    again();
    let heard = read("");
    again();
    assert_eq!(files(), 2, "nothing changed, so nothing is kept");
    for (edit, count) in [("first", 3), ("second", 4), ("first", 4), ("second", 4)] {
        std::fs::write(&json, edit).unwrap();
        again();
        assert_eq!((read(""), read(".bak")), (heard.clone(), "first".into()));
        assert_eq!(files(), count, "after the {edit} edit");
    }
    assert_eq!(read(".bak2"), "second");
}

#[test]
fn a_song_of_any_length_works() {
    let long = song(&folder("long"), "long.m4a", 0.5, 400.0);
    let timing = listen(&long, &Part::default(), None, false).unwrap().0;
    assert!((timing.end - 400.0).abs() < 0.1 && timing.strums.last().unwrap().0 > 390.0, "{}", timing.end);
}

#[test]
fn songs_that_cannot_work_say_why() {
    let dir = folder("refuse");
    let why = |f: &Path, p: Part, s: Option<&Path>| format!("{:#}", listen(f, &p, s, false).unwrap_err());
    let long = song(&dir, "long.m4a", 0.5, 200.0);
    assert!(why(&long, Part { from: 5.0, to: Some(4.0) }, None).contains("later"));
    assert!(why(&long, Part { from: 500.0, to: None }, None).contains("less than a second"));
    let quiet = dir.join("quiet.m4a");
    encode_m4a(&vec![0.0; 220_500], 22_050, 1, &quiet).unwrap();
    assert!(why(&quiet, Part::default(), None).contains("No strums"));
    let short = song(&dir, "short.m4a", 0.3, 10.0);
    let other = song(&dir, "other.m4a", 0.3, 15.0);
    assert!(why(&short, Part::default(), Some(&other)).contains("same recording"));
    assert!(why(&dir.join("gone.m4a"), Part::default(), None).contains("gone.m4a"));
}

#[test]
fn clicks_start_on_the_strum_and_never_clip() {
    let mut x = vec![0.0; 48_000 * 2];
    add_clicks(&mut x, 48_000, 2, &[Strum(0.5, 1.0), Strum(0.9999, 0.0)]);
    let first = x.iter().position(|s| *s != 0.0).unwrap() / 2;
    assert!((first as f64 / 48_000.0 - 0.5).abs() < 0.001);
    let mut loud = vec![1.4; 48_000];
    add_clicks(&mut loud, 48_000, 1, &[Strum(0.2, 1.0)]);
    assert!(loud.iter().all(|s| s.abs() <= 1.0) && loud.iter().filter(|s| **s >= 0.9999).count() <= 1, "not cut off");
}

fn wav(file: &Path, samples: &[f32]) {
    let data: Vec<u8> = samples.iter().flat_map(|s| ((s * 32767.0) as i16).to_le_bytes()).collect();
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    out.extend(22_050u32.to_le_bytes());
    out.extend(44_100u32.to_le_bytes());
    out.extend(b"\x02\0\x10\0data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    std::fs::write(file, out).unwrap();
}

#[test]
fn a_replaced_song_of_the_same_size_is_noticed() {
    let dir = folder("same-size");
    let file = dir.join("song.wav");
    wav(&file, &plucks(&[1.0, 2.0, 3.0, 4.0], 10.0));
    let first = listen(&file, &Part::default(), None, false).unwrap().0;
    wav(&file, &plucks(&[1.5, 2.5, 6.0], 10.0));
    let (second, saved) = listen(&file, &Part::default(), None, false).unwrap();
    assert!(!saved && second.strums != first.strums);
}

#[test]
fn a_strum_on_the_cut_is_kept_and_a_ringing_note_is_not_a_strum() {
    let dir = folder("cut");
    let file = dir.join("song.wav");
    wav(&file, &plucks(&[1.0, 2.0, 3.0, 4.0, 5.0], 8.0));
    let starts = |from: f64| listen(&file, &Part { from, to: None }, None, false).unwrap().0.strums.iter().map(|s| s.0).collect::<Vec<_>>();
    let (on, ringing) = (starts(2.0), starts(2.15));
    assert!(on.len() == 4 && on[0] < 0.02, "{on:?}");
    assert!(ringing.len() == 3 && (ringing[0] - 0.85).abs() < 0.02, "{ringing:?}");
}

#[test]
fn edits_survive_a_run_with_another_strum_track() {
    let dir = folder("two-tracks");
    let (file, guitar) = (dir.join("song.wav"), dir.join("guitar.wav"));
    wav(&file, &plucks(&[1.0, 2.0, 3.0], 6.0));
    wav(&guitar, &plucks(&[1.0, 2.0, 4.0], 6.0));
    listen(&file, &Part::default(), None, false).unwrap();
    let json = dir.join("song.timing.json");
    let before = std::fs::read(&json).unwrap();
    let from_guitar = listen(&file, &Part::default(), Some(&guitar), false).unwrap().0;
    assert!((from_guitar.strums[2].0 - 4.0).abs() < 0.02);
    assert!(dir.join("song+guitar.timing.json").exists());
    assert_eq!(std::fs::read(&json).unwrap(), before);
}
