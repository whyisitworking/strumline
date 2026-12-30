mod common;
use common::{Block, average, difference, folder, gpu, strums, timing};
use std::path::Path;
use std::process::Command;
use strumline::draw::Scene;
use strumline::fern::Fern;
use strumline::film::Film;
use strumline::ring::Ring;
use strumline::show::{InScene, OnBlack};
use strumline::stage::layout::{Page, Wish};
use strumline::stage::survey::Survey;
use strumline::stage::{Actor, Place, Stage};
use strumline::timeline::{Song, Timeline};
use strumline::video::{SOUND_RATE, Size, catch_stop, draw_pictures, save, stopped};

const SMALL: Size = Size { width: 640, height: 360, fps: 30 };
const TALL: Size = Size { width: 270, height: 480, fps: 30 };

/// Songs of 4 s each, with joins of 2 s.
fn songs(number: usize) -> Timeline {
    let songs: Vec<Song> = (0..number).map(|i| Song { name: format!("song {i}"), end: 4.0, join: 2.0 }).collect();
    Timeline::new(&songs, 30).unwrap()
}

/// The first join is from 3 s to 5 s.
const MIDDLE: f64 = 4.0;

#[test]
fn one_figure_on_black_is_passed_on_unchanged() {
    let figure = Fern::new(&strums([0.5, 1.0, 2.0]), 4.0, 0.0);
    let timeline = songs(1);
    let film = OnBlack { timeline: &timeline, figures: vec![(0, &figure)] };
    for t in [0.0, 0.7, 2.01, 3.9] {
        assert!(film.picture(t, TALL) == figure.picture(t, TALL), "at {t} s");
    }
    assert!(!film.has_grain());
}

#[test]
fn a_join_on_black_adds_light() {
    // The second figure is lit only from the start of its own song.
    let left = Block::new(0.0, 0.0, 270.0, 960.0);
    let right = Block { from: 0.0, ..Block::new(270.0, 0.0, 540.0, 960.0) };
    let both = Block::new(0.0, 0.0, 540.0, 960.0);
    let timeline = songs(2);
    let film = OnBlack { timeline: &timeline, figures: vec![(0, &left), (1, &right)] };
    let at = |film: &OnBlack, t: f64, x: usize| film.picture(t, TALL)[(240 * 270 + x) * 4];
    // Half of the light is 186 of 255 on the screen.
    assert_eq!((at(&film, MIDDLE, 60), at(&film, MIDDLE, 200)), (186, 186));
    assert_eq!((at(&film, MIDDLE - 0.5, 60), at(&film, MIDDLE - 0.5, 200)), (236, 0));
    assert_eq!((at(&film, 1.0, 60), at(&film, 1.0, 200)), (255, 0));
    assert_eq!((at(&film, 6.0, 60), at(&film, 6.0, 200)), (0, 255));
    // The same light from both figures adds up to all of it.
    let same = OnBlack { timeline: &timeline, figures: vec![(0, &both), (1, &both)] };
    for i in 90..=150 {
        assert!(at(&same, i as f64 / 30.0, 100) >= 254, "picture {i}");
    }
}

fn stage_and_actors(figures: Vec<(Box<dyn Scene>, Wish)>, place: Place, end: f64) -> (Stage, Vec<Actor>) {
    let stage = Stage::empty(place, end, SMALL).unwrap().without_grain();
    let actors = figures.into_iter().map(|(figure, wish)| stage.actor(figure, 4.0, 1.0, &wish)).collect();
    (stage, actors)
}

fn film<'a>(timeline: &'a Timeline, stage: &'a Stage, actors: &'a [Actor]) -> InScene<'a> {
    InScene { timeline, stage, actors: actors.iter().enumerate().collect() }
}

