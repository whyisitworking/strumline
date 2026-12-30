use strumline::timeline::{Piece, Slot, Song, Timeline};

/// Numbers that look random and are the same every run.
struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (self.0 >> 33) % n
    }
}

fn song(name: &str, end: f64, join: f64) -> Song {
    Song { name: name.into(), end, join, moves: false }
}

/// A song in another scene than the one before it.
fn moved(name: &str, end: f64, join: f64) -> Song {
    Song { moves: true, ..song(name, end, join) }
}

/// Songs that are long enough for their joins of 1 to 20 seconds, in one scene or in several. Some have only just enough.
fn playlist(random: &mut Random) -> Vec<Song> {
    let joins: Vec<f64> = (0..=1 + random.below(6)).map(|_| 1.0 + random.below(191) as f64 / 10.0).collect();
    let moves: Vec<bool> = joins.iter().map(|_| random.below(2) == 0).collect();
    (0..joins.len() - 1)
        .map(|i| {
            let before = if i == 0 { 0.0 } else { joins[i] * if moves[i] { 4.0 / 14.5 } else { 0.5 } };
            let after = if i + 2 == joins.len() { 0.0 } else { joins[i + 1] * if moves[i + 1] { 12.0 / 14.5 } else { 0.5 } };
            let least = (before + after).max(1.0) + 0.05;
            let more = match random.below(4) {
                0 => random.below(150) as f64 / 100.0,
                // Close to where a piece is cut.
                1 => (30.0_f64 * (1 + random.below(3)) as f64 - least + after + random.below(300) as f64 / 100.0 - 1.5).max(0.0),
                _ => random.below(20_000) as f64 / 100.0,
            };
            Song { moves: moves[i], ..song(&format!("{i}.wav"), least + more, joins[i]) }
        })
        .collect()
}

fn piece(first: usize, frames: usize, songs: &[usize]) -> Piece {
    Piece { first, frames, songs: songs.to_vec() }
}

#[test]
fn three_songs_with_two_joins() {
    let songs = [song("a", 20.0, 9.0), song("b", 20.01, 4.0), song("c", 10.0, 6.0)];
    let timeline = Timeline::new(&songs, 60).unwrap();
    assert_eq!(timeline.fps, 60);
    assert_eq!(
        timeline.slots,
        [
            Slot { start: 0, frames: 1200, join: 0, before: 0, after: 120 },
            Slot { start: 1200, frames: 1201, join: 240, before: 120, after: 180 },
            Slot { start: 2401, frames: 600, join: 360, before: 180, after: 0 },
        ]
    );
    assert_eq!(timeline.frames(), 3001);
    assert_eq!(
        timeline.pieces(),
        [piece(0, 1080, &[0]), piece(1080, 240, &[0, 1]), piece(1320, 901, &[1]), piece(2221, 360, &[1, 2]), piece(2581, 420, &[2])]
    );
    assert_eq!(timeline.strength(0, 0.0), 1.0);
    assert_eq!(timeline.strength(0, 20.0), 0.5);
    assert_eq!(timeline.strength(1, 20.0), 0.5);
    assert_eq!(timeline.strength(2, 20.0), 0.0);
    assert_eq!(timeline.inside(1, 25.0), 5.0);
    assert_eq!(timeline.inside(1, 18.0), -2.0);
}

#[test]
fn another_scene_comes_slowly_and_starts_before_the_song_is_over() {
    let songs = [song("a", 20.0, 4.0), moved("b", 30.0, 14.5), song("c", 10.0, 4.0)];
    let timeline = Timeline::new(&songs, 60).unwrap();
    // 12 s of the first song and 4 s of the second, 1.5 s of them together: 14.5 s in all.
    assert_eq!(
        timeline.slots,
        [
            Slot { start: 0, frames: 1200, join: 0, before: 0, after: 720 },
            Slot { start: 1110, frames: 1800, join: 870, before: 240, after: 120 },
            Slot { start: 2910, frames: 600, join: 240, before: 120, after: 0 },
        ]
    );
    assert_eq!(timeline.frames(), 3510);
    assert_eq!(timeline.pieces()[..3], [piece(0, 480, &[0]), piece(480, 870, &[0, 1]), piece(1350, 1440, &[1])]);
    // The scenes are equal in the middle of the change, and the figures change places in the middle of what both songs have.
    let seen = |frame: f64| [0, 1].map(|song| timeline.strength(song, frame / 60.0));
    assert_eq!([seen(480.0), seen(915.0), seen(1350.0)], [[1.0, 0.0], [0.5, 0.5], [0.0, 1.0]]);
    let alone = |frame: f64| [0, 1].map(|song| timeline.alone(song, frame / 60.0));
    assert_eq!([alone(480.0), alone(1155.0), alone(1350.0)], [[1.0, 0.0], [0.0, 0.0], [0.0, 1.0]]);
    assert!(alone(1150.0)[0] > 0.0 && alone(1160.0)[1] > 0.0);
}

