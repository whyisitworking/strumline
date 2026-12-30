mod common;
use common::{Block, average, difference, folder, gpu, strums, timing};
use std::path::Path;
use std::process::Command;
use strumline::draw::Scene;
use strumline::fern::Fern;
use strumline::film::Film;
use strumline::parts::Parts;
use strumline::ring::Ring;
use strumline::show::{InScenes, OnBlack};
use strumline::stage::layout::{Page, Wish};
use strumline::stage::survey::Survey;
use strumline::stage::{Actor, Place, Role, Stage};
use strumline::timeline::{Song, Timeline};
use strumline::video::{SOUND_RATE, Size, Undrawn, catch_stop, draw_pictures, save, stopped};

const SMALL: Size = Size { width: 640, height: 360, fps: 30 };
const TALL: Size = Size { width: 270, height: 480, fps: 30 };

/// Songs of 4 s each, with joins of 2 s.
fn songs(number: usize) -> Timeline {
    let songs: Vec<Song> = (0..number).map(|i| Song { name: format!("song {i}"), end: 4.0, join: 2.0, moves: false }).collect();
    Timeline::new(&songs, 30).unwrap()
}

/// The first join is from 3 s to 5 s.
const MIDDLE: f64 = 4.0;

/// Two songs of 4 s in different scenes. The change is from picture 48 to 135, and the second song starts at picture 111.
fn change_of_scene() -> Timeline {
    let song = |moves| Song { name: "song".into(), end: 4.0, join: 2.9, moves };
    Timeline::new(&[song(false), song(true)], 30).unwrap()
}

#[test]
fn one_figure_on_black_is_passed_on_unchanged() {
    let figure = Fern::new(&strums([0.5, 1.0, 2.0]), 4.0, 0.0);
    let timeline = songs(1);
    let film = OnBlack { timeline: &timeline, figures: vec![(0, &figure)] };
    for t in [0.0, 0.7, 2.01, 3.9] {
        assert!(film.picture(t, TALL).unwrap() == figure.picture(t, TALL).unwrap(), "at {t} s");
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
    let at = |film: &OnBlack, t: f64, x: usize| film.picture(t, TALL).unwrap()[(240 * 270 + x) * 4];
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
    let actors = figures.into_iter().map(|(figure, wish)| stage.actor(figure, 4.0, 2.5, &wish)).collect();
    (stage, actors)
}

fn film<'a>(timeline: &'a Timeline, stage: &'a Stage, actors: &'a [Actor]) -> InScenes<'a> {
    InScenes { timeline, scenes: vec![(stage, actors.iter().enumerate().collect())] }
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
            assert!(film.picture(t, SMALL).unwrap() == alone.picture(t, SMALL).unwrap(), "at {t} s with a margin of {margin}");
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
    let [before, middle, after] = [1.0, MIDDLE, 6.0].map(|t| film.picture(t, SMALL).unwrap());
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
    let dim = average(&stage.with(&[Role { actor: &actors[2], inside: 1.0, strength: 1.0 }], MIDDLE, SMALL).unwrap());
    let pictures: Vec<Vec<u8>> = (87..=153).map(|i| film.picture(i as f64 / 30.0, SMALL).unwrap()).collect();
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
        .map(|i| film.picture(i as f64 / 30.0, SMALL).unwrap()[145 * 640 * 4..][..640 * 4].chunks_exact(4).filter(|p| p[1] >= 250).count())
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
        let pictures: Vec<_> = (89..=151).map(|i| film.picture(i as f64 / 30.0, SMALL).unwrap()).collect();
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
    let two = InScenes { timeline: &timeline, scenes: vec![(&stage, vec![(0, &actors[0]), (1, &actors[1])])] };
    for t in [0.5, 3.5, MIDDLE] {
        assert!(all.picture(t, SMALL).unwrap() == two.picture(t, SMALL).unwrap(), "at {t} s");
    }
}