#[test]
fn one_song_in_a_scene_is_unchanged() {
    if gpu().is_none() {
        return;
    }
    let figure = || Box::new(Fern::new(&strums([0.1, 1.0, 2.0, 3.0]), 4.0, 0.0));
    let alone = Stage::new(Place::Hall, figure(), 4.0, SMALL, Wish::default()).unwrap();
    let stage = Stage::empty(Place::Hall, 4.0, SMALL).unwrap();
    // The margin changes nothing inside the song.
    for margin in [0.0, 1.0] {
        let actor = [stage.actor(figure(), 4.0, margin, &Wish::default())];
        let timeline = songs(1);
        let film = film(&timeline, &stage, &actor);
        for t in [0.0, 0.1, 1.05, 2.5, 3.9] {
            assert!(film.picture(t, SMALL) == alone.picture(t, SMALL), "at {t} s with a margin of {margin}");
        }
        assert!(film.has_grain());
    }
}

#[test]
fn the_margin_only_adds_faded_colours_before_and_after() {
    let page = Page { x: 752.0, y: 39.775, width: 416.0 };
    let plane = Some([752.0, 39.775, 416.0, 739.556]);
    let block = Block { from: -0.5, until: 2.5, ..Block::new(0.0, 0.0, 540.0, 960.0) };
    let short = Survey::around(&block, 2.0, 0.0, &page, plane);
    let long = Survey::around(&block, 2.0, 1.0, &page, plane);
    for t in [0.0, 0.01, 0.5, 1.234, 59.0 / 30.0] {
        assert_eq!(short.colours(t), long.colours(t), "at {t} s");
    }
    assert_eq!((short.bright, short.brightest, short.sides, short.ends), (long.bright, long.brightest, long.sides, long.ends));
    let light = |t: f64| long.colours(t)[20][0];
    // Dark a second before, lit from half a second before, and dark again half a second after.
    assert_eq!(light(-1.0), 0.0);
    assert!(light(-0.1) > 0.99, "{}", light(-0.1));
    assert!(light(2.4) > 0.99 && light(2.9) < 0.01, "{} {}", light(2.4), light(2.9));
}

#[test]
fn both_figures_are_seen_in_the_middle_of_a_join() {
    if gpu().is_none() {
        return;
    }
    let left = Box::new(Block::new(60.0, 200.0, 200.0, 700.0));
    let right = Box::new(Block::new(340.0, 200.0, 480.0, 700.0));
    let (stage, actors) = stage_and_actors(vec![(left, Wish::default()), (right, Wish::default())], Place::Hall, 8.0);
    let timeline = songs(2);
    let film = film(&timeline, &stage, &actors);
    let [before, middle, after] = [1.0, MIDDLE, 6.0].map(|t| film.picture(t, SMALL));
    // The page is 416 units wide from 752, and 3 units make a pixel.
    let at = |picture: &[u8], units: usize| picture[(130 * 640 + (752 + units * 416 / 540) / 3) * 4] as i32;
    let [left, right] = [130, 410].map(|x| [&before, &middle, &after].map(|p| at(p, x)));
    println!("left {left:?}, right {right:?}");
    assert!(left[0] > 240 && left[2] < 150 && right[0] < 150 && right[2] > 240);
    assert!(left[1] > 180 && right[1] > 180);
}

#[test]
fn a_join_of_resting_figures_is_calm() {
    if gpu().is_none() {
        return;
    }
    let song = |times: [f64; 3]| timing(strums(times), 4.0);
    let fern = Box::new(Fern::new(&strums([0.3, 0.9, 1.5]), 4.0, 0.0));
    let ring = Box::new(Ring::from_timing(&song([2.5, 3.0, 3.5]), 200.0));
    let dark = Box::new(Block { until: -1e9, ..Block::new(0.0, 0.0, 1.0, 1.0) });
    let figures: Vec<(Box<dyn Scene>, Wish)> = vec![(fern, Wish::default()), (ring, Wish::default()), (dark, Wish::default())];
    let (stage, actors) = stage_and_actors(figures, Place::Lake, 8.0);
    let timeline = songs(2);
    let film = film(&timeline, &stage, &actors[..2]);
    let dim = average(&stage.with(&[strumline::stage::Role { actor: &actors[2], inside: 1.0, strength: 1.0 }], MIDDLE, SMALL));
    let pictures: Vec<Vec<u8>> = (87..=153).map(|i| film.picture(i as f64 / 30.0, SMALL)).collect();
    let changes: Vec<f64> = pictures.windows(2).map(|p| difference(&p[0], &p[1])).collect();
    let most = changes.iter().copied().fold(0.0, f64::max);
    let least = pictures.iter().map(|p| average(p)).fold(255.0, f64::min);
    println!("most change {most:.3}, darkest {least:.2}, faint light alone {dim:.2}");
    assert!(most > 0.0 && most < 3.0, "{most}");
    assert!(least > dim, "{least} is darker than {dim}");
}

