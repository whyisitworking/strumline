mod common;
use common::{Block, FIGURES, approved, approved_on, average, difference, folder, gpu, names};
use skia_safe::{Canvas, Color, Color4f, Paint, Rect};
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use strumline::bright::ordinary;
use strumline::draw::{self, Scene};
use strumline::film::Film;
use strumline::painter::Painter;
use strumline::preview::{fitting, window};
use strumline::stage::gpu::Out;
use strumline::stage::kept::survey_in;
use strumline::stage::layout::{Page, Sheet, Wish};
use strumline::stage::survey::{Survey, gain};
use strumline::stage::{Actor, Place, Role, Stage};
use strumline::video::Size;

fn size(width: i32, height: i32) -> Size {
    Size { width, height, fps: 60 }
}

/// Fills the output with one colour.
const FILL: &str = "
@group(0) @binding(0) var<uniform> colour: vec4f;
@group(0) @binding(1) var result: texture_storage_2d<rgba16float, write>;
@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) at: vec3u) {
    textureStore(result, at.xy, colour);
}";

#[test]
fn a_shader_fills_a_picture() {
    let Some(gpu) = gpu() else { return };
    let fill = gpu.shader("fill", FILL);
    // Rows of 1082 pixels do not fit the steps of 256 bytes that graphics chips like.
    for (width, height) in [(1920, 1080), (1082, 1922), (3840, 2160)] {
        let size = size(width, height);
        let picture = gpu
            .frame(size, Out::Bytes, |frame| {
                let all = frame.texture(width as u32, height as u32);
                frame.run(&fill, &[1.0f32, 0.5, 0.0, 1.0], &[], &all);
                frame.show(&all);
            })
            .unwrap();
        assert_eq!(picture.len(), (width * height * 4) as usize);
        assert!(picture.chunks_exact(4).all(|p| p[..3] == [0, 128, 255]), "{width} x {height}");
    }
}

#[test]
fn many_threads_get_their_own_pictures() {
    let Some(gpu) = gpu() else { return };
    let fill = gpu.shader("fill", FILL);
    let (gpu, fill) = (&gpu, &fill);
    std::thread::scope(|scope| {
        for thread in 0..8u8 {
            scope.spawn(move || {
                for number in 0..20u8 {
                    let grey = thread * 20 + number;
                    let picture = gpu
                        .frame(size(640, 360), Out::Bytes, |frame| {
                            let all = frame.texture(640, 360);
                            frame.run(fill, &[grey as f32 / 255.0; 4], &[], &all);
                            frame.show(&all);
                        })
                        .unwrap();
                    assert!(picture.chunks_exact(4).all(|p| p[..3] == [grey; 3]), "thread {thread}, picture {number}");
                }
            });
        }
    });
}

#[test]
fn what_the_graphics_chip_refuses_is_an_error_and_not_the_end() {
    let Some(gpu) = gpu() else { return };
    let fill = gpu.shader("fill", FILL);
    let size = size(640, 360);
    let draw = |wide: u32| {
        gpu.frame(size, Out::Bytes, |frame| {
            let _ = frame.texture(wide, 360);
            let all = frame.texture(640, 360);
            frame.run(&fill, &[1.0f32; 4], &[], &all);
            frame.show(&all);
        })
    };
    let good = draw(640).unwrap();
    // Asked for in the middle of drawing, on a thread of its own as in a video.
    let error = std::thread::scope(|scope| scope.spawn(|| draw(1_000_000)).join().expect("no panic")).unwrap_err();
    assert!(error.to_string().contains("1000000"), "{error}");
    assert!(draw(640).unwrap() == good);
}

const HALL: [f64; 4] = [752.0, 39.775, 416.0, 739.556];

fn survey(figure: &dyn Scene, end: f64) -> Survey {
    let page = Page { x: HALL[0], y: HALL[1], width: HALL[2] };
    Survey::around(figure, end, 0.0, &page, Some(HALL))
}

#[test]
fn light_comes_from_where_the_figure_is() {
    // The page has 5 patches across, each 108 wide, and 8 down, each 120 high.
    let block = Block::new(10.0, 10.0, 98.0, 110.0);
    let survey = survey(&block, 1.0);
    let share = 88.0 * 100.0 / (108.0 * 120.0);
    for (patch, colour) in survey.colours(0.5).iter().enumerate() {
        for c in colour {
            assert!((c - if patch == 0 { share } else { 0.0 }).abs() < 0.002, "patch {patch}: {colour:?}");
        }
    }
    assert!(survey.bright[0][0] > 0.6 && survey.bright[1..].iter().all(|c| c[0] < 0.01), "{:?}", survey.bright);
    assert_eq!((survey.sides, survey.ends), (0.0, 0.0));
}