#[test]
fn a_join_in_one_scene_is_drawn_as_one_world() {
    if gpu().is_none() {
        return;
    }
    let block = |left: f32| Box::new(Block::new(left, 200.0, left + 100.0, 700.0)) as Box<dyn Scene>;
    let figures = vec![(block(60.0), Wish::default()), (block(340.0), Wish { light: 0.5, ..Wish::default() })];
    let (stage, actors) = stage_and_actors(figures, Place::Hall, 8.0);
    let timeline = songs(2);
    let film = film(&timeline, &stage, &actors);
    for t in [3.2, MIDDLE, 4.9] {
        let role = |song: usize| Role { actor: &actors[song], inside: timeline.inside(song, t), strength: timeline.strength(song, t) };
        assert!(film.picture(t, SMALL).unwrap() == stage.with(&[role(0), role(1)], t, SMALL).unwrap(), "at {t} s");
        assert!(film.light(t, SMALL).unwrap() == stage.light_with(&[role(0), role(1)], t, SMALL).unwrap(), "at {t} s in HDR");
    }
}

/// The most that any colour of any pixel differs.
fn furthest(a: &[u8], b: &[u8]) -> u8 {
    a.chunks_exact(4).zip(b.chunks_exact(4)).flat_map(|(a, b)| (0..3).map(move |c| a[c].abs_diff(b[c]))).max().unwrap()
}

/// How bright each colour of each pixel is, where 1 is white, for a value on the screen.
fn linear(values: impl Iterator<Item = f32>) -> Vec<f32> {
    values.enumerate().filter(|(i, _)| i % 4 < 3).map(|(_, v)| v.max(0.0).powf(2.2)).collect()
}

#[test]
fn a_change_of_scene_fades_from_one_place_to_the_other() {
    if gpu().is_none() {
        return;
    }
    // Real figures: in HDR a plain block would be far brighter than any of them.
    let song = timing(strums([0.3, 1.0, 1.7, 2.4]), 4.0);
    let place = |place, figure: Box<dyn Scene>| stage_and_actors(vec![(figure, Wish::default())], place, 8.0);
    // A dark scene from Blender, and a light one that is drawn.
    let (hall, first) = place(Place::Hall, Box::new(Ring::from_timing(&song, 200.0)));
    let (chart, second) = place(Place::StarChart, Box::new(Fern::new(&song.strums, 4.0, 0.0)));
    let timeline = change_of_scene();
    let both = InScenes { timeline: &timeline, scenes: vec![(&hall, vec![(0, &first[0])]), (&chart, vec![(1, &second[0])])] };
    assert!(both.has_grain());
    let alone = |song: usize, t: f64, strength: f64| {
        let (stage, actor) = if song == 0 { (&hall, &first[0]) } else { (&chart, &second[0]) };
        (stage, [Role { actor, inside: timeline.inside(song, t), strength }])
    };
    let picture = |song: usize, t: f64| {
        let (stage, role) = alone(song, t, timeline.alone(song, t));
        stage.with(&role, t, SMALL).unwrap()
    };
    let light = |song: usize, t: f64| {
        let (stage, role) = alone(song, t, timeline.alone(song, t));
        stage.light_with(&role, t, SMALL).unwrap()
    };

    // Before, at the first picture, and after: one scene alone, with its figure as bright as the timeline says.
    for (song, number) in [(0, 30), (0, 48), (1, 135), (1, 200)] {
        let t = number as f64 / 30.0;
        assert!(both.picture(t, SMALL).unwrap() == picture(song, t), "picture {number}");
        assert!(both.light(t, SMALL).unwrap() == light(song, t), "picture {number} in HDR");
    }
    // At the last picture less than a thousandth of the light before is left. In HDR that can be seen beside the brightest lines.
    let last = 134.0 / 30.0;
    assert!(furthest(&both.picture(last, SMALL).unwrap(), &picture(1, last)) <= 1);
    let [ours, new, old] = [both.light(last, SMALL).unwrap(), light(1, last), light(0, last)].map(|picture| bright(&picture));
    assert!(ours.iter().zip(&new).zip(&old).all(|((ours, new), old)| (ours - new).abs() <= (old + new) / 1000.0 + 0.002 * new + 1e-5));

    // In the middle, the mean of the light of both places. Only the first still has its figure.
    let bytes = |picture: &[u8]| linear(picture.iter().map(|v| *v as f32 / 255.0));
    let mean = |[a, b]: [Vec<f32>; 2]| -> Vec<f32> { a.iter().zip(&b).map(|(a, b)| (a + b) / 2.0).collect() };
    let near = |ours: Vec<f32>, wanted: Vec<f32>| {
        ours.iter().zip(&wanted).all(|(a, b)| (a.powf(1.0 / 2.2) - b.powf(1.0 / 2.2)).abs() <= 1.01 / 255.0)
    };
    let middle = 91.5 / 30.0;
    assert!(timeline.alone(0, middle) > 0.0 && timeline.alone(1, middle) == 0.0);
    let wanted = mean([0, 1].map(|song| bytes(&picture(song, middle))));
    assert!(near(bytes(&both.picture(middle, SMALL).unwrap()), wanted));
    let wanted = mean([0, 1].map(|song| bright(&light(song, middle))));
    assert!(near(bright(&both.light(middle, SMALL).unwrap()), wanted));
}