#[test]
fn two_figures_are_never_there_at_once() {
    let mut random = Random(4);
    for n in 0..200 {
        let songs = playlist(&mut random);
        let fps = if n % 2 == 0 { 30 } else { 60 };
        let timeline = Timeline::new(&songs, fps).unwrap();
        for frame in 0..timeline.frames() {
            let t = frame as f64 / fps as f64;
            let there: Vec<usize> = (0..songs.len()).filter(|&i| timeline.alone(i, t) > 0.0).collect();
            assert!(there.len() <= 1, "playlist {n}, frame {frame}: {there:?}");
            // A figure is there only while its scene is.
            assert!(there.iter().all(|&i| timeline.strength(i, t) > 0.0), "playlist {n}, frame {frame}: {there:?}");
        }
    }
}

#[test]
fn a_long_song_is_cut_every_30_seconds_of_its_own_time() {
    let timeline = Timeline::new(&[song("a", 10.0, 4.0), song("b", 70.0, 4.0)], 60).unwrap();
    assert_eq!(
        timeline.pieces(),
        [piece(0, 480, &[0]), piece(480, 240, &[0, 1]), piece(720, 1680, &[1]), piece(2400, 1800, &[1]), piece(4200, 600, &[1])]
    );
}

#[test]
fn less_than_a_second_left_over_goes_to_the_piece_before() {
    // After a cut.
    let timeline = Timeline::new(&[song("a", 60.5, 4.0)], 60).unwrap();
    assert_eq!(timeline.pieces(), [piece(0, 1800, &[0]), piece(1800, 1830, &[0])]);
    // Between two joins.
    let songs = [song("a", 10.0, 4.0), song("b", 4.5, 4.0), song("c", 10.0, 4.0)];
    let timeline = Timeline::new(&songs, 60).unwrap();
    assert_eq!(timeline.pieces(), [piece(0, 480, &[0]), piece(480, 270, &[0, 1]), piece(750, 240, &[1, 2]), piece(990, 480, &[2])]);
    // At the very start there is no piece before, so it goes to the one after.
    let timeline = Timeline::new(&[song("a", 2.5, 4.0), song("b", 10.0, 4.0)], 60).unwrap();
    assert_eq!(timeline.pieces(), [piece(0, 270, &[0, 1]), piece(270, 480, &[1])]);
}

#[test]
fn pieces_cover_every_frame_once() {
    let mut random = Random(1);
    for n in 0..2_000 {
        let songs = playlist(&mut random);
        let fps = if n % 2 == 0 { 30 } else { 60 };
        let timeline = Timeline::new(&songs, fps).unwrap();
        let mut next = 0;
        for p in timeline.pieces() {
            assert_eq!(p.first, next, "playlist {n}: {p:?}");
            assert!((fps as usize..=31 * fps as usize).contains(&p.frames), "playlist {n}: {p:?}");
            assert!((1..=2).contains(&p.songs.len()), "playlist {n}: {p:?}");
            for (i, slot) in timeline.slots.iter().enumerate() {
                let seen = (p.first..p.first + p.frames).any(|f| timeline.strength(i, f as f64 / fps as f64) > 0.0);
                assert!(!seen || p.songs.contains(&i), "playlist {n}: {p:?} leaves out {slot:?}");
            }
            next += p.frames;
        }
        assert_eq!(next, timeline.frames(), "playlist {n}");
    }
}