#[test]
fn light_at_the_edges_is_noticed() {
    let whole_side = Block::new(0.0, 0.0, 50.0, 960.0);
    let survey = survey(&whole_side, 0.5);
    assert!((survey.sides - 1.0).abs() < 0.01, "{}", survey.sides);
    assert!((survey.ends - 50.0 / 540.0).abs() < 0.01, "{}", survey.ends);
}

#[test]
fn light_fades_slowly() {
    let block = Block { until: 1.0, ..Block::new(0.0, 0.0, 540.0, 960.0) };
    let survey = survey(&block, 2.0);
    // A thirtieth of a second takes 45% of the light. The first dark moment is at 1 s.
    for (t, left) in [(0.95, 1.0), (1.0, 0.55), (1.1, 0.55f32.powi(4)), (1.1 + 1.0 / 60.0, 0.55f32.powi(4) * 0.775)] {
        let light = survey.colours(t)[20][0];
        assert!((light - left).abs() < 0.001, "{light} at {t} s, not {left}");
    }
}

#[test]
fn a_dark_figure_gives_no_light() {
    let survey = survey(&Block::new(0.0, 0.0, 0.0, 0.0), 1.0);
    assert_eq!(survey.colours(0.5), [[0.0; 3]; 40]);
    assert_eq!(survey.bright, [[0.0; 3]; 40]);
    assert_eq!(gain(0.12, 0.0), 0.0);
    assert!((gain(0.12, 0.5) - 0.24).abs() < 1e-6);
}

const APPROVED: Size = Size { width: 1920, height: 1080, fps: 60 };
/// The end of the approved song.
const END: f64 = 179.2;

/// Making a scene takes seconds, because its light has to be unpacked. So the tests that look at the same one share it.
/// It is leaked, because a static needs something that can move between threads, and a scene cannot. A reference to it can.
static THE_HALL: LazyLock<&Stage> = LazyLock::new(|| Box::leak(Box::new(empty(Place::Hall))));
static THE_LAKE: LazyLock<&Stage> = LazyLock::new(|| Box::leak(Box::new(empty(Place::Lake))));

fn empty(place: Place) -> Stage {
    Stage::empty(place, END, APPROVED).unwrap().without_grain()
}

/// A figure in a scene that was made before.
struct Lit<'a> {
    stage: &'a Stage,
    actor: Actor,
}

impl Lit<'_> {
    fn new(stage: &Stage, figure: Box<dyn Scene>, end: f64) -> Lit<'_> {
        Lit { stage, actor: stage.actor(figure, end, 0.0, &Wish::default()) }
    }

    fn role(&self, t: f64) -> [Role<'_>; 1] {
        [Role { actor: &self.actor, inside: t, strength: 1.0 }]
    }
}

impl Film for Lit<'_> {
    fn picture(&self, t: f64, size: Size) -> anyhow::Result<Vec<u8>> {
        self.stage.with(&self.role(t), t, size)
    }

    fn light(&self, t: f64, size: Size) -> anyhow::Result<Vec<u16>> {
        self.stage.light_with(&self.role(t), t, size)
    }
}

/// Red, green and blue at half the size, each the average of four pixels.
fn half(picture: &[u8]) -> Vec<f64> {
    let (w, h) = (APPROVED.width as usize, APPROVED.height as usize);
    let at = |x: usize, y: usize, c: usize| picture[(y * w + x) * 4 + 2 - c] as f64;
    let average = |x, y, c| (at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c)) / 4.0;
    (0..h / 2).flat_map(|y| (0..w / 2).flat_map(move |x| (0..3).map(move |c| average(x * 2, y * 2, c)))).collect()
}

fn read_png(file: &str) -> Vec<f64> {
    let mut reader = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(file).unwrap())).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height, info.color_type), (960, 540, png::ColorType::Rgb));
    pixels.iter().map(|v| *v as f64).collect()
}