#[test]
fn two_figures_in_different_scenes_are_never_seen_together() {
    if gpu().is_none() {
        return;
    }
    let figure = || Box::new(Block::new(100.0, 200.0, 440.0, 700.0)) as Box<dyn Scene>;
    let nothing = || Box::new(Block { until: -1e9, ..Block::new(0.0, 0.0, 1.0, 1.0) }) as Box<dyn Scene>;
    let place = |place| stage_and_actors(vec![(figure(), Wish::default()), (nothing(), Wish::default())], place, 8.0);
    let [(lake, first), (forest, second)] = [Place::Lake, Place::Forest].map(place);
    let timeline = change_of_scene();
    // Each figure can be there or not.
    let film = |a: usize, b: usize| InScenes {
        timeline: &timeline,
        scenes: vec![(&lake, vec![(0, &first[a])]), (&forest, vec![(1, &second[b])])],
    };
    let (both, only_first, only_second) = (film(0, 0), film(0, 1), film(1, 0));
    for i in (48..=135).step_by(3).chain([115, 116]) {
        let picture = |film: &InScenes| film.picture(i as f64 / 30.0, SMALL).unwrap();
        let ours = picture(&both);
        assert!(ours == picture(if i <= 115 { &only_first } else { &only_second }), "picture {i}");
    }
}

fn bright(light: &[u16]) -> Vec<f32> {
    linear(light.iter().map(|v| strumline::bright::VALUES[*v as usize]))
}