#[test]
fn size_moves_the_page_without_a_jump() {
    if gpu().is_none() {
        return;
    }
    let block = || Box::new(Block::new(100.0, 200.0, 440.0, 700.0));
    let size = |size: f64| Wish { size, ..Wish::default() };
    let (stage, actors) = stage_and_actors(vec![(block(), size(0.6)), (block(), size(1.2))], Place::Hall, 8.0);
    let timeline = songs(2);
    let film = film(&timeline, &stage, &actors);
    // How many pixels of one row are as white as the figures together.
    let wide: Vec<usize> = (90..=150)
        .map(|i| film.picture(i as f64 / 30.0, SMALL)[145 * 640 * 4..][..640 * 4].chunks_exact(4).filter(|p| p[1] >= 250).count())
        .collect();
    println!("{wide:?}");
    let (first, last) = (wide[0] as f64, wide[60] as f64);
    assert!((last / first - 2.0).abs() < 0.05, "{first} {last}");
    // The fastest the change goes is 1.5 sixtieths a picture, and pixels are whole.
    let fastest = (last - first) * 1.5 / 60.0 + 2.0;
    assert!(wide.windows(2).all(|w| w[1] >= w[0] && (w[1] - w[0]) as f64 <= fastest), "{wide:?}");
}

#[test]
fn light_and_haze_change_smoothly_in_a_join() {
    if gpu().is_none() {
        return;
    }
    let block = || Box::new(Block::new(100.0, 200.0, 440.0, 700.0)) as Box<dyn Scene>;
    let stage = Stage::empty(Place::Hall, 8.0, SMALL).unwrap().without_grain();
    let timeline = songs(2);
    // The join and the picture on either side of it.
    let steps = |wishes: [Wish; 2]| {
        let actors = wishes.map(|wish| stage.actor(block(), 4.0, 1.0, &wish));
        let film = film(&timeline, &stage, &actors);
        let pictures: Vec<_> = (89..=151).map(|i| film.picture(i as f64 / 30.0, SMALL)).collect();
        let steps: Vec<f64> = pictures.windows(2).map(|p| difference(&p[0], &p[1])).collect();
        (steps.into_iter().fold(0.0, f64::max), difference(&pictures[0], pictures.last().unwrap()))
    };
    let (usual, _) = steps([Wish::default(); 2]);
    let from = Wish { light: 0.3, haze: 0.0, ..Wish::default() };
    let (most, all) = steps([from, Wish { light: 2.0, haze: 2.0, ..Wish::default() }]);
    println!("at most {most:.3} from one picture to the next, usually {usual:.3}, and {all:.2} in all");
    assert!(all > 10.0, "{all}");
    // The fastest the change goes is 1.5 sixtieths a picture. Dark light looks as if it changed faster on the screen.
    assert!(most < usual + all * 1.5 / 60.0 * 2.0, "{most}");
}

#[test]
fn other_songs_in_the_list_change_nothing() {
    if gpu().is_none() {
        return;
    }
    let block = |left: f32| Box::new(Block::new(left, 200.0, left + 100.0, 700.0)) as Box<dyn Scene>;
    let figures = [20.0, 200.0, 420.0].map(|left| (block(left), Wish { size: 1.0 + left as f64 / 1000.0, ..Wish::default() }));
    let (stage, actors) = stage_and_actors(figures.into(), Place::Hall, 12.0);
    let timeline = songs(3);
    let all = film(&timeline, &stage, &actors);
    let two = InScene { timeline: &timeline, stage: &stage, actors: vec![(0, &actors[0]), (1, &actors[1])] };
    for t in [0.5, 3.5, MIDDLE] {
        assert!(all.picture(t, SMALL) == two.picture(t, SMALL), "at {t} s");
    }
}