fn write_png(file: &std::path::Path, pixels: impl Iterator<Item = f64>) {
    let mut encoder = png::Encoder::new(std::fs::File::create(file).unwrap(), 960, 540);
    encoder.set_color(png::ColorType::Rgb);
    encoder.write_header().unwrap().write_image_data(&pixels.map(|v| v.round() as u8).collect::<Vec<_>>()).unwrap();
}

/// Compares two moments with pictures of the approved look, made by the program that drew the scenes before this one. Those of the
/// lake, the forest and the rain window are from 31 December 2026, when figures in wide scenes began to go on beyond their page.
/// With SHOW=1 it always saves the pictures it compares.
fn like_reference(place: Place, figure: &str, name: &str, most: f64) {
    if gpu().is_none() {
        return;
    }
    let own;
    let stage = match place {
        Place::Hall => *THE_HALL,
        Place::Lake => *THE_LAKE,
        _ => {
            own = empty(place);
            &own
        }
    };
    let lit = Lit::new(stage, approved_on(figure, page_of(place)), END);
    let mut worst = (0.0f64, 0.0f64);
    for t in [45, 110] {
        let ours = half(&lit.picture(t as f64, APPROVED).unwrap());
        let theirs = read_png(&format!("{}/tests/scenes/{name}-{t}.png", env!("CARGO_MANIFEST_DIR")));
        let differences: Vec<f64> = ours.iter().zip(&theirs).map(|(a, b)| (a - b).abs()).collect();
        let average = differences.iter().sum::<f64>() / differences.len() as f64;
        let square =
            |x: usize, y: usize| (y..y + 60).map(|y| differences[(y * 960 + x) * 3..][..180].iter().sum::<f64>()).sum::<f64>() / 10800.0;
        let square =
            (0..540).step_by(60).flat_map(|y| (0..960).step_by(60).map(move |x| (x, y))).map(|(x, y)| square(x, y)).fold(0.0, f64::max);
        let brighter = (ours.iter().sum::<f64>() - theirs.iter().sum::<f64>()) / ours.len() as f64;
        println!("{name} at {t} s: difference {average:.2}, worst square {square:.2}, brighter by {brighter:.2}");
        worst = (worst.0.max(average), worst.1.max(square));
        if average > most || square > 6.0 || std::env::var("SHOW").is_ok() {
            let dir = folder(&format!("{name}-{t}"));
            write_png(&dir.join("ours.png"), ours.into_iter());
            write_png(&dir.join("approved.png"), theirs.into_iter());
            write_png(&dir.join("difference-times-8.png"), differences.into_iter().map(|d| d * 8.0));
            println!("See {}", dir.display());
        }
    }
    assert!(worst.0 <= most && worst.1 <= 6.0, "{worst:?}");
}

#[test]
fn the_hall_looks_as_approved() {
    like_reference(Place::Hall, "unfurl", "hall", 1.5);
}

/// What the figure of a scene is drawn on, in a frame of the approved size.
fn page_of(place: Place) -> draw::Page {
    place.page(APPROVED).unwrap()
}

/// How much light a stripe of the figure adds at some places of the frame, in fractions of the frame.
fn added<const N: usize>(place: Place, stripe: Block, wish: Wish, size: Size, at: [[f64; 2]; N]) -> [f64; N] {
    let with = |block: Block| Stage::new(place, Box::new(block), 1.0, size, wish).unwrap().without_grain().picture(0.0, size).unwrap();
    let (lit, dark) = (with(stripe), with(Block::new(0.0, 0.0, 0.0, 0.0)));
    at.map(|[x, y]| {
        let i = ((y * size.height as f64) as usize * size.width as usize + (x * size.width as f64) as usize) * 4;
        (0..3).map(|c| lit[i + c] as f64 - dark[i + c] as f64).sum::<f64>() / 3.0
    })
}