#[test]
fn a_change_of_scene_has_no_jump() {
    if gpu().is_none() {
        return;
    }
    // Still figures, so that only the fade and the scenes themselves move.
    let block = || vec![(Box::new(Block::new(100.0, 200.0, 440.0, 700.0)) as Box<dyn Scene>, Wish::default())];
    let (dark, first) = stage_and_actors(block(), Place::Forest, 8.0);
    let (chart, second) = stage_and_actors(block(), Place::StarChart, 8.0);
    let timeline = change_of_scene();
    let film = InScenes { timeline: &timeline, scenes: vec![(&dark, vec![(0, &first[0])]), (&chart, vec![(1, &second[0])])] };
    // The mean step in light from each picture to the next, over the change and a few pictures around it.
    let steps = |pictures: Vec<Vec<f32>>| -> (Vec<f64>, f64) {
        let step = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| (a - b).abs() as f64).sum::<f64>() / a.len() as f64;
        (pictures.windows(2).map(|p| step(&p[0], &p[1])).collect(), step(&pictures[0], pictures.last().unwrap()))
    };
    let moments = || (42..=141).map(|i| i as f64 / 30.0);
    let ordinary: Vec<Vec<f32>> = moments().map(|t| linear(film.picture(t, SMALL).unwrap().iter().map(|v| *v as f32 / 255.0))).collect();
    let hdr: Vec<Vec<f32>> = moments().map(|t| bright(&film.light(t, SMALL).unwrap())).collect();
    for (name, pictures) in [("ordinary", ordinary), ("HDR", hdr)] {
        let mean = |picture: &[f32]| picture.iter().map(|v| *v as f64).sum::<f64>() / picture.len() as f64;
        let light = mean(&pictures[0]).max(mean(pictures.last().unwrap()));
        let (steps, all) = steps(pictures);
        // What the scenes move by themselves, before and after.
        let usual = steps[..5].iter().chain(&steps[93..]).copied().fold(0.0, f64::max);
        let most = steps.iter().copied().fold(0.0, f64::max);
        println!("{name}: at most {most:.5} from one picture to the next, usually {usual:.5}, and {all:.4} in all");
        assert!(all > 0.01, "{name}: {all}");
        // Both scenes fade over 87 pictures, and the second figure comes within 19.5. A fade goes at most 1.5 times as fast as a straight line.
        assert!(most <= usual + light * 1.5 * (2.0 / 87.0 + 1.0 / 19.5), "{name}: {most}");
        // Until the second figure comes, after picture 115, only the first fades beside the scenes, over 67.5.
        let before = steps[..73].iter().copied().fold(0.0, f64::max);
        assert!(before <= usual + light * 1.5 * (2.0 / 87.0 + 1.0 / 67.5), "{name}: {before}");
    }
}

#[test]
fn a_change_of_scene_in_two_halves_is_the_same() {
    if gpu().is_none() {
        return;
    }
    let figure = || vec![(Box::new(Fern::new(&strums([0.1, 1.0, 2.0, 3.0]), 4.0, 0.0)) as Box<dyn Scene>, Wish::default())];
    let timeline = change_of_scene();
    // Each time with everything made afresh, as by a run that continues.
    let some = |numbers: std::ops::Range<usize>| -> Vec<Vec<u8>> {
        let [(lake, first), (rain, second)] = [Place::Lake, Place::RainWindow].map(|place| stage_and_actors(figure(), place, 8.0));
        let film = InScenes { timeline: &timeline, scenes: vec![(&lake, vec![(0, &first[0])]), (&rain, vec![(1, &second[0])])] };
        numbers.step_by(5).map(|i| film.picture(i as f64 / 30.0, SMALL).unwrap()).collect()
    };
    assert!(some(48..135) == [some(48..93), some(93..135)].concat());
}

/// A film that the graphics chip gives up on after a while.
struct Failing {
    after: f64,
}

impl Film for Failing {
    fn picture(&self, t: f64, size: Size) -> anyhow::Result<Vec<u8>> {
        anyhow::ensure!(t < self.after, anyhow::anyhow!("Out of memory").context(Undrawn));
        Ok(vec![0; (size.width * size.height * 4) as usize])
    }

    fn light(&self, _: f64, _: Size) -> anyhow::Result<Vec<u16>> {
        unreachable!("it is not HDR")
    }
}

#[test]
fn a_lack_of_memory_while_drawing_is_explained_and_keeps_the_finished_pieces() {
    let dir = folder("show-memory");
    let parts = Parts::open(&dir).unwrap();
    let [done, failed] = ["0123456789abcdef", "fedcba9876543210"];
    let film = Failing { after: 1.5 };
    let draw = |key: &str, frames| parts.make(key, |out| draw_pictures(&film, frames, TALL, out, |_, _| {}).map(drop));
    draw(done, 0..30).unwrap();
    let error = draw(failed, 30..90).unwrap_err();
    // The first thing said is what happened and what to do, not which piece it was.
    assert!(error.to_string().starts_with("The graphics chip could not draw a picture"), "{error}");
    assert!(format!("{error:#}").ends_with("Out of memory"), "{error:#}");
    assert_eq!(common::names(&dir), [&format!("{done}.mp4"), "lock"]);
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