#[test]
fn another_join_changes_only_the_pieces_beside_it() {
    let mut random = Random(2);
    for _ in 0..500 {
        let count = 3 + random.below(4) as usize;
        let mut songs: Vec<Song> = (0..count).map(|i| song(&format!("{i}"), 21.0 + random.below(20_000) as f64 / 100.0, 4.0)).collect();
        let old = Timeline::new(&songs, 60).unwrap();
        let changed = 1 + random.below(count as u64 - 1) as usize;
        songs[changed].join = 1.0 + random.below(10) as f64;
        let new = Timeline::new(&songs, 60).unwrap();
        for (one, other) in [(&old, &new), (&new, &old)] {
            let pieces = one.pieces();
            let at = one.slots[changed].start;
            let join = pieces.iter().position(|p| p.first <= at && at < p.first + p.frames).unwrap();
            let others = other.pieces();
            for (n, p) in pieces.iter().enumerate() {
                // A short rest between a cut and the join can become less than a second, and then the piece before takes it.
                let beyond_a_rest = n + 2 == join && pieces[n + 1].frames < 6 * 60;
                let beside = n.abs_diff(join) <= 1 || beyond_a_rest;
                assert!(others.contains(p) || beside, "join of song {changed}: {p:?} changed too");
            }
        }
    }
}

#[test]
fn a_rest_under_a_second_changes_the_piece_before_it() {
    let pieces = |join| Timeline::new(&[song("a", 33.0, 4.0), song("b", 10.0, join)], 60).unwrap().pieces();
    assert_eq!(pieces(4.0)[..2], [piece(0, 1800, &[0]), piece(1800, 60, &[0])]);
    assert_eq!(pieces(5.0)[0], piece(0, 1830, &[0]));
}

#[test]
fn strengths_add_up_to_one() {
    // The plan asks for steps under 0.02. `draw::ease` is at most 1.5 times as steep as a straight line, so a join has to
    // be 75 frames long for that: 2.5 s at 30 a second, 1.25 s at 60. A shorter join steps by up to 1.5 / its frames.
    let mut random = Random(3);
    for n in 0..100 {
        let songs = playlist(&mut random);
        let fps = if n % 2 == 0 { 30 } else { 60 };
        let timeline = Timeline::new(&songs, fps).unwrap();
        let shortest = timeline.slots.iter().skip(1).map(|s| s.join).min().unwrap_or(usize::MAX);
        let most = (1.5 / shortest as f64 + 1e-9).max(0.02);
        let mut last: Vec<f64> = (0..songs.len()).map(|i| timeline.strength(i, 0.0)).collect();
        for frame in 0..timeline.frames() {
            let now: Vec<f64> = (0..songs.len()).map(|i| timeline.strength(i, frame as f64 / fps as f64)).collect();
            assert!((now.iter().sum::<f64>() - 1.0).abs() < 1e-9, "playlist {n}, frame {frame}: {now:?}");
            for (a, b) in last.iter().zip(&now) {
                assert!((a - b).abs() < most, "playlist {n}, frame {frame}: {a} to {b}");
            }
            last = now;
        }
    }
}

#[test]
fn a_join_of_four_seconds_changes_gently() {
    let timeline = Timeline::new(&[song("a", 10.0, 4.0), song("b", 10.0, 4.0)], 30).unwrap();
    for frame in 1..timeline.frames() {
        let step = timeline.strength(1, frame as f64 / 30.0) - timeline.strength(1, (frame - 1) as f64 / 30.0);
        assert!((0.0..0.02).contains(&step), "frame {frame}: {step}");
    }
}

#[test]
fn a_song_shorter_than_its_joins_is_refused_by_name() {
    let songs = [song("a.wav", 10.0, 4.0), song("b.wav", 3.2, 4.0), song("c.wav", 10.0, 4.0)];
    let refusal = Timeline::new(&songs, 60).err().unwrap().to_string();
    assert_eq!(refusal, "b.wav is 3.2 s long, but its joins need 4.0 s. Use a longer part, or a smaller join=");
    // The length is rounded down, so that it never looks long enough.
    let songs = [song("a.wav", 1.96, 4.0), song("b.wav", 10.0, 4.0)];
    let refusal = Timeline::new(&songs, 60).err().unwrap().to_string();
    assert!(refusal.starts_with("a.wav is 1.9 s long, but its joins need 2.0 s."), "{refusal}");
    // Just long enough, also twice the same song.
    assert!(Timeline::new(&[song("a.wav", 2.0, 4.0), song("a.wav", 2.0, 4.0)], 60).is_ok());
}