#[test]
fn a_wide_scene_shows_the_figure_beyond_its_page() {
    if gpu().is_none() {
        return;
    }
    // A line through the middle of the figure, far longer than its page is wide.
    let stripe = || Block::new(-3000.0, 420.0, 3000.0, 440.0);
    let y = 548.0 / 1080.0;
    // The page of the star chart is from 0.29 to 0.71 of the frame.
    let across = [[0.5, y], [0.75, y], [0.9, y], [0.995, y], [0.5, 0.3]];
    let [middle, beside, far, edge, above] = added(Place::StarChart, stripe(), Wish::default(), APPROVED, across);
    assert!(middle > 150.0 && beside > 150.0, "{middle} {beside}");
    assert!(far < beside && far > edge + 10.0, "it fades: {beside} {far} {edge}");
    assert!((edge - above).abs() < 30.0, "it is gone at the side: {edge}, and {above} where it never was");

    // Moved and made smaller, all of it moves and gets smaller. Its middle is now at 0.3 and 0.5.
    let wish = Wish { size: 0.5, x: Some(0.3), y: Some(0.5), ..Wish::default() };
    let [middle, beside, gone] = added(Place::StarChart, stripe(), wish, APPROVED, [[0.3, 0.5], [0.42, 0.5], [0.6, 0.5]]);
    assert!(middle > 150.0 && beside > 150.0 && gone < 60.0, "{middle} {beside} {gone}");

    // In 4K it is the same.
    let large = size(3840, 2160);
    let again = added(Place::StarChart, stripe(), Wish::default(), large, across);
    assert!((again[0] - 255.0).abs() < 105.0 && (again[2] - far).abs() < 6.0 && (again[3] - edge).abs() < 6.0, "{again:?}");
}

#[test]
fn a_low_frame_without_the_figure_is_still_lit() {
    if gpu().is_none() {
        return;
    }
    // The figure is above this frame, and lights the lake all the same.
    let low = size(3840, 480);
    let lit = |height: f32| {
        let block = Block::new(100.0, 430.0 - height, 440.0, 430.0 + height);
        let wish = Wish { size: 0.3, ..Wish::default() };
        average(&Stage::new(Place::Lake, Box::new(block), 1.0, low, wish).unwrap().without_grain().picture(0.0, low).unwrap())
    };
    let (dark, bright) = (lit(0.0), lit(100.0));
    assert!(bright > dark + 5.0, "{dark} {bright}");
}

#[test]
fn a_wide_scene_is_the_same_in_hdr_and_in_a_smaller_window() {
    if gpu().is_none() {
        return;
    }
    let figure = approved_on("fern", page_of(Place::Lake));
    let wish = Wish { size: 0.7, x: Some(0.4), y: Some(0.4), ..Wish::default() };
    let lit = Lit { stage: *THE_LAKE, actor: THE_LAKE.actor(figure, 60.0, 0.0, &wish) };
    let picture = lit.picture(45.0, APPROVED).unwrap();
    // Light that Skia adds up beyond white is all that differs.
    let hdr = difference(&ordinary(&lit.light(45.0, APPROVED).unwrap()), &picture);
    assert!(hdr < 1.0, "{hdr}");
    let small = size(960, 540);
    let less: Vec<u8> = half(&picture).chunks_exact(3).flat_map(|p| [p[2], p[1], p[0], 255.0].map(|v| v.round() as u8)).collect();
    let smaller = difference(&lit.picture(45.0, small).unwrap(), &less);
    assert!(smaller < 2.0, "{smaller}");
}

#[test]
fn frames_that_are_not_wide_and_the_hall_keep_the_page() {
    assert_eq!(page_of(Place::Hall), draw::Page::TALL);
    for place in Place::ALL {
        for size in [size(1080, 1920), size(1080, 1080)] {
            assert_eq!(place.page(size).unwrap(), draw::Page::TALL, "{}", place.name());
        }
    }
    // What was found out about a figure is kept under a name that has its page.
    let pages = Place::ALL.map(|place| format!("{:?}", page_of(place)));
    assert_eq!(pages.iter().collect::<std::collections::BTreeSet<_>>().len(), 6, "{pages:?}");
}

#[test]
fn light_beyond_the_page_reaches_the_scene_until_it_has_faded() {
    let home = Page { x: HALL[0], y: HALL[1], width: HALL[2] };
    let (unit, frame) = (home.unit(), [[0.0, 0.0], [1920.0, 1080.0]]);
    let survey = |left: f32| {
        let sheet = Sheet::new(home.middle(), 900.0 * unit, frame, 1.0 / unit, 1e9, 5);
        Survey::beyond(&Block::new(left, 400.0, left + 50.0, 460.0), 0.5, 0.0, &home, 900.0, &sheet, HALL)
    };
    let all = |s: &Survey| s.colours(0.2).as_flattened().iter().sum::<f32>();
    // The first two are on the page and beside it, where nothing has faded yet. The light of the second goes to the nearest patches.
    let [on, beside, fading, faded] = [100.0, 600.0, 900.0, 1200.0].map(survey);
    assert!((all(&on) - all(&beside)).abs() < 0.02 * all(&on), "{} {}", all(&on), all(&beside));
    assert!(beside.colours(0.2)[3 * 5 + 4][0] > 0.05 && beside.colours(0.2)[3 * 5][0] == 0.0);
    assert!(all(&fading) > 0.05 * all(&on) && all(&fading) < 0.9 * all(&on), "{}", all(&fading));
    assert_eq!(all(&faded), 0.0);
}