/// Every picture of a video, as bytes of red, green and blue.
fn pictures(video: &Path) -> Vec<Vec<u8>> {
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg.args(["-v", "error", "-i"]).arg(video).args(["-map", "0:v", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]);
    let bytes = ffmpeg.output().unwrap().stdout;
    bytes.chunks_exact((TALL.width * TALL.height * 3) as usize).map(<[u8]>::to_vec).collect()
}

#[test]
fn pictures_without_sound_match_the_saved_video() {
    let dir = folder("show-pictures");
    let (first, second) = (Fern::new(&strums([0.5, 1.5, 2.5]), 4.0, 0.0), Fern::new(&strums([1.0, 2.0, 3.0]), 4.0, 200.0));
    let timeline = songs(2);
    let film = OnBlack { timeline: &timeline, figures: vec![(0, &first), (1, &second)] };
    let (whole, part) = (dir.join("whole.mp4"), dir.join("part.mp4"));
    save(&film, &vec![0.0; SOUND_RATE as usize * 12], 6.0, TALL, &whole, |_, _| {}).unwrap();
    let heard = std::sync::Mutex::new(vec![]);
    draw_pictures(&film, 100..160, TALL, &part, |done, all| heard.lock().unwrap().push((done, all))).unwrap();
    assert_eq!(heard.into_inner().unwrap(), (1..=60).map(|i| (i, 60)).collect::<Vec<_>>());
    let (whole, ours) = (pictures(&whole), pictures(&part));
    assert_eq!((whole.len(), ours.len()), (180, 60));
    let squares: f64 =
        ours.iter().zip(&whole[100..]).flat_map(|(a, b)| a.iter().zip(b)).map(|(a, b)| (*a as f64 - *b as f64).powi(2)).sum();
    let ratio = 10.0 * (255.0f64 * 255.0 / (squares / (60 * whole[0].len()) as f64)).log10();
    println!("PSNR {ratio:.1}");
    assert!(ratio > 40.0, "{ratio}");
    let streams = Command::new("ffprobe").args(["-v", "error", "-show_entries", "stream=codec_type", "-of", "csv=p=0"]).arg(&part).output();
    assert_eq!(String::from_utf8(streams.unwrap().stdout).unwrap().trim(), "video");
}

/// A stop is for the whole program, so it is tried in a program of its own.
#[test]
fn drawing_stops_and_says_so() {
    let name = "drawing_stops_and_says_so";
    if std::env::var_os("STOP_HERE").is_none() {
        let done =
            Command::new(std::env::current_exe().unwrap()).args([name, "--exact", "--nocapture"]).env("STOP_HERE", "1").output().unwrap();
        let said = String::from_utf8_lossy(&done.stdout);
        assert!(done.status.success() && said.contains("1 passed"), "{said}");
        return;
    }
    let dir = folder("show-stop");
    let out = dir.join("piece.mp4");
    catch_stop();
    assert!(!stopped());
    let stop = |done: usize, _| {
        if done == 5 {
            Command::new("kill").args(["-INT", &std::process::id().to_string()]).status().unwrap();
            while !stopped() {
                std::thread::yield_now();
            }
        }
    };
    let error = draw_pictures(&Block::new(0.0, 0.0, 100.0, 100.0), 0..3000, TALL, &out, stop).unwrap_err();
    assert_eq!(error.to_string(), "stopped");
    // The video of one song says the same, and leaves nothing.
    let video = dir.join("video.mp4");
    let error = save(&Block::new(0.0, 0.0, 100.0, 100.0), &[0.0; 960], 1.0, TALL, &video, |_, _| {}).unwrap_err();
    assert_eq!(error.to_string(), "stopped");
    assert!(std::fs::read_dir(&dir).unwrap().all(|file| file.unwrap().path() == out));
}