#[test]
fn the_forest_looks_as_approved() {
    like_reference(Place::Forest, "fern", "forest", 1.5);
}

#[test]
fn the_desert_looks_as_approved() {
    like_reference(Place::Desert, "curl", "desert", 1.5);
}

#[test]
fn the_lake_looks_as_approved() {
    like_reference(Place::Lake, "ring", "lake", 1.5);
}

#[test]
fn the_star_chart_looks_as_approved() {
    // Its paper has new fibres, which are only fine noise.
    like_reference(Place::StarChart, "circles", "star-chart", 2.5);
}

#[test]
fn the_rain_window_looks_as_approved() {
    like_reference(Place::RainWindow, "one-line", "rain-window", 1.5);
}

#[test]
fn light_and_haze_change_the_scene() {
    if gpu().is_none() {
        return;
    }
    let small = size(640, 360);
    for place in Place::ALL {
        let stage = Stage::empty(place, 1.0, small).unwrap().without_grain();
        let picture = |right: f32, light: f64, haze: f64| {
            let block = Box::new(Block::new(100.0, 200.0, right, 700.0));
            let actor = stage.actor(block, 1.0, 0.0, &Wish { light, haze, ..Wish::default() });
            stage.with(&[Role { actor: &actor, inside: 0.5, strength: 1.0 }], 0.5, small).unwrap()
        };
        let of = |light, haze| picture(440.0, light, haze);
        // The figure is white in all of them, so what differs is the scene.
        let [dim, usual, bright] = [0.3, 1.0, 2.0].map(|light| average(&of(light, 1.0)));
        println!("{place:?}: light {dim:.2}, {usual:.2}, {bright:.2}");
        assert!(dim < usual * 0.95 && usual * 1.05 < bright, "{place:?}: {dim}, {usual}, {bright}");
        // Without a figure there is nothing to make brighter.
        assert!(picture(100.0, 0.3, 1.0) == picture(100.0, 2.0, 1.0), "{place:?}");
        let [clear, usual, thick] = [0.0, 1.0, 2.0].map(|haze| of(1.0, haze));
        let (less, more) = (difference(&clear, &usual), difference(&usual, &thick));
        // Mist holds the light of the figure, so thicker air is brighter.
        let [least, some, most] = [&clear, &usual, &thick].map(|p| average(p));
        println!("{place:?}: haze gives {least:.2}, {some:.2}, {most:.2}");
        println!("{place:?}: haze changes {less:.2} and {more:.2}");
        if place == Place::StarChart {
            assert_eq!((less, more), (0.0, 0.0));
        } else {
            assert!(less > 0.5 && more > 0.5 && least < some && some < most, "{place:?}: {least}, {some}, {most}");
        }
    }
}

#[test]
fn tall_drawn_scenes_have_no_gaps() {
    if gpu().is_none() {
        return;
    }
    let tall = size(1080, 1920);
    for (place, width) in [(Place::StarChart, 802.55), (Place::RainWindow, 860.0)] {
        let figure = Box::new(Block::new(100.0, 200.0, 440.0, 700.0));
        let picture = Stage::new(place, figure, 30.0, tall, Wish::default()).unwrap().without_grain().picture(1.0, tall).unwrap();
        // The approved picture was 1080 units high, and 1080 pixels are now as wide as the page.
        let above = ((1920.0 - 1080.0 * 1080.0 / width) / 2.0) as usize;
        let mut squares = 0;
        for y in (0..1920).step_by(40).filter(|y| y + 40 <= above || *y >= 1920 - above) {
            for x in (0..1080).step_by(40) {
                let pixel = |i: usize| &picture[((y + i / 40) * 1080 + x + i % 40) * 4..][..3];
                assert!((1..1600).any(|i| pixel(i) != pixel(0)), "{place:?}: nothing at {x}, {y}");
                squares += 1;
            }
        }
        println!("{place:?}: {squares} squares above and below");
        assert!(squares > 200);
    }
}

#[test]
fn the_water_moves_smoothly() {
    if gpu().is_none() {
        return;
    }
    let lit = Lit::new(*THE_LAKE, Box::new(Block::new(100.0, 200.0, 440.0, 700.0)), 30.0);
    // Three hours is where numbers of 32 bits become too coarse for time.
    let changes = [1.0, 100.0, 3.0 * 3600.0].map(|t| {
        let [before, after] = [t, t + 1.0 / 60.0].map(|t| lit.picture(t, APPROVED).unwrap());
        let lower = before.len() / 2..;
        let sum: f64 = before[lower.clone()].iter().zip(&after[lower]).map(|(a, b)| a.abs_diff(*b) as f64).sum();
        sum / (before.len() / 2) as f64
    });
    println!("change from one picture to the next: {changes:.3?}");
    assert!(changes.iter().all(|c| *c > 0.02 && *c < 3.0), "{changes:?}");
    assert!((changes[2] / changes[0] - 1.0).abs() < 0.5, "the water moves differently after three hours: {changes:?}");
}

#[test]
fn every_scene_moves_as_smoothly_after_three_hours() {
    if gpu().is_none() {
        return;
    }
    let size = Size { width: 640, height: 360, fps: 60 };
    let end = 3.0 * 3600.0 + 60.0;
    for place in Place::ALL {
        // Grain is far stronger than what moves here.
        let stage = Stage::empty(place, end, size).unwrap().without_grain();
        // How much each picture differs from the one before, early and late.
        let steps = [100.0, 3.0 * 3600.0].map(|from| {
            let pictures: Vec<Vec<u8>> = (0..=12).map(|i| stage.with(&[], from + i as f64 / 60.0, size).unwrap()).collect();
            pictures.windows(2).map(|two| difference(&two[0], &two[1])).collect::<Vec<f64>>()
        });
        let [early, late] = steps.map(|steps| {
            let mean = steps.iter().sum::<f64>() / steps.len() as f64;
            (mean, steps.iter().copied().fold(0.0, f64::max))
        });
        println!("{place:?}: {:.4}, at most {:.4}, and after three hours {:.4}, at most {:.4}", early.0, early.1, late.0, late.1);
        assert!(late.0 > early.0 * 0.5 && late.0 < early.0 * 2.0 + 0.01, "{place:?} moves differently: {early:?} {late:?}");
        assert!(late.1 < late.0 * 2.0 + 0.005, "{place:?} jumps: {late:?}");
    }
}

#[test]
fn order_does_not_matter() {
    if gpu().is_none() {
        return;
    }
    let end = 4.0;
    let new = || Stage::new(Place::Hall, approved("ring"), end, APPROVED, Wish::default()).unwrap();
    let draw = |stage: &Stage, i: usize| stage.picture(i as f64 / 60.0, APPROVED).unwrap();
    let stage = new();
    let forwards: Vec<_> = (100..110).map(|i| draw(&stage, i)).collect();
    assert!(forwards[0] != forwards[9], "nothing moves");
    for i in (100..110).rev() {
        assert!(draw(&stage, i) == forwards[i - 100], "picture {i}, drawn backwards");
    }
    for i in [100, 104, 109] {
        assert!(draw(&new(), i) == forwards[i - 100], "picture {i}, drawn alone");
    }
}

#[test]
fn a_dark_figure_leaves_faint_light() {
    if gpu().is_none() {
        return;
    }
    let dark = Box::new(Block::new(0.0, 0.0, 0.0, 0.0));
    let picture = Lit::new(*THE_HALL, dark, 2.0).picture(1.0, APPROVED).unwrap();
    let brightest = picture.chunks_exact(4).flat_map(|p| &p[..3]).max().unwrap();
    println!("brightest {brightest}");
    assert!((1..=80).contains(brightest), "{brightest}");
}

/// How bright the lit scene is on average when a figure shines, after which almost the whole part is dark or dim.
fn after_a_dark_part(rest: f32) -> f64 {
    struct Early(f32);
    impl Scene for Early {
        fn draw(&self, canvas: &Canvas, t: f64) {
            canvas.clear(Color::BLACK);
            let light = if t < 1.5 { 1.0 } else { self.0 };
            canvas.draw_rect(Rect::from_ltrb(100.0, 200.0, 440.0, 700.0), &Paint::new(Color4f::new(light, light, light, 1.0), None));
        }
    }
    let picture = Lit::new(*THE_HALL, Box::new(Early(rest)), 10.0).picture(1.0, APPROVED).unwrap();
    half(&picture).iter().sum::<f64>() / (960.0 * 540.0 * 3.0)
}

#[test]
fn a_mostly_silent_song_does_not_flash() {
    if gpu().is_none() {
        return;
    }
    let [dark, dim, usual] = [0.0, 0.015, 1.0].map(after_a_dark_part);
    println!("average {dark:.0} after darkness, {dim:.0} after faint light, {usual:.0} when it always shines");
    assert!(dark > usual * 0.8 && dark < usual * 2.5 && dim > usual * 0.8 && dim < usual * 2.5);
}

#[test]
fn a_size_that_is_too_large_is_explained() {
    if gpu().is_none() {
        return;
    }
    let figure = || Box::new(Block::new(100.0, 100.0, 400.0, 400.0));
    let error = Stage::new(Place::Hall, figure(), 1.0, size(40_000, 400), Wish::default()).err().expect("no chip can do this");
    assert_eq!(error.to_string(), "The graphics chip of this Mac cannot make pictures of 40000 x 400. Choose a smaller size.");
    assert_eq!(error.chain().count(), 2, "and the graphics chip says why: {error:?}");
    // A figure much larger than the frame is not drawn larger than anyone can see.
    let square = size(3840, 3840);
    let stage = Stage::new(Place::Hall, figure(), 1.0, square, Wish { size: 4.0, ..Wish::default() }).unwrap();
    assert_eq!(stage.picture(0.5, square).unwrap().len(), 3840 * 3840 * 4);
}

#[test]
fn a_scene_fits_every_window() {
    if gpu().is_none() {
        return;
    }
    // Scenes made of pictures and scenes that are drawn take turns.
    let shapes = [(1920, 1080), (1080, 1920), (3840, 240), (1080, 1080), (240, 3840), (1366, 768)];
    for (number, (width, height)) in shapes.into_iter().enumerate() {
        let (place, video) = ([Place::Lake, Place::RainWindow][number % 2], size(width, height));
        let figure = Box::new(Block::new(100.0, 200.0, 440.0, 700.0));
        let film: Box<dyn Film> = match (place, video) {
            (Place::Lake, APPROVED) => Box::new(Lit::new(*THE_LAKE, figure, 1.0)),
            _ => Box::new(Stage::new(place, figure, 1.0, video, Wish::default()).unwrap()),
        };
        let windows = [window(video), (3000, 3000), (333, 517), (200, 100), (41, 7), (3, 90), (1, 1), (0, 0)];
        let mut sizes = windows.map(|points| fitting(points, video)).to_vec();
        // The smallest windows can get the same picture, and the smallest pictures take the longest.
        sizes.dedup();
        for small in sizes {
            let picture = film.picture(0.5, small).unwrap();
            assert_eq!(picture.len(), (small.width * small.height * 4) as usize, "{} at {small:?}", place.name());
        }
    }
}

#[test]
fn a_scene_can_be_left_at_any_moment() {
    if gpu().is_none() {
        return;
    }
    let figure = Box::new(Block::new(100.0, 200.0, 440.0, 700.0));
    let lit = Lit::new(*THE_LAKE, figure, 60.0);
    let wait_for = |painter: &Painter, t: f64, size: Size| {
        let start = Instant::now();
        let picture = loop {
            if let Some(picture) = painter.show(t) {
                break picture;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "the picture at {t} s did not come");
            std::thread::sleep(Duration::from_millis(1));
        };
        assert_eq!((picture.number, picture.size), ((t * 60.0) as usize, size));
        // Drawn between others, at another size, it is still the picture of its moment.
        let alone = lit.picture(t, size).unwrap();
        assert!(picture.pixels == alone, "{t} s");
    };
    let small = fitting((300, 200), APPROVED);
    let left = Painter::run(&lit, 60.0, APPROVED, |painter| {
        wait_for(painter, 0.0, APPROVED);
        for jump in 0..30 {
            painter.jumped((jump * 7 % 50) as f64);
        }
        painter.jumped(33.0);
        wait_for(painter, 33.0, APPROVED);
        painter.resized(small, 40.0);
        wait_for(painter, 40.0, small);
        painter.resized(APPROVED, 20.0);
        // The graphics chip is at work now.
        std::thread::sleep(Duration::from_millis(5));
        Instant::now()
    });
    assert!(left.elapsed() < Duration::from_secs(10), "it took {:?} to stop", left.elapsed());
}

#[test]
fn every_scene_can_have_any_size() {
    if gpu().is_none() {
        return;
    }
    let try_all = |place: Place| {
        let mut sizes = vec![size(240, 3840), size(3840, 240), size(1080, 1080)];
        // The largest takes the longest, so only one scene made of pictures and one that is drawn try it.
        if [Place::Lake, Place::RainWindow].contains(&place) {
            sizes.push(size(3840, 2160));
        }
        for size in sizes {
            let figure = Box::new(Block::new(100.0, 200.0, 440.0, 700.0));
            let picture = Stage::new(place, figure, 1.0, size, Wish::default()).unwrap().without_grain().picture(0.5, size).unwrap();
            let (w, h) = (size.width as usize, size.height as usize);
            let name = format!("{} at {w} x {h}", place.name());
            assert_eq!(picture.len(), w * h * 4, "{name}");
            let light = |x: usize, y: usize| picture[(y * w + x) * 4..][..3].iter().map(|v| *v as u64).sum::<u64>();
            let row = |y: usize| (0..w).map(|x| light(x, y)).sum::<u64>();
            let column = |x: usize| (0..h).map(|y| light(x, y)).sum::<u64>();
            let average = (0..h).map(row).sum::<u64>() as f64 / (w * h * 3) as f64;
            println!("{name}: {average:.1} on average");
            assert!(average > 4.0, "{name} is dark");
            // A gap would be a black line beside the scene.
            for (edge, at, inside) in [
                ("top", row(0), row(8)),
                ("bottom", row(h - 1), row(h - 9)),
                ("left", column(0), column(8)),
                ("right", column(w - 1), column(w - 9)),
            ] {
                assert!(at * 2 >= inside, "{name}: {at} at the {edge}, {inside} beside it");
            }
        }
    };
    std::thread::scope(|scope| {
        for place in Place::ALL {
            scope.spawn(move || try_all(place));
        }
    });
}

#[test]
fn edges_alone_tell_the_same_as_whole_pictures() {
    let page = Page { x: HALL[0], y: HALL[1], width: HALL[2] };
    for name in FIGURES {
        let figure = approved(name);
        let of = |plane| {
            let survey = Survey::around(&*figure, 4.0, 0.0, &page, plane);
            (survey.sides, survey.ends)
        };
        assert_eq!(of(None), of(Some(HALL)), "{name}");
    }
    let block = Block::new(0.0, 0.0, 30.0, 960.0);
    assert!(Survey::around(&block, 0.5, 0.0, &page, None).sides > 0.9);
}

#[test]
fn what_was_found_out_is_kept() {
    let dir = folder("kept");
    let bytes = |survey: Survey| survey.to_bytes();
    let find = |x| move || survey(&Block::new(x, 100.0, x + 100.0, 200.0), 1.0);
    let first = bytes(survey_in(&dir, "a", 1_000_000, find(50.0)));
    assert_eq!(bytes(survey_in(&dir, "a", 1_000_000, || panic!("it was kept"))), first);
    assert_ne!(bytes(survey_in(&dir, "b", 1_000_000, find(300.0))), first);
    assert_eq!(names(&dir), ["a.light", "b.light"]);
    // Half a file counts as none.
    std::fs::write(dir.join("a.light"), &first[..first.len() / 2]).unwrap();
    assert_eq!(bytes(survey_in(&dir, "a", 1_000_000, find(50.0))), first);
    // And so does a changed one.
    let mut changed = first.clone();
    *changed.last_mut().unwrap() ^= 1;
    std::fs::write(dir.join("a.light"), changed).unwrap();
    assert_eq!(bytes(survey_in(&dir, "a", 1_000_000, find(50.0))), first);
    // With room for one, the one used last stays.
    survey_in(&dir, "c", first.len() as u64, find(50.0));
    assert_eq!(names(&dir), ["c.light"]);
}
